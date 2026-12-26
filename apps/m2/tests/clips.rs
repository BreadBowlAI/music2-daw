//! `m2 clips` (8b.5, WRITE-18): clip gestures from the terminal, by id or by place, each one edit;
//! and a refusal that changes nothing while another process holds the project.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use m2_song::{ControlLane, LaneData, LaneKind};

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (f, t) = (e.path(), to.join(e.file_name()));
        if f.is_dir() { copy(&f, &t) } else { std::fs::copy(&f, &t).map(drop).unwrap() }
    }
}

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        // Read-only files too: a pack m2 installed in a HOME here (PACK-16).
        let _ = m2_song::pack::remove_tree(&self.0);
    }
}

fn m2(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_m2")).env("HOME", m2_song::pack::test_home()).args(args).output().unwrap()
}

fn said(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Run `m2 clips <dir> args…`, which must succeed: what it said.
fn ok(dir: &str, args: &[&str]) -> String {
    let o = m2(&[&["clips", dir][..], args].concat());
    assert!(o.status.success(), "{args:?}: {}", said(&o));
    said(&o)
}

#[test]
fn clip_gestures_from_the_terminal() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-clips-cli-{}", std::process::id())));
    let song = temp.0.join("first-song");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-song"), &song);
    let (dir, hits) = (song.to_str().unwrap(), song.join("data/kick/hits.json"));
    let read = || std::fs::read_to_string(&hits).unwrap();
    let before = read();

    // By id, at a place: bar 9 is beat 32 in 4/4.
    let out = ok(dir, &["move", "kick/hits:my53vvkc", "--by", "32"]);
    assert!(out.contains("clip at bar 1 (8 bars) → clip at bar 9 (8 bars)"), "{out}");
    assert!(read().contains("{\"id\": \"my53vvkc\", \"start\": 32, \"length\": 32"));
    // By place: the clip that starts at bar 9; a copy made by duplicate lands at bar 17.
    let out = ok(dir, &["duplicate", "kick/hits@9"]);
    let made = out.lines().find_map(|l| l.trim().strip_prefix("made kick/hits:")).unwrap_or_else(|| panic!("{out}"));
    // AGENT-30: each clip made is said with its place.
    let (made, place) = made.split_once(' ').unwrap_or_else(|| panic!("{out}"));
    assert_eq!(place, "(bar 17)", "{out}");
    let made = made.to_string();
    assert!(read().contains(&format!("{{\"id\": \"{made}\", \"start\": 64, \"length\": 32")), "{}", read());
    ok(dir, &["delete", &format!("kick/hits:{made}")]);
    ok(dir, &["move", "kick/hits:my53vvkc", "--by", "-32"]);
    assert_eq!(read(), before, "moved back");
    // The left edge to bar 1 beat 2, and back: the notes stay where they play.
    ok(dir, &["resize", "kick/hits:my53vvkc", "--start", "1.2", "--length", "31"]);
    assert!(read().contains("{\"id\": \"my53vvkc\", \"start\": 1, \"length\": 31"), "{}", read());
    ok(dir, &["resize", "kick/hits:my53vvkc", "--start", "1", "--length", "32"]);
    assert_eq!(read(), before, "trimmed back");
    let out = ok(dir, &["create", "kick/hits", "--at", "9.3.2"]);
    assert!(out.contains("clip at bar 9 (1 bar)"), "{out}");
    let out = ok(dir, &["create", "kick/hits", "--at", "40", "--beats", "--length", "2"]);
    assert!(out.contains("clip at bar 11 (0.5 bars)"), "{out}");
    let gesture = song.join("gesture.json");
    std::fs::write(&gesture, r#"{"op": "move", "clips": [{"module": "kick", "lane": "hits", "id": "my53vvkc"}], "by": 0, "to": {"module": "hats", "lane": "hits"}}"#).unwrap();
    ok(dir, &["json", gesture.to_str().unwrap()]);
    assert!(std::fs::read_to_string(song.join("data/hats/hits.json")).unwrap().contains("my53vvkc"));

    // Refused in words, and nothing changes.
    let now = read();
    for (args, says) in [
        // What isn't there: said whole, as the user reads it.
        (&["move", "kick/hits:nothere", "--by", "1"][..], "error: Kick's hits lane has no clip `nothere` now.\n"),
        (&["delete", "nosuch/notes:abc"][..], "error: There's no track `nosuch`.\n"),
        (&["delete", "bass/nolane:abc"][..], "error: Bass has no lane `nolane`.\n"),
        (&["move", "kick/hits@9.3.2", "--by", "1", "--to", "bass/cutoff"][..], "A notes clip can't go on an automation lane"),
        (&["create", "kick/hits", "--at", "9.5"][..], "bar 9 has 4 beats"),
        (&["delete", "kick/hits"][..], "isn't a clip"),
        (&["fold", "kick/hits:x"][..], "create, move, resize, split"),
        (&["delete", "kick/hits@9.3.2", "--copy"][..], "`--copy` isn't a flag of"),
    ] {
        let o = m2(&[&["clips", dir][..], args].concat());
        assert!(!o.status.success() && said(&o).contains(says), "{args:?}: {}", said(&o));
    }
    assert_eq!(read(), now);

    // WRITE-18: another process holds the project: refused, naming it, and nothing changes.
    let held = m2_session::lock::acquire(&song, "music2", m2_session::lock::RETRY).unwrap();
    let refused = m2(&["clips", dir, "delete", "kick/hits@9.3.2"]);
    assert!(!refused.status.success() && said(&refused).contains("music2"), "{}", said(&refused));
    assert_eq!(read(), now);
    drop(held);
}

// AGENT-27: an edit that wrote a file says so, however little it moved, its two sides told apart;
// only one that wrote nothing says "nothing to write".
#[test]
fn only_an_edit_that_wrote_nothing_says_nothing_to_write() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-clips-cli-said-{}", std::process::id())));
    let song = temp.0.join("first-song");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-song"), &song);
    let dir = song.to_str().unwrap();
    let read = || ["bass/notes", "bass/cutoff"].map(|l| std::fs::read_to_string(song.join(format!("data/{l}.json"))).unwrap());
    let points = song.join("points.json");
    let point = r#"{"op": "points", "clip": {"module": "bass", "lane": "cutoff", "id": "adp0sw76"}, "points": [[0, 300], [16, 2100]], "length": 16}"#;
    std::fs::write(&points, point).unwrap();
    let points = points.to_str().unwrap();
    let (notes, cutoff) = ("bass/notes:db9f9t5s", "bass/cutoff:adp0sw76");
    for (args, says) in [
        // Half a beat on: a clip, then two lanes' together.
        (
            &["move", notes, "--by", "0.5", "--beats"][..],
            "data/bass/notes.json: clip at bar 1 (8 bars) → clip at bar 1 beat 1.5 (8 bars) (revision ",
        ),
        (
            &["move", notes, cutoff, "--by", "0.25", "--beats"],
            "2 files (data/bass/cutoff.json, data/bass/notes.json): \
             Bass cutoff: clip at bar 1 (4 bars); Bass notes: clip at bar 1 beat 1.5 (8 bars) → \
             Bass cutoff: clip at bar 1 beat 1.25 (4 bars); Bass notes: clip at bar 1 beat 1.75 (8 bars) (revision ",
        ),
        // A point's value, with as many points.
        (
            &["json", points],
            "data/bass/cutoff.json: clip at bar 1 (4 bars), 2 points → clip at bar 1 (4 bars), 2 points, changed (revision ",
        ),
        // Nothing asked, and the same again.
        (&["move", notes, "--by", "0", "--beats"], "no change: nothing to write"),
        (&["json", points], "no change: nothing to write"),
    ] {
        let before = read();
        let out = ok(dir, args);
        assert_eq!(out.contains("nothing to write"), read() == before, "{args:?}: {out}");
        assert!(out.starts_with(says), "{args:?}: {out}");
    }
}

