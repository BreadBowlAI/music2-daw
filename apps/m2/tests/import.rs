//! `m2 import` (studio lane A's A4): WAV files into a song from the terminal, as the app's File ▸
//! Import Audio… brings them: copied into `assets/`, their clips on a track's audio lane one after
//! another, or each on a new audio track; one edit that undo takes back. With `--files-only` they
//! come into `assets/` and nothing else changes (AGENT-53). It takes the project's lock (WRITE-18).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// A mono 16-bit WAV of `seconds` at 48 kHz.
fn wav(path: &Path, seconds: f64) {
    let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..(seconds * 48_000.0) as usize {
        w.write_sample(((i as f32 * 0.03).sin() * 8_000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn import_places_a_clip_and_takes_the_lock() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-cli-{}", std::process::id())));
    let song = temp.0.join("resample");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/resample"), &song);
    let (a, b) = (temp.0.join("Lead Vox.WAV"), temp.0.join("hit.wav"));
    wav(&a, 1.0);
    wav(&b, 0.25);
    let dir = song.to_str().unwrap();
    let out = m2(&["import", dir, a.to_str().unwrap(), b.to_str().unwrap(), "--track", "chops", "--at", "9"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("imported Lead Vox.WAV as assets/Lead Vox.wav") && said.contains("onto chops from beat 32"), "{said}");
    let lane = std::fs::read_to_string(song.join("data/chops/clips.json")).unwrap();
    // Bar 9 is beat 32; 1 s at 120 BPM is 2 beats, then the hit.
    assert!(lane.contains(r#""start": 32, "length": 2, "asset": "Lead Vox.wav""#), "{lane}");
    assert!(lane.contains(r#""start": 34, "length": 0.5, "asset": "hit.wav""#), "{lane}");
    assert_eq!(std::fs::read(song.join("assets/hit.wav")).unwrap(), std::fs::read(&b).unwrap());
    // With no track named: a new audio track, named after the file, at the end.
    let new = m2(&["import", dir, a.to_str().unwrap(), "--at", "3"]);
    assert!(new.status.success(), "{}", String::from_utf8_lossy(&new.stderr));
    assert!(
        String::from_utf8_lossy(&new.stdout).contains("onto a new track Lead Vox (ID lead-vox) from beat 8"),
        "{}",
        String::from_utf8_lossy(&new.stdout)
    );
    assert!(std::fs::read_to_string(song.join("tracks/lead-vox.ts")).unwrap().contains("lane.audio(\"clips\")"));
    assert!(
        std::fs::read_to_string(song.join("data/lead-vox/clips.json"))
            .unwrap()
            .contains(r#""start": 8, "length": 2, "asset": "Lead Vox.wav""#)
    );
    // Refused in words: a track with no audio lane, a file that isn't a WAV.
    let none = m2(&["import", dir, b.to_str().unwrap(), "--track", "keys"]);
    assert!(!none.status.success() && String::from_utf8_lossy(&none.stderr).contains("has no audio lane"));
    let text = temp.0.join("notes.wav");
    std::fs::write(&text, "words").unwrap();
    let bad = m2(&["import", dir, text.to_str().unwrap(), "--track", "chops"]);
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("notes.wav isn't a WAV, FLAC or AIFF file. music2 reads WAV, FLAC and AIFF files."),
        "{}",
        String::from_utf8_lossy(&bad.stderr)
    );
    // While another program holds the song, it copies nothing and names the holder (WRITE-18).
    let held = m2_session::lock::acquire(&song, "music2", m2_session::lock::RETRY).unwrap();
    let c = temp.0.join("c.wav");
    wav(&c, 0.5);
    let out = m2(&["import", dir, c.to_str().unwrap(), "--track", "chops"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && err.contains("nothing was changed") && err.contains("music2"), "{err}");
    assert!(!song.join("assets/c.wav").exists(), "nothing copied");
    drop(held);
}

/// Every file of the song outside `assets/` and `.music2/`, with its bytes.
fn song_files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let (mut out, mut todo) = (BTreeMap::new(), vec![dir.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(dir).unwrap().to_path_buf();
            if rel == Path::new("assets") || rel == Path::new(".music2") {
                continue;
            }
            if p.is_dir() { todo.push(p) } else { drop(out.insert(rel, std::fs::read(&p).unwrap())) }
        }
    }
    out
}

/// The names in the song's `assets/`, hidden ones too.
fn assets(song: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(song.join("assets"))
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn example(temp: &Temp, name: &str) -> PathBuf {
    let song = temp.0.join(name);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name), &song);
    song
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

// AGENT-53: `--files-only` brings files into `assets/` and says what each is now, as a program
// reads it: its name can take a number, so a Sampler's `regions` can't be written without asking.
// Nothing else of the song changes: no track, no clip, no undo step, not a byte of another file.
#[test]
fn files_only_brings_files_in_and_changes_nothing_else() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-files-{}", std::process::id())));
    let song = example(&temp, "resample");
    let dir = song.to_str().unwrap();
    let (one, two) = (temp.0.join("one"), temp.0.join("two"));
    std::fs::create_dir_all(&one).unwrap();
    std::fs::create_dir_all(&two).unwrap();
    // Two of one name; the same bytes twice in one command; and bytes the song has already.
    wav(&one.join("C4.wav"), 0.5);
    wav(&two.join("C4.wav"), 0.25);
    std::fs::copy(one.join("C4.wav"), two.join("copy.wav")).unwrap();
    std::fs::copy(song.join("assets/keys-bounce.wav"), one.join("mine.wav")).unwrap();
    let shared = std::fs::read(song.join("assets/keys-bounce.wav")).unwrap();
    // A step of its own to find on top of the undo after.
    assert!(m2(&["title", dir, "Night Drive"]).status.success());
    let (files, checked) = (song_files(&song), text(&m2(&["check", dir]).stdout));
    let given = [one.join("C4.wav"), two.join("C4.wav"), two.join("copy.wav"), one.join("mine.wav")];
    let given: Vec<&str> = given.iter().map(|p| p.to_str().unwrap()).collect();
    let args = [&["import", dir][..], &given, &["--files-only", "--json"]].concat();
    let out = m2(&args);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(&out.stdout)));
    let said = v["files"].as_array().unwrap();
    let sha = |p: &str| m2_song::Sha::of(&std::fs::read(p).unwrap()).hex();
    for (i, (asset, seconds, reused)) in [("C4.wav", 0.5, false), ("C4 2.wav", 0.25, false), ("C4.wav", 0.5, true)].into_iter().enumerate()
    {
        let f = &said[i];
        assert_eq!((&f["asset"], &f["path"]), (&asset.into(), &format!("assets/{asset}").into()), "{f}");
        assert_eq!((&f["seconds"], &f["rate"], &f["reused"]), (&seconds.into(), &48_000.into(), &reused.into()), "{f}");
        assert_eq!(f["sha256"], sha(given[i]), "{f}");
        assert_eq!(sha(song.join("assets").join(asset).to_str().unwrap()), sha(given[i]), "the bytes given");
    }
    assert_eq!((&said[3]["asset"], &said[3]["reused"]), (&"keys-bounce.wav".into(), &true.into()), "{}", said[3]);
    assert_eq!(said.len(), 4);
    assert_eq!(std::fs::read(song.join("assets/keys-bounce.wav")).unwrap(), shared, "an asset there is never touched");
    assert_eq!(assets(&song), ["C4 2.wav", "C4.wav", "keys-bounce.wav", "keys-bounce.wav.json"]);
    // The song is as it was.
    assert_eq!(song_files(&song), files);
    assert_eq!(text(&m2(&["check", dir]).stdout), checked, "the same tracks and problems");
    let undone = m2(&["undo", dir]);
    assert!(undone.status.success(), "{}", text(&undone.stderr));
    assert_ne!(song_files(&song), files, "undo takes back the title, the step before");
    assert!(song.join("assets/C4.wav").exists(), "and no asset");
    // In words: the same, for a person.
    let out = m2(&["import", dir, given[1], "--files-only"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let words = text(&out.stdout);
    assert!(words.contains("imported C4.wav as assets/C4 2.wav (the same bytes were there)"), "{words}");
    assert!(words.contains(&sha(given[1])) && words.contains("nothing else in the song changed"), "{words}");
}

// AGENT-53: a file midway that can't come in leaves nothing of the others, placed or not.
#[test]
fn a_bad_file_midway_leaves_nothing_of_the_others() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-midway-{}", std::process::id())));
    let song = example(&temp, "first-song");
    let dir = song.to_str().unwrap();
    let (a, bad, c) = (temp.0.join("a.wav"), temp.0.join("bad.wav"), temp.0.join("c.wav"));
    wav(&a, 0.25);
    std::fs::write(&bad, "words").unwrap();
    wav(&c, 0.5);
    let files = song_files(&song);
    for more in [&["--files-only"][..], &["--files-only", "--json"], &[]] {
        let out = m2(&[&["import", dir, a.to_str().unwrap(), bad.to_str().unwrap(), c.to_str().unwrap()][..], more].concat());
        assert_eq!(out.status.code(), Some(1), "{more:?}: {}", text(&out.stderr));
        assert!(text(&out.stderr).contains("bad.wav isn't a WAV, FLAC or AIFF file."), "{more:?}: {}", text(&out.stderr));
        assert_eq!(text(&out.stdout), "", "{more:?}: nothing came in, so nothing is said to have");
        assert!(!song.join("assets").exists(), "{more:?}: {:?}", assets(&song));
        assert_eq!(song_files(&song), files, "{more:?}");
    }
}

// AGENT-53, FMT-14: a damaged file is refused when the song has its bytes already too, in the words
// one coming in new is refused in: nothing of the import comes in, placed or not, whichever file is
// first. What was in `assets/` stays, with its note. (With the app open: forward.rs.)
#[test]
fn a_damaged_file_the_song_has_already_is_refused() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-damaged-{}", std::process::id())));
    let (new, song) = (example(&temp, "first-song"), example(&temp, "resample"));
    let (good, cut) = (temp.0.join("good.wav"), temp.0.join("cut.wav"));
    wav(&good, 0.25);
    wav(&cut, 8.0);
    let damaged = std::fs::read(&cut).unwrap()[..400].to_vec();
    std::fs::write(&cut, &damaged).unwrap();
    std::fs::write(song.join("assets/old.wav"), &damaged).unwrap();
    let note = r#"{"from": {"folder": true}}"#;
    std::fs::write(song.join("assets/old.wav.json"), note).unwrap();
    let files = song_files(&song);
    let (good, cut) = (good.to_str().unwrap(), cut.to_str().unwrap());
    let ways = [&[good, cut, "--files-only"][..], &[good, cut, "--files-only", "--json"], &[good, cut], &[cut, good, "--files-only"]];
    for way in ways {
        // Less the reason, which names the file read.
        let words = |song: &Path| {
            let out = m2(&[&["import", song.to_str().unwrap()][..], way].concat());
            let err = text(&out.stderr);
            (out.status.code(), text(&out.stdout), err.split_once('(').map_or(err.clone(), |(w, _)| w.to_string()))
        };
        let refused = (Some(1), String::new(), "error: cut.wav doesn't read as a WAV file ".to_string());
        assert_eq!(words(&new), refused, "new: {way:?}");
        assert!(!new.join("assets").exists(), "new: {way:?}");
        assert_eq!(words(&song), refused, "there already: {way:?}");
        assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json", "old.wav", "old.wav.json"], "{way:?}");
        assert_eq!(song_files(&song), files, "{way:?}");
    }
    assert_eq!(std::fs::read(song.join("assets/old.wav")).unwrap(), damaged);
    assert_eq!(std::fs::read_to_string(song.join("assets/old.wav.json")).unwrap(), note);
}

// AGENT-53: where a clip would go means nothing with no clip: refused before anything is copied.
#[test]
fn files_only_takes_no_place() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-place-{}", std::process::id())));
    let song = example(&temp, "first-song");
    let a = temp.0.join("a.wav");
    wav(&a, 0.25);
    for place in [["--track", "keys"], ["--at", "3"]] {
        let out = m2(&["import", song.to_str().unwrap(), a.to_str().unwrap(), "--files-only", place[0], place[1]]);
        assert_eq!(out.status.code(), Some(2), "{place:?}: {}", text(&out.stderr));
        assert!(text(&out.stderr).contains("--files-only"), "{}", text(&out.stderr));
    }
    assert!(!song.join("assets").exists());
}

// AGENT-53: it reads none of the song's code, so sounds come in while the code doesn't build: an
// instrument's code is often written before the recordings it names are there. Placing still can't.
#[test]
fn files_only_works_while_the_code_doesnt_build() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-broken-{}", std::process::id())));
    let song = example(&temp, "first-song");
    let dir = song.to_str().unwrap();
    let a = temp.0.join("a.wav");
    wav(&a, 0.25);
    std::fs::write(song.join("song.ts"), "export default nonsense(;\n").unwrap();
    let placed = m2(&["import", dir, a.to_str().unwrap()]);
    assert!(!placed.status.success() && !song.join("assets").exists(), "{}", text(&placed.stdout));
    let out = m2(&["import", dir, a.to_str().unwrap(), "--files-only"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(assets(&song), ["a.wav"]);
}

// AGENT-53, WRITE-18, FMT-14: another program holding the song keeps the files out, and a file's
// name never leads out of `assets/` or hides what it is.
#[test]
fn files_only_takes_the_lock_and_keeps_to_assets() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-held-{}", std::process::id())));
    let song = example(&temp, "first-song");
    let dir = song.to_str().unwrap();
    let a = temp.0.join(".a:b.wav");
    wav(&a, 0.25);
    let held = m2_session::lock::acquire(&song, "music2", m2_session::lock::RETRY).unwrap();
    let out = m2(&["import", dir, a.to_str().unwrap(), "--files-only"]);
    let err = text(&out.stderr);
    assert!(!out.status.success() && err.contains("nothing was changed") && err.contains("music2"), "{err}");
    assert!(!song.join("assets").exists(), "nothing copied");
    drop(held);
    let out = m2(&["import", dir, a.to_str().unwrap(), "--files-only"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(assets(&song), ["a-b.wav"]);
}

// FMT-24: `m2 import` takes an AIFF, as many free recordings of single notes are: its WAV in
// assets/, the clip on the track, the note beside it.
#[test]
fn import_brings_in_an_aiff_as_a_wav() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-aiff-{}", std::process::id())));
    let song = temp.0.join("resample");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    copy(&root.join("examples/resample"), &song);
    let aiff = temp.0.join("AltoSax.NoVib.mf.B4.aiff");
    std::fs::copy(root.join("core/runtime/tests/fixtures/aiff/24bit-stereo.aiff"), &aiff).unwrap();
    let out = m2(&["import", song.to_str().unwrap(), aiff.to_str().unwrap(), "--track", "chops", "--at", "9"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("imported AltoSax.NoVib.mf.B4.aiff as assets/AltoSax.NoVib.mf.B4.wav"), "{said}");
    let lane = std::fs::read_to_string(song.join("data/chops/clips.json")).unwrap();
    assert!(lane.contains(r#""asset": "AltoSax.NoVib.mf.B4.wav""#), "{lane}");
    let numbers = |p: &Path| hound::WavReader::open(p).unwrap().into_samples::<i32>().map(Result::unwrap).collect::<Vec<_>>();
    let made = numbers(&song.join("assets/AltoSax.NoVib.mf.B4.wav"));
    assert!(made == numbers(&root.join("core/runtime/tests/fixtures/flac/24bit-stereo.wav")), "the numbers of libsndfile's WAV");
    let note = std::fs::read_to_string(song.join("assets/AltoSax.NoVib.mf.B4.wav.json")).unwrap();
    assert!(note.contains(r#""format": "AIFF""#) && note.contains("AltoSax.NoVib.mf.B4.aiff"), "{note}");
}

// FMT-24 (#299): an AIFF whose first bytes can't be true is refused in words, with every frame of
// its sound there, and nothing of it or of the file before it comes in: a rate whose 80 bits lost
// the 1 their number starts with (bytes 28 to 38: 48,000 Hz), and a first size (bytes 4 to 8) that
// ends the file inside its sound, or before its header, as one never filled in does.
#[test]
fn an_aiff_whose_header_cant_be_true_leaves_nothing() {
    let temp = Temp(std::env::temp_dir().join(format!("m2-import-untrue-{}", std::process::id())));
    let song = example(&temp, "first-song");
    let whole =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures/aiff/16bit-stereo.aiff")).unwrap();
    let with = |at: usize, b: &[u8]| [&whole[..at], b, &whole[at + b.len()..]].concat();
    let good = temp.0.join("good.aiff");
    std::fs::write(&good, &whole).unwrap();
    let files = song_files(&song);
    for (name, b, why) in [
        ("half.aiff", with(30, &[0x5D, 0xC0]), "its header is damaged: it says no sample rate music2 can read"),
        ("past.aiff", with(4, &58u32.to_be_bytes()), "it is damaged: its sound chunk goes past the end the file says it has"),
        ("unfilled.aiff", with(4, &0u32.to_be_bytes()), "it is damaged: it says it ends before its header"),
    ] {
        let bad = temp.0.join(name);
        std::fs::write(&bad, b).unwrap();
        let out = m2(&["import", song.to_str().unwrap(), good.to_str().unwrap(), bad.to_str().unwrap(), "--files-only"]);
        assert_eq!(out.status.code(), Some(1), "{name}: {}{}", text(&out.stdout), text(&out.stderr));
        assert!(text(&out.stderr).contains(&format!("{name} doesn't read as an AIFF file ({why})")), "{name}: {}", text(&out.stderr));
        assert!(!song.join("assets").exists(), "{name}: {:?}", assets(&song));
        assert_eq!(song_files(&song), files, "{name}");
    }
}
