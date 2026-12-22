//! The monitor gain (MON-16): what the live engine plays, turned down for listening after every tap
//! and before the click. At 0 dB it changes no bit, it is never over 0 dB, and a sound's gain is
//! heard from the block line its sound is.

use super::cell::{framed, origin, step_const};
use super::live::{Rig, at_bpm, flat, live, with_notes};
use super::*;
use crate::engine::{CallbackStamp, Engine, Envelope, Msg, Retired};
use crate::monitor::{Flip, Turn};

/// A flip's ramp and a glide, in frames at [`SR`].
const FLIP: usize = 480;
const GLIDE: usize = 24_000;

/// Sine voices at their notes' pitches times a gain cell written at site 2.
fn ir(by: f64) -> Ir {
    framed(song(
        json!([
            {"id": "n", "op": "lane", "lane": "notes"},
            {"id": "v", "op": "poly", "events": "n", "voices": 4, "body": {"out": "amp", "nodes": [
                {"id": "p", "op": "lane", "lane": "pitch"}, {"id": "g", "op": "lane", "lane": "gate"},
                {"id": "hz", "op": "kernel", "kernel": "std:mtof", "inputs": {"pitch": "p"}},
                {"id": "o", "op": "kernel", "kernel": "std:sine", "inputs": {"freq": "hz"}},
                {"id": "amp", "op": "kernel", "kernel": "std:scale", "inputs": {"in": "o", "by": "g"}}]}},
            step_const("by", by, 2),
            {"id": "out", "op": "kernel", "kernel": "std:scale", "inputs": {"in": "v", "by": "by"}}]),
        "out",
        json!([{"key": "notes", "kind": "events<note>"}]),
    ))
}

/// One long note, and a second from `beat` on.
fn data(beat: Option<f64>) -> DataSet {
    let mut notes = vec![json!({"pitch": 69, "start": 0, "length": 64})];
    notes.extend(beat.map(|b| json!({"pitch": 81, "start": b, "length": 1})));
    with_notes(json!({"clips": [{"start": 0, "length": 64, "notes": notes}]}), at_bpm(120.0))
}

/// An engine playing the note from 0.
fn rig() -> Rig {
    let (ir, data) = (ir(0.5), data(None));
    let mut rig = Rig::of(&flat(&ir), &data, live(&ir, &data));
    rig.cmd(Cmd::Play);
    rig
}

/// What plays, in the plain engine: `frames` of it, with `change` sent after `at` frames.
fn plain(frames: usize, at: usize, change: impl FnOnce(&mut Rig)) -> Vec<[f32; 2]> {
    let mut r = rig();
    let mut out = r.run(at);
    change(&mut r);
    out.extend(r.run(frames - at));
    out
}

fn factor(db: f64) -> f32 {
    10f64.powf(db / 20.0) as f32
}

/// The gain of each frame of `x` against `of`, where `of` has sound.
fn gains(x: &[[f32; 2]], of: &[[f32; 2]]) -> Vec<Option<f32>> {
    x.iter().zip(of).map(|(x, o)| (o[0].abs() > 0.05).then(|| x[0] / o[0])).collect()
}

/// A straight line from `from` to `to` over `n` frames, ending on `to`, which stays.
fn line(from: f32, to: f32, n: usize, k: usize) -> f32 {
    if k + 1 >= n { to } else { from + (to - from) * ((k + 1) as f32 / n as f32) }
}

/// Every frame of `x` is `of`'s times the line, to within rounding, and the frames past it exactly.
fn on_the_line(x: &[[f32; 2]], of: &[[f32; 2]], from: f32, to: f32, n: usize) {
    for (k, g) in gains(x, of).into_iter().enumerate().take(n) {
        let want = line(from, to, n, k);
        assert!(g.is_none_or(|g| (g - want).abs() < 1e-3), "frame {k}: {g:?}, not {want}");
    }
    for (k, (x, o)) in x.iter().zip(of).enumerate().skip(n) {
        assert_eq!([x[0].to_bits(), x[1].to_bits()], [(o[0] * to).to_bits(), (o[1] * to).to_bits()], "frame {k} is at the gain exactly");
    }
}

