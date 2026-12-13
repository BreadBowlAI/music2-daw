//! The song playing as the app plays it (WEB-11 to WEB-13): the app's live engine
//! ([`m2_runtime::Engine`]) on the caller's thread, the web's Worker. Transport commands are its
//! messages, applied at the next block line (RENDER-9); a control's value is written to its cells
//! as the app writes a `SetCell` (RENDER-22), or a game value glides there, a step at each block
//! line (GAME-6); a sound that fails stops alone and is told
//! (RENDER-25); a feed's notes are swapped in as the app's server sends them (FEED-2, WEB-14). A
//! song with no loop ends where `m2 render` ends it. A stream plays at the page's context's rate,
//! through the app's own resampler when that isn't the song's (WEB-17). A move to a part waits
//! for its line and lands there (GAME-12), a stinger plays a stinger track's notes from its line
//! (GAME-14), and each block says the beat and bar lines and the parts it played (GAME-15). Plain
//! Rust, as [`crate::Song`] is: it runs on any platform, with any kernel host.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use anyhow::{Result, bail};
use m2_ir::{Flat, Kind, Origin};
use m2_runtime::engine::Status;
use m2_runtime::export::{SILENT, TAIL_MAX, TAIL_SILENCE};
use m2_runtime::fault::{Code, Fault, Faults, Subject};
use m2_runtime::resample::Resampler;
use m2_runtime::transport::frame_of;
use m2_runtime::{At, BLOCK, CallbackStamp, CellId, CellMap, CellSlots, Cmd, Engine, Envelope, Glide, LaneSwap, Msg, Renderer, Runs};
use m2_song::{Arrangement, Note, TempoMap};

use crate::Song;

/// Cell writes count from here, as the app's do (`m2_play`'s `CELL_SEQ`): never a message's seq.
const CELL_SEQ: u64 = 1 << 48;

/// One of the engine's blocks: its frames, and what it did.
pub type Made = ([[f32; 2]; BLOCK], Step);

/// What one block did: where the transport was at its line, after any jump, and where the song is
/// heard after it (RENDER-19's `L` frames behind), in frames; whether it plays, and its loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub line: u64,
    pub heard: u64,
    pub playing: bool,
    /// This block's line stopped the song at its end (WEB-11).
    pub ended: bool,
    pub looping: Option<(f64, f64)>,
    /// A move landed in this block (GAME-12): the block's frame its part's first frame plays at, and
    /// that frame of the transport.
    pub landed: Option<(u32, u64)>,
    /// The beat of the line a waiting move lands on, after this block (GAME-12).
    pub waiting: Option<f64>,
}

/// A line one of the engine's blocks played (GAME-15): its frame in the block, and what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub off: u32,
    pub kind: LineKind,
}

/// What a line is: a beat line (its beat), a bar line (its bar, from 1), or the start of a part
/// (its place among the song's parts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineKind {
    Part(usize),
    Bar(u64),
    Beat(f64),
}