// Split at a place, join back, quantize: each one edit, from the terminal.
#[test]
fn split_join_and_quantize_from_the_terminal() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-clips-cli-sjq-{}", std::process::id())));
    let song = temp.0.join("first-song");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-song"), &song);
    let (dir, notes) = (song.to_str().unwrap(), song.join("data/bass/notes.json"));
    let read = || std::fs::read_to_string(&notes).unwrap();
    let before = read();
    let out = ok(dir, &["split", "bass/notes:db9f9t5s", "--at", "5"]);
    let second = out.lines().find_map(|l| l.trim().strip_prefix("made bass/notes:")).unwrap_or_else(|| panic!("{out}"));
    let (second, place) = second.split_once(' ').unwrap_or_else(|| panic!("{out}"));
    assert_eq!(place, "(bar 5)", "{out}");
    let second = second.to_string();
    assert!(
        read().contains("{\"id\": \"db9f9t5s\", \"start\": 0, \"length\": 16")
            && read().contains(&format!("{{\"id\": \"{second}\", \"start\": 16"))
    );
    ok(dir, &["join", "bass/notes:db9f9t5s", &format!("bass/notes:{second}")]);
    assert_eq!(read(), before, "joined back, as it was");
    ok(dir, &["quantize", "bass/notes@1", "--grid", "1"]);
    assert!(!read().contains("\"start\": 0.75"), "on the beat now");
    let o = m2(&["clips", dir, "quantize", "bass/notes@1"]);
    assert!(!o.status.success() && said(&o).contains("--grid"), "{}", said(&o));
}

