//! A game's sound effects, natively (GAME-21, GAME-22): the sound bank fixture `bank` (jump, a coin
//! with two takes, and a hit, from std and music2's own packs), its takes listed, and each baked
//! alone: the whole song, through its mixer, with that clip alone, from the clip's start until it
//! falls silent. The browser suite `web-sfx` holds a page's bakes to `m2 bounce`'s bits.

mod common;

use std::sync::Arc;

use common::*;
use m2_ir::{Flat, Ir};
use m2_runtime::take::{self, Take};
use m2_runtime::{BLOCK, PackageSet, Renderer, View};
use m2_song::{DataSet, Project};

const BANK: &str = "core/session/tests/fixtures/bank";

/// A copy of fixture `rel`, with `files` (path, text) written over it, compiled: its IR, data,
/// packages and the view it was built with, kept with its folder.
struct Bank {
    ir: Ir,
    data: DataSet,
    packages: PackageSet,
    view: Arc<View>,
    _dir: Dropped,
}

struct Dropped(std::path::PathBuf);

impl Drop for Dropped {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn bank_with(rel: &str, files: &[(&str, &str)]) -> Bank {
    let dir = temp("bank");
    copy(&repo().join(rel), &dir);
    for (path, text) in files {
        std::fs::write(dir.join(path), text).unwrap();
    }
    let project = Project::open(&dir).unwrap_or_else(|d| panic!("{d:?}"));
    let mut packages = std_packages();
    let c = m2_session::compile(&project, &mut packages).unwrap_or_else(|d| panic!("{d:?}"));
    Bank { ir: c.ir.clone(), data: c.data.clone(), view: c.view.clone(), packages, _dir: Dropped(dir) }
}

impl Bank {
    /// The whole song, its mixer and all.
    fn song(&self) -> Flat {
        m2_ir::check(&self.ir, &*self.packages.viewing(&self.view)).unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn bake(&self, t: &Take) -> Vec<[f32; 2]> {
        take::bake(&self.song(), &self.data, &self.packages.viewing(&self.view), SR, t).unwrap()
    }

    /// `frames` frames of `flat` with `t`'s clip alone, rendered exactly from the song's start
    /// (RENDER-1), from the clip's start: what `m2 bounce --from` renders.
    fn exact(&self, flat: &Flat, t: &Take, frames: usize) -> Vec<[f32; 2]> {
        let alone = self.data.alone(&t.lane(), t.index);
        let mut r = Renderer::new(flat, &alone, &self.packages.viewing(&self.view), SR).unwrap();
        r.set_strict(false);
        r.seek(self.frame(t.start) as u64).unwrap();
        let mut out = vec![[0.0f32; 2]; frames];
        r.process(&mut out).unwrap();
        out
    }

    fn frame(&self, beat: f64) -> usize {
        (self.data.tempo().seconds_at(beat) * SR as f64).round() as usize
    }
}

fn silent(frames: &[[f32; 2]]) -> bool {
    frames.iter().all(|f| f[0].abs() < 1e-5 && f[1].abs() < 1e-5)
}

// GAME-21: each clip of each track's notes and audio lanes is a take, named by its track's key,
// its lane and its id; the tracks by key, the clips in their file's order.
#[test]
fn a_bank_lists_each_clip_as_a_take() {
    let b = bank_with(BANK, &[]);
    let got: Vec<(String, String, String, f64)> =
        take::takes(&b.ir, &b.data).into_iter().map(|t| (t.track, t.lane, t.clip, t.start)).collect();
    let want = [
        ("coin", "notes", "coin0001", 4.0),
        ("coin", "notes", "coin0002", 8.0),
        ("hit", "hits", "hit00001", 2.0),
        ("jump", "notes", "jump0001", 0.0),
    ];
    let want: Vec<(String, String, String, f64)> = want.iter().map(|&(a, b, c, d)| (a.into(), b.into(), c.into(), d)).collect();
    assert_eq!(got, want);

    // A clip without an id, or with one its lane has already, is named by its place.
    let lane = r#"{"clips": [
  {"start": 4, "length": 1, "notes": [{"pitch": "B5", "start": 0, "length": 0.1}]},
  {"id": "coin0002", "start": 8, "length": 1, "notes": [{"pitch": "C6", "start": 0, "length": 0.1}]},
  {"id": "coin0002", "start": 12, "length": 1, "notes": [{"pitch": "C6", "start": 0, "length": 0.1}]}
]}
"#;
    let b = bank_with(BANK, &[("data/coin/notes.json", lane)]);
    let coins: Vec<String> = take::takes(&b.ir, &b.data).into_iter().filter(|t| t.track == "coin").map(|t| t.clip).collect();
    assert_eq!(coins, ["#0", "coin0002", "#2"]);
}

