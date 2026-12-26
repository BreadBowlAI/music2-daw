//! `m2 listen` (AGENT-7; track 5 of the agents design): an offline range render in a process of
//! its own, at background priority, one at a time, that measures the mix and every track two ways
//! and writes nothing into the song.

mod app;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use app::{App, Temp, copy, example, said};
use serde_json::{Value, json};

/// One `m2 listen` of these tests at a time, as on a machine (AGENT-7): each test has a home of its
/// own, so `~/.music2/listen.lock` doesn't keep their listens apart. Many at once, each at
/// background priority, share what is left of the machine (on a Mac its two efficiency cores), and
/// each waits far longer for a CPU than one alone: on the Mac's first full check ten ran at once,
/// and a listen of one bar didn't end in a minute.
fn one_listen() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Under nextest each test is a process of its own, where [`one_listen`] keeps nothing apart: the
/// group `listens` in `.config/nextest.toml` gives the turns there. So the group names every test
/// file here that runs `m2 listen` or `m2 compare`.
#[test]
fn every_file_that_listens_takes_turns_under_nextest() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = std::fs::read_to_string(here.join("../../.config/nextest.toml")).unwrap();
    let group: String = config.split("[[profile.default.overrides]]").filter(|o| o.contains("test-group = 'listens'")).collect();
    let mut left_out = Vec::new();
    for file in std::fs::read_dir(here.join("tests")).unwrap() {
        let file = file.unwrap().path();
        if file.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let code = std::fs::read_to_string(&file).unwrap();
        let name = file.file_stem().unwrap().to_str().unwrap();
        if ["[\"listen\"", "[\"compare\""].iter().any(|c| code.contains(c)) && !group.contains(&format!("binary_id(m2::{name})")) {
            left_out.push(name.to_owned());
        }
    }
    left_out.sort();
    assert!(left_out.is_empty(), "these run `m2 listen` or `m2 compare` out of turn: {left_out:?}");
}

/// `m2 listen` with `home` as HOME, no device and no MIDI.
fn listen(home: &Path, args: &[&str]) -> std::process::Output {
    let _one = one_listen();
    app::m2_in(home, &[&["listen"], args].concat(), &[])
}

/// What `m2 listen … --json` printed.
fn json_of(o: &std::process::Output) -> Value {
    assert!(o.status.success(), "m2 listen: {}", said(o));
    serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("not JSON ({e}): {}", said(o)))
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

/// A copy of first-song in a temp folder, and a home of its own.
fn first_song(name: &str) -> (Temp, PathBuf, PathBuf) {
    let temp = Temp::new(name);
    let song = temp.0.join("song");
    copy(&example("first-song"), &song);
    let home = temp.0.join("home");
    std::fs::create_dir_all(&home).unwrap();
    (temp, song, home)
}

fn number(v: &Value, what: &str) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{what} isn't a number: {v}"))
}

// AGENT-7: the mix and every track, each two ways: its own sound and as it reaches the mix, each
// with its loudness, true peak and crest; the mix and each track as heard with its bands and
// stereo. The whole song is exact. The bars named are that range, approximate when the preroll
// doesn't reach the start, and `--tracks` measures those tracks alone. Nothing is written.
#[test]
fn m2_listen_reports_every_track_and_the_mix() {
    let (_temp, song, home) = first_song("listen-every");
    let dir = song.to_str().unwrap();
    let before = tree(&song);
    let v = json_of(&listen(&home, &[dir, "--json"]));
    assert_eq!((&v["bars"], &v["exact"], &v["as_heard"]), (&json!([1, 8]), &json!(true), &json!(false)), "{v:#}");
    let mix = &v["mix"];
    for k in ["lufs", "lufs_short_max", "true_peak", "peak", "rms", "crest"] {
        number(&mix[k], &format!("the mix's {k}"));
    }
    assert_eq!(mix["bands"].as_object().map(|b| b.len()), Some(10), "{mix:#}");
    number(&mix["stereo"]["correlation"], "the mix's correlation");
    let tracks = v["tracks"].as_object().expect("tracks");
    assert_eq!(tracks.keys().collect::<Vec<_>>(), ["bass", "hats", "keys", "kick"], "{v:#}");
    for (key, t) in tracks {
        for k in ["lufs", "true_peak", "crest"] {
            number(&t["own"][k], &format!("{key}'s own {k}"));
            number(&t["heard"][k], &format!("{key} as heard, {k}"));
        }
        assert_eq!(t["heard"]["bands"].as_object().map(|b| b.len()), Some(10), "{key}: {t:#}");
        assert_eq!(t["channel"], json!(key), "{key}'s channel");
    }
    // The hats are turned down 6 dB in the mixer: quieter as heard than on their own.
    let hats = &tracks["hats"];
    let down = number(&hats["own"]["lufs"], "hats") - number(&hats["heard"]["lufs"], "hats as heard");
    assert!((5.0..8.0).contains(&down), "the hats' fader: {down} dB");
    assert!(v["masking"].is_array() && v["silent"] == json!([]), "{v:#}");
    // Bars 5 to 6, of the kick and the bass: approximate, as the preroll starts at bar 3.
    let v = json_of(&listen(&home, &[dir, "--bars", "5-6", "--tracks", "kick,bass", "--json"]));
    assert_eq!((&v["bars"], &v["exact"]), (&json!([5, 6]), &json!(false)), "{v:#}");
    assert!(v["approximate"].as_str().is_some_and(|s| s.contains("bar 3")), "{v:#}");
    assert_eq!(v["tracks"].as_object().unwrap().keys().collect::<Vec<_>>(), ["bass", "kick"]);
    let seconds = number(&v["seconds"][1], "the end") - number(&v["seconds"][0], "the start");
    assert!((seconds - 2.0 * 4.0 * 60.0 / 124.0).abs() < 1e-3, "two bars at 124 bpm: {seconds}");
    // In words, without --json: the mix, each track, and that these are measures, not listening.
    let o = listen(&home, &[dir]);
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{}", said(&o));
    for word in ["mix", "kick", "hats", "bass", "keys", "LUFS", "dBTP"] {
        assert!(text.contains(word), "{word}: {text}");
    }
    // AGENT-26: with no app open there is no musician to point at, nor a V to press: it says only
    // that these are measures. (With the app open it asks them: `m2_listen_with_a_tx_writes_nothing`.)
    assert!(text.contains("These are measures, not listening.") && !text.contains("press V"), "{text}");
    // Unknown tracks and bars past the end are refused, naming what there is.
    let o = listen(&home, &[dir, "--tracks", "snare"]);
    assert!(!o.status.success() && said(&o).contains("kick"), "{}", said(&o));
    let o = listen(&home, &[dir, "--bars", "9-12"]);
    assert!(!o.status.success() && said(&o).contains("8 bars"), "{}", said(&o));
    assert_eq!(tree(&song), before, "listening writes nothing");
}

