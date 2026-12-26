//! DIAG-8: `m2 check --strict` fails while a part of the song is left out, and says which as JSON;
//! a part that rests, and a warning alone, pass. Plain `m2 check` answers as it did. DIAG-9:
//! `m2 listen --strict`, `m2 compare --strict` and `m2 render --strict` refuse such a song, and a
//! preview of a change says whose part it is. They read the codes, never the words.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

/// A song of two tones, `lead` and `backing`, each playing its lane `notes`; removed after.
struct Song(PathBuf);

const TOML: &str =
    "[project]\nname = \"Two tones\"\nformat = 1\nsample_rate = 48000\n\n[dependencies]\n\"@m2/core\" = \"2\"\nstd = \"0.10\"\n";

const CODE: &str = "import { poly, song, track } from '@m2/core';\n\
    import { adsr, osc, vca } from 'std/dsp';\n\
    import { master, mixer } from 'std/mix';\n\
    const tone = (id: string) => track(id, ({ lane }) =>\n  \
      poly(lane.notes('notes'), n => vca(osc.sine(n.pitch), adsr(n.gate, { attack: 0.01, decay: 0.03, sustain: 0.2, release: 0.05 })), { voices: 2 }));\n\
    const [lead, backing] = [tone('lead'), tone('backing')];\n\
    export default song(() => master(mixer({ lead: lead.out, backing: backing.out })));\n";

/// One clip of a bar, holding `notes`.
fn clip(notes: &str) -> String {
    format!("{{\n  \"clips\": [\n    {{\"id\": \"one\", \"start\": 0, \"length\": 4, \"notes\": [{notes}]}}\n  ]\n}}\n")
}

const NOTE: &str = r#"{"pitch": 72, "start": 0, "length": 3, "velocity": 0.5}"#;
/// A field no m2 knows.
const REFUSED: &str = r#"{"pitch": 72, "start": 0, "length": 3, "velocity": 0.5, "futureField": 1}"#;

impl Song {
    fn new(tag: &str) -> Song {
        let s = Song(std::env::temp_dir().join(format!("m2-check-{tag}-{}", std::process::id())));
        s.remove();
        s.put("music2.toml", TOML);
        s.put("song.ts", CODE);
        s.put("data/lead/notes.json", &clip(NOTE));
        s.put("data/backing/notes.json", &clip(NOTE));
        s
    }

    fn put(&self, name: &str, text: &str) {
        let p = self.0.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn dir(&self) -> &str {
        self.0.to_str().unwrap()
    }

    fn remove(&self) {
        let _ = std::fs::remove_dir_all(&self.0);
        // Read-only files too: a pack m2 installed in it (PACK-16).
        let _ = m2_song::pack::remove_tree(&self.home());
    }

    /// Every file of the song, with its bytes.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                if e.path().is_dir() { walk(&e.path(), out) } else { drop(out.insert(e.path(), std::fs::read(e.path()).unwrap())) }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.0, &mut out);
        out
    }

    /// `m2 <args>` with a HOME of this song's own: a listen or a compare waits for another of the same
    /// HOME, and says so, and the tests of other files listen in the one they share.
    fn heard(&self, args: &[&str]) -> Output {
        m2_in(&self.home(), args)
    }

    fn home(&self) -> PathBuf {
        self.0.with_extension("home")
    }

    /// `m2 check --strict --json`: its exit status, and its problems as (severity, code, module,
    /// file). It wrote nothing, `ok` says what the status does, and `--strict` alone and `m2 build`
    /// end the same way.
    fn strict(&self) -> (i32, Vec<[String; 4]>) {
        let before = self.files();
        let o = m2(&["check", self.dir(), "--strict", "--json"]);
        let status = o.status.code().unwrap();
        let said: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {o:?}"));
        assert_eq!(said["ok"].as_bool(), Some(status == 0), "{said:#}");
        assert_eq!(said.as_object().unwrap().len(), 2, "{said:#}");
        for args in [["check", self.dir(), "--strict"], ["build", "--strict", self.dir()]] {
            assert_eq!(m2(&args).status.code(), Some(status), "{args:?}");
        }
        assert!(self.files() == before, "it wrote in the song");
        let problems = said["problems"].as_array().unwrap().iter().map(|p| {
            assert!(p["message"].as_str().is_some_and(|m| !m.is_empty()), "{p}");
            ["severity", "code", "module", "src"].map(|k| p[k].as_str().unwrap_or_default().to_string())
        });
        (status, problems.collect())
    }
}