/// A song playing: the live engine, its inbox, and how to reach its cells.
pub struct Live {
    engine: Engine,
    inbox: VecDeque<Envelope>,
    seq: u64,
    cell_seq: u64,
    slots: Arc<CellSlots>,
    map: Arc<CellMap>,
    /// Each cell's value as built: where the first write to a value starts from.
    built: Vec<f64>,
    /// The game values' glides (GAME-6).
    glides: Glides,
    faults: Arc<Faults>,
    /// Each top-level node's name, module and place in the code, for a fault's words.
    nodes: Vec<(String, String, Option<String>)>,
    /// WEB-56's words for a read past a recording the bundle holds in part, by the node and the
    /// place of the file it reads.
    missed: HashMap<(u32, u32), String>,
    tempo: TempoMap,
    arrangement: Arc<Arrangement>,
    rate: f64,
    /// The frame where the last clip ends.
    end: u64,
    /// Frames played past the end, and up to the last of them that sounded.
    past: u64,
    sounding: u64,
    /// The engine was told to stop at the end, at the next block line.
    ending: bool,
    frames: [[f32; 2]; BLOCK],
    /// The stream's rate, when it isn't the song's (WEB-17).
    output: Option<Box<Output>>,
    /// What the last [`Live::fill`] made: the engine's blocks, each with what it did, and the
    /// frames at the stream's rate.
    blocks: Vec<Made>,
    out: Vec<[f32; 2]>,
    /// The song's parts, by their frames (GAME-10), and the one the transport plays in.
    parts: Vec<(u64, u64)>,
    /// Each stinger track's takes, by its key: each a lane and a clip's place in it (GAME-14).
    takes: HashMap<String, Vec<(String, usize)>>,
    part: Option<usize>,
    /// The lines the last fill's blocks played, each with its block's place in the fill (GAME-15).
    lines: Vec<(u32, Line)>,
}

/// A stream at another rate than the song's (WEB-17): the app's resampler, and the engine block it
/// takes its frames from.
struct Output {
    resampler: Resampler,
    block: [[f32; 2]; BLOCK],
    /// The frames of `block` the resampler has taken.
    taken: usize,
}

impl Song {
    /// The song ready to play, stopped at its start: the app's live engine, with a renderer of its
    /// own, which fills its audio lanes' rings itself (no disk thread here), a plan prepared to
    /// play live (each call into a stranger's kernel has the live limit, ABI-6). Each box of
    /// `left_out` (a node of the graph) is left out of it: silent, and never called (WEB-15).
    pub fn live(&self, left_out: &[u32]) -> Result<Live> {
        let packages = self.packages.viewing(&self.view);
        let mut r = Renderer::new_live(&self.flat, &self.data, &packages, self.sample_rate)?;
        for &node in left_out {
            r.leave_out(node as usize);
        }
        r.set_strict(false);
        r.set_transport(m2_runtime::Transport::new(0, false));
        let (slots, map, faults) = (r.cell_slots(), r.cell_map(), r.faults().clone());
        let built = m2_runtime::cells::cells(&self.flat).iter().map(|c| c.value).collect();
        let rate = self.sample_rate as f64;
        let tempo = self.data.tempo().clone();
        let end = frame_of(&tempo, self.data.end(), rate);
        // A move `at: End` with no loop lands on the next part's line (GAME-12).
        let mut lines: Vec<f64> = self.parts.iter().map(|p| p.start).collect();
        lines.extend(self.parts.last().map(|p| p.end));
        r.set_part_lines(lines);
        let parts = self.parts.iter().map(|p| (frame_of(&tempo, p.start, rate), frame_of(&tempo, p.end, rate))).collect();
        Ok(Live {
            engine: Engine::filling(Box::new(r)),
            inbox: VecDeque::new(),
            seq: 0,
            cell_seq: CELL_SEQ,
            slots,
            map,
            built,
            glides: Glides::default(),
            faults,
            nodes: nodes(&self.flat),
            missed: (0..self.flat.nodes.len() as u32)
                .flat_map(|n| {
                    let files = m2_runtime::audio::assets_of(&self.flat.nodes[n as usize]).len() as u32;
                    (0..files).filter_map(move |slot| Some(((n, slot), self.missed(n, slot)?)))
                })
                .collect(),
            tempo,
            arrangement: self.data.arrangement.clone(),
            rate,
            end,
            past: 0,
            sounding: 0,
            ending: false,
            frames: [[0.0; 2]; BLOCK],
            output: None,
            blocks: Vec::with_capacity(3),
            out: Vec::with_capacity(BLOCK),
            parts,
            part: None,
            lines: vec![],
            takes: self.flat.stingers.iter().map(|k| (k.clone(), self.stinger_takes(k))).collect(),
        })
    }
}

