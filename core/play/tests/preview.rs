//! The app's game preview in the engine (GAME-61, GAME-63): a baked take added to the engine's
//! output from the block line where the engine reads it, over whatever the song plays, as a page
//! plays its buffer over its music; and the part lines a plan gets after its birth, which a move
//! at "end" lands on.

mod common;

use std::sync::Arc;

use common::*;
use m2_play::Player;
use m2_runtime::{At, BLOCK, Cmd};

const PARTS: &str = "core/session/tests/fixtures/parts";
const LINES: [f64; 4] = [0.0, 8.0, 16.0, 24.0];

/// `frames` frames of `song` live from a player opened stopped at 0 (with the parts' lines when
/// `lines`), `before(player, block, generation)` called before each block.
fn live(song: &Song, lines: bool, frames: usize, before: &mut dyn FnMut(&Player, usize, u64)) -> Vec<[f32; 2]> {
    let mut r = song.renderer();
    if lines {
        r.set_part_lines(LINES.to_vec());
    }
    let generation = r.generation();
    let (player, mut d) = Player::driven(song.rate);
    player.open(r).unwrap();
    let mut out = Vec::with_capacity(frames);
    let mut data = vec![0.0f32; 2 * BLOCK];
    while out.len() < frames {
        before(&player, out.len() / BLOCK, generation);
        d.fill(&mut data, 2);
        out.extend(data.chunks(2).map(|f| [f[0], f[1]]));
        drop(d.drain_retired());
    }
    out.truncate(frames);
    out
}

/// A take: a quarter second of a 440 Hz sine on both sides, at `level`.
fn tone(level: f32) -> Arc<[[f32; 2]]> {
    (0..SR as usize / 4)
        .map(|i| {
            let x = level * (i as f32 * 440.0 * std::f32::consts::TAU / SR as f32).sin();
            [x, x]
        })
        .collect()
}

/// `music` with `take` added from frame `from`, as the engine adds it: each sum in `f32`.
fn with_take(music: &[[f32; 2]], take: &[[f32; 2]], from: usize) -> Vec<[f32; 2]> {
    let mut out = music.to_vec();
    for (o, t) in out[from..].iter_mut().zip(take) {
        *o = [o[0] + t[0], o[1] + t[1]];
    }
    out
}

// GAME-63: a take sent before a block plays from that block's first frame, added to what the song
// plays there, sample for sample; a second one at once plays over it.
#[test]
fn a_take_is_added_to_the_output_from_its_block_line() {
    let song = fixture(PARTS);
    let n = SR as usize;
    let (a, b) = (tone(0.25), tone(0.125));
    let plain = live(&song, true, n, &mut |p, block, _| {
        if block == 0 {
            p.play();
        }
    });
    let heard = live(&song, true, n, &mut |p, block, _| match block {
        0 => p.play(),
        10 => {
            p.take(a.clone()).unwrap();
        }
        30 => {
            p.take(b.clone()).unwrap();
        }
        _ => {}
    });
    let want = with_take(&with_take(&plain, &a, 10 * BLOCK), &b, 30 * BLOCK);
    assert!(peak(&plain[10 * BLOCK..]) > 0.0, "the song plays under it");
    assert_eq!(first_diff(&heard, &want), None, "the song, then the take from block 10's first frame and the second from block 30's");
}

