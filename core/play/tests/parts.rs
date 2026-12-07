//! Music that follows a game (GAME-11 to GAME-14), through the player: `parts`, a song in three
//! parts (explore, fight and boss, 8 beats each at 70 BPM, so every line falls inside a block) and a
//! stinger track, `win`. A move to a part lands on its line's own frame as a loop's wrap does: the
//! same bits as a loop that wraps there; a stinger's first note on its line's frame. Each scenario a
//! page can play is recorded in `e2e/parts.sha256`, which the browser suite `web-parts` holds a
//! page to.

mod common;

use common::*;
use m2_play::Player;
use m2_runtime::{At, BLOCK, Cmd};

const PARTS: &str = "core/session/tests/fixtures/parts";
/// The parts' lines: each marker, and the last part's end.
const LINES: [f64; 4] = [0.0, 8.0, 16.0, 24.0];

/// Beat `b`'s frame at 70 BPM, by the notes' formula.
fn frame(b: f64) -> usize {
    (b * 60.0 / 70.0 * SR as f64).round() as usize
}

/// `frames` frames of `song` live, from a player opened stopped at 0, `before(player, block)`
/// called before each block, as a page's Worker gives its commands before the block they land in.
fn live(song: &Song, frames: usize, before: &mut dyn FnMut(&Player, usize, u64)) -> Vec<[f32; 2]> {
    let mut r = song.renderer();
    r.set_part_lines(LINES.to_vec());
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

fn to(player: &Player, start: f64, end: f64, at: At) {
    player.transport(Cmd::To { start, end, at }).unwrap();
}

/// The slot of track `track`'s notes lane in the song's plan.
fn slot_of(song: &Song, track: &str) -> u32 {
    song.renderer().lane_slots().iter().position(|l| l.module == track).unwrap() as u32
}

/// The `win` lane's slot.
fn win(song: &Song) -> u32 {
    slot_of(song, "win")
}

/// mulberry32 (GAME-14, GAME-24): a number in [0, 1) each call, from a 32-bit seed, as a page draws
/// a stinger's take.
fn mulberry32(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

// GAME-12: playing the fight (moved there while stopped, so it loops), a move back to explore at
// "beat", "bar" or "end" lands on that line's own frame, inside a block, as a loop does that wraps
// there: the same bits, through the jump and on until the explore's loop wraps.
#[test]
fn a_move_lands_on_its_line_as_a_loops_wrap() {
    let song = fixture(PARTS);
    for (at, line) in [(At::Beat, 9.0), (At::Bar, 12.0), (At::End, 16.0)] {
        assert!(!frame(line).is_multiple_of(BLOCK), "{line}: inside a block");
        let n = frame(line);
        let moved = live(&song, n, &mut |p, block, _| match block {
            0 => {
                to(p, 8.0, 16.0, At::Bar);
                p.play();
            }
            50 => to(p, 0.0, 8.0, at),
            _ => {}
        });
        let wrapped = live(&song, n, &mut |p, block, _| {
            if block == 0 {
                p.seek(8.0).unwrap();
                p.set_loop(Some((0.0, line))).unwrap();
                p.play();
            }
        });
        assert_eq!(first_diff(&moved, &wrapped), None, "{at:?}: the move is the wrap at beat {line}");
        let stayed = live(&song, n, &mut |p, block, _| {
            if block == 0 {
                to(p, 8.0, 16.0, At::Bar);
                p.play();
            }
        });
        let jump = frame(line) - frame(8.0);
        let differ = first_diff(&moved, &stayed).expect("it moved");
        assert!((jump..jump + 4).contains(&differ), "{at:?}: the same until the line's frame {jump}, then not: {differ}");
    }
}

// GAME-12: "now" is the next block line, as a seek and a loop there are; "end" with no loop is the
// next marker, and moving to the part that starts there plays on into it, with no jump, and loops
// it.
#[test]
fn now_is_the_block_line_and_end_is_the_next_marker() {
    let song = fixture(PARTS);
    let n = frame(10.0);
    let now = live(&song, n, &mut |p, block, _| match block {
        0 => p.play(),
        300 => to(p, 16.0, 24.0, At::Now),
        _ => {}
    });
    let sought = live(&song, n, &mut |p, block, _| match block {
        0 => p.play(),
        300 => {
            p.seek(16.0).unwrap();
            p.set_loop(Some((16.0, 24.0))).unwrap();
        }
        _ => {}
    });
    assert_eq!(first_diff(&now, &sought), None, "now: a seek and a loop at the next block line");
    let n = frame(17.0);
    let ended = live(&song, n, &mut |p, block, _| match block {
        0 => p.play(),
        50 => to(p, 8.0, 16.0, At::End),
        _ => {}
    });
    let plain = live(&song, n, &mut |p, block, _| {
        if block == 0 {
            p.play();
        }
    });
    let differ = first_diff(&ended, &plain).expect("the fight loops");
    assert!((frame(16.0)..frame(16.0) + 4).contains(&differ), "into the fight with no jump, and it loops at beat 16: {differ}");
}

/// The song with `beat` and `pad` muted in it, so only `win` sounds; and `win` a plain track when
/// `plain`, its clip played where it sits.
fn win_alone(plain: bool) -> Song {
    let file = |path: &str| std::fs::read_to_string(repo().join(PARTS).join(path)).unwrap();
    let mute = |path: &str, at: &str| {
        let text = file(path);
        assert!(text.contains(at), "{path} writes {at}");
        text.replace(at, &at.replace("\" }", "\", muted: true }"))
    };
    let beat = mute("tracks/beat.ts", "track(\"beat\", { name: \"Beat\" }");
    let pad = mute("tracks/pad.ts", "track(\"pad\", { name: \"Pad\" }");
    let mut win = file("tracks/win.ts");
    if plain {
        assert!(win.contains("import { poly, stinger }") && win.contains("stinger(\"win\""));
        win = win.replace("import { poly, stinger }", "import { poly, track }").replace("stinger(\"win\"", "track(\"win\"");
    }
    fixture_with(PARTS, &[("tracks/beat.ts", &beat), ("tracks/pad.ts", &pad), ("tracks/win.ts", &win)])
}

// GAME-13, GAME-14: a stinger track's clip plays nowhere in the arrangement; a stinger plays it from
// the next line's own frame: its first note there, the clip's notes as it times them, by the
// engine's clock: a move on the way changes none of it.
#[test]
fn a_stinger_plays_its_clip_from_its_lines_frame() {
    let alone = win_alone(false);
    let n = frame(4.0);
    let silent = live(&alone, n, &mut |p, block, _| {
        if block == 0 {
            p.play();
        }
    });
    assert_eq!(peak(&silent), 0.0, "the arrangement plays none of the stinger's clip");
    let slot = win(&alone);
    for (at, line, moving) in [(At::Beat, 1.0, false), (At::Bar, 4.0, false), (At::Beat, 1.0, true)] {
        let heard = live(&alone, frame(line) + frame(3.0), &mut |p, block, generation| match block {
            0 => p.play(),
            10 => {
                p.stinger(generation, slot, 0, at).unwrap();
                if moving {
                    // A move that lands on the stinger's line, back to the start, and loops there.
                    to(p, 0.0, 0.5, At::Beat);
                }
            }
            _ => {}
        });
        let e = frame(line);
        assert!(!e.is_multiple_of(BLOCK), "{line}: inside a block");
        assert_eq!(peak(&heard[..e]), 0.0, "{at:?}: nothing before its line");
        // The clip played where it sits, at 0, in a song where it is a plain track.
        let mut clip = vec![[0.0f32; 2]; frame(3.0)];
        win_alone(true).renderer().process(&mut clip).unwrap();
        assert!(peak(&clip) > 0.1);
        assert_eq!(first_diff(&heard[e..], &clip), None, "{at:?} (a move too: {moving}): the clip from its line's frame, {e}");
    }
}

/// A page's play: its record's name, its seconds, and its commands before each block.
type Scenario<'a> = (&'a str, f64, &'a dyn Fn(&Player, usize, u64));

/// The record: e2e/parts.sha256, `<sha256 hex>  <name>` a line.
fn recorded(name: &str) -> String {
    let record = std::fs::read_to_string(repo().join("e2e/parts.sha256")).unwrap();
    let line = record.lines().find(|l| l.ends_with(&format!("  {name}"))).unwrap_or_else(|| panic!("e2e/parts.sha256 has no {name}"));
    line.split_whitespace().next().unwrap().to_string()
}

/// The SHA-256 of frames as `f32`s, left then right, little-endian: what the browser suite hashes.
fn sha(frames: &[[f32; 2]]) -> String {
    let bytes: Vec<u8> = frames.iter().flat_map(|f| f.iter().flat_map(|x| x.to_le_bytes())).collect();
    m2_song::Sha::of(&bytes).hex()
}

// GAME-12, GAME-14: what a page plays, each move and the stinger given at any block before its
// line, as a page gives them: their frames from the play's first are the record's
// (e2e/parts.sha256), which the browser suite `web-parts` holds a page's to.
#[test]
fn what_a_page_plays_is_the_records_bits() {
    let song = fixture(PARTS);
    let slot = win(&song);
    let lose = slot_of(&song, "lose");
    // The first of three takes a page seeded 7 draws: the ⌊r × 3⌋th.
    let first = (mulberry32(7)() * 3.0).floor() as u32;
    let scenarios: [Scenario; 5] = [
        // Play from 0, then to("fight", { at: "bar" }): it lands on beat 4.
        ("parts-to-fight-at-bar.f32", 6.0, &|p, block, _| match block {
            0 => p.play(),
            1 => to(p, 8.0, 16.0, At::Bar),
            _ => {}
        }),
        // to("fight") while stopped, play, then to("boss", { at: "beat" }): beat 9.
        ("parts-fight-to-boss-at-beat.f32", 3.0, &|p, block, _| match block {
            0 => {
                to(p, 8.0, 16.0, At::Bar);
                p.play();
            }
            1 => to(p, 16.0, 24.0, At::Beat),
            _ => {}
        }),
        // to("fight") while stopped, play, then to("explore", { at: "end" }): the fight's end, 16.
        ("parts-fight-to-explore-at-end.f32", 8.0, &|p, block, _| match block {
            0 => {
                to(p, 8.0, 16.0, At::Bar);
                p.play();
            }
            1 => to(p, 0.0, 8.0, At::End),
            _ => {}
        }),
        // Play from 0, then stinger("win", { at: "beat" }): beat 1.
        ("parts-stinger-win-at-beat.f32", 3.0, &|p, block, generation| match block {
            0 => p.play(),
            1 => {
                p.stinger(generation, slot, 0, At::Beat).unwrap();
            }
            _ => {}
        }),
        // Opened with seed 7, play from 0, then stinger("lose"): its first take drawn, beat 1.
        ("parts-stinger-lose-seed-7.f32", 3.0, &|p, block, generation| match block {
            0 => p.play(),
            1 => {
                p.stinger(generation, lose, first, At::Beat).unwrap();
            }
            _ => {}
        }),
    ];
    // The song played on with no command: each scenario is something else.
    let plain = |seconds: f64| {
        sha(&live(&song, (seconds * SR as f64) as usize, &mut |p, block, _| {
            if block == 0 {
                p.play();
            }
        }))
    };
    for (name, seconds, before) in scenarios {
        let heard = live(&song, (seconds * SR as f64) as usize, &mut |p, block, g| before(p, block, g));
        assert_eq!(sha(&heard), recorded(name), "{name}");
        assert_ne!(sha(&heard), plain(seconds), "{name} plays something");
    }
}
