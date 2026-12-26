//! The shared match (AGENT-52): its numbers, every reason it can't, what is left of a change, the
//! two sides of a small song and of two files, and what a measurement may be used for.

use std::io::Cursor;
use std::sync::atomic::AtomicUsize;

use m2_session::Session;
use m2_song::Tx;
use serde_json::{Value, json};

use super::*;
use crate::listen::Named;
use crate::testing::{Fixture, MANIFEST};

const SR: u32 = 48_000;
const NAMES: [&str; 2] = ["Before", "After"];
const FAIR: Options = Options { target: None, ceiling: None };

/// A side that reads `lufs` and `true_peak`.
fn side(lufs: f64, true_peak: f64) -> Measures {
    // One block at that loudness: BS.1770 reads a mean power `z` as -0.691 + 10 log10(z).
    let blocks = Blocks(vec![10f64.powf((lufs + 0.691) / 10.0)]);
    Measures { lufs: Some(lufs), blocks, true_peak: Some(true_peak), ..Measures::default() }
}

/// `seconds` of a sine of `hz` with its peak at `dbfs`, the same on both sides.
fn sine(hz: f64, dbfs: f64, seconds: f64) -> Sound {
    let a = 10f64.powf(dbfs / 20.0);
    let n = (seconds * SR as f64).round() as usize;
    let at = |i: usize| (a * (std::f64::consts::TAU * hz * i as f64 / SR as f64).sin()) as f32;
    Sound { rate: SR, frames: (0..n).map(|i| [at(i); 2]).collect() }
}

/// `sound` measured, as a listen measures a mix.
fn read(sound: &Sound) -> Measures {
    let [l, r] = [0, 1].map(|c| sound.frames.iter().map(|f| f[c]).collect::<Vec<_>>());
    let mut m = Meter::new(sound.rate, Wants::default());
    m.push(&l, &r);
    m.measures()
}

/// The match of two sounds by what they measure, and what is left of them.
fn left_of(a: &Sound, b: &Sound) -> (Match, f64) {
    let seconds = [a, b].map(|s| s.frames.len() as f64 / s.rate as f64);
    let m = matched([&read(a), &read(b)], seconds, &FAIR).unwrap();
    (m, left_over([a, b], &m).unwrap())
}

// ---------------------------------------------------------------- the match, numbers alone

// AGENT-52: the design note's real pair, at -13.8 LUFS / -1.7 dBTP and -12.7 / -1.4. The quieter
// side stays as it is; asked for -15 LUFS under -1 dBTP, both turn down to it.
#[test]
fn the_notes_real_pair_gets_the_notes_gains() {
    let (a, b) = (side(-13.8, -1.7), side(-12.7, -1.4));
    let m = matched([&a, &b], [14.5; 2], &FAIR).unwrap();
    assert_eq!((m.target, m.gains), (-13.8, [0.0, -1.1]));
    assert_eq!((m.same, m.short), (false, false));
    let asked = Options { target: Some(-15.0), ceiling: Some(-1.0) };
    let m = matched([&a, &b], [14.5; 2], &asked).unwrap();
    assert_eq!((m.target, m.gains), (-15.0, [-1.2, -2.3]));
}

// AGENT-52: over sides of every loudness and peak, asked for anything: no gain is above 0 dB, no
// side is over what was asked, and both end within a hundredth of each other. Asked for less than
// the meter reads, there is no match.
#[test]
fn no_gain_is_ever_above_0_db_and_nothing_asked_is_passed() {
    let levels = [-60.0, -31.337, -14.05, -13.996, -9.3, 1.2];
    let peaks = [-50.0, -6.021, -0.004, 0.0, 3.7];
    let asks = [None, Some(-70.0), Some(-15.0), Some(-1.0), Some(0.0), Some(40.0)];
    for la in levels {
        for lb in levels {
            for (pa, pb) in peaks.into_iter().flat_map(|a| peaks.map(|b| (a, b))) {
                for (target, ceiling) in asks.into_iter().flat_map(|t| asks.map(|c| (t, c))) {
                    let case = format!("{la} / {pa} and {lb} / {pb}, asked for {target:?} and {ceiling:?}");
                    let m = matched([&side(la, pa), &side(lb, pb)], [8.0; 2], &Options { target, ceiling });
                    let most = |l: f64, p: f64| l.min(target.unwrap_or(l)).min(l + ceiling.unwrap_or(p) - p);
                    if most(la, pa).min(most(lb, pb)) <= -70.0 {
                        assert!(matches!(m, Err(Why::TurnedUnder(_))), "{case}: {m:?}");
                        continue;
                    }
                    let m = m.unwrap();
                    let after = [la + m.gains[0], lb + m.gains[1]];
                    for ((gain, lufs), peak) in m.gains.into_iter().zip(after).zip([pa, pb]) {
                        assert!(gain <= 0.0 && gain.is_finite() && !(gain == 0.0 && gain.is_sign_negative()), "{case}: a gain of {gain}");
                        assert!(target.is_none_or(|t| lufs <= t + 1e-5), "{case}: {lufs} LUFS after its gain");
                        assert!(ceiling.is_none_or(|c| peak + gain <= c + 1e-5), "{case}: a peak of {} after its gain", peak + gain);
                    }
                    assert!(m.same || (after[0] - after[1]).abs() < 0.011, "{case}: {after:?} LUFS after the gains");
                }
            }
        }
    }
}

// AGENT-52: a side the meter has no number for gives no gain, and says which side and why.
#[test]
fn a_side_with_no_number_gives_no_gain_and_the_reason() {
    let song = sine(1000.0, -14.0, 4.0);
    let mut broken = song.clone();
    broken.frames[100][1] = f32::NAN;
    broken.frames[200] = [f32::INFINITY; 2];
    let quiet = sine(1000.0, -80.0, 4.0);
    let cases = [
        (Sound { rate: SR, frames: vec![[0.0; 2]; 4 * SR as usize] }, "is silent here"),
        (sine(1000.0, -14.0, 0.3), "is too short here to measure: under 0.4 s"),
        (quiet.clone(), "is too quiet here to measure: all of it is under -70 LUFS"),
        (broken.clone(), "has 3 samples here that aren't numbers"),
    ];
    let seconds = |s: &Sound| s.frames.len() as f64 / s.rate as f64;
    for (bad, words) in &cases {
        for (sides, name) in [([bad, &song], "Before"), ([&song, bad], "After")] {
            let why = matched([&read(sides[0]), &read(sides[1])], sides.map(seconds), &FAIR).unwrap_err();
            assert_eq!(why.words(NAMES), format!("{name} {words}"));
        }
    }
    // A broken number is said before a quiet side is: the numbers of neither can be trusted.
    let why = matched([&read(&quiet), &read(&broken)], [4.0; 2], &FAIR).unwrap_err();
    assert_eq!(why, Why::Broken(1, 3));
    // A loudness that isn't a number is none, whatever made it.
    let odd = Measures { lufs: Some(f64::NAN), ..side(0.0, 0.0) };
    assert_eq!(matched([&odd, &side(-14.0, -1.0)], [4.0; 2], &FAIR), Err(Why::TooQuiet(0)));
}