fn nodes(flat: &Flat) -> Vec<(String, String, Option<String>)> {
    flat.nodes.iter().map(|n| (n.name.clone(), n.module.clone(), n.src.clone())).collect()
}

impl Live {
    /// A transport command, applied at the next block line (RENDER-9).
    pub fn cmd(&mut self, cmd: Cmd) {
        self.seq += 1;
        self.inbox.push_back(Envelope { seq: self.seq, msg: Msg::Transport(cmd) });
        if !matches!(cmd, Cmd::Loop(_)) {
            self.ending = false;
        }
    }

    /// Move to the part from beat `start` to `end` at the next line of `at`, and loop it (GAME-12): a
    /// transport command, at the next block line.
    pub fn to(&mut self, start: f64, end: f64, at: At) {
        self.cmd(Cmd::To { start, end, at });
    }

    /// Play take `take` of stinger track `module` from the next line of `at` (GAME-14): its clip, on
    /// its lane, found at the next block line. Whether that lane plays here.
    pub fn stinger(&mut self, module: &str, take: usize, at: At) -> bool {
        let Some((lane, clip)) = self.takes.get(module).and_then(|t| t.get(take)).cloned() else { return false };
        let r = self.engine.current().expect("a song's engine plays its renderer");
        let generation = r.generation();
        let notes = |l: &&m2_runtime::LaneRef| l.module == module && l.lane == lane && matches!(l.kind, Kind::Events(_));
        let Some(slot) = r.lane_slots().iter().position(|l| notes(&l)) else { return false };
        self.seq += 1;
        let msg = Msg::Stinger { generation, slot: slot as u32, clip: clip as u32, at };
        self.inbox.push_back(Envelope { seq: self.seq, msg });
        true
    }

    /// The lines the last [`Live::fill`] played (GAME-15), each with the place of its block among
    /// the fill's.
    pub fn lines(&self) -> &[(u32, Line)] {
        &self.lines
    }

    /// Write `value` (the constant's units) to the cells of the value written at `origin`, as the
    /// app writes a `SetCell`: heard at the next block line. With `over` seconds above 0, glide
    /// there instead (GAME-6): from where its cells are, a glide under way included, a step at each
    /// block line from the next. Either ends a glide under way. Refused when it reaches no cell that
    /// plays, but for a game value, which takes it and moves nothing.
    pub fn set(&mut self, origin: &Origin, value: f64, over: f64) -> Result<()> {
        let cells = self.map.cells(origin).to_vec();
        let Some(&first) = cells.first() else {
            if origin.value.is_some() {
                return Ok(());
            }
            bail!("that control reaches no sound this song plays");
        };
        let built = self.built[first.0 as usize];
        if let Some(now) = self.glides.set(cells.clone(), built, value, over, self.rate) {
            self.write(&cells, now);
        }
        Ok(())
    }

    /// `value` into `cells`, for the next block line.
    fn write(&mut self, cells: &[CellId], value: f64) {
        self.cell_seq += 1;
        self.slots.set(cells, value as f32, self.cell_seq);
    }

    /// Play `notes` (song beats) as the feed of `module`'s notes lane `lane` from the next block
    /// line (FEED-2, WEB-14): the lane's feed half, built here and swapped in by the engine as the
    /// app's server sends it (`LaneSwap::Feed`, to the renderer that plays, by its slot). Whether
    /// the lane plays here, and the words why the notes play nothing when they are too dense for
    /// the song's tempo (they are sent empty then, as the app's are).
    pub fn feed(&mut self, module: &str, lane: &str, notes: &[Note]) -> (bool, Option<String>) {
        let r = self.engine.current().expect("a song's engine plays its renderer");
        let notes_lane = |l: &&m2_runtime::LaneRef| l.module == module && l.lane == lane && matches!(l.kind, Kind::Events(_));
        let Some(slot) = r.lane_slots().iter().position(|l| notes_lane(&l)) else { return (false, None) };
        let generation = r.generation();
        let (data, silent) = m2_feed::engine_data(notes, &self.tempo, self.rate, None);
        self.seq += 1;
        let msg = Msg::SwapLane { generation, slot: slot as u32, data: LaneSwap::Feed(Arc::new(data)) };
        self.inbox.push_back(Envelope { seq: self.seq, msg });
        (true, silent)
    }