impl Drop for Song {
    fn drop(&mut self) {
        self.remove();
    }
}

fn m2(args: &[&str]) -> Output {
    m2_in(&m2_song::pack::test_home(), args)
}

fn m2_in(home: &Path, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_m2"));
    c.env("HOME", home).env("M2_AUDIO", "none").env("M2_MIDI", "none").env("M2_REGISTRY", "none");
    c.args(args).output().unwrap()
}

/// `m2 check --json`: the graph, from a song that builds.
fn graph(s: &Song) -> Value {
    let o = m2(&["check", s.dir(), "--json"]);
    assert_eq!(o.status.code(), Some(0), "{o:?}");
    serde_json::from_slice(&o.stdout).unwrap()
}

fn problem(severity: &str, code: &str, module: &str, src: &str) -> [String; 4] {
    [severity, code, module, src].map(String::from)
}

// A song with nothing left out passes: every note played, a clip with no notes, no file at all.
#[test]
fn a_song_that_plays_as_written_passes() {
    let s = Song::new("whole");
    assert_eq!(s.strict(), (0, vec![]), "every note plays");
    s.put("data/lead/notes.json", &clip(""));
    assert_eq!(s.strict(), (0, vec![]), "the lead rests");
    std::fs::remove_file(s.0.join("data/lead/notes.json")).unwrap();
    assert_eq!(s.strict(), (0, vec![]), "the lead has no notes yet");
}

// FMT-9, #268: a lane file that is refused leaves its part silent, which plain `m2 check` can't
// tell from a rest: the same status and the same graph. Strictly, it fails, naming the lane's file.
#[test]
fn a_refused_lane_fails_and_plain_check_answers_as_it_did() {
    let s = Song::new("refused");
    s.put("data/lead/notes.json", &clip(""));
    let rests = graph(&s);
    s.put("data/lead/notes.json", &clip(REFUSED));
    assert_eq!(graph(&s), rests, "plain check: exit 0 and the graph");
    assert_eq!(s.strict(), (1, vec![problem("error", "lane.invalid", "lead", "data/lead/notes.json")]));
    // Both are listed, not the first alone.
    s.put("data/backing/notes.json", "{");
    let (status, found) = s.strict();
    assert_eq!((status, found.len()), (1, 2), "{found:?}");
    assert!(found.contains(&problem("error", "lane.invalid", "backing", "data/backing/notes.json")), "{found:?}");
}

// The rule is the severity: a lane in another unit, and a sample that isn't there, fail too.
#[test]
fn whatever_leaves_a_part_out_fails() {
    let s = Song::new("others");
    s.put(
        "song.ts",
        &CODE
            .replace(
                "export default",
                "const wide = track('wide', ({ lane }) => osc.sine(lane.control('tone', 'hz', 220)));\nexport default",
            )
            .replace("backing: backing.out }", "backing: backing.out, wide: wide.out }"),
    );
    assert_eq!(s.strict(), (0, vec![]));
    s.put(
        "data/wide/tone.json",
        "{\n  \"unit\": \"db\",\n  \"clips\": [\n    {\"id\": \"one\", \"start\": 0, \"length\": 4, \"points\": [[0, -6]]}\n  ]\n}\n",
    );
    assert_eq!(s.strict(), (1, vec![problem("error", "lane.unit-mismatch", "wide", "data/wide/tone.json")]));

    let s = Song::new("sample");
    s.put(
        "song.ts",
        &CODE
            .replace(
                "const [lead",
                "import { sampler } from 'std/sampler';\nconst hit = track('hit', ({ lane }) => sampler(lane.notes('notes'), { sample: 'gone.wav' }));\nconst [lead",
            )
            .replace("backing: backing.out }", "backing: backing.out, hit: hit.out }"),
    );
    let (status, found) = s.strict();
    assert_eq!((status, found.len()), (1, 1), "{found:?}");
    assert_eq!(found[0][..3], problem("error", "asset.missing", "hit", "")[..3], "{found:?}");
}