// AGENT-52: sides under 0.2 dB apart are left alone, and said to be the same loudness; a match
// asked lower than both still turns both down.
#[test]
fn under_a_fifth_of_a_db_apart_is_the_same_loudness() {
    let near = matched([&side(-13.81, -1.0), &side(-14.0, -1.0)], [8.0; 2], &FAIR).unwrap();
    assert_eq!((near.gains, near.same), ([0.0, 0.0], true));
    let apart = matched([&side(-13.79, -1.0), &side(-14.0, -1.0)], [8.0; 2], &FAIR).unwrap();
    assert_eq!((apart.gains, apart.same), ([-0.21, 0.0], false));
    let lower = Options { target: Some(-15.0), ceiling: None };
    let asked = matched([&side(-13.9, -1.0), &side(-14.0, -1.0)], [8.0; 2], &lower).unwrap();
    assert_eq!((asked.gains, asked.same), ([-1.1, -1.0], true));
}

// AGENT-52: what is asked holds of two sides at the same loudness too: when the louder one is over
// the ceiling or the target as it is, they are matched as any two are.
#[test]
fn the_same_loudness_still_keeps_what_is_asked() {
    let asked = |target, ceiling| Options { target, ceiling };
    let under = asked(None, Some(-1.0));
    // (the sides as LUFS and dBTP, what is asked, the gains)
    let cases = [
        ("the louder one is over the ceiling", [(-1.08, -1.08), (-0.92, -0.92)], under, [0.0, -0.16]),
        ("the quieter one is", [(-14.1, -0.9), (-14.0, -3.0)], under, [-0.1, -0.2]),
        ("both are", [(-14.1, -0.5), (-14.0, -0.8)], under, [-0.5, -0.6]),
        ("neither is", [(-14.1, -1.0), (-14.0, -1.2)], under, [0.0, 0.0]),
        ("the target is between them", [(-14.1, -3.0), (-14.0, -3.0)], asked(Some(-14.05), None), [0.0, -0.1]),
        ("neither is over the target", [(-14.1, -3.0), (-14.0, -3.0)], asked(Some(-14.0), None), [0.0, 0.0]),
        ("under the target, over the ceiling", [(-15.2, -3.0), (-15.1, -0.95)], asked(Some(-15.0), Some(-1.0)), [0.0, -0.1]),
        ("over both", [(-14.1, -0.5), (-14.0, -0.8)], asked(Some(-15.0), Some(-1.0)), [-0.9, -1.0]),
        ("nothing is asked, and one is over 0 dBTP", [(-14.1, 0.4), (-14.0, 0.7)], FAIR, [0.0, 0.0]),
    ];
    for (what, [a, b], options, gains) in cases {
        for (sides, gains) in [([a, b], gains), ([b, a], [gains[1], gains[0]])] {
            let [x, y] = sides.map(|(lufs, true_peak)| side(lufs, true_peak));
            let m = matched([&x, &y], [8.0; 2], &options).unwrap();
            assert_eq!((m.gains, m.same), (gains, true), "{what}: {sides:?}");
        }
    }
    // Exactly a fifth of a dB apart isn't under it.
    let m = matched([&side(-0.2, -9.0), &side(0.0, -9.0)], [8.0; 2], &FAIR).unwrap();
    assert_eq!((m.gains, m.same), ([0.0, -0.2], false));
}

// AGENT-52: from no difference to a little over a fifth of a dB, and with a peak from a little under
// the ceiling to a little over it, no side ends over the ceiling and no gain is above 0 dB.
#[test]
fn no_two_close_sides_pass_the_ceiling() {
    let options = Options { target: None, ceiling: Some(-1.0) };
    for apart in 0..=22 {
        for (pa, pb) in (-12..=12).flat_map(|a| (-12..=12).map(move |b| (a, b))) {
            let [pa, pb] = [pa, pb].map(|p| -1.0 + p as f64 / 50.0);
            let (a, b) = (side(-14.0 - apart as f64 / 100.0, pa), side(-14.0, pb));
            let m = matched([&a, &b], [8.0; 2], &options).unwrap();
            let case = format!("{apart} hundredths apart, peaks of {pa} and {pb}: {:?}", m.gains);
            assert!(m.gains.iter().all(|&g| g <= 0.0), "{case}");
            assert!(pa + m.gains[0] <= -1.0 + 1e-5 && pb + m.gains[1] <= -1.0 + 1e-5, "{case}");
        }
    }
}

// AGENT-52: a side under 3 s is matched, roughly.
#[test]
fn a_side_under_3_seconds_is_a_rough_match() {
    let sides = [&side(-13.8, -1.7), &side(-12.7, -1.4)];
    for (seconds, short) in [([2.9, 2.9], true), ([14.5, 2.9], true), ([3.0, 3.0], false)] {
        let m = matched(sides, seconds, &FAIR).unwrap();
        assert_eq!((m.gains, m.short), ([0.0, -1.1], short), "{seconds:?} s");
    }
}

// ---------------------------------------------------------------- what is left of a change

// AGENT-52: a change that only turned the song up leaves almost nothing once matched; the same
// sound leaves nothing; another sound leaves nearly all of itself. In either order the same.
#[test]
fn what_is_left_tells_a_louder_song_from_another_one() {
    let song = sine(1000.0, -14.0, 4.0);
    let (m, left) = left_of(&song, &sine(1000.0, -12.0, 4.0));
    assert!(!m.same && left < ONLY_VOLUME, "2 dB louder: {left:.1} dB under the song");
    let (m, left) = left_of(&song, &song);
    assert!(m.same && left == NOTHING, "the same sound: {left:.1}");
    let other = sine(700.0, -12.0, 4.0);
    let ((_, ab), (_, ba)) = (left_of(&song, &other), left_of(&other, &song));
    assert!((ab - 3.0).abs() < 0.2, "two sines that share nothing add up to 3 dB over either: {ab:.1}");
    assert!((ab - ba).abs() < 1e-6, "{ab} one way round, {ba} the other");
}

// AGENT-52: a second of one new sound in ten is a change, not only volume: what is left is read
// where it is loud, as the meter reads a song, not thinned out over the bars it isn't in.
#[test]
fn one_new_sound_in_a_long_range_is_not_only_volume() {
    let song = sine(1000.0, -14.0, 10.0);
    let mut busier = sine(1000.0, -12.0, 10.0);
    let tick = sine(3000.0, -45.0, 0.5);
    for (f, t) in busier.frames[SR as usize..].iter_mut().zip(&tick.frames) {
        *f = [f[0] + t[0], f[1] + t[1]];
    }
    let (_, left) = left_of(&song, &busier);
    assert!(left > ONLY_VOLUME, "{left:.1} dB under the song");
}

// ---------------------------------------------------------------- the pair

