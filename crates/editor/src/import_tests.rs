//! Bringing audio files in (A2): the copy (create-only, a numbered name, the same bytes used again,
//! refusals in words that leave nothing), and the placing (one Tx, the file taken in first).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use m2_session::Session;
use m2_song::{LaneData, Stored};

use super::*;
use crate::Gestures;
use crate::testing::{Fixture, fixture};

/// What a test runs mid-copy.
type During = Option<Box<dyn Fn(&Path)>>;

thread_local! {
    /// Run with the part file, after it is filled and pushed and before it is decoded and named; or
    /// with the asset whose bytes are the same, before it is decoded.
    pub(super) static DURING: RefCell<During> = const { RefCell::new(None) };
    /// Run with `assets/` each time its files were listed.
    pub(super) static LISTED: RefCell<During> = const { RefCell::new(None) };
    /// Run with a part file just before it is given its name, after the last look at every file.
    pub(super) static NAMING: RefCell<During> = const { RefCell::new(None) };
}

/// [`super::audio`], with the pieces its check decoded put together (none when nothing was).
fn audio(dir: &Path, from: Source) -> Result<(Imported, Option<m2_runtime::audio::Asset>), EditError> {
    let mut channels: Vec<Vec<f32>> = vec![];
    let i = super::audio(dir, from, &mut |piece| {
        channels.resize(piece.len(), vec![]);
        for (c, p) in channels.iter_mut().zip(piece) {
            c.extend_from_slice(p);
        }
    })?;
    let decoded = (!i.reused).then_some(m2_runtime::audio::Asset::new(channels, i.rate as f64));
    Ok((i, decoded))
}