// A warning alone passes, and is listed: data no lane reads leaves nothing of the song out.
#[test]
fn a_warning_alone_passes() {
    let s = Song::new("warning");
    s.put("data/lead/old.json", &clip(NOTE));
    assert_eq!(s.strict(), (0, vec![problem("warning", "data.unclaimed", "lead", "data/lead/old.json")]));
}

// Code that doesn't build, and a manifest that doesn't read, answer in the same form.
#[test]
fn a_song_that_doesnt_build_answers_in_the_same_form() {
    let s = Song::new("build");
    s.put("song.ts", &CODE.replace("lead: lead.out", "lead: snare.out"));
    let (status, found) = s.strict();
    assert_eq!((status, found.len()), (1, 1), "{found:?}");
    assert_eq!(found[0][..2], problem("error", "code.build", "", "")[..2], "{found:?}");
    assert!(found[0][3].starts_with("song.ts:"), "{found:?}");
    s.put("music2.toml", &TOML.replace("\"Two tones\"", "\"Two tones"));
    let (status, found) = s.strict();
    assert_eq!((status, found[0][1].as_str()), (1, "manifest.invalid"), "{found:?}");
}

// FMT-9: a refused lane still leaves the rest of the song to edit, and putting it right passes.
#[test]
fn a_song_that_fails_can_still_be_edited() {
    let s = Song::new("edit");
    s.put("data/lead/notes.json", &clip(REFUSED));
    let o = m2(&["tempo", s.dir(), "96"]);
    assert!(o.status.success(), "{o:?}");
    assert_eq!(std::fs::read_to_string(s.0.join("data/lead/notes.json")).unwrap(), clip(REFUSED), "the refused file is left as it is");
    assert_eq!(s.strict().0, 1);
    s.put("data/lead/notes.json", &clip(NOTE));
    assert_eq!(s.strict(), (0, vec![]));
}

/// A folder beside the songs for what a command writes; removed after.
struct Outputs(PathBuf);