/// A small song: one sine, all the way through, at 120 beats a minute. Its mixer has no master, so
/// a louder track is a louder song and nothing else.
fn small_song() -> Fixture {
    let f = Fixture::new();
    f.write("music2.toml", MANIFEST);
    f.write("data/arrangement.json", r#"{"tempo": [{"beat": 0, "bpm": 120}], "meter": []}"#);
    f.write(
        "song.ts",
        "import { song, db } from \"@m2/core\";\nimport { mixer } from \"std/mix\";\nimport bass from \"./tracks/bass\";\n\n\
         export default song(() => mixer({ bass: { in: bass.out, db: db(-6) } }));\n",
    );
    f.write(
        "tracks/bass.ts",
        "import { db, track } from \"@m2/core\";\nimport { gain, osc } from \"std/dsp\";\n\n\
         export default track(\"bass\", { name: \"Bass\" }, () => gain(osc.sine(220), db(-8)));\n",
    );
    f
}

/// The song in `s` with `was` in `file` written as `now`, checked and written nowhere.
fn changed(s: &mut Session, f: &Fixture, file: &str, was: &str, now: &str) -> Arc<Revision> {
    let text = f.read(file);
    let start = text.find(was).unwrap();
    let tx = Tx::from_json(&json!({"id": "tx-test", "base": {file: Sha::of(text.as_bytes()).prefixed()}, "label": [was, now],
        "ops": [{"op": "text_edit", "file": file, "edits": [{"start": start, "end": start + was.len(), "expected": was, "text": now}]}],
        "expect": {"confined": {"ranges": {file: "whole"}}}}))
    .unwrap();
    Arc::new(s.check(&tx).unwrap_or_else(|r| panic!("{r}")).candidate().duplicate())
}

/// Bars `a` to `b`, as `--bars` names them.
fn bars(a: u64, b: u64) -> Range {
    Range { bars: (a, b), beats: ((a - 1) as f64 * 4.0, b as f64 * 4.0), named: Named::Bars }
}

/// Before and after `after` over bars 5 and 6.
fn song_pair(s: &Session, after: Arc<Revision>, overlays: Option<Overlaid>) -> Pair {
    let revs = [s.accepted_arc(), after];
    let sides = Sides::Song { revs, packages: &s.packages, range: bars(5, 6), overlays, threads: Threads::Exactly(1) };
    pair(sides, NAMES, &FAIR, &AtomicBool::new(false)).unwrap()
}

// AGENT-52: a song and its change over the same bars: each side's own numbers, the gain and what
// it reads after it apart from them, and that the change was only volume. The sound is as it is.
#[test]
fn a_pair_of_a_song_and_a_louder_one_is_matched_and_only_louder() {
    let f = small_song();
    let mut s = f.open();
    let louder = changed(&mut s, &f, "song.ts", "db(-6)", "db(-4)");
    let Pair { compared: c, sounds } = song_pair(&s, louder, None);
    assert_eq!(c.bars, Some((5, 6)));
    let (a, b) = (c.a.own.lufs.unwrap(), c.b.own.lufs.unwrap());
    assert!((b - a - 2.0).abs() < 0.01, "After reads 2 dB louder: {a} and {b}");
    let gains = c.gains();
    assert!(gains[0] == 0.0 && (gains[1] + 2.0).abs() < 0.011, "{gains:?}");
    assert_eq!([c.a.gain, c.b.gain], gains.map(Some));
    let after = c.b.matched.unwrap();
    assert!((after.lufs.unwrap() - a).abs() < 0.011 && (after.true_peak.unwrap() - c.b.own.true_peak.unwrap() - gains[1]).abs() < 1e-9);
    assert_eq!(c.says, ["Only louder: 2.0 dB"]);
    assert!(c.left_over.unwrap() < ONLY_VOLUME && c.why.is_none() && c.moved.is_none());
    assert!(c.approximate.as_ref().unwrap().contains("it played from bar 3"), "{:?}", c.approximate);
    // Two bars of 2 s, and each side reads what it was said to: no gain is in it. (The pair's meter
    // hears a second before the range too, this one doesn't: a thousandth apart.)
    for (sound, side) in sounds.iter().zip([c.a, c.b]) {
        assert_eq!((sound.rate, sound.frames.len()), (SR, 4 * SR as usize));
        assert!((read(sound).lufs.unwrap() - side.own.lufs.unwrap()).abs() < 1e-3);
    }
    // The other way round it is quieter, by as much.
    let quieter = changed(&mut s, &f, "song.ts", "db(-6)", "db(-8)");
    assert_eq!(song_pair(&s, quieter, None).compared.says, ["Only quieter: 2.0 dB"]);
}

// AGENT-52: the song against itself is the same loudness, and against another tempo is matched
// over the same bars, each at its own seconds, and says they moved.
#[test]
fn a_pair_says_the_same_song_and_moved_bars() {
    let f = small_song();
    let mut s = f.open();
    let same = song_pair(&s, s.accepted_arc(), None);
    assert_eq!((same.compared.gains(), same.compared.left_over), ([0.0; 2], Some(NOTHING)));
    assert_eq!(same.compared.says, ["Same loudness"]);
    assert!(same.sounds[0] == same.sounds[1], "the same bits");
    let slower = changed(&mut s, &f, "data/arrangement.json", "120", "60");
    let Pair { compared: c, sounds } = song_pair(&s, slower, None);
    assert_eq!(sounds.map(|s| s.frames.len()), [4 * SR as usize, 8 * SR as usize]);
    assert!(c.matched.is_some() && c.moved.as_ref().unwrap().contains("tempo or meter"), "{c:?}");
    assert_eq!(c.left_over, None, "nothing lines up to take one from the other");
}

// AGENT-52, MON-3: with what is muted, as it is heard. All of it muted, there is nothing to match.
#[test]
fn a_pair_as_heard_with_all_of_it_muted_says_it_is_silent() {
    let f = small_song();
    let s = f.open();
    let muted: Overlaid = Arc::new(|rev: &Revision| vec![0.0; rev.compiled.flat.overlays.len()]);
    let c = song_pair(&s, s.accepted_arc(), Some(muted)).compared;
    assert_eq!((c.matched, c.gains(), c.left_over), (None, [0.0; 2], None));
    assert_eq!(c.why.as_deref(), Some("Before is silent here"));
    assert!([c.a, c.b].iter().all(|s| s.gain.is_none() && s.matched.is_none()), "{c:?}");
}

// A window that closes stops the measuring: at once before a side, and within a block of one.
#[test]
fn a_stopped_pair_gives_nothing() {
    let f = small_song();
    let s = f.open();
    let asked = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let on = |stop: &AtomicBool, overlays: Option<Overlaid>| {
        let revs = [s.accepted_arc(), s.accepted_arc()];
        let sides = Sides::Song { revs, packages: &s.packages, range: bars(1, 8), overlays, threads: Threads::Exactly(1) };
        pair(sides, NAMES, &FAIR, stop).err().unwrap().to_string()
    };
    assert_eq!(on(&AtomicBool::new(true), None), "the compare was stopped");
    // Stopped while the first side renders: the second is never begun.
    let (n, now) = (asked.clone(), stop.clone());
    let overlays: Overlaid = Arc::new(move |rev: &Revision| {
        n.fetch_add(1, Ordering::Relaxed);
        now.store(true, Ordering::Relaxed);
        vec![1.0; rev.compiled.flat.overlays.len()]
    });
    assert_eq!(on(&stop, Some(overlays)), "the compare was stopped");
    assert_eq!(asked.load(Ordering::Relaxed), 1, "sides begun");
}

/// `sound` as a WAV of 32-bit floats at `name` in `f`, on `channels`.
fn wav(f: &Fixture, name: &str, sound: &Sound, channels: u16) -> PathBuf {
    let spec = hound::WavSpec { channels, sample_rate: sound.rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut bytes = Cursor::new(vec![]);
    let mut w = hound::WavWriter::new(&mut bytes, spec).unwrap();
    for frame in &sound.frames {
        frame[..channels as usize].iter().for_each(|&s| w.write_sample(s).unwrap());
    }
    w.finalize().unwrap();
    f.write(name, bytes.into_inner());
    f.0.join(name)
}

// AGENT-52: two files, each whole and at its own rate, a mono one on both sides: matched as a
// song's sides are, clipping said, and nothing about bars.
#[test]
fn two_files_are_matched_each_whole() {
    let f = Fixture::new();
    let one = sine(1000.0, -14.0, 4.0);
    // 1 kHz too, at its own rate.
    let loud = Sound { rate: 44_100, frames: sine(1000.0 * 48.0 / 44.1, 2.0, 2.0).frames };
    let files = [wav(&f, "one.wav", &one, 1), wav(&f, "loud.wav", &loud, 2)];
    let Pair { compared: c, sounds } = pair(Sides::Files(files.clone()), ["one.wav", "loud.wav"], &FAIR, &AtomicBool::new(false)).unwrap();
    assert!(sounds == [one, loud], "as they are, whole");
    assert_eq!((c.bars, &c.approximate, &c.moved, c.left_over), (None, &None, &None, None));
    let gains = c.gains();
    assert!(gains[0] == 0.0 && (gains[1] + 16.0).abs() < 0.1, "{gains:?}");
    assert_eq!(c.says.len(), 2, "{:?}", c.says);
    assert_eq!(c.says[0], "Short: a rough match");
    assert!(
        c.says[1].starts_with("loud.wav has ") && c.says[1].ends_with(" samples over 0 dBFS: played as it is, it clips"),
        "{:?}",
        c.says
    );
    // A file that isn't there says which.
    let gone = [files[0].clone(), f.0.join("gone.wav")];
    let e = pair(Sides::Files(gone), ["one.wav", "gone.wav"], &FAIR, &AtomicBool::new(false)).err().unwrap();
    assert!(format!("{e:#}").contains("gone.wav"), "{e:#}");
}

/// Both sides of `p` written at their gains and read again from the files, as `m2 listen` reads one.
fn written_again(f: &Fixture, p: &Pair) -> [Measures; 2] {
    [0, 1].map(|i| {
        let mut bytes = Cursor::new(vec![]);
        p.sounds[i].write(&mut bytes, p.compared.gains()[i]).unwrap();
        let name = format!("written-{i}.wav");
        f.write(&name, bytes.into_inner());
        listen::measure(&m2_runtime::decode::load(&f.0.join(name)).unwrap(), false).0
    })
}

// AGENT-52: two files under a fifth of a dB apart, the louder one over the ceiling asked for: the
// files written are under it, whichever comes first. With none asked they are written as they are.
#[test]
fn two_close_files_are_written_under_the_ceiling() {
    let f = Fixture::new();
    let quieter = wav(&f, "a.wav", &sine(1000.0, -1.08, 8.0), 2);
    let louder = wav(&f, "b.wav", &sine(1000.0, -0.92, 8.0), 2);
    let ceiling = Options { target: None, ceiling: Some(-1.0) };
    for files in [[&quieter, &louder], [&louder, &quieter]] {
        let made = |options| pair(Sides::Files(files.map(PathBuf::clone)), NAMES, options, &AtomicBool::new(false)).unwrap();
        let p = made(&ceiling);
        assert!(p.compared.gains().iter().all(|&g| g <= 0.0), "{:?}", p.compared.gains());
        let read = written_again(&f, &p);
        for m in &read {
            assert!(m.true_peak.unwrap() <= -1.0 + 1e-5, "{:?} dBTP written, at gains of {:?}", m.true_peak, p.compared.gains());
        }
        let lufs = [0, 1].map(|i| read[i].lufs.unwrap());
        assert!((lufs[0] - lufs[1]).abs() < SAME, "{lufs:?} LUFS written");
        assert_eq!(made(&FAIR).compared.gains(), [0.0; 2], "with no ceiling, the same loudness is left alone");
    }
}

/// `parts` one after the other: each a level in dBFS and its seconds, of one 1 kHz sine.
fn parts(parts: &[(f64, f64)]) -> Sound {
    Sound { rate: SR, frames: parts.iter().flat_map(|&(dbfs, seconds)| sine(1000.0, dbfs, seconds).frames).collect() }
}

/// `sound` turned by `gain` dB.
fn turned(sound: &Sound, gain: f64) -> Sound {
    let by = 10f64.powf(gain / 20.0) as f32;
    Sound { rate: sound.rate, frames: sound.frames.iter().map(|f| f.map(|s| s * by)).collect() }
}

/// The match of two files that hold `sides`.
fn files_pair(f: &Fixture, sides: [&Sound; 2], options: &Options) -> Pair {
    let files = [wav(f, "a.wav", sides[0], 2), wav(f, "b.wav", sides[1], 2)];
    pair(Sides::Files(files), NAMES, options, &AtomicBool::new(false)).unwrap()
}

// AGENT-52: both files measured again from what was written read within 0.2 LU of each other, read
// what they were said to, and are under what was asked: also where a part of one, turned down, falls
// under the meter's gate and so out of its loudness. Whichever side comes first.
#[test]
fn matched_files_measured_again_read_what_was_said() {
    let f = Fixture::new();
    // Falling 5.5 dB a second through the gate, to nothing.
    let fade = Sound {
        rate: SR,
        frames: sine(1000.0, -14.0, 12.0)
            .frames
            .iter()
            .enumerate()
            .map(|(i, x)| x.map(|s| s * 10f64.powf(-5.5 * i as f64 / SR as f64 / 20.0) as f32))
            .collect(),
    };
    let hits: Vec<(f64, f64)> = (0..8).flat_map(|_| [(-12.0, 0.1), (-55.0, 0.9)]).collect();
    let two = parts(&[(-28.0, 4.0), (-20.0, 4.0)]);
    let song = parts(&[(-62.0, 3.0), (-15.0, 6.0), (-23.0, 3.0)]);
    let asked = |target, ceiling| Options { target, ceiling };
    let cases = [
        ("the report's own", &two, &parts(&[(-68.0, 8.0)]), FAIR),
        ("a fade to nothing", &fade, &parts(&[(-61.0, 8.0)]), FAIR),
        ("a few hits over a quiet room", &parts(&hits), &parts(&[(-66.0, 8.0)]), FAIR),
        ("a song at a record's level", &song, &parts(&[(-61.0, 3.0), (-13.0, 6.0), (-24.0, 3.0)]), FAIR),
        ("turned down only, a little", &song, &turned(&song, -1.1), FAIR),
        ("turned down only, a lot", &two, &turned(&two, -45.63), FAIR),
        ("a target far down", &two, &song, asked(Some(-66.0), None)),
        ("a ceiling far down", &two, &song, asked(None, Some(-62.0))),
        ("both", &two, &fade, asked(Some(-64.0), Some(-60.0))),
    ];
    for (what, a, b, options) in &cases {
        for sides in [[*a, b], [b, *a]] {
            let p = files_pair(&f, sides, options);
            let c = &p.compared;
            assert!(c.matched.is_some(), "{what}: {:?}", c.why);
            assert!(!what.ends_with("a lot") || c.says[0].ends_with("er: 45.6 dB"), "{what}: {:?}", c.says);
            assert!(c.gains().iter().all(|&g| g <= 0.0 && (g * 100.0 - (g * 100.0).round()).abs() < 1e-9), "{what}: {:?}", c.gains());
            let read = written_again(&f, &p);
            let lufs = [0, 1].map(|i| read[i].lufs.unwrap());
            assert!((lufs[0] - lufs[1]).abs() < SAME, "{what}: {lufs:?} LUFS written, at gains of {:?}", c.gains());
            for (m, said) in read.iter().zip([c.a, c.b]) {
                let said = said.matched.unwrap();
                assert!((m.lufs.unwrap() - said.lufs.unwrap()).abs() < 0.01, "{what}: {:?} LUFS written, {:?} said", m.lufs, said.lufs);
                assert!((m.true_peak.unwrap() - said.true_peak.unwrap()).abs() < 0.01, "{what}: {:?}, {said:?}", m.true_peak);
                assert!(options.target.is_none_or(|t| m.lufs.unwrap() <= t + 1e-4), "{what}: {:?} LUFS written", m.lufs);
                assert!(options.ceiling.is_none_or(|t| m.true_peak.unwrap() <= t + 1e-4), "{what}: {:?} dBTP written", m.true_peak);
            }
        }
    }
}

/// `sound` as a 24-bit file holds it, once read.
fn held(sound: &Sound) -> Sound {
    let mut bytes = Cursor::new(vec![]);
    sound.write(&mut bytes, 0.0).unwrap();
    bytes.set_position(0);
    let read: Vec<f32> = hound::WavReader::new(bytes).unwrap().into_samples::<i32>().map(|s| s.unwrap() as f32 / 8_388_608.0).collect();
    Sound { rate: sound.rate, frames: read.chunks(2).map(|f| [f[0], f[1]]).collect() }
}

/// 10 ms of a 1 kHz sine of `high` each second, `low` between them, for 8 s.
fn bursts(high: f32, low: f32) -> Sound {
    let tone = sine(1000.0, 0.0, 8.0);
    let level = |i: usize| if i % (SR as usize) < 480 { high } else { low };
    Sound { rate: SR, frames: tone.frames.iter().enumerate().map(|(i, f)| f.map(|s| s * level(i))).collect() }
}

/// `p` written: each file reads what was said of it and is under what was asked, the two within a
/// fifth of a dB of each other, and nothing in either is cut off. `what` says of which.
fn holds_when_written(f: &Fixture, p: &Pair, options: &Options, what: &str) {
    let c = &p.compared;
    assert!(c.matched.is_some(), "{what}: {:?}", c.why);
    let gains = c.gains();
    assert!(gains.iter().all(|&g| g <= 0.0 && (g * 100.0 - (g * 100.0).round()).abs() < 1e-9), "{what}: {gains:?}");
    for (sound, gain) in p.sounds.iter().zip(gains) {
        let top = sound.frames.iter().flatten().fold(0.0f32, |top, s| top.max(s.abs())) as f64;
        assert!(top * 10f64.powf(gain / 20.0) <= 1.0 + 1e-6, "{what}: a sample of {top} at {gain} dB is cut off");
    }
    let read = written_again(f, p);
    let lufs = [0, 1].map(|i| read[i].lufs.unwrap());
    assert!((lufs[0] - lufs[1]).abs() < SAME, "{what}: {lufs:?} LUFS written, at gains of {gains:?}");
    for (m, side) in read.iter().zip([c.a, c.b]) {
        assert!(options.target.is_none_or(|t| m.lufs.unwrap() <= t + 1e-3), "{what}: {:?} LUFS written", m.lufs);
        assert!(options.ceiling.is_none_or(|t| m.true_peak.unwrap() <= t + 1e-3), "{what}: {:?} dBTP written", m.true_peak);
        let said = side.matched.unwrap();
        assert!((m.lufs.unwrap() - said.lufs.unwrap()).abs() < 1e-6, "{what}: {:?} LUFS written, {:?} said", m.lufs, said.lufs);
        assert!((m.true_peak.unwrap() - said.true_peak.unwrap()).abs() < 2e-3, "{what}: {:?} dBTP written, {said:?}", m.true_peak);
        assert!((m.lufs.unwrap() - c.matched.unwrap().target).abs() < 0.1, "{what}: {:?} LUFS written, for {:?}", m.lufs, c.matched);
    }
}

/// The level of a quiet part, from `out` (the meter doesn't count it) up to `counted` (it does), that
/// is right at the gate: `made` is the sound with the part at a level, and `gain` what it is turned by.
fn at_the_gate(made: &dyn Fn(f64) -> Sound, gain: f64, out: f64, counted: f64) -> f64 {
    let loudness = |level: f64| read(&made(level)).blocks.loudness(gain).unwrap();
    let (mut out, mut counted) = (out, counted);
    let half = (loudness(out) + loudness(counted)) / 2.0;
    for _ in 0..36 {
        let level = (out + counted) / 2.0;
        *(if loudness(level) > half { &mut out } else { &mut counted }) = level;
    }
    out
}

// AGENT-52 (F1 of #296): a part that rounding to 24 bits puts on the other side of the meter's gate.
// By the sound before it was rounded, the second half of `a` counts once it is turned down, so the
// whole was said to read -64.4 LUFS; in the file it doesn't, and that read -62.2. The meter's second
// gate, 10 LU under what the first lets through, does it at any level.
#[test]
fn a_part_rounding_moves_over_the_gate_is_matched_as_the_files_read() {
    let f = Fixture::new();
    let two = |hz, high, low| {
        let mut s = sine(hz, high, 4.0);
        s.frames.extend(sine(hz, low, 4.0).frames);
        s
    };
    let steady = |dbfs| sine(1000.0, dbfs, 8.0);
    let mut cases = vec![("codex's own".to_string(), held(&two(1500.0, -21.34446, -29.34446)), held(&steady(-64.37)))];
    let first = at_the_gate(&|low| two(1500.0, -21.34446, low), -42.0, -30.0, -28.0);
    let second = at_the_gate(&|low| two(1000.0, -20.0, low), -20.0, -36.0, -28.0);
    for hair in [0.0, 1e-7, 1e-6, 1e-5, 1e-4].iter().flat_map(|&hair| [hair, -hair]) {
        cases.push((format!("{hair} dB from the first gate"), two(1500.0, -21.34446, first + hair), steady(-64.37)));
        cases.push((format!("{hair} dB from the second gate"), two(1000.0, -20.0, second + hair), steady(-40.0)));
    }
    for (what, a, b) in &cases {
        for (order, sides) in [("first", [a, b]), ("second", [b, a])] {
            holds_when_written(&f, &files_pair(&f, sides, &FAIR), &FAIR, &format!("{what}, {order}"));
        }
    }
}

// AGENT-52 (#296): one sound in a float file, and in a 24-bit one, where rounding took a part of it
// off the gate. Each reads another loudness as it is, and both read the same as they are written: no
// gain, and "Same loudness", never "Only quieter: 0.0 dB".
#[test]
fn two_sides_that_need_no_gain_are_the_same_loudness() {
    let f = Fixture::new();
    let two = |low: f64| {
        let mut s = sine(1000.0, -31.0, 4.0);
        s.frames.extend(sine(1500.0, low, 4.0).frames);
        s
    };
    let gate = at_the_gate(&two, 0.0, -50.0, -36.0);
    let mut met = 0;
    for hair in (3..9).flat_map(|n| [10f64.powi(-n), -(10f64.powi(-n))]) {
        let a = two(gate + hair);
        let b = held(&a);
        met += usize::from((read(&a).lufs.unwrap() - read(&b).lufs.unwrap()).abs() > SAME);
        for sides in [[&a, &b], [&b, &a]] {
            let p = files_pair(&f, sides, &FAIR);
            assert_eq!(
                (p.compared.gains(), &p.compared.says[..]),
                ([0.0; 2], &["Same loudness".to_string()][..]),
                "{hair} dB from the gate"
            );
        }
    }
    assert!(met > 0, "none of them reads two loudnesses");
}

// AGENT-52 (#296): a float file with samples that aren't numbers gives no gain, whichever comes
// first, and the reason says how many.
#[test]
fn a_file_with_samples_that_arent_numbers_isnt_matched() {
    let f = Fixture::new();
    let fine = sine(1000.0, -20.0, 4.0);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut broken = sine(1000.0, -10.0, 4.0);
        broken.frames[9000][1] = bad;
        for (sides, name) in [([&broken, &fine], "Before"), ([&fine, &broken], "After")] {
            let c = files_pair(&f, sides, &FAIR).compared;
            assert_eq!((c.matched, c.gains()), (None, [0.0; 2]), "{bad}");
            assert_eq!(c.why.unwrap(), format!("{name} has 1 samples here that aren't numbers"), "{bad}");
        }
    }
}

// AGENT-52 (F2 of #296): the quieter side with samples over 0 dBFS. At 0 dB they would be cut off,
// and the file read 3.8 LU quieter than was said. Both go down until none is, whatever is asked.
#[test]
fn a_side_over_0_dbfs_goes_down_until_nothing_is_cut_off() {
    let f = Fixture::new();
    let steady = held(&sine(1000.0, -1.08, 8.0));
    let mut click = sine(1000.0, -30.0, 8.0);
    click.frames[200_000] = [0.0, 1.8];
    let asked = |target, ceiling| Options { target, ceiling };
    let cases = [
        ("codex's own", bursts(2.0, 0.0), steady.clone(), FAIR),
        ("and quiet between", bursts(2.0, 0.01), steady.clone(), FAIR),
        ("one sample on one side", click.clone(), sine(1000.0, -12.0, 8.0), FAIR),
        ("both over", bursts(2.0, 0.0), sine(1000.0, 3.0, 8.0), FAIR),
        ("both over, as loud", bursts(2.0, 0.0), bursts(1.99, 0.0), FAIR),
        ("one just over, as loud", sine(1000.0, 0.05, 8.0), sine(1000.0, -0.05, 8.0), FAIR),
        ("a target over both", bursts(2.0, 0.0), steady.clone(), asked(Some(-3.0), None)),
        ("a target under what the peak needs", bursts(2.0, 0.0), steady.clone(), asked(Some(-20.0), None)),
        ("a ceiling over 0 dBTP", bursts(2.0, 0.0), steady.clone(), asked(None, Some(3.0))),
        ("a ceiling of -1", bursts(2.0, 0.0), steady.clone(), asked(None, Some(-1.0))),
        ("both, on a click", click, steady, asked(Some(-31.0), Some(-1.0))),
    ];
    for (what, a, b, options) in &cases {
        for (order, sides) in [("first", [a, b]), ("second", [b, a])] {
            let p = files_pair(&f, sides, options);
            holds_when_written(&f, &p, options, &format!("{what}, {order}"));
            assert_eq!(p.compared.matched.unwrap().same, what.ends_with("as loud"), "{what}, {order}");
        }
    }
}

// AGENT-52: the same on made-up sounds of a few parts, loud and quiet, over 0 dBFS and near nothing,
// half of them with a part a hair from the gate once the side is turned down. Each pair is matched
// as its files read, the same way whichever side comes first, or isn't and says why.
#[test]
fn made_up_pairs_are_matched_as_their_files_read() {
    let f = Fixture::new();
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut draw = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 32) as usize % n
    };
    let part = |hz: f64, level: f64, seconds: usize| {
        let a = 10f64.powf(level / 20.0);
        (0..8000 * seconds).map(move |i| [(a * (std::f64::consts::TAU * hz * i as f64 / 8000.0).sin()) as f32; 2])
    };
    let (mut fair, mut read_on) = (0, 0);
    for round in 0..160 {
        // What a steady part reads over its level: with it a part is put at -70 LUFS, turned down.
        let hz = [300.0, 700.0, 1100.0, 1500.0, 1900.0][draw(5)];
        let over = read(&Sound { rate: 8000, frames: part(hz, -20.0, 4).collect() }).lufs.unwrap() + 20.0;
        let to = [-61.0, -62.5, -64.0, -66.0, -68.0, -20.0][draw(6)];
        let loud = [0.0, 5.0, -20.0, -50.0][draw(4)];
        // Each a level under the loud ones; none for the one that goes at the gate.
        let parts: Vec<(Option<f64>, usize)> = (0..2 + draw(3))
            .map(|k| ([Some(0.0), None, Some(-10.0), Some(-30.0), None][if k < 2 { k } else { draw(5) }], 1 + draw(3)))
            .collect();
        let made = |gate: f64| Sound {
            rate: 8000,
            frames: parts.iter().flat_map(|&(under, seconds)| part(hz, under.map_or(gate, |u| loud + u), seconds)).collect(),
        };
        let b = Sound { rate: 8000, frames: part(1000.0, to, 2 + draw(3)).collect() };
        // The gain that has that part just over the gate, or just under it; then it is a hair away.
        let (side, mut gate) = ([0.01, 0.01, -0.01][draw(3)], loud - 5.0);
        for _ in 0..4 {
            let gain = matched([&read(&made(gate + side)), &read(&b)], [8.0; 2], &FAIR).unwrap().gains[0];
            gate = -70.0 - gain - over;
        }
        let a = made(gate + [0.0, 1e-6, 1e-5, 3e-5, 1e-4, 3e-4][draw(6)] * [1.0, 1.0, -1.0][draw(3)]);
        let options = [FAIR, FAIR, Options { target: Some(-62.0), ceiling: None }, Options { target: None, ceiling: Some(-1.0) }][draw(4)];
        let pairs = [files_pair(&f, [&a, &b], &options), files_pair(&f, [&b, &a], &options)];
        let [one, other] = pairs.each_ref().map(|p| &p.compared);
        assert_eq!(one.matched.map(|m| m.gains), other.matched.map(|m| [m.gains[1], m.gains[0]]), "round {round}: {:?}", one.why);
        if one.matched.is_none() {
            assert!(
                one.why.as_ref().is_some_and(|w| w.contains("-70 LUFS") || w.contains("stops counting")),
                "round {round}: {:?}",
                one.why
            );
            continue;
        }
        fair += 1;
        for p in &pairs {
            holds_when_written(&f, p, &options, &format!("round {round}"));
        }
        let worked = matched([&read(&a), &read(&b)], [8.0; 2], &options);
        read_on += usize::from(worked.is_ok_and(|m| m.gains != one.gains()));
    }
    assert!(fair >= 90 && read_on >= 5, "{fair} matched, {read_on} of them at other gains than worked out");
}