/// A 16-bit WAV of `channels` at `rate`, `seconds` long, each sample from `f(frame, channel)`.
fn wav_bytes(channels: u16, rate: u32, seconds: f64, f: impl Fn(usize, u16) -> f32) -> Vec<u8> {
    let spec = hound::WavSpec { channels, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut out = std::io::Cursor::new(vec![]);
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    for i in 0..(seconds * rate as f64).round() as usize {
        for c in 0..channels {
            w.write_sample((f(i, c).clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        }
    }
    w.finalize().unwrap();
    out.into_inner()
}

/// A tone: a file whose bytes differ by `seed`.
fn tone(seconds: f64, seed: f32) -> Vec<u8> {
    wav_bytes(1, 48_000, seconds, |i, _| 0.5 * (i as f32 * 0.01 + seed).sin())
}

/// A file `name` holding `bytes` in a folder of its own, outside the song.
fn outside(name: &str, bytes: &[u8]) -> (Fixture, PathBuf) {
    let f = Fixture::new();
    f.write(name, bytes);
    let p = f.0.join(name);
    (f, p)
}

/// The names in `assets/`, dot files too, sorted.
fn assets(f: &Fixture) -> Vec<String> {
    let mut v: Vec<String> =
        std::fs::read_dir(f.0.join("assets")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn bytes(name: &str, b: Vec<u8>) -> Source {
    Source::Bytes { name: name.into(), bytes: b }
}

fn refusal(r: Result<(Imported, Option<m2_runtime::audio::Asset>), EditError>) -> String {
    match r {
        // The page says a refusal without its "edit rejected: ".
        Err(e) => e.to_string().trim_start_matches("edit rejected: ").to_string(),
        Ok((i, _)) => panic!("imported: {i:?}"),
    }
}

#[test]
fn an_import_copies_the_file_create_only() {
    let song = fixture("examples/resample");
    let wav = tone(1.0, 0.0);
    let (_out, path) = outside("Lead Vox.WAV", &wav);
    let (i, decoded) = audio(&song.0, Source::Path(path.clone())).unwrap();
    assert_eq!(i.asset.as_str(), "Lead Vox.wav");
    assert_eq!((i.name.as_str(), i.dropped_channels, i.reused), ("Lead Vox.WAV", 0, false));
    assert_eq!(i.hash, m2_song::Sha::of(&wav));
    assert!((i.seconds - 1.0).abs() < 1e-9, "{}", i.seconds);
    assert_eq!(std::fs::read(song.0.join("assets/Lead Vox.wav")).unwrap(), wav, "a copy, byte for byte");
    assert_eq!(decoded.unwrap().len(), 48_000, "decoded once, for its peaks");
    assert_eq!(assets(&song), ["Lead Vox.wav", "keys-bounce.wav", "keys-bounce.wav.json"], "no part file left");
    assert!(path.exists(), "the file itself stays where it was");
    // A song with no assets/ yet gets one.
    let empty = fixture("examples/first-song");
    let (i, _) = audio(&empty.0, bytes("kick.wav", tone(0.5, 1.0))).unwrap();
    assert_eq!((i.asset.as_str(), assets(&empty)), ("kick.wav", vec!["kick.wav".to_string()]));
}

#[test]
fn a_taken_name_gets_a_number() {
    let song = fixture("examples/resample");
    let (a, _) = audio(&song.0, bytes("keys-bounce.wav", tone(0.5, 2.0))).unwrap();
    let (b, _) = audio(&song.0, bytes("KEYS-BOUNCE.WAV", tone(0.5, 3.0))).unwrap();
    assert_eq!((a.asset.as_str(), b.asset.as_str()), ("keys-bounce 2.wav", "KEYS-BOUNCE 3.wav"), "taken in any capitals");
    assert_eq!(
        std::fs::read(song.0.join("assets/keys-bounce.wav")).unwrap(),
        std::fs::read(fixture("examples/resample").0.join("assets/keys-bounce.wav")).unwrap(),
        "never replaced"
    );
}

#[test]
fn the_same_bytes_use_the_asset_there() {
    let song = fixture("examples/resample");
    let was = std::fs::read(song.0.join("assets/keys-bounce.wav")).unwrap();
    let (_out, path) = outside("my keys.wav", &was);
    let (i, decoded) = audio(&song.0, Source::Path(path)).unwrap();
    assert_eq!((i.asset.as_str(), i.reused), ("keys-bounce.wav", true));
    assert!(decoded.is_none(), "nothing copied, no pieces handed on");
    assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json"]);
    // In a folder of assets/ too.
    song.write("assets/loops/drums.wav", tone(0.25, 9.0));
    let (i, _) = audio(&song.0, bytes("again.wav", tone(0.25, 9.0))).unwrap();
    assert_eq!((i.asset.as_str(), i.reused), ("loops/drums.wav", true));
}

#[test]
fn a_name_is_made_safe_and_nfc() {
    let song = fixture("examples/resample");
    let (i, _) = audio(&song.0, bytes(".take:1/cafe\u{301}.Wav", tone(0.25, 4.0))).unwrap();
    assert_eq!(i.asset.as_str(), "take-1-café.wav");
    assert!(song.0.join("assets/take-1-café.wav").exists());
}

#[test]
fn a_file_that_isnt_wav_is_refused_in_words() {
    let song = fixture("examples/resample");
    let mp3 = b"ID3\x04\x00\x00\x00\x00\x00\x00some mp3 frames".to_vec();
    let words = refusal(audio(&song.0, bytes("song.mp3", mp3)));
    assert_eq!(
        words,
        "song.mp3 isn't a WAV, FLAC or AIFF file. music2 reads WAV, FLAC and AIFF files. Save it as a WAV first: most audio apps can (Export, then WAV)."
    );
    // Taken as WAV by its header, not its name (FMT-24).
    let named = refusal(audio(&song.0, bytes("fake.wav", b"just some words, not sound".to_vec())));
    assert!(named.starts_with("fake.wav isn't a WAV, FLAC or AIFF file."), "{named}");
    let (i, _) = audio(&song.0, bytes("real.mp3", tone(0.25, 5.0))).unwrap();
    assert_eq!(i.asset.as_str(), "real.mp3", "a WAV with another name is a WAV");
    let silent = refusal(audio(&song.0, bytes("empty.wav", wav_bytes(1, 48_000, 0.0, |_, _| 0.0))));
    assert_eq!(silent, "empty.wav has no sound in it.");
    let slow = refusal(audio(&song.0, bytes("slow.wav", wav_bytes(1, 4_000, 0.1, |_, _| 0.0))));
    assert_eq!(slow, "slow.wav plays at 4000 Hz: music2 takes files from 8,000 to 384,000 Hz.");
    assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json", "real.mp3"], "nothing else written");
}

#[test]
fn a_wav_that_doesnt_decode_leaves_nothing() {
    let song = fixture("examples/resample");
    // Its header promises a second, its data stops after a tenth.
    let mut cut = tone(1.0, 6.0);
    cut.truncate(44 + 9_600);
    let words = refusal(audio(&song.0, bytes("cut.wav", cut)));
    assert!(words.starts_with("cut.wav doesn't read as a WAV file ("), "{words}");
    assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json"], "no part, no file");
}

#[test]
fn a_file_over_3_hours_is_refused() {
    let song = fixture("examples/resample");
    // A header that says 3 hours and a minute of 8 kHz mono 8-bit; the bytes themselves are few.
    let frames: u32 = 181 * 60 * 8_000;
    let mut b = vec![];
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + frames).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&[1, 0, 1, 0]);
    b.extend_from_slice(&8_000u32.to_le_bytes());
    b.extend_from_slice(&8_000u32.to_le_bytes());
    b.extend_from_slice(&[1, 0, 8, 0]);
    b.extend_from_slice(b"data");
    b.extend_from_slice(&frames.to_le_bytes());
    b.extend_from_slice(&[128; 64]);
    let words = refusal(audio(&song.0, bytes("long.wav", b)));
    assert_eq!(words, "long.wav is longer than 3 hours: music2 takes files up to 3 hours.");
    assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json"]);
}

// Q1: more than two channels: the first two play, and the import says so.
#[test]
fn extra_channels_are_counted() {
    let song = fixture("examples/resample");
    let (i, decoded) = audio(&song.0, bytes("six.wav", wav_bytes(6, 48_000, 0.1, |_, c| c as f32 / 10.0))).unwrap();
    assert_eq!(i.dropped_channels, 4);
    assert_eq!(decoded.unwrap().channels(), 2);
}

// D2: a part file is locked from the moment it is made: a render's or another import's sweep of
// `assets/` never takes it halfway.
#[test]
fn a_part_being_copied_is_never_swept() {
    let song = fixture("examples/resample");
    let folder = song.0.join("assets");
    DURING.with(|d| {
        *d.borrow_mut() = Some(Box::new(move |part: &Path| {
            crate::render::sweep(&folder);
            assert!(part.exists(), "the sweep left the part being copied");
        }))
    });
    let done = audio(&song.0, bytes("vox.wav", tone(0.5, 7.0)));
    DURING.with(|d| *d.borrow_mut() = None);
    assert_eq!(done.unwrap().0.asset.as_str(), "vox.wav");
    // A part nobody holds (a killed import's) is swept by the next.
    std::fs::write(song.0.join("assets/.old.wav.1.part"), b"half").unwrap();
    audio(&song.0, bytes("next.wav", tone(0.5, 8.0))).unwrap();
    assert!(!assets(&song).iter().any(|n| n.ends_with(".part")), "{:?}", assets(&song));
}

#[test]
fn two_imports_of_one_name_both_land() {
    let song = fixture("examples/resample");
    let a = audio(&song.0, bytes("vox.wav", tone(0.5, 10.0))).unwrap().0;
    let b = audio(&song.0, bytes("vox.wav", tone(0.5, 11.0))).unwrap().0;
    assert_eq!((a.asset.as_str(), b.asset.as_str()), ("vox.wav", "vox 2.wav"));
    // The name taken between the part's copy and its naming: the next number.
    let folder = song.0.join("assets");
    DURING.with(|d| *d.borrow_mut() = Some(Box::new(move |_: &Path| std::fs::write(folder.join("drum.wav"), b"there first").unwrap())));
    let c = audio(&song.0, bytes("drum.wav", tone(0.5, 12.0)));
    DURING.with(|d| *d.borrow_mut() = None);
    assert_eq!(c.unwrap().0.asset.as_str(), "drum 2.wav");
    assert_eq!(std::fs::read(song.0.join("assets/drum.wav")).unwrap(), b"there first", "never replaced");
}

fn chops(s: &Session) -> Vec<m2_song::AudioClip> {
    match s.accepted().compiled.data.lane("chops", "clips").map(|d| (**d).clone()) {
        Some(LaneData::Audio(c)) => c,
        other => panic!("{other:?}"),
    }
}

fn lane_target(beat: f64) -> Target {
    Target::Lane { module: "chops".into(), lane: "clips".into(), beat }
}

#[test]
fn a_drop_on_an_audio_lane_is_one_clips_tx() {
    let song = fixture("examples/resample");
    let mut s = song.open();
    let before = chops(&s).len();
    let a = audio(&song.0, bytes("one.wav", tone(1.0, 13.0))).unwrap().0;
    let b = audio(&song.0, bytes("two.wav", tone(0.5, 14.0))).unwrap().0;
    let placed = place(&mut s, &[a.clone(), b.clone()], &lane_target(16.0)).unwrap();
    let now = chops(&s);
    assert_eq!(now.len(), before + 2);
    let made: Vec<&m2_song::AudioClip> = now.iter().filter(|c| placed.made.iter().any(|(_, id)| c.id.as_deref() == Some(id))).collect();
    assert_eq!(made.len(), 2, "{placed:?}");
    // One after another: 1 s is 2 beats at 120 BPM, then half a second.
    assert_eq!((made[0].asset.as_str(), made[0].start, made[0].length), ("one.wav", 16.0, 2.0));
    assert_eq!((made[1].asset.as_str(), made[1].start, made[1].length), ("two.wav", 18.0, 1.0));
    assert_eq!(made[0].hash.as_deref(), Some(a.hash.pin().as_str()));
    assert!((made[0].offset, made[0].gain_db, made[0].fade_in, made[0].reverse) == (0.0, 0.0, 0.0, false));
    let text = song.read("data/chops/clips.json");
    let data = LaneData::read(&text, &m2_song::LaneKind::Audio).unwrap();
    assert_eq!(m2_song::canonical(&data), text, "the lane file is canonical");
    // One undo takes both back; the files stay (Q4).
    crate::undo(&mut s).unwrap();
    assert_eq!(chops(&s).len(), before);
    assert!(song.0.join("assets/one.wav").exists() && song.0.join("assets/two.wav").exists());
    // Not onto a notes lane, in words.
    let why = place(&mut s, &[a], &Target::Lane { module: "keys".into(), lane: "chords".into(), beat: 0.0 }).unwrap_err().to_string();
    assert!(why.contains("drop audio on an audio track"), "{why}");
}

// D1 (A.2): right after the import the accepted revision lists the file by its hash and no lane
// says it is missing, so the clip plays it at once.
#[test]
fn an_import_commits_a_revision_that_plays_the_asset() {
    let song = fixture("examples/resample");
    let mut s = song.open();
    let i = audio(&song.0, bytes("fresh.wav", tone(1.0, 15.0))).unwrap().0;
    place(&mut s, std::slice::from_ref(&i), &lane_target(20.0)).unwrap();
    let rev = s.accepted();
    assert_eq!(rev.snapshot.binaries.get(Path::new("assets/fresh.wav")), Some(&Stored::Hash(i.hash)));
    let missing: Vec<_> = rev.compiled.problems.iter().filter(|d| d.code == "asset.missing").collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_clip_is_the_files_length_at_the_tempo_there() {
    let song = fixture("examples/resample");
    // 120 BPM to beat 4, then 60.
    song.write("data/arrangement.json", r#"{"tempo": [{"beat": 0, "bpm": 120}, {"beat": 4, "bpm": 60}], "meter": []}"#);
    let mut s = song.open();
    let i = audio(&song.0, bytes("two.wav", tone(2.0, 16.0))).unwrap().0;
    place(&mut s, std::slice::from_ref(&i), &lane_target(0.0)).unwrap();
    place(&mut s, std::slice::from_ref(&i), &lane_target(2.0)).unwrap();
    let ours: Vec<(f64, f64)> = chops(&s).iter().filter(|c| c.asset == "two.wav").map(|c| (c.start, c.length)).collect();
    // From 0: 2 s at 120 is 4 beats. From 2: 1 s takes it to beat 4, the next second at 60 one beat more.
    assert_eq!(ours, [(0.0, 4.0), (2.0, 3.0)]);
    assert_eq!(length_at(&TempoMap::constant(120.0), 8.0, 2.0), 4.0);
}

#[test]
fn a_file_name_makes_a_track_name() {
    let i = |name: &str| Imported {
        asset: AssetName::new("x.wav").unwrap(),
        name: name.into(),
        hash: m2_song::Sha::of(b""),
        seconds: 1.0,
        rate: 48_000,
        dropped_channels: 0,
        reused: false,
        made_from: None,
    };
    assert_eq!(track_label(&i("lead vox.wav")), "Lead vox");
    assert_eq!(track_label(&i("ベース.wav")), "ベース");
    assert_eq!(track_label(&i(".wav")), "Audio");
}

// Q6: a drop below the tracks makes a new audio track for each file, named after it, with its
// clip at the beat: one step, which one undo takes back whole.
#[test]
fn a_drop_below_the_tracks_adds_a_track_and_its_clip_in_one_step() {
    let song = fixture("examples/resample");
    let mut s = song.open();
    let number = s.accepted().number;
    let a = audio(&song.0, bytes("lead vox.wav", tone(1.0, 20.0))).unwrap().0;
    let b = audio(&song.0, bytes("hit.wav", tone(0.5, 21.0))).unwrap().0;
    let placed = place(&mut s, &[a, b], &Target::Below { beat: 8.0 }).unwrap();
    assert_eq!(placed.tracks, [("lead-vox".to_string(), "Lead vox".to_string()), ("hit".to_string(), "Hit".to_string())]);
    assert_eq!(placed.made.len(), 2, "{placed:?}");
    // The take-in, then the one Tx.
    assert_eq!(s.accepted().number, number + 2);
    let lane = |m: &str| match s.accepted().compiled.data.lane(m, "clips").map(|d| (**d).clone()) {
        Some(LaneData::Audio(c)) => c,
        other => panic!("{other:?}"),
    };
    assert_eq!((lane("lead-vox")[0].start, lane("lead-vox")[0].length, lane("lead-vox")[0].asset.as_str()), (8.0, 2.0, "lead vox.wav"));
    assert_eq!((lane("hit")[0].start, lane("hit")[0].length), (8.0, 1.0), "each at the beat, on its own track");
    let order: Vec<String> = s.timeline().tracks.into_iter().filter(|t| t.track).map(|t| t.module).collect();
    assert_eq!(order[order.len() - 2..], ["lead-vox".to_string(), "hit".into()], "at the end");
    crate::undo(&mut s).unwrap();
    assert!(!song.0.join("tracks/hit.ts").exists() && !song.read("song.ts").contains("lead-vox"), "one undo takes both tracks back");
    assert!(song.0.join("assets/hit.wav").exists(), "the files stay");
}

// Q6: a drop on a notes track makes an audio track right after it.
#[test]
fn a_drop_on_a_notes_track_adds_an_audio_track_after_it() {
    let song = fixture("examples/first-song");
    let mut s = song.open();
    let a = audio(&song.0, bytes("vox.wav", tone(1.0, 22.0))).unwrap().0;
    let placed = place(&mut s, &[a], &Target::Track { module: "kick".into(), beat: 4.0 }).unwrap();
    assert_eq!(placed.tracks, [("vox".to_string(), "Vox".to_string())]);
    let order: Vec<String> = s.timeline().tracks.into_iter().filter(|t| t.track).map(|t| t.module).collect();
    let kick = order.iter().position(|m| m == "kick").unwrap();
    assert_eq!(order[kick + 1], "vox");
    assert!(song.read("tracks/vox.ts").contains("lane.audio(\"clips\")"));
}

// LIB-7, FMT-14 (review D15): a plain import never takes a name whose note is there (an asset
// deleted by hand, its note left): the file would inherit another's credit.
#[test]
fn a_plain_import_never_takes_a_noted_name() {
    let song = fixture("examples/first-song");
    std::fs::create_dir_all(song.0.join("assets")).unwrap();
    std::fs::write(song.0.join("assets/kick.wav.json"), r#"{"from": {"pack": "@alice/loops", "license": "CC-BY-4.0"}}"#).unwrap();
    let (i, _) = audio(&song.0, bytes("kick.wav", tone(0.5, 4.0))).unwrap();
    assert_eq!(i.asset.as_str(), "kick 2.wav");
}

/// A FLAC fixture's bytes, as libsndfile made it (`core/runtime/tests/fixtures/flac/make.py`).
fn flac(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures/flac").join(name)).unwrap()
}

/// Each channel's samples as their bits.
fn bits(a: &m2_runtime::audio::Asset) -> Vec<Vec<u32>> {
    a.floats().iter().map(|c| c.iter().map(|s| s.to_bits()).collect()).collect()
}

// FMT-24: a FLAC comes into a song as the WAV of its samples, with its bits (8, 16 or 24), named as
// the FLAC with `.wav`; what its check decoded is that WAV, and its note says what it was made from.
#[test]
fn a_flac_comes_in_as_a_wav_of_its_samples_with_a_note() {
    let song = fixture("examples/resample");
    for (fixture_name, name, bits_per_sample) in
        [("16bit-stereo.flac", "Lead Keys.FLAC", 16), ("24bit-mono.flac", "pad.flac", 24), ("8bit-mono.flac", "lofi", 8)]
    {
        let source = flac(fixture_name);
        let (_out, path) = outside(name, &source);
        let (i, decoded) = audio(&song.0, Source::Path(path)).unwrap();
        let wav = format!("{}.wav", name.strip_suffix(".FLAC").or(name.strip_suffix(".flac")).unwrap_or(name));
        assert_eq!((i.asset.as_str(), i.name.as_str(), i.reused), (wav.as_str(), name, false), "{name}");
        let asset = song.0.join("assets").join(&wav);
        let spec = hound::WavReader::open(&asset).unwrap().spec();
        assert_eq!((spec.bits_per_sample, spec.sample_format), (bits_per_sample, hound::SampleFormat::Int), "{name}: its bits");
        assert_eq!(i.hash, m2_song::Sha::of(&std::fs::read(&asset).unwrap()), "{name}: the clip pins the WAV");
        let theirs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures/flac").join(fixture_name);
        let want = bits(&m2_runtime::decode::load(&theirs).unwrap());
        assert!(bits(&m2_runtime::decode::load(&asset).unwrap()) == want, "{name}: the FLAC's bits");
        assert!(bits(&decoded.unwrap()) == want, "{name}: what its check decoded is what plays");
        assert!((i.seconds - 0.1).abs() < 1e-9 && i.rate == 48_000, "{name}");
        let note: serde_json::Value = serde_json::from_slice(&std::fs::read(song.0.join(format!("assets/{wav}.json"))).unwrap()).unwrap();
        let sha = m2_song::Sha::of(&source).hex();
        assert_eq!(note, serde_json::json!({"made_from": {"file": name, "format": "FLAC", "sha256": sha}}), "{name}");
    }
    let mut want = vec!["Lead Keys.wav", "Lead Keys.wav.json", "keys-bounce.wav", "keys-bounce.wav.json", "lofi.wav", "lofi.wav.json"];
    want.extend(["pad.wav", "pad.wav.json"]);
    assert_eq!(assets(&song), want, "no FLAC and no part file in assets/");
}

// FMT-24, FMT-14: the same FLAC twice is one asset: the WAV made of it is the bytes already there,
// so nothing is copied or decoded the second time, and its note stays one.
#[test]
fn the_same_flac_twice_is_one_asset() {
    let song = fixture("examples/first-song");
    let (a, _) = audio(&song.0, bytes("kick.flac", flac("16bit-mono.flac"))).unwrap();
    let (b, decoded) = audio(&song.0, bytes("again.flac", flac("16bit-mono.flac"))).unwrap();
    assert_eq!((a.asset.as_str(), a.reused), ("kick.wav", false));
    assert_eq!((b.asset.as_str(), b.reused, b.hash), ("kick.wav", true, a.hash));
    assert!(decoded.is_none(), "nothing decoded the second time");
    assert_eq!(assets(&song), ["kick.wav", "kick.wav.json"]);
}

// FMT-24: a FLAC music2 doesn't read (12 bits), a damaged one and one over 3 hours are refused in
// words, and leave nothing in assets/.
#[test]
fn a_flac_music2_cant_read_is_refused_and_leaves_nothing() {
    let song = fixture("examples/resample");
    let mut twelve = flac("16bit-mono.flac");
    // STREAMINFO's bits in a sample, less one: 11.
    twelve[20] &= 0xFE;
    twelve[21] = (twelve[21] & 0x0F) | (11 << 4);
    let words = refusal(audio(&song.0, bytes("twelve.flac", twelve)));
    assert_eq!(
        words,
        "twelve.flac doesn't read as a FLAC file (it has 12 bits in each sample: music2 reads FLAC files of 8, 16 or 24 bits)"
    );
    let mut cut = flac("16bit-stereo.flac");
    cut.truncate(cut.len() - 200);
    let words = refusal(audio(&song.0, bytes("cut.flac", cut)));
    assert!(words.starts_with("cut.flac doesn't read as a FLAC file (it "), "{words}");
    let mut long = flac("16bit-mono.flac");
    // STREAMINFO's frames: 3 hours and a minute at 48 kHz.
    let frames: u64 = 181 * 60 * 48_000;
    long[21] = (long[21] & 0xF0) | ((frames >> 32) as u8 & 0x0F);
    long[22..26].copy_from_slice(&(frames as u32).to_be_bytes());
    let words = refusal(audio(&song.0, bytes("long.flac", long)));
    assert_eq!(words, "long.flac is longer than 3 hours: music2 takes files up to 3 hours.");
    assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json"], "no part, no file, no note");
}

/// The bytes of the AIFF fixture `name` (`core/runtime/tests/fixtures/aiff/`, libsndfile's).
fn aiff(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures/aiff").join(name)).unwrap()
}

// FMT-24: an AIFF comes into a song as a FLAC does: the WAV of its samples, with its bits (8, 16, 24
// or 32), named with `.wav`; what its check decoded is that WAV, and its note says what it was made
// from. It is told by its first bytes, not its name.
#[test]
fn an_aiff_comes_in_as_a_wav_of_its_samples_with_a_note() {
    let song = fixture("examples/first-song");
    for (fixture_name, name, wav, bits_per_sample, same) in [
        ("16bit-stereo.aiff", "Alto Sax B4.aiff", "Alto Sax B4.wav", 16, "flac/16bit-stereo.wav"),
        ("16bit-stereo-little.aifc", "Loop.AIFC", "Loop.wav", 16, "flac/16bit-stereo.wav"),
        ("24bit-stereo.aiff", "pad.aif", "pad.wav", 24, "flac/24bit-stereo.wav"),
        ("32bit-mono.aiff", "deep.wav", "deep.wav", 32, "aiff/32bit-mono.wav"),
        ("8bit-mono.aiff", "lofi", "lofi.wav", 8, "flac/8bit-mono.wav"),
    ] {
        // Its own song each time: two of them hold the same numbers.
        std::fs::remove_dir_all(song.0.join("assets")).ok();
        let source = aiff(fixture_name);
        let (_out, path) = outside(name, &source);
        let (i, decoded) = audio(&song.0, Source::Path(path)).unwrap();
        assert_eq!((i.asset.as_str(), i.name.as_str(), i.reused), (wav, name, false), "{name}");
        let asset = song.0.join("assets").join(wav);
        let spec = hound::WavReader::open(&asset).unwrap().spec();
        assert_eq!((spec.bits_per_sample, spec.sample_format), (bits_per_sample, hound::SampleFormat::Int), "{name}: its bits");
        assert_eq!(i.hash, m2_song::Sha::of(&std::fs::read(&asset).unwrap()), "{name}: the clip pins the WAV");
        let theirs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures").join(same);
        let want = bits(&m2_runtime::decode::load(&theirs).unwrap());
        assert!(bits(&m2_runtime::decode::load(&asset).unwrap()) == want, "{name}: the numbers of libsndfile's WAV");
        assert!(bits(&decoded.unwrap()) == want, "{name}: what its check decoded is what plays");
        assert!((i.seconds - 0.1).abs() < 1e-9 && i.rate == 48_000, "{name}");
        let note: serde_json::Value = serde_json::from_slice(&std::fs::read(song.0.join(format!("assets/{wav}.json"))).unwrap()).unwrap();
        let sha = m2_song::Sha::of(&source).hex();
        assert_eq!(note, serde_json::json!({"made_from": {"file": name, "format": "AIFF", "sha256": sha}}), "{name}");
        assert_eq!(assets(&song), [wav.to_string(), format!("{wav}.json")], "no AIFF and no part file in assets/");
    }
}

// FMT-24, FMT-14: the same AIFF twice is one asset, and so is a FLAC of the same samples: the WAV
// made of either is the bytes already there. Its note stays the first one's.
#[test]
fn the_same_aiff_twice_is_one_asset() {
    let song = fixture("examples/first-song");
    let (a, _) = audio(&song.0, bytes("kick.aiff", aiff("16bit-stereo.aiff"))).unwrap();
    let (b, decoded) = audio(&song.0, bytes("again.aif", aiff("16bit-stereo.aiff"))).unwrap();
    assert_eq!((a.asset.as_str(), a.reused), ("kick.wav", false));
    assert_eq!((b.asset.as_str(), b.reused, b.hash), ("kick.wav", true, a.hash));
    assert!(decoded.is_none(), "nothing decoded the second time");
    let (c, _) = audio(&song.0, bytes("kick.flac", flac("16bit-stereo.flac"))).unwrap();
    assert_eq!((c.asset.as_str(), c.reused), ("kick.wav", true));
    assert_eq!(assets(&song), ["kick.wav", "kick.wav.json"]);
    let note = std::fs::read_to_string(song.0.join("assets/kick.wav.json")).unwrap();
    assert!(note.contains("kick.aiff") && note.contains("AIFF"), "{note}");
}

// FMT-24: an AIFF music2 doesn't read (float, packed), a damaged one, an empty one and one over 3
// hours are refused in words, and leave nothing in assets/.
#[test]
fn an_aiff_music2_cant_read_is_refused_and_leaves_nothing() {
    let song = fixture("examples/resample");
    let said = |name: &str, b: Vec<u8>| refusal(audio(&song.0, bytes(name, b)));
    assert_eq!(
        said("float.aifc", aiff("float.aifc")),
        "float.aifc doesn't read as an AIFF file (its samples are 32-bit float: music2 reads AIFF files of whole numbers (8, 16, 24 or 32 bits))"
    );
    assert!(said("tape.aifc", aiff("ima4.aifc")).starts_with("tape.aifc doesn't read as an AIFF file (its samples are in a form"));
    let whole = aiff("16bit-stereo.aiff");
    let cut = said("cut.aiff", whole[..whole.len() - 200].to_vec());
    assert_eq!(cut, "cut.aiff doesn't read as an AIFF file (it is cut short: it holds 4750 of the 4800 frames its header says)");
    // The header's frames: bytes 22 to 26.
    let of = |frames: u32| [&whole[..22], &frames.to_be_bytes(), &whole[26..]].concat();
    assert_eq!(said("empty.aiff", of(0)), "empty.aiff has no sound in it.");
    assert_eq!(said("long.aiff", of(181 * 60 * 48_000)), "long.aiff is longer than 3 hours: music2 takes files up to 3 hours.");
    assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json"], "no part, no file, no note");
}

// FMT-24 (as review F6 for a FLAC): an AIFF is read once: its hash, its header and the WAV come
// from the same bytes, whatever the file became after it was first looked at.
#[test]
fn an_aiff_is_read_once_for_its_wav_its_header_and_its_note() {
    let song = fixture("examples/first-song");
    let (_out, path) = outside("take.aiff", &aiff("8bit-mono.aiff"));
    let then = [aiff("16bit-stereo.aiff"), b"ANNO\0\0\0\x04last".to_vec()].concat();
    let (changed, swapped) = (path.clone(), then.clone());
    DURING.with(|d| *d.borrow_mut() = Some(Box::new(move |_: &Path| std::fs::write(&changed, &swapped).unwrap())));
    let done = audio(&song.0, Source::Path(path));
    DURING.with(|d| *d.borrow_mut() = None);
    let (i, decoded) = done.unwrap();
    assert_eq!(decoded.unwrap().channels(), 2, "the header read with the audio");
    assert_eq!(i.made_from.unwrap().hash, m2_song::Sha::of(&then), "the bytes the WAV was made from, the last chunk's too");
}

// FMT-14, FMT-24 (review F2): one import of two files that ask for one name (`kick.flac` comes in
// as `kick.wav`, beside a `kick.wav`; two WAVs of one name from two folders) brings both in: each
// staged file has a part of its own, and a failure removes only its own.
#[test]
fn one_import_of_two_files_of_one_name_lands_both() {
    let song = fixture("examples/first-song");
    let a = stage(&song.0, bytes("kick.flac", flac("16bit-mono.flac")), &mut |_| {}).unwrap();
    let b = stage(&song.0, bytes("kick.wav", tone(0.25, 1.0)), &mut |_| {}).unwrap();
    let (a, b) = (a.name().unwrap(), b.name().unwrap());
    assert_eq!((a.asset.as_str(), b.asset.as_str()), ("kick.wav", "kick 2.wav"));
    let c = stage(&song.0, bytes("snare.wav", tone(0.25, 2.0)), &mut |_| {}).unwrap();
    let d = stage(&song.0, bytes("snare.wav", tone(0.25, 3.0)), &mut |_| {}).unwrap();
    let (c, d) = (c.name().unwrap(), d.name().unwrap());
    assert_eq!((c.asset.as_str(), d.asset.as_str()), ("snare.wav", "snare 2.wav"));
    assert_eq!(assets(&song), ["kick 2.wav", "kick.wav", "kick.wav.json", "snare 2.wav", "snare.wav"], "no part left");
}

// FMT-24 (review F6): a FLAC is read once: its hash, its header and the WAV come from the same
// bytes, so a file changed after it was first looked at (still being written, replaced by a sync)
// comes in as the bytes read, with their rate, length and hash in its note.
#[test]
fn a_flac_is_read_once_for_its_wav_its_header_and_its_note() {
    let song = fixture("examples/first-song");
    let (_out, path) = outside("take.flac", &flac("16bit-mono.flac"));
    // What is there by the time it is read: the stereo fixture, its header saying 44.1 kHz.
    let mut then = flac("16bit-stereo.flac");
    let rate: u32 = 44_100;
    then[18] = (rate >> 12) as u8;
    then[19] = (rate >> 4) as u8;
    then[20] = (then[20] & 0x0F) | ((rate as u8 & 0x0F) << 4);
    let (changed, swapped) = (path.clone(), then.clone());
    DURING.with(|d| *d.borrow_mut() = Some(Box::new(move |_: &Path| std::fs::write(&changed, &swapped).unwrap())));
    let done = audio(&song.0, Source::Path(path));
    DURING.with(|d| *d.borrow_mut() = None);
    let (i, decoded) = done.unwrap();
    assert_eq!((i.rate, i.seconds), (44_100, 4_800.0 / 44_100.0), "the header read with the audio");
    assert_eq!(decoded.unwrap().channels(), 2);
    let note: serde_json::Value = serde_json::from_slice(&std::fs::read(song.0.join("assets/take.wav.json")).unwrap()).unwrap();
    assert_eq!(note["made_from"]["sha256"], m2_song::Sha::of(&then).hex(), "the bytes the WAV was made from");
    assert_eq!(hound::WavReader::open(song.0.join("assets/take.wav")).unwrap().spec().sample_rate, 44_100);
}

// FMT-24 (review F4): a FLAC behind an ID3v2 tag, or with an ID3v1 tag after its frames, comes in
// as its audio; the note's hash is the whole file's.
#[test]
fn a_tagged_flac_comes_in_as_its_audio() {
    let song = fixture("examples/first-song");
    let want = bits(
        &m2_runtime::decode::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/runtime/tests/fixtures/flac/16bit-stereo.flac"))
            .unwrap(),
    );
    for name in ["id3v2-start.flac", "id3v1-end.flac"] {
        let source = flac(name);
        let (i, _) = audio(&song.0, bytes(name, source.clone())).unwrap();
        let wav = song.0.join("assets").join(i.asset.as_str());
        assert!(bits(&m2_runtime::decode::load(&wav).unwrap()) == want, "{name}");
        assert_eq!(i.made_from.unwrap().hash, m2_song::Sha::of(&source), "{name}");
    }
}

// AGENT-53: every file of an import is read whole before one becomes an asset: a bad one midway
// leaves nothing of the others, nor an `assets/` the import made.
#[test]
fn a_bad_file_midway_leaves_nothing_of_an_import() {
    let song = fixture("examples/first-song");
    let sources = |song: &Fixture| {
        bring(
            &song.0,
            vec![bytes("a.wav", tone(0.25, 1.0)), bytes("b.wav", b"words".to_vec()), bytes("c.wav", tone(0.25, 2.0))],
            &mut |_| {},
        )
    };
    let why = sources(&song).unwrap_err().to_string();
    assert!(why.contains("b.wav isn't a WAV, FLAC or AIFF file."), "{why}");
    assert!(!song.0.join("assets").exists(), "no folder left");
    // One that was there stays, with what it holds.
    let song = fixture("examples/resample");
    sources(&song).unwrap_err();
    assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json"], "nothing of a.wav");
}

// AGENT-53: files with the same bytes in one import are one asset, whatever they are called; two
// of one name with other bytes are two, one numbered; and each is said in the order given.
#[test]
fn the_same_bytes_twice_in_one_import_are_one_asset() {
    let song = fixture("examples/resample");
    let there = std::fs::read(song.0.join("assets/keys-bounce.wav")).unwrap();
    let files = vec![
        bytes("C4.wav", tone(0.25, 1.0)),
        bytes("again.wav", tone(0.25, 1.0)),
        bytes("C4.wav", tone(0.25, 2.0)),
        bytes("mine.wav", there.clone()),
    ];
    let done = bring(&song.0, files, &mut |_| {}).unwrap();
    let said: Vec<(&str, &str, bool)> = done.iter().map(|i| (i.name.as_str(), i.asset.as_str(), i.reused)).collect();
    assert_eq!(
        said,
        [("C4.wav", "C4.wav", false), ("again.wav", "C4.wav", true), ("C4.wav", "C4 2.wav", false), ("mine.wav", "keys-bounce.wav", true)]
    );
    assert_eq!(assets(&song), ["C4 2.wav", "C4.wav", "keys-bounce.wav", "keys-bounce.wav.json"], "no part left");
    assert_eq!(std::fs::read(song.0.join("assets/keys-bounce.wav")).unwrap(), there);
}

// AGENT-53, FMT-24: two FLACs of one sound in one import are one asset, with the note of the first.
#[test]
fn the_same_flac_twice_in_one_import_is_one_asset_with_its_note() {
    let song = fixture("examples/first-song");
    let files = vec![bytes("kick.flac", flac("16bit-mono.flac")), bytes("other.flac", flac("16bit-mono.flac"))];
    let done = bring(&song.0, files, &mut |_| {}).unwrap();
    assert_eq!(done.iter().map(|i| (i.asset.as_str(), i.reused)).collect::<Vec<_>>(), [("kick.wav", false), ("kick.wav", true)]);
    assert_eq!(assets(&song), ["kick.wav", "kick.wav.json"]);
    let note: Value = serde_json::from_slice(&std::fs::read(song.0.join("assets/kick.wav.json")).unwrap()).unwrap();
    assert_eq!(note["made_from"]["file"], "kick.flac");
}

/// `wav` as a copy that broke off leaves it: its header promises all of it, its data stops early.
fn cut(mut wav: Vec<u8>) -> Vec<u8> {
    wav.truncate(400);
    wav
}

/// `wav` (16-bit) with a header that says each sample is 8 bits in its 2 bytes: whole by its length,
/// and its header reads; only reading a sample finds it.
fn odd_bits(mut wav: Vec<u8>) -> Vec<u8> {
    assert_eq!(wav[34..36], [16, 0]);
    wav[34] = 8;
    wav
}

// AGENT-53, FMT-14: a file whose bytes are in assets/ already is read whole too: a damaged one is
// refused, in the words it would be coming in new, and what is there stays as it was.
#[test]
fn a_damaged_file_there_already_is_refused_as_a_new_one_is() {
    for (what, damaged) in [("cut short", cut(tone(8.0, 1.0))), ("odd bits", odd_bits(tone(8.0, 1.0)))] {
        // Coming in new: the words, less the reason, which names the file read.
        let clean = fixture("examples/resample");
        let new = refusal(audio(&clean.0, bytes("take.wav", damaged.clone())));
        let new = new.split_once('(').unwrap().0;
        assert_eq!(new, "take.wav doesn't read as a WAV file ", "{what}");
        let song = fixture("examples/resample");
        song.write("assets/loops/old.wav", &damaged);
        song.write("assets/loops/old.wav.json", r#"{"from": {"folder": true}}"#);
        let (_out, path) = outside("take.wav", &damaged);
        for from in [bytes("take.wav", damaged.clone()), Source::Path(path)] {
            let words = refusal(audio(&song.0, from));
            assert!(words.starts_with(new), "{what}: {words}");
            assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json", "loops"], "{what}");
            assert_eq!(std::fs::read(song.0.join("assets/loops/old.wav")).unwrap(), damaged, "{what}: never touched");
            let note = std::fs::read_to_string(song.0.join("assets/loops/old.wav.json")).unwrap();
            assert_eq!(note, r#"{"from": {"folder": true}}"#, "{what}");
        }
    }
}

// AGENT-53: one damaged file there already refuses its whole import, first, midway or last, with
// one of the same bytes beside it too: nothing of the others is left.
#[test]
fn a_damaged_file_there_already_leaves_nothing_of_its_import() {
    let (good, there, bad) = (tone(0.25, 1.0), tone(0.25, 2.0), cut(tone(8.0, 3.0)));
    let orders: [&[&str]; 5] = [&["bad"], &["bad", "good", "there"], &["good", "bad", "there"], &["there", "good", "bad"], &["bad", "bad"]];
    for order in orders {
        let song = fixture("examples/first-song");
        song.write("assets/old.wav", &bad);
        song.write("assets/there.wav", &there);
        let files = order.iter().map(|n| match *n {
            "good" => bytes("good.wav", good.clone()),
            "there" => bytes("again.wav", there.clone()),
            _ => bytes("bad.wav", bad.clone()),
        });
        match bring(&song.0, files.collect(), &mut |_| {}) {
            Err(e) => assert!(e.to_string().contains("bad.wav doesn't read as a WAV file ("), "{order:?}: {e}"),
            Ok(done) => panic!("{order:?} came in: {:?}", done.iter().map(|i| (&i.name, &i.asset, i.reused)).collect::<Vec<_>>()),
        }
        assert_eq!(assets(&song), ["old.wav", "there.wav"], "{order:?}: nothing of the others, no part");
    }
}

// AGENT-53, FMT-14: a good file there already is that asset: its own seconds, rate, channels and
// hash are said, and it and its note stay as they were, down to when they were written.
#[test]
fn a_good_file_there_already_keeps_all_it_has() {
    let song = fixture("examples/first-song");
    let wav = wav_bytes(3, 44_100, 1.5, |i, c| 0.4 * (i as f32 * 0.02 + c as f32).sin());
    let note = r#"{"from": {"pack": "@m2/felt", "version": "1.0.0", "file": "samples/C4.wav", "author": "A", "license": "CC0-1.0"}}"#;
    song.write("assets/keys/C4.wav", &wav);
    song.write("assets/keys/C4.wav.json", note);
    let when = |name: &str| std::fs::metadata(song.0.join("assets/keys").join(name)).unwrap().modified().unwrap();
    let was = (when("C4.wav"), when("C4.wav.json"));
    let mut pieces = 0;
    let done = bring(&song.0, vec![bytes("Mine.WAV", wav.clone()), bytes("new.wav", tone(0.25, 1.0))], &mut |_| pieces += 1).unwrap();
    assert_eq!((done[0].name.as_str(), done[0].asset.as_str(), done[0].reused), ("Mine.WAV", "keys/C4.wav", true));
    assert_eq!((done[0].seconds, done[0].rate, done[0].dropped_channels, done[0].hash), (1.5, 44_100, 1, m2_song::Sha::of(&wav)));
    assert_eq!(done[1].asset.as_str(), "new.wav");
    assert_eq!(pieces, 1, "the new file's only: one there already has its own waveform");
    assert_eq!(assets(&song), ["keys", "new.wav"]);
    assert_eq!((when("C4.wav"), when("C4.wav.json")), was, "neither written");
    assert_eq!(std::fs::read(song.0.join("assets/keys/C4.wav")).unwrap(), wav);
    assert_eq!(std::fs::read_to_string(song.0.join("assets/keys/C4.wav.json")).unwrap(), note);
}

// AGENT-53, FMT-24: a FLAC or an AIFF is read whole to make its WAV, so the same bytes in assets/
// are a whole file; a damaged WAV of it there has other bytes, and is not that file.
#[test]
fn a_flac_or_an_aiff_never_becomes_a_damaged_wav_there() {
    for (name, file) in [("kick.flac", flac("16bit-mono.flac")), ("kick.aiff", aiff("16bit-stereo.aiff"))] {
        let clean = fixture("examples/first-song");
        audio(&clean.0, bytes(name, file.clone())).unwrap();
        let whole = std::fs::read(clean.0.join("assets/kick.wav")).unwrap();
        let song = fixture("examples/first-song");
        song.write("assets/kick.wav", cut(whole.clone()));
        let (i, decoded) = audio(&song.0, bytes(name, file)).unwrap();
        assert_eq!((i.asset.as_str(), i.reused, decoded.is_some()), ("kick 2.wav", false, true), "{name}");
        assert_eq!(std::fs::read(song.0.join("assets/kick 2.wav")).unwrap(), whole, "{name}");
    }
}

// AGENT-53, FMT-15: the file read is the one there, which is what will play. One damaged just after
// it was found is refused; so is one changed once it was read, before it is named; and one changed
// after that, before its clip is placed, is said by the clip's hash.
#[test]
fn a_file_there_that_changes_during_its_import_is_never_taken_for_good() {
    let song = fixture("examples/resample");
    let wav = tone(1.0, 1.0);
    song.write("assets/old.wav", &wav);
    let hurt = wav.clone();
    DURING.with(|d| *d.borrow_mut() = Some(Box::new(move |there| std::fs::write(there, &hurt[..400]).unwrap())));
    let r = audio(&song.0, bytes("take.wav", wav.clone()));
    DURING.with(|d| *d.borrow_mut() = None);
    let words = refusal(r);
    assert!(words.starts_with("take.wav doesn't read as a WAV file (") && words.contains("assets/old.wav is cut short"), "{words}");
    assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json", "old.wav"]);

    let from = json!({"folder": true});
    for noted in [None, Some(&from)] {
        song.write("assets/old.wav", &wav);
        let staged = stage(&song.0, bytes("take.wav", wav.clone()), &mut |_| {}).unwrap();
        song.write("assets/old.wav", tone(1.0, 2.0));
        let words = staged.name_noted(noted).unwrap_err().to_string();
        assert!(words.contains("take.wav") && words.contains("assets/old.wav") && words.contains("changed"), "{words}");
        assert_eq!(assets(&song), ["keys-bounce.wav", "keys-bounce.wav.json", "old.wav"], "nor a note");
    }

    song.write("assets/old.wav", &wav);
    let mut s = song.open();
    let i = stage(&song.0, bytes("take.wav", wav), &mut |_| {}).unwrap().name().unwrap();
    assert!(i.reused);
    song.write("assets/old.wav", tone(1.0, 2.0));
    place(&mut s, std::slice::from_ref(&i), &lane_target(20.0)).unwrap();
    let codes: Vec<_> = s.accepted().compiled.problems.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["asset.changed"]);
}

/// What somebody else does to a file the song has.
type Change = fn(&Path);

/// The same path, another file: written beside and moved over, as most programs save.
fn move_over(there: &Path, bytes: Vec<u8>) {
    let next = there.with_extension("next");
    std::fs::write(&next, bytes).unwrap();
    std::fs::rename(next, there).unwrap();
}

/// Two seconds of another tone, moved over it.
fn replaced(there: &Path) {
    move_over(there, tone(2.0, 9.0));
}

/// Four bytes near its beginning written over, where they are.
fn near_the_start(there: &Path) {
    use std::io::Seek;
    let mut f = std::fs::OpenOptions::new().write(true).open(there).unwrap();
    f.seek(std::io::SeekFrom::Start(1_000)).unwrap();
    f.write_all(&[1, 2, 3, 4]).unwrap();
}

/// [`near_the_start`], and its time put back. The time of its last change can't be: this goes on
/// until the volume's clock has moved past the one before, as it has when somebody writes later. On
/// a volume with no such time (exFAT and FAT on a Mac) it never moves: that is said, not waited for.
fn near_the_start_unsaid(there: &Path) {
    let was = m2_os::fs::Stamp::at(there).unwrap();
    let when = std::fs::metadata(there).unwrap().modified().unwrap();
    let began = std::time::Instant::now();
    while m2_os::fs::Stamp::at(there).unwrap().ctime == was.ctime {
        assert!(began.elapsed().as_secs() < 30, "this volume keeps no time of a change but the one a program can set");
        near_the_start(there);
        at_time(there, when);
    }
}

fn at_time(there: &Path, when: std::time::SystemTime) {
    std::fs::OpenOptions::new().write(true).open(there).unwrap().set_modified(when).unwrap();
}

/// Its bytes as they were, its time now.
fn touched(there: &Path) {
    at_time(there, std::time::SystemTime::now());
}

/// `bytes` in `song`'s `assets/` as `name`, an hour old: its hash is kept (FMT-16), as any file's
/// is that was there a while.
fn there_a_while(song: &Fixture, name: &str, bytes: &[u8]) -> PathBuf {
    song.write(&format!("assets/{name}"), bytes);
    let there = song.0.join("assets").join(name);
    at_time(&there, std::time::SystemTime::now() - std::time::Duration::from_secs(3_600));
    there
}

/// `files` brought in with `while_late` run as `late.wav`, the last of them, is copied, when every
/// file before it was read, and found in the song.
fn bring_while(song: &Fixture, files: Vec<Source>, while_late: impl Fn() + 'static) -> Result<Vec<Imported>, EditError> {
    DURING.with(|d| {
        *d.borrow_mut() = Some(Box::new(move |p: &Path| {
            if p.to_string_lossy().contains("late.wav") {
                while_late()
            }
        }))
    });
    let r = bring(&song.0, files, &mut |_| {});
    DURING.with(|d| *d.borrow_mut() = None);
    r
}

// AGENT-53: the last look at a file the song has already takes as long as reading it does, when
// somebody touched it. One that somebody changes during that reading, behind where it has come to,
// is refused as well: what was read is no file any more, or another than the one that is there.
#[test]
fn a_file_there_that_changes_while_it_is_checked_refuses_the_import() {
    let whole = tone(3.0, 1.0);
    let changes: [(&str, Change); 5] = [
        ("replaced", replaced),
        ("written over near its start", near_the_start),
        ("written over near its start, its time put back", near_the_start_unsaid),
        ("cut short", |p| std::fs::OpenOptions::new().write(true).open(p).unwrap().set_len(150_000).unwrap()),
        ("gone", |p| std::fs::remove_file(p).unwrap()),
    ];
    let from = json!({"folder": true});
    for (what, change) in changes {
        // Several files; one, as a Sampler's is set; and one with a sample's note (LIB-7).
        for how in ["several", "one", "noted"] {
            let song = fixture("examples/first-song");
            let old = there_a_while(&song, "old.wav", &whole);
            let changed = std::sync::Arc::new(std::sync::Mutex::new(None));
            let (at, left) = (old.clone(), changed.clone());
            let checked = move || {
                touched(&at);
                let (at, left) = (at.clone(), left.clone());
                m2_song::WhileHashed::new(&at.clone(), move |read| {
                    let mut left = left.lock().unwrap();
                    if read > 100_000 && left.is_none() {
                        change(&at);
                        *left = Some(std::fs::read(&at).ok());
                    }
                })
            };
            let take = bytes("take.wav", whole.clone());
            let r = match how {
                "several" => {
                    let kept = std::cell::RefCell::new(None);
                    bring_while(&song, vec![take, bytes("late.wav", tone(0.25, 2.0))], move || *kept.borrow_mut() = Some(checked()))
                }
                _ => {
                    let staged = stage(&song.0, take, &mut |_| {}).unwrap();
                    let _checked = checked();
                    staged.name_noted((how == "noted").then_some(&from)).map(|(file, _)| vec![file])
                }
            };
            let left = changed.lock().unwrap().take().expect("it was read again, and changed");
            let why = match r {
                Err(e) => e.to_string(),
                Ok(done) => panic!("{what}, {how}: came in as {done:?}"),
            };
            assert!(why.contains("take.wav") && why.contains("assets/old.wav") && why.contains("changed"), "{what}, {how}: {why}");
            let kept: &[&str] = if left.is_some() { &["old.wav"] } else { &[] };
            assert_eq!(assets(&song), kept, "{what}, {how}: nothing of the import, no part, no note");
            assert_ne!(left.as_ref(), Some(&whole), "{what}, {how}: it did change");
            assert_eq!(std::fs::read(&old).ok(), left, "{what}, {how}: somebody else's, never touched");
        }
    }
}

// AGENT-53: the files the song has already are looked at together. One that changes while another of
// them is read, before it or after, refuses the import.
#[test]
fn a_file_there_that_changes_while_another_is_checked_refuses_the_import() {
    let (one, two) = (tone(3.0, 1.0), tone(3.0, 2.0));
    let changes: [(&str, Change); 3] =
        [("replaced", replaced), ("written over near its start", near_the_start), ("gone", |p| std::fs::remove_file(p).unwrap())];
    for (what, change) in changes {
        // The one that changes, and the one that is read: the first of the import, or the second.
        for (changes, read) in [("one.wav", "two.wav"), ("two.wav", "one.wav")] {
            // Whether the one that changes was read again too, or known by its stamp.
            for both in [false, true] {
                let song = fixture("examples/first-song");
                there_a_while(&song, "one.wav", &one);
                there_a_while(&song, "two.wav", &two);
                let of = |n: &str| song.0.join("assets").join(n);
                let (at, by, done) = (of(changes), of(read), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
                let (kept, was) = (std::cell::RefCell::new(None), done.clone());
                let r = bring_while(
                    &song,
                    vec![bytes("first.wav", one.clone()), bytes("second.wav", two.clone()), bytes("late.wav", tone(0.25, 3.0))],
                    move || {
                        touched(&by);
                        if both {
                            touched(&at);
                        }
                        let (at, was) = (at.clone(), was.clone());
                        *kept.borrow_mut() = Some(m2_song::WhileHashed::new(&by, move |read| {
                            if read > 100_000 && !was.swap(true, std::sync::atomic::Ordering::SeqCst) {
                                change(&at);
                            }
                        }));
                    },
                );
                let case = format!("{changes} {what} while {read} is read, both touched: {both}");
                assert!(done.load(std::sync::atomic::Ordering::SeqCst), "{case}: it was read again");
                let why = match r {
                    Err(e) => e.to_string(),
                    Ok(done) => panic!("{case}: came in as {done:?}"),
                };
                let said = if changes == "one.wav" { "first.wav" } else { "second.wav" };
                assert!(why.contains(said) && why.contains(&format!("assets/{changes}")) && why.contains("changed"), "{case}: {why}");
                let kept: Vec<&str> = ["one.wav", "two.wav"].into_iter().filter(|n| *n != changes || what != "gone").collect();
                assert_eq!(assets(&song), kept, "{case}");
                assert_eq!(std::fs::read(of(read)).unwrap(), if read == "one.wav" { &one[..] } else { &two[..] }, "{case}");
            }
        }
    }
}

// AGENT-53: a file the song has already whose bytes are what they were is that file still, whatever
// became of its time, before it is looked at again or while it is. It is read again only as often as
// it changed under the reading.
#[test]
fn a_file_there_that_is_only_touched_comes_in_still() {
    let whole = tone(3.0, 1.0);
    type Meanwhile = fn(&Path, &[u8]);
    let cases: [(&str, Option<Meanwhile>, bool, usize); 4] = [
        // This new, it may have changed in the tick it was made in.
        ("nobody touched it", None, false, 1),
        ("touched before", None, true, 1),
        ("touched before, and as it is read", Some(|p, _| touched(p)), true, 2),
        ("saved again as it is read, the same bytes", Some(|p, b| move_over(p, b.to_vec())), true, 2),
    ];
    for (what, meanwhile, before, reads) in cases {
        let song = fixture("examples/first-song");
        let old = there_a_while(&song, "old.wav", &whole);
        let read = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (kept, count, at, b) = (std::cell::RefCell::new(None), read.clone(), old.clone(), whole.clone());
        let files = vec![bytes("take.wav", whole.clone()), bytes("late.wav", tone(0.25, 2.0))];
        let done = bring_while(&song, files, move || {
            if before {
                touched(&at);
            }
            let (at, b, count) = (at.clone(), b.clone(), count.clone());
            *kept.borrow_mut() = Some(m2_song::WhileHashed::new(&at.clone(), move |read| {
                let nth = count.load(std::sync::atomic::Ordering::SeqCst);
                if read == 0 {
                    count.store(nth + 1, std::sync::atomic::Ordering::SeqCst);
                }
                if let (131_072, 1, Some(meanwhile)) = (read, nth, meanwhile) {
                    meanwhile(&at, &b);
                }
            }));
        });
        let done = done.unwrap_or_else(|e| panic!("{what}: {e}"));
        let said: Vec<_> = done.iter().map(|f| (f.asset.as_str(), f.reused, f.seconds, f.hash)).collect();
        let late = m2_song::Sha::of(&tone(0.25, 2.0));
        assert_eq!(said, [("old.wav", true, 3.0, m2_song::Sha::of(&whole)), ("late.wav", false, 0.25, late)], "{what}");
        assert_eq!(assets(&song), ["late.wav", "old.wav"], "{what}");
        assert_eq!(std::fs::read(&old).unwrap(), whole, "{what}");
        assert_eq!(read.load(std::sync::atomic::Ordering::SeqCst), reads, "{what}: how often it was read again");
    }
}

// AGENT-53: a file somebody writes to all the time never stands still to be looked at. The import
// doesn't go on reading it for ever, nor take a hash that is of no moment of it.
#[test]
fn a_file_there_that_never_stands_still_refuses_the_import() {
    let whole = tone(3.0, 1.0);
    let song = fixture("examples/first-song");
    let old = there_a_while(&song, "old.wav", &whole);
    let read = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (kept, count, at) = (std::cell::RefCell::new(None), read.clone(), old.clone());
    let files = vec![bytes("take.wav", whole.clone()), bytes("late.wav", tone(0.25, 2.0))];
    let r = bring_while(&song, files, move || {
        touched(&at);
        let (at, count) = (at.clone(), count.clone());
        *kept.borrow_mut() = Some(m2_song::WhileHashed::new(&at.clone(), move |read| {
            if read == 131_072 {
                touched(&at);
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        }));
    });
    let why = r.expect_err("it never stood still").to_string();
    assert!(why.contains("take.wav") && why.contains("assets/old.wav") && why.contains("kept changing"), "{why}");
    assert_eq!(read.load(std::sync::atomic::Ordering::SeqCst), 3, "read so often, and no more");
    assert_eq!(assets(&song), ["old.wav"]);
    assert_eq!(std::fs::read(&old).unwrap(), whole);
}

// AGENT-53: a file the song has already must still be that file when the import goes into the
// song. One that changes while a later file is copied refuses them all: nothing of the import is
// left, and the file there stays as somebody made it. The same import again brings it in anew.
#[test]
fn a_file_there_that_changes_while_another_comes_in_refuses_the_import() {
    let wav_of = |name: &str, file: Vec<u8>| {
        let clean = fixture("examples/first-song");
        let i = audio(&clean.0, bytes(name, file)).unwrap().0;
        std::fs::read(clean.0.join("assets").join(i.asset.as_str())).unwrap()
    };
    let kinds = [("take.wav", tone(1.0, 1.0)), ("take.flac", flac("16bit-mono.flac")), ("take.aiff", aiff("16bit-stereo.aiff"))];
    type Change = fn(&Path);
    let changes: [(&str, Change); 4] = [
        ("cut short", |p| std::fs::OpenOptions::new().write(true).open(p).unwrap().set_len(400).unwrap()),
        ("other bytes, as many and of the same time", |p| {
            let when = std::fs::metadata(p).unwrap().modified().unwrap();
            let mut b = std::fs::read(p).unwrap();
            *b.last_mut().unwrap() ^= 1;
            std::fs::write(p, b).unwrap();
            std::fs::OpenOptions::new().write(true).open(p).unwrap().set_modified(when).unwrap();
        }),
        ("longer", |p| std::fs::write(p, [std::fs::read(p).unwrap(), vec![0; 4]].concat()).unwrap()),
        ("gone", |p| std::fs::remove_file(p).unwrap()),
    ];
    for (name, file) in kinds {
        let whole = wav_of(name, file.clone());
        for (what, change) in changes {
            for before in [&[][..], &["first.wav"]] {
                let song = fixture("examples/first-song");
                song.write("assets/old.wav", &whole);
                let old = song.0.join("assets/old.wav");
                // An hour old: its hash is kept (FMT-15), as any file's is that was there a while.
                let hour = std::time::SystemTime::now() - std::time::Duration::from_secs(3_600);
                std::fs::OpenOptions::new().write(true).open(&old).unwrap().set_modified(hour).unwrap();
                let files = || {
                    let first = before.iter().map(|n| bytes(n, tone(0.25, 3.0)));
                    first.chain([bytes(name, file.clone()), bytes("late.wav", tone(0.25, 2.0))]).collect()
                };
                let there = old.clone();
                DURING.with(|d| {
                    *d.borrow_mut() = Some(Box::new(move |p: &Path| {
                        if p.to_string_lossy().contains("late.wav") {
                            change(&there)
                        }
                    }))
                });
                let r = bring(&song.0, files(), &mut |_| {});
                DURING.with(|d| *d.borrow_mut() = None);
                let left = std::fs::read(&old).ok();
                assert_ne!(left.as_ref(), Some(&whole), "{name}, {what}: it did change");
                let why = match r {
                    Err(e) => e.to_string(),
                    Ok(done) => panic!("{name}, {what}: came in as {done:?}"),
                };
                assert!(why.contains(name) && why.contains("assets/old.wav") && why.contains("changed"), "{name}, {what}: {why}");
                let kept: &[&str] = if left.is_some() { &["old.wav"] } else { &[] };
                assert_eq!(assets(&song), kept, "{name}, {what}: nothing of the import, no part");

                let done = bring(&song.0, files(), &mut |_| {}).unwrap();
                let it = &done[before.len()];
                assert_eq!((it.asset.as_str(), it.reused, it.hash), ("take.wav", false, m2_song::Sha::of(&whole)), "{name}, {what}");
                assert_eq!(std::fs::read(song.0.join("assets/take.wav")).unwrap(), whole, "{name}, {what}");
                assert_eq!(std::fs::read(&old).ok(), left, "{name}, {what}: somebody else's, never touched");
            }
        }
    }
}

/// The hidden part file the song in `dir` keeps its new recording `name` in, until it is named.
fn part_of(dir: &Path, name: &str) -> PathBuf {
    let names = std::fs::read_dir(dir.join("assets")).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()));
    let mut parts = names.filter(|(n, _)| n.starts_with(&format!(".{name}.")) && n.ends_with(".part"));
    let (_, part) = parts.next().unwrap_or_else(|| panic!("no part of {name}"));
    assert!(parts.next().is_none(), "one part of {name}");
    part
}

/// What somebody else does to a new recording's part file, and whether what is there then is theirs.
const TO_A_PART: [(&str, Change, bool); 9] = [
    ("replaced", replaced, true),
    ("replaced by a file of the same bytes", |p| move_over(p, std::fs::read(p).unwrap()), true),
    ("cut short", |p| std::fs::OpenOptions::new().write(true).open(p).unwrap().set_len(400).unwrap(), false),
    ("written over near its start", near_the_start, false),
    ("written over near its start, its time put back", near_the_start_unsaid, false),
    ("made longer", |p| std::fs::OpenOptions::new().append(true).open(p).unwrap().write_all(&[0; 4]).unwrap(), false),
    ("gone", |p| std::fs::remove_file(p).unwrap(), false),
    ("gone, and another file made there", |p| (std::fs::remove_file(p).unwrap(), std::fs::write(p, tone(2.0, 9.0)).unwrap()).0, true),
    ("a folder", |p| (std::fs::remove_file(p).unwrap(), std::fs::create_dir(p).unwrap()).0, true),
];

/// `r` refused all of an import because of `name`, whose part changed.
#[track_caller]
fn refused_for(r: Result<Vec<Imported>, EditError>, name: &str, case: &str) {
    let why = refusal(r.map(|done| panic!("{case}: came in as {done:?}")));
    assert!(why.starts_with(name) && why.contains("changed") && why.contains("nothing came in"), "{case}: {why}");
}

/// The recordings an import makes a new file of: a WAV as it is, a FLAC and an AIFF as a WAV.
fn kinds() -> [(&'static str, Vec<u8>); 3] {
    [("take.wav", tone(0.5, 1.0)), ("take.flac", flac("16bit-mono.flac")), ("take.aiff", aiff("16bit-stereo.aiff"))]
}

// AGENT-53: a new recording waits in a hidden part file until every other one is copied. It comes in
// only if that very file is there still, with the bytes that were checked: one that somebody changed
// meanwhile refuses them all before the first is named, and what is somebody else's stays.
#[test]
fn a_recording_that_changes_before_it_is_named_refuses_the_import() {
    let from = json!({"folder": true});
    for (name, file) in kinds() {
        for (what, change, theirs) in TO_A_PART {
            // Before the next is copied; after it, the last of them; beside one that the song has
            // already; alone, as a Sampler's is; and alone with a sample's note (LIB-7).
            for how in ["first", "last", "beside", "one", "noted"] {
                let case = format!("{name}, {what}, {how}");
                let song = fixture("examples/first-song");
                let staged = |n: &str, b: Vec<u8>| stage(&song.0, bytes(n, b), &mut |_| {}).unwrap();
                let mut kept = vec![];
                let mut files = vec![];
                match how {
                    "last" => files.push(staged("early.wav", tone(0.25, 2.0))),
                    "beside" => {
                        there_a_while(&song, "old.wav", &tone(0.25, 3.0));
                        kept.push("old.wav".to_string());
                        files.push(staged("again.wav", tone(0.25, 3.0)));
                    }
                    _ => {}
                }
                files.push(staged(name, file.clone()));
                let part = part_of(&song.0, "take.wav");
                change(&part);
                let left = std::fs::read(&part).ok();
                if how == "first" {
                    files.push(staged("late.wav", tone(0.25, 2.0)));
                }
                let r = match how {
                    "one" | "noted" => files.remove(0).name_noted((how == "noted").then_some(&from)).map(|(f, _)| vec![f]),
                    _ => name_all(files),
                };
                refused_for(r, name, &case);
                if theirs {
                    kept.insert(0, part.file_name().unwrap().to_string_lossy().into_owned());
                }
                assert_eq!(assets(&song), kept, "{case}: nothing of the import, and what is somebody else's");
                if theirs {
                    assert_eq!(std::fs::read(&part).ok(), left, "{case}: as they left it");
                }
            }
        }
    }
}

// AGENT-53: the same as one import does it, from the first file read to the last: the first is
// changed while the last is copied.
#[test]
fn a_recording_that_changes_while_another_is_copied_refuses_the_import() {
    for (name, file) in kinds() {
        for (what, change, theirs) in TO_A_PART {
            let case = format!("{name}, {what}");
            let song = fixture("examples/first-song");
            let (dir, left) = (song.0.clone(), std::rc::Rc::new(std::cell::RefCell::new(None)));
            let seen = left.clone();
            let r = bring_while(&song, vec![bytes(name, file.clone()), bytes("late.wav", tone(0.25, 2.0))], move || {
                let part = part_of(&dir, "take.wav");
                change(&part);
                *seen.borrow_mut() = Some((part.clone(), std::fs::read(&part).ok()));
            });
            let (part, left) = left.borrow_mut().take().expect("it changed");
            refused_for(r, name, &case);
            let there = theirs.then(|| part.file_name().unwrap().to_string_lossy().into_owned());
            // No `assets/` at all, as before it, when nothing is in it.
            let is: Vec<String> = if theirs { assets(&song) } else { vec![] };
            assert_eq!(is, there.into_iter().collect::<Vec<_>>(), "{case}");
            assert_eq!(song.0.join("assets").exists(), theirs, "{case}");
            if theirs {
                assert_eq!(std::fs::read(&part).ok(), left, "{case}: as they left it");
            }
            let done = bring(&song.0, vec![bytes(name, file.clone())], &mut |_| {}).unwrap();
            assert_eq!(done[0].asset.as_str(), "take.wav", "{case}: the same import again brings it in");
            if theirs {
                assert_eq!(std::fs::read(&part).ok(), left, "{case}: nor does the next import take it");
            }
        }
    }
}

// AGENT-53: a part file that somebody moved elsewhere and left a link to is not at its place any
// more: a link is never named into the song, nor is the file it leads to taken away.
#[cfg(unix)]
#[test]
fn a_recording_moved_away_with_a_link_left_refuses_the_import() {
    let song = fixture("examples/first-song");
    let whole = tone(0.5, 1.0);
    let files = vec![stage(&song.0, bytes("take.wav", whole.clone()), &mut |_| {}).unwrap()];
    let (part, moved) = (part_of(&song.0, "take.wav"), song.0.join("moved.wav"));
    std::fs::rename(&part, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &part).unwrap();
    refused_for(name_all(files), "take.wav", "moved");
    assert_eq!(assets(&song), [part.file_name().unwrap().to_string_lossy().into_owned()]);
    assert_eq!(std::fs::read(&moved).unwrap(), whole);
}

// AGENT-53: whatever ends an import, only the part files it made go. One that somebody else put
// where a part was stays, with its bytes; the others' parts go.
#[test]
fn a_refused_import_leaves_somebody_elses_file_where_a_part_was() {
    let theirs = tone(2.0, 9.0);
    for (name, file) in kinds() {
        for ends in ["a file there changed", "a later file doesn't read", "a later file is damaged", "dropped"] {
            let case = format!("{name}, {ends}");
            let song = fixture("examples/first-song");
            let old = there_a_while(&song, "old.wav", &tone(0.25, 3.0));
            let staged = |n: &str, b: Vec<u8>| stage(&song.0, bytes(n, b), &mut |_| {});
            let files = vec![
                staged("again.wav", tone(0.25, 3.0)).unwrap(),
                staged(name, file.clone()).unwrap(),
                staged("late.wav", tone(0.25, 2.0)).unwrap(),
            ];
            let part = part_of(&song.0, "take.wav");
            replaced(&part);
            match ends {
                "a file there changed" => {
                    std::fs::OpenOptions::new().write(true).open(&old).unwrap().set_len(400).unwrap();
                    let why = name_all(files).expect_err(&case).to_string();
                    assert!(why.contains("assets/old.wav") && why.contains("changed"), "{case}: {why}");
                }
                "a later file doesn't read" => {
                    assert!(staged("notes.txt", b"no sound".to_vec()).is_err());
                    drop(files);
                }
                "a later file is damaged" => {
                    assert!(staged("cut.wav", cut(tone(0.5, 4.0))).is_err());
                    drop(files);
                }
                _ => drop(files),
            }
            assert_eq!(assets(&song), [part.file_name().unwrap().to_string_lossy().into_owned(), "old.wav".into()], "{case}");
            assert_eq!(std::fs::read(&part).unwrap(), theirs, "{case}: as they left it");
        }
    }
}

// AGENT-53: files with the same bytes in one import are one asset, and the later one's part goes: only
// if it is still the file the import made.
#[test]
fn a_recording_given_twice_never_takes_somebody_elses_file() {
    for (name, file) in kinds() {
        let song = fixture("examples/first-song");
        let staged = |n: &str| stage(&song.0, bytes(n, file.clone()), &mut |_| {}).unwrap();
        let ext = name.rsplit_once('.').unwrap().1;
        let twin = format!("twin.{ext}");
        let files = vec![staged(name), staged(&twin)];
        let part = part_of(&song.0, "twin.wav");
        replaced(&part);
        refused_for(name_all(files), &twin, name);
        assert_eq!(assets(&song), [part.file_name().unwrap().to_string_lossy().into_owned()], "{name}");
        assert_eq!(std::fs::read(&part).unwrap(), tone(2.0, 9.0), "{name}: as they left it");
    }
}

// AGENT-53: what an import says of its files is so of the files that are there: some the song had
// already, some new, some made from a FLAC or an AIFF, two of one name, two of the same bytes.
#[test]
fn what_an_import_says_is_so_of_the_files_that_are_there() {
    let song = fixture("examples/first-song");
    there_a_while(&song, "old.wav", &tone(0.75, 3.0));
    let stereo = wav_bytes(2, 44_100, 0.5, |i, c| 0.3 * (i as f32 * 0.02 + c as f32).sin());
    let done = bring(
        &song.0,
        vec![
            bytes("again.wav", tone(0.75, 3.0)),
            bytes("take.wav", tone(1.5, 1.0)),
            bytes("take.flac", flac("16bit-mono.flac")),
            bytes("choir.aiff", aiff("16bit-stereo.aiff")),
            bytes("take.wav", stereo.clone()),
            bytes("twin.wav", stereo),
        ],
        &mut |_| {},
    )
    .unwrap();
    let named: Vec<_> = done.iter().map(|f| (f.asset.as_str(), f.reused)).collect();
    let whole =
        [("old.wav", true), ("take.wav", false), ("take 2.wav", false), ("choir.wav", false), ("take 3.wav", false), ("take 3.wav", true)];
    assert_eq!(named, whole);
    for f in &done {
        let there = song.0.join("assets").join(f.asset.as_str());
        let wav = hound::WavReader::open(&there).unwrap();
        let seconds = wav.duration() as f64 / wav.spec().sample_rate as f64;
        assert_eq!((f.hash, f.rate, f.seconds), (m2_song::Sha::of_file(&there).unwrap(), wav.spec().sample_rate, seconds), "{f:?}");
    }
    let mut names = assets(&song);
    names.retain(|n| !n.ends_with(".json"));
    assert_eq!(names, ["choir.wav", "old.wav", "take 2.wav", "take 3.wav", "take.wav"], "and no part");
}

// AGENT-53: a new recording whose time alone changes (a backup, an indexer) comes in still, before the
// last look at it or during it.
#[test]
fn a_recording_that_is_only_touched_comes_in_still() {
    for (name, file) in kinds() {
        let song = fixture("examples/first-song");
        let files = vec![
            stage(&song.0, bytes(name, file.clone()), &mut |_| {}).unwrap(),
            stage(&song.0, bytes("late.wav", tone(0.25, 2.0)), &mut |_| {}).unwrap(),
        ];
        let part = part_of(&song.0, "take.wav");
        let whole = std::fs::read(&part).unwrap();
        touched(&part);
        let once = std::sync::atomic::AtomicBool::new(false);
        let at = part.clone();
        let _during = m2_song::WhileHashed::new(&part, move |read| {
            if read > 0 && !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                touched(&at);
            }
        });
        let done = name_all(files).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((done[0].asset.as_str(), done[0].hash), ("take.wav", m2_song::Sha::of(&whole)), "{name}");
        assert_eq!(std::fs::read(song.0.join("assets/take.wav")).unwrap(), whole, "{name}");
        assert!(!assets(&song).iter().any(|n| n.ends_with(".part")), "{name}: {:?}", assets(&song));
    }
}

// AGENT-53: a new recording somebody changes while it is read once more, behind where the reading has
// come to, is refused as well.
#[test]
fn a_recording_that_changes_while_it_is_checked_refuses_the_import() {
    for (what, change, theirs) in TO_A_PART {
        let song = fixture("examples/first-song");
        let staged = |n: &str, b: Vec<u8>| stage(&song.0, bytes(n, b), &mut |_| {}).unwrap();
        let files = vec![staged("take.wav", tone(3.0, 1.0)), staged("late.wav", tone(3.0, 2.0))];
        let (take, late) = (part_of(&song.0, "take.wav"), part_of(&song.0, "late.wav"));
        let once = std::sync::atomic::AtomicBool::new(false);
        let at = take.clone();
        // As the one after it is read: the first was read already.
        let _during = m2_song::WhileHashed::new(&late, move |read| {
            if read > 100_000 && !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                change(&at);
            }
        });
        // Touched, so it is read again however long the staging took.
        touched(&late);
        refused_for(name_all(files), "take.wav", what);
        let kept: Vec<String> = theirs.then(|| take.file_name().unwrap().to_string_lossy().into_owned()).into_iter().collect();
        assert_eq!(assets(&song), kept, "{what}");
    }
}

// AGENT-53: a new recording somebody writes to all the time is not read for ever.
#[test]
fn a_recording_that_never_stands_still_refuses_the_import() {
    let song = fixture("examples/first-song");
    let files = vec![stage(&song.0, bytes("take.wav", tone(3.0, 1.0)), &mut |_| {}).unwrap()];
    let part = part_of(&song.0, "take.wav");
    let read = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (at, count) = (part.clone(), read.clone());
    let _during = m2_song::WhileHashed::new(&part, move |read| {
        if read == 131_072 {
            touched(&at);
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    });
    touched(&part);
    let why = refusal(name_all(files).map(|done| panic!("it never stood still: {done:?}")));
    assert!(why.starts_with("take.wav") && why.contains("kept changing") && why.contains("nothing came in"), "{why}");
    assert_eq!(read.load(std::sync::atomic::Ordering::SeqCst), 3, "read so often, and no more");
    assert!(assets(&song).is_empty(), "{:?}", assets(&song));
}

// AGENT-53: the same while the recording itself is still being copied, written as a WAV or decoded: a
// good file in its place is not named for it, and a damaged one is not taken for it, nor away.
#[test]
fn a_recording_replaced_while_it_is_staged_refuses_the_import() {
    for (name, file) in kinds() {
        for (what, other) in [("a good file", tone(2.0, 9.0)), ("a damaged file", cut(tone(2.0, 9.0))), ("no recording", b"notes".to_vec())]
        {
            let case = format!("{name}, {what}");
            let song = fixture("examples/first-song");
            let theirs = other.clone();
            DURING.with(|d| *d.borrow_mut() = Some(Box::new(move |part: &Path| move_over(part, theirs.clone()))));
            // By the staging itself: the app keeps what it drew of the audio, by its hash, from then on.
            let r = stage(&song.0, bytes(name, file.clone()), &mut |_| {}).map(|f| vec![f.file().clone()]);
            DURING.with(|d| *d.borrow_mut() = None);
            refused_for(r, name, &case);
            assert_eq!(assets(&song).len(), 1, "{case}: {:?}", assets(&song));
            assert_eq!(std::fs::read(part_of(&song.0, "take.wav")).unwrap(), other, "{case}: as they left it");
        }
    }
}

// AGENT-53: a pipe put where a copy is being made is not opened, which would wait for ever for
// somebody to write to it: the import is refused.
#[cfg(unix)]
#[test]
fn a_pipe_where_a_recording_is_staged_refuses_the_import() {
    for (name, file) in kinds() {
        let song = fixture("examples/first-song");
        let (dir, (done, ended)) = (song.0.clone(), std::sync::mpsc::channel());
        std::thread::spawn(move || {
            DURING.with(|d| {
                *d.borrow_mut() = Some(Box::new(|part: &Path| {
                    std::fs::remove_file(part).unwrap();
                    assert!(std::process::Command::new("mkfifo").arg(part).status().unwrap().success());
                }))
            });
            done.send(bring(&dir, vec![bytes(name, file)], &mut |_| {})).unwrap();
        });
        let r = ended.recv_timeout(std::time::Duration::from_secs(20)).unwrap_or_else(|e| panic!("{name}: it waits for the pipe ({e})"));
        refused_for(r, name, name);
        assert_eq!(assets(&song).len(), 1, "{name}: the pipe is as they left it");
    }
}

// AGENT-53: listing the names that are taken takes a while in a folder of thousands, so it comes
// before the last look, not after it: a file that changes while they are listed, one the song has or
// a new one's copy, refuses them all.
#[test]
fn a_file_that_changes_while_the_names_are_listed_refuses_the_import() {
    for (what, is_new) in [("a file there", false), ("a copy", true)] {
        let song = fixture("examples/first-song");
        let old = there_a_while(&song, "old.wav", &tone(0.5, 1.0));
        let files = vec![
            stage(&song.0, bytes("late.wav", tone(0.25, 3.0)), &mut |_| {}).unwrap(),
            stage(&song.0, bytes("take.wav", tone(0.5, if is_new { 2.0 } else { 1.0 })), &mut |_| {}).unwrap(),
        ];
        let at = if is_new { part_of(&song.0, "take.wav") } else { old };
        let (changed, once) = (at.clone(), std::cell::Cell::new(true));
        LISTED.with(|l| {
            *l.borrow_mut() = Some(Box::new(move |_: &Path| {
                if once.take() {
                    replaced(&changed)
                }
            }))
        });
        let r = name_all(files);
        LISTED.with(|l| *l.borrow_mut() = None);
        refused_for(r, "take.wav", what);
        assert_eq!(std::fs::read(&at).unwrap(), tone(2.0, 9.0), "{what}: as they left it");
        assert!(!song.0.join("assets/late.wav").exists() && !song.0.join("assets/take.wav").exists(), "{what}: {:?}", assets(&song));
    }
}

// AGENT-53, D2: the part a killed import left is swept by the next; a file somebody moved to its name
// isn't, though nobody holds it either.
#[test]
fn a_dead_imports_part_is_swept_and_not_somebody_elses_file_there() {
    for (what, other) in [("its own", None), ("another's", Some(tone(2.0, 9.0)))] {
        let song = fixture("examples/first-song");
        let staged = stage(&song.0, bytes("take.wav", tone(0.5, 1.0)), &mut |_| {}).unwrap();
        let named = part_of(&song.0, "take.wav").to_string_lossy().into_owned();
        drop(staged);
        // As a killed import leaves it: a file under the name that says it is that file, which nobody
        // holds. (Not the one just dropped: a program that another test starts holds its lock too,
        // until it runs.)
        let dead = song.0.join("dead");
        std::fs::write(&dead, tone(0.5, 1.0)).unwrap();
        let id = m2_os::fs::file_id_of(&File::open(&dead).unwrap()).unwrap();
        let part = PathBuf::from(format!("{}.f{}.part", named.rsplit_once(".f").unwrap().0, id.index()));
        std::fs::rename(&dead, &part).unwrap();
        if let Some(other) = &other {
            move_over(&part, other.clone());
        }
        let next = bring(&song.0, vec![bytes("next.wav", tone(0.25, 2.0))], &mut |_| {}).unwrap();
        assert_eq!(next[0].asset.as_str(), "next.wav");
        assert_eq!(std::fs::read(&part).ok(), other, "{what}");
        assert_eq!(assets(&song).len(), 1 + usize::from(other.is_some()), "{what}: {:?}", assets(&song));
    }
}

// AGENT-53: past the last look, a file that is no longer the import's own is still not given an
// asset's name, nor taken away: the import ends there, and says so.
#[test]
fn somebody_elses_file_where_a_part_was_is_never_named() {
    let theirs = tone(2.0, 9.0);
    for (name, file) in kinds() {
        let song = fixture("examples/first-song");
        let files = vec![
            stage(&song.0, bytes("early.wav", tone(0.25, 2.0)), &mut |_| {}).unwrap(),
            stage(&song.0, bytes(name, file), &mut |_| {}).unwrap(),
            stage(&song.0, bytes("late.wav", tone(0.25, 3.0)), &mut |_| {}).unwrap(),
        ];
        let part = part_of(&song.0, "take.wav");
        let at = part.clone();
        NAMING.with(|n| {
            *n.borrow_mut() = Some(Box::new(move |p: &Path| {
                if p == at {
                    replaced(p);
                }
            }))
        });
        let r = name_all(files);
        NAMING.with(|n| *n.borrow_mut() = None);
        let why = r.expect_err(name).to_string();
        assert!(why.contains(&format!("couldn't bring {name} in")), "{why}");
        assert!(why.contains("; one file came in before it, as assets/early.wav"), "{why}");
        let mut there = [part.file_name().unwrap().to_string_lossy().into_owned(), "early.wav".into()];
        there.sort();
        assert_eq!(assets(&song), there, "{name}");
        assert_eq!(std::fs::read(&part).unwrap(), theirs, "{name}: as they left it");
    }
}

// AGENT-53: a file another takes the place of while it is imported comes in as one of them, whole:
// its seconds and its rate are of the bytes its hash is of. It is a pipe as it is first opened, so
// the other one is there from the second time on.
#[cfg(unix)]
#[test]
fn what_is_said_of_a_file_is_of_the_bytes_that_came_in() {
    let (long, short) = (tone(3.0, 1.0), tone(0.25, 2.0));
    for there in [None, Some(&short), Some(&long)] {
        let song = fixture("examples/first-song");
        if let Some(there) = there {
            song.write("assets/old.wav", there);
        }
        let (take, next) = (song.0.join("take.wav"), song.0.join("next.wav"));
        assert!(std::process::Command::new("mkfifo").arg(&take).status().unwrap().success());
        std::fs::write(&next, &short).unwrap();
        let done = std::thread::scope(|t| {
            t.spawn(|| {
                // Opened no sooner than the import opens it.
                let mut to = std::fs::OpenOptions::new().write(true).open(&take).unwrap();
                std::fs::rename(&next, &take).unwrap();
                // Its reader may have all it wants, and close, before the end.
                let _ = std::io::Write::write_all(&mut to, &long);
            });
            bring(&song.0, vec![Source::Path(take.clone())], &mut |_| {}).unwrap().remove(0)
        });
        let came = std::fs::read(song.0.join("assets").join(done.asset.as_str())).unwrap();
        let seconds = if came == long { 3.0 } else { 0.25 };
        assert_eq!((done.hash, done.seconds), (m2_song::Sha::of(&came), seconds), "{done:?}");
    }
}

// AGENT-53: the disk failing between two names says which file, and what came in before it; what
// didn't is gone.
#[test]
fn a_name_the_disk_refuses_says_what_came_in_before_it() {
    let song = fixture("examples/first-song");
    let staged: Vec<Staged> = ["a.wav", "b.wav", "c.wav"]
        .iter()
        .zip(1..)
        .map(|(n, i)| stage(&song.0, bytes(n, tone(0.25, i as f32)), &mut |_| {}).unwrap())
        .collect();
    // Past the last look, which would find it gone before one is named.
    let b = part_of(&song.0, "b.wav");
    NAMING.with(|n| {
        *n.borrow_mut() = Some(Box::new(move |part: &Path| {
            if part == b {
                std::fs::remove_file(part).unwrap()
            }
        }))
    });
    let named = name_all(staged);
    NAMING.with(|n| *n.borrow_mut() = None);
    let why = named.unwrap_err().to_string();
    assert!(why.contains("couldn't bring b.wav in"), "{why}");
    assert!(why.contains("; one file came in before it, as assets/a.wav"), "{why}");
    assert_eq!(assets(&song), ["a.wav"], "c.wav's part is gone");
}

// AGENT-53: what an import says of a file, for a program to read: what a Sampler's `regions` name.
#[test]
fn an_imported_file_says_its_asset_and_hash_as_json() {
    let song = fixture("examples/first-song");
    let wav = tone(0.25, 1.0);
    let done = bring(&song.0, vec![bytes("Sax C4.WAV", wav.clone())], &mut |_| {}).unwrap();
    assert_eq!(
        done[0].json(),
        json!({
            "name": "Sax C4.WAV",
            "asset": "Sax C4.wav",
            "path": "assets/Sax C4.wav",
            "sha256": m2_song::Sha::of(&wav).hex(),
            "seconds": 0.25,
            "rate": 48_000,
            "reused": false,
        })
    );
}
