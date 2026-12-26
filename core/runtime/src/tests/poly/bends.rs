//! A note's bend as its voice plays it (RENDER-44): in one voice of many and in a one-note pool, live
//! as exported, with each row of the order one sample's events come in, in blocks of 1, 7, 64 and
//! 128 frames. The probe here plays the pitch of the one note a test hears, written at velocity 1 and
//! the others at 0, and goes on after its Off as a release does, until its voice is taken.

use super::*;
use crate::event::Expression;

/// The frames asked for at a time: one, a few, half a block and a whole one.
const SIZES: [usize; 4] = [1, 7, 64, 128];

/// Frames between two places every one of [`SIZES`] stops at, where a test may send a message.
const STOPS: usize = 7 * BLOCK;

/// A poly over the notes lane, its options `opts`: on the left the note's `field` as its velocity
/// scales it, through its release; on the right its gate, scaled the same.
fn heard(opts: Value, field: &str) -> Flat {
    heard_on("notes", opts, field)
}

/// [`heard`], over lane `lane`: `notes`, or `other`.
fn heard_on(lane: &str, opts: Value, field: &str) -> Flat {
    let mut v = json!({"id": "v", "op": "poly", "events": "n", "voices": 1, "body": {"out": "o", "nodes": [
        {"id": "f", "op": "lane", "lane": field},
        {"id": "g", "op": "lane", "lane": "gate"},
        {"id": "v", "op": "lane", "lane": "velocity"},
        {"id": "fv", "op": "kernel", "kernel": "std:scale", "inputs": {"in": "f", "by": "v"}},
        {"id": "gv", "op": "kernel", "kernel": "std:scale", "inputs": {"in": "g", "by": "v"}},
        {"id": "o", "op": "kernel", "kernel": "@test/t:probe", "inputs": {"a": "fv", "b": "gv"}}]}});
    v.as_object_mut().unwrap().extend(opts.as_object().unwrap().clone());
    let gl = json!({"id": "gl", "op": "const", "value": 0.01, "unit": "seconds"});
    let lanes = json!([{"key": "notes", "kind": "events<note>"}, {"key": "other", "kind": "events<note>"}]);
    let ir = song(json!([{"id": "n", "op": "lane", "lane": lane}, gl, v]), "v", lanes);
    check(&ir, &packages()).unwrap_or_else(|e| panic!("{e:?}"))
}

/// [`heard`], the note's pitch, in `voices` voices.
fn voices(n: usize) -> Flat {
    heard(json!({"voices": n}), "pitch")
}

/// [`heard`], the note's pitch, in a pool of one note at a time in `mode`, with a glide of 10 ms.
fn one_note(mode: &str) -> Flat {
    one_note_on("notes", mode)
}

/// [`one_note`], over lane `lane`.
fn one_note_on(lane: &str, mode: &str) -> Flat {
    heard_on(lane, json!({"alloc": {"mode": mode, "retrigger": false}, "glide": "gl"}), "pitch")
}

/// The frames of the glide of [`one_note`].
const GLIDE: usize = 480;

/// A note as a test writes it: its pitch, start and length in beats, and its bend's points.
type Bent<'a> = (f64, f64, f64, &'a [(f64, f64)]);

/// `ns` at `bpm`, the note at `heard` the one the probe plays.
fn written_at(bpm: f64, ns: &[Bent], heard: usize) -> DataSet {
    let note = |(i, &(p, s, l, b)): (usize, &Bent)| json!({"pitch": p, "start": s, "length": l, "velocity": (i == heard) as u8, "bend": b});
    let ns: Vec<Value> = ns.iter().enumerate().map(note).collect();
    with_notes(json!({"clips": [{"id": "c", "start": 0, "length": 16, "notes": ns}]}), at_bpm(bpm))
}

/// [`written_at`] 120 bpm.
fn written(ns: &[Bent], heard: usize) -> DataSet {
    written_at(120.0, ns, heard)
}