impl Outputs {
    fn new(tag: &str) -> Outputs {
        let o = Outputs(std::env::temp_dir().join(format!("m2-check-{tag}-out-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&o.0);
        std::fs::create_dir_all(&o.0).unwrap();
        o
    }

    fn at(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }

    /// Every file in it, hidden ones too, with its bytes.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let files = std::fs::read_dir(&self.0).unwrap().flatten();
        files.map(|e| (e.file_name().into_string().unwrap(), std::fs::read(e.path()).unwrap())).collect()
    }

    /// A Tx that changes `was` to `now` in the lane file `file`, as an agent writes one.
    fn tx(&self, s: &Song, file: &str, was: &str, now: &str) -> String {
        let text = std::fs::read_to_string(s.0.join(file)).unwrap();
        let start = text.find(was).unwrap();
        let lane: Vec<&str> = file.split('/').collect();
        let tx = json!({
            "id": "tx-change", "base": {file: m2_song::Sha::of(text.as_bytes()).prefixed()}, "label": [was, now],
            "ops": [{"op": "text_edit", "file": file, "edits": [{"start": start, "end": start + was.len(), "expected": was, "text": now}]}],
            "expect": {"confined": {"ranges": {file: "whole"}, "lanes": [[lane[1], lane[2].trim_end_matches(".json")]]}},
        });
        let path = self.at("change.json");
        std::fs::write(&path, tx.to_string()).unwrap();
        path
    }
}

impl Drop for Outputs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `m2 listen <song> --bars 1 --json` and `more`: its exit status, its JSON, and the problems it
/// printed beside it. It wrote nothing in the song.
fn listen(s: &Song, more: &[&str]) -> (i32, Value, String) {
    let before = s.files();
    let o = s.heard(&[&["listen", s.dir(), "--bars", "1", "--json"], more].concat());
    assert!(s.files() == before, "it wrote in the song");
    let said = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {o:?}"));
    let printed = String::from_utf8(o.stderr).unwrap();
    let problem = |l: &&str| ["error: ", "warning: ", "notice: "].iter().any(|s| l.starts_with(s));
    (o.status.code().unwrap(), said, printed.lines().filter(problem).collect::<Vec<_>>().join("\n"))
}

/// The code and the module of each of `said`'s problems.
fn codes(said: &Value) -> Vec<(&str, &str)> {
    let all = said["problems"].as_array().unwrap_or_else(|| panic!("no problems: {said:#}"));
    all.iter().map(|p| (p["code"].as_str().unwrap(), p["module"].as_str().unwrap_or_default())).collect()
}

const LANE: (&str, &str) = ("lane.invalid", "lead");

// DIAG-9: a song with nothing left out is measured as without the flag, a part that rests and a
// warning alone included, and `ok` says so.
#[test]
fn a_strict_listen_measures_a_whole_song_as_it_did() {
    let s = Song::new("listen-whole");
    let same = || {
        let (status, plain, _) = listen(&s, &[]);
        assert!(status == 0 && plain.get("ok").is_none(), "{plain:#}");
        let (status, mut strict, _) = listen(&s, &["--strict"]);
        assert_eq!((status, strict.as_object_mut().unwrap().remove("ok")), (0, Some(json!(true))), "{strict:#}");
        assert_eq!(strict, plain);
        plain["silent"].clone()
    };
    assert_eq!(same(), json!([]));
    s.put("data/lead/notes.json", &clip(""));
    s.put("data/lead/old.json", &clip(NOTE));
    assert_eq!(same(), json!(["lead"]), "the lead rests, and data no lane reads is a warning");
}

// DIAG-9: a refused part measures as a rest does. Strictly, nothing is rendered and nothing written:
// no WAV, and the picture that was there stays. Whichever tracks are asked for.
#[test]
fn a_strict_listen_refuses_a_part_left_out() {
    let (s, out) = (Song::new("listen-refused"), Outputs::new("listen-refused"));
    s.put("data/lead/notes.json", &clip(REFUSED));
    let (status, plain, _) = listen(&s, &[]);
    assert!(status == 0 && plain.get("ok").is_none() && plain["silent"] == json!(["lead"]), "{plain:#}");
    std::fs::write(out.at("bands.png"), b"\x89PNG\r\n\x1a\nthe old picture").unwrap();
    let was = out.files();
    let (wav, png) = (out.at("mix.wav"), out.at("bands.png"));
    for more in [&["--strict", "--wav", &wav, "--png", &png][..], &["--strict", "--tracks", "backing"]] {
        let (status, said, _) = listen(&s, more);
        assert_eq!((status, &said["ok"], codes(&said)), (1, &json!(false), vec![LANE]), "{more:?}: {said:#}");
        assert_eq!(said.as_object().unwrap().len(), 2, "{said:#}");
        assert!(out.files() == was, "{more:?} left {:?}", out.files().keys());
    }
    // In words too, its status is what tells.
    assert_eq!(s.heard(&["listen", s.dir(), "--bars", "1", "--strict"]).status.code(), Some(1));
}

// DIAG-9, #275: a change that makes a lane unreadable leaves it playing what it had, so it measures
// as no difference. The preview says so, and strictly it is refused, naming the side.
#[test]
fn a_preview_says_whose_part_is_left_out() {
    let (s, out) = (Song::new("preview"), Outputs::new("preview"));
    let lead = "data/lead/notes.json";
    let refused = out.tx(&s, lead, "72, ", "60, \"futureField\": 1, ");
    let (status, said, printed) = listen(&s, &["--with", &refused]);
    assert!(status == 0 && said.get("ok").is_none(), "{said:#}");
    assert_eq!((&said["after"]["silent"], &said["difference"]["mix"]), (&json!([]), &Value::Null), "{said:#}");
    assert!(printed.contains("lane.invalid"), "it says the change isn't heard: {printed:?}");
    let wav = out.at("try.wav");
    let was = out.files();
    let (status, said, _) = listen(&s, &["--with", &refused, "--strict", "--wav", &wav]);
    assert_eq!((status, &said["ok"], said.as_object().unwrap().len()), (1, &json!(false), 3), "{said:#}");
    assert_eq!((codes(&said["before"]), codes(&said["after"])), (vec![], vec![LANE]));
    assert!(out.files() == was, "it left {:?}", out.files().keys());

    // A change that is read passes.
    let lower = out.tx(&s, lead, "72, ", "60, ");
    let (status, said, printed) = listen(&s, &["--with", &lower, "--strict"]);
    assert!(status == 0 && said["ok"] == json!(true) && said["difference"]["mix"].is_object(), "{said:#}");
    assert_eq!(printed, "");

    // The song's own part: a change beside it leaves it out of both, said once; one that puts it
    // right leaves it out of the song as it is alone.
    s.put(lead, &clip(REFUSED));
    let beside = out.tx(&s, "data/backing/notes.json", "72, ", "60, ");
    let (status, said, printed) = listen(&s, &["--with", &beside, "--strict"]);
    assert_eq!((status, codes(&said["before"]), codes(&said["after"])), (1, vec![LANE], vec![LANE]));
    assert_eq!(printed.matches("lane.invalid").count(), 1, "{printed}");
    let right = out.tx(&s, lead, ", \"futureField\": 1", "");
    let (status, said, _) = listen(&s, &["--with", &right, "--strict"]);
    assert_eq!((status, codes(&said["before"]), codes(&said["after"])), (1, vec![LANE], vec![]));
}

// DIAG-9, #289: `m2 compare`, which an agent runs before it lands a change, judges both sides as a
// listen does: refused, it says whose part is left out, renders nothing, and leaves no file and no key.
#[test]
fn a_strict_compare_refuses_a_change_that_isnt_read() {
    let (s, out) = (Song::new("compare"), Outputs::new("compare"));
    let compare = |tx: &str, more: &[&str]| -> (i32, Value, String) {
        let before = s.files();
        let o = s.heard(&[&["compare", s.dir(), "--with", tx, "--bars", "1", "--json"], more].concat());
        assert!(s.files() == before, "it wrote in the song");
        let said = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {o:?}"));
        (o.status.code().unwrap(), said, String::from_utf8(o.stderr).unwrap())
    };
    let lead = "data/lead/notes.json";
    let refused = out.tx(&s, lead, "72, ", "60, \"futureField\": 1, ");
    // Without the flag, as it was: no difference, and only the words beside it say why.
    let (status, plain, printed) = compare(&refused, &[]);
    assert!(status == 0 && plain.get("ok").is_none() && plain["left_over"] == json!(-70.0), "{plain:#}");
    assert!(printed.contains("error: with the change: ") && printed.contains("lane.invalid"), "{printed}");

    let keys = Outputs::new("compare-key");
    let (wav, key) = (out.at("try.wav"), keys.at("key.json"));
    let was = out.files();
    for more in [&["--wav", &wav][..], &["--wav", &wav, "--levels", "raw"], &["--wav", &wav, "--blind", "--key", &key], &[]] {
        let (status, said, _) = compare(&refused, &[&["--strict"], more].concat());
        assert_eq!((status, &said["ok"], said.as_object().unwrap().len()), (1, &json!(false), 3), "{more:?}: {said:#}");
        assert_eq!((codes(&said["before"]), codes(&said["after"])), (vec![], vec![LANE]), "{more:?}");
        assert!(out.files() == was && keys.files().is_empty(), "{more:?} left {:?}, {:?}", out.files().keys(), keys.files().keys());
    }
    // In words, its status is what tells.
    let o = s.heard(&["compare", s.dir(), "--with", &refused, "--bars", "1", "--strict"]);
    assert!(o.status.code() == Some(1) && o.stdout.is_empty(), "{o:?}");

    // A change that is read is compared as without the flag, and `ok` says so; blind, and in its key.
    let lower = out.tx(&s, lead, "72, ", "60, ");
    let ((_, plain, _), (status, mut strict, printed)) = (compare(&lower, &[]), compare(&lower, &["--strict"]));
    assert_eq!((status, strict.as_object_mut().unwrap().remove("ok"), printed.as_str()), (0, Some(json!(true)), ""));
    assert_eq!(strict, plain);
    let (status, said, _) = compare(&lower, &["--strict", "--wav", &wav, "--blind", "--key", &key]);
    let whole: Value = serde_json::from_slice(&keys.files()["key.json"]).unwrap();
    assert_eq!((status, &said["ok"], &whole["ok"]), (0, &json!(true), &json!(true)), "{said:#}");

    // The song's own part, left out of both sides, is refused too.
    s.put(lead, &clip(REFUSED));
    let beside = out.tx(&s, "data/backing/notes.json", "72, ", "60, ");
    let (status, said, _) = compare(&beside, &["--strict"]);
    assert_eq!((status, codes(&said["before"]), codes(&said["after"])), (1, vec![LANE], vec![LANE]));

    // Two files have no parts to leave out.
    let o = s.heard(&["compare", &out.at("try.1.wav"), &out.at("try.2.wav"), "--strict"]);
    assert_eq!(o.status.code(), Some(2), "{o:?}");
}

/// A lane file with no clips, and what a change to it writes in place of its `CLIPS`.
const EMPTY: &str = "{\n  \"clips\": []\n}\n";
const CLIPS: &str = "\"clips\": []";

fn clips(notes: &str) -> String {
    format!("\"clips\": [{{\"id\": \"one\", \"start\": 0, \"length\": 4, \"notes\": [{notes}]}}]")
}

/// `m2 <command> <song> --with <tx>` and `more`: its exit status, what it printed, and what beside
/// it, the command's own name taken out. It wrote nothing in the song.
fn preview(s: &Song, command: &str, tx: &str, more: &[&str]) -> (i32, String, String) {
    let before = s.files();
    let o = s.heard(&[&[command, s.dir(), "--with", tx], more].concat());
    assert!(s.files() == before, "it wrote in the song");
    let printed = String::from_utf8(o.stderr).unwrap().replace(&format!("m2 {command}"), "m2");
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), printed)
}