// AGENT-52: from the gains worked out to those that hold in the files, by what a file is said to
// read here. Both sides start again from the highest gains they may have; each step is by what was
// read last, and lower; there are twelve at most, and a reason when none will do.
#[test]
fn a_match_is_held_to_what_its_files_read() {
    let sides = [side(-20.0, -10.0), side(-60.0, -50.0)];
    let by = matched([&sides[0], &sides[1]], [8.0; 2], &FAIR).unwrap();
    assert_eq!((by.gains, by.target), ([-40.0, 0.0], -60.0));
    // `file` is what a side's file reads at a gain, in LUFS. Every read is kept.
    let to_files = |file: &dyn Fn(usize, f64) -> Option<f64>| {
        let mut asked = vec![];
        let found = in_files(by, [&sides[0], &sides[1]], &FAIR, &mut |i, gain| {
            asked.push((i, gain));
            Ok(file(i, gain).map_or(Measures::default(), |lufs| side(lufs, -50.0)))
        });
        (found.unwrap(), asked)
    };
    let own = |i: usize, gain: f64| [-20.0, -60.0][i] + gain;
    // They read what was worked out: each is read once.
    let (found, asked) = to_files(&|i, gain| Some(own(i, gain)));
    let (m, read) = found.unwrap();
    assert_eq!((m, read.map(|r| r.lufs), asked), (by, [Some(-60.0); 2], vec![(0, -40.0), (1, 0.0)]));
    // The louder one's file reads 2.2 dB more: that much lower.
    let (found, asked) = to_files(&|i, gain| Some(own(i, gain) + if i == 0 { 2.2 } else { 0.0 }));
    assert_eq!(found.unwrap().0.gains, [-42.2, 0.0]);
    assert_eq!(asked, [(0, -40.0), (1, 0.0), (0, 0.0), (1, 0.0), (0, -42.2)]);
    // 3 dB less, as a part that shouldn't counts there: a hundredth lower, where it doesn't.
    let (found, asked) = to_files(&|i, gain| Some(own(i, gain) - if (i, gain) == (0, -40.0) { 3.0 } else { 0.0 }));
    assert_eq!((found.unwrap().0.gains, asked.last()), ([-40.01, 0.0], Some(&(0, -40.01))));
    // The quieter one reads less than was worked out: both end there.
    let (found, _) = to_files(&|i, gain| Some(own(i, gain) - if i == 1 { 2.0 } else { 0.0 }));
    let (m, _) = found.unwrap();
    assert_eq!((m.gains, m.target, m.same), ([-42.0, 0.0], -62.0, false));
    // Never there, always a dB under it: twelve steps, each lower than the one before, and then the
    // other goes down to what the first read.
    let low = |i, gain| Some(if i == 0 && gain < 0.0 { -61.0 } else { own(i, gain) });
    let (found, asked) = to_files(&low);
    let (m, read) = found.unwrap();
    assert_eq!((m.gains, m.target, read.map(|r| r.lufs)), ([-40.0, -1.0], -61.0, [Some(-61.0); 2]));
    let steps: Vec<f64> = asked[4..].iter().map_while(|&(i, gain)| (i == 0).then_some(gain)).collect();
    assert!(steps.len() == TRIES && steps.is_sorted_by(|a, b| a > b), "{asked:?}");
    // 3 dB less at the gain worked out and at every one under it: both read that.
    let gate = |i, gain| Some(own(i, gain) - if i == 0 && gain < -39.995 { 3.0 } else { 0.0 });
    let m = to_files(&gate).0.unwrap().0;
    assert_eq!((m.gains, m.target), ([-40.0, -3.0], -63.0));
    // The same with the sides the other way round.
    let turned = in_files(Match { gains: [0.0, -40.0], ..by }, [&sides[1], &sides[0]], &FAIR, &mut |i, gain| {
        Ok(side(gate(1 - i, gain).unwrap(), -50.0))
    });
    assert_eq!(turned.unwrap().unwrap().0, Match { gains: [-3.0, -40.0], ..m });
    // Always a dB over what it is turned to: no gain does, and none read under it.
    let (found, asked) = to_files(&|i, gain| Some(if i == 0 { -59.0 } else { own(i, gain) }));
    assert_eq!((found.unwrap_err(), asked.len()), (Why::AtTheGate(0), 4 + TRIES));
    // Nothing to read in a file, as it is or turned down.
    assert_eq!(to_files(&|i, gain| (i == 0).then(|| own(i, gain))).0.unwrap_err(), Why::TooQuiet(1));
    assert_eq!(to_files(&|i, gain| (i == 1 || gain == 0.0).then(|| own(i, gain))).0.unwrap_err(), Why::TurnedUnder(0));
    // A read that is stopped is the end of it.
    let stopped = in_files(by, [&sides[0], &sides[1]], &FAIR, &mut |_, _| bail!("the compare was stopped"));
    assert_eq!(stopped.unwrap_err().to_string(), "the compare was stopped");
}