    /// Render the next block: its frames, and what it did. Each glide under way takes its next
    /// step at its line (GAME-6).
    pub fn step(&mut self) -> (&[[f32; 2]; BLOCK], Step) {
        let Live { glides, slots, cell_seq, .. } = self;
        glides.step(|cells, v| {
            *cell_seq += 1;
            slots.set(cells, v as f32, *cell_seq);
        });
        let inbox = &mut self.inbox;
        self.engine.process(
            &mut self.frames,
            &mut || inbox.pop_front(),
            &mut |gone| {
                drop(gone);
                Ok(())
            },
            CallbackStamp::default(),
        );
        let Status { pos: heard, .. } = self.engine.status();
        let r = self.engine.current().expect("a song's engine plays its renderer");
        let t = r.transport();
        let runs = *r.last_runs();
        let line = runs.first().at;
        let (playing, pos) = (t.playing(), t.pos());
        let looping = t.looping().map(|l| (l.start_beat, l.end_beat));
        let (moved, waiting) = (t.landed(), t.waiting().map(|m| m.line()));
        let landed = moved.map(|off| (off, runs.frame(off)));
        // The lines it played (GAME-15), for the fill it is part of: in the song's tempo and meter,
        // which a page's plan never changes.
        let block = self.blocks.len() as u32;
        if block == 0 {
            self.lines.clear();
        }
        let Live { tempo, arrangement, rate, parts, part, lines, .. } = self;
        let grid = Grid { tempo, arr: arrangement, rate: *rate, parts };
        lines_of(&runs, &grid, moved, part, &mut |l| lines.push((block, l)));
        let ended = std::mem::take(&mut self.ending) && !playing;
        self.end_check(playing, looping.is_some(), pos);
        (&self.frames, Step { line, heard, playing, ended, looping, landed, waiting })
    }

    /// The stream from here plays at `rate` frames a second (WEB-17): through the app's resampler,
    /// made new, when that isn't the song's rate, so the stream's first frame is the engine's next
    /// one's; else as the engine makes it.
    pub fn output(&mut self, rate: u32) {
        let song = self.rate as u32;
        self.output =
            (rate != song).then(|| Box::new(Output { resampler: Resampler::new(song, rate), block: [[0.0; 2]; BLOCK], taken: BLOCK }));
    }

    /// The stream's next `frames` frames, at its rate ([`Live::output`]), rendering each engine
    /// block they need, and what each of those blocks did, in order. At the song's rate a fill
    /// is one block: `frames` must be [`BLOCK`] then, and its frames are the block's.
    pub fn fill(&mut self, frames: usize) -> (&[[f32; 2]], &[Made]) {
        self.blocks.clear();
        let Some(mut o) = self.output.take() else {
            assert_eq!(frames, BLOCK, "at the song's own rate a stream is filled a block at a time");
            let (made, step) = self.step();
            let made = *made;
            self.blocks.push((made, step));
            self.out.clear();
            self.out.extend_from_slice(&made);
            return (&self.out, &self.blocks);
        };
        let mut out = std::mem::take(&mut self.out);
        out.clear();
        out.resize(frames, [0.0; 2]);
        let Output { resampler, block, taken } = &mut *o;
        // The resampler pulls the engine's frames as it needs them; a pull never fails here.
        let _ = resampler.fill(&mut out, &mut |want| {
            for frame in want {
                if *taken == BLOCK {
                    let (made, step) = self.step();
                    *block = *made;
                    self.blocks.push((*block, step));
                    *taken = 0;
                }
                *frame = block[*taken];
                *taken += 1;
            }
            Ok(())
        });
        self.out = out;
        self.output = Some(o);
        (&self.out, &self.blocks)
    }

