//! Game values through the player (GAME-4, GAME-6): `layers`, a pad whose filter opens and a drum
//! layer that comes in as `danger` rises, each track reading `danger` from its own file. One write
//! moves both, as the song with the value written in both files plays; and a glide, a step at each
//! block line, is the record's bits, which a page's glide must give too (the browser suite
//! `web-values`).

mod common;

use common::*;
use m2_ir::Origin;
use m2_runtime::{BLOCK, CellAt, CellTarget, Glide};

const LAYERS: &str = "core/session/tests/fixtures/layers";

/// The origin a write of the game value `name` is addressed by: any of its calls', or none.
fn named(name: &str) -> Origin {
    Origin { value: Some(name.into()), ..Origin::default() }
}

/// `frames` frames of `song` live from 0, in device buffers of one block, `before(block)` called
/// before each with the player, as a page's Worker writes its cells before each block it renders.
fn live(song: &Song, frames: usize, before: &mut dyn FnMut(&m2_play::Player, &CellTarget, usize)) -> Vec<[f32; 2]> {
    let r = song.renderer();
    let target = CellTarget { slots: r.cell_slots(), cells: r.cell_map().cells(&named("danger")).into() };
    let (player, mut d) = playing(r, song.rate);
    let mut out = Vec::with_capacity(frames);
    let mut data = vec![0.0f32; 2 * BLOCK];
    while out.len() < frames {
        before(&player, &target, out.len() / BLOCK);
        d.fill(&mut data, 2);
        out.extend(data.chunks(2).map(|f| [f[0], f[1]]));
        drop(d.drain_retired());
    }
    out.truncate(frames);
    out
}

fn offline(song: &Song, frames: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; frames];
    song.renderer().process(&mut out).unwrap();
    out
}

/// The layers song with `danger`'s default written `d` in both tracks' files, as `m2 set` writes it.
fn written(d: &str) -> Song {
    let file = |path: &str| std::fs::read_to_string(repo().join(LAYERS).join(path)).unwrap();
    let (drums, pad) = (file("tracks/drums.ts"), file("tracks/pad.ts"));
    let at = "value(\"danger\", 0, ";
    assert!(drums.contains(at) && pad.contains(at), "the fixture writes {at}");
    let to = format!("value(\"danger\", {d}, ");
    fixture_with(LAYERS, &[("tracks/drums.ts", &drums.replace(at, &to)), ("tracks/pad.ts", &pad.replace(at, &to))])
}

// GAME-4: `danger` is read by two tracks, each from its own call: two constants, one group. One
// write of it before Play is the song with it written in both files, bit for bit, live as offline;
// and both tracks moved (with it written in one file alone the song isn't built: GAME-2).
#[test]
fn one_write_moves_a_value_every_track_reads() {
    let song = fixture(LAYERS);
    let r = song.renderer();
    let cells = r.cell_map().cells(&named("danger")).to_vec();
    let info = m2_runtime::cells::cells(&song.flat);
    let mut modules: Vec<&str> = cells
        .iter()
        .map(|c| match info[c.0 as usize].at {
            CellAt::Top(n) => song.flat.nodes[n].module.as_str(),
            CellAt::Voice { .. } => panic!("a game value is made at its module's top"),
        })
        .collect();
    modules.sort();
    assert_eq!(modules, ["drums", "pad"], "one cell in each track, one group");

    let frames = 4 * SR as usize;
    let heard = live(&song, frames, &mut |player, target, block| {
        if block == 0 {
            player.set_cells(target, 1.0);
        }
    });
    let want = offline(&written("1"), frames);
    assert_eq!(first_diff(&heard, &want), None, "one write is the song with 1 written in both files");
    let before = offline(&song, frames);
    assert!(first_diff(&want, &before).is_some(), "and it isn't the song at its default");
    // Each track's part moved: the drums come in from silence, and the pad's filter opens.
    let half = |pad: &str, drums: &str| {
        let file = |path: &str| std::fs::read_to_string(repo().join(LAYERS).join(path)).unwrap();
        let (d, p) = (file("tracks/drums.ts"), file("tracks/pad.ts"));
        let to = |v: &str| format!("value(\"danger\", {v}, ");
        let at = "value(\"danger\", 0, ";
        // Each read alone, by a value of its own name, so the other keeps 0.
        let d = d.replace(at, &to(drums)).replace("\"danger\"", "\"drums-danger\"");
        let p = p.replace(at, &to(pad)).replace("\"danger\"", "\"pad-danger\"");
        offline(&fixture_with(LAYERS, &[("tracks/drums.ts", &d), ("tracks/pad.ts", &p)]), frames)
    };
    assert!(first_diff(&half("1", "0"), &want).is_some(), "the drums moved");
    assert!(first_diff(&half("0", "1"), &want).is_some(), "the pad moved");
    assert_eq!(first_diff(&half("1", "1"), &want), None, "and nothing else");
    assert!(peak(&before) > 0.0 && peak(&want) > peak(&before), "the layer is heard");
}

/// The record: e2e/values.sha256, `<sha256 hex>  <name>` a line.
fn recorded(name: &str) -> String {
    let record = std::fs::read_to_string(repo().join("e2e/values.sha256")).unwrap();
    let line = record.lines().find(|l| l.ends_with(&format!("  {name}"))).unwrap_or_else(|| panic!("e2e/values.sha256 has no {name}"));
    line.split_whitespace().next().unwrap().to_string()
}

/// The SHA-256 of frames as `f32`s, left then right, little-endian: what the browser suite hashes.
fn sha(frames: &[[f32; 2]]) -> String {
    let bytes: Vec<u8> = frames.iter().flat_map(|f| f.iter().flat_map(|x| x.to_le_bytes())).collect();
    m2_song::Sha::of(&bytes).hex()
}

// GAME-6: `danger` glided from 0 to 1 over 2 s from the first block line, a step at each (750
// steps, each a write of its cells before its block), then held: the first 3 s are the record's
// bits, `e2e/values.sha256`, which the browser suite `web-values` holds a page's glide to.
#[test]
fn a_glide_is_the_records_bits() {
    let song = fixture(LAYERS);
    let frames = 3 * SR as usize;
    let mut glide = Glide::new(0.0, 1.0, 2.0, SR as f64);
    let mut steps = 0;
    let heard = live(&song, frames, &mut |player, target, _| {
        if let Some(v) = glide.next() {
            player.set_cells(target, v);
            steps += 1;
        }
    });
    assert_eq!(steps, 750, "2 s is 750 blocks of 128 frames at 48 kHz");
    let still = offline(&song, frames);
    assert!(first_diff(&heard, &still).is_some(), "the glide brought the layer in");
    assert_eq!(sha(&heard), recorded("layers-danger-0-to-1-over-2s.f32"), "the record's bits");
}