// MON-16, RENDER-33: at 0 dB it changes no bit, whichever way it came: with the engine, with a new
// plan, alone, or with a flip; and once it is back at 0 dB, again none.
#[test]
fn at_0_db_it_changes_no_bit() {
    // The plan alone, as a render to a file runs it: no engine around it.
    let mut alone = live(&ir(0.5), &data(None));
    alone.set_transport(Transport::new(0, true));
    let mut want = vec![];
    while want.len() < SR as usize {
        want.extend_from_slice(alone.render_block(want.len() as u64).unwrap());
    }
    want.truncate(SR as usize);
    assert!(peak(&want) > 0.4);
    assert!(rig().run(SR as usize) == want, "with no gain at all");
    let mut with = rig();
    let mut r = live(&ir(0.5), &data(None));
    r.turn = Some(Turn::flip(0.0));
    with.e = Engine::with(Box::new(r));
    assert!(with.run(SR as usize) == want, "with the engine");
    let mut alone = rig();
    alone.send(Msg::Turn(Turn::glide(0.0)));
    assert!(alone.run(SR as usize) == want, "alone");
    let mut flipped = rig();
    let generation = flipped.e.current().unwrap().generation();
    flipped.send(Msg::Flip { generation, flip: Flip::default(), turn: Turn::flip(0.0) });
    assert!(flipped.run(SR as usize) == want, "with a flip");
    let mut back = rig();
    back.send(Msg::Turn(Turn::flip(-6.0)));
    back.run(BLOCK * 10);
    back.send(Msg::Turn(Turn::flip(0.0)));
    back.run(BLOCK * 10);
    assert_eq!(back.e.monitor(), 1.0);
    assert!(back.run(SR as usize - BLOCK * 20) == want[BLOCK * 20..], "and back at 0 dB");
}

// MON-16: a gain that comes alone glides there in a straight line over half a second; one that comes
// with its sound over 10 ms. Both end on it exactly, so what plays is what a file turned down by it
// holds.
#[test]
fn it_glides_over_half_a_second_and_flips_over_10_ms() {
    let of = plain(SR as usize, 0, |_| ());
    for (turn, n) in [(Turn::glide(-4.0), GLIDE), (Turn::flip(-4.0), FLIP)] {
        let mut r = rig();
        r.send(Msg::Turn(turn));
        on_the_line(&r.run(SR as usize), &of, 1.0, factor(-4.0), n);
        assert_eq!(r.e.monitor(), factor(-4.0));
    }
    // One that comes while another moves goes on from where it is: no jump.
    let mut r = rig();
    r.send(Msg::Turn(Turn::glide(-12.0)));
    r.run(BLOCK * 60);
    let mid = r.e.monitor();
    assert!(mid < 0.95 && mid > factor(-12.0), "on its way: {mid}");
    r.send(Msg::Turn(Turn::flip(0.0)));
    on_the_line(&r.run(BLOCK * 20), &of[BLOCK * 60..], mid, 1.0, FLIP);
}

// MON-16: never above 0 dB, and a number that is none is 0 dB: when in doubt, nothing is turned.
#[test]
fn it_never_turns_up() {
    let of = plain(SR as usize / 4, 0, |_| ());
    for db in [6.0, 0.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut r = rig();
        r.send(Msg::Turn(Turn::flip(db)));
        assert!(r.run(SR as usize / 4) == of, "{db} dB turns nothing");
        assert_eq!(Turn::glide(db).gain(), 1.0);
    }
}

// MON-16: before the metronome, which keeps its own level, and after every tap and meter, which keep
// reading the song's.
#[test]
fn the_click_and_the_meters_keep_their_level() {
    let run = |click: bool, db: f64| {
        let mut r = rig();
        r.e.set_click(click);
        r.send(Msg::Turn(Turn::flip(db)));
        r.run(SR as usize)
    };
    let (song, both, down) = (run(false, 0.0), run(true, 0.0), run(true, -12.0));
    for k in (FLIP..SR as usize).filter(|&k| k % 7 == 0) {
        let (click, want) = (both[k][0] - song[k][0], down[k][0] - song[k][0] * factor(-12.0));
        assert!((click - want).abs() < 1e-6, "frame {k}: the click is {click}, and {want} over a song turned down");
    }
    // What a tap on the output reads is what the plan rendered.
    let levels = |db: f64| {
        let (pk, owner) = (own_packages(), m2_plugins::Owner::discard());
        let mut r = Renderer::prepare(&flat(&ir(0.5)), &data(None), &pk, SR, &mut audio::Cache::default(), &owner, Basis::Fresh).unwrap();
        r.set_transport(Transport::new(0, false));
        r.tap(&[]).unwrap();
        let taps = r.info().taps.clone().unwrap();
        taps.watch(true);
        let mut rig = Rig::new(r);
        rig.cmd(Cmd::Play);
        rig.send(Msg::Turn(Turn::flip(db)));
        let mut read = vec![];
        for _ in 0..50 {
            rig.run(BLOCK);
            read.push(taps.take().out);
        }
        read
    };
    assert_eq!(levels(-12.0), levels(0.0));
}

