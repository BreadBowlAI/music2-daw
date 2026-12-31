//! Matched V (AGENT-50, AGENT-51, MON-16): it decides as the shared compare does, a flip waits for
//! no measuring and brings its gain with it, a number made for something else is never used, and
//! every way out puts the song back at 0 dB.

use std::path::Path;
use std::time::{Duration, Instant};

use m2_editor::compare::{Level, Match, Pair, Reading};
use m2_editor::render::Length;
use m2_play::{Driver, Player};
use m2_session::Session;

use super::super::steps::tests::steps_of;
use super::super::tests::Fixture;
use super::*;
use crate::caller::{Caller, as_caller};

const SONG: &str = "import { song, db } from \"@m2/core\";\nimport { gain } from \"std/dsp\";\nimport { mixer } from \"std/mix\";\nimport bass from \"./tracks/bass\";\n\
                    import keys from \"./tracks/keys\";\n\n\
                    export default song(() => gain(mixer({ bass: { in: bass.out, db: db(-6) }, keys: { in: keys.out, db: db(-12) } }), db(-1)));\n";

/// A song of two notes that go on for ever, at 120 beats a minute, and a level after its mixer.
fn small_song() -> Fixture {
    let f = Fixture::new();
    f.put("song.ts", SONG);
    for (key, hz) in [("bass", 220), ("keys", 660)] {
        let code = format!(
            "import {{ db, track }} from \"@m2/core\";\nimport {{ gain, osc }} from \"std/dsp\";\n\n\
             export default track(\"{key}\", {{ name: \"{key}\" }}, () => gain(osc.sine({hz}), db(-8)));\n"
        );
        f.put(&format!("tracks/{key}.ts"), &code);
    }
    f
}

/// The packages a session of its own opens with: std and the tests' store.
fn packages() -> PackageSet {
    let mut p = PackageSet::default().with_store(m2_song::pack::test_store());
    p.load(&crate::resources::std_dir()).unwrap();
    p
}

fn session(f: &Fixture) -> Session {
    let s = Session::open(&f.0, packages()).unwrap_or_else(|d| panic!("{d:?}"));
    assert!(s.accepted().has_code(), "the song builds");
    s
}

/// The build of `f` with `was` in `file` written as `now`: the folder is as before after it.
fn changed(f: &Fixture, file: &str, was: &str, now: &str) -> Arc<Revision> {
    let text = f.read(file);
    assert!(text.contains(was), "no {was} in {file}");
    f.put(file, &text.replace(was, now));
    let rev = session(f).accepted_arc();
    f.put(file, &text);
    rev
}

/// What the shared compare found, as V has it.
fn measured(c: &Compared) -> Matching {
    Matching::Measured(Box::new(c.clone()))
}

/// Before and After as V matches them over bars 5 and 6, nothing muted.
fn matched_by_v(s: &Session, revs: [Arc<Revision>; 2], range: Range) -> Matching {
    matching(revs, &s.packages, range, &Overlays::default(), Threads::Exactly(1), &AtomicBool::new(false)).expect("not stopped")
}

/// The same two by the shared compare itself.
fn paired(s: &Session, revs: [Arc<Revision>; 2], range: Range) -> Pair {
    let overlays: m2_editor::listen::Overlaid = Arc::new(|rev: &Revision| overlay::rev_values(rev, &Overlays::default()));
    let sides = Sides::Song { revs, packages: &s.packages, range, overlays: Some(overlays), threads: Threads::Exactly(1) };
    pair(sides, NAMES, &Options::default(), &AtomicBool::new(false)).unwrap()
}

// ---------------------------------------------------------------- what V decides

// AGENT-50, AGENT-52: V decides as the shared compare does, whatever the change: its gains, target,
// reason, remarks and numbers are `pair`'s, field for field under the same names on the wire.
#[test]
fn v_decides_as_the_shared_compare_does() {
    let f = small_song();
    let s = session(&f);
    let before = s.accepted_arc();
    let cases = [
        ("a louder one", "song.ts", "db(-6)", "db(-4)", "matched"),
        ("a quieter, other one", "tracks/bass.ts", "osc.sine(220), db(-8)", "osc.saw(330), db(-20)", "matched"),
        ("the same", "tracks/bass.ts", "220", "220.0", "matched"),
        (
            "a silent one",
            "song.ts",
            "db(-6) }, keys: { in: keys.out, db: db(-12)",
            "db(-150) }, keys: { in: keys.out, db: db(-150)",
            "not matched",
        ),
    ];
    for (name, file, was, now, state) in cases {
        let revs = [before.clone(), changed(&f, file, was, now)];
        let range = range(&revs[1], None, 5);
        let (v, shared) = (matched_by_v(&s, revs.clone(), range), paired(&s, revs, range).compared);
        assert_eq!(v, measured(&shared), "{name}");
        assert_eq!(v.gains(), shared.gains(), "{name}");
        let (wire, theirs) = (v.wire(range.bars, true), serde_json::to_value(&shared).unwrap());
        assert_eq!(wire["state"], json!(state), "{name}: {wire}");
        for (field, value) in theirs.as_object().unwrap() {
            assert_eq!(&wire[field], value, "{name}: `{field}` as the shared compare says it");
        }
        let own: Vec<&String> = wire.as_object().unwrap().keys().filter(|k| theirs.get(k.as_str()).is_none()).collect();
        assert_eq!(own, ["on", "state", "words"], "{name}: what V says besides");
    }
}