// DIAG-9, #300: a song whose only clips are in a lane that isn't read has no bars to compare. What
// is wrong with it comes before that, and before bars past its end, in the JSON a listen prints: of
// the song as it is, of the change, and of both. No output is made, and none of an earlier run is touched.
#[test]
fn a_strict_compare_says_whats_left_out_before_it_looks_for_bars() {
    let (s, out, keys) = (Song::new("said-first"), Outputs::new("said-first"), Outputs::new("said-first-key"));
    let lead = "data/lead/notes.json";
    s.put("data/backing/notes.json", EMPTY);
    for (name, bytes) in [("early.before.wav", "before"), ("early.after.wav", "after"), ("early.1.wav", "one"), ("early.2.wav", "two")] {
        std::fs::write(out.at(name), bytes).unwrap();
    }
    std::fs::write(keys.at("early.json"), "which is which").unwrap();
    let (wav, key, early, early_key) = (out.at("try.wav"), keys.at("key.json"), out.at("early.wav"), keys.at("early.json"));
    let refused = clips(REFUSED);
    let broken = clip(REFUSED);
    let mut wrong = vec![];
    for (name, now, was, to, left_out) in [
        ("repaired", &broken[..], ", \"futureField\": 1", "", [vec![LANE], vec![]]),
        ("both broken", &broken, "72, ", "60, ", [vec![LANE], vec![LANE]]),
        ("broken by the change", EMPTY, CLIPS, &refused, [vec![], vec![LANE]]),
    ] {
        s.put(lead, now);
        let tx = out.tx(&s, lead, was, to);
        let files = || (out.files(), keys.files());
        let there = files();
        let listened = preview(&s, "listen", &tx, &["--strict", "--json"]);
        let said: Value = serde_json::from_str(&listened.1).unwrap();
        assert_eq!((listened.0, &said["ok"], codes(&said["before"]), codes(&said["after"])), {
            let [before, after] = left_out;
            (1, &json!(false), before, after)
        });
        for more in [
            &[][..],
            &["--bars", "1"],
            &["--bars", "9"],
            &["--wav", &wav],
            &["--wav", &wav, "--levels", "both"],
            &["--wav", &wav, "--blind", "--key", &key],
        ] {
            let compared = preview(&s, "compare", &tx, &[&["--strict", "--json"], more].concat());
            if compared != listened {
                wrong.push(format!("{name}, {more:?}: {compared:?}"));
            }
            assert!(files() == there, "{name}, {more:?} left {:?}", files());
        }
        // In words, its status tells, and the same lines beside it.
        let words = preview(&s, "compare", &tx, &["--strict"]);
        if words != (1, String::new(), listened.2.clone()) {
            wrong.push(format!("{name}, in words: {words:?}"));
        }
        // Names an earlier run took are refused by themselves (AGENT-47).
        for more in [&["--wav", &early][..], &["--wav", &early, "--blind", "--key", &key], &["--wav", &wav, "--blind", "--key", &early_key]]
        {
            let (status, said, _) = preview(&s, "compare", &tx, &[&["--strict", "--json"], more].concat());
            assert_eq!((status, said.as_str()), (1, ""), "{name}, {more:?}");
            assert!(files() == there, "{name}, {more:?} left {:?}", files());
        }
    }
    assert!(wrong.is_empty(), "not as a listen says it:\n{}", wrong.join("\n"));
}

