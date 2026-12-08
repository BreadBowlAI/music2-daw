//! A game's sound effects (GAME-21, GAME-22; the games note, section 2): a sound bank's takes, and
//! each baked alone.
//!
//! A **sound bank** is a song: each track with a clip on a notes or an audio lane is one sound
//! effect, named by its key, and each of those clips is one of its **takes** ([`takes`]). A take is
//! **baked** ([`bake`]) as a game loads: what the app plays when only that clip sounds, the whole
//! song through its mixer and master with the song's data holding that one clip
//! ([`DataSet::alone`]), started fresh at the clip's start with the transport there (a range render
//! with no preroll, RENDER-4: [`Renderer::starting_at`]), through the clip's end and on until it
//! falls silent by RENDER-6a's test, 10 s at most. The web's engine bakes with it in a page
//! (`m2-web`), natively the same bits (RENDER-2).

use anyhow::Result;
use m2_ir::{Flat, Ir};
use m2_song::{DataSet, LaneAddr, LaneData};

use crate::engine::{IDLE_AFTER, SILENT};
use crate::export::{FADE, TAIL_MAX, fade_out};
use crate::{BLOCK, PackageSet, Renderer};

/// One take of a sound bank: a clip of a track's notes or audio lane (GAME-21).
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    /// The sound effect's name: its track's key.
    pub track: String,
    /// The lane the clip is on, by its key.
    pub lane: String,
    /// The clip, by its id; one without an id (or with one an earlier clip of its lane has) by `#`
    /// and its place in its lane, from 0.
    pub clip: String,
    /// Its place in its lane, from 0.
    pub index: usize,
    /// Where it starts and how long it is, in beats.
    pub start: f64,
    pub length: f64,
}

impl Take {
    /// Its lane's address.
    pub fn lane(&self) -> LaneAddr {
        LaneAddr::new(&self.track, &self.lane).expect("a take's lane is one of the song's")
    }
}

/// Every take of the song `ir` with data `data` (GAME-21): each clip of each notes and audio lane of
/// each track, the tracks by key, each track's lanes by key, each lane's clips in its file's order.
pub fn takes(ir: &Ir, data: &DataSet) -> Vec<Take> {
    let mut tracks: Vec<&str> = ir.modules.iter().filter(|m| m.track).map(|m| m.key.as_str()).collect();
    tracks.sort_unstable();
    let mut out = vec![];
    for track in tracks {
        // The lanes are in key order: a BTreeMap's.
        for (addr, lane) in data.lanes().filter(|(a, _)| a.module.as_str() == track) {
            let clips: Vec<(Option<&String>, f64, f64)> = match &**lane {
                LaneData::Notes(clips) => clips.iter().map(|c| (c.id.as_ref(), c.start, c.length)).collect(),
                LaneData::Audio(clips) => clips.iter().map(|c| (c.id.as_ref(), c.start, c.length)).collect(),
                _ => continue,
            };
            // An id the lane has twice names the first: the next is named by its place.
            let mut seen = std::collections::HashSet::new();
            for (index, (id, start, length)) in clips.into_iter().enumerate() {
                let named = id.filter(|id| m2_song::ClipId::valid(id) && seen.insert(id.as_str()));
                let clip = named.cloned().unwrap_or_else(|| format!("#{index}"));
                out.push(Take { track: track.to_string(), lane: addr.lane.to_string(), clip, index, start, length });
            }
        }
    }
    out
}