// AGENT-50: what is muted, or not soloed, isn't measured: V matches what is heard, as the shared
// compare does given the same mutes.
#[test]
fn v_measures_what_is_heard() {
    let f = small_song();
    let s = session(&f);
    let revs = [s.accepted_arc(), changed(&f, "song.ts", "db(-6)", "db(-2)")];
    let bars = range(&revs[1], None, 1);
    let only = |key: &str| -> std::collections::BTreeSet<String> { [key.to_string()].into() };
    let (keys, bass) = (Overlays { mute: only("bass"), ..Default::default() }, Overlays { solo: only("bass"), ..Default::default() });
    for (set, name) in [(&Overlays::default(), "both"), (&keys, "the keys"), (&bass, "the bass")] {
        let v = matching(revs.clone(), &s.packages, bars, set, Threads::Exactly(1), &AtomicBool::new(false)).unwrap();
        let given = set.clone();
        let overlays: m2_editor::listen::Overlaid = Arc::new(move |rev: &Revision| overlay::rev_values(rev, &given));
        let sides =
            Sides::Song { revs: revs.clone(), packages: &s.packages, range: bars, overlays: Some(overlays), threads: Threads::Exactly(1) };
        let shared = pair(sides, NAMES, &Options::default(), &AtomicBool::new(false)).unwrap().compared;
        assert_eq!(v, measured(&shared), "{name}");
        // The bass alone was turned up: with only the keys heard, nothing changed.
        assert_eq!(v.gains()[1] < -1.0, name != "the keys", "{name}: {v:?}");
        assert_eq!(v.wire(bars.bars, true)["words"][1] == "Same loudness", name == "the keys", "{name}");
    }
}

// AGENT-50, AGENT-52: a loop in V and the same bars named, as `m2 compare --bars` names them, are the
// same frames, so the same numbers to the last bit; so are V's own eight bars with no loop.
#[test]
fn a_loop_and_the_same_bars_named_are_the_same_frames() {
    let f = small_song();
    let s = session(&f);
    let revs = [s.accepted_arc(), changed(&f, "song.ts", "db(-6)", "db(-3)")];
    let named = Range::of_bars(&revs[1], 5, 6);
    let looped = range(&revs[1], Some((16.0, 24.0)), 1);
    assert_eq!((named.bars, named.beats), ((5, 6), (16.0, 24.0)));
    assert_eq!((looped.bars, looped.beats), (named.bars, named.beats));
    let (a, b) = (paired(&s, revs.clone(), looped), paired(&s, revs.clone(), named));
    assert!(a.sounds == b.sounds && a.sounds[0].frames.len() == 4 * 48_000, "the same frames, bit for bit");
    assert_eq!(a.compared, b.compared);
    assert_eq!(matched_by_v(&s, revs.clone(), looped), measured(&b.compared));
    // A loop that starts and ends inside bars is named by the bars it plays any of, and is only its
    // own beats.
    let inside = range(&revs[1], Some((17.0, 21.5)), 1);
    assert_eq!((inside.bars, inside.beats), ((5, 6), (17.0, 21.5)));
    assert_eq!(range(&revs[1], None, 5).span(&revs[0]), Range::of_bars(&revs[1], 5, 12).span(&revs[0]));
}

// AGENT-50: with no loop it is eight bars from the press's, or as many as the song has from there.
// Past the song's end, and in a song without a clip, there is no end to stop at.
#[test]
fn with_no_loop_it_is_eight_bars_from_the_press() {
    let f = small_song();
    assert_eq!(range(&session(&f).accepted_arc(), None, 3).bars, (3, 10), "no clips");
    f.put("tracks/keys.ts", "import { track } from \"@m2/core\";\nimport { pluck } from \"@m2/synths\";\n\nexport default track(\"keys\", { name: \"Keys\" }, ({ lane }) => pluck(lane.notes(\"notes\")));\n");
    f.put(
        "data/keys/notes.json",
        r#"{"clips": [{"id": "a", "start": 0, "length": 48, "notes": [{"pitch": "C4", "start": 0, "length": 1, "velocity": 0.5}]}]}"#,
    );
    let rev = session(&f).accepted_arc();
    for (bar, bars) in [(1, (1, 8)), (5, (5, 12)), (6, (6, 12)), (12, (12, 12)), (13, (13, 20))] {
        assert_eq!(range(&rev, None, bar).bars, bars, "from bar {bar} of 12");
    }
}

/// A side that reads `lufs`, turned by `gain`.
fn side(lufs: f64, gain: Option<f64>) -> Reading {
    let level = |lufs| Level { lufs: Some(lufs), true_peak: Some(-1.0) };
    Reading { own: level(lufs), gain, matched: gain.map(|g| level(lufs + g)) }
}

/// Two sides matched at `gains`, with `says` said of them.
fn found(gains: [f64; 2], same: bool, short: bool, says: &[&str]) -> Matching {
    measured(&Compared {
        bars: Some((5, 8)),
        a: side(-14.0 - gains[0], Some(gains[0])),
        b: side(-14.0 - gains[1], Some(gains[1])),
        matched: Some(Match { target: -14.0, gains, same, short }),
        why: None,
        says: says.iter().map(|s| s.to_string()).collect(),
        left_over: Some(-20.0),
        approximate: None,
        moved: None,
    })
}