// AGENT-52: a file starts with the first beat of its bars, where the song is not at rest: the meter
// reads a peak there the song hasn't. The ceiling asked holds of the files all the same.
#[test]
fn a_ceiling_holds_where_a_file_starts_in_the_middle_of_a_sound() {
    let f = small_song();
    // At bar 5, 4 s after the render begins, at bar 3, a sine of 220.0625 Hz is at its top.
    f.write("tracks/bass.ts", f.read("tracks/bass.ts").replace("osc.sine(220)", "osc.sine(220.0625)"));
    let mut s = f.open();
    let louder = changed(&mut s, &f, "song.ts", "db(-6)", "db(-4)");
    let options = Options { target: None, ceiling: Some(-20.0) };
    let sides = |revs| Sides::Song { revs, packages: &s.packages, range: bars(5, 6), overlays: None, threads: Threads::Exactly(1) };
    for revs in [[s.accepted_arc(), louder.clone()], [louder, s.accepted_arc()]] {
        let p = pair(sides(revs), NAMES, &options, &AtomicBool::new(false)).unwrap();
        holds_when_written(&f, &p, &options, "a sine cut at its top");
    }
}

// AGENT-52 (#296): a file that ends in the middle of a sound has a peak just after its last sample,
// and the ceiling asked holds there too. Written, then read backwards, so that the end is where every
// meter looks: at its start.
#[test]
fn a_ceiling_holds_where_a_file_ends_in_the_middle_of_a_sound() {
    let f = Fixture::new();
    let steady = sine(1000.0, -12.0, 4.0);
    for hz in [100.0, 1000.0, 6000.0] {
        // To a sample at its top, a quarter of a turn past its last whole one.
        let mut cut = sine(hz, -2.0, 4.0);
        cut.frames.truncate(cut.frames.len() - (SR as f64 / hz * 0.75).round() as usize + 1);
        for ceiling in [-1.0, -3.0, -20.0] {
            let options = Options { target: None, ceiling: Some(ceiling) };
            for sides in [[&cut, &steady], [&steady, &cut], [&cut, &cut]] {
                let p = files_pair(&f, sides, &options);
                holds_when_written(&f, &p, &options, &format!("{hz} Hz cut at its top"));
                for (sound, gain) in p.sounds.iter().zip(p.compared.gains()) {
                    let mut back = held(&turned(sound, gain));
                    back.frames.reverse();
                    let peak = read(&back).true_peak.unwrap();
                    assert!(peak <= ceiling + 1e-3, "{hz} Hz, under {ceiling} dBTP: its end is at {peak}, at {gain} dB");
                }
            }
        }
    }
}