// MON-16: a new plan's gain comes with it, from the block line it plays from: one that is refused
// changes nothing, and one that brings none leaves the gain as it is.
#[test]
fn a_new_plan_brings_its_gain() {
    let of = plain(SR as usize / 2, 0, |_| ());
    let pk = own_packages();
    let (flat, d) = (flat(&ir(0.5)), data(None));
    let mut r = rig();
    r.run(BLOCK * 40);
    let mut next = r.prepare(&flat, &d, &pk);
    next.turn = Some(Turn::flip(-3.0));
    r.send(Msg::Activate { renderer: Box::new(next) });
    on_the_line(&r.run(BLOCK * 40), &of[BLOCK * 40..], 1.0, factor(-3.0), FLIP);
    assert_eq!(r.e.activations(), 1);
    let next = r.prepare(&flat, &d, &pk);
    r.send(Msg::Activate { renderer: Box::new(next) });
    r.run(BLOCK * 20);
    assert_eq!((r.e.activations(), r.e.monitor()), (2, factor(-3.0)), "no gain with it: as it was");
    // Prepared against a plan that never played: refused whole, its gain too.
    let _never = r.prepare(&flat, &d, &pk);
    let mut stale = r.prepare(&flat, &d, &pk);
    stale.turn = Some(Turn::flip(0.0));
    r.send(Msg::Activate { renderer: Box::new(stale) });
    r.run(BLOCK * 20);
    assert_eq!((r.e.refused_activations(), r.e.monitor()), (1, factor(-3.0)));
    // A new engine starts at its sound's gain at once: nothing played before it to glide from.
    let mut first = live(&ir(0.5), &d);
    first.turn = Some(Turn::flip(-3.0));
    let mut r = Rig::new(first);
    r.cmd(Cmd::Play);
    on_the_line(&r.run(SR as usize / 2), &of, factor(-3.0), factor(-3.0), 0);
}

// MON-16: a flip that needs no new plan is one message: its values, its lanes and its gain are heard
// from one block line, and what it replaced leaves in one piece.
#[test]
fn a_flip_is_heard_whole_from_one_block_line() {
    let n = BLOCK * 100;
    let at = BLOCK * 30;
    // Its lane brings a note that starts on that very line.
    let lane = || Arc::new(notes_data(&data(Some(at as f64 / SR as f64 * 2.0)), "song", "notes", SR as f64));
    // The other side as two plain writes at one line: what the flip's sound must be.
    let other = plain(n, at, |r| {
        let cur = r.e.current().unwrap();
        let (generation, slots, by) = (cur.generation(), cur.cell_slots(), cur.cell_map().cells(&origin(2)).to_vec());
        slots.set(&by, 0.9, 1);
        r.send(Msg::SwapLane { generation, slot: 0, data: LaneSwap::Notes(lane()) });
    });
    let mut r = rig();
    let mut out = r.run(at);
    let cur = r.e.current().unwrap();
    let (generation, slots, by) = (cur.generation(), cur.cell_slots(), cur.cell_map().cells(&origin(2)).to_vec());
    slots.arm(&by, 0.9);
    let new = lane();
    let flip = Flip { cells: by.clone(), swaps: vec![(0, Some(LaneSwap::Notes(new.clone())))] };
    // Nothing of it is heard before its message comes.
    out.extend(r.run(BLOCK));
    let still = plain(at + BLOCK, 0, |_| ());
    assert!(out == still, "armed values wait for the message");
    let mut r2 = rig();
    let mut out = r2.run(at);
    let cur = r2.e.current().unwrap();
    let (generation2, slots) = (cur.generation(), cur.cell_slots());
    slots.arm(&by, 0.9);
    r2.send(Msg::Flip { generation: generation2, flip, turn: Turn::flip(-2.0) });
    out.extend(r2.run(n - at));
    assert!(out[..at] == other[..at]);
    on_the_line(&out[at..], &other[at..], 1.0, factor(-2.0), FLIP);
    match &r2.retired[..] {
        [Retired::Flip(f)] => assert!(matches!(&f.swaps[..], [(0, Some(LaneSwap::Notes(old)))] if !Arc::ptr_eq(old, &new))),
        _ => panic!("one thing leaves, the flip with the lanes it replaced: {}", r2.retired.len()),
    }
    // One for another plan changes nothing, its gain with it.
    let mut r3 = rig();
    r3.run(at);
    r3.send(Msg::Flip {
        generation: generation + 1_000_000,
        flip: Flip { cells: by, swaps: vec![(0, Some(LaneSwap::Notes(lane())))] },
        turn: Turn::flip(-2.0),
    });
    let after = r3.run(n - at);
    assert!(after == plain(n, 0, |_| ())[at..]);
    assert_eq!((r3.e.monitor(), r3.retired.len()), (1.0, 1));
}

