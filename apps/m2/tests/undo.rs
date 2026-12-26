//! Undo kept with the song (WRITE-23): a change `m2` makes while the app is closed is a step of the
//! song's one history, the agent's, by the name it gives (AGENT-10), which the app reads back when
//! it opens the song, and undoes.

mod app;

use app::{App, m2_in, said};
use serde_json::json;

#[test]
fn a_change_m2_made_while_the_app_was_closed_is_undone_in_the_app() {
    let mut before = String::new();
    let a = App::open("first-song", |song| {
        before = std::fs::read_to_string(song.join("data/arrangement.json")).unwrap();
        let home = song.parent().unwrap().join("m2-home");
        let o = m2_in(&home, &["tempo", song.to_str().unwrap(), "128", "--as", "Claude", "--why", "faster"], &[]);
        assert!(o.status.success(), "{}", said(&o));
    });
    let top = a.top();
    assert_eq!((&top["source"], &top["by"], &top["name"]), (&json!("agent"), &json!("Claude"), &json!("faster")), "{top}");
    assert_ne!(a.read("data/arrangement.json"), before);
    let o = a.m2(&["undo", a.dir(), "--as", "Claude"]);
    assert!(o.status.success(), "{}", said(&o));
    assert_eq!(a.read("data/arrangement.json"), before, "undone in the app, byte for byte");
}

// WRITE-23 (review U6): what `m2` tells agents says so: a write with the app closed is an undo step
// of the song's history, never "undo isn't kept".
#[test]
fn m2s_notes_say_a_write_with_the_app_closed_is_kept_for_undo() {
    let home = std::env::temp_dir().join(format!("m2-undo-notes-{}", std::process::id()));
    let o = m2_in(&home, &["docs", "commands"], &[]);
    let notes = String::from_utf8_lossy(&o.stdout).replace('\n', " ");
    assert!(o.status.success(), "{}", said(&o));
    assert!(!notes.contains("undo isn't kept"), "the notes still say undo isn't kept");
    assert!(notes.contains("an undo step of the song's history"), "{notes}");
}

// AGENT-4 (#290): `m2 undo` names every file it put back, with the app open or closed. A phrase moved
// on two lanes is one step, named by the first of them.
#[test]
fn m2_undo_names_every_file_it_put_back() {
    const MOVE: [&str; 9] = ["move-phrase", "bass/notes", "bass/cutoff", "--from", "3", "--until", "5", "--by", "8"];
    const FILES: [&str; 2] = ["data/bass/cutoff.json", "data/bass/notes.json"];
    let names = |o: &std::process::Output| {
        let out = String::from_utf8_lossy(&o.stdout).into_owned();
        assert!(o.status.success() && FILES.iter().all(|f| out.contains(f)), "{}", said(o));
    };
    let a = App::open("first-song", |song| {
        let home = song.parent().unwrap().join("m2-home");
        let dir = song.to_str().unwrap();
        let o = m2_in(&home, &[&["clips", dir][..], &MOVE, &["--as", "Claude"]].concat(), &[]);
        assert!(o.status.success(), "{}", said(&o));
        names(&m2_in(&home, &["undo", dir, "--as", "Claude"], &[]));
    });
    let o = a.m2(&[&["clips", a.dir()][..], &MOVE, &["--as", "Claude", "--why", "the pickup later"]].concat());
    assert!(o.status.success(), "{}", said(&o));
    let o = a.m2(&["undo", a.dir(), "--as", "Claude"]);
    names(&o);
    assert!(said(&o).contains("undid the pickup later in the open app"), "{}", said(&o));
}