// AGENT-52: the gain found is the highest that does, as trying each hundredth from the top finds it:
// over sounds whose parts lie on both sides of the gate, some of them a fade through it.
#[test]
fn the_gain_found_is_the_highest_that_does() {
    // Numbers that look drawn, from 0 to 1, the same each run.
    let mut seed = 7u32;
    let mut drawn = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed as f64 / u32::MAX as f64
    };
    let block = |lufs: f64| 10f64.powf((lufs + 0.691) / 10.0);
    let mut none = 0;
    for case in 0..400 {
        let (top, deep, n) = (-60.0 + 50.0 * drawn(), 30.0 * drawn(), 1 + (60.0 * drawn()) as usize);
        let side = Blocks(match case % 2 {
            0 => (0..n).map(|_| block(top - deep * drawn())).collect(),
            _ => (0..n).map(|i| block(top - deep * i as f64 / n as f64)).collect(),
        });
        let most = if case % 3 == 0 { 0.0 } else { -20.0 * drawn() };
        let Some(at_most) = side.loudness(most) else { continue };
        let target = at_most - (at_most + 70.5) * drawn();
        let mut by_hand = (most * 100.0 + 1e-6).floor();
        let want = loop {
            match side.loudness(by_hand / 100.0) {
                None => break None,
                Some(l) if l <= target + 1e-8 => break Some(by_hand / 100.0),
                Some(_) => by_hand -= 1.0,
            }
        };
        none += want.is_none() as u32;
        assert_eq!(down_to(&side, most, target), want, "case {case}: {most} dB at most, to {target} LUFS");
    }
    assert!((5..200).contains(&none), "{none} of them end under the gate");
}