/// The message a test sends while it plays, at each frame it names: a multiple of [`STOPS`].
type Acts<'a> = &'a [(usize, &'a dyn Fn(&mut Rig, u64) -> u64)];

/// `f` over `data` live from 0 for `frames`, asked for `size` at a time, doing `acts`.
fn live(f: &Flat, data: &DataSet, frames: usize, size: usize, acts: Acts) -> Vec<[f32; 2]> {
    let (mut rig, g) = live_rig(f, data);
    let mut out = vec![];
    while out.len() < frames {
        for (_, act) in acts.iter().filter(|a| a.0 == out.len()) {
            act(&mut rig, g);
        }
        out.extend(rig.run(size.min(frames - out.len())));
    }
    out
}

/// `f` over `data` exported for `frames`, asked for `size` at a time.
fn export(f: &Flat, data: &DataSet, frames: usize, size: usize) -> Vec<[f32; 2]> {
    let mut r = Renderer::new(f, data, &packages(), SR).unwrap();
    let mut out = vec![[0.0; 2]; frames];
    out.chunks_mut(size).for_each(|c| r.process(c).unwrap());
    out
}

/// What `f` plays over `data` for `frames`: the same bits live in every one of [`SIZES`], and
/// exported in each.
fn same_in_every_size(f: &Flat, data: &DataSet, frames: usize) -> Vec<[f32; 2]> {
    let out = export(f, data, frames, BLOCK);
    for size in SIZES {
        assert!(export(f, data, frames, size) == out, "exported {size} frames at a time");
        assert!(live(f, data, frames, size, &[]) == out, "live, {size} frames at a time");
    }
    out
}

/// What `f` plays live over `data` for `frames` with `acts`: the same bits in every one of [`SIZES`].
fn acted(f: &Flat, data: &DataSet, frames: usize, acts: Acts) -> Vec<[f32; 2]> {
    assert!(acts.iter().all(|a| a.0 % STOPS == 0), "a message every size sends in the same place");
    let out = live(f, data, frames, BLOCK, acts);
    for size in SIZES {
        assert!(live(f, data, frames, size, acts) == out, "{size} frames at a time");
    }
    out
}

/// `pitch` bent as RENDER-44 says: `k` frames into a line of `n` from `from` to `to`.
fn on_line(pitch: f32, (from, to): (f32, f32), k: usize, n: usize) -> f32 {
    let (from, to) = (from as f64, to as f64);
    pitch + if k >= n { to as f32 } else { (from + (to - from) * k as f64 / n as f64) as f32 }
}

/// Every frame of `range` plays what `want` says for it.
#[track_caller]
fn plays(out: &[[f32; 2]], range: std::ops::Range<usize>, want: impl Fn(usize) -> f32) {
    for i in range {
        assert_eq!(out[i][0], want(i), "frame {i}");
    }
}

/// Every frame of `range` plays within `off` of what `want` says for it.
#[track_caller]
fn plays_near(out: &[[f32; 2]], range: std::ops::Range<usize>, off: f32, want: impl Fn(usize) -> f32) {
    for i in range {
        assert!((out[i][0] - want(i)).abs() < off, "frame {i}: {}, not {}", out[i][0], want(i));
    }
}

/// The lane `notes` swapped for `data`'s, as an edit sends it (RENDER-26).
fn swap(rig: &mut Rig, data: &DataSet) -> u64 {
    let generation = rig.e.current().unwrap().generation();
    let data = LaneSwap::Notes(Arc::new(notes_data(data, "song", "notes", SR as f64)));
    rig.send(Msg::SwapLane { generation, slot: 0, data })
}

/// `f` over `data` put in place of what plays, as a change of the song's code or tempo is.
fn moved(rig: &mut Rig, f: &Flat, data: &DataSet) -> u64 {
    let renderer = Box::new(rig.prepare(f, data, &packages()));
    rig.send(Msg::Activate { renderer })
}

// RENDER-44, the design's test 1: two notes for one beat, A4 bent down over its last quarter and C5
// not. A4 is at its written pitch to the frame its line starts on, on the line at every frame after it,
// and exactly at its end where the note ends; its release stays there. C5 plays the bits it plays with
// nothing bent beside it.
#[test]
fn one_note_of_a_chord_bends() {
    let a4: Bent = (69.0, 0.0, 1.0, &[(0.76, 0.0), (1.0, -0.7)]);
    let c5: Bent = (72.0, 0.0, 1.0, &[]);
    let two = voices(2);
    let out = same_in_every_size(&two, &written(&[a4, c5], 0), 30_000);
    plays(&out, 0..18_241, |_| 69.0);
    plays(&out, 18_240..24_000, |i| on_line(69.0, (0.0, -0.7), i - 18_240, 5_760));
    plays(&out, 24_000..30_000, |_| 69.0 - 0.7);
    assert!(out[..24_000].iter().all(|f| f[1] == 1.0) && out[24_000..].iter().all(|f| f[1] == 0.0), "its gate is as it was");
    let c = same_in_every_size(&two, &written(&[a4, c5], 1), 30_000);
    plays(&c, 0..30_000, |_| 72.0);
    assert!(c == export(&two, &written(&[(69.0, 0.0, 1.0, &[]), c5], 1), 30_000, BLOCK), "C5's bits");
}

/// The frequency of the left of `out`, which starts at `from`, from its rising zero crossings.
fn hertz(out: &[[f32; 2]]) -> f64 {
    let ups: Vec<f64> = (1..out.len())
        .filter(|&i| out[i - 1][0] < 0.0 && out[i][0] >= 0.0)
        .map(|i| i as f64 - out[i][0] as f64 / (out[i][0] - out[i - 1][0]) as f64)
        .collect();
    (ups.len() - 1) as f64 / (ups[ups.len() - 1] - ups[0]) * SR as f64
}

// RENDER-44, the design's test 2: what is heard is in tune. A sine on A4, bent down 70 cents early and
// held there, sounds at 422.6 Hz, and C5 beside it at 523.3 Hz, each within a cent.
#[test]
fn a_bent_sine_is_in_tune() {
    let ir = song(
        json!([{"id": "n", "op": "lane", "lane": "notes"},
            {"id": "v", "op": "poly", "events": "n", "voices": 2, "body": {"out": "o", "nodes": [
                {"id": "p", "op": "lane", "lane": "pitch"},
                {"id": "v", "op": "lane", "lane": "velocity"},
                {"id": "hz", "op": "kernel", "kernel": "std:mtof", "inputs": {"pitch": "p"}},
                {"id": "s", "op": "kernel", "kernel": "std:sine", "inputs": {"freq": "hz"}},
                {"id": "o", "op": "kernel", "kernel": "std:scale", "inputs": {"in": "s", "by": "v"}}]}}]),
        "v",
        json!([{"key": "notes", "kind": "events<note>"}]),
    );
    let f = check(&ir, &packages()).unwrap_or_else(|e| panic!("{e:?}"));
    let ns: [Bent; 2] = [(69.0, 0.0, 4.0, &[(0.25, 0.0), (0.5, -0.7)]), (72.0, 0.0, 4.0, &[])];
    for (heard, want) in [(0, 440.0 * 2f64.powf(-0.7 / 12.0)), (1, 440.0 * 2f64.powf(3.0 / 12.0))] {
        let out = export(&f, &written(&ns, heard), at(4.0), BLOCK);
        let hz = hertz(&out[at(1.0)..at(3.9)]);
        assert!((1200.0 * (hz / want).log2()).abs() < 1.0, "note {heard}: {hz} Hz, not {want}");
    }
}

// RENDER-44, the design's test 3: three notes of a chord bend at once, each its own way: one falls 70
// cents, one scoops up from a semitone below, one shakes a quarter of a semitone either side. Each
// plays the bits it plays alone.
#[test]
fn each_note_of_a_chord_bends_as_it_does_alone() {
    let shake: Vec<(f64, f64)> = (0..16).map(|i| (i as f64 / 16.0, [0.0, 0.25, 0.0, -0.25][i % 4])).collect();
    let chord: [Bent; 3] =
        [(57.0, 0.0, 1.0, &[(0.5, 0.0), (1.0, -0.7)]), (60.0, 0.0, 1.0, &[(0.0, -1.0), (0.25, 0.0)]), (64.0, 0.0, 1.0, &shake)];
    let f = voices(3);
    for i in 0..3 {
        let together = same_in_every_size(&f, &written(&chord, i), at(1.25));
        assert!(together == export(&f, &written(&chord[i..=i], 0), at(1.25), BLOCK), "note {i} is as it is alone");
        assert!(together[..at(1.0)].iter().any(|s| s[0] != chord[i].0 as f32), "note {i} bends");
    }
    let scoop = export(&f, &written(&chord, 1), at(1.25), BLOCK);
    plays(&scoop, 0..at(1.0), |k| on_line(60.0, (-1.0, 0.0), k, at(0.25)));
}

// RENDER-44: a note's `bend` is the wheel's and its own: 2 and 1, on its pitch too; and with neither, 0.
#[test]
fn a_notes_bend_field_is_the_wheels_and_its_own() {
    let data = written(&[(60.0, 0.0, 1.0, &[(0.0, 1.0)])], 0);
    let wheel_up: Acts = &[(0, &|rig, g| rig.send(wheel(g, [0xE0, 0x7F, 0x7F])))];
    let one = json!({"alloc": {"mode": "legato", "retrigger": false}, "glide": "gl"});
    for opts in [json!({"voices": 2}), one] {
        for (f, own, both) in [(gated(opts.clone(), "bend"), 1.0, 3.0), (heard(opts.clone(), "pitch"), 61.0, 63.0)] {
            plays(&same_in_every_size(&f, &data, 12_000), 0..12_000, |_| own);
            plays(&acted(&f, &data, 12_000, wheel_up), 0..12_000, |_| both);
        }
    }
}

// RENDER-44, the design's 3.5 and its test 4h: each row of the order one sample's events come in that
// the notes alone make, in every size: what the note heard plays, from its first frame to its release.
#[test]
fn every_row_of_the_order_in_every_block_size() {
    let end = 12_800;
    let line = end as f64 / BEAT as f64;
    let f = voices(4);
    let play = |ns: &[Bent], heard: usize| same_in_every_size(&f, &written(ns, heard), 24_000);
    // Starts bent: at its first frame it is there.
    let out = play(&[(60.0, 0.25, 0.5, &[(0.0, -1.0)])], 0);
    plays(&out, 6_000..24_000, |_| 59.0);
    // Starts bent and moving, from below and from its own pitch.
    let out = play(&[(60.0, 0.25, 0.5, &[(0.0, -1.0), (0.25, 0.0)])], 0);
    plays(&out, 6_000..24_000, |i| on_line(60.0, (-1.0, 0.0), i - 6_000, 6_000));
    let out = play(&[(60.0, 0.25, 0.5, &[(0.0, 0.0), (0.25, 2.0)])], 0);
    plays(&out, 6_000..24_000, |i| on_line(60.0, (0.0, 2.0), i - 6_000, 6_000));
    // Struck again where it ends: the old note's release keeps its bend, and the new one has its own,
    // or none.
    let again: [Bent; 2] = [(60.0, 0.0, 0.5, &[(0.0, 0.0), (1.0, 2.0)]), (60.0, 0.5, 0.25, &[])];
    let out = play(&again, 0);
    plays(&out, 0..12_000, |i| on_line(60.0, (0.0, 2.0), i, 24_000));
    plays(&out, 12_000..24_000, |_| 61.0);
    plays(&play(&again, 1), 12_000..24_000, |_| 60.0);
    let out = play(&[again[0], (60.0, 0.5, 0.25, &[(0.0, -1.0)])], 1);
    plays(&out, 12_000..24_000, |_| 59.0);
    // Two notes on one key at one time, each with its own bend.
    let pair: [Bent; 2] = [(60.0, 0.25, 0.5, &[(0.0, -1.0)]), (60.0, 0.25, 0.5, &[(0.0, 1.0), (0.5, 3.0)])];
    plays(&play(&pair, 0), 6_000..24_000, |_| 59.0);
    plays(&play(&pair, 1), 6_000..24_000, |i| on_line(60.0, (1.0, 3.0), i - 6_000, 12_000));
    // A line that ends where the note does: its release holds the line's exact end.
    let out = play(&[(60.0, 0.0, 0.3, &[(0.0, 0.0), (0.3, 0.7)])], 0);
    plays(&out, 0..24_000, |i| on_line(60.0, (0.0, 0.7), i, 7_200));
    // A step where the note ends is never heard: its release holds the bend before the step.
    let out = play(&[(60.0, 0.0, 0.3, &[(0.1, 0.0), (0.2, 1.0), (0.3, 1.0), (0.3, 5.0)])], 0);
    plays(&out, 4_800..24_000, |_| 61.0);
    // A step in the middle, and points so close they fall on one frame: there, one jump to the last.
    for step in [[(0.1, 0.0), (0.1, 1.0), (0.1, 2.0)], [(0.1, 0.0), (0.1 + 1e-7, 1.0), (0.1 + 2e-7, 2.0)]] {
        let out = play(&[(60.0, 0.0, 0.3, &step)], 0);
        plays(&out, 0..2_400, |_| 60.0);
        plays(&out, 2_400..24_000, |_| 62.0);
    }
    // A note that ends exactly where two blocks meet, while it bends.
    assert_eq!(end % BLOCK, 0);
    let out = play(&[(60.0, 0.0, line, &[(0.0, 0.0), (2.0 * line, 2.0)])], 0);
    plays(&out, 0..end, |i| on_line(60.0, (0.0, 2.0), i, 2 * end));
    plays(&out, end..24_000, |_| 61.0);
    // And one struck, bent and let go inside one block.
    let (from, len) = (2.0 * BLOCK as f64 + 24.0, 48.0);
    let short: Bent = (60.0, from / BEAT as f64, len / BEAT as f64, &[(0.0, 0.0), (2.0 * len / BEAT as f64, 2.0)]);
    let out = play(&[short], 0);
    plays(&out, 280..328, |i| on_line(60.0, (0.0, 2.0), i - 280, 96));
    plays(&out, 328..24_000, |_| 61.0);
}

// RENDER-44, 3.5: a seek or a Stop ends the notes sounding, and moves no bend of theirs: each stays
// where it was as its release rings; and a note that starts after it has its own.
#[test]
fn a_seek_or_a_stop_leaves_a_release_where_it_bent() {
    let data = written(&[(60.0, 0.0, 4.0, &[(0.0, 0.0), (2.0, 2.0)])], 0);
    let f = voices(1);
    let here = 14 * STOPS;
    let bend = |i: usize| on_line(60.0, (0.0, 2.0), i, 48_000);
    for cmd in [Cmd::Stop, Cmd::Seek(8.0)] {
        let out = acted(&f, &data, 24_080, &[(here, &|rig, _| rig.cmd(cmd))]);
        plays(&out, 0..here, bend);
        plays(&out, here..24_080, |_| bend(here));
    }
    let out = acted(&f, &data, 24_080, &[(here, &|rig, _| rig.cmd(Cmd::Seek(0.0)))]);
    plays(&out, here..24_080, |i| bend(i - here));
}

// RENDER-44, the design's test 4f: a loop goes round three times: each time the note ends at the wrap
// and starts again with its bend from the top. A loop that starts inside a bent note starts nothing:
// the note was played before it.
#[test]
fn a_loop_plays_a_bend_from_the_top_each_time() {
    let data = written(&[(60.0, 0.25, 1.0, &[(0.0, -1.0), (1.0, 1.0)])], 0);
    let f = voices(1);
    let bend = |i: usize| on_line(60.0, (-1.0, 1.0), i, 24_000);
    let looped =
        |from: f64| -> Vec<[f32; 2]> { acted(&f, &data, at(3.0), &[(0, &move |rig: &mut Rig, _| rig.cmd(Cmd::Loop(Some((from, 1.0)))))]) };
    let out = looped(0.0);
    for pass in 0..3 {
        let on = pass * BEAT + 6_000;
        plays(&out, on..(pass + 1) * BEAT, |i| bend(i - on));
        // Its release, until it starts again.
        plays(&out, (pass + 1) * BEAT..((pass + 1) * BEAT + 6_000).min(at(3.0)), |_| bend(18_000));
        assert!(open(&out, on..(pass + 1) * BEAT), "sounding");
    }
    let out = looped(0.5);
    plays(&out, 6_000..24_000, |i| bend(i - 6_000));
    plays(&out, 24_000..at(3.0), |_| bend(18_000));
    assert!(out[24_000..].iter().all(|s| s[1] == 0.0), "it never starts again");
}

// RENDER-44, the design's tests 4a and 4b: a note that overlaps another on its own key bends alone, and
// the first one's end leaves it as it is.
#[test]
fn notes_that_overlap_on_one_key_bend_apart() {
    let ns: [Bent; 2] = [(60.0, 0.0, 0.75, &[(0.0, 0.0), (1.5, 3.0)]), (60.0, 0.5, 1.0, &[(0.0, 0.0), (1.0, -2.0)])];
    let f = voices(2);
    let out = same_in_every_size(&f, &written(&ns, 0), 48_000);
    plays(&out, 0..18_000, |i| on_line(60.0, (0.0, 3.0), i, 36_000));
    plays(&out, 18_000..48_000, |_| 61.5);
    let out = same_in_every_size(&f, &written(&ns, 1), 48_000);
    plays(&out, 12_000..48_000, |i| on_line(60.0, (0.0, -2.0), i - 12_000, 24_000));
}

// RENDER-44, the design's test 4c: a third note over two bent ones, in two voices. The voice taken plays
// the new note at its own pitch from its first frame; the bent note it played is gone, and the other
// bends on. With `"none"` the third isn't played, and both bend on.
#[test]
fn a_taken_voice_starts_without_the_old_bend() {
    let line: &[(f64, f64)] = &[(0.0, 1.0), (2.0, 3.0)];
    let ns: [Bent; 3] = [(70.0, 0.0, 2.0, line), (40.0, 0.25, 2.0, line), (50.0, 0.5, 2.0, &[])];
    let bent = |pitch: f32, from: usize| move |i: usize| on_line(pitch, (1.0, 3.0), i - from, 48_000);
    for (steal, taken) in [("oldest", Some(0)), ("quietest", None), ("none", None)] {
        let f = heard(json!({"voices": 2, "alloc": {"steal": steal}}), "pitch");
        let out: Vec<_> = (0..3).map(|i| same_in_every_size(&f, &written(&ns, i), 36_000)).collect();
        // The quietest is the one this render doesn't hear, so the one heard is never it.
        plays(&out[0], 0..12_000, bent(70.0, 0));
        plays(&out[0], 12_000..36_000, |i| if taken == Some(0) { 0.0 } else { bent(70.0, 0)(i) });
        plays(&out[1], 6_000..36_000, bent(40.0, 6_000));
        plays(&out[2], 12_000..36_000, |_| if steal == "none" { 0.0 } else { 50.0 });
    }
    // Its one voice is taken 24 frames before the first note's bend steps, in the same block.
    let ns: [Bent; 2] = [(70.0, 0.0, 2.0, &[(0.0, 1.0), (0.501, 1.0), (0.501, 3.0)]), (50.0, 0.5, 2.0, &[])];
    let [first, second] = [0, 1].map(|i| same_in_every_size(&voices(1), &written(&ns, i), 24_000));
    plays(&first, 0..12_000, |_| 71.0);
    plays(&first, 12_000..24_000, |_| 0.0);
    plays(&second, 12_000..24_000, |_| 50.0);
}

// RENDER-14: only a note's pitch plays: its pressure and its timbre have their place in the event and
// nothing sends them yet, and one that came would move no pitch, in a voice of many or a one-note pool.
#[test]
fn a_pressure_or_a_timbre_moves_no_pitch() {
    let events = |kind: Expression| {
        [
            Event::On { frame: 0, id: 7, pitch: 60.0, velocity: 1.0, from_pitch: None },
            Event::NoteExpression { frame: 10, id: 7, kind, value: 1.0, length: 100 },
        ]
    };
    let after = |kind: Expression| {
        let (mut own, mut out) = (crate::bend::Own::NONE, [0.0; BLOCK]);
        let bent = own.play(&events(kind), 7, 0, 0..BLOCK, &mut out).then_some(out[127]);
        let (mut mono, mut keys) = (crate::poly::Mono::new(SR as f64), crate::poly::KeyCounts::NONE);
        let alloc = m2_ir::Alloc { mode: m2_ir::Mode::Mono, ..Default::default() };
        mono.block(&events(kind), 0, &mut keys, &mut false, None, alloc);
        (bent, mono.cv.bent.then_some(mono.cv.bend[127]))
    };
    assert_eq!(after(Expression::Pitch), (Some(1.0), Some(1.0)));
    for kind in [Expression::Pressure, Expression::Timbre] {
        assert_eq!(after(kind), (None, None), "{kind:?}");
    }
}

// RENDER-44, RENDER-38, the design's test 4d: a note let go with the pedal down sounds on where its bend
// was when its key came up: it doesn't go on along its line. The pedal's lift moves nothing.
#[test]
fn a_note_the_pedal_holds_stays_where_it_was_let_go() {
    let data = written(&[(60.0, 0.0, 0.5, &[(0.0, 0.0), (1.0, 2.0)])], 0);
    let lift = 24 * STOPS;
    let acts: Acts = &[(0, &|rig, g| rig.send(pedal(g, 127))), (lift, &|rig, g| rig.send(pedal(g, 0)))];
    let out = acted(&voices(2), &data, 24_080, acts);
    plays(&out, 0..12_000, |i| on_line(60.0, (0.0, 2.0), i, 24_000));
    plays(&out, 12_000..24_080, |_| 61.0);
    assert!(open(&out, 0..lift) && out[lift..].iter().all(|s| s[1] == 0.0), "the pedal holds it until its lift");
    for mode in ["legato", "mono"] {
        let out = acted(&one_note(mode), &data, 24_080, acts);
        plays(&out, 0..12_000, |i| on_line(60.0, (0.0, 2.0), i, 24_000));
        plays(&out, 12_000..24_080, |_| 61.0);
    }
}

// RENDER-44, the design's test 4e: a one-note pool's glide and its notes' bends add up. A slide starts
// from the pitch that sounded, bend and all, and ends on the new note's own; the held note's bend runs
// on under it, so the slide back ends where it would have been. Neither turn jumps.
#[test]
fn a_glide_and_a_bend_add_up() {
    let ns: [Bent; 2] = [(60.0, 0.0, 2.0, &[(0.0, 0.0), (1.0, 2.0)]), (64.0, 0.5, 0.25, &[(0.0, -1.0)])];
    let all_heard = |ns: &[Bent]| {
        let ns: Vec<Value> = ns.iter().map(|(p, s, l, b)| json!({"pitch": p, "start": s, "length": l, "velocity": 1, "bend": b})).collect();
        with_notes(json!({"clips": [{"id": "c", "start": 0, "length": 16, "notes": ns}]}), at_bpm(120.0))
    };
    let held = |i: usize| on_line(60.0, (0.0, 2.0), i, 24_000);
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    for mode in ["legato", "mono"] {
        let out = same_in_every_size(&one_note(mode), &all_heard(&ns), 48_000);
        plays(&out, 0..12_000, held);
        assert!(near(out[12_000][0], 61.0), "{mode}: the slide starts from the bent pitch: {}", out[12_000][0]);
        assert!(near(out[12_000 + GLIDE / 2][0], 62.0), "{mode}: halfway to 63: {}", out[12_000 + GLIDE / 2][0]);
        plays(&out, 12_000 + GLIDE..18_000, |_| 63.0);
        assert!(near(out[18_000][0], 63.0), "{mode}: the slide back starts where the top note was: {}", out[18_000][0]);
        plays(&out, 18_000 + GLIDE..48_000, held);
        let steps = out.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
        assert!(steps < 0.01, "{mode}: no jump: {steps}");
    }
    // `"mono"` slides from the note before though it has ended, from where its bend stopped.
    let apart: [Bent; 2] = [(60.0, 0.0, 0.5, &[(0.0, 0.0), (1.0, 2.0)]), (64.0, 1.0, 0.5, &[])];
    let out = same_in_every_size(&one_note("mono"), &all_heard(&apart), 36_000);
    plays(&out, 12_000..24_000, |_| 61.0);
    assert!(near(out[24_000][0], 61.0) && near(out[24_000 + GLIDE / 2][0], 62.5), "{} {}", out[24_000][0], out[24_000 + GLIDE / 2][0]);
    plays(&out, 24_000 + GLIDE..36_000, |_| 64.0);
    // Two notes on one key at one velocity, one bent: back to the other, its own pitch again.
    let same: [Bent; 2] = [(60.0, 0.0, 1.0, &[]), (60.0, 0.5, 0.25, &[(0.0, 1.0)])];
    let out = same_in_every_size(&one_note("legato"), &all_heard(&same), 24_000);
    plays(&out, 12_000 + GLIDE..18_000, |_| 61.0);
    assert!(near(out[18_000][0], 61.0), "from where it was: {}", out[18_000][0]);
    plays(&out, 18_000 + GLIDE..24_000, |_| 60.0);
}

// RENDER-44, RENDER-26, the design's test 4g: an edit that leaves a sounding note's bend as it was moves
// nothing, in the middle of its line and after it: the same notes again, another note's edit, and the
// note's own length, whose bend goes on as written.
#[test]
fn an_edit_elsewhere_moves_no_bend() {
    let line: &[(f64, f64)] = &[(0.0, 0.0), (0.7, 1.3), (1.1, -0.4)];
    let (note, other): (Bent, Bent) = ((60.0, 0.0, 2.0, line), (72.0, 0.25, 1.0, &[(0.0, 1.0), (1.0, 0.0)]));
    let before = written(&[note, other], 0);
    let edits: [(&str, DataSet); 5] = [
        ("nothing changed", before.clone()),
        ("another note's bend", written(&[note, (72.0, 0.25, 1.0, &[(0.0, -1.0), (0.5, 0.3)])], 0)),
        ("another note moved", written(&[note, (74.0, 1.5, 0.25, &[])], 0)),
        ("another note gone", written(&[note], 0)),
        ("a note more", written(&[note, other, (50.0, 0.1, 3.0, &[(0.0, 2.0)])], 0)),
    ];
    for f in [voices(4), one_note("legato")] {
        // A one-note pool plays the note alone, or it would play the other too.
        let mono = f.nodes.iter().any(|n| matches!(&n.op, FOp::Poly { alloc, .. } if alloc.mode != m2_ir::Mode::Poly));
        let before = if mono { written(&[note], 0) } else { before.clone() };
        let out = export(&f, &before, 48_160, BLOCK);
        plays(&out, 0..16_800, |i| on_line(60.0, (0.0, 1.3), i, 16_800));
        for (what, next) in if mono { &edits[..1] } else { &edits[..] } {
            let next = if mono { &before } else { next };
            for at in [12 * STOPS, 20 * STOPS, 40 * STOPS] {
                assert!(acted(&f, &before, 48_160, &[(at, &|rig, _| swap(rig, next))]) == out, "{what}, at {at}");
            }
        }
        // Its own length: the same bend, to its new end.
        let longer = written(&[(60.0, 0.0, 3.0, line)], 0);
        let shorter = written(&[(60.0, 0.0, 1.0, line)], 0);
        let whole = export(&f, &longer, 48_160, BLOCK);
        assert!(acted(&f, &shorter, 48_160, &[(12 * STOPS, &|rig, _| swap(rig, &longer))]) == whole, "longer");
        let cut = acted(&f, &longer, 48_160, &[(12 * STOPS, &|rig, _| swap(rig, &shorter))]);
        assert!(cut[..24_000] == whole[..24_000], "shorter, until its end");
        assert!(cut[24_000..].iter().all(|s| s[0] == whole[24_000][0] && s[1] == 0.0), "its release stays there");
    }
}

// RENDER-44, 3.5, the design's test 4g: an edit of a sounding note's own bend: at the edit's block it is
// where the new bend says, and from there on the new bend's line, exactly at its end; taken off, it is
// at its written pitch.
#[test]
fn an_edit_of_a_sounding_notes_bend_goes_to_the_new_one() {
    let with = |b| written(&[(60.0, 0.0, 2.0, b)], 0);
    let before = with(&[(0.0, 0.0), (1.0, 2.0)]);
    let old = |i: usize| on_line(60.0, (0.0, 2.0), i, 24_000);
    let here = 14 * STOPS;
    for f in [voices(2), one_note("legato")] {
        let edited = |next: &DataSet| acted(&f, &before, 48_160, &[(here, &|rig, _| swap(rig, next))]);
        // A line it is in the middle of.
        let out = edited(&with(&[(0.0, 3.0), (1.0, -1.0)]));
        plays(&out, 0..here, old);
        plays_near(&out, here..24_000, 1e-5, |i| on_line(60.0, (3.0, -1.0), i, 24_000));
        plays(&out, 24_000..48_160, |_| 59.0);
        // One that starts later, and is level until then.
        let out = edited(&with(&[(0.75, -1.0), (1.0, 1.0)]));
        plays(&out, here..18_000, |_| 59.0);
        plays(&out, 18_000..48_160, |i| on_line(60.0, (-1.0, 1.0), i - 18_000, 6_000));
        // Taken off.
        plays(&edited(&with(&[])), here..48_160, |_| 60.0);
    }
    // And a bend given to a note that had none.
    let out = acted(&voices(2), &with(&[]), 48_160, &[(here, &|rig, _| swap(rig, &before))]);
    plays(&out, 0..here, |_| 60.0);
    plays_near(&out, here..24_000, 1e-5, old);
    plays(&out, 24_000..48_160, |_| 62.0);
}

// RENDER-44, RENDER-29, the design's tests 4g and 9: the tempo changes while a note bends: its bend is at
// the same beat, so at the edit's block it goes on from where it was, at the new speed, and is exactly at
// its end where that beat now falls.
#[test]
fn a_tempo_change_keeps_a_bend_on_its_beat() {
    let at_tempo = |bpm| written_at(bpm, &[(60.0, 0.0, 2.0, &[(0.0, 0.0), (1.0, 2.0)])], 0);
    let (before, next) = (at_tempo(120.0), at_tempo(60.0));
    let here = 14 * STOPS;
    let f = voices(2);
    let out = acted(&f, &before, 48_160, &[(here, &|rig, _| moved(rig, &f, &next))]);
    plays(&out, 0..here, |i| on_line(60.0, (0.0, 2.0), i, 24_000));
    // It is 12 544 frames in at 120 bpm, 11 456 from the line's end: twice as many at 60.
    plays_near(&out, here..here + 22_912, 1e-4, |i| 60.0 + 2.0 * (here as f32 + (i - here) as f32 / 2.0) / 24_000.0);
    plays(&out, here + 22_912..48_160, |_| 62.0);
}

// RENDER-44, RENDER-16: a pool moved whole keeps the bends its notes are on, and the notes a pool that
// goes leaves ringing stay where they bent.
#[test]
fn a_pool_that_moves_keeps_its_bends() {
    let data = written(&[(60.0, 0.0, 2.0, &[(0.0, 0.0), (0.7, 1.3), (1.1, -0.4)])], 0);
    for f in [voices(2), one_note("legato")] {
        let out = export(&f, &data, 48_160, BLOCK);
        plays(&out, 0..16_800, |i| on_line(60.0, (0.0, 1.3), i, 16_800));
        assert!(acted(&f, &data, 48_160, &[(12 * STOPS, &|rig, _| moved(rig, &f, &data))]) == out, "kept, bit for bit");
    }
}

// RENDER-44, RENDER-26a: an instrument rewired to another lane lets go of the notes of the one it
// played: each stays where its bend was, in a voice of many and in a one-note pool.
#[test]
fn a_pool_that_reads_another_lane_leaves_its_notes_where_they_bent() {
    let data = written(&[(60.0, 0.0, 2.0, &[(0.0, 0.0), (2.0, 2.0)])], 0);
    let here = 14 * STOPS;
    let bend = |i: usize| on_line(60.0, (0.0, 2.0), i, 48_000);
    let on = |lane: &str| [heard_on(lane, json!({"voices": 1}), "pitch"), one_note_on(lane, "mono"), one_note_on(lane, "legato")];
    for (f, g) in on("notes").iter().zip(&on("other")) {
        let out = acted(f, &data, 24_080, &[(here, &|rig, _| moved(rig, g, &data))]);
        plays(&out, 0..here, bend);
        assert!(open(&out, 0..here) && out[here + 1..].iter().all(|s| s[1] == 0.0), "let go there");
        plays(&out, here..24_080, |_| bend(here));
    }
}