    /// The end (WEB-11), as `m2 render` finds it: past the last clip's end, once the song has been
    /// silent for [`TAIL_SILENCE`], or [`TAIL_MAX`] past it at most, the engine stops at the next
    /// block line.
    fn end_check(&mut self, playing: bool, looping: bool, pos: u64) {
        if !playing || looping || pos <= self.end {
            (self.past, self.sounding) = (0, 0);
            return;
        }
        let n = (pos - self.end).min(BLOCK as u64) as usize;
        let block = &self.frames[BLOCK - n..];
        if let Some(last) = block.iter().rposition(|f| f[0].abs() > SILENT || f[1].abs() > SILENT) {
            self.sounding = self.past + last as u64 + 1;
        }
        self.past += n as u64;
        let (quiet, room) = ((TAIL_SILENCE * self.rate).round() as u64, (TAIL_MAX * self.rate).round() as u64);
        if self.past >= (self.sounding + quiet).min(room) && !self.ending {
            self.cmd(Cmd::Stop);
            self.ending = true;
            (self.past, self.sounding) = (0, 0);
        }
    }

    /// The beat, the bar (1 the first, as the app counts) and the seconds of frame `frame`.
    pub fn at(&self, frame: u64) -> (f64, u64, f64) {
        let seconds = frame as f64 / self.rate;
        let beat = self.tempo.beat_at(seconds);
        (beat, self.arrangement.bar_at(beat).0 + 1, seconds)
    }

    /// How late the song's output is, in frames: its total latency `L` (RENDER-19). A block's
    /// frames are the song `L` frames before its line.
    pub fn latency(&self) -> u32 {
        self.engine.current().map_or(0, Renderer::latency)
    }

    /// The sounds that stopped since the last look, each as its code (DIAG-2) and in words.
    pub fn faults(&self) -> Vec<(&'static str, String)> {
        self.faults.drain().into_iter().map(|f| (f.code.diag(), self.words(&f))).collect()
    }

    fn words(&self, f: &Fault) -> String {
        if let (Code::Cut, Subject::Asset { node, slot }) = (f.code, f.subject)
            && let Some(words) = self.missed.get(&(node, slot))
        {
            return words.clone();
        }
        let why = match f.code {
            Code::OutOfMemory => "it asked for more memory than a sound may use",
            Code::TooSlow => "it took too long",
            Code::Unreadable | Code::NotWav | Code::TooLong => "a file it plays can't be read",
            Code::StretchFailed => "its clip couldn't be stretched",
            Code::NotesLeftOut => "it gave notes no sound can play, and they were left out",
            _ => "it failed",
        };
        let node = match f.subject {
            Subject::Node(n) | Subject::Asset { node: n, .. } => self.nodes.get(n as usize),
            _ => None,
        };
        match node {
            Some((name, module, src)) => {
                let at = src.as_deref().map(|s| format!(", {s}")).unwrap_or_default();
                format!("A sound stopped on {module} ({name}{at}): {why}. It is silent from here, and the rest of the song plays on.")
            }
            None => format!("A sound stopped: {why}. It is silent from here, and the rest of the song plays on."),
        }
    }
}

/// What the lines are found in: the song's tempo and meter at its rate, and its parts by their
/// frames (GAME-10, GAME-11).
pub(crate) struct Grid<'a> {
    pub(crate) tempo: &'a TempoMap,
    pub(crate) arr: &'a Arrangement,
    pub(crate) rate: f64,
    pub(crate) parts: &'a [(u64, u64)],
}