// AGENT-50: the pill's words, on each side of a flip, with the switch on and off. What the shared
// compare says comes first, in its own words; a remark about one side is left to `says`.
#[test]
fn the_pill_says_it_in_the_shared_compares_words() {
    let clips = "After has 12 samples over 0 dBFS: played as it is, it clips";
    let silent = measured(&Compared {
        a: side(-14.0, None),
        b: Reading { own: Level { lufs: None, true_peak: None }, gain: None, matched: None },
        matched: None,
        why: Some("After is silent here".into()),
        says: vec![],
        ..match found([0.0; 2], false, false, &[]) {
            Matching::Measured(c) => *c,
            _ => unreachable!(),
        }
    });
    let cases: [(Matching, [&str; 2], [&str; 2]); 9] = [
        (Matching::Measuring, ["Matching…"; 2], ["Match off"; 2]),
        (found([0.0, -1.1], false, false, &[]), ["Matched", "Matched −1.1 dB"], ["1.1 dB quieter", "1.1 dB louder"]),
        (found([-2.04, 0.0], false, false, &[clips]), ["Matched −2.0 dB", "Matched"], ["2.0 dB louder", "2.0 dB quieter"]),
        (found([0.0, -2.0], false, false, &["Only louder: 2.0 dB"]), ["Only louder: 2.0 dB"; 2], ["2.0 dB quieter", "2.0 dB louder"]),
        (found([0.0, 0.0], true, false, &["Same loudness"]), ["Same loudness"; 2], ["Same loudness"; 2]),
        (
            found([0.0, -1.1], false, true, &["Short: a rough match"]),
            ["Short: a rough match", "Short: a rough match −1.1 dB"],
            ["1.1 dB quieter", "1.1 dB louder"],
        ),
        (silent, ["Not matched: After is silent here"; 2], ["Not matched: After is silent here"; 2]),
        (
            Matching::Not("this song uses plugins".into()),
            ["Not matched: this song uses plugins"; 2],
            ["Not matched: this song uses plugins"; 2],
        ),
        (found([0.0, 0.0], false, false, &[]), ["Matched"; 2], ["0.0 dB quieter"; 2]),
    ];
    for (m, on, off) in cases {
        assert_eq!(m.wire((5, 8), true)["words"], json!(on), "{m:?}");
        assert_eq!(m.wire((5, 8), false)["words"], json!(off), "off: {m:?}");
        assert_eq!((&m.wire((5, 8), true)["bars"], &m.wire((5, 8), true)["on"]), (&json!([5, 8]), &json!(true)));
    }
}

// AGENT-50: V's own reasons, before anything is measured: a song that plays a plugin, on either
// side, which a render would have to borrow (RENDER-1), and a loop of over 3 minutes.
#[test]
fn v_matches_no_song_with_plugins_and_no_loop_over_3_minutes() {
    m2_plugins::probe::install();
    let f = small_song();
    let s = session(&f);
    let plain = s.accepted_arc();
    let plugin =
        changed(&f, "tracks/keys.ts", "import { db, track } from \"@m2/core\";", "import { db, plugin, track } from \"@m2/core\";");
    let plugged = {
        let text = f
            .read("tracks/keys.ts")
            .replace("{ db, track }", "{ db, plugin, track }")
            .replace("osc.sine(660)", "plugin(\"clap:m2.probe\", { in: osc.sine(660) })");
        f.put("tracks/keys.ts", &text);
        session(&f).accepted_arc()
    };
    let bars = Range::of_bars(&plain, 1, 2);
    let why = Matching::Not("this song uses plugins".into());
    for revs in [[plain.clone(), plugged.clone()], [plugged.clone(), plain.clone()], [plugged.clone(), plugged.clone()]] {
        assert_eq!(matched_by_v(&s, revs, bars), why);
    }
    // 90 bars at 120 beats a minute are 3 minutes, and matched; a beat more isn't.
    // Stopped, it says nothing, not even why it wouldn't measure (#257): who asks again and again
    // until it is stopped would never hear the stop.
    let stopped = |revs, range| matching(revs, &s.packages, range, &Overlays::default(), Threads::Exactly(1), &AtomicBool::new(true));
    assert_eq!(stopped([plain.clone(), plugged], bars), None);
    let revs = [plain, plugin];
    assert_eq!(stopped(revs.clone(), range(&revs[1], Some((0.0, 361.0)), 1)), None);
    assert!(refused(&revs, &range(&revs[1], Some((0.0, 360.0)), 1)).is_none());
    let long = matched_by_v(&s, revs.clone(), range(&revs[1], Some((0.0, 361.0)), 1));
    assert_eq!(long, Matching::Not("the loop is over 3 minutes".into()));
    assert_eq!((long.gains(), &long.wire((1, 91), true)["state"]), ([0.0; 2], &json!("not matched")));
}