// AGENT-46: the same frames as export, even when the range starts halfway through a block.
// The first bar warms the meters but must not be in the WAV.
#[test]
fn wav_preview_is_the_measured_range() {
    let (temp, song, home) = first_song("listen-wav");
    let dir = song.to_str().unwrap();
    let path = |name: &str| temp.0.join(name).to_str().unwrap().to_owned();
    let (wav, png, export) = (path("mix.wav"), path("mix.png"), path("export.wav"));
    let plain = json_of(&listen(&home, &[dir, "--bars", "2", "--json"]));
    assert!(plain.get("wav").is_none());
    let v = json_of(&listen(&home, &["--wav", &wav, dir, "--bars", "2", "--png", &png, "--json"]));
    assert_eq!(v["mix"], plain["mix"]);
    assert_eq!(v["png"]["path"], png);
    let bar = 4.0 * 60.0 / 124.0;
    let frames = |bars: f64| (bars * bar * 48000.0).round() as u32;
    let n = frames(2.0) - frames(1.0);
    assert_eq!(v["wav"], json!({"path":wav,"rate":48000,"channels":2,"bits":24,"frames":n}));
    let reader = hound::WavReader::open(&wav).unwrap();
    let spec = reader.spec();
    assert_eq!((spec.channels, spec.bits_per_sample, spec.sample_rate, reader.duration()), (2, 24, 48000, n));
    let seconds = (n as f64 / 48000.0).to_string();
    let o = app::m2_in(&home, &["render", dir, &export, "--from-bar", "2", "--seconds", &seconds], &[]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(std::fs::read(&wav).unwrap() == std::fs::read(&export).unwrap(), "the exact same samples and header");

    let (kick, solo) = (path("kick.wav"), path("solo.wav"));
    let o = listen(&home, &[dir, "--bars", "2", "--tracks", "kick", "--wav", &kick]);
    assert!(o.status.success() && said(&o).contains(&kick), "{}", said(&o));
    std::fs::create_dir_all(song.join(".music2")).unwrap();
    std::fs::write(song.join(".music2/overlays.json"), r#"{"mute": [], "solo": ["kick"]}"#).unwrap();
    let o = listen(&home, &[dir, "--bars", "2", "--as-heard", "--wav", &solo]);
    assert!(o.status.success(), "{}", said(&o));
    let bytes = std::fs::read(&kick).unwrap();
    assert!(bytes != std::fs::read(&wav).unwrap() && bytes == std::fs::read(&solo).unwrap(), "the kick alone");
}

// AGENT-46: each side uses its own tempo, compared against an independent export of each song.
#[test]
fn wav_previews_compare_without_applying() {
    let (temp, song, home) = first_song("listen-pair");
    let dir = song.to_str().unwrap();
    let before = tree(&song);
    let tx = tx_text(&song, &temp.0, "slower", "data/arrangement.json", "\"bpm\": 124", "\"bpm\": 62");
    let base = temp.0.join("my.try.wav");
    let v = json_of(&listen(&home, &[dir, "--bars", "1", "--with", tx.to_str().unwrap(), "--wav", base.to_str().unwrap(), "--json"]));
    assert!(!base.exists() && v.get("wav").is_none() && v["difference"].is_object());
    let slower = temp.0.join("slower");
    copy(&song, &slower);
    let data = slower.join("data/arrangement.json");
    std::fs::write(&data, std::fs::read_to_string(&data).unwrap().replace("124", "62")).unwrap();
    for (side, input, bpm) in [("before", dir, 124.0), ("after", slower.to_str().unwrap(), 62.0)] {
        let wav = temp.0.join(format!("my.try.{side}.wav"));
        assert_eq!(v[side]["wav"]["path"], json!(wav));
        let seconds = 240.0_f64 / bpm;
        assert_eq!(v[side]["wav"]["frames"], (seconds * 48000.0).round() as u64);
        let export = temp.0.join(format!("{side}.wav"));
        let o = app::m2_in(&home, &["render", input, export.to_str().unwrap(), "--seconds", &seconds.to_string()], &[]);
        assert!(o.status.success(), "{}", said(&o));
        assert!(std::fs::read(&wav).unwrap() == std::fs::read(&export).unwrap(), "{side} differs from its own export");
    }
    let o = listen(&home, &[dir, "--bars", "5", "--with", tx.to_str().unwrap(), "--wav", temp.0.join("x.wav").to_str().unwrap()]);
    let text = said(&o);
    assert!(o.status.success() && ["x.before.wav", "x.after.wav", "approximate"].iter().all(|s| text.contains(s)), "{text}");
    assert_eq!(tree(&song), before);
}

// AGENT-52, AGENT-46: each side of a pair, written as it is, is byte for byte the WAV `m2 listen
// --with --wav` writes of the same bars, and its own numbers are the listen's: with bars before
// the range that ring into it, and at another tempo. The gain is beside them, in neither.
#[test]
fn a_pairs_raw_side_is_the_listens_wav() {
    use m2_editor::compare::{Options, Pair, Sides, pair};
    use m2_editor::listen::{Named, Range};
    let (temp, song, home) = first_song("listen-compare");
    let mut s = m2_session::Session::open_read_only(&song, app::packages()).unwrap();
    let louder = tx_text(&song, &temp.0, "louder", "song.ts", "db(-5)", "db(4)");
    let slower = tx_text(&song, &temp.0, "slower", "data/arrangement.json", "\"bpm\": 124", "\"bpm\": 62");
    let mut turned = false;
    for tx in [louder, slower] {
        let base = temp.0.join("x.wav");
        let args = [song.to_str().unwrap(), "--bars", "5-6", "--with", tx.to_str().unwrap(), "--wav", base.to_str().unwrap(), "--json"];
        let said = json_of(&listen(&home, &args));
        let change = m2_song::Tx::from_json(&serde_json::from_slice(&std::fs::read(&tx).unwrap()).unwrap()).unwrap();
        let after = std::sync::Arc::new(s.check(&change).unwrap_or_else(|r| panic!("{r}")).candidate().duplicate());
        let sides = Sides::Song {
            revs: [s.accepted_arc(), after],
            packages: &s.packages,
            range: Range { bars: (5, 6), beats: (16.0, 24.0), named: Named::Bars },
            overlays: None,
            threads: m2_editor::render::Threads::Beside,
        };
        let going = std::sync::atomic::AtomicBool::new(false);
        let Pair { compared, sounds } = pair(sides, ["Before", "After"], &Options::default(), &going).unwrap();
        turned |= compared.gains().iter().any(|&g| g < 0.0);
        let report = serde_json::to_value(&compared).unwrap();
        for ((side, letter), sound) in [("before", "a"), ("after", "b")].into_iter().zip(&sounds) {
            let mut raw = std::io::Cursor::new(vec![]);
            sound.write(&mut raw, 0.0).unwrap();
            let wav = temp.0.join(format!("x.{side}.wav"));
            assert!(raw.into_inner() == std::fs::read(&wav).unwrap(), "{side} of {} isn't the listen's WAV", tx.display());
            for level in ["lufs", "true_peak"] {
                assert_eq!(report[letter][level], said[side]["mix"][level], "{side}'s {level}");
            }
            std::fs::remove_file(&wav).unwrap();
        }
    }
    assert!(turned, "no side was turned down, so nothing here shows a gain is in neither");
}

// AGENT-46, AGENT-33: refuse unsafe paths before rendering. Leave no half of a failed pair.
#[test]
fn wav_preview_protects_the_song_and_existing_files() {
    let (temp, song, home) = first_song("listen-paths");
    let dir = song.to_str().unwrap();
    let paths = tree(&song);
    let wav = temp.0.join("try.wav");
    let path = wav.to_str().unwrap();
    let inside = song.join("in.wav");
    let o = listen(&home, &[dir, "--wav", inside.to_str().unwrap()]);
    assert!(!o.status.success() && said(&o).contains("in the song"), "{}", said(&o));
    assert_eq!(tree(&song), paths);
    let o = listen(&home, &[dir, "--png", path, "--wav", path]);
    assert!(!o.status.success() && !wav.exists(), "{}", said(&o));
    let tx = hats_up(&song, &temp.0);
    let pair = || listen(&home, &[dir, "--with", tx.to_str().unwrap(), "--wav", path]);
    let (before, after) = (temp.0.join("try.before.wav"), temp.0.join("try.after.wav"));
    std::fs::write(&after, b"keep").unwrap();
    let o = pair();
    assert!(!o.status.success() && said(&o).contains("try.after.wav") && !before.exists(), "{}", said(&o));
    assert_eq!(std::fs::read(&after).unwrap(), b"keep");
    std::fs::remove_file(&after).unwrap();
    std::fs::write(&tx, "{}").unwrap();
    let o = pair();
    assert!(!o.status.success() && said(&o).contains("--with") && !before.exists() && !after.exists(), "{}", said(&o));
    let input = temp.0.join("input.wav");
    std::fs::write(&input, sine_wav(1)).unwrap();
    let o = listen(&home, &[input.to_str().unwrap(), "--wav", path]);
    assert!(!o.status.success() && said(&o).contains("--wav is for a song") && !wav.exists(), "{}", said(&o));
}

/// The samples of the WAV at `path`: 24-bit, 48 kHz, both channels in turn.
fn samples(path: &Path) -> Vec<i32> {
    let mut reader = hound::WavReader::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let spec = reader.spec();
    assert_eq!((spec.channels, spec.bits_per_sample, spec.sample_rate), (2, 24, 48000), "{}", path.display());
    reader.samples::<i32>().map(Result::unwrap).collect()
}

/// The files `parts` lists, joined: each holds the frames it says, and starts where the one before
/// it ended. The bars of each, and all their samples.
fn joined(parts: &Value) -> (Vec<Value>, Vec<i32>) {
    let (mut bars, mut all, mut next) = (vec![], vec![], None);
    for f in parts["files"].as_array().unwrap_or_else(|| panic!("no files: {parts:#}")) {
        let (start, end) = (f["start"].as_u64().unwrap(), f["end"].as_u64().unwrap());
        assert!(next.is_none_or(|n| n == start) && end > start, "{f:#} after frame {next:?}");
        let held = samples(Path::new(f["path"].as_str().unwrap()));
        assert_eq!((json!(end - start), held.len() as u64), (f["frames"].clone(), 2 * (end - start)), "{f:#}");
        next = Some(end);
        bars.push(f["bars"].clone());
        all.extend(held);
    }
    (bars, all)
}

/// A song whose hats ring on in a long reverb: 32 beats, slower from the middle of bar 4, three
/// beats to a bar from bar 5, so ten bars, the last a beat long.
fn ringing(name: &str) -> (Temp, PathBuf, PathBuf) {
    let song_ts = "import { song } from \"@m2/core\";\nimport { reverb } from \"@m2/effects\";\nimport { master, mixer } from \"std/mix\";\n\
                   import hats from \"./tracks/hats\";\n\nexport default song(() => master(mixer({ hats: reverb(hats.out, { size: 1, damping: \
                   0, mix: 0.9 }) })));\n";
    let arrangement = r#"{"tempo": [{"beat": 0, "bpm": 124}, {"beat": 13.5, "bpm": 97.3}],
        "meter": [{"beat": 0, "beats": 4, "unit": 4}, {"beat": 16, "beats": 3, "unit": 4}]}"#;
    let (temp, song, home) = song_of(name, &[("song.ts", song_ts), ("data/arrangement.json", arrangement)]);
    app::listing(&song, "@m2/effects");
    (temp, song, home)
}

// AGENT-54: the files of `--every` are one render cut at bar lines. Joined, they are the one file
// `--wav` writes and the frames `m2 render` writes, over a tail that rings across every cut, a
// change of tempo inside a file, a change of meter and a last file cut short. A listen of its own
// from bar 5 on isn't the file from bar 5 on: nothing from before its preroll rings into it.
#[test]
fn parts_join_up_into_the_one_file_they_are_cut_from() {
    let (temp, song, home) = ringing("listen-parts");
    let dir = song.to_str().unwrap();
    let was = tree(&song);
    let path = |name: &str| temp.0.join(name).to_str().unwrap().to_owned();
    let whole = json_of(&listen(&home, &[dir, "--wav", &path("one.wav"), "--json"]));
    assert!(whole["bars"] == json!([1, 10]) && whole.get("parts").is_none(), "{whole:#}");
    let v = json_of(&listen(&home, &[dir, "--wav", &path("mix.wav"), "--every", "4", "--json"]));
    assert!(v.get("wav").is_none() && !temp.0.join("mix.wav").exists(), "{v:#}");
    assert_eq!(v["mix"], whole["mix"], "the cuts change no measure");
    let parts = &v["parts"];
    for (k, want) in [("every", json!(4)), ("rate", json!(48000)), ("channels", json!(2)), ("bits", json!(24))] {
        assert_eq!(parts[k], want, "{k}: {parts:#}");
    }
    assert_eq!(parts["music2"], env!("CARGO_PKG_VERSION"));
    let paths: Vec<&str> = parts["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert_eq!(paths, [path("mix.01-04.wav"), path("mix.05-08.wav"), path("mix.09-10.wav")]);
    let (bars, all) = joined(parts);
    assert_eq!((json!(bars), &parts["files"][0]["start"]), (json!([[1, 4], [5, 8], [9, 10]]), &json!(0)));
    // Bar 5 starts at beat 16: 13.5 beats at 124 bpm, then 2.5 at 97.3.
    let fifth = ((13.5 * 60.0 / 124.0 + 2.5 * 60.0 / 97.3) * 48000.0_f64).round() as u64;
    assert_eq!(parts["files"][1]["start"], json!(fifth));
    assert!(all == samples(&temp.0.join("one.wav")), "joined, they are the one file");
    let seconds = (all.len() as f64 / 2.0 / 48000.0).to_string();
    let o = app::m2_in(&home, &["render", dir, &path("export.wav"), "--seconds", &seconds], &[]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(all == samples(&temp.0.join("export.wav")), "joined, they are the export");
    let alone = json_of(&listen(&home, &[dir, "--bars", "5-8", "--wav", &path("alone.wav"), "--json"]));
    let (alone, part) = (samples(Path::new(alone["wav"]["path"].as_str().unwrap())), samples(&temp.0.join("mix.05-08.wav")));
    assert!(alone.len() == part.len() && alone != part, "this song wouldn't tell a cut from a new start");
    assert_eq!(tree(&song), was, "nothing is written into the song");
}

// AGENT-54: a range that starts late is one render too, one bar in each file; the words name each
// file by its bars.
#[test]
fn parts_of_a_late_range_join_up() {
    let (temp, song, home) = ringing("listen-parts-late");
    let dir = song.to_str().unwrap();
    let path = |name: &str| temp.0.join(name).to_str().unwrap().to_owned();
    let whole = json_of(&listen(&home, &[dir, "--bars", "6-9", "--wav", &path("one.wav"), "--json"]));
    let v = json_of(&listen(&home, &[dir, "--bars", "6-9", "--every", "1", "--wav", &path("mix.wav"), "--json"]));
    assert_eq!((&whole["exact"], &v["exact"], &v["approximate"]), (&json!(false), &json!(false), &whole["approximate"]));
    let (bars, all) = joined(&v["parts"]);
    assert_eq!(json!(bars), json!([[6, 6], [7, 7], [8, 8], [9, 9]]));
    assert!(all == samples(&temp.0.join("one.wav")));
    let first = (number(&v["seconds"][0], "the start") * 48000.0).round();
    assert!((number(&v["parts"]["files"][0]["start"], "its first frame") - first).abs() <= 48.0, "counted from the song's start: {v:#}");
    let o = listen(&home, &[dir, "--bars", "6-9", "--every", "3", "--wav", &path("said.wav")]);
    let text = said(&o);
    assert!(o.status.success(), "{text}");
    for (bars, name) in [("bars 6-8", "said.06-08.wav"), ("bar 9", "said.09.wav")] {
        assert!(text.lines().any(|l| l.contains(bars) && l.contains(name)), "{bars}: {text}");
    }
}

// AGENT-54: a loop that starts and stops inside a bar starts the first file and stops the last
// there; the cuts between them are the song's bar lines, not so many bars from the loop's start.
#[test]
fn parts_of_a_loop_are_cut_at_the_songs_bar_lines() {
    let (temp, song, home) = ringing("listen-parts-loop");
    let dir = song.to_str().unwrap();
    std::fs::create_dir_all(song.join(".music2")).unwrap();
    std::fs::write(song.join(".music2/view.json"), r#"{"loop": {"start": 6, "end": 13, "on": true}}"#).unwrap();
    let path = |name: &str| temp.0.join(name).to_str().unwrap().to_owned();
    let whole = json_of(&listen(&home, &[dir, "--wav", &path("one.wav"), "--json"]));
    assert_eq!((&whole["range"], &whole["bars"]), (&json!("loop"), &json!([2, 4])), "{whole:#}");
    let v = json_of(&listen(&home, &[dir, "--every", "1", "--wav", &path("mix.wav"), "--json"]));
    let (bars, all) = joined(&v["parts"]);
    assert_eq!(json!(bars), json!([[2, 2], [3, 3], [4, 4]]));
    assert!(all == samples(&temp.0.join("one.wav")));
    let starts: Vec<u64> = v["parts"]["files"].as_array().unwrap().iter().map(|f| f["start"].as_u64().unwrap()).collect();
    let at = |beat: f64| (beat * 60.0 / 124.0 * 48000.0).round() as u64;
    assert_eq!(starts, [at(6.0), at(8.0), at(12.0)], "the loop's start, then the lines of bars 3 and 4");
    assert_eq!(v["parts"]["files"][2]["end"], at(13.0));
}

// AGENT-54: a comparison cuts both sides at the same bars, each at its own tempo, and each side
// says which song it is: the one before is the song as it is, whichever bars are heard.
#[test]
fn parts_of_a_comparison_cut_both_sides_at_the_same_bars() {
    let (temp, song, home) = ringing("listen-parts-pair");
    let dir = song.to_str().unwrap();
    let was = tree(&song);
    let path = |name: &str| temp.0.join(name).to_str().unwrap().to_owned();
    let tx = tx_text(&song, &temp.0, "slower", "data/arrangement.json", "\"bpm\": 124", "\"bpm\": 62");
    let with = |more: &[&str]| {
        json_of(&listen(&home, &[&[dir, "--bars", "1-5", "--with", tx.to_str().unwrap(), "--json", "--wav"], more].concat()))
    };
    with(&[&path("one.wav")]);
    let v = with(&[&path("mix.wav"), "--every", "2"]);
    assert!(v.get("parts").is_none() && v["difference"].is_object(), "{v:#}");
    for side in ["before", "after"] {
        assert!(v[side].get("wav").is_none(), "{side}: {v:#}");
        let (bars, all) = joined(&v[side]["parts"]);
        assert_eq!(json!(bars), json!([[1, 2], [3, 4], [5, 5]]), "{side}");
        assert_eq!(v[side]["parts"]["files"][2]["path"], json!(path(&format!("mix.{side}.05.wav"))));
        assert!(all == samples(&temp.0.join(format!("one.{side}.wav"))), "{side}: joined, they are its one file");
    }
    assert_ne!(v["before"]["parts"]["files"][1]["start"], v["after"]["parts"]["files"][1]["start"], "each at its own tempo");
    let plain = json_of(&listen(&home, &[dir, "--bars", "2", "--every", "1", "--wav", &path("plain.wav"), "--json"]));
    assert_eq!(v["before"]["parts"]["song"], plain["parts"]["song"], "the same song");
    assert_ne!(v["before"]["parts"]["song"], v["after"]["parts"]["song"], "another song");
    assert_eq!(tree(&song), was, "nothing is written into the song");
}

// AGENT-54: the hash of the song changes with what it plays, a recording only its code names
// included, and with nothing else.
#[test]
fn parts_say_which_song_they_are_of() {
    let temp = Temp::new("listen-parts-song");
    let (song, home) = (temp.0.join("song"), temp.0.join("home"));
    copy(&example("sampler"), &song);
    std::fs::create_dir_all(&home).unwrap();
    let hash = |name: &str| {
        let wav = temp.0.join(name);
        let v = json_of(&listen(&home, &[song.to_str().unwrap(), "--bars", "1", "--every", "1", "--wav", wav.to_str().unwrap(), "--json"]));
        let said = v["parts"]["song"].as_str().unwrap_or_else(|| panic!("no hash: {v:#}")).to_owned();
        assert!(said.strip_prefix("sha256:").is_some_and(|h| h.len() == 64), "{said}");
        said
    };
    let first = hash("first.wav");
    // What the song doesn't play, or isn't part of it, changes nothing.
    std::fs::write(song.join("assets/unused.wav"), sine_wav(1)).unwrap();
    std::fs::write(song.join("notes.txt"), "mine").unwrap();
    assert_eq!(hash("again.wav"), first);
    let kick = song.join("assets/kick.wav");
    let bytes = std::fs::read(&kick).unwrap();
    std::fs::write(&kick, sine_wav(1)).unwrap();
    let other = hash("sample.wav");
    assert_ne!(other, first, "another recording under the same name");
    std::fs::write(&kick, bytes).unwrap();
    assert_eq!(hash("back.wav"), first, "and back");
    let notes = song.join("data/keys/notes.json");
    std::fs::write(&notes, std::fs::read_to_string(&notes).unwrap().replacen("\"velocity\": 0.", "\"velocity\": 0.1", 1)).unwrap();
    let louder = hash("note.wav");
    assert!(louder != first && louder != other, "another note");
}

// AGENT-54, AGENT-47: no file is replaced, no picture takes a file's name, and a listen that fails
// leaves none of its files: not when a name is taken, not when the change is refused. (A file that
// changed before its turn: the unit test in `src/listen_parts.rs`.)
#[test]
fn parts_leave_nothing_behind_when_refused() {
    let (temp, song, home) = ringing("listen-parts-refused");
    let dir = song.to_str().unwrap();
    let out = temp.0.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let at = |name: &str| out.join(name).to_str().unwrap().to_owned();
    let (was, wav) = (tree(&song), at("mix.wav"));
    let refused = |args: &[&str], says: &str| {
        let seen = names(&out);
        let o = listen(&home, &[&[dir, "--wav", &wav, "--every", "2"], args].concat());
        assert!(!o.status.success() && said(&o).contains(says), "{args:?}: {}", said(&o));
        assert_eq!((names(&out), tree(&song)), (seen, was.clone()), "{args:?}");
    };
    std::fs::write(at("mix.05-06.wav"), b"keep").unwrap();
    refused(&[], "mix.05-06.wav is already there");
    assert_eq!(std::fs::read(at("mix.05-06.wav")).unwrap(), b"keep");
    std::fs::remove_file(at("mix.05-06.wav")).unwrap();
    refused(&["--png", &at("mix.03-04.wav")], "is also a --wav name");
    refused(&["--png", &wav], "is also a --wav name");
    refused(&["--tracks", "snare"], "snare");
    let tx = temp.0.join("bad.json");
    std::fs::write(&tx, "{}").unwrap();
    refused(&["--with", tx.to_str().unwrap()], "--with");
    let inside = song.join("mix.wav");
    let o = listen(&home, &[dir, "--every", "2", "--wav", inside.to_str().unwrap()]);
    assert!(!o.status.success() && said(&o).contains("in the song"), "{}", said(&o));
    assert_eq!(tree(&song), was);
}

// AGENT-54: words it can't take are refused before anything renders, with the fix.
#[test]
fn every_takes_whole_bars_and_needs_a_wav() {
    let (temp, song, home) = first_song("listen-every-words");
    let dir = song.to_str().unwrap();
    let wav = temp.0.join("mix.wav");
    let path = wav.to_str().unwrap();
    let seen = names(&temp.0);
    for word in ["0", "1.5", "-2", "four", ""] {
        let o = listen(&home, &[dir, "--wav", path, "--every", word]);
        assert!(o.status.code() == Some(2) && said(&o).contains("--every takes"), "{word:?}: {:?} {}", o.status, said(&o));
    }
    let input = temp.0.join("input.wav");
    std::fs::write(&input, sine_wav(1)).unwrap();
    for (args, says) in [
        (vec![dir, "--every", "2"], "--wav"),
        (vec![dir, "--every", "2", "--wav", path, "--to", "boss@bar"], "--to"),
        (vec![input.to_str().unwrap(), "--every", "2"], "--every is for a song"),
    ] {
        let o = listen(&home, &args);
        assert!(!o.status.success() && said(&o).contains(says), "{args:?}: {}", said(&o));
    }
    std::fs::remove_file(&input).unwrap();
    assert_eq!(names(&temp.0), seen);
}

// AGENT-54: more files than a program may hold open, as a long song has in short files.
#[test]
fn parts_can_outnumber_the_files_a_program_may_open() {
    let (temp, song, home) = song_of("listen-parts-many", &[("tracks/hats.ts", &sine_track("hats", 220.0, -12.0)), ("song.ts", MANY)]);
    let arrangement = r#"{"tempo": [{"beat": 0, "bpm": 960}], "meter": []}"#;
    std::fs::write(song.join("data/arrangement.json"), arrangement).unwrap();
    let hits = song.join("data/hats/hits.json");
    std::fs::write(&hits, std::fs::read_to_string(&hits).unwrap().replacen("\"length\": 32", "\"length\": 1200", 1)).unwrap();
    let _one = one_listen();
    let wav = temp.0.join("mix.wav");
    let o = Command::new("/bin/sh")
        .args(["-c", "ulimit -n 256 && exec \"$0\" \"$@\"", env!("CARGO_BIN_EXE_m2"), "listen", song.to_str().unwrap()])
        .args(["--every", "1", "--json", "--wav", wav.to_str().unwrap()])
        .envs([("HOME", home.to_str().unwrap()), ("M2_AUDIO", "none"), ("M2_MIDI", "none"), ("M2_REGISTRY", "none")])
        .output()
        .unwrap();
    let v = json_of(&o);
    let (bars, all) = joined(&v["parts"]);
    assert_eq!((bars.len(), all.len()), (300, 2 * 300 * 12_000));
    assert_eq!(v["parts"]["files"][299]["path"], json!(temp.0.join("mix.300.wav")));
    assert_eq!(v["parts"]["files"][0]["path"], json!(temp.0.join("mix.001.wav")));
}

/// A song that is its hats alone.
const MANY: &str = "import { song } from \"@m2/core\";\nimport { master, mixer } from \"std/mix\";\nimport hats from \"./tracks/hats\";\n\n\
                    export default song(() => master(mixer({ hats: hats.out })));\n";

/// The names in `dir`, sorted: what a refused listen leaves as it found it, hidden files too.
fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    all.sort();
    all
}

/// What each of `paths` holds (links followed) and where each link points.
fn held(paths: &[&Path]) -> Vec<(Option<Vec<u8>>, Option<PathBuf>)> {
    paths.iter().map(|p| (std::fs::read(p).ok(), std::fs::read_link(p).ok())).collect()
}

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

// AGENT-47: an output that names the song's own file through a link, through a link to nowhere,
// as a hard link, or through a link spelled with `..`, is refused in words before anything
// renders. The song, the links and their folder stay as they were, and no preview is left. On the
// first build of `--wav`, each of these drew a picture over song.ts and said it had succeeded.
#[test]
fn listen_writes_through_no_link() {
    let (temp, song, home) = first_song("listen-links");
    let dir = song.to_str().unwrap();
    let out = temp.0.join("out");
    std::fs::create_dir_all(out.join("x")).unwrap();
    let code = song.join("song.ts");
    let (soft, nowhere, hard) = (out.join("alias.png"), out.join("nowhere.png"), out.join("hard.png"));
    std::os::unix::fs::symlink(&code, &soft).unwrap();
    std::os::unix::fs::symlink(out.join("missing.png"), &nowhere).unwrap();
    std::fs::hard_link(&code, &hard).unwrap();
    let (was, seen, links) = (tree(&song), names(&out), held(&[&soft, &nowhere, &hard]));
    let mix = out.join("mix.wav");
    let round = out.join("x/../alias.png");
    for (png, says) in [(&soft, "is a link"), (&nowhere, "is a link"), (&hard, "other names"), (&round, "is a link")] {
        let o = listen(&home, &[dir, "--bars", "1", "--wav", mix.to_str().unwrap(), "--png", png.to_str().unwrap()]);
        assert!(!o.status.success() && said(&o).contains(says) && said(&o).contains("nothing was rendered"), "{png:?}: {}", said(&o));
        assert_eq!((tree(&song), names(&out), held(&[&soft, &nowhere, &hard])), (was.clone(), seen.clone(), links.clone()), "{png:?}");
    }
    for wav in [&soft, &hard] {
        let o = listen(&home, &[dir, "--bars", "1", "--wav", wav.to_str().unwrap()]);
        assert!(!o.status.success() && said(&o).contains("is already there"), "{wav:?}: {}", said(&o));
        assert_eq!((tree(&song), names(&out), held(&[&soft, &nowhere, &hard])), (was.clone(), seen.clone(), links.clone()), "{wav:?}");
    }
}

// AGENT-47, AGENT-33: measuring a file never draws over it, whatever names it (itself, a link, a
// hard link; a WAV or a FLAC), nor over another file with other names or that isn't a picture. A
// picture of its own still draws, and draws again over itself.
#[test]
fn a_file_listen_never_draws_over_what_it_measures() {
    let temp = Temp::new("listen-file-out");
    let (home, files) = (temp.0.join("home"), temp.0.join("files"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&files).unwrap();
    let (wav, flac) = (files.join("input.wav"), files.join("input.flac"));
    std::fs::write(&wav, sine_wav(1)).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures/flac");
    std::fs::copy(fixtures.join("16bit-stereo.flac"), &flac).unwrap();
    let (soft, hard) = (files.join("alias.png"), files.join("hard.png"));
    std::os::unix::fs::symlink(&wav, &soft).unwrap();
    std::fs::hard_link(&flac, &hard).unwrap();
    let notes = files.join("notes.txt");
    std::fs::write(&notes, "mine").unwrap();
    let (seen, kept) = (names(&files), held(&[&wav, &flac, &soft, &hard, &notes]));
    for (input, png, says) in [
        (&wav, &wav, "what this listen reads"),
        (&flac, &flac, "what this listen reads"),
        (&wav, &soft, "is a link"),
        (&flac, &hard, "what this listen reads"),
        (&wav, &hard, "other names"),
        (&wav, &notes, "isn't a PNG"),
    ] {
        let o = listen(&home, &[input.to_str().unwrap(), "--png", png.to_str().unwrap()]);
        assert!(!o.status.success() && said(&o).contains(says), "{input:?} --png {png:?}: {}", said(&o));
        assert_eq!((names(&files), held(&[&wav, &flac, &soft, &hard, &notes])), (seen.clone(), kept.clone()), "{input:?} --png {png:?}");
    }
    let pic = files.join("pic.png");
    for _ in 0..2 {
        let v = json_of(&listen(&home, &[wav.to_str().unwrap(), "--png", pic.to_str().unwrap(), "--json"]));
        assert_eq!(v["png"]["path"], json!(pic), "{v:#}");
        assert!(std::fs::read(&pic).unwrap().starts_with(PNG_SIGNATURE));
    }
    let mut now = seen.clone();
    now.push("pic.png".to_owned());
    now.sort();
    assert_eq!((names(&files), held(&[&wav, &flac, &soft, &hard, &notes])), (now, kept));
}

// AGENT-47, AGENT-46: in a comparison the picture never takes the Tx's name, the `--wav` name it
// was given (with a real WAV there or with none) or either preview's, spelled plainly or with
// `..`: each is refused before anything renders and leaves the folder as it was. The first build
// drew over the Tx, and over a WAV named as `--wav`, and made both previews beside it. A clean
// comparison still writes all three.
#[test]
fn a_comparison_keeps_its_tx_and_its_wav_names() {
    let (temp, song, home) = first_song("listen-pair-out");
    let dir = song.to_str().unwrap();
    let out = temp.0.join("out");
    std::fs::create_dir_all(out.join("x")).unwrap();
    let tx = hats_up(&song, &out);
    let existing = out.join("existing.wav");
    std::fs::write(&existing, sine_wav(1)).unwrap();
    let (was, seen, kept) = (tree(&song), names(&out), held(&[&tx, &existing]));
    let at = |name: &str| out.join(name).to_str().unwrap().to_owned();
    for (wav, png) in [
        ("trial.wav", "hats-up.json"),
        ("existing.wav", "existing.wav"),
        ("fresh.wav", "fresh.wav"),
        ("trial.wav", "trial.before.wav"),
        ("trial.wav", "trial.after.wav"),
        ("existing.wav", "x/../existing.wav"),
    ] {
        let o = listen(&home, &[dir, "--bars", "1", "--with", tx.to_str().unwrap(), "--wav", &at(wav), "--png", &at(png)]);
        assert!(!o.status.success() && said(&o).contains("nothing was rendered"), "--wav {wav} --png {png}: {}", said(&o));
        assert!(!said(&o).contains(".:"), "{}", said(&o));
        assert_eq!(
            (tree(&song), names(&out), held(&[&tx, &existing])),
            (was.clone(), seen.clone(), kept.clone()),
            "--wav {wav} --png {png}"
        );
    }
    let v = json_of(&listen(
        &home,
        &[dir, "--bars", "1", "--with", tx.to_str().unwrap(), "--wav", &at("ok.wav"), "--png", &at("ok.png"), "--json"],
    ));
    assert_eq!(
        (&v["before"]["wav"]["path"], &v["after"]["wav"]["path"], &v["png"]["path"]),
        (&json!(at("ok.before.wav")), &json!(at("ok.after.wav")), &json!(at("ok.png")))
    );
    assert!(std::fs::read(out.join("ok.png")).unwrap().starts_with(PNG_SIGNATURE));
    let mut now = seen.clone();
    now.extend(["ok.after.wav", "ok.before.wav", "ok.png"].map(String::from));
    now.sort();
    assert_eq!((tree(&song), names(&out), held(&[&tx, &existing])), (was, now, kept));
}

/// Whether the volume of `dir` treats `a` and `b` as one name: a probe file made as `a`, looked up
/// as `b`, then removed.
fn one_name(dir: &Path, a: &str, b: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    let probe = dir.join(a);
    std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).unwrap();
    let ino = std::fs::symlink_metadata(&probe).unwrap().ino();
    let one = std::fs::symlink_metadata(dir.join(b)).is_ok_and(|m| m.ino() == ino);
    std::fs::remove_file(&probe).unwrap();
    one
}

// AGENT-47 (the second review, reproduced twice on a Mac volume that ignores capitals): in a
// comparison the picture never takes the `--wav` name or a preview's in a spelling the volume
// treats as the same, whether a file is there or not: other capitals, or the other Unicode form of
// é (one character, or e and an accent). Before the fix `--png MIX.wav` beside `--wav mix.wav`
// drew there. The volume is asked, with probe files of its own. Where it treats the two as one,
// each is refused before anything renders and leaves the folder as it was; where it tells them
// apart, the picture is drawn at its own name and the previews beside it. The same name is
// refused on every volume, and a name of its own is drawn.
#[test]
fn a_comparison_keeps_its_wav_names_as_the_volume_compares_them() {
    let (temp, song, home) = first_song("listen-pair-spellings");
    let dir = song.to_str().unwrap();
    let out = temp.0.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let tx = hats_up(&song, &out);
    // A picture already at a comparison's `--wav` name.
    let shot = out.join("shot.png");
    std::fs::write(&shot, [PNG_SIGNATURE, b"mine"].concat()).unwrap();
    let (capitals, forms) = (one_name(&out, "probe", "PROBE"), one_name(&out, "caf\u{e9}", "cafe\u{301}"));
    let at = |name: &str| out.join(name).to_str().unwrap().to_owned();
    for (wav, png, one) in [
        ("mix.wav", "MIX.wav", capitals),
        ("shot.png", "SHOT.png", capitals),
        ("mix.wav", "MIX.BEFORE.WAV", capitals),
        ("mix.wav", "Mix.After.wav", capitals),
        ("caf\u{e9}.wav", "cafe\u{301}.wav", forms),
        ("mix.wav", "mix.wav", true),
        ("mix.wav", "mix.after.wav", true),
        ("mix.wav", "mix.png", false),
    ] {
        let (seen, kept) = (names(&out), held(&[&tx, &shot]));
        let o = listen(&home, &[dir, "--bars", "1", "--with", tx.to_str().unwrap(), "--wav", &at(wav), "--png", &at(png), "--json"]);
        let previews = ["before", "after"].map(|side| Path::new(&at(wav)).with_extension(format!("{side}.wav")));
        if one {
            assert!(!o.status.success() && said(&o).contains("nothing was rendered"), "--wav {wav} --png {png}: {}", said(&o));
            assert_eq!((names(&out), held(&[&tx, &shot])), (seen, kept), "--wav {wav} --png {png}");
            continue;
        }
        let v = json_of(&o);
        assert_eq!(v["png"]["path"], json!(at(png)), "--wav {wav} --png {png}");
        assert!(std::fs::read(at(png)).unwrap().starts_with(PNG_SIGNATURE), "--wav {wav} --png {png}");
        assert!(previews.iter().all(|p| p.exists()) && held(&[&tx, &shot]) == kept, "--wav {wav} --png {png}");
        for made in previews.iter().chain([&PathBuf::from(at(png))]) {
            std::fs::remove_file(made).unwrap();
        }
        assert_eq!(names(&out), seen, "--wav {wav} --png {png}: only the picture and the previews");
    }
}

// AGENT-47: a listen that fails after its outputs are reserved (here at its Tx, which isn't one)
// leaves the picture it would have redrawn as it was, and no preview or hidden file beside it. A
// file that isn't a picture is never drawn over, and a folder it can't write in is refused before
// anything renders.
#[test]
fn a_failed_listen_keeps_the_picture_it_would_redraw() {
    use std::os::unix::fs::PermissionsExt;
    let (temp, song, home) = first_song("listen-keep");
    let dir = song.to_str().unwrap();
    let out = temp.0.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let pic = out.join("pic.png");
    json_of(&listen(&home, &[dir, "--bars", "1", "--png", pic.to_str().unwrap(), "--json"]));
    let drawn = std::fs::read(&pic).unwrap();
    let (bad, notes) = (out.join("bad.json"), out.join("notes.txt"));
    std::fs::write(&bad, "{}").unwrap();
    std::fs::write(&notes, "mine").unwrap();
    let seen = names(&out);
    let t = out.join("t.wav");
    let o =
        listen(&home, &[dir, "--bars", "1", "--with", bad.to_str().unwrap(), "--wav", t.to_str().unwrap(), "--png", pic.to_str().unwrap()]);
    assert!(!o.status.success() && said(&o).contains("--with"), "{}", said(&o));
    assert_eq!((std::fs::read(&pic).unwrap(), names(&out)), (drawn.clone(), seen.clone()));
    let o = listen(&home, &[dir, "--bars", "1", "--png", notes.to_str().unwrap()]);
    assert!(!o.status.success() && said(&o).contains("isn't a PNG"), "{}", said(&o));
    assert_eq!((std::fs::read(&notes).unwrap(), names(&out)), (b"mine".to_vec(), seen.clone()));
    let ro = out.join("ro");
    std::fs::create_dir_all(&ro).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
    // Where permissions don't hold (as root), there is nothing to refuse.
    if std::fs::write(ro.join("probe"), b"").is_err() {
        let o = listen(&home, &[dir, "--bars", "1", "--wav", t.to_str().unwrap(), "--png", ro.join("x.png").to_str().unwrap()]);
        assert!(!o.status.success() && said(&o).contains("can't be written") && said(&o).contains("nothing was rendered"), "{}", said(&o));
        assert!(names(&ro).is_empty() && !t.exists(), "{:?}", names(&ro));
    }
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Write `bytes` into the file at `path` itself, as an editor saving in place does: the same file
/// (its index checked), cut to nothing first, never renamed.
fn rewrite_in_place(path: &Path, bytes: &[u8]) {
    use std::io::Write;
    use std::os::unix::fs::MetadataExt;
    let ino = std::fs::metadata(path).unwrap().ino();
    std::fs::OpenOptions::new().write(true).truncate(true).open(path).unwrap().write_all(bytes).unwrap();
    assert_eq!(std::fs::metadata(path).unwrap().ino(), ino, "the same file");
}

// AGENT-47 (the second review, reproduced twice on a Mac): a picture rewritten in place while a
// listen runs, the same file with new bytes, is kept as its writer left it, in a song's listen and
// in a comparison, which leaves neither preview; the listen fails, saying so. Each listen here
// reserves its outputs, then waits its turn (AGENT-7) while this test holds it, and the picture is
// rewritten then. Before the fix both succeeded, and the writer's bytes were lost.
#[test]
fn a_picture_edited_in_place_while_a_song_listens_is_kept() {
    let (temp, song, home) = first_song("listen-in-place");
    let dir = song.to_str().unwrap();
    let out = temp.0.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let pic = out.join("drawing.png");
    json_of(&listen(&home, &[dir, "--bars", "1", "--png", pic.to_str().unwrap(), "--json"]));
    let drawn = std::fs::read(&pic).unwrap();
    // Another PNG of the same length: only its bytes tell it from the one checked.
    let mut same_length = drawn.clone();
    *same_length.last_mut().unwrap() ^= 0xff;
    let (tx, wav) = (hats_up(&song, &out), out.join("t.wav"));
    let (at, was) = (pic.to_str().unwrap(), tree(&song));
    for (args, theirs) in [
        (vec![dir, "--bars", "1", "--png", at], b"not a picture".to_vec()),
        (vec![dir, "--bars", "1", "--with", tx.to_str().unwrap(), "--wav", wav.to_str().unwrap(), "--png", at], same_length),
    ] {
        std::fs::write(&pic, &drawn).unwrap();
        let seen = names(&out);
        let turn = hold_the_lock(&home);
        let (child, rx, _one) = spawn_listen(&home, &args, &[]);
        until_said(&rx, "waiting for another m2 listen");
        assert!(names(&out).contains(&format!(".drawing.png.{}.listen.part", child.id())), "{:?}", names(&out));
        rewrite_in_place(&pic, &theirs);
        drop(turn);
        let o = child.wait_with_output().unwrap();
        let text = the_rest(&rx).join("\n");
        assert!(!o.status.success() && text.contains("changed while m2 listen ran"), "{args:?}: {text}");
        assert_eq!((std::fs::read(&pic).unwrap(), names(&out), tree(&song)), (theirs, seen, was.clone()), "{args:?}");
    }
}

/// Send `signal` (`STOP`, `CONT`) to the process `pid`.
fn signal(signal: &str, pid: u32) {
    let o = Command::new("kill").arg(format!("-{signal}")).arg(pid.to_string()).output().unwrap();
    assert!(o.status.success(), "kill -{signal} {pid}: {}", said(&o));
}

// AGENT-47, AGENT-33: a file's listen puts its picture in place by the same steps. A picture
// rewritten in place while the file is measured is kept, and the listen fails, saying so. A file's
// listen takes no turn, so this one is stopped once its hidden file is there, checked to be stopped
// before its picture went in place, and let go once the picture is rewritten.
#[test]
fn a_picture_edited_in_place_while_a_file_is_measured_is_kept() {
    use std::os::unix::fs::MetadataExt;
    let temp = Temp::new("listen-file-in-place");
    let (home, files) = (temp.0.join("home"), temp.0.join("files"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&files).unwrap();
    // A minute of sound: long enough to measure that the test sees the hidden file in time.
    let (wav, pic) = (files.join("long.wav"), files.join("pic.png"));
    std::fs::write(&wav, sine_wav(60)).unwrap();
    let args = [wav.to_str().unwrap(), "--png", pic.to_str().unwrap()];
    json_of(&listen(&home, &[&args[..], &["--json"]].concat()));
    let (seen, ino) = (names(&files), std::fs::metadata(&pic).unwrap().ino());
    let (mut child, rx, _one) = spawn_listen(&home, &args, &[]);
    let hidden = files.join(format!(".pic.png.{}.listen.part", child.id()));
    let t = Instant::now();
    while !hidden.exists() {
        assert!(child.try_wait().unwrap().is_none() && t.elapsed() < Duration::from_secs(60), "no hidden file: {:?}", the_rest(&rx));
        std::thread::sleep(Duration::from_millis(1));
    }
    signal("STOP", child.id());
    assert!(hidden.exists() && std::fs::metadata(&pic).unwrap().ino() == ino, "it put its picture in place before it stopped");
    rewrite_in_place(&pic, b"not a picture");
    signal("CONT", child.id());
    let o = child.wait_with_output().unwrap();
    let text = the_rest(&rx).join("\n");
    assert!(!o.status.success() && text.contains("changed while m2 listen ran"), "{text}");
    assert_eq!((std::fs::read(&pic).unwrap(), names(&files)), (b"not a picture".to_vec(), seen));
}

/// A Tx that sets the hats' fader in song.ts from −6 dB to 0.
fn hats_up(song: &Path, at: &Path) -> PathBuf {
    let text = std::fs::read_to_string(song.join("song.ts")).unwrap();
    let start = text.find("db: db(-6)").unwrap() + "db: db(".len();
    let sha = m2_song::Sha::of(text.as_bytes()).prefixed();
    let tx = json!({"id": "tx-listen", "base": {"song.ts": sha}, "label": ["hats -6 dB", "hats 0 dB"],
        "ops": [{"op": "text_edit", "file": "song.ts", "edits": [{"start": start, "end": start + 2, "expected": "-6", "text": "0"}]}],
        "expect": {"confined": {"ranges": {"song.ts": [[start, start + 2]]}}}});
    let path = at.join("hats-up.json");
    std::fs::write(&path, tx.to_string()).unwrap();
    path
}

// AGENT-7: `--with` checks a Tx on a read-only session and writes nothing: it renders the song as
// it is and the candidate, and says both and the difference. The hats' fader 6 dB up is 6 dB
// louder as heard, and their own sound doesn't change. With the app open it reads the files the
// same, and the app's song and undo stay as they were.
#[test]
fn m2_listen_with_a_tx_writes_nothing() {
    let (temp, song, home) = first_song("listen-with");
    let dir = song.to_str().unwrap();
    let tx = hats_up(&song, &temp.0);
    let before = tree(&song);
    let v = json_of(&listen(&home, &[dir, "--bars", "1-4", "--with", tx.to_str().unwrap(), "--json"]));
    assert_eq!(tree(&song), before, "nothing written");
    let (was, now) = (&v["before"]["tracks"]["hats"], &v["after"]["tracks"]["hats"]);
    let up = number(&now["heard"]["lufs"], "after") - number(&was["heard"]["lufs"], "before");
    assert!((up - 6.0).abs() < 0.3, "the hats as heard: {up} dB louder");
    let said_up = number(&v["difference"]["tracks"]["hats"]["heard"]["lufs"], "the difference");
    assert!((said_up - up).abs() < 0.11, "the difference says it: {said_up} against {up}");
    let difference = &v["difference"];
    assert!(difference["tracks"]["hats"].get("own").is_none(), "their own sound is as it was: {difference:#}");
    assert!(difference["tracks"].get("bass").is_none(), "the bass is as it was: {difference:#}");
    assert!(number(&difference["mix"]["bands"]["16000"], "the mix at 16 kHz") > 3.0, "the hats lift the mix's highs: {difference:#}");
    // A Tx that doesn't apply is refused, as `m2 tx --check` refuses it, and nothing renders.
    let stale = temp.0.join("stale.json");
    std::fs::write(&stale, std::fs::read_to_string(&tx).unwrap().replace("\"-6\"", "\"-7\"")).unwrap();
    let o = listen(&home, &[dir, "--with", stale.to_str().unwrap(), "--json"]);
    assert!(!o.status.success(), "{}", said(&o));
    // With the app open: the same, and the app's undo is as it was.
    let a = App::open("first-song", |_| {});
    let tx = hats_up(&a.song, &a.temp.0);
    let (top, before) = (a.top(), tree(&a.song));
    let v = json_of(&listen(&a.home, &[a.dir(), "--bars", "1-2", "--with", tx.to_str().unwrap(), "--json"]));
    assert!(v["difference"]["tracks"]["hats"]["heard"]["lufs"].as_f64().unwrap() > 5.0, "{v:#}");
    assert_eq!((a.top(), tree(&a.song)), (top, before), "the app's song and undo unchanged");
    // AGENT-26: the app has the song open, so the musician can play the bars, and press V.
    let text = String::from_utf8_lossy(&listen(&a.home, &[a.dir(), "--bars", "1-2"]).stdout).into_owned();
    assert!(
        text.contains("point at the bars (m2 point <song> bars:1-2") && text.contains("press V"),
        "it asks the musician to listen: {text}"
    );
}

// AGENT-25: each track is compared with the mix at the same place. `before_master` is what the
// tracks' "as heard" add up to, std's mixer's sum; `mix` is the song's output, after the master. A
// master turned down 6 dB moves the mix, and nothing before it. `--tracks` measures those tracks
// alone: the mix is theirs, as the listening solo of them makes it, bit for bit.
#[test]
fn m2_listen_compares_each_track_with_the_mix_before_the_master() {
    let (temp, song, home) = first_song("listen-master");
    let dir = song.to_str().unwrap();
    let lufs = |v: &Value, what: &str| number(&v["lufs"], what);
    let all = json_of(&listen(&home, &[dir, "--bars", "1-4", "--json"]));
    for k in ["lufs", "true_peak", "crest"] {
        number(&all["before_master"][k], &format!("the mix before the master, {k}"));
    }
    assert_eq!(all["before_master"]["bands"].as_object().map(|b| b.len()), Some(10), "{all:#}");
    // The tracks as heard add up to it: it is louder than the loudest of them.
    let loudest = ["kick", "hats", "bass", "keys"].iter().map(|t| lufs(&all["tracks"][t]["heard"], t)).fold(f64::MIN, f64::max);
    assert!(lufs(&all["before_master"], "before") > loudest, "{all:#}");
    // The master 6 dB down, in a copy: the mix falls; nothing before the master moves.
    let down = temp.0.join("down");
    copy(&song, &down);
    let code = std::fs::read_to_string(down.join("song.ts")).unwrap();
    let turned = code.replace("    }),\n  ),\n);", "    }),\n    { db: db(-6) },\n  ),\n);");
    assert_ne!(turned, code, "the master's call: {code}");
    std::fs::write(down.join("song.ts"), turned).unwrap();
    let quiet = json_of(&listen(&home, &[down.to_str().unwrap(), "--bars", "1-4", "--json"]));
    assert_eq!(quiet["before_master"], all["before_master"], "the master's level changes nothing before it");
    for t in ["kick", "hats", "bass", "keys"] {
        assert_eq!(quiet["tracks"][t]["heard"], all["tracks"][t]["heard"], "{t} as heard is before the master");
    }
    let fell = lufs(&all["mix"], "the mix") - lufs(&quiet["mix"], "the mix, the master down");
    assert!((5.0..6.5).contains(&fell), "the mix falls with the master: {fell} dB");
    // In words: the mix before the master, and how much the master moves it.
    let text = String::from_utf8_lossy(&listen(&home, &[down.to_str().unwrap(), "--bars", "1-4"]).stdout).into_owned();
    let line = text.lines().find(|l| l.contains("before the master")).unwrap_or_else(|| panic!("{text}"));
    let moved = lufs(&quiet["mix"], "mix") - lufs(&quiet["before_master"], "before");
    let at = format!("{:.1} LUFS", lufs(&quiet["before_master"], "before"));
    assert!(line.contains(&at) && line.contains(&format!("{moved:+.1} dB")), "{line}");
    // --tracks: the mix of those tracks alone, as the listening solo of them makes it, bit for bit.
    std::fs::create_dir_all(song.join(".music2")).unwrap();
    std::fs::write(song.join(".music2/overlays.json"), r#"{"mute": [], "solo": ["kick", "hats"]}"#).unwrap();
    let solo = json_of(&listen(&home, &[dir, "--bars", "1-4", "--as-heard", "--json"]));
    let alone = json_of(&listen(&home, &[dir, "--bars", "1-4", "--tracks", "kick,hats", "--json"]));
    assert_eq!((&alone["mix"], &alone["before_master"]), (&solo["mix"], &solo["before_master"]), "--tracks kick,hats is those two alone");
    assert!(lufs(&alone["mix"], "alone") < lufs(&all["mix"], "all") - 1.0, "without the bass and keys: {alone:#}");
    assert_eq!(alone["tracks"]["kick"], all["tracks"]["kick"], "a track's own lines are as they were");
    // With --as-heard, the musician's solo keeps only the tracks both name.
    let kick = json_of(&listen(&home, &[dir, "--bars", "1-4", "--tracks", "kick", "--json"]));
    let both = json_of(&listen(&home, &[dir, "--bars", "1-4", "--tracks", "kick,bass", "--as-heard", "--json"]));
    assert_eq!(both["mix"], kick["mix"], "kick and bass named, kick and hats soloed: the kick alone");
    // A song whose mixer is its output (a sound bank with no master): the two are the same.
    let bank = temp.0.join("bank");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/session/tests/fixtures/bank"), &bank);
    let v = json_of(&listen(&home, &[bank.to_str().unwrap(), "--bars", "2", "--tracks", "coin", "--json"]));
    assert_eq!(v["before_master"], v["mix"], "{v:#}");
}

// AGENT-7, MON-4 (D4): `--as-heard` hears the listening mute and solo, from the open app, else
// `.music2/overlays.json`, and says so; without it, an agent's listen hears every track.
#[test]
fn m2_listen_as_heard_applies_the_listening_mutes_and_says_so() {
    let (_temp, song, home) = first_song("listen-as-heard");
    let dir = song.to_str().unwrap();
    std::fs::create_dir_all(song.join(".music2")).unwrap();
    std::fs::write(song.join(".music2/overlays.json"), r#"{"mute": ["kick"], "solo": []}"#).unwrap();
    let plain = json_of(&listen(&home, &[dir, "--bars", "1-2", "--json"]));
    assert_eq!(plain["as_heard"], json!(false));
    assert_eq!(plain["tracks"]["kick"]["heard"]["silent"], json!(false), "without --as-heard the kick sounds: {plain:#}");
    let heard = json_of(&listen(&home, &[dir, "--bars", "1-2", "--as-heard", "--json"]));
    assert_eq!(heard["as_heard"], json!(true));
    assert_eq!(heard["muted"], json!(["kick"]), "{heard:#}");
    for way in ["own", "heard"] {
        assert_eq!(heard["tracks"]["kick"][way]["silent"], json!(true), "the kick muted, {way}: {heard:#}");
        assert_eq!(heard["tracks"]["bass"][way]["silent"], json!(false), "the bass, {way}");
    }
    assert!(number(&heard["mix"]["lufs"], "as heard") < number(&plain["mix"]["lufs"], "plain"), "the mix without its kick");
    let text = String::from_utf8_lossy(&listen(&home, &[dir, "--bars", "1-2", "--as-heard"]).stdout).into_owned();
    assert!(text.contains("as you hear it") && text.contains("kick"), "{text}");
    // With the app open: its mute and solo, the hats soloed.
    let a = App::open("first-song", |_| {});
    let change = serde_json::from_value(json!({"solo": {"hats": true}})).unwrap();
    a.running.state.graph.overlay(a.session, change).unwrap();
    let v = json_of(&listen(&a.home, &[a.dir(), "--bars", "1-2", "--as-heard", "--json"]));
    assert_eq!((&v["as_heard"], &v["soloed"]), (&json!(true), &json!(["hats"])), "{v:#}");
    assert_eq!((&v["tracks"]["hats"]["heard"]["silent"], &v["tracks"]["keys"]["heard"]["silent"]), (&json!(false), &json!(true)));
}

/// A PNG's chunks, checked: each one's type and data, its CRC right.
fn chunks(png: &[u8]) -> Vec<(String, Vec<u8>)> {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "a PNG's signature");
    let crc = |bytes: &[u8]| {
        let mut c = 0xffff_ffffu32;
        for &b in bytes {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    };
    let (mut at, mut out) = (8, vec![]);
    while at < png.len() {
        let n = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
        let body = &png[at + 4..at + 8 + n];
        let want = u32::from_be_bytes(png[at + 8 + n..at + 12 + n].try_into().unwrap());
        assert_eq!(crc(body), want, "the CRC of {}", String::from_utf8_lossy(&body[..4]));
        out.push((String::from_utf8_lossy(&body[..4]).into_owned(), body[4..].to_vec()));
        at += 12 + n;
    }
    out
}

/// The rows of pixels of an 8-bit RGB PNG, as a decoder reads them.
fn pixels(png: &[u8]) -> (usize, usize, Vec<Vec<[u8; 3]>>) {
    let c = chunks(png);
    let ihdr = &c[0].1;
    let (w, h) = (u32::from_be_bytes(ihdr[0..4].try_into().unwrap()) as usize, u32::from_be_bytes(ihdr[4..8].try_into().unwrap()) as usize);
    assert_eq!(&ihdr[8..], &[8, 2, 0, 0, 0], "8-bit RGB");
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    let mut raw = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut raw).unwrap();
    assert_eq!(raw.len(), h * 3 * w);
    let rows = raw.chunks(3 * w).map(|r| r.chunks(3).map(|p| [p[0], p[1], p[2]]).collect()).collect();
    (w, h, rows)
}

// AGENT-7: `--png` draws the bands over time: third-octave rows, 50 ms columns, one block for the
// mix and one for each track `--tracks` names. The kick's block is bright low down and dark high
// up; the hats' the other way round.
#[test]
fn m2_listen_png_writes_a_band_picture() {
    let (temp, song, home) = first_song("listen-png");
    let out = temp.0.join("bands.png");
    let v = json_of(&listen(
        &home,
        &[song.to_str().unwrap(), "--bars", "1-4", "--tracks", "kick,hats", "--png", out.to_str().unwrap(), "--json"],
    ));
    let png = &v["png"];
    assert_eq!((&png["path"], &png["blocks"]), (&json!(out.to_str().unwrap()), &json!(["mix", "kick", "hats"])), "{v:#}");
    let columns = number(&png["columns"], "columns") as usize;
    assert_eq!(columns, (4.0 * 4.0 * 60.0 / 124.0 / 0.05) as usize, "50 ms columns");
    let (w, h, rows) = pixels(&std::fs::read(&out).unwrap());
    let (row, gap) = (number(&png["row_px"], "row_px") as usize, number(&png["gap_px"], "gap_px") as usize);
    assert_eq!(h, 3 * 31 * row + 2 * gap, "three blocks of 31 rows");
    assert_eq!(w % columns, 0, "whole pixels a column: {w} for {columns}");
    let bright = |block: usize, band: usize| {
        // Band 0 is the lowest, drawn at the block's bottom.
        let top = block * (31 * row + gap) + (30 - band) * row;
        rows[top..top + row].iter().flatten().map(|p| p.iter().map(|&c| c as u32).sum::<u32>()).sum::<u32>()
    };
    let (low, high) = (3, 27); // 31.5 Hz and 10 kHz
    assert!(bright(1, low) > 2 * bright(1, high), "the kick: low {} against high {}", bright(1, low), bright(1, high));
    // AGENT-25: what the picture shows is said, in its JSON and in words: the blocks top to bottom,
    // the rows' bands from the bottom up, the columns' time, and what each colour's level is.
    assert_eq!(
        (&png["levels_dbfs"], &png["colours"]),
        (&json!([-80, -10]), &json!(["black", "violet", "magenta", "orange", "pale yellow"])),
        "{v:#}"
    );
    let o = listen(&home, &[song.to_str().unwrap(), "--bars", "1-4", "--tracks", "kick,hats", "--png", out.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    for words in [
        "blocks top to bottom: mix, kick, hats",
        "31 rows, a third of an octave each, 20 Hz at the bottom to 20 kHz at the top",
        "a column for each 50 ms, left to right",
        "black at -80 dBFS or quieter, through violet, magenta and orange, to pale yellow at -10 dBFS or louder",
    ] {
        assert!(text.contains(words), "{words}: {text}");
    }
    assert!(bright(2, high) > 2 * bright(2, low), "the hats: high {} against low {}", bright(2, high), bright(2, low));
}

/// `m2 listen` running in `home`, its standard error read line by line, and this test's turn to
/// listen ([`one_listen`]): kept until the listen ends.
fn spawn_listen(home: &Path, args: &[&str], env: &[(&str, &str)]) -> (Child, std::sync::mpsc::Receiver<String>, MutexGuard<'static, ()>) {
    let one = one_listen();
    let mut c = Command::new(env!("CARGO_BIN_EXE_m2"));
    c.arg("listen")
        .args(args)
        .env("HOME", home)
        .env("M2_AUDIO", "none")
        .env("M2_MIDI", "none")
        .env("M2_REGISTRY", "none")
        .env_remove("M2_AS");
    for (k, v) in env {
        c.env(k, v);
    }
    let mut child = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let err = child.stderr.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(err).lines().map_while(Result::ok) {
            let _ = tx.send(line);
        }
    });
    (child, rx, one)
}

/// `~/.music2/listen.lock` in `home`, held by this process.
fn hold_the_lock(home: &Path) -> std::fs::File {
    std::fs::create_dir_all(home.join(".music2")).unwrap();
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(home.join(".music2/listen.lock")).unwrap();
    f.lock().unwrap();
    f
}

/// Lines from `rx` until one says `what`, or 30 s pass.
fn until_said(rx: &std::sync::mpsc::Receiver<String>, what: &str) -> Vec<String> {
    let (t, mut got) = (Instant::now(), vec![]);
    while t.elapsed() < Duration::from_secs(30) {
        if let Ok(l) = rx.recv_timeout(Duration::from_millis(100)) {
            let done = l.contains(what);
            got.push(l);
            if done {
                return got;
            }
        }
    }
    panic!("nothing said `{what}`: {got:?}");
}

// AGENT-7: one at a time on a machine. A second `m2 listen` waits on `~/.music2/listen.lock`,
// says so, and goes on when the first is done.
#[test]
fn a_second_listen_waits_for_the_first() {
    let (_temp, song, home) = first_song("listen-waits");
    let held = hold_the_lock(&home);
    let (mut child, rx, _one) = spawn_listen(&home, &[song.to_str().unwrap(), "--bars", "1-1", "--json"], &[]);
    until_said(&rx, "waiting for another m2 listen");
    std::thread::sleep(Duration::from_millis(800));
    assert!(child.try_wait().unwrap().is_none(), "it waits while the other listens");
    drop(held);
    let o = child.wait_with_output().unwrap();
    assert!(o.status.success(), "it went on: {}", said(&o));
    json_of(&o);
}

// AGENT-7: its threads and its plugin host process run at background priority. While it waits for
// the lock every thread of `m2 listen` has a nice of 10 or more (Linux); and what it says, read from
// the OS once it rendered a song whose plugin plays in the host process, is background for both.
#[cfg(debug_assertions)]
#[test]
fn m2_listen_runs_at_background_priority() {
    // first-song with the probe plugin on a track of its own, in the mixer.
    let (_temp, song, home) = first_song("listen-priority");
    let put = |rel: &str, bytes: &[u8]| {
        let p = song.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    };
    put(
        "tracks/p.ts",
        b"import { plugin, track } from '@m2/core';\nimport { osc } from 'std/dsp';\n\
          export default track('p', () => plugin('clap:m2.probe', { in: osc.sine(440), key: 'lead' }));\n",
    );
    let code = std::fs::read_to_string(song.join("song.ts")).unwrap();
    let code = code.replace("import kick from \"./tracks/kick\";", "import kick from \"./tracks/kick\";\nimport p from \"./tracks/p\";");
    put("song.ts", code.replace("kick: kick.out,", "kick: kick.out,\n      p: p.out,").as_bytes());
    put("data/p/lead.state.json", br#"{"plugin": "clap:m2.probe", "plugin_version": "1.0.0"}"#);
    put("data/p/lead.state", &m2_plugins::probe::state("", 1.0));
    let held = hold_the_lock(&home);
    let (child, rx, _one) = spawn_listen(&home, &[song.to_str().unwrap(), "--bars", "1-1", "--json"], &[("M2_PROBE", "1")]);
    until_said(&rx, "waiting for another m2 listen");
    #[cfg(target_os = "linux")]
    {
        // Each thread's nice (field 19 of its stat) and scheduling policy (field 41): SCHED_IDLE, 5,
        // the class that runs only when nothing else wants the core (the review of ag-listen, F6).
        let tasks = format!("/proc/{}/task", child.id());
        let field = |s: &str, n: usize| -> i64 { s[s.rfind(')').unwrap() + 2..].split(' ').nth(n - 3).unwrap().parse().unwrap() };
        let threads: Vec<(i64, i64)> = std::fs::read_dir(&tasks)
            .unwrap()
            .flatten()
            .filter_map(|t| std::fs::read_to_string(t.path().join("stat")).ok())
            .map(|s| (field(&s, 19), field(&s, 41)))
            .collect();
        assert!(!threads.is_empty() && threads.iter().all(|&(nice, _)| nice >= 10), "every thread's nice: {threads:?}");
        assert!(threads.iter().all(|&(_, policy)| policy == 5), "every thread's policy is SCHED_IDLE: {threads:?}");
    }
    drop(held);
    let o = child.wait_with_output().unwrap();
    // Its standard error went to `rx`: what it said, should it fail.
    assert!(o.status.success(), "m2 listen: {:?}", the_rest(&rx));
    let v = json_of(&o);
    assert_eq!(v["priority"], json!({"threads": "background", "plugin_host": "background"}), "{v:#}");
}

/// A song in a temp folder: first-song's manifest and tempo, its hats and their clips (8 bars of
/// them), and `files` over them; and a home of its own.
fn song_of(name: &str, files: &[(&str, &str)]) -> (Temp, PathBuf, PathBuf) {
    let temp = Temp::new(name);
    let song = temp.0.join("song");
    let first = example("first-song");
    for rel in ["music2.toml", "data/arrangement.json", "data/hats/hits.json", "tracks/hats.ts"] {
        std::fs::create_dir_all(song.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(first.join(rel), song.join(rel)).unwrap();
    }
    for (rel, text) in files {
        std::fs::create_dir_all(song.join(rel).parent().unwrap()).unwrap();
        std::fs::write(song.join(rel), text).unwrap();
    }
    let home = temp.0.join("home");
    std::fs::create_dir_all(&home).unwrap();
    (temp, song, home)
}

/// A track of std's sine at `hz`, its peaks at `db` dBFS.
fn sine_track(key: &str, hz: f64, db: f64) -> String {
    format!(
        "import {{ db, track }} from \"@m2/core\";\nimport {{ gain, osc }} from \"std/dsp\";\n\nexport default track(\"{key}\", {{ name: \
         \"{key}\" }}, () => gain(osc.sine({hz}), db({db})));\n"
    )
}

/// A Tx that replaces `was` in `file` of the song at `song` with `now`, written beside it as `name`.
fn tx_text(song: &Path, at: &Path, name: &str, file: &str, was: &str, now: &str) -> PathBuf {
    let text = std::fs::read_to_string(song.join(file)).unwrap();
    let start = text.find(was).unwrap_or_else(|| panic!("{was} in {file}"));
    let sha = m2_song::Sha::of(text.as_bytes()).prefixed();
    let tx = json!({"id": format!("tx-{name}"), "base": {file: sha}, "label": [was, now],
        "ops": [{"op": "text_edit", "file": file, "edits": [{"start": start, "end": start + was.len(), "expected": was, "text": now}]}],
        "expect": {"confined": {"ranges": {file: "whole"}}}});
    let path = at.join(format!("{name}.json"));
    std::fs::write(&path, tx.to_string()).unwrap();
    path
}

/// The masking pairs in `v`'s `masking`, each as (band, its two tracks sorted, share).
fn pairs(v: &Value) -> Vec<(f64, Vec<String>, f64)> {
    v.as_array()
        .unwrap_or_else(|| panic!("masking: {v}"))
        .iter()
        .map(|m| {
            let mut t: Vec<String> = m["tracks"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
            t.sort();
            (number(&m["hz"], "hz"), t, number(&m["share"], "share"))
        })
        .collect()
}

// The review of ag-listen, F1: a range that starts while a sound is loud reads it as it is. A
// sustained tone with its peaks at -1 dBFS reads the same true peak from bar 2 on, where it starts
// on a peak, as over the whole song: no inter-sample over that the song hasn't got.
#[test]
fn a_range_that_starts_on_a_loud_sound_reads_its_true_peak() {
    let song_ts = "import { song, db } from \"@m2/core\";\nimport { master, mixer } from \"std/mix\";\nimport hats from \"./tracks/hats\";\n\
                   import kick from \"./tracks/kick\";\n\nexport default song(() => master(mixer({ kick: kick.out, hats: { in: hats.out, db: \
                   db(-90) } })));\n";
    let kick = sine_track("kick", 54.896, -1.0);
    let (_temp, song, home) = song_of("listen-cold", &[("song.ts", song_ts), ("tracks/kick.ts", &kick)]);
    let dir = song.to_str().unwrap();
    let whole = json_of(&listen(&home, &[dir, "--json"]));
    let want = number(&whole["mix"]["true_peak"], "the whole song's true peak");
    assert!(want <= -0.95, "the whole song: {want}");
    for bars in ["2-8", "2-2"] {
        let v = json_of(&listen(&home, &[dir, "--bars", bars, "--json"]));
        for (what, tp) in [
            ("the mix", &v["mix"]["true_peak"]),
            ("the kick", &v["tracks"]["kick"]["own"]["true_peak"]),
            ("as heard", &v["tracks"]["kick"]["heard"]["true_peak"]),
        ] {
            let tp = number(tp, what);
            assert!((tp - want).abs() <= 0.05, "--bars {bars}, {what}: {tp} dBTP against the whole song's {want}");
        }
    }
}

/// first-song with `.music2/overlays.json` saying `overlays`.
fn first_song_with(name: &str, overlays: &str) -> (Temp, PathBuf, PathBuf) {
    let (temp, song, home) = first_song(name);
    std::fs::create_dir_all(song.join(".music2")).unwrap();
    std::fs::write(song.join(".music2/overlays.json"), overlays).unwrap();
    (temp, song, home)
}

// The review of ag-listen, F2 and F9: --as-heard mutes tracks by key, in the song as it is and in
// the change: a Tx that takes the kick out of the mixer shifts which tracks come where, and the
// muted keys stay muted after it. The difference says the kick no longer reaches the mix.
#[test]
fn as_heard_mutes_by_key_in_the_change_too() {
    let (temp, song, home) = first_song_with("listen-shift", r#"{"mute": ["keys"], "solo": []}"#);
    let dir = song.to_str().unwrap();
    let tx = tx_text(&song, &temp.0, "drop-kick", "song.ts", "      kick: kick.out,\n", "");
    let v = json_of(&listen(&home, &[dir, "--bars", "1-4", "--as-heard", "--with", tx.to_str().unwrap(), "--json"]));
    for side in ["before", "after"] {
        for way in ["own", "heard"] {
            assert_eq!(v[side]["tracks"]["keys"][way]["silent"], json!(true), "{side}, the keys muted, {way}: {v:#}");
            assert_eq!(v[side]["tracks"]["hats"][way]["silent"], json!(false), "{side}, the hats, {way}");
        }
    }
    let kick = &v["difference"]["tracks"]["kick"]["heard"];
    assert!(kick["was"].is_object() && kick["now"].is_null(), "the kick no longer reaches the mix: {:#}", v["difference"]);
}

// The review of ag-listen, F9: a track that goes silent shows in the difference, in JSON and words.
#[test]
fn the_difference_says_a_track_went_silent() {
    let (temp, song, home) = first_song("listen-silent");
    let dir = song.to_str().unwrap();
    let tx = tx_text(&song, &temp.0, "hats-off", "song.ts", "db: db(-6), pan: 0.3", "db: db(-96), pan: 0.3");
    let v = json_of(&listen(&home, &[dir, "--bars", "1-4", "--with", tx.to_str().unwrap(), "--json"]));
    let hats = &v["difference"]["tracks"]["hats"]["heard"];
    assert_eq!(hats["silent"], json!({"was": false, "now": true}), "{:#}", v["difference"]);
    assert!(hats["lufs"]["was"].is_number() && hats["lufs"]["now"].is_null(), "{:#}", v["difference"]);
    let o = listen(&home, &[dir, "--bars", "1-4", "--with", tx.to_str().unwrap()]);
    assert!(said(&o).contains("hats as heard now silent"), "{}", said(&o));
}

// The review of ag-listen, F8: --with a change of tempo listens to the same bars before and after,
// each at its own tempo, and says so.
#[test]
fn a_change_of_tempo_compares_the_same_bars() {
    let (temp, song, home) = first_song("listen-tempo");
    let dir = song.to_str().unwrap();
    let tx = tx_text(&song, &temp.0, "half-time", "data/arrangement.json", "\"bpm\": 124", "\"bpm\": 62");
    let v = json_of(&listen(&home, &[dir, "--bars", "7-8", "--with", tx.to_str().unwrap(), "--json"]));
    let bar = 4.0 * 60.0 / 124.0;
    let seconds = |side: &str| (number(&v[side]["seconds"][0], side), number(&v[side]["seconds"][1], side));
    let (b, a) = (seconds("before"), seconds("after"));
    assert!((b.0 - 6.0 * bar).abs() < 1e-3 && (b.1 - 8.0 * bar).abs() < 1e-3, "before: {b:?}");
    assert!((a.0 - 12.0 * bar).abs() < 1e-3 && (a.1 - 16.0 * bar).abs() < 1e-3, "after, bars 7-8 at 62 bpm: {a:?}");
    let o = listen(&home, &[dir, "--bars", "7-8", "--with", tx.to_str().unwrap()]);
    assert!(said(&o).contains("tempo or meter"), "it says the bars moved: {}", said(&o));
}

/// A song with a group bus: the kick and the hats go to `drums`, whose fader is at `drums_db`, and
/// the bass to the master; the kick a 60 Hz sine and the bass a 64 Hz one, each at -6 dBFS.
fn grouped(name: &str, drums_db: &str) -> (Temp, PathBuf, PathBuf) {
    let song_ts = format!(
        "import {{ song, db }} from \"@m2/core\";\nimport {{ master, mixer }} from \"std/mix\";\nimport bass from \"./tracks/bass\";\n\
         import drums from \"./tracks/drums\";\nimport hats from \"./tracks/hats\";\nimport kick from \"./tracks/kick\";\n\n\
         export default song(() =>\n  master(\n    mixer({{\n      kick: {{ in: kick.out, to: \"drums\" }},\n      hats: {{ in: hats.out, \
         db: db(-6), to: \"drums\" }},\n      bass: bass.out,\n      drums: {{ in: drums.out, db: db({drums_db}) }},\n    }}),\n  ),\n);\n"
    );
    let drums = "import { bus } from \"@m2/core\";\n\nexport default bus(\"drums\", { name: \"Drums\" }, ({ input }) => input);\n";
    song_of(
        name,
        &[
            ("song.ts", &song_ts),
            ("tracks/drums.ts", drums),
            ("tracks/kick.ts", &sine_track("kick", 60.0, -6.0)),
            ("tracks/bass.ts", &sine_track("bass", 64.0, -6.0)),
        ],
    )
}

// The review of ag-listen, F5: a track that goes to a group bus reaches the mix inside it: the bus
// is measured as a strip of its own, and masking is among what the master sums. With the drums
// group 30 dB down, its kick masks the bass nowhere; with it at 0 dB, the drums and the bass mask
// each other at 63 Hz all the time.
#[test]
fn a_group_bus_is_measured_as_it_reaches_the_mix() {
    let (temp, song, home) = grouped("listen-bus", "-30");
    let dir = song.to_str().unwrap();
    let v = json_of(&listen(&home, &[dir, "--json"]));
    let drums = &v["tracks"]["drums"];
    assert_eq!(drums["channel"], json!("drums"), "{v:#}");
    number(&drums["heard"]["lufs"], "the drums as they reach the mix");
    number(&drums["own"]["lufs"], "the drums' own sound");
    let kick = &v["tracks"]["kick"];
    assert_eq!(kick["to"], json!("drums"), "{v:#}");
    assert!(kick["why"].as_str().is_some_and(|w| w.contains("drums")), "{kick:#}");
    let low: Vec<_> = pairs(&v["masking"]).into_iter().filter(|p| p.0 == 63.0).collect();
    assert_eq!(low, vec![], "the drums 30 dB down mask nothing at 63 Hz: {:#}", v["masking"]);
    let tx = tx_text(&song, &temp.0, "drums-up", "song.ts", "db: db(-30)", "db: db(0)");
    let v = json_of(&listen(&home, &[dir, "--with", tx.to_str().unwrap(), "--json"]));
    let low: Vec<_> = pairs(&v["after"]["masking"]).into_iter().filter(|p| p.0 == 63.0).collect();
    assert!(
        low.len() == 1 && low[0].1 == ["bass", "drums"] && low[0].2 > 0.9,
        "the drums at 0 dB and the bass, at 63 Hz: {:#}",
        v["after"]["masking"]
    );
}

// The review of ag-listen, F4: two tracks that take turns, a bar each, never sound at once, so
// they mask each other hardly at all: only where one's release meets the other's start.
#[test]
fn tracks_that_take_turns_hardly_mask_each_other() {
    let track = |key: &str| {
        format!(
            "import {{ track }} from \"@m2/core\";\nimport {{ bass }} from \"@m2/synths\";\n\nexport default track(\"{key}\", {{ name: \
             \"{key}\" }}, ({{ lane }}) => bass(lane.notes(\"notes\")));\n"
        )
    };
    let notes = |first: f64| {
        let n: Vec<Value> = (0..4).map(|i| json!({"pitch": "A1", "start": first + 8.0 * i as f64, "length": 3, "velocity": 0.8})).collect();
        json!({"clips": [{"id": "c", "start": 0, "length": 32, "notes": n}]}).to_string()
    };
    let song_ts = "import { song } from \"@m2/core\";\nimport { master, mixer } from \"std/mix\";\nimport a from \"./tracks/a\";\n\
                   import b from \"./tracks/b\";\n\nexport default song(() => master(mixer({ a: a.out, b: b.out })));\n";
    let (_temp, song, home) = song_of(
        "listen-turns",
        &[
            ("song.ts", song_ts),
            ("tracks/a.ts", &track("a")),
            ("tracks/b.ts", &track("b")),
            ("data/a/notes.json", &notes(0.0)),
            ("data/b/notes.json", &notes(4.0)),
        ],
    );
    let v = json_of(&listen(&home, &[song.to_str().unwrap(), "--json"]));
    for (hz, tracks, share) in pairs(&v["masking"]) {
        assert!(share < 0.05, "{hz} Hz {tracks:?}: {share} of the range: {:#}", v["masking"]);
    }
}

// The review of ag-listen, F11: a track named twice is measured once, and never masks itself.
#[test]
fn a_track_named_twice_is_measured_once() {
    let (_temp, song, home) = first_song("listen-twice");
    let v = json_of(&listen(&home, &[song.to_str().unwrap(), "--bars", "1-2", "--tracks", "kick,kick", "--json"]));
    assert_eq!(v["tracks"].as_object().unwrap().keys().collect::<Vec<_>>(), ["kick"]);
    assert_eq!(v["masking"], json!([]), "{v:#}");
}

// The review of ag-listen, F12: a flag `m2 listen` doesn't know is refused, and so is a flag where
// a value should be; a picture is never written into the song, and one that can't be written is
// refused before anything is rendered.
#[test]
fn m2_listen_refuses_what_it_doesnt_know() {
    let (temp, song, home) = first_song("listen-flags");
    let dir = song.to_str().unwrap();
    for (args, word) in
        [(vec!["--bras", "1-2"], "--bras"), (vec!["--track", "kick"], "--track"), (vec!["--bars", "2", "--png", "--json"], "--png")]
    {
        let o = Command::new(env!("CARGO_BIN_EXE_m2"))
            .arg("listen")
            .arg(dir)
            .args(&args)
            .current_dir(&temp.0)
            .env("HOME", &home)
            .env("M2_AUDIO", "none")
            .env("M2_MIDI", "none")
            .env("M2_REGISTRY", "none")
            .output()
            .unwrap();
        assert!(!o.status.success() && said(&o).contains(word), "{args:?}: {}", said(&o));
    }
    assert!(!temp.0.join("--json").exists(), "no picture named --json");
    let before = tree(&song);
    let inside = song.join("bands.png");
    let o = listen(&home, &[dir, "--bars", "1", "--png", inside.to_str().unwrap()]);
    assert!(!o.status.success() && said(&o).contains("song"), "{}", said(&o));
    assert_eq!(tree(&song), before, "nothing written into the song");
    let o = listen(&home, &[dir, "--png", "/no-such-folder/bands.png"]);
    assert!(!o.status.success() && said(&o).contains("nothing was rendered"), "{}", said(&o));
}

// The review of ag-listen, F13: a song with no clips has no bars to listen to, and says so once,
// the same with --bars as without.
#[test]
fn a_song_with_no_clips_says_so_once() {
    let song_ts = "import { song } from \"@m2/core\";\nimport { master, mixer } from \"std/mix\";\nimport kick from \"./tracks/kick\";\n\n\
                   export default song(() => master(mixer({ kick: kick.out })));\n";
    let (_temp, song, home) = song_of("listen-drone", &[("song.ts", song_ts), ("tracks/kick.ts", &sine_track("kick", 55.0, -6.0))]);
    std::fs::remove_dir_all(song.join("data/hats")).unwrap();
    std::fs::remove_file(song.join("tracks/hats.ts")).unwrap();
    let dir = song.to_str().unwrap();
    let error = |o: &std::process::Output| {
        assert!(!o.status.success(), "{}", said(o));
        String::from_utf8_lossy(&o.stderr).lines().find(|l| l.starts_with("error")).unwrap_or_default().to_string()
    };
    let (plain, bars) = (error(&listen(&home, &[dir])), error(&listen(&home, &[dir, "--bars", "1-4"])));
    assert_eq!(plain, bars, "one message");
    assert!(plain.contains("no clips") && !plain.contains("--bars"), "{plain}");
}

/// A song whose lock a session of this process holds, as the app holds it, with a `session.json`
/// naming a server that takes each request and never answers: an app that is busy for good.
fn held_by_a_silent_app(name: &str) -> (Temp, PathBuf, PathBuf, m2_session::Session) {
    let (temp, song, home) = first_song(name);
    let writer = m2_session::Session::open(&song, app::packages()).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut kept = vec![];
        for s in listener.incoming() {
            kept.push(s);
        }
    });
    app::publish(&home, &url, "tools", std::process::id());
    (temp, song, home, writer)
}

/// `m2 listen args…` in `home`, ended if it takes longer than `limit`: its output, or what it said
/// before it was ended.
fn listen_within(home: &Path, args: &[&str], limit: Duration) -> Result<std::process::Output, Vec<String>> {
    let (mut child, err, _one) = spawn_listen(home, args, &[]);
    let t = Instant::now();
    while t.elapsed() < limit {
        if child.try_wait().unwrap().is_some() {
            return Ok(child.wait_with_output().unwrap());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(the_rest(&err))
}

/// What `rx` still has to say: its lines until it ends, or until 5 s pass with nothing new (a
/// plugin host it started may hold its standard error a moment longer).
fn the_rest(rx: &std::sync::mpsc::Receiver<String>) -> Vec<String> {
    let mut got = vec![];
    while let Ok(l) = rx.recv_timeout(Duration::from_secs(5)) {
        got.push(l);
    }
    got
}

// The review of ag-listen, F15: with the app open, `m2 listen` asks it only for what the range or
// --as-heard need, and gives up on an app that doesn't answer: with bars named it doesn't ask; with
// --as-heard it reads the files' mute and solo, and says the app didn't answer.
#[test]
fn a_busy_app_never_holds_up_a_listen() {
    let (_temp, song, home, _writer) = held_by_a_silent_app("listen-silent-app");
    let dir = song.to_str().unwrap();
    let limit = Duration::from_secs(60);
    let o = listen_within(&home, &[dir, "--bars", "1-1", "--json"], limit)
        .unwrap_or_else(|said| panic!("it didn't wait for the app: {said:?}"));
    let v = json_of(&o);
    assert!(v["app"].is_null(), "it didn't ask: {v:#}");
    let o = listen_within(&home, &[dir, "--bars", "1-1", "--as-heard", "--json"], limit)
        .unwrap_or_else(|said| panic!("it gave up on the app: {said:?}"));
    let v = json_of(&o);
    assert!(v["app"].as_str().is_some_and(|s| s.contains("didn't answer")), "{v:#}");
    assert_eq!(v["as_heard"], json!(true));
}

/// A mono 16-bit WAV at 48 kHz: `seconds` of a 1 kHz sine 0.1 high (-20 dBFS).
fn sine_wav(seconds: u32) -> Vec<u8> {
    let n = seconds * 48_000;
    let mut b = vec![];
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + 2 * n).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    // PCM, mono, 48 kHz, 96,000 bytes a second, 2 bytes a frame, 16 bits.
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&48_000u32.to_le_bytes());
    b.extend_from_slice(&96_000u32.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(2 * n).to_le_bytes());
    for i in 0..n {
        let x = 0.1 * (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / 48_000.0).sin();
        b.extend_from_slice(&((x * 32768.0).round() as i16).to_le_bytes());
    }
    b
}

// AGENT-33 (track dogfood-5): a WAV or FLAC file is measured whole, with a song's mix's meters: a
// 1 kHz sine 0.1 high reads -20 LUFS, a peak of -20 dBFS and a crest of 3 dB, its band at 1 kHz the
// loudest, a mono file read on both sides; a FLAC measures as the WAV of its samples; a song's flags
// and a file that is neither are refused in words.
#[test]
fn m2_listen_measures_a_wav_or_flac_file() {
    let temp = Temp::new("listen-file");
    let home = temp.0.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let wav = temp.0.join("tone.wav");
    std::fs::write(&wav, sine_wav(4)).unwrap();
    let file = wav.to_str().unwrap();

    let v = json_of(&listen(&home, &[file, "--json"]));
    assert_eq!((&v["kind"], &v["seconds"], &v["rate"], &v["channels"]), (&json!("WAV"), &json!(4.0), &json!(48000), &json!(1)), "{v:#}");
    let m = &v["measures"];
    assert!((number(&m["lufs"], "lufs") + 20.0).abs() < 0.2, "{m:#}");
    assert!((number(&m["peak"], "peak") + 20.0).abs() < 0.11, "{m:#}");
    assert!((number(&m["crest"], "crest") - 3.0).abs() < 0.11, "{m:#}");
    assert_eq!((&m["silent"], &m["clipped"], &m["stereo"]["correlation"]), (&json!(false), &json!(0), &json!(1.0)), "{m:#}");
    let bands = m["bands"].as_object().unwrap();
    let loudest = bands.iter().max_by(|a, b| a.1.as_f64().unwrap_or(-999.0).total_cmp(&b.1.as_f64().unwrap_or(-999.0))).unwrap().0;
    assert_eq!(loudest, "1000", "{m:#}");

    let o = listen(&home, &[file]);
    let words = said(&o);
    assert!(o.status.success(), "{words}");
    assert!(words.contains("tone.wav: a WAV file, 4 s, 48000 Hz, mono"), "{words}");
    assert!(words.contains("-20.0 LUFS") || words.contains("-19.9 LUFS") || words.contains("-20.1 LUFS"), "{words}");
    assert!(words.contains("These are measures, not listening."), "{words}");

    // A FLAC and the WAV of its samples measure the same.
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures/flac");
    let of = |name: &str| json_of(&listen(&home, &[fixtures.join(name).to_str().unwrap(), "--json"]));
    let (flac, its_wav) = (of("16bit-stereo.flac"), of("16bit-stereo.wav"));
    assert_eq!(flac["kind"], json!("FLAC"), "{flac:#}");
    assert_eq!((&flac["measures"], &flac["seconds"], &flac["channels"]), (&its_wav["measures"], &its_wav["seconds"], &its_wav["channels"]));

    // A song's flags, and a file that is neither, are refused in words.
    let o = listen(&home, &[file, "--bars", "1-2"]);
    assert!(!o.status.success() && said(&o).contains("--bars is for a song: a file is measured whole."), "{}", said(&o));
    let o = listen(&home, &["--strict", file]);
    assert!(!o.status.success() && said(&o).contains("--strict is for a song"), "{}", said(&o));
    let mp3 = temp.0.join("roar.mp3");
    std::fs::write(&mp3, b"ID3\x04\x00\x00\x00\x00\x00\x00\xff\xfb\x54\xc4").unwrap();
    let o = listen(&home, &[mp3.to_str().unwrap()]);
    assert!(
        !o.status.success()
            && said(&o).contains(
                "m2 listen measures a song's folder, or a WAV or FLAC file: roar.mp3 is neither (music2 has no MP3 decoder). Measure the WAV or FLAC it was made from."
            ),
        "{}",
        said(&o)
    );
}

/// What `m2 listen` said of a fixed small song and a file, and the SHA-256 of each WAV it wrote.
const KEPT: &str = include_str!("listen-kept.txt");

/// A song of two sounds of its own, a held bass and a short high tone on each of the hats' notes, so
/// a change to std's or a pack's instruments doesn't change what is kept of it.
fn kept_song(name: &str) -> (Temp, PathBuf, PathBuf) {
    let song_ts = "import { song, db } from \"@m2/core\";\nimport { mixer } from \"std/mix\";\nimport bass from \"./tracks/bass\";\n\
                   import hats from \"./tracks/hats\";\n\nexport default song(() => mixer({ bass: bass.out, hats: { in: hats.out, db: \
                   db(-6) } }));\n";
    let hats = "import { track } from \"@m2/core\";\nimport { adsr, mono, osc, vca } from \"std/dsp\";\n\n\
                export default track(\"hats\", { name: \"Hats\" }, ({ lane }) =>\n  \
                mono(lane.notes(\"hits\"), (n) => vca(osc.sine(6000), adsr(n.gate, { attack: 0.002, release: 0.02 }))),\n);\n";
    song_of(name, &[("song.ts", song_ts), ("tracks/bass.ts", &sine_track("bass", 110.0, -14.0)), ("tracks/hats.ts", hats)])
}

// AGENT-7, AGENT-33, AGENT-46: every word and number `m2 listen` prints, with and without `--json`,
// and every byte it writes, for a fixed small song and a file, in each form: bars, the whole song, a
// change of level, a change of tempo, `--wav`, a file. Moving its code changes none of them. Where a
// change means to, the test says where it wrote what it got, to put in `listen-kept.txt`'s place.
#[test]
fn what_m2_listen_prints_and_writes_is_kept() {
    let (temp, song, home) = kept_song("listen-kept");
    let at = |name: &str| temp.0.join(name).to_str().unwrap().to_owned();
    let dir = song.to_str().unwrap();
    let louder = tx_text(&song, &temp.0, "louder", "song.ts", "db(-6)", "db(0)");
    let slower = tx_text(&song, &temp.0, "slower", "data/arrangement.json", "\"bpm\": 124", "\"bpm\": 62");
    let (louder, slower, tone) = (louder.to_str().unwrap(), slower.to_str().unwrap(), at("tone.wav"));
    std::fs::write(&tone, sine_wav(4)).unwrap();
    let (one, two, pair, slow) = (at("one.wav"), at("two.wav"), at("pair.wav"), at("slow.wav"));
    let runs: &[&[&str]] = &[
        &[dir],
        &[dir, "--bars", "3-4"],
        &[dir, "--bars", "3-4", "--json"],
        &[dir, "--bars", "5", "--wav", &one],
        &[dir, "--bars", "5", "--wav", &two, "--json"],
        &[dir, "--bars", "3-4", "--with", louder, "--wav", &pair],
        &[dir, "--bars", "3-4", "--with", louder, "--json"],
        &[dir, "--bars", "4", "--with", slower, "--wav", &slow],
        &[dir, "--bars", "4", "--with", slower, "--json"],
        &[&tone],
        &[&tone, "--json"],
    ];
    let mut got = String::new();
    for args in runs {
        let there = names(&temp.0);
        let o = listen(&home, args);
        assert!(o.status.success(), "{args:?}: {}", said(&o));
        got.push_str(&format!("$ m2 listen {}\n{}", args.join(" "), said(&o)));
        for new in names(&temp.0).into_iter().filter(|n| !there.contains(n)) {
            got.push_str(&format!("wrote {new}: sha256 {}\n", m2_song::Sha::of(&std::fs::read(at(&new)).unwrap()).hex()));
        }
        got.push('\n');
    }
    // The test's folder, as it was named and as the disk has it.
    for folder in [temp.0.canonicalize().unwrap(), temp.0.clone()] {
        got = got.replace(folder.to_str().unwrap(), "<temp>");
    }
    if got != KEPT {
        let to = std::env::temp_dir().join("m2-listen-kept.txt");
        std::fs::write(&to, &got).unwrap();
        let line = got.lines().zip(KEPT.lines()).position(|(a, b)| a != b).unwrap_or(got.lines().count().min(KEPT.lines().count()));
        panic!(
            "from line {} on, m2 listen says\n{}\nwhere apps/m2/tests/listen-kept.txt has\n{}\nAll it said is in {}",
            line + 1,
            got.lines().nth(line).unwrap_or("nothing more"),
            KEPT.lines().nth(line).unwrap_or("nothing more"),
            to.display()
        );
    }
}

// AGENT-44: the starter's render peaks at -1 dBTP or under, as `m2 listen` measures the WAV
// `m2 render` writes of it, and the whole song's mix the same: what listening.md advises. Its
// master writes its ceiling for that.
#[test]
fn the_starters_true_peak_is_at_most_minus_1_dbtp() {
    let temp = Temp::new("starter-peak");
    let home = temp.0.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let song = temp.0.join("starter");
    let o = app::m2_in(&home, &["new", song.to_str().unwrap()], &[]);
    assert!(o.status.success(), "{}", said(&o));
    let wav = temp.0.join("starter.wav");
    let o = app::m2_in(&home, &["render", song.to_str().unwrap(), wav.to_str().unwrap()], &[]);
    assert!(o.status.success(), "{}", said(&o));
    let file = json_of(&listen(&home, &[wav.to_str().unwrap(), "--json"]));
    let peak = number(&file["measures"]["true_peak"], "the render's true peak");
    assert!(peak <= -1.0, "the starter's render peaks at {peak:.2} dBTP, over -1");
    let whole = json_of(&listen(&home, &[song.to_str().unwrap(), "--json"]));
    let mix = number(&whole["mix"]["true_peak"], "the mix's true peak");
    assert!(mix <= -1.0, "the starter's mix peaks at {mix:.2} dBTP, over -1");
}
