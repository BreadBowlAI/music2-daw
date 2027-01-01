//! The monitor gain through the player (MON-16): what the device hears of a song turned down for V,
//! and what it never changes: the song at 0 dB, and every render to a file.

mod common;

use std::sync::Arc;

use common::*;
use m2_ir::Origin;
use m2_play::{Gone, Player};
use m2_runtime::monitor::Turn;
use m2_runtime::{LaneSwap, Retired, notes_data};
use serde_json::json;

fn offline(song: &Song, frames: usize, turn: Option<Turn>) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; frames];
    let mut r = song.renderer();
    r.turn = turn;
    r.process(&mut out).unwrap();
    out
}

// MON-16, RENDER-33: at 0 dB, whichever way it came (with the song, alone, with a flip), the device
// hears the bits an export has; and an export hears no gain at all, whatever its plan carries.
#[test]
fn at_0_db_live_is_the_export_and_an_export_has_no_gain() {
    for name in ["examples/first-song", "examples/arp", "examples/sounds"] {
        let song = fixture(name);
        let frames = 8 * song.rate as usize;
        let export = offline(&song, frames, None);
        assert!(peak(&export) > 0.05, "{name} sounds");
        assert_eq!(first_diff(&offline(&song, frames, Some(Turn::flip(-6.0))), &export), None, "{name}: an export has no gain");
        let mut r = song.renderer();
        r.turn = Some(Turn::flip(0.0));
        let (generation, slots) = (r.generation(), r.cell_slots());
        let (player, mut d) = playing(r, song.rate);
        let mut turned = 0;
        let heard = hear(&mut d, frames, &mut |_, done| {
            if done >= turned * song.rate as usize {
                turned += 1;
                match turned % 2 {
                    0 => player.turn(Turn::glide(0.0)).unwrap(),
                    _ => player.flip(generation, &slots, &[], vec![], Turn::flip(0.0)).unwrap(),
                };
            }
        });
        assert_eq!(first_diff(&heard, &export), None, "{name}: live at 0 dB is the export");
        assert_eq!(player.monitor(), 1.0);
    }
}

/// A sine for each note, times a level written at site 2.
fn level_song() -> Song {
    let clips = json!({"clips": [{"start": 0, "length": 64, "notes": [{"pitch": 69, "start": 0, "length": 64}]}]});
    let level = json!([
        {"id": "by", "op": "const", "value": 0.5, "origin": {"site": 2, "arg": ["0"]}},
        {"id": "out", "op": "kernel", "kernel": "std:scale", "inputs": {"in": "v", "by": "by"}}]);
    synth(0.1, level, "out", clips, at_bpm(120.0))
}

// MON-16: a flip that needs no new plan reaches the device as one thing: the other side's level and
// its gain, so what is heard of a side 6 dB louder, turned down by 6 dB, is what was heard before it.
// The engine has caught up only once it took it.
#[test]
fn a_flip_brings_its_level_and_its_gain_together() {
    let song = level_song();
    let r = song.renderer();
    let (generation, slots) = (r.generation(), r.cell_slots());
    let at = r.cell_map().cells(&Origin { site: 2, arg: vec!["0".into()], ..Origin::default() })[0];
    let data = LaneSwap::Notes(Arc::new(notes_data(&song.data, "song", "notes", SR as f64)));
    let (player, mut d) = playing(r, SR);
    assert_eq!(player.monitor(), 1.0, "before a callback");
    let mut quiet = |_: &mut m2_play::Driver, _: usize| ();
    let plain = offline(&song, SR as usize, None);
    hear(&mut d, SR as usize / 2, &mut quiet);
    let double = -20.0 * 2f64.log10();
    let seq = player.flip(generation, &slots, &[(at, 1.0)], vec![(0, data)], Turn::flip(double)).unwrap();
    assert!(!player.caught_up(), "a flip not taken");
    let mut buf = [0.0f32; 256];
    d.fill(&mut buf, 2);
    assert!(player.caught_up() && player.applied(seq).is_some());
    assert!(player.monitor() < 1.0);
    let heard = hear(&mut d, SR as usize / 4, &mut quiet);
    for (k, (h, p)) in heard.iter().zip(&plain[SR as usize / 2 + 128..]).enumerate().skip(480) {
        assert!((h[0] - p[0]).abs() < 1e-5, "frame {k}: {} heard, {} before the flip", h[0], p[0]);
    }
    // And one that comes to what plays: half a second later it is there.
    player.turn(Turn::glide(0.0)).unwrap();
    hear(&mut d, SR as usize * 6 / 10, &mut quiet);
    assert_eq!(player.monitor(), 1.0);
    assert!((peak(&hear(&mut d, SR as usize / 10, &mut quiet)) / peak(&plain) - 2.0).abs() < 1e-3);
}

// MON-16, RENDER-28: a flip or a gain with nothing playing changes nothing, and what it carried
// leaves; the next song starts at 0 dB, however the one before it was turned.
#[test]
fn a_new_song_starts_at_0_db() {
    let song = level_song();
    let (player, mut d) = Player::driven(SR);
    let data = || LaneSwap::Notes(Arc::new(notes_data(&song.data, "song", "notes", SR as f64)));
    let slots = song.renderer().cell_slots();
    player.flip(1, &slots, &[], vec![(0, data())], Turn::flip(-6.0)).unwrap();
    player.turn(Turn::flip(-6.0)).unwrap();
    let mut buf = [0.0f32; 256];
    d.fill(&mut buf, 2);
    assert_eq!(d.drain_retired().iter().filter(|g| matches!(g, Gone::Engine(Retired::Flip(_)))).count(), 1);
    assert_eq!(player.monitor(), 1.0);
    player.open(song.renderer()).unwrap();
    player.play();
    player.turn(Turn::flip(-6.0)).unwrap();
    hear(&mut d, SR as usize / 10, &mut |_, _| ());
    assert!((player.monitor() - 0.501_187).abs() < 1e-5);
    player.open(song.renderer()).unwrap();
    hear(&mut d, SR as usize / 10, &mut |_, _| ());
    assert_eq!(player.monitor(), 1.0, "a new song");
    // Closed, with a flip on its way: what it carried still leaves.
    player.flip(1, &slots, &[], vec![(0, data())], Turn::flip(-6.0)).unwrap();
    drop(player);
    drop(d);
}