// AGENT-52: a side that is all under the meter's gate once it is turned as far down as the other
// side or what is asked needs isn't matched, and says so; one that is under it as it is says that.
#[test]
fn a_side_turned_under_the_gate_is_not_matched() {
    let f = Fixture::new();
    let song = parts(&[(-20.0, 4.0)]);
    // Quiet, with its one peak 40 dB over its loudness.
    let mut click = parts(&[(-62.0, 8.0)]);
    click.frames[SR as usize] = [0.1; 2];
    let under = "is too quiet to measure once it is turned down: all of it is then under -70 LUFS";
    let asked = |target, ceiling| Options { target, ceiling };
    let cases = [
        ("a target under the gate", &song, &song, asked(Some(-75.0), None), format!("Before {under}")),
        ("a ceiling that far down", &song, &click, asked(None, Some(-35.0)), format!("After {under}")),
        ("both asked", &click, &song, asked(Some(-30.0), Some(-35.0)), format!("Before {under}")),
        (
            "under it as it is",
            &song,
            &parts(&[(-80.0, 4.0)]),
            FAIR,
            "After is too quiet here to measure: all of it is under -70 LUFS".into(),
        ),
    ];
    for (what, a, b, options, why) in cases {
        let c = files_pair(&f, [a, b], &options).compared;
        assert_eq!((c.why.as_deref(), c.matched), (Some(why.as_str()), None), "{what}");
        assert!(c.gains() == [0.0; 2] && c.a.matched.is_none() && c.b.matched.is_none() && c.left_over.is_none(), "{what}: {c:?}");
    }
}