// ARR-10: a phrase of the bass, bars 3 and 4, half a beat later with its cutoff's curve: one command,
// and one `m2 undo` puts both files back; `--copy` leaves them and puts a copy bars later.
#[test]
fn a_phrase_from_the_terminal() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-clips-cli-phrase-{}", std::process::id())));
    let song = temp.0.join("first-song");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-song"), &song);
    let dir = song.to_str().unwrap();
    let files = || {
        ["bass/notes", "bass/cutoff", "bass/drop", "kick/hits"]
            .map(|l| std::fs::read_to_string(song.join(format!("data/{l}.json"))).unwrap())
    };
    let before = files();
    let phrase = ["move-phrase", "bass/notes", "bass/cutoff", "--from", "3", "--until", "5", "--by"];

    let out = ok(dir, &[&phrase[..], &["0.5"]].concat());
    assert!(out.contains("2 files (data/bass/cutoff.json, data/bass/notes.json)"), "{out}");
    let made = out.lines().filter(|l| l.trim().starts_with("made bass/")).count();
    assert_eq!(made, 3, "the notes' two parts, and the curve, which ends with the phrase: {out}");
    let now = files();
    assert!(now[0] != before[0] && now[1] != before[1]);
    assert_eq!(now[2..], before[2..], "a lane it doesn't name stays");
    for (i, id) in [(0, "db9f9t5s"), (1, "adp0sw76")] {
        assert!(now[i].contains(&format!("{{\"id\": \"{id}\", \"start\": 0, \"length\": 8")), "{}", now[i]);
        assert!(now[i].contains("\"start\": 8.5, \"length\": 8"), "{}", now[i]);
    }
    let o = m2(&["undo", dir]);
    assert!(o.status.success(), "{}", said(&o));
    assert_eq!(files(), before, "one step back");

    // In beats, and a copy: the clips there stay whole.
    let copied = ["move-phrase", "bass/notes", "bass/cutoff", "--from", "8", "--until", "16", "--by", "32", "--copy", "--beats"];
    let out = ok(dir, &copied);
    assert_eq!(out.matches("(bar 11)").count(), 2, "{out}");
    for (now, before) in files().iter().zip(&before).take(2) {
        let kept = before.lines().find(|l| l.contains("\"start\": 0, \"length\"")).unwrap();
        assert!(now.contains(kept.trim_end_matches(',')), "{now}");
    }

    let was = files();
    for (args, says) in [
        (&phrase[..], "--by"),
        (&["move-phrase", "bass/notes", "--from", "3", "--by", "1"], "--until"),
        (&["move-phrase", "bass/notes:db9f9t5s", "--from", "3", "--until", "5", "--by", "1"], "bass/notes:db9f9t5s"),
        (
            &["move-phrase", "bass/notes", "--from", "30", "--until", "32", "--by", "1"],
            "Nothing on the lanes picked is between bar 30 beat 1 and bar 32 beat 1",
        ),
    ] {
        let o = m2(&[&["clips", dir][..], args].concat());
        assert!(!o.status.success() && said(&o).contains(says), "{args:?}: {}", said(&o));
    }
    assert_eq!(files(), was, "nothing written");
}

