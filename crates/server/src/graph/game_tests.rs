//! The game preview through the server (GAME-61 to GAME-64), in a driven player: the test's thread
//! is the audio thread. A move and a stinger the app sends are, bit for bit, what a page plays
//! (`e2e/parts.sha256`, which the browser suite `web-parts` holds a page to); a stinger's and a
//! sound effect's takes are drawn as a page draws them; a sound effect is its bake over the
//! output; a game value set listening only plays as the code written with it, and writes nothing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use m2_play::{Driver, Player};
use m2_runtime::BLOCK;
use serde_json::{Value, json};

use super::Graph;
use super::game::Random;

const SR: usize = 48_000;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().unwrap().is_dir() { copy(&src, &dst) } else { std::fs::copy(&src, &dst).map(drop).unwrap() }
    }
}

/// A copy of a fixture open in a driven player, and what it played.
struct Rig {
    dir: PathBuf,
    graph: Graph,
    driver: Driver,
    out: Vec<[f32; 2]>,
}

impl Rig {
    /// Fixture `name` (`core/session/tests/fixtures/<name>`), its files `edits` (path, from, to)
    /// changed first.
    fn open(name: &str, edits: &[(&str, &str, &str)]) -> Rig {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("m2-game-{name}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&repo().join("core/session/tests/fixtures").join(name), &dir);
        for (path, from, to) in edits {
            let text = std::fs::read_to_string(dir.join(path)).unwrap();
            assert!(text.contains(from), "{path} has {from}");
            std::fs::write(dir.join(path), text.replace(from, to)).unwrap();
        }
        let (p, driver) = Player::driven(SR as u32);
        let graph = Graph::with_player(p).stored();
        graph.open(&dir).unwrap();
        Rig { dir, graph, driver, out: vec![] }
    }

    fn fill(&mut self, blocks: usize) {
        let mut buf = [0.0f32; 2 * BLOCK];
        for _ in 0..blocks {
            self.driver.fill(&mut buf, 2);
            self.out.extend(buf.chunks(2).map(|f| [f[0], f[1]]));
            drop(self.driver.drain_retired());
        }
    }

    /// Fill to `seconds` of output in all.
    fn to(&mut self, seconds: f64) {
        let want = (seconds * SR as f64) as usize;
        while self.out.len() < want {
            self.fill(1);
        }
        self.out.truncate(want);
    }

    /// `f` on another thread, as a route runs, while this one fills a block at a time, as the audio
    /// thread does, until it answers.
    fn during<T: Send>(&mut self, f: impl FnOnce(&Graph) -> T + Send) -> T {
        let Rig { graph, driver, out, .. } = self;
        let graph = &*graph;
        std::thread::scope(|s| {
            let h = s.spawn(move || f(graph));
            let mut buf = [0.0f32; 2 * BLOCK];
            while !h.is_finished() {
                driver.fill(&mut buf, 2);
                out.extend(buf.chunks(2).map(|f| [f[0], f[1]]));
                drop(driver.drain_retired());
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            h.join().unwrap()
        })
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// e2e/parts.sha256's line for `name`.
fn recorded(name: &str) -> String {
    let record = std::fs::read_to_string(repo().join("e2e/parts.sha256")).unwrap();
    let line = record.lines().find(|l| l.ends_with(&format!("  {name}"))).unwrap_or_else(|| panic!("no {name}"));
    line.split_whitespace().next().unwrap().to_string()
}

/// The SHA-256 of frames as `f32`s, left then right, little-endian, as the records are.
fn sha(frames: &[[f32; 2]]) -> String {
    let bytes: Vec<u8> = frames.iter().flat_map(|f| f.iter().flat_map(|x| x.to_le_bytes())).collect();
    m2_song::Sha::of(&bytes).hex()
}

// GAME-61, GAME-62: what the app plays when the musician moves to a part or plays a stinger is,
// bit for bit, what a page plays for the same calls: the records `web-parts` holds a page to.
#[test]
fn a_move_and_a_stinger_from_the_app_are_the_pages_bits() {
    // Play from 0, then to("fight", { at: "bar" }): beat 4.
    let mut r = Rig::open("parts", &[]);
    r.graph.transport("play").unwrap();
    r.fill(1);
    let answer = r.during(|g| g.game_to(None, "fight", Some("bar")).unwrap());
    assert_eq!(answer, json!({"part": "fight", "at": "bar", "start": 8.0, "end": 16.0, "waiting": 4.0}));
    assert_eq!(r.graph.game().unwrap()["waiting"], json!({"part": "fight", "at": "bar", "beat": 4.0}), "it waits for bar line 4");
    r.to(6.0);
    assert_eq!(sha(&r.out), recorded("parts-to-fight-at-bar.f32"), "to fight at bar");
    let st = r.graph.status();
    assert_eq!(
        (st.looping.map(|l| (l.start, l.end, l.on)), &r.graph.game().unwrap()["waiting"]),
        (Some((8.0, 16.0, true)), &Value::Null),
        "landed: the app loops the fight"
    );

    // to("fight") while stopped (at once), play, then to("boss", { at: "beat" }): beat 9.
    let mut r = Rig::open("parts", &[]);
    let answer = r.graph.game_to(None, "fight", None).unwrap();
    assert_eq!(answer["waiting"], Value::Null, "stopped, it lands at once");
    assert_eq!(r.graph.status().looping.map(|l| (l.start, l.end, l.on)), Some((8.0, 16.0, true)));
    r.graph.transport("play").unwrap();
    r.fill(1);
    r.during(|g| g.game_to(None, "boss", Some("beat")).unwrap());
    r.to(3.0);
    assert_eq!(sha(&r.out), recorded("parts-fight-to-boss-at-beat.f32"), "fight, then boss at beat");

    // to("fight") while stopped, play, then to("explore", { at: "end" }): the fight's end, 16.
    let mut r = Rig::open("parts", &[]);
    r.graph.game_to(None, "Fight", None).unwrap();
    r.graph.transport("play").unwrap();
    r.fill(1);
    let answer = r.during(|g| g.game_to(None, "explore", Some("end")).unwrap());
    assert_eq!(answer["waiting"], json!(16.0));
    r.to(8.0);
    assert_eq!(sha(&r.out), recorded("parts-fight-to-explore-at-end.f32"), "fight, then explore at its end");

    // Play from 0, then stinger("win", { at: "beat" }): beat 1.
    let mut r = Rig::open("parts", &[]);
    r.graph.transport("play").unwrap();
    r.fill(1);
    let answer = r.during(|g| g.game_stinger(None, "win", None, None).unwrap());
    assert_eq!(answer, json!({"track": "win", "take": 1, "takes": 1, "clip": answer["clip"]}));
    r.to(3.0);
    assert_eq!(sha(&r.out), recorded("parts-stinger-win-at-beat.f32"), "win at beat");

    // Seeded 7, play from 0, then stinger("lose"): the take a page opened with seed 7 draws first.
    let mut r = Rig::open("parts", &[]);
    r.graph.transport("play").unwrap();
    r.fill(1);
    let answer = r.during(|g| g.game_stinger(None, "lose", Some("beat"), Some(7)).unwrap());
    assert_eq!(answer["take"], json!((Random::new(7).next() * 3.0).floor() as u64 + 1));
    r.to(3.0);
    assert_eq!(sha(&r.out), recorded("parts-stinger-lose-seed-7.f32"), "lose, seeded 7");
}

// GAME-62: twelve stingers of `lose` (three takes) seeded 7 play the takes mulberry32 draws, never
// one twice in a row; `win`'s one take draws nothing; the refusals are a page's words.
#[test]
fn stingers_are_drawn_as_a_page_draws_them() {
    let mut r = Rig::open("parts", &[]);
    r.graph.transport("play").unwrap();
    r.fill(1);
    let mut random = Random::new(7);
    let mut last = None;
    for i in 0..12 {
        let want = random.take(3, last);
        let answer = r.graph.game_stinger(None, "lose", Some("bar"), (i == 0).then_some(7)).unwrap();
        assert_eq!((answer["take"].as_u64(), answer["takes"].as_u64()), (Some(want as u64 + 1), Some(3)), "stinger {i}");
        assert_ne!(Some(want), last, "never twice in a row");
        last = Some(want);
        r.fill(1);
    }
    let answer = r.graph.game_stinger(None, "win", Some("bar"), None).unwrap();
    assert_eq!(answer["take"], json!(1));
    // GAME-60: the timeline says which tracks are stinger tracks, for their marks.
    let state = r.graph.state().unwrap();
    let marked: Vec<(&str, bool)> = state["timeline"]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["module"].as_str().unwrap(), t["stinger"] == json!(true)))
        .collect();
    assert_eq!(marked, [("beat", false), ("pad", false), ("win", true), ("lose", true)], "{marked:?}");
    assert_eq!(r.graph.game_to(None, "fight", Some("bar")).map(drop).ok(), Some(()), "a move between draws nothing");
    let words = |e: anyhow::Result<Value>| e.unwrap_err().to_string();
    assert_eq!(
        words(r.graph.game_stinger(None, "drums", None, None)),
        "Name one of the song's stinger tracks: lose or win. It has no stinger track drums."
    );
    assert_eq!(
        words(r.graph.game_stinger(None, "beat", None, None)),
        "Declare beat with stinger(\"beat\", …) in the song's code, so its clips don't also play in the arrangement: a stinger plays a stinger track."
    );
    assert_eq!(words(r.graph.game_stinger(None, "win", Some("end"), None)), "at is \"beat\" or \"bar\", not \"end\".");
    assert_eq!(words(r.graph.game_to(None, "figth", None)), "Name one of the song's parts: explore, fight or boss. It has no part figth.");
    assert_eq!(words(r.graph.game_to(None, "fight", Some("bars"))), "at is \"now\", \"beat\", \"bar\" or \"end\", not \"bars\".");
    assert_eq!(words(r.graph.game_to(Some(999), "fight", None)), "the open project changed; refresh the graph before editing");
    let bank = Rig::open("bank", &[]);
    assert_eq!(
        words(bank.graph.game_to(None, "fight", None)),
        "Mark the song's parts first: each marker names a part, to the next marker (m2 markers <song> add <name> <bar>, or the app's ruler). This song has none."
    );
    assert_eq!(
        words(bank.graph.game_stinger(None, "win", None, None)),
        "Declare a stinger track in the song's code first: stinger(\"win\", fn), whose clips play only as a stinger. This song has none."
    );
}

// GAME-63: a sound effect plays its take as it is baked, over the output from the block line the
// engine reads it at; the coin's two takes alternate as `play()` draws them, seeded 7.
#[test]
fn a_sound_effect_is_its_bake_over_the_output() {
    let mut r = Rig::open("bank", &[]);
    r.fill(4);
    let mut random = Random::new(7);
    let first = random.take(2, None);
    let answer = r.during(|g| g.game_play(None, "coin", Some(7)).unwrap());
    assert_eq!(
        (answer["sound"].as_str(), answer["take"].as_u64(), answer["takes"].as_u64()),
        (Some("coin"), Some(first as u64 + 1), Some(2))
    );
    let from = r.out.len();
    let frames = r.graph.inner.bakes.lock().frames.get(&("coin".to_string(), first)).cloned().expect("kept");
    assert_eq!(answer["seconds"], json!(frames.len() as f64 / SR as f64));
    r.fill(frames.len().div_ceil(BLOCK) + 2);
    assert!(r.out[..from].iter().all(|f| *f == [0.0, 0.0]), "silent before it: the bank is stopped");
    let heard = &r.out[from..from + frames.len()];
    let want: Vec<[f32; 2]> = frames.iter().map(|f| [0.0 + f[0], 0.0 + f[1]]).collect();
    assert!(heard.iter().zip(&want).all(|(a, b)| a == b), "the take as baked, from the block line after the call");
    assert!(heard.iter().any(|f| f[0] != 0.0));
    // The next play of the coin is its other take: never the one played last.
    let answer = r.graph.game_play(None, "coin", None).unwrap();
    assert_eq!(answer["take"].as_u64(), Some((1 - first) as u64 + 1));
    let words = |e: anyhow::Result<Value>| e.unwrap_err().to_string();
    assert_eq!(words(r.graph.game_play(None, "jmp", None)), "Play a sound the bank has: coin, hit or jump. It has no sound named \"jmp\".");
    let parts = Rig::open("parts", &[]);
    assert_eq!(
        words(parts.graph.game_play(None, "win", None)),
        "win is a stinger track: play it as a stinger, with POST /api/game/stinger."
    );
}

// GAME-64: a game value set listening only plays as the code written with it does, bit for bit;
// through a plan made new by an edit it stays; the files never change; null puts back the code's.
#[test]
fn a_game_value_set_listening_only_is_the_code_written_with_it() {
    let one = [
        ("tracks/drums.ts", "value(\"danger\", 0,", "value(\"danger\", 1,"),
        ("tracks/pad.ts", "value(\"danger\", 0,", "value(\"danger\", 1,"),
    ];
    let mut written = Rig::open("layers", &one);
    let mut set = Rig::open("layers", &[]);
    let drums = std::fs::read_to_string(set.dir.join("tracks/drums.ts")).unwrap();
    let answer = set.graph.game_value(None, "danger", Some(1.0)).unwrap();
    assert_eq!(answer, json!({"name": "danger", "value": 1.0, "song": 0.0}));
    let values = &set.graph.game().unwrap()["values"];
    assert_eq!(
        values,
        &json!([{"name": "danger", "value": 1.0, "song": 0.0, "set": true, "unit": null, "range": [0.0, 1.0], "log": false}])
    );
    let mut plain = Rig::open("layers", &[]);
    for r in [&mut written, &mut set, &mut plain] {
        r.graph.transport("play").unwrap();
        r.to(2.0);
    }
    assert_eq!(sha(&set.out), sha(&written.out), "set listening only, it plays as the code written with it");
    assert_ne!(sha(&set.out), sha(&plain.out), "and not as the song at its default");
    assert_eq!(std::fs::read_to_string(set.dir.join("tracks/drums.ts")).unwrap(), drums, "nothing written");
    // An edit that makes a new plan: the value set still plays in it.
    let pad = |r: &Rig| std::fs::read_to_string(r.dir.join("tracks/pad.ts")).unwrap();
    for r in [&mut written, &mut set, &mut plain] {
        r.graph.transport("stop").unwrap();
        r.fill(400);
        let token = r.graph.session();
        let text = pad(r);
        r.graph.write_file(token, "tracks/pad.ts", &text, &text.replace("osc.saw(n.pitch)", "osc.square(n.pitch)")).unwrap();
        r.fill(400);
        r.graph.seek(0.0).unwrap();
        r.graph.transport("play").unwrap();
        r.out.clear();
        r.to(2.0);
    }
    assert_eq!(sha(&set.out), sha(&written.out), "after the edit too");
    assert_ne!(sha(&set.out), sha(&plain.out));
    assert!(set.graph.game().unwrap()["values"][0]["set"].as_bool().unwrap());
    // Null: the code's value again.
    assert_eq!(set.graph.game_value(None, "danger", None).unwrap(), json!({"name": "danger", "value": 0.0, "song": 0.0}));
    assert!(!set.graph.game().unwrap()["values"][0]["set"].as_bool().unwrap());
    let words = |e: anyhow::Result<Value>| e.unwrap_err().to_string();
    assert_eq!(words(set.graph.game_value(None, "dangr", Some(1.0))), "Name a game value of the song: danger. It has none named dangr.");
    let parts = Rig::open("parts", &[]);
    assert_eq!(
        words(parts.graph.game_value(None, "danger", Some(1.0))),
        "This song has no game value: declare one in its code, value(\"danger\", 0)."
    );
}

// GAME-61: the plan that plays gets the part lines the markers make now: a marker added while the
// song plays is where a move at "end" lands, with no loop.
#[test]
fn a_move_at_end_lands_on_the_markers_as_they_are_now() {
    let mut r = Rig::open("parts", &[]);
    r.graph.transport("play").unwrap();
    r.fill(1);
    let answer = r.during(|g| g.game_to(None, "boss", Some("end")).unwrap());
    assert_eq!(answer["waiting"], json!(8.0), "the next marker");
    r.during(|g| g.seek(0.0).unwrap());
    let token = r.graph.session().unwrap();
    let markers = |list: &[(f64, &str)]| list.iter().map(|&(beat, name)| m2_editor::markers::Marker { beat, name: name.into() }).collect();
    r.during(|g| g.markers(token, markers(&[(0.0, "explore"), (4.0, "calm"), (8.0, "fight"), (16.0, "boss")])).unwrap());
    let answer = r.during(|g| g.game_to(None, "boss", Some("end")).unwrap());
    assert_eq!(answer["waiting"], json!(4.0), "the marker added at bar 2");
    assert_eq!(r.graph.game().unwrap()["music"]["parts"][1], json!({"name": "calm", "start": 4.0, "end": 8.0}));
}