// AGENT-51: a pack's code is part of what a number is made for: the same song built with a pack
// changed under it has the same content, and another number.
#[test]
fn a_packs_code_is_part_of_what_was_measured() {
    let f = small_song();
    let pack = f.0.with_extension("matchpack");
    std::fs::create_dir_all(pack.join("src")).unwrap();
    let index = "import { osc } from \"std/dsp\";\nexport const tone = () => osc.sine(660);\n";
    let manifest = "[package]\nname = \"@test/tone\"\nversion = \"0.1.0\"\nlicense = \"MIT\"\n\n[dependencies]\n\"@m2/core\" = \"2\"\nstd = \"0.10\"\n";
    std::fs::write(pack.join("src/index.ts"), index).unwrap();
    std::fs::write(pack.join("m2pkg.toml"), manifest).unwrap();
    let rel = format!("../{}", pack.file_name().unwrap().to_string_lossy());
    let song = f.read("music2.toml");
    f.put("music2.toml", &song.replace("[dependencies]\n", &format!("[dependencies]\n\"@test/tone\" = {{ path = \"{rel}\" }}\n")));
    let code = f
        .read("tracks/keys.ts")
        .replace("osc.sine(660)", "tone()")
        .replace("import { gain, osc }", "import { tone } from \"@test/tone\";\nimport { gain }");
    f.put("tracks/keys.ts", &code);
    let (one, again) = (session(&f).accepted_arc(), session(&f).accepted_arc());
    std::fs::write(pack.join("src/index.ts"), index.replace("660", "880")).unwrap();
    let other = session(&f).accepted_arc();
    let _ = std::fs::remove_dir_all(&pack);
    assert_eq!((one.content(), packs(&one)), (again.content(), packs(&again)), "the same song, built twice");
    assert_eq!(one.content(), other.content(), "the song's own files didn't change");
    assert_ne!(packs(&one), packs(&other), "its pack's did");
    let made = |rev: &Arc<Revision>, opening| {
        let range = range(rev, None, 1);
        let ticket = Ticket { opening, sides: [one.content(), rev.content()], range, mute: Default::default(), solo: Default::default() };
        Made { ticket, packs: [packs(&one), packs(rev)] }
    };
    assert!(made(&one, 1).serves(&made(&again, 1)) && !made(&one, 1).serves(&made(&other, 1)));
    assert!(!made(&one, 1).serves(&made(&again, 2)), "another opening's");
    assert!(made(&one, 1).is_kept_for(&made(&again, 2)) && !made(&one, 1).is_kept_for(&made(&other, 2)), "kept for any opening");
}

// ---------------------------------------------------------------- the pill

/// The small song open in a driven player: the test's thread is the audio thread.
struct Rig {
    fixture: Fixture,
    graph: Graph,
    driver: Driver,
}

/// A measurement held back, once it is made: what it was made for, and what lets it go.
struct Late(Ticket, mpsc::Sender<()>);

impl Rig {
    fn new() -> Rig {
        Rig::of(small_song())
    }

    fn of(fixture: Fixture) -> Rig {
        let (p, driver) = Player::driven(48_000);
        let graph = Graph::with_player(p).stored();
        graph.open(&fixture.0).unwrap();
        let mut rig = Rig { fixture, graph, driver };
        rig.fill(1);
        rig
    }

    /// `blocks` callbacks of a block each: what they played.
    fn fill(&mut self, blocks: usize) -> Vec<[f32; 2]> {
        let mut out = vec![];
        for _ in 0..blocks {
            let mut buf = [0.0f32; 256];
            self.driver.fill(&mut buf, 2);
            drop(self.driver.drain_retired());
            out.extend(buf.as_chunks::<2>().0);
        }
        out
    }

    fn token(&self) -> u64 {
        self.graph.state().unwrap()["session"].as_u64().unwrap()
    }

    /// An agent's step, Claude's: `was` in `file` written as `now`. Its id.
    fn agents(&self, file: &str, was: &str, now: &str) -> u64 {
        let text = self.fixture.read(file);
        let start = text.find(was).unwrap_or_else(|| panic!("no {was} in {file}"));
        let tx = json!({"id": format!("tx-{}", now.bytes().map(|b| b as u64).sum::<u64>()), "base": {file: Sha::of(text.as_bytes()).prefixed()}, "label": [was, now],
            "ops": [{"op": "text_edit", "file": file, "edits": [{"start": start, "end": start + was.len(), "expected": was, "text": now}]}],
            "expect": {"confined": {"ranges": {file: "whole"}}}});
        let (status, body) =
            as_caller(Caller::agent(Some("Claude"), Some("a change")), || self.graph.tx_commit(Some(self.token()), &tx, None, &[]))
                .unwrap();
        assert_eq!(status, 200, "{body}");
        body["step"].as_u64().unwrap()
    }

    /// Claude's 2 dB on the whole song: the newest step.
    fn louder(&self) -> u64 {
        self.agents("song.ts", "db(-1)", "db(1)")
    }

    /// V, on `step`: Before, or After.
    fn v(&self, step: u64, before: bool) -> Value {
        self.graph.compare(self.token(), step, before, None).unwrap()["comparing"]["match"].clone()
    }

    /// The pill's `match` now.
    fn told(&self) -> Value {
        self.graph.comparing()["match"].clone()
    }

    /// The pill's `match` once it isn't being measured.
    fn found(&self) -> Value {
        let t = Instant::now();
        while self.told()["state"] == "matching" {
            assert!(t.elapsed() < Duration::from_secs(60), "still measuring: {}", self.told());
            std::thread::sleep(Duration::from_millis(5));
        }
        self.told()
    }

    /// The gain sent to the engine last, in dB.
    fn down(&self) -> f64 {
        self.graph.inspect(|a| a.open.as_ref().unwrap().turned)
    }

    /// The gain the engine plays at now, in dB, after `ms` of playing.
    fn heard(&mut self, ms: usize) -> f64 {
        self.fill(ms * 48 / 128 + 1);
        let gain = self.graph.inspect(|a| a.inner.device().unwrap().player.monitor());
        20.0 * (gain as f64).log10()
    }

    /// From here each measurement is held back once it is made, until its [`Late`] lets it go.
    fn holding(&self) -> mpsc::Receiver<Late> {
        let (tx, rx) = mpsc::channel();
        let hold: Hold = Arc::new(move |ticket: &Ticket| {
            let (go, wait) = mpsc::channel();
            let _ = tx.send(Late(ticket.clone(), go));
            let _ = wait.recv();
        });
        *self.graph.inner.matcher.made.lock() = Some(hold);
        rx
    }

