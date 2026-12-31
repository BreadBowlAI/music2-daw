//! `m2` while the app has the song open (AGENT-1, AGENT-3, AGENT-4, AGENT-10; track 2 of the
//! agents design): a write is handed to the app, as one undo step there named by `--as` and
//! `--why`; what the musician holds makes it busy (exit 3), and the busy answer says not to write
//! the file directly instead; an app that can't be reached, or that quits on the way, is said in
//! words; `m2 undo` takes back only the agent's own step. This process stands for the app: its
//! server has the song open, so it holds the song's lock as `music2`.

mod app;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};

use app::{App, Temp, copy, example, fake, m2_in, m2_started, packages, publish, said, until_said};
use serde_json::{Value, json};

/// The id of the step on top of the app's undo.
fn step(a: &App) -> u64 {
    a.top()["step"].as_u64().unwrap_or(0)
}

/// Run `m2 args…` with the app open, which must succeed: what it said.
fn ok(a: &App, args: &[&str]) -> String {
    let o = a.m2(args);
    assert!(o.status.success(), "{args:?}: {}", said(&o));
    said(&o)
}

/// A mono 16-bit WAV of `seconds` at 48 kHz, at `path`.
fn wav(path: &Path, seconds: f64) {
    let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..(seconds * 48_000.0) as usize {
        w.write_sample(((i as f32 * 0.03).sin() * 8_000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

// AGENT-1: with the app holding the song's lock, `m2 set` builds and checks its edit, and the app
// commits it: the file changes, the app's undo has one step, the agent's, and `m2` prints what a
// local write prints, then that it is one undo step in the open app.
#[test]
fn a_write_while_the_app_holds_the_lock_lands_in_the_app() {
    let a = App::open("first-song", |_| {});
    let out = ok(&a, &["set", a.dir(), "song.ts#2/0.hats.pan", "0.4", "--as", "Claude", "--why", "wider hats"]);
    assert!(out.contains("song.ts: `0.3` → `0.4`"), "as a local write prints: {out}");
    assert!(out.contains("in the open app: one undo step, Claude: wider hats"), "{out}");
    assert!(a.read("song.ts").contains("pan: 0.4"));
    let top = a.top();
    assert_eq!((&top["source"], &top["by"], &top["name"]), (&json!("agent"), &json!("Claude"), &json!("wider hats")), "{top}");
    assert_eq!(a.running.state.graph.state().unwrap()["view"]["revision"], json!(2), "the app's revision");
}

// AGENT-1: every command that writes a song works with the app open, each as one undo step of the
// agent's in the app (5.2's list, and the new `edit` and `write`).
#[test]
fn every_write_command_forwards() {
    let a = App::open("first-song", |song| {
        std::fs::write(song.join("data/kick/old.json"), "{\"clips\": []}\n").unwrap();
    });
    let dir = a.dir();
    let files = a.temp.0.join("files");
    std::fs::create_dir_all(&files).unwrap();
    wav(&files.join("tone.wav"), 0.5);
    let tx = files.join("tx.json");
    let gesture = files.join("gesture.json");
    std::fs::write(&gesture, r#"{"op": "move", "clips": [{"module": "kick", "lane": "hits", "id": "my53vvkc"}], "by": 1}"#).unwrap();
    let text = files.join("lead.ts");
    std::fs::write(&text, "// a new file\n").unwrap();
    // Calls are counted in their file, so a gesture that adds or takes out a call comes after
    // those that name the calls after it.
    let rows: Vec<Vec<String>> = [
        vec!["connect", dir, "tracks/bass.ts#3", "tracks/bass.ts#5/@phase"],
        vec!["disconnect", dir, "tracks/bass.ts#5/1.phase"],
        vec!["set", dir, "song.ts#2/0.hats.pan", "0.4"],
        vec!["automate", dir, "tracks/bass.ts#5/1.period"],
        vec!["unautomate", dir, "bass/cutoff", "--at", "3"],
        vec!["label", dir, "keys", "Lead Keys"],
        vec!["add-track", dir, "synth.pluck", "--name", "Lead Vox"],
        vec!["import", dir, files.join("tone.wav").to_str().unwrap(), "--at", "3"],
        vec!["mute-in-song", dir, "kick", "on"],
        vec!["clips", dir, "move", "kick/hits:my53vvkc", "--by", "32"],
        vec!["clips", dir, "json", gesture.to_str().unwrap()],
        vec!["duplicate-track", dir, "bass"],
        vec!["delete-track", dir, "lead-vox"],
        vec!["layout", dir, "colour", "hats", "violet"],
        vec!["tempo", dir, "128"],
        vec!["meter", dir, "7/8", "--at", "9"],
        vec!["title", dir, "Night Drive"],
        vec!["add-effect", dir, "tracks/keys.ts#1", "@m2/effects:delay"],
        vec!["remove-effect", dir, "tracks/keys.ts#1"],
        vec!["delete-data", dir, "data/kick/old.json"],
        vec!["edit", dir, "tracks/hats.ts", "--old", "track(\"hats\"", "--new", "track(\"hat2\""],
        vec!["relink", dir, "data/hats", "data/hat2"],
        vec!["plugin-state", dir, "keys/lead", "clap:m2.probe"],
        vec!["write", dir, "tracks/lead.ts", text.to_str().unwrap()],
        vec!["tx", dir, tx.to_str().unwrap()],
    ]
    .iter()
    .map(|r| r.iter().map(|s| s.to_string()).collect())
    .collect();
    for row in &rows {
        if row[0] == "tx" {
            // An agent's Tx on the hats' pan, based on the file as it is now.
            let song = a.read("song.ts");
            let at = song.find("pan: 0.4").unwrap() + 5;
            let tx_json = json!({"id": "tx-cli", "base": {"song.ts": {"sha": format!("sha256:{}", m2_song::Sha::of(song.as_bytes()).hex()), "text": song}},
                "label": ["0.4", "0.45"], "ops": [{"op": "text_edit", "file": "song.ts", "edits": [{"start": at, "end": at + 3, "expected": "0.4", "text": "0.45"}]}],
                "expect": {"values": [[{"written": {"file": "song.ts", "range": [at, at + 3]}}, 0.45]]}});
            std::fs::write(&tx, tx_json.to_string()).unwrap();
        }
        let before = step(&a);
        let args: Vec<&str> = row.iter().map(String::as_str).chain(["--as", "Claude"]).collect();
        let o = a.m2_with(&args, &[("M2_PROBE", "1")]);
        assert!(o.status.success(), "{row:?}: {}", said(&o));
        if row[0] == "tx" {
            let v: Value = serde_json::from_slice(&o.stdout).expect("m2 tx answers in JSON alone");
            assert!(v["committed"]["hash"].is_string(), "{v}");
        }
        assert!(said(&o).contains("in the open app: one undo step"), "{row:?}: {}", said(&o));
        let top = a.top();
        assert!(step(&a) > before, "{row:?}: a new step: {top}");
        assert_eq!((&top["source"], &top["by"]), (&json!("agent"), &json!("Claude")), "{row:?}: {top}");
    }
}

// AGENT-10: the step is named by `--why`, its author by `--as`, else `M2_AS`, else `agent`, which
// `m2` says once, on stderr. Both are plain text, at most 80 characters.
#[test]
fn the_step_is_named_by_as_and_why() {
    let a = App::open("first-song", |_| {});
    let o = a.m2_with(&["set", a.dir(), "song.ts#2/0.hats.pan", "0.4", "--why", "wider hats"], &[("M2_AS", "Codex")]);
    assert!(o.status.success(), "{}", said(&o));
    assert_eq!((&a.top()["by"], &a.top()["name"]), (&json!("Codex"), &json!("wider hats")));
    let o = a.m2_with(&["set", a.dir(), "song.ts#2/0.hats.pan", "0.45", "--as", "Claude 2"], &[("M2_AS", "Codex")]);
    assert!(o.status.success(), "{}", said(&o));
    assert_eq!((&a.top()["by"], &a.top()["given"]), (&json!("Claude 2"), &json!(false)), "--as wins; no words: its plain name");
    let o = a.m2(&["set", a.dir(), "song.ts#2/0.hats.pan", "0.5"]);
    assert!(o.status.success(), "{}", said(&o));
    assert_eq!(a.top()["by"], json!("agent"));
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(err.matches("--as").count(), 1, "said once, on stderr: {err}");
    let long = "x".repeat(100);
    let o = a.m2(&["set", a.dir(), "song.ts#2/0.hats.pan", "0.55", "--as", "Claude", "--why", &long]);
    assert!(o.status.success(), "{}", said(&o));
    assert_eq!(a.top()["name"].as_str().unwrap().chars().count(), 80, "cut to 80");
}

// AGENT-1, the review's m8: a forwarded write doesn't wait for the lock the app holds. Timed:
// it reaches the app well before a writer's wait for a held lock (250 ms) would have ended.
#[test]
fn a_forwarded_write_doesnt_wait_for_the_lock() {
    let temp = Temp::new("fwd-nowait");
    let song = temp.0.join("song");
    copy(&example("first-song"), &song);
    let session = m2_session::Session::open(&song, packages()).unwrap();
    let state = json!({"session": 1, "dir": song.canonicalize().unwrap(), "problems": []});
    let started = std::sync::Arc::new(std::sync::Mutex::new(None::<Instant>));
    let seen = started.clone();
    let (url, asked) = fake(state, move |_| {
        seen.lock().unwrap().get_or_insert_with(Instant::now);
        Some((503, json!({"error": "not now"})))
    });
    let home = temp.0.join("home");
    publish(&home, &url, "tools", std::process::id());
    let mut fastest = Duration::MAX;
    for _ in 0..3 {
        *started.lock().unwrap() = None;
        let t = Instant::now();
        let o = m2_in(&home, &["title", song.to_str().unwrap(), "Night Drive"], &[]);
        assert!(!o.status.success());
        let reached = started.lock().unwrap().expect("it reached the app").duration_since(t);
        fastest = fastest.min(reached);
    }
    assert!(asked.lock().unwrap().iter().any(|a| a.1 == "/api/tx/commit"));
    // Starting m2, reading std and building the song take their time; a wait for the lock adds
    // 250 ms before any of it.
    let local = {
        let copy2 = temp.0.join("song2");
        copy(&example("first-song"), &copy2);
        let t = Instant::now();
        assert!(m2_in(&home, &["title", copy2.to_str().unwrap(), "Night Drive"], &[]).status.success());
        t.elapsed()
    };
    assert!(fastest < local + Duration::from_millis(200), "reached the app after {fastest:?}; a local write takes {local:?}");
    drop(session);
}

/// The app with a song that plays the pack `@test/tiny` open: 0.1.0 is installed, which the song
/// locks, and 0.1.1, whose keys ring shorter. `prepare` changes the song first.
fn with_two_versions(name: &str, prepare: impl FnOnce(&Path)) -> App {
    let temp = Temp::new(name);
    let (song, home) = (temp.0.join("song"), temp.0.join("home"));
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/session/tests/fixtures/packs");
    copy(&fixtures.join("song-store"), &song);
    for (version, decay) in [("0.1.0", "decay: 0.45"), ("0.1.1", "decay: 0.2")] {
        let tiny = temp.0.join(version);
        copy(&fixtures.join("tiny"), &tiny);
        for (file, from, to) in
            [("m2pkg.toml", "version = \"0.1.0\"", format!("version = \"{version}\"")), ("src/index.ts", "decay: 0.45", decay.into())]
        {
            let text = std::fs::read_to_string(tiny.join(file)).unwrap();
            assert!(text.contains(from), "{text}");
            std::fs::write(tiny.join(file), text.replace(from, &to)).unwrap();
        }
        let _ = std::fs::remove_file(tiny.join("m2pack.json"));
        let o = m2_in(&home, &["pack", "install", tiny.to_str().unwrap()], &[]);
        assert!(o.status.success(), "{}", said(&o));
    }
    prepare(&song);
    let store = home.join("Music/music2/Packs");
    App::with_store(temp, song, home, &store)
}

/// Whether the app plays the song as it is on disk, else what it says is wrong.
fn plays(a: &App) -> Result<(), String> {
    let said = a.running.state.graph.state().unwrap()["diagnostics"].clone();
    if said == json!([]) { Ok(()) } else { Err(said.to_string()) }
}

// AGENT-1, PACK-8: `m2 pack update` with the app open moves its song to a version that plays
// otherwise, as one undo step there, the agent's.
#[test]
fn m2_pack_update_moves_the_song_the_app_has_open() {
    let a = with_two_versions("fwd-update", |_| {});
    let before = a.read("music2.lock");
    assert!(before.contains("version = \"0.1.0\""), "{before}");
    let out = ok(&a, &["pack", "update", a.dir(), "--as", "Claude", "--why", "the newer keys"]);
    assert!(out.contains("in the open app: one undo step, Claude: the newer keys"), "{out}");
    assert!(a.read("music2.lock").contains("version = \"0.1.1\""), "{}", a.read("music2.lock"));
    assert_eq!(a.running.state.graph.state().unwrap()["view"]["revision"], json!(2), "the app plays it");
    ok(&a, &["undo", a.dir(), "--as", "Claude"]);
    assert_eq!(a.read("music2.lock"), before);
}

// AGENT-1, PACK-8: the version a song locks isn't installed (a song from another computer), so the
// app can't build it, and says to run `m2 pack lock`. That works with the app open: the app then
// plays the song. A lock that doesn't make it build is refused, and nothing is written.
#[test]
fn m2_pack_lock_mends_the_song_the_app_cant_build() {
    let a = with_two_versions("fwd-lock", |song| {
        let lock = std::fs::read_to_string(song.join("music2.lock")).unwrap();
        std::fs::write(song.join("music2.lock"), lock.replace("0.1.0", "0.1.7")).unwrap();
    });
    let wrong = plays(&a).unwrap_err();
    assert!(wrong.contains("pkg.missing") && wrong.contains("m2 pack lock"), "{wrong}");

    let keys = a.read("tracks/keys.ts");
    std::fs::write(a.song.join("tracks/keys.ts"), format!("{keys}(")).unwrap();
    let o = a.m2(&["pack", "lock", a.dir(), "--as", "Claude"]);
    assert!(!o.status.success() && said(&o).contains("Expected `)`"), "{}", said(&o));
    assert!(a.read("music2.lock").contains("0.1.7"), "nothing was written");
    std::fs::write(a.song.join("tracks/keys.ts"), keys).unwrap();

    let out = ok(&a, &["pack", "lock", a.dir(), "--as", "Claude"]);
    assert!(out.contains("in the open app: one undo step, Claude"), "{out}");
    assert!(a.read("music2.lock").contains("version = \"0.1.1\""), "{}", a.read("music2.lock"));
    assert_eq!(plays(&a), Ok(()));
    let top = a.top();
    assert_eq!((&top["source"], &top["by"]), (&json!("agent"), &json!("Claude")), "{top}");
}

// AGENT-1, WRITE-18: a song music2 holds that `m2` can't reach (no session.json, or one naming
// another process) fails before changing anything, naming the app and its pid.
#[test]
fn a_song_held_by_an_app_m2_cant_reach_fails_naming_it() {
    let temp = Temp::new("fwd-unreached");
    let song = temp.0.join("song");
    copy(&example("first-song"), &song);
    let held = m2_session::lock::acquire(&song, "music2", m2_session::lock::RETRY).unwrap();
    let home = temp.0.join("home");
    let before = std::fs::read_to_string(song.join("song.ts")).unwrap();
    for publish_one in [false, true] {
        if publish_one {
            publish(&home, "http://127.0.0.1:9", "tools", std::process::id() + 1);
        }
        let o = m2_in(&home, &["set", song.to_str().unwrap(), "song.ts#2/0.hats.pan", "0.4"], &[]);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(1), "{err}");
        let pid = std::process::id().to_string();
        assert!(
            err.contains("nothing was changed") && err.contains("open in music2") && err.contains(&pid) && err.contains("can't reach"),
            "{err}"
        );
    }
    assert_eq!(std::fs::read_to_string(song.join("song.ts")).unwrap(), before);
    drop(held);
}

// AGENT-3: a write on a file the musician drags a knob in waits, saying so, while the drag goes
// on; once the drag ends, it lands. The drag ends only once `m2` said it waits: on the Mac's first
// full check `m2` reached the app only after 1.5 s, when the drag had ended, and said nothing.
#[test]
fn a_write_on_a_file_with_a_knob_drag_is_busy_and_the_drag_goes_on() {
    let a = App::open("first-song", |_| {});
    let graph = &a.running.state.graph;
    let revision = graph.state().unwrap()["view"]["revision"].as_u64().unwrap();
    let lease = graph.begin(a.session, revision, "song.ts#2/0.keys.pan", Default::default()).unwrap().lease;
    let (m2, err) = m2_started(&a.home, &["set", a.dir(), "song.ts#2/0.hats.pan", "0.4", "--as", "Claude"], &[]);
    let said = until_said(&err, "waiting: you're dragging");
    // Several of its tries, each one busy.
    std::thread::sleep(Duration::from_millis(1000));
    assert!(graph.leases().iter().any(|l| l.lease == lease), "the drag goes on while the agent waits");
    graph.update(lease, Some(1), -0.3).unwrap();
    assert!(a.read("song.ts").contains("pan: 0.3"), "nothing landed meanwhile");
    graph.commit(lease, -0.3, None).unwrap();
    let o = m2.wait_with_output().unwrap();
    assert!(o.status.success(), "{said:?} {:?}", err.try_iter().collect::<Vec<_>>());
    let song = a.read("song.ts");
    assert!(song.contains("pan: 0.4") && song.contains("pan: -0.3"), "both landed: {song}");
}

// AGENT-3: a write to a file with unsaved text in the app's code editor is busy at once.
#[test]
fn a_write_to_a_file_with_unsaved_editor_text_is_busy() {
    let a = App::open("first-song", |_| {});
    a.running.state.graph.set_unsaved(a.session, vec!["song.ts".into()]).unwrap();
    let t = Instant::now();
    let o = a.m2(&["set", a.dir(), "song.ts#2/0.hats.pan", "0.4"]);
    assert_eq!(o.status.code(), Some(3), "{}", said(&o));
    assert!(t.elapsed() < Duration::from_secs(10), "at once");
    assert!(said(&o).contains("song.ts has unsaved changes in the app's code editor"), "{}", said(&o));
    assert!(a.read("song.ts").contains("pan: 0.3"));
}

// AGENT-3: busy exits 3 once it gives up, and says not to write the file directly instead.
#[test]
fn busy_exits_3_and_says_not_to_write_the_file() {
    let a = App::open("first-song", |_| {});
    let graph = &a.running.state.graph;
    let revision = graph.state().unwrap()["view"]["revision"].as_u64().unwrap();
    let lease = graph.begin(a.session, revision, "song.ts#2/0.keys.pan", Default::default()).unwrap().lease;
    let o = a.m2_with(&["set", a.dir(), "song.ts#2/0.hats.pan", "0.4"], &[("M2_BUSY_WAIT", "1")]);
    assert_eq!(o.status.code(), Some(3), "{}", said(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("you're dragging") && err.contains("Don't write the file directly instead"), "{err}");
    assert!(graph.leases().iter().any(|l| l.lease == lease), "the drag goes on");
    assert!(a.read("song.ts").contains("pan: 0.3"));
    graph.cancel(lease).unwrap();
}

// AGENT-1, the review's m1: `m2 fix` with the app open applies the fix the app offers.
#[test]
fn m2_fix_with_the_app_open_applies_the_apps_fix() {
    let a = App::open("first-song", |song| {
        let hits = std::fs::read_to_string(song.join("data/kick/hits.json")).unwrap();
        std::fs::write(song.join("data/kick/hits.json"), hits.replacen("\"id\": \"my53vvkc\", ", "", 1)).unwrap();
    });
    let before = step(&a);
    let out = ok(&a, &["fix", a.dir(), "data/kick/hits.json", "assign-clip-ids", "--as", "Claude"]);
    assert!(out.contains("in the open app: one undo step"), "{out}");
    assert!(step(&a) > before && a.top()["by"] == json!("Claude"), "{}", a.top());
    assert!(a.read("data/kick/hits.json").contains("\"id\""), "the clip has an id");
}

// AGENT-1, the review's m8: `bounce --place` with the app open renders, then reads the song and
// places the clip through the app.
#[test]
fn bounce_place_with_the_app_open_reads_the_song_after_its_render() {
    let a = App::open("resample", |_| {});
    let before = step(&a);
    let out =
        ok(&a, &["bounce", a.dir(), "k-placed", "--track", "keys", "--seconds", "0.1", "--place", "chops.clips@16", "--as", "Claude"]);
    assert!(out.contains("placed it on chops.clips") && out.contains("in the open app: one undo step"), "{out}");
    assert!(a.song.join("assets/k-placed.wav").exists());
    assert!(step(&a) > before && a.top()["by"] == json!("Claude"), "{}", a.top());
    assert!(a.read("data/chops/clips.json").contains("k-placed.wav"));
}

/// A song held by a fake app, which answers the commit as `answer` says, given a writer session of
/// the song (its lock is the app's) and the Tx's JSON: the song, `m2`'s home and the temp folder.
fn held_by_fake(
    name: &str,
    answer: impl FnMut(&mut Option<m2_session::Session>, &Value) -> Option<(u16, Value)> + Send + 'static,
) -> (Temp, String, std::path::PathBuf) {
    let temp = Temp::new(name);
    let song = temp.0.join("song");
    copy(&example("first-song"), &song);
    let mut writer = Some(m2_session::Session::open(&song, packages()).unwrap());
    let state = json!({"session": 1, "dir": song.canonicalize().unwrap(), "problems": []});
    let mut answer = answer;
    let (url, _) =
        fake(state, move |(_, path, body)| if path == "/api/tx/commit" { answer(&mut writer, body) } else { Some((404, json!({}))) });
    let home = temp.0.join("home");
    publish(&home, &url, "tools", std::process::id());
    let dir = song.to_str().unwrap().to_string();
    (temp, dir, home)
}

// AGENT-1: the app quits before it commits: nothing changed, and `m2` says to run it again.
#[test]
fn the_app_quitting_before_the_commit_changes_nothing() {
    let (temp, dir, home) = held_by_fake("fwd-quit-before", |writer, _| {
        writer.take();
        None
    });
    let o = m2_in(&home, &["set", &dir, "song.ts#2/0.hats.pan", "0.4"], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    assert!(
        said(&o).contains("nothing was changed: the app closed first. Run this again; it will write the files itself."),
        "{}",
        said(&o)
    );
    assert!(std::fs::read_to_string(temp.0.join("song/song.ts")).unwrap().contains("pan: 0.3"));
}

/// The fake app's answer to a commit when it is killed half way through: the journal of a commit
/// of `tx` to `song.ts` with none of its changes in the files, its staged file, and no answer.
fn killed_mid_commit(writer: &mut Option<m2_session::Session>, body: &Value) -> Option<(u16, Value)> {
    let s = writer.as_mut().unwrap();
    let tx = m2_song::Tx::from_json(&body["tx"]).unwrap();
    let checked = s.check(&tx).unwrap();
    let after = checked.candidate().snapshot.files[Path::new("song.ts")].to_string();
    let dir = s.accepted().project.dir.clone();
    let before = std::fs::read_to_string(dir.join("song.ts")).unwrap();
    let jid = "1791935974533-64110-0";
    let j = m2_session::tx::journal::Journal {
        id: jid.into(),
        tx: tx.id.clone(),
        host: "here".into(),
        host_id: m2_session::lock::host_id(),
        pid: 1,
        program: "music2".into(),
        label: tx.label.clone(),
        targets: vec![m2_session::tx::journal::JTarget::File {
            path: "song.ts".into(),
            before: Some(m2_song::Sha::of(before.as_bytes())),
            after: Some(m2_song::Sha::of(after.as_bytes())),
            text: Some(before),
            blob: false,
            staged: Some(0),
        }],
    };
    std::fs::create_dir_all(dir.join(".music2/tx").join(jid)).unwrap();
    std::fs::write(dir.join(format!(".music2/tx/{jid}.json")), j.to_json()).unwrap();
    std::fs::write(dir.join(".music2/tx").join(jid).join("0"), &after).unwrap();
    writer.take();
    None
}

// AGENT-1, WRITE-16: the app is killed half way through the commit, leaving its journal: `m2`
// names the fixes, as every command does.
#[test]
fn the_app_killed_mid_commit_names_its_fixes() {
    let (temp, dir, home) = held_by_fake("fwd-killed", killed_mid_commit);
    let o = m2_in(&home, &["set", &dir, "song.ts#2/0.hats.pan", "0.4"], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains(&format!("m2 fix {dir} .music2/tx/1791935974533-64110-0.json finish-tx")) && err.contains("discard-tx"), "{err}");
    drop(temp);
}

// AGENT-1, DIAG-4: the fixes name the song as it was named, as every command's do, even when that
// path goes through a symbolic link: on a Mac the temp folder's `/var` is one, to `/private/var`,
// and the fixes once named the folder the link leads to.
#[test]
fn the_fixes_name_the_song_as_it_was_named() {
    let (temp, _, home) = held_by_fake("fwd-killed-linked", killed_mid_commit);
    let link = temp.0.join("linked");
    std::os::unix::fs::symlink(&temp.0, &link).unwrap();
    let dir = link.join("song").to_str().unwrap().to_string();
    let o = m2_in(&home, &["set", &dir, "song.ts#2/0.hats.pan", "0.4"], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains(&format!("m2 fix {dir} .music2/tx/1791935974533-64110-0.json finish-tx")) && err.contains("discard-tx"), "{err}");
}

// AGENT-1: the app quits once it committed, before it answered: `m2` finds every file as its check
// made it, says it is saved but its undo step went with the app, and exits 0.
#[test]
fn the_app_quitting_after_the_commit_says_it_landed() {
    let (temp, dir, home) = held_by_fake("fwd-quit-after", |writer, body| {
        let mut s = writer.take().unwrap();
        let tx = m2_song::Tx::from_json(&body["tx"]).unwrap();
        s.commit(tx).unwrap();
        None
    });
    let o = m2_in(&home, &["set", &dir, "song.ts#2/0.hats.pan", "0.4"], &[]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(said(&o).contains("it is saved, but its undo step went with the app"), "{}", said(&o));
    assert!(std::fs::read_to_string(temp.0.join("song/song.ts")).unwrap().contains("pan: 0.4"));
}

// AGENT-1: the app quits after something else changed the file: `m2` can't tell, and says so.
#[test]
fn the_app_quitting_after_another_change_says_it_cant_tell() {
    let (temp, dir, home) = held_by_fake("fwd-quit-other", |writer, _| {
        let s = writer.take().unwrap();
        let path = s.accepted().project.dir.join("song.ts");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replacen("pan: 0.3", "pan: 0.35", 1)).unwrap();
        None
    });
    let o = m2_in(&home, &["set", &dir, "song.ts#2/0.hats.pan", "0.4"], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    assert!(
        said(&o).contains("m2 can't tell whether this landed: the files changed meanwhile. Read the song again before you retry."),
        "{}",
        said(&o)
    );
    drop(temp);
}

// AGENT-4: `m2 undo` takes back the newest step only when it is the agent's own, by name; another
// name's, or the musician's, is refused, naming it.
#[test]
fn m2_undo_takes_back_only_its_own_step() {
    let a = App::open("first-song", |_| {});
    ok(&a, &["set", a.dir(), "song.ts#2/0.hats.pan", "0.4", "--as", "Claude", "--why", "wider hats"]);
    let o = a.m2(&["undo", a.dir(), "--as", "Codex"]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    assert!(said(&o).contains("the newest change is Claude's (wider hats), not Codex's"), "{}", said(&o));
    let out = ok(&a, &["undo", a.dir(), "--as", "Claude"]);
    assert!(out.contains("wider hats"), "{out}");
    assert!(a.read("song.ts").contains("pan: 0.3"), "undone");
    ok(&a, &["set", a.dir(), "song.ts#2/0.hats.pan", "0.4", "--as", "Claude"]);
    let graph = &a.running.state.graph;
    let revision = graph.state().unwrap()["view"]["revision"].as_u64().unwrap();
    graph.set(a.session, revision, "song.ts#2/0.keys.pan", "set", -0.5, None).unwrap();
    let o = a.m2(&["undo", a.dir(), "--as", "Claude"]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    assert!(said(&o).contains("nothing was undone: the newest change is yours"), "{}", said(&o));
    assert!(a.read("song.ts").contains("pan: -0.5"));
}

// AGENT-4: with no name, `m2 undo` is `agent`'s, which never takes back the musician's step.
#[test]
fn m2_undo_with_no_name_never_takes_back_the_musicians_step() {
    let a = App::open("first-song", |_| {});
    let graph = &a.running.state.graph;
    let revision = graph.state().unwrap()["view"]["revision"].as_u64().unwrap();
    graph.set(a.session, revision, "song.ts#2/0.hats.pan", "set", 0.4, None).unwrap();
    let o = a.m2(&["undo", a.dir()]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    assert!(said(&o).contains("the newest change is yours"), "{}", said(&o));
    assert!(a.read("song.ts").contains("pan: 0.4"));
}

// AGENT-4, WRITE-23: with the app closed, `m2 undo` reads the history kept with the song; a song
// with none has nothing to undo, and says so, changing nothing (undo.rs takes a step back).
#[test]
fn m2_undo_with_the_app_closed_and_no_history_has_nothing_to_undo() {
    let temp = Temp::new("fwd-undo-closed");
    let song = temp.0.join("song");
    copy(&example("first-song"), &song);
    let o = m2_in(&temp.0.join("home"), &["undo", song.to_str().unwrap()], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    assert!(said(&o).contains("nothing was undone: there is nothing to undo"), "{}", said(&o));
}

// AGENT-1 (the review's F6): every Tx carries its bases' whole text, so a change to a big file is a
// big request: one of a few megabytes lands in the app as a small one does.
#[test]
fn a_change_to_a_big_file_lands_in_the_app() {
    let a = App::open("first-song", |song| {
        let text = std::fs::read_to_string(song.join("song.ts")).unwrap();
        std::fs::write(song.join("song.ts"), format!("{text}\n// {}\n", "x".repeat(2_200_000))).unwrap();
    });
    ok(&a, &["set", a.dir(), "song.ts#2/0.hats.pan", "0.4", "--as", "Claude"]);
    assert!(a.read("song.ts").contains("pan: 0.4"), "landed");
    let big = format!("{}// {}\n", a.read("song.ts"), "y".repeat(3_000_000));
    let from = a.temp.0.join("big.ts");
    std::fs::write(&from, &big).unwrap();
    ok(&a, &["write", a.dir(), "song.ts", from.to_str().unwrap(), "--as", "Claude"]);
    assert_eq!(a.read("song.ts"), big, "landed");
    assert_eq!(a.top()["by"], json!("Claude"));
}

// AGENT-1 (the review's F6): an answer `m2` can't read is said with its status and words, as a
// refusal: never "null", and never as a write that landed.
#[test]
fn an_answer_that_isnt_json_is_said_with_its_status() {
    let (temp, dir, home) =
        held_by_fake("fwd-not-json", |_, _| Some((413, json!({"__raw": "Failed to buffer the request body: length limit exceeded"}))));
    let o = m2_in(&home, &["set", &dir, "song.ts#2/0.hats.pan", "0.4"], &[]);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    let err = said(&o);
    assert!(err.contains("nothing was changed") && err.contains("413") && err.contains("length limit exceeded"), "{err}");
    assert!(!err.contains("null"), "{err}");
    assert!(std::fs::read_to_string(temp.0.join("song/song.ts")).unwrap().contains("pan: 0.3"));
}

/// What the song's `assets/` holds, hidden part files too (empty when there is none).
fn assets(a: &App) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(a.song.join("assets"))
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

// AGENT-1, AGENT-3 (the review of ag-routes' F2): `m2 import` while the musician compares hands its
// file to the app's import, which is busy: `m2` waits, then exits 3, and nothing reaches the song,
// no file in `assets/`, and the pill stays open. Once it closes, the import lands as one step of the
// agent's, named by the import (F10: not after `layout.json`).
#[test]
fn m2_import_while_comparing_copies_nothing() {
    let a = App::open("first-song", |_| {});
    let files = a.temp.0.join("files");
    std::fs::create_dir_all(&files).unwrap();
    let tone = files.join("tone.wav");
    wav(&tone, 0.5);
    let tone = tone.to_str().unwrap();
    ok(&a, &["title", a.dir(), "Night Drive", "--as", "Claude"]);
    let step = step(&a);
    let graph = &a.running.state.graph;
    graph.compare(a.session, step, true, Some("w1".into())).unwrap();
    let before = assets(&a);
    let o = a.m2_with(&["import", a.dir(), tone, "--as", "Claude"], &[("M2_BUSY_WAIT", "1")]);
    assert_eq!(o.status.code(), Some(3), "{}", said(&o));
    assert!(said(&o).contains("comparing"), "{}", said(&o));
    assert_eq!(assets(&a), before, "nothing was copied into the song");
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(2500) {
        assert_eq!(graph.comparing()["step"], json!(step), "the pill stays open");
        std::thread::sleep(Duration::from_millis(50));
    }
    graph.close_compare(a.session, false).unwrap();
    let out = ok(&a, &["import", a.dir(), tone, "--as", "Claude"]);
    assert!(out.contains("imported tone.wav as assets/tone.wav"), "{out}");
    assert!(out.contains("onto a new track Tone"), "{out}");
    assert!(out.contains("in the open app: one undo step, Claude: importing tone.wav"), "{out}");
    let top = a.top();
    assert_eq!((&top["by"], &top["name"]), (&json!("Claude"), &json!("importing tone.wav")), "{top}");
    assert_eq!(assets(&a), ["tone.wav"]);
}

// AGENT-53, AGENT-3: `m2 import --files-only` with the song open in the app: the app brings the
// files in, with no undo step and nothing of the song changed; while the musician compares it is
// busy, and nothing is copied.
#[test]
fn m2_import_files_only_in_the_app_makes_no_step() {
    let a = App::open("first-song", |_| {});
    let files = a.temp.0.join("files");
    std::fs::create_dir_all(&files).unwrap();
    let (tone, same) = (files.join("tone.wav"), files.join("same.wav"));
    wav(&tone, 0.5);
    std::fs::copy(&tone, &same).unwrap();
    let (tone, same) = (tone.to_str().unwrap(), same.to_str().unwrap());
    ok(&a, &["title", a.dir(), "Night Drive", "--as", "Claude"]);
    let (top, song, step) = (a.top(), a.read("song.ts"), step(&a));
    let graph = &a.running.state.graph;
    graph.compare(a.session, step, true, Some("w1".into())).unwrap();
    let import = ["import", a.dir(), tone, same, "--files-only", "--as", "Claude"];
    let o = a.m2_with(&import, &[("M2_BUSY_WAIT", "1")]);
    assert_eq!(o.status.code(), Some(3), "{}", said(&o));
    assert_eq!(assets(&a), Vec::<String>::new(), "nothing was copied into the song");
    assert_eq!(graph.comparing()["step"], json!(step), "the pill stays open");
    graph.close_compare(a.session, false).unwrap();
    let out = ok(&a, &import);
    assert!(
        out.contains("imported tone.wav as assets/tone.wav")
            && out.contains("imported same.wav as assets/tone.wav (the same bytes were there)"),
        "{out}"
    );
    assert!(out.contains("nothing else in the song changed") && !out.contains("undo step"), "{out}");
    assert_eq!((a.top(), a.read("song.ts")), (top, song), "the step on top is still the title's");
    assert_eq!(assets(&a), ["tone.wav"]);
    // As a program reads it, the same as with the app closed.
    let out = a.m2(&["import", a.dir(), same, "--files-only", "--json"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", said(&out)));
    let sha = m2_song::Sha::of(&std::fs::read(same).unwrap()).hex();
    assert_eq!(
        v,
        json!({"files": [{"name": "same.wav", "asset": "tone.wav", "path": "assets/tone.wav", "sha256": sha, "seconds": 0.5, "rate": 48_000, "reused": true}]})
    );
}

// AGENT-1, AGENT-53: the same files say the same with the app open as with it closed: a good file
// the song has already is used, and a damaged one is refused, with the exit code, the words and
// the JSON of the other way, and the same files in `assets/` after.
#[test]
fn m2_import_takes_a_file_there_already_alike_open_and_closed() {
    let files = Temp::new("import-alike");
    let (good, same, cut) = (files.0.join("good.wav"), files.0.join("same.wav"), files.0.join("cut.wav"));
    wav(&good, 0.25);
    wav(&same, 0.5);
    wav(&cut, 8.0);
    let damaged = std::fs::read(&cut).unwrap()[..400].to_vec();
    std::fs::write(&cut, &damaged).unwrap();
    let there = |song: &Path| {
        std::fs::create_dir_all(song.join("assets")).unwrap();
        std::fs::copy(&same, song.join("assets/there.wav")).unwrap();
        std::fs::write(song.join("assets/there.wav.json"), r#"{"from": {"folder": true}}"#).unwrap();
        std::fs::write(song.join("assets/old.wav"), &damaged).unwrap();
    };
    let open = App::open("first-song", there);
    let shut = files.0.join("song");
    copy(&example("first-song"), &shut);
    there(&shut);
    let home = files.0.join("home");
    let (good, same, cut) = (good.to_str().unwrap(), same.to_str().unwrap(), cut.to_str().unwrap());
    let before = open.top();
    let held = |song: &Path| {
        let mut names: Vec<_> = std::fs::read_dir(song.join("assets")).unwrap().flatten().map(|e| e.file_name()).collect();
        names.sort();
        names
    };
    let run = |more: &[&str]| {
        let args = |song| [&["import", song][..], more, &["--as", "Claude"]].concat();
        let said = |o: Output, song: &Path| {
            // The app may name the song's folder by its real path (macOS's temporary folder is a link).
            let real = song.canonicalize().unwrap();
            let text =
                |b: &[u8]| String::from_utf8_lossy(b).replace(&*real.to_string_lossy(), "SONG").replace(&*song.to_string_lossy(), "SONG");
            (o.status.code(), text(&o.stdout), text(&o.stderr))
        };
        let a = said(open.m2(&args(open.dir())), &open.song);
        let b = said(m2_in(&home, &args(shut.to_str().unwrap()), &[]), &shut);
        assert_eq!(a, b, "{more:?}: the app open, then closed");
        assert_eq!(held(&open.song), held(&shut), "{more:?}");
        a
    };
    for refused in [&[good, same, cut, "--files-only"][..], &[good, same, cut, "--files-only", "--json"], &[cut, good]] {
        let (code, out, err) = run(refused);
        assert_eq!((code, out.as_str()), (Some(1), ""), "{refused:?}: {err}");
        assert!(err.starts_with("error: cut.wav doesn't read as a WAV file ("), "{refused:?}: {err}");
        assert_eq!(held(&shut), ["old.wav", "there.wav", "there.wav.json"], "{refused:?}");
    }
    let (code, out, err) = run(&[same, good, "--files-only", "--json"]);
    assert_eq!(code, Some(0), "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let said: Vec<_> = v["files"].as_array().unwrap().iter().map(|f| (&f["asset"], &f["seconds"], &f["reused"])).collect();
    assert_eq!(said, [(&json!("there.wav"), &json!(0.5), &json!(true)), (&json!("good.wav"), &json!(0.25), &json!(false))]);
    assert_eq!(open.top(), before, "no undo step");
}

// AGENT-1, AGENT-53: a file the song has already that is cut short while a later one is still coming
// in refuses the import, with the app open as with it closed: nothing of it comes in, and the file
// there is left as it is. The later one is a pipe, whose reader waits: when `m2` opens it, the file
// before it has been read and found in the song, and none is named yet.
#[cfg(unix)]
#[test]
fn m2_import_refuses_a_file_there_that_changes_meanwhile_alike_open_and_closed() {
    let files = Temp::new("import-changed");
    let (take, late, pipe) = (files.0.join("take.wav"), files.0.join("late.wav"), files.0.join("pipe.wav"));
    wav(&take, 8.0);
    wav(&late, 0.25);
    let whole = std::fs::read(&take).unwrap();
    let open = App::open("first-song", |song| std::fs::create_dir_all(song.join("assets")).unwrap());
    let shut = files.0.join("song");
    copy(&example("first-song"), &shut);
    std::fs::create_dir_all(shut.join("assets")).unwrap();
    let home = files.0.join("home");
    let before = open.top();
    let run = |song: &Path, more: &[&str]| {
        std::fs::write(song.join("assets/old.wav"), &whole).unwrap();
        let _ = std::fs::remove_file(&pipe);
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        let args = [&["import", song.to_str().unwrap(), take.to_str().unwrap(), pipe.to_str().unwrap()][..], more].concat();
        let o = std::thread::scope(|t| {
            let import = t.spawn(|| if song == open.song { open.m2_with(&args, &[("M2_AS", "Claude")]) } else { m2_in(&home, &args, &[]) });
            // Opened for writing: no sooner than `m2`, or the app, opens it to read.
            let (tx, rx) = std::sync::mpsc::channel();
            let at = pipe.clone();
            std::thread::spawn(move || tx.send(std::fs::OpenOptions::new().write(true).open(at)));
            let mut to = rx.recv_timeout(Duration::from_secs(60)).expect("the import never came to its second file").unwrap();
            std::fs::OpenOptions::new().write(true).open(song.join("assets/old.wav")).unwrap().set_len(400).unwrap();
            // Its header through the pipe; a plain file of that name from the next read on.
            std::fs::copy(&late, files.0.join("next.wav")).unwrap();
            std::fs::rename(files.0.join("next.wav"), &pipe).unwrap();
            // Its reader may have all it wants, and close, before the end.
            let _ = std::io::Write::write_all(&mut to, &std::fs::read(&late).unwrap());
            drop(to);
            import.join().unwrap()
        });
        let mut held: Vec<_> = std::fs::read_dir(song.join("assets")).unwrap().flatten().map(|e| e.file_name()).collect();
        held.sort();
        assert_eq!(held, ["old.wav"], "{more:?}: nothing of the import: {}", said(&o));
        assert_eq!(std::fs::read(song.join("assets/old.wav")).unwrap(), whole[..400], "{more:?}: never touched");
        // The app says of any edit it refuses that it was one.
        let err = String::from_utf8(o.stderr).unwrap().replacen("error: edit rejected: ", "error: ", 1);
        (o.status.code(), String::from_utf8(o.stdout).unwrap(), err)
    };
    for more in [&["--files-only"][..], &["--files-only", "--json"], &[]] {
        let (a, b) = (run(&open.song, more), run(&shut, more));
        assert_eq!(a, b, "{more:?}: the app open, then closed");
        let (code, out, err) = a;
        assert_eq!((code, out.as_str()), (Some(1), ""), "{more:?}: {err}");
        assert!(err.starts_with("error: ") && err.contains("take.wav") && err.contains("assets/old.wav"), "{more:?}: {err}");
    }
    assert_eq!(open.top(), before, "no undo step");
}

// AGENT-1, AGENT-53: a file the song has already that is another by the time it was read once more,
// as the import is about to land, refuses it too, with the app open as with it closed. It is a pipe
// while it is read, so the other one takes its name with all but its last byte given: what was read
// is the bytes it had, and what is there isn't.
#[cfg(unix)]
#[test]
fn m2_import_refuses_a_file_there_that_changes_as_it_is_checked_alike_open_and_closed() {
    let files = Temp::new("import-checked");
    let (take, late, pipe) = (files.0.join("take.wav"), files.0.join("late.wav"), files.0.join("pipe.wav"));
    wav(&take, 8.0);
    wav(&late, 0.25);
    let (whole, short) = (std::fs::read(&take).unwrap(), std::fs::read(&late).unwrap());
    let open = App::open("first-song", |song| std::fs::create_dir_all(song.join("assets")).unwrap());
    let shut = files.0.join("song");
    copy(&example("first-song"), &shut);
    std::fs::create_dir_all(shut.join("assets")).unwrap();
    let home = files.0.join("home");
    let before = open.top();
    let mkfifo = |at: &Path| assert!(std::process::Command::new("mkfifo").arg(at).status().unwrap().success());
    // Opened for writing: no sooner than `m2`, or the app, opens it to read.
    let read_by_now = |at: &Path, what: &str| {
        let (tx, rx) = std::sync::mpsc::channel();
        let at = at.to_path_buf();
        std::thread::spawn(move || tx.send(std::fs::OpenOptions::new().write(true).open(at)));
        rx.recv_timeout(Duration::from_secs(60)).unwrap_or_else(|_| panic!("the import never read {what}")).unwrap()
    };
    let run = |song: &Path, more: &[&str]| {
        let old = song.join("assets/old.wav");
        std::fs::write(&old, &whole).unwrap();
        let _ = std::fs::remove_file(&pipe);
        mkfifo(&pipe);
        let args = [&["import", song.to_str().unwrap(), take.to_str().unwrap(), pipe.to_str().unwrap()][..], more].concat();
        let o = std::thread::scope(|t| {
            let import = t.spawn(|| if song == open.song { open.m2_with(&args, &[("M2_AS", "Claude")]) } else { m2_in(&home, &args, &[]) });
            let mut to = read_by_now(&pipe, "its second file");
            // take.wav was found to be old.wav. What reads that once more waits for this.
            let next = files.0.join("next.wav");
            mkfifo(&next);
            std::fs::rename(&next, &old).unwrap();
            std::fs::write(&next, &short).unwrap();
            std::fs::rename(&next, &pipe).unwrap();
            let _ = std::io::Write::write_all(&mut to, &short);
            drop(to);
            let mut to = read_by_now(&old, "the file there again");
            let (last, all) = whole.split_last().unwrap();
            std::io::Write::write_all(&mut to, all).unwrap();
            std::fs::write(&next, &short).unwrap();
            std::fs::rename(&next, &old).unwrap();
            std::io::Write::write_all(&mut to, &[*last]).unwrap();
            drop(to);
            import.join().unwrap()
        });
        let mut held: Vec<_> = std::fs::read_dir(song.join("assets")).unwrap().flatten().map(|e| e.file_name()).collect();
        held.sort();
        assert_eq!(held, ["old.wav"], "{more:?}: nothing of the import: {}", said(&o));
        assert_eq!(std::fs::read(&old).unwrap(), short, "{more:?}: never touched");
        // The app says of any edit it refuses that it was one.
        let err = String::from_utf8(o.stderr).unwrap().replacen("error: edit rejected: ", "error: ", 1);
        (o.status.code(), String::from_utf8(o.stdout).unwrap(), err)
    };
    for more in [&["--files-only"][..], &["--files-only", "--json"], &[]] {
        let (a, b) = (run(&open.song, more), run(&shut, more));
        assert_eq!(a, b, "{more:?}: the app open, then closed");
        let (code, out, err) = a;
        assert_eq!((code, out.as_str()), (Some(1), ""), "{more:?}: {err}");
        assert!(err.starts_with("error: ") && err.contains("take.wav") && err.contains("assets/old.wav"), "{more:?}: {err}");
    }
    assert_eq!(open.top(), before, "no undo step");
}

// AGENT-1, AGENT-53: a new recording waits in a hidden file of the import's own until the last one is
// copied. One that somebody changes meanwhile refuses them all, with the app open as with it closed;
// what somebody else put in its place stays, whatever else refuses the import. The last file is a
// pipe, so the import waits there for as long as this takes.
#[cfg(unix)]
#[test]
fn m2_import_refuses_a_new_file_that_changes_before_it_is_named_alike_open_and_closed() {
    fn moved_over(part: &Path) {
        let next = part.with_extension("next");
        wav(&next, 0.5);
        std::fs::rename(&next, part).unwrap();
    }
    fn cut(p: &Path) {
        std::fs::OpenOptions::new().write(true).open(p).unwrap().set_len(400).unwrap();
    }
    fn written(p: &Path) {
        let mut f = std::fs::OpenOptions::new().write(true).open(p).unwrap();
        std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(100)).unwrap();
        std::io::Write::write_all(&mut f, b"new!").unwrap();
    }
    type Change = fn(&Path);
    // What is done to first.wav's hidden file, if what is there then is somebody else's, and if the
    // file that input.wav was found to be is cut short too.
    let changes: [(&str, Change, bool, bool); 4] = [
        ("another moved over it", moved_over, true, false),
        ("cut short", cut, false, false),
        ("written over", written, false, false),
        ("another moved over it, and the file there cut short", moved_over, true, true),
    ];
    let files = Temp::new("import-new-changes");
    let at = |n: &str| files.0.join(n);
    wav(&at("input.wav"), 0.75);
    wav(&at("first.wav"), 1.5);
    wav(&at("late.wav"), 0.25);
    wav(&at("theirs.wav"), 0.5);
    let read = |n: &str| std::fs::read(at(n)).unwrap();
    let (input, first, late, theirs) = (read("input.wav"), read("first.wav"), read("late.wav"), read("theirs.wav"));
    let open = App::open("first-song", |song| std::fs::create_dir_all(song.join("assets")).unwrap());
    let shut = at("song");
    copy(&example("first-song"), &shut);
    std::fs::create_dir_all(shut.join("assets")).unwrap();
    let (home, pipe) = (at("home"), at("pipe.wav"));
    let before = open.top();
    let import = |song: &Path, last: &Path, more: &[&str]| {
        let names = [song, &at("input.wav"), &at("first.wav"), last].map(|p| p.to_str().unwrap().to_string());
        let args = [&["import"][..], &names.each_ref().map(String::as_str), more].concat();
        if song == open.song { open.m2_with(&args, &[("M2_AS", "Claude")]) } else { m2_in(&home, &args, &[]) }
    };
    let held = |song: &Path| {
        let mut held: Vec<_> =
            std::fs::read_dir(song.join("assets")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        held.sort();
        held
    };
    let run = |song: &Path, (what, change, new, old_too): (&str, Change, bool, bool), more: &[&str]| {
        let old = song.join("assets/old.wav");
        std::fs::write(&old, &input).unwrap();
        let _ = std::fs::remove_file(&pipe);
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        let (o, part) = std::thread::scope(|t| {
            let import = t.spawn(|| import(song, &pipe, more));
            // Opened for writing: no sooner than `m2`, or the app, opens it to read.
            let (tx, rx) = std::sync::mpsc::channel();
            let to = pipe.clone();
            std::thread::spawn(move || tx.send(std::fs::OpenOptions::new().write(true).open(to)));
            let mut to = rx.recv_timeout(Duration::from_secs(60)).expect("the import never read its last file").unwrap();
            let part = held(song).into_iter().find(|n| n.starts_with(".first.wav.") && n.ends_with(".part")).expect("first.wav's part");
            change(&song.join("assets").join(&part));
            if old_too {
                cut(&old);
            }
            // The rest of it reads a plain file.
            std::fs::write(at("next.wav"), &late).unwrap();
            std::fs::rename(at("next.wav"), &pipe).unwrap();
            let _ = std::io::Write::write_all(&mut to, &late);
            drop(to);
            (import.join().unwrap(), part)
        });
        let kept = if new { vec![part.clone(), "old.wav".into()] } else { vec!["old.wav".to_string()] };
        assert_eq!(held(song), kept, "{what}, {more:?}: nothing of the import: {}", said(&o));
        if new {
            assert_eq!(std::fs::read(song.join("assets").join(&part)).unwrap(), theirs, "{what}, {more:?}: never touched");
            std::fs::remove_file(song.join("assets").join(&part)).unwrap();
        }
        // The app says of any edit it refuses that it was one.
        let err = String::from_utf8(o.stderr).unwrap().replacen("error: edit rejected: ", "error: ", 1);
        (o.status.code(), String::from_utf8(o.stdout).unwrap(), err)
    };
    for change in changes {
        for more in [&["--files-only"][..], &["--files-only", "--json"], &[]] {
            let (a, b) = (run(&open.song, change, more), run(&shut, change, more));
            assert_eq!(a, b, "{}, {more:?}: the app open, then closed", change.0);
            let (code, out, err) = a;
            assert_eq!((code, out.as_str()), (Some(1), ""), "{}, {more:?}: {err}", change.0);
            let of = if change.3 { "input.wav" } else { "first.wav" };
            assert!(err.starts_with(&format!("error: {of} ")) && err.contains("changed"), "{}, {more:?}: {err}", change.0);
        }
    }
    assert_eq!(open.top(), before, "no undo step");
    // With nobody in between, the same three come in, and what is said of them is so of the files there.
    for song in [&open.song, &shut] {
        std::fs::write(song.join("assets/old.wav"), &input).unwrap();
        let o = import(song, &at("late.wav"), &["--files-only", "--json"]);
        assert!(o.status.success(), "{}", said(&o));
        let done: Value = serde_json::from_slice(&o.stdout).unwrap();
        let of = |name: &str, asset: &str, reused: bool, bytes: &[u8], seconds: f64| {
            assert_eq!(std::fs::read(song.join("assets").join(asset)).unwrap(), bytes, "{asset}");
            json!({
                "name": name, "asset": asset, "path": format!("assets/{asset}"), "sha256": m2_song::Sha::of(bytes).hex(),
                "seconds": seconds, "rate": 48_000, "reused": reused,
            })
        };
        let all = [
            of("input.wav", "old.wav", true, &input, 0.75),
            of("first.wav", "first.wav", false, &first, 1.5),
            of("late.wav", "late.wav", false, &late, 0.25),
        ];
        assert_eq!(done["files"], json!(all));
        assert_eq!(held(song), ["first.wav", "late.wav", "old.wav"]);
    }
}

/// Every file in `song`'s `assets/`, dot files too, with its bytes.
#[cfg(unix)]
fn all_of(song: &Path) -> BTreeMap<String, Vec<u8>> {
    let files = std::fs::read_dir(song.join("assets")).unwrap().flatten();
    files.map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect()
}

/// `pipe`, a named pipe, opened for writing: no sooner than `m2`, or the app, opens it to read.
#[cfg(unix)]
fn read_by_now(pipe: &Path) -> std::fs::File {
    let (tx, rx) = std::sync::mpsc::channel();
    let at = pipe.to_path_buf();
    std::thread::spawn(move || tx.send(std::fs::OpenOptions::new().write(true).open(at)));
    rx.recv_timeout(Duration::from_secs(60)).unwrap_or_else(|_| panic!("the import never read {}", pipe.display())).unwrap()
}

#[cfg(unix)]
fn mkfifo(at: &Path) {
    assert!(std::process::Command::new("mkfifo").arg(at).status().unwrap().success());
}

/// The hidden copy in `song`'s `assets/` of a recording that comes in as `asset`.
#[cfg(unix)]
fn part_of(song: &Path, asset: &str) -> std::path::PathBuf {
    let named = |n: &&String| n.starts_with(&format!(".{asset}.")) && n.ends_with(".part");
    song.join("assets").join(all_of(song).keys().find(named).unwrap_or_else(|| panic!("no hidden copy of {asset}")))
}

/// `name` with the number the file at `at` has on its disk, and the nanosecond it was made.
#[cfg(unix)]
fn telling_name(name: &str, at: &Path) -> String {
    use std::os::unix::fs::MetadataExt;
    let it = std::fs::metadata(at).unwrap();
    let made = it.created().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    format!("{name}.f{}-{made}.part", it.ino())
}

// AGENT-53: an import that was killed leaves its hidden copy, and the next import takes that away,
// with the app open as with it closed, on a volume whose files have marks; on any other it stays, as
// nobody can tell it from a file made there since. What somebody else put at its name stays, byte for
// byte, on every one, and so does every file that is only called like one.
#[cfg(unix)]
#[test]
fn m2_import_clears_up_after_a_killed_one_and_takes_nobody_elses_file() {
    let theirs = [
        ".draft.2026.part",
        ".new.0.12345.part",
        ".take.wav.12345.part",
        ".take.wav.1.12345.part",
        ".take.wav.1.12345.f123.part",
        ".take.wav.1.12345.f123-456.part",
        ".notes.part",
    ];
    // These tell the number and the nanosecond of the very file they name, as anybody can read them.
    let telling = [".first.wav.1.12345", ".x.2"];
    let files = Temp::new("import-killed");
    let at = |n: &str| files.0.join(n);
    wav(&at("first.wav"), 1.5);
    wav(&at("late.wav"), 0.25);
    let (first, late, home) = (std::fs::read(at("first.wav")).unwrap(), std::fs::read(at("late.wav")).unwrap(), at("home"));
    let marks = m2_os::fs::mark(&std::fs::File::open(at("first.wav")).unwrap()).is_ok();
    type Change = fn(&Path, &[u8]);
    let made: Change = |p, bytes| {
        std::fs::remove_file(p).unwrap();
        std::fs::write(p, bytes).unwrap();
    };
    let moved: Change = |p, bytes| {
        std::fs::write(p.with_extension("next"), bytes).unwrap();
        std::fs::rename(p.with_extension("next"), p).unwrap();
    };
    // What is done to the copy, the bytes at its name from then on, and whether they are somebody else's.
    let changes: [(&str, Change, Vec<u8>, bool); 5] = [
        ("left as it is", |_, _| {}, first.clone(), false),
        // ext4 gives the new one the number of the old one, FAT32 on a Mac its time too.
        ("taken away, and another made there", made, b"somebody else's".to_vec(), true),
        ("taken away, and the same bytes made there", made, first.clone(), true),
        ("taken away, and as many others made there", made, vec![9; first.len()], true),
        ("another moved over it", moved, b"somebody else's".to_vec(), true),
    ];
    for (what, change, bytes, stays) in changes {
        // Killed while it reads its last file, a pipe: the one before it is copied, and not yet named.
        let killed = |song: &Path| {
            std::fs::create_dir_all(song.join("assets")).unwrap();
            for name in theirs {
                std::fs::write(song.join("assets").join(name), format!("{name}, somebody else's")).unwrap();
            }
            for name in telling {
                let at = song.join("assets").join(name);
                std::fs::write(&at, format!("{name}, somebody else's")).unwrap();
                std::fs::rename(&at, song.join("assets").join(telling_name(name, &at))).unwrap();
            }
            let before = all_of(song);
            let pipe = at("pipe.wav");
            let _ = std::fs::remove_file(&pipe);
            mkfifo(&pipe);
            let args = [song, &at("first.wav"), &pipe].map(|p| p.to_str().unwrap().to_string());
            let args = [&["import"][..], &args.each_ref().map(String::as_str), &["--files-only"]].concat();
            let (mut import, _) = m2_started(&home, &args, &[]);
            let to = read_by_now(&pipe);
            let mut now = all_of(song);
            for (name, bytes) in &before {
                assert!(now.remove(name).is_some_and(|b| b == *bytes), "{what}: an import took somebody else's {name}");
            }
            assert_eq!(now.len(), 1, "{what}: {:?}", now.keys());
            let part = song.join("assets").join(now.keys().next().unwrap());
            import.kill().unwrap();
            import.wait().unwrap();
            drop(to);
            assert_eq!(std::fs::read(&part).unwrap(), first, "{what}: a killed import leaves its copy");
            change(&part, &bytes);
        };
        let shut = at("song");
        let _ = std::fs::remove_dir_all(&shut);
        copy(&example("first-song"), &shut);
        killed(&shut);
        let open = App::open("first-song", killed);
        for song in [&open.song, &shut] {
            let case = format!("{what}, the app {}", if song == &shut { "closed" } else { "open" });
            let mut held = all_of(song);
            for name in theirs {
                assert_eq!(held[name], format!("{name}, somebody else's").as_bytes(), "{case}");
            }
            let told = telling.map(|name| {
                let at = held.keys().find(|n| n.starts_with(&format!("{name}.f"))).unwrap().clone();
                assert_eq!(held[&at], format!("{name}, somebody else's").as_bytes(), "{case}");
                assert_eq!(at, telling_name(name, &song.join("assets").join(&at)), "{case}: its own number and time still");
                at
            });
            let part = held.keys().find(|n| !theirs.contains(&n.as_str()) && !told.contains(n)).unwrap().clone();
            assert!(held[&part] == bytes, "{case}: byte for byte before the next import");
            assert_eq!(held.len(), theirs.len() + telling.len() + 1, "{case}");
            let listed = || std::fs::read_dir(song.join(".music2/imports")).map_or(0, Iterator::count);
            assert_eq!(listed(), usize::from(marks), "{case}: on the list");
            if !stays && marks {
                held.remove(&part);
            }
            held.insert("late.wav".into(), late.clone());
            let args = ["import", song.to_str().unwrap(), &at("late.wav").to_string_lossy(), "--files-only", "--json"].map(String::from);
            let args = args.each_ref().map(String::as_str);
            let o = if song == &shut { m2_in(&home, &args, &[]) } else { open.m2_with(&args, &[("M2_AS", "Claude")]) };
            assert!(o.status.success(), "{case}: {}", said(&o));
            let now = all_of(song);
            assert_eq!(now.keys().collect::<Vec<_>>(), held.keys().collect::<Vec<_>>(), "{case}");
            assert!(now == held, "{case}: byte for byte");
            assert_eq!(listed(), 0, "{case}: the entry goes with it, or as the copy isn't there any more");
        }
    }
}

// AGENT-1, AGENT-53, FMT-24: the WAV made of a FLAC or an AIFF is checked the same whether a file of
// its bytes is in the song already or not, with the app open as with it closed: a damaged one refuses
// the import, and what is said of a good one is so of the file there. The FLAC or the AIFF comes
// through a pipe, with a megabyte after its frames that only its hash is of: once the pipe has taken
// that, the WAV is written, and the import waits for the pipe's end before it reads the WAV.
#[cfg(unix)]
#[test]
fn m2_import_checks_a_wav_it_made_alike_new_and_there_open_and_closed() {
    fn put(wav: &Path, at: u64, bytes: &[u8]) {
        use std::io::{Seek, SeekFrom, Write};
        let mut f = std::fs::OpenOptions::new().write(true).open(wav).unwrap();
        f.seek(SeekFrom::Start(at)).unwrap();
        f.write_all(bytes).unwrap();
    }
    fn half_the_rate(wav: &Path) {
        put(wav, 24, &24_000u32.to_le_bytes());
        put(wav, 28, &(24_000u32 * 4).to_le_bytes());
    }
    type Change = fn(&Path);
    // What is done to the WAV, and the rate it plays at then, if it plays.
    let changes: [(&str, Change, Option<u32>); 3] =
        [("nothing", |_| {}, Some(48_000)), ("half its rate", half_the_rate, Some(24_000)), ("no RIFF", |p| put(p, 0, b"BAD!"), None)];
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures");
    let files = Temp::new("import-made");
    let at = |n: &str| files.0.join(n);
    wav(&at("early.wav"), 0.25);
    let early = std::fs::read(at("early.wav")).unwrap();
    let open = App::open("first-song", |song| std::fs::create_dir_all(song.join("assets")).unwrap());
    let shut = at("song");
    copy(&example("first-song"), &shut);
    std::fs::create_dir_all(shut.join("assets")).unwrap();
    let home = at("home");
    let before = open.top();
    for (name, from) in [("take.flac", "flac/16bit-stereo.flac"), ("take.aiff", "aiff/16bit-stereo.aiff")] {
        let mut from = std::fs::read(fixtures.join(from)).unwrap();
        let frames = from.len();
        from.resize(frames + (1 << 20), 0);
        let pipe = at(name);
        for (what, change, rate) in changes {
            // An import with `there` in the song already: what it says, and the WAV it made, as it was
            // before the import read it.
            let run = |song: &Path, there: Option<&[u8]>, more: &[&str]| {
                std::fs::remove_dir_all(song.join("assets")).unwrap();
                std::fs::create_dir_all(song.join("assets")).unwrap();
                if let Some(bytes) = there {
                    std::fs::write(song.join("assets/old.wav"), bytes).unwrap();
                }
                let _ = std::fs::remove_file(&pipe);
                mkfifo(&pipe);
                let args = [song, &at("early.wav"), &pipe].map(|p| p.to_str().unwrap().to_string());
                let args = [&["import"][..], &args.each_ref().map(String::as_str), more].concat();
                std::thread::scope(|t| {
                    let import =
                        t.spawn(|| if song == open.song { open.m2_with(&args, &[("M2_AS", "Claude")]) } else { m2_in(&home, &args, &[]) });
                    // Read once for its header, and then, as another pipe, for all of it. Nobody reads
                    // the rest of the first, and a Mac's pipe holds less than that, so a thread writes
                    // it, which may wait until the import lets go of that pipe.
                    let (mut to, frames) = (read_by_now(&pipe), from[..frames].to_vec());
                    mkfifo(&at("next"));
                    std::fs::rename(at("next"), &pipe).unwrap();
                    std::thread::spawn(move || std::io::Write::write_all(&mut to, &frames));
                    let mut to = read_by_now(&pipe);
                    std::io::Write::write_all(&mut to, &from).unwrap();
                    let part = part_of(song, "take.wav");
                    change(&part);
                    let made = std::fs::read(&part).unwrap();
                    drop(to);
                    (import.join().unwrap(), made)
                })
            };
            let ways: &[&[&str]] =
                if rate.is_some() { &[&["--files-only", "--json"]] } else { &[&["--files-only"], &["--files-only", "--json"], &[]] };
            for more in ways {
                let mut refusals = vec![];
                for song in [&open.song, &shut] {
                    let case = format!("{name}, {what}, {more:?}, the app {}", if song == &shut { "closed" } else { "open" });
                    let (new, wav) = run(song, None, more);
                    let new_there = all_of(song);
                    let (again, same) = run(song, Some(&wav), more);
                    let (old_there, old) = (all_of(song), BTreeMap::from([("old.wav".to_string(), wav.clone())]));
                    assert!(same == wav, "{case}: the same bytes");
                    let Some(rate) = rate else {
                        assert!(new_there.is_empty(), "{case}: {:?}", new_there.keys());
                        assert!(old_there == old, "{case}: {:?}", old_there.keys());
                        for o in [new, again] {
                            // The app says of any edit it refuses that it was one.
                            let err = String::from_utf8(o.stderr).unwrap().replacen("error: edit rejected: ", "error: ", 1);
                            refusals.push((o.status.code(), String::from_utf8(o.stdout).unwrap(), err));
                        }
                        continue;
                    };
                    // The rate and the frames by the WAV's own bytes: 16-bit stereo, a header of 44.
                    assert_eq!((&wav[36..40], u32::from_le_bytes(wav[24..28].try_into().unwrap())), (&b"data"[..], rate), "{case}");
                    let seconds = ((wav.len() - 44) / 4) as f64 / rate as f64;
                    for (o, asset, reused, there) in [(new, "take.wav", false, new_there), (again, "old.wav", true, old_there)] {
                        assert!(o.status.success(), "{case}: {}", said(&o));
                        let done: Value = serde_json::from_slice(&o.stdout).unwrap();
                        let of = |k: &str| done["files"][1][k].clone();
                        assert_eq!(
                            [of("name"), of("asset"), of("sha256"), of("rate"), of("seconds"), of("reused")],
                            [json!(name), json!(asset), json!(m2_song::Sha::of(&wav).hex()), json!(rate), json!(seconds), json!(reused)],
                            "{case}"
                        );
                        assert!(there[asset] == wav && there["early.wav"] == early, "{case}");
                        assert_eq!(
                            there.keys().collect::<Vec<_>>(),
                            {
                                let mut names = vec!["early.wav".to_string(), asset.into(), format!("{asset}.json")];
                                names.sort();
                                names
                            }
                            .iter()
                            .collect::<Vec<_>>(),
                            "{case}"
                        );
                        let note: Value = serde_json::from_slice(&there[&format!("{asset}.json")]).unwrap();
                        assert_eq!(note["made_from"]["sha256"], json!(m2_song::Sha::of(&from).hex()), "{case}: {note}");
                    }
                }
                // The hidden copy's own name is another each time.
                let words =
                    |said: &str| said.split(' ').map(|w| if w.contains("/.take.wav.") { "…" } else { w }).collect::<Vec<_>>().join(" ");
                for r in &refusals {
                    assert_eq!(
                        words(&r.2),
                        words(&refusals[0].2),
                        "{name}, {what}, {more:?}: new and there already, the app open and closed"
                    );
                    assert_eq!((r.0, r.1.as_str()), (Some(1), ""), "{name}, {what}: {}", r.2);
                    assert!(r.2.starts_with(&format!("error: {name} doesn't read as")), "{name}, {what}: {}", r.2);
                }
            }
        }
    }
    assert_eq!(open.top(), before, "no undo step");
    // Nothing of a refused import is in either song's files.
    for song in [&open.song, &shut] {
        for file in ["song.ts", "data/bass/notes.json"] {
            let of = |dir: &Path| std::fs::read_to_string(dir.join(file)).ok();
            assert_eq!(of(song), of(&example("first-song")), "{file}");
        }
    }
}