/// The lines `runs` play (GAME-15), told to `tell` in order: in each run that moves, each part it
/// plays from its start (where playing starts in one, where a move lands, and where the transport
/// plays on past a marker into the next, not where a loop wraps to the start of the part it plays),
/// then each bar line and each beat line, a bar line a beat line too, by the grid of GAME-11.
/// `now`, the part the transport played in after the last block, is kept up; `landed`, where in the
/// block a move landed. Never allocates.
pub(crate) fn lines_of(runs: &Runs, g: &Grid, landed: Option<u32>, now: &mut Option<usize>, tell: &mut dyn FnMut(Line)) {
    let Grid { tempo, arr, rate, parts } = *g;
    let part_at = |f: u64| parts.iter().position(|&(a, b)| a <= f && f < b);
    for run in runs.as_slice() {
        if !run.moving {
            *now = None;
            continue;
        }
        let (a, b) = (run.at, run.at + run.n as u64);
        let off = |f: u64| run.off + (f - a) as u32;
        let p = part_at(a);
        if let Some(i) = p.filter(|_| p != *now || landed == Some(run.off)) {
            tell(Line { off: run.off, kind: LineKind::Part(i) });
        }
        // The parts it plays on into after its first frame, and its lines, in the order of their
        // frames: a part before the lines at its frame.
        let after = |f: u64| parts.iter().map(|&(s, _)| s).filter(|&s| s > f && s < b).min();
        let mut next = after(a);
        m2_runtime::lines::grid(tempo, arr, rate, a, b, &mut |f, beat, bar| {
            while let Some(s) = next.filter(|&s| s <= f) {
                tell(Line { off: off(s), kind: LineKind::Part(part_at(s).unwrap_or_default()) });
                next = after(s);
            }
            line(tell, off(f), arr, beat, bar);
        });
        while let Some(s) = next {
            tell(Line { off: off(s), kind: LineKind::Part(part_at(s).unwrap_or_default()) });
            next = after(s);
        }
        *now = part_at(b - 1);
    }
}

/// Tell the line at `beat`: its bar first when it starts one, then its beat.
fn line(tell: &mut dyn FnMut(Line), off: u32, arr: &Arrangement, beat: f64, bar: bool) {
    if bar {
        tell(Line { off, kind: LineKind::Bar(arr.bar_at(beat).0 + 1) });
    }
    tell(Line { off, kind: LineKind::Beat(beat) });
}

/// The glides under way, and the value each value's cells were last set to (GAME-6): plain numbers,
/// so what a set does is tested without an engine.
#[derive(Default)]
struct Glides {
    /// The value each value's cells were last set to, by its first cell: where its next glide starts.
    held: HashMap<CellId, f64>,
    /// Each value's cells, and its glide.
    under_way: Vec<(Vec<CellId>, Glide)>,
}

impl Glides {
    /// Set one value's `cells` (its first holding `built` as built) to `value`: with `over` seconds
    /// above 0, a glide there at `rate`, from where the cells are, a glide under way included;
    /// else the value to write at the next block line. Either ends a glide under way.
    fn set(&mut self, cells: Vec<CellId>, built: f64, value: f64, over: f64, rate: f64) -> Option<f64> {
        let first = cells[0];
        let from = match self.under_way.iter().position(|(c, _)| c[0] == first) {
            Some(g) => self.under_way.remove(g).1.now(),
            None => self.held.get(&first).copied().unwrap_or(built),
        };
        self.held.insert(first, value);
        if over <= 0.0 {
            return Some(value);
        }
        self.under_way.push((cells, Glide::new(from, value, over, rate)));
        None
    }

    /// Each glide's step at the block line about to come, as `write(cells, value)`; a glide that
    /// arrived goes.
    fn step(&mut self, mut write: impl FnMut(&[CellId], f64)) {
        for (cells, g) in &mut self.under_way {
            if let Some(v) = g.next() {
                write(cells, v);
            }
        }
        self.under_way.retain(|(_, g)| !g.arrived());
    }
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;