// RENDER-22, MON-16: the latest write to a value wins, also over a flip that waits: what a drag or a
// page wrote after it was armed is what is heard.
#[test]
fn a_write_after_a_flip_was_armed_wins() {
    let mut r = rig();
    r.run(BLOCK * 10);
    let cur = r.e.current().unwrap();
    let (generation, slots, by) = (cur.generation(), cur.cell_slots(), cur.cell_map().cells(&origin(2)).to_vec());
    slots.arm(&by, 0.9);
    slots.set(&by, 0.25, 1);
    r.run(BLOCK);
    r.send(Msg::Flip { generation, flip: Flip { cells: by.clone(), swaps: vec![] }, turn: Turn::flip(0.0) });
    r.run(BLOCK);
    assert_eq!(r.e.current().unwrap().cell_value(by[0]), Some(0.25));
}

// MON-16: alone, it is in order behind what was sent before it: behind an activation that waits for
// the window before it, so it never lands on the plan before the one it was meant for.
#[test]
fn a_gain_alone_waits_its_turn() {
    let pk = own_packages();
    let d = data(None);
    let mut r = rig();
    r.run(BLOCK * 10);
    // Two edits one after the other: the second waits for the first's window.
    for by in [0.6, 0.7] {
        let mut edited = ir(0.5);
        edited.modules[0].nodes.push(
            serde_json::from_value(
                json!({"id": format!("d{}", (by * 10.0) as u32), "op": "kernel", "kernel": "@m2/effects:delay", "inputs": {"in": "out"}}),
            )
            .unwrap(),
        );
        edited.modules[0].exports.insert("out".into(), format!("d{}", (by * 10.0) as u32));
        let next = r.prepare(&flat(&edited), &d, &pk);
        r.send(Msg::Activate { renderer: Box::new(next) });
    }
    r.send(Msg::Turn(Turn::flip(-6.0)));
    r.run(BLOCK);
    assert_eq!((r.e.activations(), r.e.monitor()), (1, 1.0), "the second waits, and the gain behind it");
    r.run(BLOCK * 20);
    assert_eq!((r.e.activations(), r.e.monitor()), (2, factor(-6.0)));
}

// MON-16, RENDER-6a: with nothing sounding there is nothing to glide: held, idle or with no song, the
// gain is where it goes, so a song never starts in the middle of one.
#[test]
fn a_silent_engine_goes_there_at_once() {
    let mut r = Rig::new(live(&ir(0.5), &data(None)));
    r.run(BLOCK * 20);
    assert!(r.e.is_idle());
    r.send(Msg::Turn(Turn::glide(-6.0)));
    r.run(BLOCK * 20);
    assert!(r.e.is_idle());
    assert_eq!(r.e.monitor(), factor(-6.0), "idle");
    let mut r = rig();
    r.run(BLOCK);
    r.send(Msg::Turn(Turn::glide(-6.0)));
    r.send(Msg::Hold(true));
    r.run(BLOCK * 10);
    assert!(r.e.is_held());
    assert_eq!(r.e.monitor(), factor(-6.0), "held");
    let mut e = Engine::new(SR);
    let mut inbox = Some(Envelope { seq: 1, msg: Msg::Turn(Turn::glide(-6.0)) });
    e.process(&mut [[0.0; 2]; BLOCK], &mut || inbox.take(), &mut |_| Ok(()), CallbackStamp::default());
    assert_eq!(e.monitor(), factor(-6.0), "no song");
}