// ARR-10, FMT-8a (F4 of #298): from the terminal, whose ids are derived and not drawn: a phrase put on
// an automation clip plays over it, whatever its id, on its place or a hair off it, moved or copied;
// `m2 undo` puts every byte back; and the one id nothing comes after is refused, with nothing written.
#[test]
fn a_phrase_plays_over_what_it_lands_on() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-clips-cli-over-{}", std::process::id())));
    let song = temp.0.join("first-song");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-song"), &song);
    let (dir, file) = (song.to_str().unwrap(), song.join("data/bass/cutoff.json"));
    let read = || std::fs::read_to_string(&file).unwrap();
    let kind = LaneKind::Control { unit: None };
    let plays = |beat: f64| match LaneData::read(&read(), &kind).unwrap() {
        LaneData::Control { clips, .. } => ControlLane::new(clips).value_at(beat, -1.0),
        other => panic!("{other:?}"),
    };
    let write = |start: &str, id: &str, at: &str| {
        let clip = |id: &str, start: &str, length: &str, hz: &str| {
            format!("{{\"id\": \"{id}\", \"start\": {start}, \"length\": {length}, \"points\": [[0, {hz}]]}}")
        };
        let (phrase, there) = (clip("c0000001", start, "0.5", "300"), clip(id, at, "4", "1500"));
        std::fs::write(&file, format!("{{\"unit\": \"hz\", \"clips\": [\n  {phrase},\n  {there}\n]}}\n")).unwrap();
        read()
    };
    for (id, from, until, by, at) in [
        ("zzzzzzzz", "0", "4", "8", "8"),
        ("zzzzzzzzzzzzzzzy", "0", "4", "8", "8"),
        ("c0000002", "0.1", "0.6", "0.7", "0.8"),
        ("zzzzzzzz", "0.1", "0.6", "0.7", "0.8"),
    ] {
        for copy in [&[][..], &["--copy"]] {
            let was = write(from, id, at);
            let phrase = ["move-phrase", "bass/cutoff", "--from", from, "--until", until, "--by", by, "--beats"];
            ok(dir, &[&phrase[..], copy].concat());
            let start: f64 = at.parse().unwrap();
            let heard = [start, start + 0.25, start + 0.6].map(&plays);
            assert_eq!(heard, [300.0, 300.0, 1500.0], "{from} by {by} onto {id} {copy:?}: {}", read());
            assert!(read().contains(&format!("{{\"id\": \"{id}\", \"start\": {at}, \"length\": 4")), "{}", read());
            let o = m2(&["undo", dir]);
            assert!(o.status.success() && read() == was, "{}{}", said(&o), read());
        }
    }
    let was = write("0", "zzzzzzzzzzzzzzzz", "8");
    let o = m2(&["clips", dir, "move-phrase", "bass/cutoff", "--from", "0", "--until", "4", "--by", "8", "--beats"]);
    assert!(!o.status.success(), "{}", said(&o));
    for word in ["bar 3", "`zzzzzzzzzzzzzzzz`", "No id is left after that one", "data/bass/cutoff.json"] {
        assert!(said(&o).contains(word), "{word}: {}", said(&o));
    }
    assert_eq!(read(), was, "nothing written");
}