/// Take `take` baked (GAME-22), its stereo frames at `sample_rate`: the song `flat`, its output
/// through its mixer and master, with `data`'s clip alone, fresh from the clip's start, the
/// transport there. Through the clip's end, then on until 8 blocks in a row
/// (counted from its start) are each quieter than -100 dBFS and nothing can sound
/// ([`Renderer::can_idle`]), RENDER-6a's test; the frames up to the end of its last block that
/// wasn't silent (one block, when none was). At most 10 s ([`TAIL_MAX`]), where a take still
/// sounding fades out over its last 50 ms ([`FADE`]), as an export does.
pub fn bake(flat: &Flat, data: &DataSet, packages: &PackageSet, sample_rate: u32, take: &Take) -> Result<Vec<[f32; 2]>> {
    let alone = data.alone(&take.lane(), take.index);
    let tempo = data.tempo();
    let rate = sample_rate as f64;
    let frame = |beat: f64| (tempo.seconds_at(beat) * rate).round() as u64;
    let (start, end) = (frame(take.start), frame(take.start + take.length));
    let mut r = Renderer::starting_at(flat, &alone, packages, sample_rate, start)?;
    // As an export and a bounce render: a NaN or an infinity is silenced, not an error.
    r.set_strict(false);
    let most = (TAIL_MAX * rate).round() as usize;
    let clip = (end - start) as usize;
    let mut out: Vec<[f32; 2]> = Vec::with_capacity(clip.min(most) + IDLE_AFTER as usize * BLOCK);
    let mut block = [[0.0f32; 2]; BLOCK];
    // Blocks in a row that were silent, and the frames to the end of the last that wasn't.
    let (mut silent, mut sounding) = (0, 0);
    while out.len() < most {
        let n = BLOCK.min(most - out.len());
        r.process(&mut block[..n])?;
        out.extend_from_slice(&block[..n]);
        match block[..n].iter().all(|f| f[0].abs() < SILENT && f[1].abs() < SILENT) {
            true => silent += 1,
            false => (silent, sounding) = (0, out.len()),
        }
        if out.len() >= clip && silent >= IDLE_AFTER && r.can_idle() {
            break;
        }
    }
    // Stopped by the limit while it still sounds: faded, so it ends at 0 rather than on a click.
    let capped = out.len() >= most && sounding == out.len();
    out.truncate(sounding.max(BLOCK.min(out.len())));
    if capped {
        fade_out(&mut out, (FADE * rate).round() as usize);
    }
    Ok(out)
}

/// The most takes that play over the live engine's output at once (GAME-63).
pub const PLAYING: usize = 16;

/// A baked take's frames, sent to the live engine to play over its output (GAME-63).
pub type Frames = std::sync::Arc<[[f32; 2]]>;

/// The takes the live engine plays over its output (GAME-63; the app's game preview): each its
/// frames and how far it got, added to each block after the song's, from the block line where the
/// engine read it, as a page's buffer plays over its music. Up to [`PLAYING`] at once; one more ends
/// the oldest. Never allocates: the frames come made, and leave through the engine's retire.
#[derive(Default)]
pub struct Playing {
    slots: [Option<(Frames, usize)>; PLAYING],
    /// When each slot's take started, counted: the oldest has the least.
    started: [u64; PLAYING],
    n: u64,
}

impl Playing {
    /// Play `frames` from the next block: in a free slot, else in place of the oldest, which is
    /// given back to retire.
    pub fn start(&mut self, frames: Frames) -> Option<Frames> {
        let at = match self.slots.iter().position(Option::is_none) {
            Some(free) => free,
            None => (0..PLAYING).min_by_key(|&i| self.started[i]).expect("a slot"),
        };
        self.n += 1;
        self.started[at] = self.n;
        self.slots[at].replace((frames, 0)).map(|(old, _)| old)
    }

    /// Add what each take plays next to `out`, a block of the engine's.
    pub fn mix(&mut self, out: &mut [[f32; 2]]) {
        for (frames, pos) in self.slots.iter_mut().flatten() {
            let rest = frames.get(*pos..).unwrap_or_default();
            for (o, f) in out.iter_mut().zip(rest) {
                *o = [o[0] + f[0], o[1] + f[1]];
            }
            *pos = (*pos + out.len()).min(frames.len());
        }
    }

    /// Whether a take has frames still to play: the engine doesn't idle under it.
    pub fn sounding(&self) -> bool {
        self.slots.iter().flatten().any(|(frames, pos)| *pos < frames.len())
    }

    /// How many still play.
    pub fn count(&self) -> usize {
        self.slots.iter().flatten().filter(|(frames, pos)| *pos < frames.len()).count()
    }

    /// End them all (Stop All Sound): each is retired at the next block line.
    pub fn end_all(&mut self) {
        for (frames, pos) in self.slots.iter_mut().flatten() {
            *pos = frames.len();
        }
    }

    /// A take that has played to its end, out of its slot to retire.
    pub fn finished(&mut self) -> Option<Frames> {
        let at = self.slots.iter().position(|s| s.as_ref().is_some_and(|(frames, pos)| *pos >= frames.len()))?;
        self.slots[at].take().map(|(frames, _)| frames)
    }
}