// DIAG-9: bars past the end of a song that plays don't hide what is left out of it either.
#[test]
fn a_strict_compare_says_whats_left_out_before_bars_past_the_end() {
    let (s, out) = (Song::new("past-end"), Outputs::new("past-end"));
    let lead = "data/lead/notes.json";
    s.put(lead, &clip(REFUSED));
    let tx = out.tx(&s, lead, ", \"futureField\": 1", "");
    let mut wrong = vec![];
    for bars in ["1", "9"] {
        let more = ["--strict", "--json", "--bars", bars];
        let [listened, compared] = ["listen", "compare"].map(|command| preview(&s, command, &tx, &more));
        let said: Value = serde_json::from_str(&listened.1).unwrap();
        assert_eq!((listened.0, codes(&said["before"]), codes(&said["after"])), (1, vec![LANE], vec![]), "{bars}");
        if compared != listened {
            wrong.push(format!("--bars {bars}: {compared:?}"));
        }
    }
    assert!(wrong.is_empty(), "not as a listen says it:\n{}", wrong.join("\n"));
}

// DIAG-9: without the flag too, what the change brings is said, and a Tx that isn't read or applied,
// though the song as it is has no bars to compare. A song with nothing wrong and no bars says only
// that, strictly too.
#[test]
fn a_compare_with_no_bars_still_says_what_the_change_brings() {
    let (s, out) = (Song::new("no-bars"), Outputs::new("no-bars"));
    let lead = "data/lead/notes.json";
    s.put("data/backing/notes.json", EMPTY);
    let mut wrong = vec![];
    let strict = &["--strict", "--json"][..];
    let mut same = |name: &str, tx: &str, words: &[&str], flags: &[&[&str]]| {
        for more in flags {
            let [listened, compared] = ["listen", "compare"].map(|command| preview(&s, command, tx, more));
            assert_eq!((listened.0, listened.1.as_str()), (1, ""), "{name}, {more:?}: {listened:?}");
            assert!(words.iter().all(|w| listened.2.contains(w)), "{name}, {more:?}: {listened:?}");
            if compared != listened {
                wrong.push(format!("{name}, {more:?}: {compared:?}"));
            }
        }
    };
    s.put(lead, EMPTY);
    let refused = out.tx(&s, lead, CLIPS, &clips(REFUSED));
    same("a refused lane", &refused, &["error: with the change: ", "lane.invalid", "no clips"], &[&["--json"], &[]]);
    let good = out.tx(&s, lead, CLIPS, &clips(NOTE));
    same("a good clip", &good, &["no clips"], &[&["--json"], &[], strict]);
    s.put(lead, &EMPTY.replace("[]", "[ ]"));
    same("a Tx that doesn't apply", &good, &["--with ", "nothing was rendered"], &[&["--json"], &[], strict]);
    std::fs::write(&good, "{").unwrap();
    same("no Tx", &good, &["isn't a Tx"], &[&["--json"], &[], strict]);
    assert!(wrong.is_empty(), "not as a listen says it:\n{}", wrong.join("\n"));
}

