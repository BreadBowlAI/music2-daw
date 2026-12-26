//! `m2 compare` (AGENT-48, AGENT-49; `docs/designs/compare/design.md`, step 2): a song as it is and
//! with a Tx, or two files, measured over the same bars and matched in loudness, in words, in JSON
//! and as files; and the cases it shares with the app's V.

mod app;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use app::{App, Temp, said};
use serde_json::{Value, json};

/// One `m2 compare` of these tests at a time, as on a machine: `one_listen` in `listen.rs` says why.
fn one_compare() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `m2 <args>` with `home` as HOME, run in the folder `at`, with `env` too.
fn m2_at(at: &Path, home: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let _one = one_compare();
    let mut c = Command::new(env!("CARGO_BIN_EXE_m2"));
    c.current_dir(at).args(args).env("HOME", home).env("M2_AUDIO", "none").env("M2_MIDI", "none").env("M2_REGISTRY", "none");
    c.env_remove("M2_AS").envs(env.iter().copied()).stdin(Stdio::null());
    c.output().unwrap()
}

/// What a command with `--json` printed.
fn json_of(o: &Output) -> Value {
    assert!(o.status.success(), "m2: {}", said(o));
    serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("not JSON ({e}): {}", said(o)))
}

/// Every file under `dir`, hidden ones too, with its bytes.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.insert(p.strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(&p).unwrap_or_default());
            }
        }
    }
    out
}

/// The names in `dir`, sorted, hidden ones too.
fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    all.sort();
    all
}

/// The cases `m2 compare` and the app's V share: its `about` says what it holds.
fn table() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/editor/tests/match-cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// A folder with a song of the table in `song/`, an empty `home/` and an empty `out/`.
struct Tones {
    temp: Temp,
    song: PathBuf,
    home: PathBuf,
    out: PathBuf,
}

impl Tones {
    fn new(tag: &str, song: &str) -> Tones {
        let (table, temp) = (table(), Temp::new(&format!("compare-{tag}")));
        let at = |name: &str| temp.0.join(name);
        for files in [&table["common"], &table["songs"][song]] {
            for (file, text) in files.as_object().unwrap_or_else(|| panic!("the table has no song {song}")) {
                let to = at("song").join(file);
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::write(to, text.as_str().unwrap()).unwrap();
            }
        }
        for dir in ["home", "out"] {
            std::fs::create_dir(at(dir)).unwrap();
        }
        Tones { song: at("song"), home: at("home"), out: at("out"), temp }
    }

    /// A Tx in a file beside the song that writes each `(file, was, now)`, and its name.
    fn tx(&self, name: &str, change: &[(&str, &str, &str)]) -> String {
        let (mut ops, mut base, mut ranges) = (vec![], json!({}), json!({}));
        for &(file, was, now) in change {
            let text = std::fs::read_to_string(self.song.join(file)).unwrap();
            let at = text.find(was).unwrap_or_else(|| panic!("no {was} in {file}"));
            base[file] = json!(m2_song::Sha::of(text.as_bytes()).prefixed());
            ranges[file] = json!("whole");
            ops.push(
                json!({"op": "text_edit", "file": file, "edits": [{"start": at, "end": at + was.len(), "expected": was, "text": now}]}),
            );
        }
        let tx = json!({"id": format!("tx-{name}"), "base": base, "label": [name, name], "ops": ops, "expect": {"confined": {"ranges": ranges}}});
        let file = format!("{name}.json");
        std::fs::write(self.temp.0.join(&file), tx.to_string()).unwrap();
        file
    }

    /// `m2 compare <args>` in this folder, so its names are short.
    fn compare(&self, args: &[&str]) -> Output {
        self.compare_with(args, &[])
    }

    fn compare_with(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        m2_at(&self.temp.0, &self.home, &[&["compare"], args].concat(), env)
    }

    fn listen(&self, args: &[&str]) -> Output {
        m2_at(&self.temp.0, &self.home, &[&["listen"], args].concat(), &[])
    }

    /// What `m2 listen` reads of the file `name`: its loudness and its true peak.
    fn heard(&self, name: &str) -> (f64, f64) {
        let v = json_of(&self.listen(&[name, "--json"]));
        (v["measures"]["lufs"].as_f64().unwrap(), v["measures"]["true_peak"].as_f64().unwrap())
    }

    /// The bytes of the file `name`.
    fn read(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.temp.0.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    }
}

/// A change of the two tones that is more than volume: the higher one 10 dB up. By the sums over
/// the table's test it reads -7.54 LUFS, so its gain is -5.18 dB; the two sines' highest sum is at
/// -6.11 dBFS.
const LOUDER: (&str, &str, &str) = ("tracks/side.ts", "db(-20)", "db(-10)");

/// The samples of a WAV, and what its header says.
fn wav(bytes: &[u8]) -> (hound::WavSpec, Vec<i32>) {
    let mut r = hound::WavReader::new(bytes).unwrap();
    (r.spec(), r.samples::<i32>().map(Result::unwrap).collect())
}

/// Write a WAV of a sine at `hz`, `db` under full, `seconds` long: 16-bit where it is mono, else 24.
fn sine(at: &Path, rate: u32, channels: u16, hz: f64, db: f64, seconds: f64) {
    sines(at, rate, channels, hz, &[(db, seconds)]);
}

