//! What `m2` gives a game's agent, from the first dogfood test of the games guide (track
//! `dogfood-api`): game values set for one render and never written (GAME-43), a stinger heard
//! over the music (GAME-44), stinger tracks made and named (GAME-45), markers with the app closed
//! and open (AGENT-20), and an asset nothing reads deleted (AGENT-21). Each in a scratch folder,
//! with a HOME of its own (PLAT-7).

mod app;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Mutex, MutexGuard, PoisonError};

use app::{App, Temp, copy, said};
use serde_json::{Value, json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `m2 args…` with the tests' home, which holds the packs this tree bundles.
fn run(args: &[&str]) -> Output {
    app::m2_in(&m2_song::pack::test_home(), args, &[])
}

/// [`run`], which must succeed: what it said.
fn m2(args: &[&str]) -> String {
    let o = run(args);
    assert!(o.status.success(), "m2 {}: {}", args.join(" "), said(&o));
    said(&o)
}

/// [`run`], which must be refused: what it said.
fn refused(args: &[&str]) -> String {
    let o = run(args);
    assert!(!o.status.success(), "m2 {} wasn't refused: {}", args.join(" "), said(&o));
    said(&o)
}

/// One `m2 listen` of these tests at a time, as on a machine (AGENT-7).
fn one_listen() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What `m2 listen <args> --json` printed.
fn listen(args: &[&str]) -> Value {
    let _one = one_listen();
    let all = [&["listen"], args, &["--json"]].concat();
    let o = run(&all);
    assert!(o.status.success(), "m2 {}: {}", all.join(" "), said(&o));
    serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("not JSON ({e}): {}", said(&o)))
}

/// A copy of fixture `name` in `t`.
fn fixture(t: &Temp, name: &str) -> PathBuf {
    let song = t.0.join(name);
    copy(&repo().join("core/session/tests/fixtures").join(name), &song);
    song
}

/// Every file of the song but its `.music2/`, by path.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.ends_with(".music2") {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else {
                out.insert(p.strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

/// A track's measures as heard, in a listen's JSON.
fn heard<'a>(out: &'a Value, track: &str) -> &'a Value {
    &out["tracks"][track]["heard"]
}