    /// Let `late` go, and wait until the actor has taken it or dropped it.
    fn arrives(&self, late: Late) {
        let was = self.graph.inner.matcher.arrived.load(Ordering::SeqCst);
        drop(late.1);
        let t = Instant::now();
        while self.graph.inner.matcher.arrived.load(Ordering::SeqCst) == was {
            assert!(t.elapsed() < Duration::from_secs(20), "it never arrived");
            std::thread::sleep(Duration::from_millis(1));
        }
        self.graph.inspect(|_| ());
    }
}

/// The next measurement made, within a minute.
fn next(held: &mpsc::Receiver<Late>) -> Late {
    held.recv_timeout(Duration::from_secs(60)).expect("a measurement")
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.011
}

// AGENT-50: a flip never waits for a measurement, and says they are being matched; both sides play
// as they are till then. Once it is made, the louder side is turned down where it plays, slowly,
// and from then on each flip brings its gain with its sound.
#[test]
fn a_flip_waits_for_no_measurement_and_then_brings_its_gain() {
    let mut rig = Rig::new();
    let held = rig.holding();
    let step = rig.louder();
    let m = rig.v(step, true);
    assert_eq!((&m["state"], &m["words"]), (&json!("matching"), &json!(["Matching…", "Matching…"])), "{m}");
    let late = next(&held);
    for before in [false, true, false] {
        assert_eq!(rig.v(step, before)["state"], json!("matching"), "a flip, and nothing to wait for");
        assert_eq!(rig.down(), 0.0);
    }
    assert_eq!(rig.heard(600), 0.0, "After, as it is");
    // It arrives while the louder side plays: half a second down.
    rig.arrives(late);
    let m = rig.told();
    assert_eq!((&m["state"], &m["words"]), (&json!("matched"), &json!(["Only louder: 2.0 dB", "Only louder: 2.0 dB"])), "{m}");
    let gain = m["match"]["gains"][1].as_f64().unwrap();
    assert!(gain < -1.0 && m["match"]["gains"][0] == json!(0.0), "{m}");
    assert_eq!(rig.down(), gain);
    let quarter = rig.heard(250);
    assert!(quarter < -0.2 && quarter > gain + 0.2, "on its way: {quarter} dB of {gain}");
    assert!(near(rig.heard(300), gain), "there after half a second");
    // Each flip is one message to the engine, the sound and its gain: they are numbered one after
    // the other, where a cell written by itself has a number of its own kind, and far above.
    let mut sent = vec![];
    for (before, want) in [(true, 0.0), (false, gain), (true, 0.0)] {
        rig.v(step, before);
        assert_eq!(rig.down(), want);
        assert!(near(rig.heard(12), want), "in 10 ms");
        sent.push(rig.graph.inspect(|a| a.open.as_ref().unwrap().sent.unwrap()));
    }
    assert!(sent[0] < 1 << 32 && sent[1..] == [sent[0] + 1, sent[0] + 2], "one message each: {sent:?}");
    assert!(held.try_recv().is_err(), "measured once");
}

// AGENT-50: a change that needs a new plan brings its gain the same way, in the plan's own message.
#[test]
fn a_flip_to_a_new_plan_brings_its_gain_too() {
    let mut rig = Rig::new();
    let step = rig.agents("tracks/bass.ts", "osc.sine(220), db(-8)", "osc.saw(220), db(-2)");
    rig.v(step, true);
    let m = rig.found();
    let gain = m["match"]["gains"][1].as_f64().unwrap();
    assert!(gain < -3.0, "{m}");
    assert_eq!(rig.heard(600), 0.0, "the quieter side stays as it is");
    for (before, want) in [(false, gain), (true, 0.0), (false, gain)] {
        rig.v(step, before);
        assert_eq!(rig.down(), want);
        assert!(near(rig.heard(50), want), "{want} dB");
    }
}