/// [`sine`] with a level that steps: each `(db, seconds)` after the one before.
fn sines(at: &Path, rate: u32, channels: u16, hz: f64, parts: &[(f64, f64)]) {
    let bits = if channels == 1 { 16 } else { 24 };
    let spec = hound::WavSpec { channels, sample_rate: rate, bits_per_sample: bits, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(at, spec).unwrap();
    let mut i = 0;
    for (db, seconds) in parts {
        let full = 10f64.powf(db / 20.0) * (1u32 << (bits - 1)) as f64;
        for _ in 0..(seconds * rate as f64).round() as u64 {
            let x = (full * (std::f64::consts::TAU * hz * i as f64 / rate as f64).sin()).round() as i32;
            for _ in 0..channels {
                w.write_sample(x).unwrap();
            }
            i += 1;
        }
    }
    w.finalize().unwrap();
}

/// Write 8 s of a sine as a 24-bit file at 48 kHz, as most programs do: rounded, full at 2^23 - 1.
/// `at` is its pitch and level by the second.
fn pcm(path: &Path, at: impl Fn(f64) -> (f64, f64)) {
    let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..8 * 48_000 {
        let s = i as f64 / 48_000.0;
        let (hz, db) = at(s);
        let x = (8_388_607.0 * 10f64.powf(db / 20.0) * (std::f64::consts::TAU * hz * s).sin()).round() as i32;
        w.write_sample(x).unwrap();
        w.write_sample(x).unwrap();
    }
    w.finalize().unwrap();
}

// ---------------------------------------------------------------- the match

// AGENT-52, AGENT-48: `m2 compare` decides each case of the shared table as the table says, to the
// hundredth of a dB, and so does the app's V, which reads the same file. The files it writes for a
// case hold what it says.
//
// The table's numbers, by hand. The songs are sines, the same in both channels, at 48 kHz. The
// meter (ITU-R BS.1770-4) reads one of p dBFS as p - 0.691 + K LUFS, where K is what its two
// filters do at that pitch: 0.698 dB at 1000 Hz and 2.036 dB at 1500 Hz. So a 1000 Hz sine reads
// p + 0.007 and a 1500 Hz one p + 1.345; two together add as powers. Nothing is gated out, as a sine
// is as loud in each block: only a-quiet-half has two levels. A gain is the target less the side's
// own, down to a whole hundredth, and each case is chosen away from the edge of one.
//
// | Song or side | Tones, dBFS | LUFS | Gain, dB |
// |---|---|---|---|
// | two-tones as it is | 1000 Hz -14, 1500 Hz -20 | -13.993 and -18.655: -12.716 | |
// | louder after | -14, -8.3 | -13.993 and -6.955: -6.172 | -12.716 + 6.172 = -6.545: -6.55 |
// | quieter after | -20.31, -20 | -20.303 and -18.655: -16.391 | -16.391 + 12.716 = -3.675: -3.68 |
// | the same | -14.1, -20 | -12.791, 0.074 apart: under 0.2 | 0 |
// | only louder | both +2.005 | -10.711 | -2.005: -2.01 |
// | only quieter | both -3.305 | -16.021 | -3.305: -3.31 |
// | the side alone | -20, then -8.295 | -18.655, -6.950 | -11.705: -11.71 |
// | the main alone | -14 | -13.993 on both sides | 0 |
// | one-loud-tone as it is | 1000 Hz -0.508 | -0.501, its peak -0.508 dBTP | |
// | the same tone, higher | 1500 Hz -0.512 | 0.833, its peak -0.512 | -0.501 - 0.833 = -1.334: -1.34 |
// | with a ceiling of -1 | | target: the louder peak at -1, -0.501 - 1 + 0.508 = -0.993 | -0.492: -0.50, and -1.826: -1.83 |
// | with a target of -15 | | -15, under what the ceiling asks | -14.499: -14.50, and -15.833: -15.84 |
// | the same loudness, -0.6 after | -0.6 | -0.593, 0.092 apart | 0 |
// | with a ceiling of -0.55 | | the first is over it, so both are matched: -0.593 | -0.092: -0.10 |
// | two-tones, louder after, with a target of -5 | | -5 is over both, and no side is turned up: -12.716 | as without it |
// | a side over 0 dBFS | 1000 Hz 0.5 | 0.507 | -1.008: -1.01 |
// | an-over-tone as it is | 1000 Hz 0.495 | 0.502, its peak 0.495 | down to 0 dBFS: -0.495: -0.50 |
// | the same tone, higher | 1500 Hz -0.505 | 0.840 | target: 0.502 - 0.495 = 0.007: -0.833: -0.84 |
// | a-quiet-half as it is | 1000 Hz, 4 s at -28, 4 s at -20 | -22.36 | -48.005: -48.01 |
// | 48.005 dB down | the same, at -76.005 and -68.005 | -68.03: the first 4 s are under the gate | |
//
// The sines at 0.5 and at 0.495 dBFS are 1.059 high, and a period is 48 samples: 5 at the top and 5 at the
// bottom are past 1. Two channels of 4000 periods, 4 seconds: 80,000 samples. A bar of short-bars
// is 0.25 s, under one of the meter's blocks (0.4 s); four are 1 s, under the 3 s that make a match
// rough. At -65 dB both tones are under -70 LUFS, the meter's gate, though not silent; at -120 dB
// they are. The probe gives what goes in, so a-plugin reads as two-tones does.
//
// Of a-quiet-half 48.005 dB down, the meter counts the loud 4 s: 37 blocks whole and one with 0.3 s
// of it, which takes 0.029 dB off -67.998. The song as it is reads that 48.005 dB down too, where the
// same blocks count. A subtraction would say about -45.7, and the file would read 2.2 LU louder.
#[test]
fn every_case_of_the_table_is_matched_as_it_says() {
    let table = table();
    let cases = table["cases"].as_array().unwrap();
    assert!(cases.len() >= 10, "{} cases", cases.len());
    let mut wrong = vec![];
    for case in cases {
        // A release build of `m2` has no probe.
        if case["song"] == "a-plugin" && !cfg!(debug_assertions) {
            continue;
        }
        let t = Tones::new("table", case["song"].as_str().unwrap());
        let change: Vec<(&str, &str, &str)> = case["change"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c["file"].as_str().unwrap(), c["was"].as_str().unwrap(), c["now"].as_str().unwrap()))
            .collect();
        let tx = t.tx("change", &change);
        std::fs::create_dir_all(t.song.join(".music2")).unwrap();
        std::fs::write(t.song.join(".music2/overlays.json"), json!({"mute": case["mute"], "solo": case["solo"]}).to_string()).unwrap();
        let bars = format!("{}-{}", case["bars"][0], case["bars"][1]);
        let mut args = vec!["song", "--with", &tx, "--bars", &bars, "--as-heard", "--json"];
        let (target, ceiling) = (case["options"]["target"].to_string(), case["options"]["ceiling"].to_string());
        let expect = &case["expect"];
        if expect["state"] == "matched" {
            args.extend(["--wav", "out/pair.wav"]);
        }
        for (flag, value) in [("--target", &target), ("--ceiling", &ceiling)] {
            if value != "null" {
                args.extend([flag, value]);
            }
        }
        let got = json_of(&t.compare_with(&args, &[("M2_PROBE", "1")]));
        let hundredths = |g: &Value| json!((g.as_f64().unwrap() * 100.0).round() as i64);
        let said = json!({
            "state": if got["match"].is_null() { "not matched" } else { "matched" },
            "gains": got["match"]["gains"].as_array().map(|g| g.iter().map(hundredths).collect::<Vec<_>>()),
            "target": got["match"]["target"],
            "why": got["why"],
            "says": got.get("says").cloned().unwrap_or(json!([])),
            "moved": !got["moved"].is_null(),
        });
        if said != *expect {
            wrong.push(format!("{}: expected {expect:#}, got {said:#} from {got:#}", case["name"]));
            continue;
        }
        // Only volume: once matched, almost nothing is left of it.
        let only = expect["says"].to_string().contains("Only");
        let left = got["left_over"].as_f64();
        assert_eq!(only, left.is_some_and(|l| l < -40.0) && !expect["says"].to_string().contains("Same"), "{}: {left:?}", case["name"]);
        for (file, side) in got["files"].as_array().unwrap().iter().zip(["a", "b"]) {
            assert_eq!(file["gain"], got[side]["gain"], "{}: {file:#}", case["name"]);
            let (lufs, _) = t.heard(file["path"].as_str().unwrap());
            let target = expect["target"].as_f64().unwrap();
            assert!((lufs - target).abs() <= 0.2, "{}: {file:#} reads {lufs} LUFS", case["name"]);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// AGENT-48: what an agent does before it lands a change. Both kinds of file from one render: the
// raw ones are byte for byte `m2 listen --with --wav`'s; the matched ones are those times the gain
// said, and measured again they are as loud as each other, no peak higher than it was. Each file's
// side, kind, gain and numbers are in the JSON; the song is as it was.
#[test]
fn a_change_is_written_raw_and_matched_and_every_gain_is_said() {
    let t = Tones::new("both", "two-tones");
    let tx = t.tx("louder", &[LOUDER]);
    let song = tree(&t.song);
    let v = json_of(&t.compare(&["song", "--with", &tx, "--bars", "3-4", "--wav", "out/pair.wav", "--levels", "both", "--json"]));
    json_of(&t.listen(&["song", "--with", &tx, "--bars", "3-4", "--wav", "heard.wav", "--json"]));
    assert_eq!(tree(&t.song), song, "the song is as it was");
    assert_eq!((&v["bars"], &v["beats"], &v["range"]), (&json!([3, 4]), &json!([8.0, 16.0]), &json!("bars")), "{v:#}");
    assert_eq!((&v["a"]["side"], &v["b"]["side"], &v["a"]["seconds"]), (&json!("before"), &json!("after"), &json!(4.0)), "{v:#}");
    let files = v["files"].as_array().unwrap();
    let kinds: Vec<_> =
        files.iter().map(|f| (f["path"].as_str().unwrap(), f["side"].as_str().unwrap(), f["levels"].as_str().unwrap())).collect();
    assert_eq!(
        kinds,
        [
            ("out/pair.before.wav", "before", "matched"),
            ("out/pair.after.wav", "after", "matched"),
            ("out/pair.before.raw.wav", "before", "raw"),
            ("out/pair.after.raw.wav", "after", "raw"),
        ]
    );
    assert_eq!(names(&t.out), ["pair.after.raw.wav", "pair.after.wav", "pair.before.raw.wav", "pair.before.wav"]);
    let mut matched = vec![];
    for (file, (letter, side)) in files.iter().zip([("a", "before"), ("b", "after"), ("a", "before"), ("b", "after")]) {
        let (path, raw) = (file["path"].as_str().unwrap(), file["levels"] == "raw");
        let own = json!({"lufs": v[letter]["lufs"], "true_peak": v[letter]["true_peak"]});
        assert_eq!(file["without_gain"], own, "{file:#}");
        assert_eq!(file["gain"], if raw { json!(0.0) } else { v[letter]["gain"].clone() }, "{file:#}");
        assert_eq!(file["with_gain"], if raw { own } else { v[letter]["matched"].clone() }, "{file:#}");
        assert_eq!(
            (&file["rate"], &file["channels"], &file["bits"], &file["frames"]),
            (&json!(48000), &json!(2), &json!(24), &json!(192_000))
        );
        let heard = t.read(&format!("heard.{side}.wav"));
        if raw {
            assert!(t.read(path) == heard, "{path} isn't m2 listen's");
            continue;
        }
        let by = 10f64.powf(file["gain"].as_f64().unwrap() / 20.0);
        let ((spec, turned), (heard_spec, was)) = (wav(&t.read(path)), wav(&heard));
        assert_eq!((spec, turned.len()), (heard_spec, was.len()));
        let most = turned.iter().zip(&was).map(|(&now, &was)| (now as f64 - was as f64 * by).abs()).fold(0.0, f64::max);
        assert!(most <= 2.0, "{path} isn't {side} times its gain: {most} of a 24-bit step off");
        let (lufs, peak) = t.heard(path);
        assert!(peak <= v[letter]["true_peak"].as_f64().unwrap(), "{path}: {peak} dBTP, over its own");
        matched.push(lufs);
    }
    assert!((matched[0] - matched[1]).abs() <= 0.2, "{matched:?}");
}

// AGENT-48: the words, whole: what was compared, each side, its gain and its file; whether it is
// exact; and that nothing played. With no `--wav` they say how to have the files. With both kinds
// of file, each line says its own.
#[test]
fn the_words_say_each_sides_gain_and_file() {
    let t = Tones::new("words", "two-tones");
    let tx = t.tx("louder", &[LOUDER]);
    let words = |more: &[&str]| {
        let o = t.compare(&[&["song", "--with", &tx], more].concat());
        assert!(o.status.success() && o.stderr.is_empty(), "{}", said(&o));
        String::from_utf8(o.stdout).unwrap()
    };
    let end = "once matched, what differs is 5.4 dB under the song\nNothing was played, and the song is as it was.\n";
    assert_eq!(
        words(&["--bars", "5-6", "--wav", "out/pair.wav"]),
        "bars 5-6, 4.0 s\n\
         before  -12.7 LUFS, peak -10.9 dBTP   gain  0.00 dB   out/pair.before.wav\n\
         after    -7.5 LUFS, peak  -6.1 dBTP   gain -5.18 dB   out/pair.after.wav\n\
         matched at -12.7 LUFS. Approximate: it played from bar 3.\n"
            .to_string()
            + end
    );
    assert_eq!(
        words(&["--bars", "1-2", "--wav", "out/two.wav", "--levels", "both"]),
        "bars 1-2, 4.0 s\n\
         before  -12.7 LUFS, peak -10.9 dBTP   gain  0.00 dB, matched   out/two.before.wav\n\
         after    -7.5 LUFS, peak  -6.1 dBTP   gain -5.18 dB, matched   out/two.after.wav\n\
         before  -12.7 LUFS, peak -10.9 dBTP   gain  0.00 dB, raw       out/two.before.raw.wav\n\
         after    -7.5 LUFS, peak  -6.1 dBTP   gain  0.00 dB, raw       out/two.after.raw.wav\n\
         matched at -12.7 LUFS.\n"
            .to_string()
            + end
    );
    let raw = words(&["--bars", "1-2", "--wav", "out/raw.wav", "--levels", "raw"]);
    assert!(raw.contains("gain 0.0 dB, raw   out/raw.after.wav\n"), "{raw}");
    assert!(raw.contains("raw: each side as it is. Matched at -12.7 LUFS, the gains would be 0.00 and -5.18 dB.\n"), "{raw}");
    let none = words(&["--bars", "1-2"]);
    assert!(none.contains("gain -5.18 dB\nmatched at -12.7 LUFS.\n"), "{none}");
    assert!(none.contains("No file was written: --wav out.wav writes both sides.\n"), "{none}");
}

// AGENT-48: a song against itself: both sides the same bits, no gain, and the words for it.
#[test]
fn a_song_against_itself_is_the_same_loudness() {
    let t = Tones::new("same", "two-tones");
    let tx = t.tx("same", &[("song.ts", "db(0)", "db(0.0)")]);
    let v = json_of(&t.compare(&["song", "--with", &tx, "--bars", "1-2", "--wav", "out/pair.wav", "--json"]));
    assert_eq!(
        (&v["match"]["gains"], &v["says"], &v["left_over"]),
        (&json!([0.0, 0.0]), &json!(["Same loudness"]), &json!(-70.0)),
        "{v:#}"
    );
    assert!(t.read("out/pair.before.wav") == t.read("out/pair.after.wav"), "the same bits");
    let text = said(&t.compare(&["song", "--with", &tx, "--bars", "1-2"]));
    assert!(text.contains("Same loudness\nonce matched, nothing differs\n"), "{text}");
}

// AGENT-48: two files, each whole, each at its own sample rate: one mono and one stereo. Both are
// written in stereo, and the words name them.
#[test]
fn two_files_are_compared_each_at_its_own_rate() {
    let t = Tones::new("files", "two-tones");
    sine(&t.temp.0.join("yesterday.wav"), 44_100, 1, 1000.0, -20.0, 4.0);
    sine(&t.temp.0.join("today.wav"), 48_000, 2, 1000.0, -14.0, 5.0);
    let v = json_of(&t.compare(&["yesterday.wav", "today.wav", "--wav", "out/pair.wav", "--json"]));
    assert_eq!((&v["bars"], &v["left_over"]), (&Value::Null, &Value::Null), "no bars, and no frame of one is a frame of the other: {v:#}");
    let of = |side: &str| ["side", "kind", "rate", "channels", "bits", "seconds"].map(|k| v[side][k].clone());
    assert_eq!(of("a"), [json!("a"), json!("WAV"), json!(44100), json!(1), json!(16), json!(4.0)]);
    assert_eq!(of("b"), [json!("b"), json!("WAV"), json!(48000), json!(2), json!(24), json!(5.0)]);
    assert!(v["b"]["file"].as_str().unwrap().ends_with("today.wav"), "{v:#}");
    // The same tone 6 dB up: the meter's filters at 44.1 kHz are within a few hundredths.
    let gains = [&v["match"]["gains"][0], &v["match"]["gains"][1]].map(|g| g.as_f64().unwrap());
    assert!(gains[0] == 0.0 && (gains[1] + 6.0).abs() <= 0.05, "{gains:?}");
    for (name, rate, seconds) in [("out/pair.a.wav", 44_100, 4), ("out/pair.b.wav", 48_000, 5)] {
        let (spec, samples) = wav(&t.read(name));
        assert_eq!((spec.sample_rate, spec.channels, spec.bits_per_sample), (rate, 2, 24), "{name}");
        assert_eq!(samples.len(), (rate * seconds * 2) as usize, "{name}");
        assert!(samples.chunks(2).all(|f| f[0] == f[1]), "{name}: the same in both channels");
        assert!((t.heard(name).0 + 20.0).abs() <= 0.2, "{name}: {:?}", t.heard(name));
    }
    let text = said(&t.compare(&["yesterday.wav", "today.wav"]));
    assert!(text.starts_with("a: yesterday.wav, 4.0 s, 44100 Hz, mono\nb: today.wav, 5.0 s, 48000 Hz, stereo\na  "), "{text}");
    assert!(text.ends_with("\nNothing was played.\n"), "{text}");
}

/// A file written: its gain, then the loudness and the peak the JSON says it reads with it, and
/// those the file reads.
type Written = (f64, (f64, f64), (f64, f64));

/// Two files compared and written, first one way round, then the other: each file as it was
/// written, in the order `files` has them.
fn written(t: &Tones, files: [&str; 2], options: &[&str]) -> [[Written; 2]; 2] {
    [[0, 1], [1, 0]].map(|order| {
        let v = json_of(&t.compare(&[&[files[order[0]], files[order[1]], "--wav", "out/pair.wav", "--json"], options].concat()));
        // A tenth of a dB is all `m2 listen` says of a peak: the samples' own highest is exact here,
        // as each 1000 Hz sine has a sample at its top.
        let read = |i: usize| {
            let (file, path) = (&v["files"][i], v["files"][i]["path"].as_str().unwrap());
            let (spec, samples) = wav(&t.read(path));
            let top = samples.iter().map(|s| s.unsigned_abs()).max().unwrap() as f64 / (1u32 << (spec.bits_per_sample - 1)) as f64;
            let said = &file["with_gain"];
            (
                file["gain"].as_f64().unwrap(),
                (said["lufs"].as_f64().unwrap(), said["true_peak"].as_f64().unwrap()),
                (t.heard(path).0, 20.0 * top.log10()),
            )
        };
        let sides = [read(0), read(1)];
        std::fs::remove_dir_all(&t.out).unwrap();
        std::fs::create_dir(&t.out).unwrap();
        [sides[order[0]], sides[order[1]]]
    })
}

// AGENT-52: two files 0.16 dB apart are the same loudness, and get no gain. But a ceiling or a
// target asked for holds of the files written, whichever side is over it and whichever comes first.
#[test]
fn two_close_files_keep_the_ceiling_asked() {
    let t = Tones::new("ceiling", "two-tones");
    sine(&t.temp.0.join("lower.wav"), 48_000, 2, 1000.0, -1.08, 8.0);
    sine(&t.temp.0.join("higher.wav"), 48_000, 2, 1000.0, -0.92, 8.0);
    // What is asked, the gains to a hundredth, and the highest peak a file may have.
    let cases: [(&[&str], [f64; 2], f64); 6] = [
        (&[], [0.0, 0.0], -0.92),
        (&["--ceiling", "-0.5"], [0.0, 0.0], -0.5),
        (&["--ceiling", "-1"], [0.0, -0.16], -1.0),
        (&["--target", "-5"], [-3.93, -4.09], -5.0),
        (&["--target", "-5", "--ceiling", "-1"], [-3.93, -4.09], -1.0),
        (&["--target", "-2", "--ceiling", "-3.005"], [-1.93, -2.09], -3.005),
    ];
    for (options, gains, most) in cases {
        for (order, sides) in ["lower first", "higher first"].iter().zip(written(&t, ["lower.wav", "higher.wav"], options)) {
            for ((gain, said, read), expect) in sides.into_iter().zip(gains) {
                assert!(read.1 <= most + 1e-6, "{options:?}, {order}: {} dBFS written, over {most}, at a gain of {gain}", read.1);
                assert!((gain - expect).abs() < 0.0101 && gain <= 0.0, "{options:?}, {order}: a gain of {gain}, not {expect}");
                assert!(
                    (said.0 - read.0).abs() <= 0.1 && (said.1 - read.1).abs() <= 0.06,
                    "{options:?}, {order}: said {said:?}, reads {read:?}"
                );
            }
            // Of two sines at one pitch, the peaks are as far apart as the loudness: to more than a tenth.
            assert!((sides[0].2.1 - sides[1].2.1).abs() <= 0.2, "{options:?}, {order}: {sides:?}");
        }
    }
}

// AGENT-52: a file with a quiet half, against one nearly at the meter's gate. Turned down as far,
// its quiet half counts no more, so the rest reads 2.2 LU louder than a subtraction says. The files
// written read the same, and what the JSON says of each is what it reads. One that a target would
// put under the gate is not matched, with that reason, and no file is written.
#[test]
fn files_are_matched_as_the_meter_reads_them_turned_down() {
    let t = Tones::new("gate", "two-tones");
    sines(&t.temp.0.join("half.wav"), 48_000, 2, 1000.0, &[(-28.0, 4.0), (-20.0, 4.0)]);
    sine(&t.temp.0.join("quiet.wav"), 48_000, 2, 1000.0, -68.0, 8.0);
    for options in [&[][..], &["--target", "-69"], &["--target", "-69", "--ceiling", "-60"], &["--ceiling", "-68.5"]] {
        for sides in written(&t, ["half.wav", "quiet.wav"], options) {
            let [(_, half_said, half), (_, quiet_said, quiet)] = sides;
            assert!((half.0 - quiet.0).abs() <= 0.2, "{options:?}: {} and {} LUFS written: {sides:?}", half.0, quiet.0);
            assert!((half_said.0 - half.0).abs() <= 0.1 && (quiet_said.0 - quiet.0).abs() <= 0.1, "{options:?}: {sides:?}");
            assert!(sides.iter().all(|s| s.0 <= 0.0), "{options:?}: {sides:?}");
        }
    }
    let why = "a (half.wav) is too quiet to measure once it is turned down: all of it is then under -70 LUFS";
    for levels in ["matched", "both"] {
        let o = t.compare(&["half.wav", "quiet.wav", "--wav", "out/pair.wav", "--target", "-75", "--levels", levels]);
        assert_eq!(o.status.code(), Some(1), "{}", said(&o));
        assert!(said(&o).contains(&format!("Not matched: {why}. No file was written")), "{}", said(&o));
        assert_eq!(names(&t.out), Vec::<String>::new());
    }
}

/// The files of `once`, each side's: its gain and what the key says it reads, then what it reads.
#[cfg(debug_assertions)]
fn blind(t: &Tones, files: [&str; 2], first: &str) -> [Written; 2] {
    let args = [files[0], files[1], "--wav", "out/pair.wav", "--blind", "--key", "keys/pair.json"];
    let (_, wavs, key) = once(t, &args, first);
    ["a", "b"].map(|side| {
        let file = key["files"].as_array().unwrap().iter().find(|f| f["side"] == side).unwrap();
        let bytes = &wavs[Path::new(Path::new(file["path"].as_str().unwrap()).file_name().unwrap())];
        std::fs::write(t.temp.0.join("again.wav"), bytes).unwrap();
        let said = &file["with_gain"];
        let top = wav(bytes).1.iter().map(|s| s.unsigned_abs()).max().unwrap() as f64 / (1u32 << 23) as f64;
        let read = (t.heard("again.wav").0, 20.0 * top.log10());
        (file["gain"].as_f64().unwrap(), (said["lufs"].as_f64().unwrap(), said["true_peak"].as_f64().unwrap()), read)
    })
}

// AGENT-52, AGENT-48 (#296): a pair is matched as its files read, not as was worked out. Of the
// first two, the second half of `steps` is right at the meter's gate once it is turned down:
// rounded to 24 bits it counts no more, and the file read 2.2 LU louder than was said. In the other
// two, `bursts` is the quieter side and goes up to 2: at a gain of 0 its file was cut off at 0 dBFS
// and read 3.8 LU quieter. Whichever comes first, with a ceiling or without, and blind.
#[test]
fn a_matched_pair_reads_what_was_said_of_its_files() {
    let t = Tones::new("files", "two-tones");
    let at = |name: &str| t.temp.0.join(name);
    pcm(&at("steps.wav"), |s| if s < 4.0 { (1500.0, -21.34446) } else { (1500.0, -29.34446) });
    pcm(&at("quiet.wav"), |_| (1000.0, -64.37));
    sine(&at("steady.wav"), 48_000, 2, 1000.0, -1.08, 8.0);
    let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(at("bursts.wav"), spec).unwrap();
    for i in 0..8 * 48_000 {
        let x = if i % 48_000 < 480 { 2.0 * (std::f32::consts::TAU * (i % 48) as f32 / 48.0).sin() } else { 0.0 };
        w.write_sample(x).unwrap();
        w.write_sample(x).unwrap();
    }
    w.finalize().unwrap();
    let holds = |sides: [Written; 2], most: f64, what: &str| {
        let [(_, _, a), (_, _, b)] = sides;
        assert!((a.0 - b.0).abs() <= 0.2, "{what}: {} and {} LUFS written: {sides:?}", a.0, b.0);
        for (gain, said, read) in sides {
            assert!((said.0 - read.0).abs() <= 0.1 && gain <= 0.0, "{what}: said {said:?}, reads {read:?}");
            assert!(read.1 <= most + 1e-6, "{what}: {} dBFS written, over {most}", read.1);
        }
    };
    for files in [["steps.wav", "quiet.wav"], ["steady.wav", "bursts.wav"]] {
        for (options, most) in [(&[][..], 0.0), (&["--target", "-67", "--ceiling", "-3"], -3.0)] {
            for sides in written(&t, files, options) {
                holds(sides, most, &format!("{files:?} {options:?}"));
            }
        }
        #[cfg(debug_assertions)]
        for first in ["1", "2"] {
            holds(blind(&t, files, first), 0.0, &format!("{files:?} blind, {first} first"));
        }
    }
    // As they are, nothing holds them under 0 dBFS, as in `m2 listen --wav`. What is said of such a
    // file with its gain is what it reads, cut off; without it, what the sound reads.
    let v = json_of(&t.compare(&["steady.wav", "bursts.wav", "--wav", "out/pair.wav", "--levels", "both", "--json"]));
    let raw = v["files"].as_array().unwrap().iter().find(|f| f["side"] == "b" && f["levels"] == "raw").unwrap();
    let [with, without] = ["with_gain", "without_gain"].map(|k| (raw[k]["lufs"].as_f64().unwrap(), raw[k]["true_peak"].as_f64().unwrap()));
    assert_eq!(
        (raw["gain"].as_f64(), &raw["without_gain"]),
        (Some(0.0), &json!({"lufs": v["b"]["lufs"], "true_peak": v["b"]["true_peak"]})),
        "{v:#}"
    );
    assert_eq!((with, without), (t.heard("out/pair.b.raw.wav"), (-10.0, 6.0)));
}

// AGENT-48, AGENT-52: sides that can't be matched: silent, or 0.3 s long. Only measuring, it says
// why and succeeds; asked for matched files, or both kinds, it fails with the reason and leaves
// none; asked for the raw ones, it writes them and says why.
#[test]
fn sides_that_cant_be_matched_get_no_gain_and_no_matched_file() {
    let t = Tones::new("no-match", "two-tones");
    let file = |name: &str| t.temp.0.join(name);
    sine(&file("tone.wav"), 48_000, 2, 1000.0, -14.0, 2.0);
    sine(&file("silent.wav"), 48_000, 2, 1000.0, f64::NEG_INFINITY, 2.0);
    sine(&file("short.wav"), 48_000, 2, 1000.0, -14.0, 0.3);
    let tx = t.tx("silent", &[("song.ts", "db(0)", "db(-120)")]);
    for (sides, why) in [
        (["tone.wav", "silent.wav"], "b (silent.wav) is silent here"),
        (["short.wav", "tone.wav"], "a (short.wav) is too short here to measure: under 0.4 s"),
        (["song", tx.as_str()], "After is silent here"),
    ] {
        let sides = if sides[0] == "song" { vec!["song", "--bars", "1-1", "--with", sides[1]] } else { sides.to_vec() };
        let with = |more: &[&str]| t.compare(&[&sides, more].concat());
        let v = json_of(&with(&["--json"]));
        assert_eq!(
            (&v["why"], &v["match"], &v["a"]["gain"], &v["b"]["gain"]),
            (&json!(why), &Value::Null, &Value::Null, &Value::Null),
            "{v:#}"
        );
        let text = said(&with(&[]));
        assert!(text.contains(&format!("no gain\nNot matched: {why}.\n")), "{text}");
        for more in [&["--wav", "out/x.wav"][..], &["--wav", "out/x.wav", "--levels", "both", "--json"]] {
            let o = with(more);
            assert_eq!(o.status.code(), Some(1), "{}", said(&o));
            assert!(
                said(&o).contains(why) && said(&o).contains("No file was written") && said(&o).contains("--levels raw"),
                "{}",
                said(&o)
            );
            assert_eq!(names(&t.out), Vec::<String>::new());
        }
        let v = json_of(&with(&["--wav", "out/x.wav", "--levels", "raw", "--json"]));
        assert_eq!((&v["files"][0]["gain"], &v["files"][1]["levels"], &v["why"]), (&json!(0.0), &json!("raw"), &json!(why)), "{v:#}");
        assert_eq!(names(&t.out).len(), 2);
        std::fs::remove_dir_all(&t.out).unwrap();
        std::fs::create_dir(&t.out).unwrap();
    }
}

// AGENT-48: a change of tempo: the same bars, each side at its own tempo, and it says they moved.
#[test]
fn a_change_of_tempo_says_the_bars_moved() {
    let t = Tones::new("tempo", "two-tones");
    let tx = t.tx("slower", &[("data/arrangement.json", "\"bpm\": 120", "\"bpm\": 100"), LOUDER]);
    let args = ["song", "--with", &tx, "--bars", "3-4", "--wav"];
    let v = json_of(&t.compare(&[&args[..], &["out/x.wav", "--json"]].concat()));
    assert_eq!((&v["a"]["seconds"], &v["b"]["seconds"]), (&json!(4.0), &json!(4.8)), "{v:#}");
    assert!(v["moved"].as_str().is_some_and(|m| m.contains("tempo")) && v["left_over"].is_null(), "{v:#}");
    let text = said(&t.compare(&[&args[..], &["out/y.wav"]].concat()));
    assert!(text.contains(&format!("moved: {}\n", v["moved"].as_str().unwrap())), "{text}");
    // Blind, what they can't hide is said: here, by the seconds.
    let blind = t.compare(&[&args[..], &["out/z.wav", "--blind", "--key", "key.json"]].concat());
    assert!(blind.status.success() && said(&blind).contains("different lengths"), "{}", said(&blind));
    assert!(!said(&blind).contains("4.8") && !said(&blind).contains("moved"), "{}", said(&blind));
    let key: Value = serde_json::from_slice(&t.read("key.json")).unwrap();
    assert!(key["may_tell"].to_string().contains("different lengths"), "{key:#}");
}

// AGENT-48: with music2 open and no `--bars`, the bars are its loop, and `--as-heard` hears its
// mute and solo, as in `m2 listen`; the open app is asked, never changed.
#[test]
fn with_the_app_open_it_compares_the_loop_as_heard() {
    let a = App::open("first-song", |_| {});
    let graph = &a.running.state.graph;
    let was = (graph.session(), tree(&a.song));
    graph.overlay(a.session, serde_json::from_value(json!({"solo": {"hats": true}})).unwrap()).unwrap();
    std::fs::write(a.temp.0.join("same.json"), {
        let text = std::fs::read_to_string(a.song.join("song.ts")).unwrap();
        let at = text.find("db(-5)").unwrap();
        json!({"id": "tx-keys", "base": {"song.ts": m2_song::Sha::of(text.as_bytes()).prefixed()}, "label": ["keys", "keys"],
            "ops": [{"op": "text_edit", "file": "song.ts", "edits": [{"start": at, "end": at + 6, "expected": "db(-5)", "text": "db(-4.99)"}]}],
            "expect": {"confined": {"ranges": {"song.ts": "whole"}}}})
        .to_string()
    })
    .unwrap();
    let args = ["compare", a.dir(), "--with", "same.json", "--as-heard"];
    let v = json_of(&m2_at(&a.temp.0, &a.home, &[&args[..], &["--bars", "1-2", "--json"]].concat(), &[]));
    assert_eq!((&v["as_heard"], &v["muted"], &v["soloed"]), (&json!(true), &json!([]), &json!(["hats"])), "{v:#}");
    assert!(v["app"].as_str().is_some_and(|w| w.contains("mute and solo were read from it")) && v["unsaved_plugins"] == json!([]), "{v:#}");
    let text = said(&m2_at(&a.temp.0, &a.home, &args, &[]));
    assert!(text.contains("as you hear it: soloed hats\n") && text.contains("the song is as it was"), "{text}");
    assert_eq!(graph.session(), was.0, "no other song was opened");
    for (file, text) in &was.1 {
        assert!(file.starts_with(".music2") || std::fs::read(a.song.join(file)).unwrap() == *text, "{file:?} changed");
    }
}

// ---------------------------------------------------------------- the files

// AGENT-47 for `m2 compare`: before anything renders it refuses, in words with its own name, a
// place in the song, any name that is taken (by a file, by a link, by a link to nowhere), the
// `--wav` name too, and a key that names what it reads. Nothing that was there changes, and
// nothing new stays.
#[test]
fn it_writes_over_nothing_and_never_into_the_song() {
    let t = Tones::new("paths", "two-tones");
    let tx = t.tx("louder", &[LOUDER]);
    sine(&t.temp.0.join("a.wav"), 48_000, 2, 1000.0, -20.0, 1.0);
    sine(&t.temp.0.join("b.wav"), 48_000, 2, 1000.0, -14.0, 1.0);
    std::fs::create_dir(t.temp.0.join("keys")).unwrap();
    for taken in ["out/file.wav", "out/before.before.wav", "out/after.after.wav", "out/raw.after.raw.wav", "out/blind.2.wav", "keys/k.json"]
    {
        std::fs::write(t.temp.0.join(taken), "theirs").unwrap();
    }
    let mut taken = vec!["file", "before", "after"];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(t.temp.0.join("a.wav"), t.out.join("link.a.wav")).unwrap();
        std::os::unix::fs::symlink(t.temp.0.join("nowhere"), t.out.join("dangling.after.wav")).unwrap();
        std::os::unix::fs::symlink(t.temp.0.join("nowhere"), t.out.join("named.wav")).unwrap();
        std::os::unix::fs::symlink(&t.song, t.temp.0.join("door")).unwrap();
        taken.extend(["dangling", "named"]);
    }
    std::fs::hard_link(t.temp.0.join("b.wav"), t.out.join("hard.b.wav")).unwrap();
    // The Tx, the files and what is taken; the home has the lock.
    let all = || {
        let mut all = tree(&t.temp.0);
        all.retain(|p, _| !p.starts_with("home"));
        all
    };
    let was = all();
    let refused = |args: &[&str], says: &str| {
        let o = t.compare(args);
        assert_eq!(o.status.code(), Some(1), "{args:?}: {}", said(&o));
        assert!(said(&o).contains(says) && !said(&o).contains("m2 listen"), "{args:?}: {}", said(&o));
        assert!(all() == was, "{args:?} changed {:?}", all().keys());
    };
    let song = ["song", "--with", &tx, "--bars", "1-1", "--wav"];
    let there = "is already there, and m2 compare never replaces a file";
    for name in taken {
        refused(&[&song[..], &[&format!("out/{name}.wav")]].concat(), there);
    }
    refused(&[&song[..], &["out/raw.wav", "--levels", "both"]].concat(), there);
    refused(&[&song[..], &["out/blind.wav", "--blind", "--key", "keys/new.json"]].concat(), there);
    refused(&[&song[..], &["out/new.wav", "--blind", "--key", "keys/k.json"]].concat(), "--key keys/k.json is already there");
    refused(&[&song[..], &["out/new.wav", "--blind", "--key", &tx]].concat(), there);
    refused(&[&song[..], &["song/x.wav"]].concat(), "is in the song, and m2 compare writes nothing into the song");
    refused(&[&song[..], &["out/new.wav", "--blind", "--key", "song/data/k.json"]].concat(), "--key song/data/k.json is in the song");
    refused(&[&song[..], &["nowhere/x.wav"]].concat(), "its folder isn't there");
    refused(&["a.wav", "b.wav", "--wav", "out/hard.wav"], there);
    refused(&["a.wav", "b.wav", "--wav", "a.wav"], there);
    #[cfg(unix)]
    {
        refused(&[&song[..], &["door/x.wav"]].concat(), "is in the song");
        refused(&["a.wav", "b.wav", "--wav", "out/link.wav"], there);
    }
    // A change that doesn't build, one made on another text, and one that isn't a Tx.
    let bad = t.tx("bad", &[("song.ts", "db(0)", "db(")]);
    let old = t.tx("old", &[LOUDER]).to_string();
    let text = std::fs::read_to_string(t.temp.0.join(&old)).unwrap();
    std::fs::write(t.temp.0.join(&old), text.replacen("\"sha256:", "\"sha256:0", 1)).unwrap();
    std::fs::write(t.temp.0.join("not.json"), "{}").unwrap();
    let was = all();
    for tx in [bad.as_str(), &old, "not.json", "missing.json"] {
        let o = t.compare(&["song", "--with", tx, "--bars", "1-1", "--wav", "out/new.wav"]);
        assert_eq!(o.status.code(), Some(1), "{tx}: {}", said(&o));
        assert!(all() == was, "{tx} left something: {:?}", all().keys());
    }
}

// AGENT-48: a file that can't be written whole leaves nothing, not the half of it, and not the
// side before it; what was in the folder stays. A process may write files of 1000 blocks here,
// which holds the short side and not the long one.
#[cfg(unix)]
#[test]
fn a_file_that_cant_be_written_whole_leaves_nothing() {
    let t = Tones::new("half", "two-tones");
    sine(&t.temp.0.join("a.wav"), 48_000, 2, 1000.0, -20.0, 0.5);
    sine(&t.temp.0.join("b.wav"), 48_000, 2, 1000.0, -14.0, 9.0);
    std::fs::write(t.out.join("theirs.txt"), "theirs").unwrap();
    std::fs::create_dir(t.temp.0.join("keys")).unwrap();
    for more in [&[][..], &["--blind", "--key", "keys/k.json"]] {
        let _one = one_compare();
        let mut c = Command::new("sh");
        c.args(["-c", "trap '' XFSZ; ulimit -f 1000; exec \"$0\" \"$@\"", env!("CARGO_BIN_EXE_m2"), "compare", "a.wav", "b.wav"]);
        c.args(["--wav", "out/pair.wav"]).args(more).current_dir(&t.temp.0).env("HOME", &t.home);
        let o = c.env("M2_AUDIO", "none").env("M2_MIDI", "none").env("M2_REGISTRY", "none").output().unwrap();
        assert_eq!(o.status.code(), Some(1), "{}", said(&o));
        assert!(said(&o).contains("writing out/pair."), "{}", said(&o));
        assert_eq!((names(&t.out), names(&t.temp.0.join("keys"))), (vec!["theirs.txt".to_string()], vec![]), "{}", said(&o));
        assert_eq!(t.read("out/theirs.txt"), b"theirs");
    }
}

// AGENT-41, AGENT-48, AGENT-49: what it doesn't take exits 2, says why, and writes nothing.
#[test]
fn words_it_doesnt_take_exit_2_and_write_nothing() {
    let t = Tones::new("untaken", "two-tones");
    let tx = t.tx("louder", &[LOUDER]);
    std::fs::create_dir_all(t.out.join("inside/deeper")).unwrap();
    let was = tree(&t.temp.0);
    let wav = ["--wav", "out/x.wav"];
    let blind = ["--wav", "out/x.wav", "--blind"];
    for (more, says) in [
        (&[][..], &["--target", "-15"][..], "give --wav"),
        (&[], &["--ceiling", "-1"], "give --wav"),
        (&[], &["--levels", "raw"], "give --wav"),
        (&wav, &["--levels", "loud"], "--levels takes matched, raw or both"),
        (&wav, &["--target", "loud"], "--target takes"),
        (&wav, &["--target", "nan"], "--target takes"),
        (&wav, &["--target", "-inf"], "--target takes"),
        (&wav, &["--ceiling", "inf"], "--ceiling takes"),
        (&wav, &["--ceiling", "0.1"], "--ceiling takes"),
        (&wav, &["--key", "k.json"], "--blind"),
        (&[], &["--blind", "--key", "k.json"], "--wav"),
        (&blind, &[], "--key"),
        (&blind, &["--key", "k.json", "--levels", "both"], "--levels takes matched or raw with --blind"),
        (&blind, &["--key", "k.json", "--target", "-15"], "--target"),
        (&blind, &["--key", "out/k.json"], "in the folder of the files"),
        (&blind, &["--key", "out/inside/deeper/k.json"], "in the folder of the files"),
        (&blind, &["--key", "out/inside/../k.json"], "in the folder of the files"),
        (&[], &["--bars", "x"], "--bars counts from 1"),
        (&[], &["--clip", "x"], "--clip"),
    ]
    .map(|(a, b, says)| ([a, b].concat(), says))
    {
        let o = t.compare(&[&["song", "--with", &tx], &more[..]].concat());
        assert_eq!(o.status.code(), Some(2), "{more:?}: {}", said(&o));
        assert!(said(&o).contains(says), "{more:?}: {}", said(&o));
        let mut now = tree(&t.temp.0);
        now.retain(|p, _| !p.starts_with("home"));
        assert!(now == was, "{more:?}: {:?}", now.keys());
    }
    for args in [&["song"][..], &[], &["song", "--with"], &["a.wav", "b.wav", "c.wav"], &["a.wav", "b.wav", "--bars", "1-2"]] {
        let o = t.compare(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", said(&o));
    }
    // What isn't a song, or isn't a file it reads, is the command's answer: 1.
    sine(&t.temp.0.join("a.wav"), 48_000, 2, 1000.0, -20.0, 1.0);
    std::fs::write(t.temp.0.join("b.mp3"), "ID3").unwrap();
    for (args, says) in [
        (&["a.wav", "b.mp3"][..], "b.mp3 is neither (music2 has no MP3 decoder)"),
        (&["a.wav", "song"], "song is a folder"),
        (&["a.wav", "--with", &tx], "a.wav is a file"),
        (&["a.wav", "gone.wav"], "gone.wav"),
    ] {
        let o = t.compare(args);
        assert_eq!(o.status.code(), Some(1), "{args:?}: {}", said(&o));
        assert!(said(&o).contains(says), "{args:?}: {}", said(&o));
    }
}

// ---------------------------------------------------------------- blind

/// `m2 compare <args>` in this folder, then the folder's `out/` and `keys/` emptied: what it said,
/// and what was in each.
#[cfg(debug_assertions)]
fn once(t: &Tones, args: &[&str], first: &str) -> (Output, BTreeMap<PathBuf, Vec<u8>>, Value) {
    let keys = t.temp.0.join("keys");
    std::fs::create_dir_all(&keys).unwrap();
    let o = t.compare_with(args, &[("M2_BLIND_FIRST", first)]);
    assert!(o.status.success(), "{}", said(&o));
    let (files, key) = (tree(&t.out), serde_json::from_slice(&t.read("keys/pair.json")).unwrap());
    assert_eq!(names(&keys), ["pair.json"]);
    for dir in [&t.out, &keys] {
        std::fs::remove_dir_all(dir).unwrap();
    }
    std::fs::create_dir(&t.out).unwrap();
    (o, files, key)
}

// AGENT-49, the mirror test: the same pair with the change as 1, then as 2. The words, the JSON,
// the names, the headers and the files' lengths are the same; only the sound changes places, and
// the key says so. No number, gain or side stands beside a file. A song and two files, matched and
// raw. A debug build takes the order from the test.
#[cfg(debug_assertions)]
#[test]
fn a_blind_run_says_the_same_whichever_side_is_first() {
    let t = Tones::new("mirror", "two-tones");
    let tx = t.tx("louder", &[LOUDER]);
    sine(&t.temp.0.join("yesterday.wav"), 48_000, 1, 1000.0, -20.0, 4.0);
    sine(&t.temp.0.join("today.wav"), 48_000, 2, 1500.0, -14.0, 4.0);
    let song = ["song", "--with", &tx, "--bars", "5-6"];
    let files = ["yesterday.wav", "today.wav"];
    for (sides, called, tells) in [
        (&song[..], ["before", "after"], &["before\"", "after\"", " -12.7", " -7.5", " -5.18", " -6.1", " -10.9", "louder", "dB"][..]),
        (&files[..], ["a", "b"], &["\"a\"", "\"b\"", " -20", " -14", " -7.", " -12.7", "44100", "mono", "louder", "dB"][..]),
    ] {
        for levels in ["matched", "raw"] {
            for json in [&["--json"][..], &[]] {
                let args = [sides, &["--wav", "out/pair.wav", "--blind", "--key", "keys/pair.json", "--levels", levels], json].concat();
                let [(o, was, key), (o2, now, key2)] = ["1", "2"].map(|first| once(&t, &args, first));
                let text = said(&o);
                assert_eq!(text, said(&o2), "the words and the JSON");
                for tell in tells {
                    assert!(!text.contains(tell), "it says {tell}: {text}");
                }
                assert_eq!(text.contains("not matched: the loudness may tell"), levels == "raw", "{text}");
                assert!(text.contains("keys/pair.json") && text.contains("out/pair.1.wav") && text.contains("out/pair.2.wav"), "{text}");
                let [one, two] = ["pair.1.wav", "pair.2.wav"].map(Path::new);
                assert_eq!((was.len(), now.len()), (2, 2));
                assert!(was[one] == now[two] && was[two] == now[one] && was[one] != was[two], "only the sound changes places");
                assert!(was[one][..44] == was[two][..44] && was[one].len() == was[two].len(), "the headers and the lengths");
                for (key, files, order) in [(&key, &was, [0, 1]), (&key2, &now, [1, 0])] {
                    assert_eq!([&key["1"], &key["2"]], order.map(|i| called[i]), "{key:#}");
                    for (file, (n, side)) in key["files"].as_array().unwrap().iter().zip([(one, order[0]), (two, order[1])]) {
                        assert_eq!(file["side"], called[side], "{key:#}");
                        assert_eq!(file["sha256"], m2_song::Sha::of(&files[n]).hex(), "{key:#}");
                        let gain = if levels == "raw" { json!(0.0) } else { key[["a", "b"][side]]["gain"].clone() };
                        assert_eq!((&file["gain"], &file["levels"]), (&gain, &json!(levels)), "{key:#}");
                    }
                    assert!(key["match"]["gains"][1].as_f64().unwrap() < -5.0 && key["a"]["lufs"].is_number(), "every number: {key:#}");
                    assert_eq!(key["may_tell"].to_string().contains("not matched: the loudness may tell"), levels == "raw", "{key:#}");
                }
            }
        }
    }
}

// AGENT-49 (#296): no file's time tells. Measuring a file takes far longer than writing it, and of two
// raw ones only the side with a gain was measured, right after it was written: the time between the
// two told which came first. Both say they were written at one moment.
#[test]
fn two_blind_files_have_one_time() {
    let t = Tones::new("times", "two-tones");
    sine(&t.temp.0.join("a.wav"), 48_000, 2, 1000.0, -20.0, 30.0);
    sine(&t.temp.0.join("b.wav"), 48_000, 2, 1500.0, -14.0, 30.0);
    for levels in ["raw", "matched"] {
        let args = ["a.wav", "b.wav", "--wav", "out/x.wav", "--blind", "--key", "k.json", "--levels", levels];
        let o = t.compare(&args);
        assert!(o.status.success(), "{}", said(&o));
        let at = ["x.1.wav", "x.2.wav"].map(|n| std::fs::metadata(t.out.join(n)).unwrap().modified().unwrap());
        assert_eq!(at[0], at[1], "{levels}");
        for file in ["out/x.1.wav", "out/x.2.wav", "k.json"] {
            std::fs::remove_file(t.temp.0.join(file)).unwrap();
        }
    }
}

// AGENT-49: a blind pair that can't be matched: no file and no key, exit 1 and the reason; raw, it
// is written, and says that the loudness may tell, but not why, which would say of which side.
#[test]
fn a_blind_pair_that_cant_be_matched_is_only_written_raw() {
    let t = Tones::new("blind-silent", "two-tones");
    let tx = t.tx("silent", &[("song.ts", "db(0)", "db(-120)")]);
    let args = ["song", "--with", &tx, "--bars", "1-1", "--wav", "out/x.wav", "--blind", "--key", "k.json"];
    let o = t.compare(&args);
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    assert!(said(&o).contains("After is silent here") && said(&o).contains("--levels raw"), "{}", said(&o));
    assert!(names(&t.out).is_empty() && !t.temp.0.join("k.json").exists());
    let v = json_of(&t.compare(&[&args[..], &["--levels", "raw", "--json"]].concat()));
    assert_eq!(
        (&v["blind"], &v["matched"], &v["may_tell"]),
        (&json!(true), &json!(false), &json!(["not matched: the loudness may tell"])),
        "{v:#}"
    );
    assert!(!v.to_string().contains("silent here"), "{v:#}");
    let key: Value = serde_json::from_slice(&t.read("k.json")).unwrap();
    assert_eq!((&key["why"], &key["files"][0]["gain"]), (&json!("After is silent here"), &json!(0.0)), "{key:#}");
}

// AGENT-49: 200 blind runs of one pair: each order comes about as often. By chance alone, fewer
// than 60 of 200 of either come once in a hundred million times.
#[test]
fn blind_runs_come_in_both_orders_about_as_often() {
    let t = Tones::new("often", "two-tones");
    sine(&t.temp.0.join("a.wav"), 8_000, 1, 1000.0, -20.0, 0.5);
    sine(&t.temp.0.join("b.wav"), 8_000, 1, 1500.0, -14.0, 0.5);
    let mut first = 0;
    for i in 0..200 {
        let (wav, key) = (format!("out/{i}.wav"), format!("{i}.json"));
        let o = t.compare(&["a.wav", "b.wav", "--wav", &wav, "--blind", "--key", &key]);
        assert!(o.status.success(), "{}", said(&o));
        let key: Value = serde_json::from_slice(&t.read(&key)).unwrap();
        first += usize::from(key["1"] == "a");
    }
    assert!((60..=140).contains(&first), "a was 1 in {first} of 200");
}

// ---------------------------------------------------------------- as m2 listen runs

// AGENT-48, AGENT-7: one at a time on a machine, in the queue of `m2 listen`: a compare, of a song
// and of two files, waits for the lock a listen holds, says so, and goes on after it.
#[test]
fn a_compare_waits_for_a_listen() {
    let t = Tones::new("waits", "two-tones");
    let tx = t.temp.0.join(t.tx("same", &[("tracks/main.ts", "db(-14)", "db(-14.1)")]));
    let file = t.temp.0.join("a.wav");
    sine(&file, 48_000, 2, 1000.0, -20.0, 1.0);
    std::fs::create_dir_all(t.home.join(".music2")).unwrap();
    let [song, tx, file] = [&t.song, &tx, &file].map(|p| p.to_str().unwrap());
    for args in [&["compare", song, "--with", tx, "--bars", "1-1"][..], &["compare", file, file]] {
        let held = std::fs::File::create(t.home.join(".music2/listen.lock")).unwrap();
        held.lock().unwrap();
        let _one = one_compare();
        let (mut child, said) = app::m2_started(&t.home, args, &[]);
        app::until_said(&said, "waiting for another m2 listen or m2 compare to finish (one at a time on a machine:");
        std::thread::sleep(Duration::from_millis(500));
        assert!(child.try_wait().unwrap().is_none(), "it waits while the other listens");
        drop(held);
        let o = child.wait_with_output().unwrap();
        assert!(o.status.success() && app::said(&o).contains("Same loudness"), "{}", app::said(&o));
    }
}

// AGENT-48, AGENT-7: a song with a plugin plays through a plugin host of this process, and both are
// at background priority. The probe plugin is in debug builds only.
#[cfg(debug_assertions)]
#[test]
fn a_song_with_a_plugin_is_compared_at_background_priority() {
    let t = Tones::new("plugin", "a-plugin");
    let tx = t.tx("louder", &[LOUDER]);
    let o = t.compare_with(&["song", "--with", &tx, "--bars", "1-1", "--json"], &[("M2_PROBE", "1")]);
    let v = json_of(&o);
    assert_eq!(v["priority"], json!({"threads": "background", "plugin_host": "background"}), "{v:#}");
    assert_eq!(v["match"]["gains"], json!([0.0, -5.18]), "{v:#}");
}

// ---------------------------------------------------------------- the command and the app

/// One request of the musician's window to the app at `url`: its status and its JSON. It goes as a
/// browser's does, a GET with no body, and all in one write: the app answers a GET and closes with
/// no wait for a body it doesn't use, and one that came later would be a reset, not the answer.
fn page(url: &str, method: &str, path: &str, body: &Value) -> (u16, Value) {
    let addr = url.trim_start_matches("http://");
    let mut s = TcpStream::connect(addr).unwrap();
    let body = if body.is_null() { String::new() } else { body.to_string() };
    let ask = format!(
        "{method} {path} HTTP/1.1\r\nhost: {addr}\r\nx-m2-token: page\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(ask.as_bytes()).unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    let status = answer.split(' ').nth(1).unwrap_or_default().parse().unwrap_or_else(|_| panic!("no status: {answer}"));
    let (_, json) = answer.split_once("\r\n\r\n").unwrap_or_default();
    (status, serde_json::from_str(json).unwrap_or_else(|e| panic!("{path}: {e}: {answer}")))
}

// AGENT-50, AGENT-48, AGENT-52: the command and the app decide the same. Each case of the shared
// table that asks for no option is compared twice, as a person would: `m2 compare` on the song before
// the change lands, then V in the app once an agent landed it, with those bars as the loop and those
// tracks muted and soloed. Both give what the table says, and every number and word of the two is
// the same: each side's loudness and peak, the gains, the target, why there is no match, and what
// is left. Only a song with a plugin differs, as V doesn't match one yet and says so.
#[test]
fn v_in_the_app_decides_as_the_command_does() {
    let (table, mut wrong, mut ran) = (table(), vec![], 0);
    for case in table["cases"].as_array().unwrap() {
        let probe = case["song"] == "a-plugin";
        if case["options"] != json!({"target": null, "ceiling": null}) || (probe && !cfg!(debug_assertions)) {
            continue;
        }
        ran += 1;
        if probe {
            m2_plugins::probe::install();
        }
        let t = Tones::new("same", case["song"].as_str().unwrap());
        let of = |c: &Value, key: &str| c[key].as_str().unwrap().to_string();
        let change: Vec<_> = case["change"].as_array().unwrap().iter().map(|c| (of(c, "file"), of(c, "was"), of(c, "now"))).collect();
        let tx = t.tx("change", &change.iter().map(|(f, was, now)| (&**f, &**was, &**now)).collect::<Vec<_>>());
        std::fs::create_dir_all(t.song.join(".music2")).unwrap();
        std::fs::write(t.song.join(".music2/overlays.json"), json!({"mute": case["mute"], "solo": case["solo"]}).to_string()).unwrap();
        let (first, last) = (case["bars"][0].as_f64().unwrap(), case["bars"][1].as_f64().unwrap());
        let env: &[_] = if probe { &[("M2_PROBE", "1")] } else { &[] };
        let mut command =
            json_of(&t.compare_with(&["song", "--with", &tx, "--bars", &format!("{first}-{last}"), "--as-heard", "--json"], env));

        let app = App::at(Temp::new("same-app"), t.song.clone(), t.home.clone());
        let beats = if case["song"] == "short-bars" { 1.0 } else { 4.0 };
        let looped = json!({"start": (first - 1.0) * beats, "end": last * beats, "on": true});
        assert_eq!(page(&app.running.url, "POST", "/api/graph/loop", &looped).0, 200);
        let landed = m2_at(&t.temp.0, &t.home, &["tx", "song", &tx, "--as", "agent"], env);
        assert!(landed.status.success(), "{}: {}", case["name"], said(&landed));
        let press = json!({"session": app.session, "step": app.top()["step"], "before": true, "client": "window"});
        let (status, answer) = page(&app.running.url, "POST", "/api/graph/compare", &press);
        assert_eq!(status, 200, "{}: {answer}", case["name"]);
        // Two minutes stands for "it hangs": the longest case is 4 seconds of two sines.
        let (mut v, by) = (answer["comparing"]["match"].clone(), Instant::now() + Duration::from_secs(120));
        while v["state"] == "matching" {
            assert!(Instant::now() < by, "{}: still {v}", case["name"]);
            std::thread::sleep(Duration::from_millis(20));
            v = page(&app.running.url, "GET", "/api/graph", &Value::Null).1["comparing"]["match"].clone();
        }

        let own = &case["v"];
        if !own.is_null() {
            assert_eq!((&v["state"], &v["why"], &v["match"]), (&own["state"], &own["why"], &Value::Null), "{}", case["name"]);
            continue;
        }
        assert_eq!(v["state"], case["expect"]["state"], "{}: {v:#}", case["name"]);
        // The command names each side too, and says how long it is: the pill has no use for either.
        for side in ["a", "b"] {
            command[side].as_object_mut().unwrap().retain(|key, _| !["side", "seconds"].contains(&key.as_str()));
        }
        for key in ["a", "b", "match", "why", "says", "left_over", "approximate", "moved"] {
            if v[key] != command[key] {
                wrong.push(format!("{}: {key} is {} in V and {} in m2 compare", case["name"], v[key], command[key]));
            }
        }
    }
    assert!(ran >= 10, "{ran} cases");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