// AGENT-52: the numbers a caller gives on, as the design note writes them; when there is no
// match, `match` is null and `why` says it.
#[test]
fn a_result_is_the_notes_json() {
    let level = |lufs, true_peak| Level { lufs: Some(lufs), true_peak: Some(true_peak) };
    let m = Match { target: -13.8123, gains: [0.0, -1.1], same: false, short: false };
    let mut c = Compared {
        bars: Some((25, 32)),
        a: Reading { own: level(-13.8123, -1.7), gain: Some(0.0), matched: Some(level(-13.8123, -1.7)) },
        b: Reading { own: level(-12.71, -1.44), gain: Some(-1.1), matched: Some(level(-13.81, -2.54)) },
        matched: Some(m),
        why: None,
        says: vec![],
        left_over: Some(-8.312),
        approximate: Some("it played from bar 23".into()),
        moved: None,
    };
    assert_eq!(
        serde_json::to_value(&c).unwrap(),
        json!({
            "bars": [25, 32],
            "a": {"lufs": -13.8, "true_peak": -1.7, "gain": 0.0, "matched": {"lufs": -13.8, "true_peak": -1.7}},
            "b": {"lufs": -12.7, "true_peak": -1.4, "gain": -1.1, "matched": {"lufs": -13.8, "true_peak": -2.5}},
            "match": {"target": -13.8, "gains": [0.0, -1.1]},
            "left_over": -8.3,
            "approximate": "it played from bar 23",
            "moved": null
        })
    );
    c.matched = None;
    c.why = Some("Before is silent here".into());
    let v = serde_json::to_value(&c).unwrap();
    assert_eq!((&v["match"], &v["why"]), (&Value::Null, &json!("Before is silent here")));
}

// AGENT-52: a side written at its gain is its raw file times that gain, and at 0 dB is the raw
// file; the gain goes on before anything over 0 dBFS is cut off.
#[test]
fn a_side_is_written_at_the_gain_it_is_given() {
    let mut sound = sine(440.0, -6.0, 0.1);
    sound.frames[7] = [1.5, -1.5];
    let written = |gain: f64| {
        let mut bytes = Cursor::new(vec![]);
        assert_eq!(sound.write(&mut bytes, gain).unwrap().frames, sound.frames.len() as u64);
        bytes.set_position(0);
        hound::WavReader::new(bytes).unwrap().into_samples::<i32>().map(Result::unwrap).collect::<Vec<_>>()
    };
    let raw: Vec<i32> = sound.frames.iter().flatten().map(|s| (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32).collect();
    assert_eq!(written(0.0), raw);
    let by = 10f64.powf(-6.0 / 20.0) as f32;
    let quieter: Vec<i32> = sound.frames.iter().flatten().map(|s| (s * by * 8_388_607.0).round() as i32).collect();
    assert_eq!(written(-6.0), quieter);
}

// ---------------------------------------------------------------- the ticket and the order

// The design note, "An old number can never touch new sound": a result is used only for the very
// opening, revisions, bars and mutes it was made for; any one of them another, or the pill
// closed, and it is dropped.
#[test]
fn a_result_is_used_only_for_what_it_was_made_for() {
    let set = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<BTreeSet<_>>();
    let made =
        Ticket { opening: 7, sides: [Sha::of(b"before"), Sha::of(b"after")], range: bars(25, 32), mute: set(&["hats"]), solo: set(&[]) };
    assert!(may_use(&made, Some(&made.clone())));
    assert!(!may_use(&made, None), "the pill is closed");
    let others = [
        ("closed and opened again on the same pair", Ticket { opening: 8, ..made.clone() }),
        ("a newer change", Ticket { sides: [made.sides[0], Sha::of(b"newer")], ..made.clone() }),
        ("another Before", Ticket { sides: [Sha::of(b"older"), made.sides[1]], ..made.clone() }),
        ("the sides swapped", Ticket { sides: [made.sides[1], made.sides[0]], ..made.clone() }),
        ("the loop moved", Ticket { range: bars(25, 33), ..made.clone() }),
        ("the same bars, by the loop's beats", Ticket { range: Range { named: Named::Loop, ..made.range }, ..made.clone() }),
        ("a mute taken off", Ticket { mute: set(&[]), ..made.clone() }),
        ("a solo", Ticket { solo: set(&["bass"]), ..made.clone() }),
    ];
    for (what, open) in others {
        assert!(!may_use(&made, Some(&open)), "{what}");
    }
}

// The order of two sides comes from the caller's source alone, each as often as the other; a
// source that fails gives no order.
#[test]
fn the_order_is_the_callers_sources() {
    let from = |byte: u8| {
        let source = |b: &mut [u8]| {
            b.fill(byte);
            Ok::<_, ()>(())
        };
        order(source).unwrap()
    };
    assert_eq!((from(0), from(1)), ([0, 1], [1, 0]));
    assert_eq!((0..=255u8).filter(|&b| from(b) == [1, 0]).count(), 128);
    assert_eq!(order(|_| Err("no random numbers here")), Err("no random numbers here"));
}