// ARR-10 (F9 of #298): from the terminal, a phrase whose rest would start before the song is refused,
// moved or copied, though its clip wouldn't, with no file changed and nothing to undo.
#[test]
fn a_phrase_never_starts_before_the_song() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-clips-cli-start-{}", std::process::id())));
    let song = temp.0.join("first-song");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-song"), &song);
    let (dir, file) = (song.to_str().unwrap(), song.join("data/bass/cutoff.json"));
    let was = "{\"unit\": \"hz\", \"clips\": [\n  {\"id\": \"c0000001\", \"start\": 2, \"length\": 1, \"points\": [[0, 300]]}\n]}\n";
    std::fs::write(&file, was).unwrap();
    let notes = std::fs::read_to_string(song.join("data/bass/notes.json")).unwrap();
    for (args, says) in [
        (
            &["--from", "0", "--until", "4", "--by", "-1", "--beats"][..],
            "The phrase can't start before the song starts: the phrase starts where the song does",
        ),
        (&["--from", "1", "--until", "2", "--by", "-1"], "it can only go later"),
        (&["--from", "1", "--until", "4", "--by", "-1.5", "--beats", "--copy"], "it can go 1 beat earlier at most"),
        (&["bass/notes", "--from", "2", "--until", "4", "--by", "-3", "--beats"], "it can go 2 beats earlier at most"),
    ] {
        let o = m2(&[&["clips", dir, "move-phrase", "bass/cutoff"][..], args].concat());
        assert!(!o.status.success() && said(&o).contains(says), "{args:?}: {}", said(&o));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), was, "{args:?}");
        assert_eq!(std::fs::read_to_string(song.join("data/bass/notes.json")).unwrap(), notes, "{args:?}");
    }
    let o = m2(&["undo", dir]);
    assert!(!o.status.success() && said(&o).contains("there is nothing to undo"), "{}", said(&o));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), was);
}

// HOME-2, G9: `m2 unautomate` puts what the lane plays at a place (else its fallback) back in the
// code and takes the lane file away; it takes the lock.
#[test]
fn unautomate_from_the_terminal() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-unautomate-cli-{}", std::process::id())));
    let song = temp.0.join("first-song");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/first-song"), &song);
    let dir = song.to_str().unwrap();
    let bass = std::fs::read_to_string(song.join("tracks/bass.ts")).unwrap();
    let held = m2_session::lock::acquire(&song, "music2", m2_session::lock::RETRY).unwrap();
    let refused = m2(&["unautomate", dir, "bass/cutoff"]);
    assert!(!refused.status.success() && said(&refused).contains("music2"), "{}", said(&refused));
    drop(held);
    // Bar 3 is beat 8, half way up the cutoff's rise from 300 to 2200 Hz.
    let o = m2(&["unautomate", dir, "bass/cutoff", "--at", "3"]);
    assert!(o.status.success() && said(&o).contains("cutoff automated → cutoff hz(1250)"), "{}", said(&o));
    assert_eq!(
        std::fs::read_to_string(song.join("tracks/bass.ts")).unwrap(),
        bass.replace("lane.control(\"cutoff\", \"hz\", hz(500))", "hz(1250)")
    );
    assert!(!song.join("data/bass/cutoff.json").exists());
    let o = m2(&["unautomate", dir, "bass/drop"]);
    assert!(o.status.success(), "{}", said(&o));
    let o = m2(&["unautomate", dir, "bass/notes"]);
    assert!(!o.status.success() && said(&o).contains("isn't an automation lane"), "{}", said(&o));
    let o = m2(&["unautomate", dir, "nosuch/cutoff"]);
    assert!(!o.status.success() && said(&o).ends_with("error: There's no track `nosuch`.\n"), "said whole: {}", said(&o));
}