// DIAG-9: a render of a song with a part left out is refused before the file that was there is
// touched; of a whole song it writes the same file as without the flag.
#[test]
fn a_strict_render_keeps_the_file_that_was_there() {
    let (s, out) = (Song::new("render"), Outputs::new("render"));
    let (wav, plain) = (out.at("mix.wav"), out.at("plain.wav"));
    let render = |to: &str, more: &[&str]| m2(&[&["render", s.dir(), to, "--seconds", "1"], more].concat());
    assert_eq!(render(&plain, &[]).status.code(), Some(0));
    assert_eq!(render(&wav, &["--strict"]).status.code(), Some(0));
    let whole = out.files();
    assert!(whole["mix.wav"] == whole["plain.wav"]);
    s.put("data/lead/notes.json", &clip(REFUSED));
    let o = render(&wav, &["--strict"]);
    assert_eq!(o.status.code(), Some(1), "{o:?}");
    assert!(String::from_utf8_lossy(&o.stderr).contains("lane.invalid"), "{o:?}");
    assert!(out.files() == whole, "it touched {:?}", out.files().keys());
    assert_eq!(render(&wav, &[]).status.code(), Some(0), "without the flag it renders, as it did");
    assert!(out.files()["mix.wav"] != whole["mix.wav"]);
}

// DIAG-9, GAME-43: with a game value set, the song with that value is what is judged.
#[test]
fn a_song_with_a_game_value_is_judged_too() {
    let (s, out) = (Song::new("game"), Outputs::new("game"));
    s.put(
        "song.ts",
        &CODE
            .replace("{ poly, song, track }", "{ poly, song, track, value }")
            .replace(
                "export default",
                "const siren = track('siren', () => vca(osc.sine(220), value('danger', 0.5, { range: [0, 1] })));\nexport default",
            )
            .replace("backing: backing.out }", "backing: backing.out, siren: siren.out }"),
    );
    let wav = out.at("mix.wav");
    let render = || m2(&["render", s.dir(), &wav, "--seconds", "1", "--strict", "--value", "danger=1"]).status.code();
    let (status, said, _) = listen(&s, &["--value", "danger=1", "--strict"]);
    assert_eq!((status, &said["ok"], render()), (0, &json!(true), Some(0)), "{said:#}");
    s.put("data/lead/notes.json", &clip(REFUSED));
    let (status, said, _) = listen(&s, &["--value", "danger=1", "--strict"]);
    assert_eq!((status, codes(&said), render()), (1, vec![LANE], Some(1)), "{said:#}");
}