// GAME-63: a Stop leaves a take sounding (it isn't the music's), Stop All Sound ends it, and the
// engine plays a take's silent stretch and what comes after it, stopped, though 8 silent blocks
// would let it idle.
#[test]
fn a_stop_leaves_a_take_a_panic_ends_it_and_the_engine_never_idles_under_it() {
    let song = fixture(PARTS);
    let a = tone(0.25);
    let n = SR as usize / 2;
    let stopped = live(&song, true, n, &mut |p, block, _| match block {
        0 => p.play(),
        4 => p.stop(),
        8 => {
            p.take(a.clone()).unwrap();
        }
        _ => {}
    });
    let plain = live(&song, true, n, &mut |p, block, _| match block {
        0 => p.play(),
        4 => p.stop(),
        _ => {}
    });
    assert_eq!(first_diff(&stopped, &with_take(&plain, &a, 8 * BLOCK)), None, "stopped, the take plays whole over the tails");
    let panicked = live(&song, true, n, &mut |p, block, _| match block {
        8 => {
            p.take(a.clone()).unwrap();
        }
        20 => {
            p.panic().unwrap();
        }
        _ => {}
    });
    assert!(peak(&panicked[8 * BLOCK..20 * BLOCK]) > 0.2, "it played");
    assert_eq!(peak(&panicked[20 * BLOCK..]), 0.0, "Stop All Sound ended it at its block line");
    // A blip, 20 silent blocks, then another: the second plays on time though the song is silent.
    let mut gap = vec![[0.0f32; 2]; 22 * BLOCK];
    gap[..BLOCK].iter_mut().for_each(|f| *f = [0.5, 0.5]);
    gap[21 * BLOCK..].iter_mut().for_each(|f| *f = [0.25, 0.25]);
    let gap: Arc<[[f32; 2]]> = gap.into();
    let idle = live(&song, true, 80 * BLOCK, &mut |p, block, _| {
        if block == 40 {
            p.take(gap.clone()).unwrap();
        }
    });
    assert_eq!(peak(&idle[..40 * BLOCK]), 0.0, "stopped and silent before it");
    assert_eq!(first_diff(&idle[40 * BLOCK..62 * BLOCK], &gap), None, "both blips, the second 21 blocks on");
}

// GAME-63: up to 16 takes play at once; the 17th ends the oldest.
#[test]
fn the_seventeenth_take_ends_the_oldest() {
    let song = fixture(PARTS);
    let one: Arc<[[f32; 2]]> = vec![[0.001f32, 0.001]; SR as usize].into();
    let heard = live(&song, true, 20 * BLOCK, &mut |p, block, _| {
        if (1..=17).contains(&block) {
            p.take(one.clone()).unwrap();
        }
    });
    // Block k (1 to 16) adds a 16th take each; at block 17 the first ends as the 17th starts.
    let at = |block: usize| heard[block * BLOCK][0];
    assert!((at(16) - 0.016).abs() < 1e-6, "16 at once: {}", at(16));
    assert!((at(17) - 0.016).abs() < 1e-6, "still 16: {}", at(17));
}

// GAME-61: a plan born without the part lines gets them later, in order behind its activation, and
// a move at "end" with no loop lands on the next marker as it does with them from its birth.
#[test]
fn part_lines_sent_later_are_the_ones_a_move_at_end_lands_on() {
    let song = fixture(PARTS);
    let n = frame(17.0);
    let born = live(&song, true, n, &mut |p, block, _| match block {
        0 => p.play(),
        50 => p.transport(Cmd::To { start: 8.0, end: 16.0, at: At::End }).map(drop).unwrap(),
        _ => {}
    });
    let sent = live(&song, false, n, &mut |p, block, generation| match block {
        0 => {
            p.part_lines(generation, LINES.to_vec()).unwrap();
            p.play();
        }
        50 => p.transport(Cmd::To { start: 8.0, end: 16.0, at: At::End }).map(drop).unwrap(),
        _ => {}
    });
    let none = live(&song, false, n, &mut |p, block, _| match block {
        0 => p.play(),
        50 => p.transport(Cmd::To { start: 8.0, end: 16.0, at: At::End }).map(drop).unwrap(),
        _ => {}
    });
    assert_eq!(first_diff(&sent, &born), None, "the lines sent are the lines it was born with");
    assert!(first_diff(&none, &born).is_some(), "without them the move lands elsewhere");
}

// GAME-61: the player says where a move waits, and the loop it set once it landed.
#[test]
fn the_status_says_the_move_waiting_and_the_loop_it_set() {
    let song = fixture(PARTS);
    let mut seen = vec![];
    live(&song, true, frame(5.0), &mut |p, block, _| {
        match block {
            0 => p.play(),
            1 => p.transport(Cmd::To { start: 8.0, end: 16.0, at: At::Bar }).map(drop).unwrap(),
            _ => {}
        }
        let s = p.status();
        seen.push((s.waiting, s.looping));
    });
    assert_eq!(seen[1], (None, None), "nothing yet: the move is read at block 1's line");
    assert_eq!(seen[2], (Some(4.0), None), "waiting for bar line 4");
    assert_eq!(seen.last().unwrap(), &(None, Some((8.0, 16.0))), "landed: the fight loops");
}

/// Beat `b`'s frame at 70 BPM, by the notes' formula.
fn frame(b: f64) -> usize {
    (b * 60.0 / 70.0 * SR as f64).round() as usize
}