/// The RMS of a 24-bit WAV `m2 render` wrote, from 0 to 1.
fn rms(wav: &Path) -> f64 {
    let b = std::fs::read(wav).unwrap();
    let at = b.windows(4).position(|w| w == b"data").unwrap() + 8;
    let samples: Vec<f64> =
        b[at..].as_chunks::<3>().0.iter().map(|s| (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f64 / 8_388_607.0).collect();
    (samples.iter().map(|x| x * x).sum::<f64>() / samples.len() as f64).sqrt()
}

// GAME-43: `--value` renders with a game value set, as the Tx `m2 set` would write makes the song,
// checked and never written. On `layers`, whose drums are danger squared: silent at 0, a quarter
// (-12 dB) at 0.5, full at 1.
#[test]
fn listen_and_render_set_game_values_and_never_write_them() {
    let t = Temp::new("game-values");
    let song = fixture(&t, "layers");
    let dir = song.to_str().unwrap();
    let before = tree(&song);
    let calm = listen(&[dir, "--bars", "1-2", "--tracks", "drums"]);
    assert_eq!(heard(&calm, "drums")["silent"], json!(true), "at 0 the drums are silent: {calm}");
    assert!(calm.get("values").is_none_or(Value::is_null), "no values given: {calm}");
    let full = listen(&[dir, "--bars", "1-2", "--tracks", "drums", "--value", "danger=1"]);
    let half = listen(&[dir, "--bars", "1-2", "--tracks", "drums", "--value", "danger=0.5"]);
    assert_eq!(full["values"], json!({"danger": 1.0}), "{full}");
    assert_eq!(heard(&full, "drums")["silent"], json!(false), "at 1 they play: {full}");
    let lufs = |v: &Value| heard(v, "drums")["lufs"].as_f64().unwrap();
    let down = lufs(&full) - lufs(&half);
    assert!((down - 12.04).abs() < 0.15, "danger 0.5 is danger squared, 12 dB under 1: {down}");
    assert_eq!(tree(&song), before, "a listen with --value writes nothing into the song");

    // m2 render: bit for bit the render of a copy whose code `m2 set` wrote danger 1 into; never
    // written; and never into the song's assets/.
    let (quiet, loud, set) = (t.0.join("calm.wav"), t.0.join("danger.wav"), t.0.join("set.wav"));
    m2(&["render", dir, quiet.to_str().unwrap(), "--seconds", "4"]);
    let words = m2(&["render", dir, loud.to_str().unwrap(), "--seconds", "4", "--value", "danger=1"]);
    assert!(words.contains("danger = 1"), "it says the values it rendered with: {words}");
    let copy = t.0.join("layers-set");
    app::copy(&song, &copy);
    m2(&["set", copy.to_str().unwrap(), "danger", "1"]);
    m2(&["render", copy.to_str().unwrap(), set.to_str().unwrap(), "--seconds", "4"]);
    assert!(std::fs::read(&loud).unwrap() == std::fs::read(&set).unwrap(), "--value danger=1 renders what m2 set danger 1 would");
    assert!(rms(&loud) > rms(&quiet), "the drums join and the pad opens at danger 1: RMS {} against {}", rms(&loud), rms(&quiet));
    assert_eq!(tree(&song), before, "a render with --value writes nothing into the song");
    let into = song.join("assets/danger.wav");
    let said = refused(&["render", dir, into.to_str().unwrap(), "--value", "danger=1"]);
    assert!(said.contains("isn't the song as it is") && !into.exists(), "{said}");

    // Each mistake, refused in words, before anything renders.
    for (args, words) in [
        (vec!["--value", "danger"], "--value takes <name>=<number>, such as danger=1: not danger."),
        (vec!["--value", "danger=high"], "--value takes <name>=<number>, such as danger=1: not danger=high."),
        (vec!["--value", "dangr=1"], "--value names a game value of the song: danger. It has none named dangr."),
        (vec!["--value", "danger=1", "--value", "danger=0"], "--value names danger twice: give each game value once."),
        (vec!["--value", "danger=1", "--with", "-"], "Give --value or --with, not both: write the values into the Tx."),
    ] {
        let said = refused(&[&["listen", dir, "--bars", "1"], &args[..]].concat());
        assert!(said.contains(words), "{args:?}: {said}");
    }
    let starter = t.0.join("starter");
    m2(&["new", starter.to_str().unwrap()]);
    let said = refused(&["render", starter.to_str().unwrap(), t.0.join("x.wav").to_str().unwrap(), "--value", "danger=1"]);
    assert!(said.contains("This song has no game value: declare one in its code, value(\"danger\", 0)."), "{said}");
    assert_eq!(tree(&song), before);
}

// GAME-44: `--stinger` plays a stinger track's take from the bars' first frame, through the
// engine's stinger path, over the music; never written. On `parts`, whose `win` has one take and
// `lose` three.
#[test]
fn listen_hears_a_stinger_over_the_music() {
    let t = Temp::new("game-stinger");
    let song = fixture(&t, "parts");
    let dir = song.to_str().unwrap();
    let before = tree(&song);
    let plain = listen(&[dir, "--bars", "3", "--tracks", "win"]);
    assert_eq!(heard(&plain, "win")["silent"], json!(true), "no render plays a stinger where it sits: {plain}");
    let at3 = listen(&[dir, "--bars", "3", "--tracks", "win", "--stinger", "win"]);
    assert_eq!(heard(&at3, "win")["silent"], json!(false), "the take plays: {at3}");
    // From the bars' own first frame, wherever they are: bar 1 has no preroll, bar 3 two bars of it,
    // and the take measures the same in each.
    let at1 = listen(&[dir, "--bars", "1", "--tracks", "win", "--stinger", "win"]);
    assert_eq!(heard(&at1, "win"), heard(&at3, "win"), "the take starts at the bars' first frame");
    assert_eq!(at3["stinger"], json!({"track": "win", "take": 1, "takes": 1}), "{at3}");
    // Over the music: the mix holds the beat and the pad as well.
    let all = listen(&[dir, "--bars", "3", "--stinger", "win"]);
    assert_eq!(heard(&all, "beat")["silent"], json!(false), "{all}");
    let lose = listen(&[dir, "--bars", "3", "--tracks", "lose", "--stinger", "lose", "--take", "3"]);
    assert_eq!(heard(&lose, "lose")["silent"], json!(false), "{lose}");
    assert_ne!(
        heard(&lose, "lose")["bands"],
        heard(&listen(&[dir, "--bars", "3", "--tracks", "lose", "--stinger", "lose"]), "lose")["bands"]
    );
    assert_eq!(tree(&song), before, "a stinger heard writes nothing into the song");

    for (args, words) in [
        (vec!["--stinger", "beat"], "--stinger names a stinger track of the song: lose or win. It has none named beat."),
        (vec!["--stinger", "lose", "--take", "4"], "lose has 3 takes: give --take 1, 2 or 3, not 4."),
        (vec!["--stinger", "win", "--take", "0"], "win has 1 take: give --take 1, not 0."),
        (vec!["--take", "2"], "--take is a stinger's take: give --stinger too."),
    ] {
        let said = refused(&[&["listen", dir, "--bars", "3"], &args[..]].concat());
        assert!(said.contains(words), "{args:?}: {said}");
    }
    let starter = t.0.join("starter");
    m2(&["new", starter.to_str().unwrap()]);
    let said = refused(&["listen", starter.to_str().unwrap(), "--bars", "1", "--stinger", "win"]);
    assert!(
        said.contains(
            "This song has no stinger track: declare one with stinger(\"win\", …) in its code, or add one with m2 add-track --stinger."
        ),
        "{said}"
    );
}

// GAME-45: `add-track --stinger` writes a stinger track, which `m2 check` names as one; a plugin
// can't be one.
#[test]
fn add_track_makes_a_stinger_track_and_check_names_it() {
    let t = Temp::new("game-add-stinger");
    let song = t.0.join("music");
    let dir = song.to_str().unwrap();
    m2(&["new", dir]);
    m2(&["add-track", dir, "@m2/synths:synth-pluck", "--key", "win", "--name", "Win", "--stinger"]);
    let file = std::fs::read_to_string(song.join("tracks/win.ts")).unwrap();
    assert!(file.contains("export default stinger(\"win\", { name: \"Win\" }, ({ lane }) =>"), "{file}");
    assert!(file.contains("import { stinger } from \"@m2/core\";") && !file.contains("track"), "{file}");
    let check = m2(&["check", dir]);
    let line = check.lines().find(|l| l.contains("win (Win)")).unwrap_or_else(|| panic!("{check}"));
    assert!(line.trim_start().starts_with("stinger track win (Win)"), "{line}");
    assert!(check.lines().any(|l| l.trim_start().starts_with("track kick")), "{check}");
    let web = t.0.join("web");
    m2(&["export", dir, "--web", web.to_str().unwrap()]);
    let manifest: Value = serde_json::from_slice(&std::fs::read(web.join("m2web.json")).unwrap()).unwrap();
    let win = manifest["tracks"].as_array().unwrap().iter().find(|t| t["key"] == "win").cloned();
    assert_eq!(win.map(|t| t["stinger"].clone()), Some(json!(true)));
    let said = refused(&["add-track", dir, "clap:com.example.synth", "--stinger"]);
    assert!(
        said.contains("A stinger plays in a web page, which can't load plugins: give an instrument, such as @m2/synths:synth-pluck."),
        "{said}"
    );
}

/// `layout.json`'s markers, as `[beat, name]`.
fn markers(song: &Path) -> Vec<(f64, String)> {
    let l: Value = serde_json::from_str(&std::fs::read_to_string(song.join("layout.json")).unwrap()).unwrap();
    l["markers"]
        .as_array()
        .map_or(vec![], |m| m.iter().map(|m| (m["beat"].as_f64().unwrap(), m["name"].as_str().unwrap().to_string())).collect())
}

// AGENT-20: `m2 markers` lists, adds and removes markers with the app closed, on bar lines only,
// keeping the rest of layout.json; each mistake refused in words.
#[test]
fn markers_are_listed_added_and_removed_keeping_the_layout() {
    let t = Temp::new("game-markers");
    let song = fixture(&t, "parts");
    let dir = song.to_str().unwrap();
    m2(&["layout", dir, "order", "pad", "beat", "win", "lose"]);
    m2(&["layout", dir, "colour", "pad", "teal"]);
    let layout = |song: &Path| -> Value {
        let mut l: Value = serde_json::from_str(&std::fs::read_to_string(song.join("layout.json")).unwrap()).unwrap();
        l.as_object_mut().unwrap().remove("markers");
        l
    };
    let kept = layout(&song);
    let list = m2(&["markers", dir]);
    let lines: Vec<String> = list.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    assert_eq!(lines, ["explore bar 1 part: bars 1-2", "fight bar 3 part: bars 3-4", "boss bar 5 part: bars 5-6"], "{list}");

    let said = m2(&["markers", dir, "add", "calm", "2"]);
    assert!(said.contains("calm at bar 2"), "{said}");
    m2(&["markers", dir, "add", "Finale", "7"]);
    assert_eq!(
        markers(&song),
        [(0.0, "explore".into()), (4.0, "calm".into()), (8.0, "fight".into()), (16.0, "boss".into()), (24.0, "Finale".into())]
    );
    let list = m2(&["markers", dir]);
    let lines: Vec<String> = list.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    assert_eq!(lines[0], "explore bar 1 part: bar 1", "{list}");
    assert_eq!(lines[1], "calm bar 2 part: bar 2", "{list}");
    assert_eq!(lines[4], "Finale bar 7 marks no music: the song ends with bar 6", "{list}");
    assert_eq!(layout(&song), kept, "the tracks' order and colours stay");

    m2(&["markers", dir, "remove", "fight"]);
    m2(&["markers", dir, "remove", "finale"]);
    assert_eq!(markers(&song), [(0.0, "explore".into()), (4.0, "calm".into()), (16.0, "boss".into())]);
    let was = std::fs::read(song.join("layout.json")).unwrap();
    for (args, words) in [
        (vec!["add", "x", "2.5"], "A marker goes on a bar line: give a bar, a whole number from 1, such as 9: not 2.5."),
        (vec!["add", "x", "0"], "A marker goes on a bar line: give a bar, a whole number from 1, such as 9: not 0."),
        (vec!["add", "boss", "4"], "A marker named boss is at bar 5 already: remove it first, or give this one another name."),
        (vec!["add", "BOSS", "4"], "A marker named boss is at bar 5 already: remove it first, or give this one another name."),
        (vec!["add", "y", "1"], "A marker is at bar 1 already"),
        (vec!["remove", "bos"], "The song has no marker named bos: its markers are explore, calm and boss."),
    ] {
        let said = refused(&[&["markers", dir], &args[..]].concat());
        assert!(said.contains(words), "{args:?}: {said}");
    }
    assert_eq!(std::fs::read(song.join("layout.json")).unwrap(), was, "a refusal writes nothing");

    let starter = t.0.join("starter");
    m2(&["new", starter.to_str().unwrap()]);
    let none = m2(&["markers", starter.to_str().unwrap()]);
    assert!(none.contains("The song has no markers: add one with m2 markers <song> add <name> <bar>."), "{none}");
    let said = refused(&["markers", starter.to_str().unwrap(), "remove", "x"]);
    assert!(said.contains("The song has no markers."), "{said}");
}

// AGENT-20, AGENT-1: with the app open, a marker goes through the app: one undo step there.
#[test]
fn with_the_app_open_a_marker_is_one_undo_step_there() {
    let a = App::open("first-song", |_| {});
    let o = a.m2(&["markers", a.dir(), "add", "chorus", "5", "--as", "tester"]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(a.read("layout.json").contains("\"name\": \"chorus\""), "{}", a.read("layout.json"));
    let top = a.top();
    assert_eq!(
        (&top["name"], &top["by"], &top["source"]),
        (&json!("the track order, colours or markers"), &json!("tester"), &json!("agent")),
        "{top}"
    );
    let o = a.m2(&["markers", a.dir(), "remove", "chorus", "--as", "tester"]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(!a.read("layout.json").contains("chorus"));
}

// AGENT-21: `delete-track` names the assets nothing reads once it is gone, and keeps them;
// `delete-data` deletes one with its note, as one step undo puts back; an asset something reads,
// and a note alone, are refused.
#[test]
fn an_asset_nothing_reads_is_deleted_with_its_note() {
    let t = Temp::new("game-assets");
    let song = t.0.join("sounds");
    let dir = song.to_str().unwrap();
    m2(&["new", dir, "--template", "game-sounds"]);
    let (wav, note) = (std::fs::read(song.join("assets/door.wav")).unwrap(), std::fs::read(song.join("assets/door.wav.json")).unwrap());
    let said = m2(&["delete-track", dir, "door"]);
    assert!(
        said.contains(&format!("assets/door.wav: nothing reads it now. Delete it with m2 delete-data {dir} assets/door.wav")),
        "{said}"
    );
    assert!(song.join("assets/door.wav").exists(), "delete-track never deletes an asset");
    let refusal = refused(&["delete-data", dir, "assets/footstep-1.wav"]);
    assert!(
        refusal.contains("only data nothing reads is deleted this way, and Footstep (footstep) › steps reads assets/footstep-1.wav"),
        "{refusal}"
    );
    let refusal = refused(&["delete-data", dir, "assets/door.wav.json"]);
    assert!(refusal.contains("Delete assets/door.wav: its note goes with it."), "{refusal}");
    m2(&["delete-data", dir, "assets/door.wav"]);
    assert!(!song.join("assets/door.wav").exists() && !song.join("assets/door.wav.json").exists());
    m2(&["check", dir]);
    m2(&["undo", dir]);
    assert_eq!(std::fs::read(song.join("assets/door.wav")).unwrap(), wav, "undo puts the recording back");
    assert_eq!(std::fs::read(song.join("assets/door.wav.json")).unwrap(), note, "and its note");
}
