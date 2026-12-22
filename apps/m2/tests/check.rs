//! DIAG-8: `m2 check --strict` fails while a part of the song is left out, and says which as JSON;
//! a part that rests, and a warning alone, pass. Plain `m2 check` answers as it did. They read the
//! codes, never the words.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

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
        let _ = std::fs::remove_dir_all(&s.0);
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
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn m2(args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_m2"));
    c.env("HOME", m2_song::pack::test_home()).env("M2_AUDIO", "none").env("M2_MIDI", "none").env("M2_REGISTRY", "none");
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