/// A way for a measurement to be late: what happened before it arrived, and whether the pill is
/// open after it, on something else to measure.
type Way = (&'static str, fn(&Rig, u64), bool);

// AGENT-51: a measurement that arrives late changes nothing, whatever made it late, and is not even
// kept. What is compared then is measured itself.
#[test]
fn a_late_measurement_never_touches_new_sound() {
    let ways: [Way; 9] = [
        ("the pill closed", |r, _| drop(r.graph.close_compare(r.token(), false).unwrap()), false),
        (
            "closed and opened again",
            |r, step| {
                r.graph.close_compare(r.token(), false).unwrap();
                r.v(step, true);
            },
            true,
        ),
        (
            "Esc on Before, a redo, and V again",
            |r, step| {
                r.v(step, true);
                r.graph.close_compare(r.token(), true).unwrap();
                r.graph.redo_step(r.token(), step).unwrap();
                r.v(step, true);
            },
            true,
        ),
        (
            "a newer change",
            |r, _| {
                r.graph.close_compare(r.token(), false).unwrap();
                let step = r.agents("song.ts", "db(-12)", "db(-3)");
                r.v(step, true);
            },
            true,
        ),
        ("the loop moved", |r, _| assert!(r.graph.set_loop(Some((8.0, 24.0)), Some(true)).unwrap().looping.is_some()), true),
        (
            "a mute",
            |r, _| {
                drop(r.graph.overlay(r.token(), overlay::Change { mute: [("keys".into(), true)].into(), ..Default::default() }).unwrap())
            },
            true,
        ),
        (
            "a solo",
            |r, _| {
                drop(r.graph.overlay(r.token(), overlay::Change { solo: [("bass".into(), true)].into(), ..Default::default() }).unwrap())
            },
            true,
        ),
        (
            "a pack's code changed",
            |r, _| {
                // As a build with that pack would have it: the same files, another hash of its packs.
                r.graph.inspect(|a| {
                    let o = a.open.as_mut().unwrap();
                    let accepted = o.session.accepted_arc();
                    let kept = o.matches.hashes.iter_mut().find(|(r, _)| std::ptr::eq(r.as_ptr(), Arc::as_ptr(&accepted))).unwrap();
                    kept.1.1 = Sha::of(b"another pack");
                });
            },
            true,
        ),
        (
            "another song opened",
            |r, _| {
                let other = small_song();
                r.graph.open(&other.0).unwrap();
                std::mem::forget(other);
            },
            false,
        ),
    ];
    for (name, late_by, open) in ways {
        let rig = Rig::new();
        let held = rig.holding();
        let step = rig.louder();
        rig.v(step, true);
        rig.v(step, false);
        let first = next(&held);
        late_by(&rig, step);
        rig.arrives(first);
        assert_eq!(rig.down(), 0.0, "{name}: nothing turned");
        assert_eq!(rig.graph.inspect(|a| a.open.as_ref().unwrap().matches.found.len()), 0, "{name}: nor kept");
        assert_eq!(rig.graph.comparing().is_null(), !open, "{name}");
        if open {
            assert_eq!(rig.told()["state"], json!("matching"), "{name}");
            // The next one was made for what is compared now, and is used.
            rig.arrives(next(&held));
            assert_eq!(rig.told()["state"], json!("matched"), "{name}");
        }
        assert!(held.try_recv().is_err(), "{name}: nothing else was measured");
    }
}

// AGENT-51: a build that lands with the pill open plays at 0 dB from its first moment, as what the
// old one was turned down by isn't its own: it doesn't even glide there from it.
#[test]
fn a_new_build_never_starts_at_the_old_ones_gain() {
    let mut rig = Rig::new();
    let step = rig.louder();
    rig.v(step, true);
    rig.found();
    rig.v(step, false);
    assert!(rig.heard(600) < -1.0);
    let held = rig.holding();
    rig.fixture.put("tracks/keys.ts", &rig.fixture.read("tracks/keys.ts").replace("osc.sine(660)", "osc.saw(550)"));
    assert!(rig.graph.poll());
    assert_eq!((&rig.told()["state"], rig.down()), (&json!("matching"), 0.0), "the pill is open on another After");
    assert_eq!(rig.heard(50), 0.0, "at 0 dB as soon as it plays");
    rig.arrives(next(&held));
    assert!(near(rig.heard(600), rig.told()["match"]["gains"][1].as_f64().unwrap()), "and then at its own");
}

// AGENT-51: a measurement that arrives in the middle of a flip leaves that flip as it was begun, and
// then turns the side it went to, not the one it left.
#[test]
fn a_measurement_in_the_middle_of_a_flip_turns_the_side_that_plays() {
    for (before, from) in [(true, false), (false, true)] {
        let rig = Rig::new();
        let held = rig.holding();
        let step = rig.louder();
        rig.v(step, true);
        rig.v(step, from);
        let late = next(&held);
        let matcher = rig.graph.inner.clone();
        rig.graph.inspect(move |a| {
            let mut late = Some(late);
            a.between_phases = Some(Box::new(move |_| {
                // The flip is sent, and the actor still busy with it: the measurement waits behind.
                if let Some(Late(_, go)) = late.take() {
                    drop(go);
                    std::thread::sleep(Duration::from_millis(50));
                    assert_eq!(matcher.matcher.arrived.load(Ordering::SeqCst), 0);
                }
            }));
        });
        assert_eq!(rig.v(step, before)["state"], json!("matching"));
        let m = rig.found();
        let side = usize::from(!before);
        assert_eq!(json!(rig.down()), m["match"]["gains"][side], "to {}: {m}", NAMES[side]);
    }
}

// AGENT-50: the loop moved with the pill open is measured over its new bars, and the numbers of the
// old ones go at once; back where it was, they are found again. A pill opened with no loop keeps the
// bars of its press, wherever the playhead went.
#[test]
fn a_loop_that_moves_is_measured_again() {
    let mut rig = Rig::new();
    rig.graph.seek(17.0).unwrap();
    let step = rig.louder();
    rig.v(step, true);
    assert_eq!(rig.found()["bars"], json!([5, 12]), "from the bar of the press");
    rig.graph.seek(2.0).unwrap();
    rig.fill(4);
    rig.v(step, false);
    assert_eq!((&rig.told()["bars"], &rig.told()["state"]), (&json!([5, 12]), &json!("matched")), "and stays there");
    let gain = rig.down();
    assert!(gain < 0.0);
    let held = rig.holding();
    rig.graph.set_loop(Some((0.0, 8.0)), Some(true)).unwrap();
    let late = next(&held);
    assert_eq!((late.0.range.bars, rig.down()), ((1, 2), 0.0), "other bars: 0 dB until they are measured");
    assert_eq!((&rig.told()["bars"], &rig.told()["state"]), (&json!([1, 2]), &json!("matching")));
    rig.arrives(late);
    assert!(rig.down() < 0.0);
    rig.graph.set_loop(None, Some(false)).unwrap();
    rig.graph.inspect(|_| ());
    assert_eq!((&rig.told()["bars"], rig.down()), (&json!([5, 12]), gain), "found again");
    assert!(held.try_recv().is_err(), "and not measured");
}

// AGENT-50: V again on the same change waits for nothing: its numbers are kept while the song is
// open, and its first flip has them.
#[test]
fn v_again_on_the_same_change_measures_nothing() {
    let rig = Rig::new();
    let mut told = steps_of(&rig.graph);
    let step = rig.louder();
    rig.v(step, true);
    let m = rig.found();
    rig.graph.close_compare(rig.token(), false).unwrap();
    let held = rig.holding();
    assert_eq!(rig.v(step, true), m, "at once");
    assert_eq!(rig.v(step, false), m);
    assert_eq!(json!(rig.down()), m["match"]["gains"][1]);
    assert!(held.recv_timeout(Duration::from_millis(100)).is_err(), "nothing measured");
    // Each change of the pill said the match that went with it.
    let t = Instant::now();
    let mut events: Vec<Value> = vec![];
    while events.len() < 5 && t.elapsed() < Duration::from_secs(3) {
        while let Ok(e) = told.try_recv() {
            events.extend(Some(serde_json::from_str::<Value>(&e).unwrap()).filter(|e| e["t"] == "compare"));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let states: Vec<&Value> = events.iter().map(|e| &e["match"]["state"]).collect();
    let (matching, matched) = (&json!("matching"), &json!("matched"));
    assert_eq!(states, [matching, matched, &Value::Null, matched, matched], "{events:?}");
}

// AGENT-50, MON-16: whatever closes the pill puts the song back at 0 dB: Esc, another action, an edit,
// an undo, its window's socket closing (a crash closes it too), a save outside, another song.
#[test]
fn whatever_closes_the_pill_ends_the_gain() {
    type Close = (&'static str, fn(&Rig, u64));
    let ways: [Close; 7] = [
        ("Esc on After", |r, _| drop(r.graph.close_compare(r.token(), true).unwrap())),
        ("another action", |r, _| drop(r.graph.close_compare(r.token(), false).unwrap())),
        ("an edit", |r, _| {
            let text = r.fixture.read("song.ts");
            r.graph.write_file(Some(r.token()), "song.ts", &text, &text.replace("db(-12)", "db(-13)")).unwrap();
        }),
        ("an undo", |r, step| drop(r.graph.undo_step(r.token(), step).unwrap())),
        ("the socket", |r, _| r.graph.page_gone(None, false)),
        ("a save outside", |r, _| {
            r.fixture.put("tracks/keys.ts", &r.fixture.read("tracks/keys.ts").replace("660", "550"));
            let t = Instant::now();
            while !r.graph.comparing().is_null() && t.elapsed() < Duration::from_secs(3) {
                r.graph.watch();
                std::thread::sleep(Duration::from_millis(20));
            }
        }),
        ("another song", |r, _| {
            let other = small_song();
            r.graph.open(&other.0).unwrap();
            std::mem::forget(other);
        }),
    ];
    for (name, close) in ways {
        let mut rig = Rig::new();
        rig.graph.transport("play").unwrap();
        let step = rig.louder();
        rig.v(step, true);
        rig.found();
        rig.v(step, false);
        assert!(rig.heard(600) < -1.0, "{name}: After is turned down");
        close(&rig, step);
        assert_eq!((rig.graph.comparing(), rig.down()), (Value::Null, 0.0), "{name}");
        assert_eq!(rig.heard(600), 0.0, "{name}: as it is again");
    }
}

// AGENT-50: with the switch off, no side is turned down, and the pill says how much louder each is;
// on again, it is matched at once. It is the musician's: an agent is refused.
#[test]
fn the_switch_turns_the_match_off_and_on() {
    let mut rig = Rig::new();
    let step = rig.louder();
    let t = rig.token();
    rig.v(step, true);
    let gains = rig.found()["match"]["gains"].clone();
    rig.v(step, false);
    assert!(rig.heard(600) < -1.0);
    let refused = as_caller(Caller::agent(Some("Claude"), None), || rig.graph.compare_match(t, false)).unwrap_err();
    assert!(refused.to_string().contains("agents can't do this"), "{refused}");
    let v = rig.graph.compare_match(t, false).unwrap()["comparing"]["match"].clone();
    assert_eq!((&v["on"], &v["match"]["gains"], rig.down()), (&json!(false), &gains, 0.0), "told, and not turned: {v}");
    assert_eq!(v["words"], json!(["2.0 dB quieter", "2.0 dB louder"]));
    assert_eq!(rig.heard(600), 0.0);
    rig.v(step, true);
    rig.v(step, false);
    assert_eq!(rig.down(), 0.0, "a flip too");
    rig.graph.compare_match(t, true).unwrap();
    assert_eq!(json!(rig.down()), gains[1]);
    // With no pill open it is only remembered; another song's is refused.
    rig.graph.close_compare(t, false).unwrap();
    assert_eq!(rig.graph.compare_match(t, false).unwrap(), json!({"comparing": null}));
    assert!(rig.graph.compare_match(t + 1, true).is_err() && !rig.graph.inner.matcher.on());
}

// AGENT-50, RENDER-1: a song that uses plugins isn't matched, says so, and plays on as it is: its
// plugins are neither borrowed nor paused.
#[test]
fn a_song_with_plugins_says_so_and_plays_on() {
    m2_plugins::probe::install();
    let f = small_song();
    let keys = f
        .read("tracks/keys.ts")
        .replace("{ db, track }", "{ db, plugin, track }")
        .replace("osc.sine(660)", "plugin(\"clap:m2.probe\", { in: osc.sine(660) })");
    f.put("tracks/keys.ts", &keys);
    let mut rig = Rig::of(f);
    rig.graph.transport("play").unwrap();
    let handles = |r: &mut Rig| r.driver.engine().unwrap().current().unwrap().plugin_handles();
    let (held, was) = (rig.holding(), handles(&mut rig));
    assert_eq!(was.len(), 1);
    let step = rig.louder();
    let m = rig.v(step, true);
    assert_eq!(
        (&m["state"], &m["words"]),
        (&json!("not matched"), &json!(["Not matched: this song uses plugins", "Not matched: this song uses plugins"])),
        "{m}"
    );
    assert_eq!((&m["why"], &m["match"], &m["a"]), (&json!("this song uses plugins"), &Value::Null, &Value::Null));
    rig.v(step, false);
    assert_eq!((rig.heard(100), rig.down()), (0.0, 0.0));
    assert!(held.recv_timeout(Duration::from_millis(100)).is_err(), "nothing was measured");
    assert_eq!(handles(&mut rig), was, "the same instances play");
    assert_eq!(rig.graph.inspect(|a| a.inner.activity().paused), None);
}

// MON-16: an export with the pill open and After turned down has the bytes of one with it closed.
#[test]
fn an_export_is_byte_identical_with_after_turned_down() {
    let rig = Rig::new();
    let step = rig.louder();
    let export = |name: &str| {
        let path = rig.fixture.0.join(name);
        rig.graph.export(Length::Seconds(0.5)).unwrap().render.write(&path, |_| {}).unwrap();
        std::fs::read(&path).unwrap()
    };
    let closed = export("closed.wav");
    rig.v(step, true);
    rig.found();
    rig.v(step, false);
    assert!(rig.down() < 0.0);
    assert!(export("open.wav") == closed, "the same bytes");
}

// AGENT-50: measuring stops once nothing wants it: a pill that closes while its bars are measured
// posts nothing, and what is compared next needn't wait for it to finish.
#[test]
fn a_measurement_nobody_wants_stops() {
    let rig = Rig::new();
    rig.graph.set_loop(Some((0.0, 360.0)), Some(true)).unwrap();
    let step = rig.louder();
    rig.v(step, true);
    let one = rig.graph.inner.matcher.one.clone();
    let t = Instant::now();
    while one.try_lock().is_some() {
        assert!(t.elapsed() < Duration::from_secs(20), "it never began");
        std::thread::yield_now();
    }
    rig.graph.close_compare(rig.token(), false).unwrap();
    let asked = Instant::now();
    drop(one.lock());
    eprintln!("3 minutes of loop, stopped after {:.0} ms", asked.elapsed().as_secs_f64() * 1e3);
    rig.graph.inspect(|_| ());
    assert_eq!(rig.graph.inner.matcher.arrived.load(Ordering::SeqCst), 0, "it was stopped, not finished");
}

/// A copy of the example `name`.
fn example(name: &str) -> Fixture {
    let f = Fixture::new();
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name);
    let mut stack = vec![from.clone()];
    while let Some(d) = stack.pop() {
        for p in std::fs::read_dir(&d).unwrap().flatten().map(|e| e.path()) {
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let to = f.0.join(p.strip_prefix(&from).unwrap());
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(&p, to).unwrap();
        }
    }
    f
}

// AGENT-50: what is measured is what is heard. A loop of each example that plays round is within
// 0.3 LU of the number V takes for it.
#[test]
fn what_v_measures_is_as_loud_as_what_plays() {
    for name in ["arp", "first-song", "resample", "sampler", "sounds"] {
        let mut rig = Rig::of(example(name));
        let (rev, set) = rig.graph.inspect(|a| {
            let o = a.open.as_ref().unwrap();
            (o.session.accepted_arc(), o.session.packages.clone())
        });
        let beats = (0.0, 16.0);
        let range = range(&rev, Some(beats), 1);
        let found = matching([rev.clone(), rev.clone()], &set, range, &Overlays::default(), Threads::Exactly(1), &AtomicBool::new(false));
        let Some(Matching::Measured(c)) = found else { panic!("{name}: {found:?}") };
        let measured = c.a.own.lufs.unwrap();
        rig.graph.set_loop(Some(beats), Some(true)).unwrap();
        rig.graph.transport("play").unwrap();
        let (span, rate) = (range.span(&rev), rev.project.sample_rate());
        let round = ((span.to - span.from) * rate as f64).round() as usize;
        // The second time round: the loop's end rings on into its start.
        let played = rig.fill((2 * round).div_ceil(128));
        let sound = m2_editor::compare::Sound { rate, frames: played[round..2 * round].to_vec() };
        let wav = rig.fixture.0.join("played.wav");
        sound.write(std::fs::File::create(&wav).unwrap(), 0.0).unwrap();
        let files = pair(Sides::Files([wav.clone(), wav]), NAMES, &Options::default(), &AtomicBool::new(false)).unwrap();
        let heard = files.compared.a.own.lufs.unwrap();
        eprintln!("{name}: V takes {measured:.2} LUFS, it plays at {heard:.2}");
        assert!((measured - heard).abs() < 0.3, "{name}: V takes {measured:.2} LUFS, it plays at {heard:.2}");
    }
}