// AGENT-4, WRITE-23: with the app closed, `m2 undo` takes back the agent's own newest step from the
// song's history, by the rule the app keeps: another agent's step is refused, changing nothing.
#[test]
fn m2_undo_with_the_app_closed_takes_back_only_its_own_newest_step() {
    let home = std::env::temp_dir().join(format!("m2-undo-closed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let song = home.join("song");
    let dir = song.to_str().unwrap();
    let o = m2_in(&home, &["new", dir, "--example", "first-song"], &[]);
    assert!(o.status.success(), "{}", said(&o));
    let read = || std::fs::read_to_string(song.join("data/arrangement.json")).unwrap();
    let before = read();
    let o = m2_in(&home, &["tempo", dir, "128", "--as", "Claude", "--why", "faster"], &[]);
    assert!(o.status.success(), "{}", said(&o));
    let after = read();
    assert_ne!(after, before);

    let o = m2_in(&home, &["undo", dir, "--as", "Codex"], &[]);
    assert!(!o.status.success() && said(&o).contains("Claude's (faster), not Codex's"), "{}", said(&o));
    assert_eq!(read(), after, "another agent's step stays");

    let o = m2_in(&home, &["undo", dir, "--as", "Claude"], &[]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(String::from_utf8_lossy(&o.stdout).contains("undid faster"), "{}", said(&o));
    assert_eq!(read(), before, "undone, byte for byte");

    let o = m2_in(&home, &["undo", dir, "--as", "Claude"], &[]);
    assert!(!o.status.success() && said(&o).contains("nothing to undo"), "{}", said(&o));
    let _ = m2_song::pack::remove_tree(&home);
}

/// Undoes with `undo`, one `m2 undo` after another, what `edit` did: a change to the kick's code,
/// the chords written over by hand with `velocity`, and a phrase of theirs moved. Each puts back
/// every byte of both files, so the one before it still applies (ARR-10, WRITE-21, WRITE-24).
fn three_steps_back(song: &std::path::Path, velocity: &str, m2: &dyn Fn(&[&str]) -> std::process::Output, undo: &dyn Fn(usize)) {
    let dir = song.to_str().unwrap();
    let files = || ["tracks/kick.ts", "data/keys/chords.json"].map(|f| std::fs::read_to_string(song.join(f)).unwrap());
    let run = |args: &[&str]| {
        let o = m2(args);
        assert!(o.status.success(), "{velocity}: {args:?}: {}", said(&o));
    };
    let hand = song.parent().unwrap().join("chords.json");
    std::fs::write(&hand, files()[1].replace("\"velocity\": 0.75", &format!("\"velocity\": {velocity}"))).unwrap();
    let mut trees = vec![files()];
    run(&["edit", dir, "tracks/kick.ts", "--old", "ms(150)", "--new", "ms(120)", "--as", "Claude"]);
    trees.push(files());
    run(&["write", dir, "data/keys/chords.json", hand.to_str().unwrap(), "--as", "Claude"]);
    trees.push(files());
    assert_eq!(trees[2][1], std::fs::read_to_string(&hand).unwrap(), "{velocity}: written as it is");
    run(&["clips", dir, "move-phrase", "keys/chords", "--from", "0", "--until", "4", "--by", "1", "--beats", "--as", "Claude"]);
    trees.push(files());
    assert!(trees.windows(2).all(|w| w[0] != w[1]), "{velocity}: each is a step");
    for i in (0..3).rev() {
        undo(i);
        assert!(files() == trees[i], "{velocity}: undo {} puts every byte back", 3 - i);
    }
}

// ARR-10, WRITE-21, WRITE-24: with the app closed, `m2 undo` after an edit of clips puts back a
// lane's file as it was written, `0.50` and all, so the steps before it are undone after it.
#[test]
fn m2_undo_of_a_clip_edit_keeps_a_file_written_by_hand_and_the_steps_before_it() {
    let home = std::env::temp_dir().join(format!("m2-undo-by-hand-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for (n, velocity) in ["0.5", "0.50", "5e-1"].iter().enumerate() {
        let song = home.join(format!("song{n}/first-song"));
        let dir = song.to_str().unwrap();
        let o = m2_in(&home, &["new", dir, "--example", "first-song"], &[]);
        assert!(o.status.success(), "{}", said(&o));
        three_steps_back(&song, velocity, &|args| m2_in(&home, args, &[]), &|i| {
            let o = m2_in(&home, &["undo", dir, "--as", "Claude"], &[]);
            assert!(o.status.success(), "{velocity}: undo {}: {}", 3 - i, said(&o));
        });
        let o = m2_in(&home, &["undo", dir, "--as", "Claude"], &[]);
        assert!(!o.status.success() && said(&o).contains("nothing to undo"), "{velocity}: {}", said(&o));
    }
    let _ = m2_song::pack::remove_tree(&home);
}

// The same with the song open in the app, which makes the edits and takes them back, then redoes
// them.
#[test]
fn the_app_undoes_a_clip_edit_of_a_file_written_by_hand_and_the_steps_before_it() {
    let a = App::open("first-song", |_| ());
    three_steps_back(&a.song, "0.50", &|args| a.m2(args), &|i| {
        let o = a.m2(&["undo", a.dir(), "--as", "Claude"]);
        assert!(o.status.success(), "undo {}: {}", 3 - i, said(&o));
    });
    assert!(a.top().is_null(), "nothing left: {}", a.top());
    for i in 0..3 {
        a.running.state.graph.redo(a.session).unwrap_or_else(|e| panic!("redo {i}: {e:?}"));
    }
    assert!(a.read("tracks/kick.ts").contains("ms(120)"));
    let keys: serde_json::Value = serde_json::from_str(&a.read("data/keys/chords.json")).unwrap();
    assert_eq!(keys["clips"].as_array().unwrap().iter().filter(|c| c["start"] == json!(1)).count(), 1, "the phrase, moved again: {keys}");
}