// GAME-22: a take is what the app plays when only its clip sounds: the whole song, through its
// mixer, with that clip alone, started at the clip's start, until it falls silent by RENDER-6a's
// test: whole blocks, to the end of its last block that sounds, the 8 blocks after it silent. The
// fixture moves nothing before its notes, so each take is, bit for bit, the exact render of the
// song with that clip alone, from the clip's start (`m2 bounce --from`). The same bits every time.
#[test]
fn a_take_is_its_clip_alone_from_its_start_until_it_falls_silent() {
    let b = bank_with(BANK, &[]);
    for t in take::takes(&b.ir, &b.data) {
        let what = format!("{}/{}:{}", t.track, t.lane, t.clip);
        let baked = b.bake(&t);
        assert!(!baked.is_empty() && baked.len().is_multiple_of(BLOCK), "{what}: whole blocks, {} frames", baked.len());
        assert!(!silent(&baked[baked.len() - BLOCK..]), "{what}: its last block sounds");
        let exact = b.exact(&b.song(), &t, baked.len() + 8 * BLOCK);
        assert!(baked[..] == exact[..baked.len()], "{what}: the exact render of its clip alone, bit for bit");
        assert!(silent(&exact[baked.len()..]), "{what}: then 8 silent blocks");
        assert!(baked == b.bake(&t), "{what}: the same bits again");
    }
    let takes = take::takes(&b.ir, &b.data);
    let of = |track: &str| takes.iter().find(|t| t.track == track).unwrap();
    // The jump's two blips have silence between them, more than 8 blocks of it: its take goes on
    // through its clip to the second.
    let jump = b.bake(of("jump"));
    let gap = jump[..12_000].chunks(BLOCK).rev().take_while(|c| silent(c)).count();
    assert!(gap >= 8 && !silent(&jump[12_000..]), "the jump's gap is {gap} silent blocks, and its second blip is in the take");
    // The hit's note is 0.25 beats into its clip: the take starts at the clip, with 125 ms of silence.
    let hit = b.bake(of("hit"));
    assert!(silent(&hit[..6_000]) && !silent(&hit[6_000..6_000 + BLOCK]), "the hit's take starts at its clip's start");
    // The two coins are two sounds.
    let coins: Vec<Vec<[f32; 2]>> = takes.iter().filter(|t| t.track == "coin").map(|t| b.bake(t)).collect();
    assert!(coins[0] != coins[1], "two takes, two sounds");
    // The mixer reaches each take: the coin's channel is at -6 dB; at 0 dB its takes are 6 dB louder,
    // and the other sounds' the same.
    let song = std::fs::read_to_string(repo().join(BANK).join("song.ts")).unwrap();
    let at = "coin: { in: coin.out, db: db(-6) }";
    assert!(song.contains(at), "the fixture's song.ts writes {at}");
    let loud = bank_with(BANK, &[("song.ts", &song.replace(at, "coin: { in: coin.out, db: db(0) }"))]);
    for t in &takes {
        let (quiet, full) = (b.bake(t), loud.bake(t));
        let ratio = peak(&quiet) / peak(&full);
        match t.track.as_str() {
            "coin" => assert!((ratio - 10f32.powf(-6.0 / 20.0)).abs() < 1e-3, "{}: the coin's channel turns it down 6 dB: {ratio}", t.clip),
            _ => assert!(quiet == full, "{}: the coin's channel doesn't touch it", t.track),
        }
    }
}

/// The loudest sample.
fn peak(frames: &[[f32; 2]]) -> f32 {
    frames.iter().flat_map(|f| f.iter()).fold(0.0, |m, x| m.max(x.abs()))
}

// GAME-22: a take still sounding at 10 s ends there, faded out over its last 50 ms, as an export
// is: the layers fixture's pad holding a chord for 12 s.
#[test]
fn a_take_still_sounding_at_10_s_fades_out() {
    let chord = r#"{"clips": [
  {"id": "chord001", "start": 2, "length": 24, "notes": [
    {"pitch": "A2", "start": 0, "length": 24, "velocity": 0.7},
    {"pitch": "E3", "start": 0, "length": 24, "velocity": 0.7}
  ]}
]}
"#;
    let b = bank_with("core/session/tests/fixtures/layers", &[("data/pad/chords.json", chord)]);
    let takes = take::takes(&b.ir, &b.data);
    let pad = takes.iter().find(|t| t.track == "pad").unwrap();
    let baked = b.bake(pad);
    assert_eq!(baked.len(), 480_000, "10 s at 48 kHz");
    let mut want = b.exact(&b.song(), pad, 480_000);
    assert!(!silent(&want[480_000 - 2_400..]), "it still sounds at 10 s");
    m2_runtime::export::fade_out(&mut want, 2_400);
    assert!(baked == want, "faded out over its last 50 ms");
    assert_eq!(baked[479_999], [0.0, 0.0], "to 0");
}
