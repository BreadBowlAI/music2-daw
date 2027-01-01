//! A phrase moved with its automation (ARR-10), on the first song with lanes of its own: a bass
//! line held over both edges of beats 8 to 16, a cutoff curve through them with two points on beat
//! 8, and hats in clips of their own.

use std::collections::BTreeMap;

use m2_session::Session;
use m2_song::lane::ControlLane;
use m2_song::{ClipId, LaneAddr, LaneData};

use crate::EditError;
use crate::clips::{ClipRef, ClipsEdited, Gesture, before, edit, edit_since, same_place};
use crate::import::{self, Source, Target};
use crate::testing::{Fixture, MANIFEST, files_under, fixture};

const BASS: &str = r##"{"clips": [
  {"id": "b0000001", "start": 0, "length": 32, "notes": [
    {"pitch": "E2", "start": 6, "length": 4, "velocity": 0.5},
    {"pitch": "F2", "start": 8, "length": 1, "velocity": 0.6},
    {"pitch": "F#2", "start": 10, "length": 2, "velocity": 0.7},
    {"pitch": "G2", "start": 15, "length": 3, "velocity": 0.8},
    {"pitch": "G#2", "start": 16, "length": 1, "velocity": 0.9},
    {"pitch": "A2", "start": 20, "length": 2, "velocity": 1}
  ]}
]}
"##;

const CUTOFF: &str = r##"{"unit": "hz", "clips": [
  {"id": "c0000001", "start": 0, "length": 32, "points": [[0, 300], [8, 500], [8, 700], [16, 1500], [32, 2300]]}
]}
"##;

const HATS: &str = r##"{"clips": [
  {"id": "h0000001", "start": 8, "length": 8, "notes": [
    {"pitch": "C4", "start": 0, "length": 1, "velocity": 0.8},
    {"pitch": "C4", "start": 7, "length": 1, "velocity": 0.8}
  ]},
  {"id": "h0000002", "start": 16, "length": 8, "notes": [
    {"pitch": "C#4", "start": 0, "length": 1, "velocity": 0.8}
  ]}
]}
"##;

/// Less than a millionth of a beat, and more than a sum of beats misses by.
const EPS: f64 = 1e-9;

const LANES: [&str; 3] = ["bass/notes", "bass/cutoff", "hats/hits"];

fn addr(lane: &str) -> LaneAddr {
    let (m, l) = lane.split_once('/').unwrap();
    LaneAddr::new(m, l).unwrap()
}

fn opened(f: &Fixture) -> Session {
    let s = f.open();
    let bad: Vec<_> = s.accepted().compiled.problems.iter().filter(|d| d.code.starts_with("lane.")).collect();
    assert!(s.draft_errors.is_empty() && bad.is_empty(), "{:?} {bad:?}", s.draft_errors);
    s
}

fn song() -> (Fixture, Session) {
    let f = fixture("examples/first-song");
    f.write("data/bass/notes.json", BASS);
    f.write("data/bass/cutoff.json", CUTOFF);
    f.write("data/hats/hits.json", HATS);
    let s = opened(&f);
    (f, s)
}

fn phrase(lanes: &[&str], start: f64, end: f64, by: f64) -> Gesture {
    Gesture::MovePhrase { lanes: lanes.iter().map(|l| addr(l)).collect(), start, end, by, copy: false }
}

fn copied(lanes: &[&str], start: f64, end: f64, by: f64) -> Gesture {
    Gesture::MovePhrase { lanes: lanes.iter().map(|l| addr(l)).collect(), start, end, by, copy: true }
}

fn go(s: &mut Session, g: Gesture) -> ClipsEdited {
    edit(s, &g).unwrap_or_else(|e| panic!("{g:?}: {e}"))
}

fn go_as(s: &mut Session, g: Gesture, tx: &str) {
    edit_since(s, &g, tx, None).unwrap_or_else(|e| panic!("{g:?}: {e}"));
}

/// What refuses `g`, in words; nothing of the song's data is written.
fn refused(f: &Fixture, s: &mut Session, g: Gesture) -> String {
    let before = files(f);
    let said = match edit(s, &g) {
        Err(EditError::Rejected(why) | EditError::Missing(why)) => why,
        other => panic!("{g:?}: {other:?}"),
    };
    assert_eq!(files(f), before, "nothing written");
    said
}

fn files(f: &Fixture) -> BTreeMap<String, String> {
    let name = |p: &std::path::Path| p.strip_prefix(&f.0).unwrap().to_string_lossy().into_owned();
    files_under(&f.0.join("data")).iter().map(|p| (name(p), std::fs::read_to_string(p).unwrap())).collect()
}

/// Each clip of `lane` in order, as `id start+length [what is in it]`: notes as
/// `pitch@start+length`, points as `beat:value`, audio as its offset and fades. A new id is `*`.
fn lane(s: &Session, lane: &str) -> Vec<String> {
    let a = addr(lane);
    let n = m2_song::lane::number;
    let id = |id: &Option<String>| match id.as_deref() {
        Some(i) if i.ends_with("000001") || i.ends_with("000002") => i.to_string(),
        Some(i) if ClipId::valid(i) => "*".into(),
        other => format!("{other:?}"),
    };
    let row = |i: &Option<String>, start: f64, length: f64, what: Vec<String>| {
        format!("{} {}+{} [{}]", id(i), n(start), n(length), what.join(" "))
    };
    match &**s.accepted().compiled.data.lane(a.module.as_str(), a.lane.as_str()).unwrap() {
        LaneData::Notes(cs) => cs
            .iter()
            .map(|c| {
                let notes = c.notes.iter().map(|x| format!("{}@{}+{}", n(x.pitch), n(x.start), n(x.length)));
                row(&c.id, c.start, c.length, notes.collect())
            })
            .collect(),
        LaneData::Control { clips, .. } => clips
            .iter()
            .map(|c| row(&c.id, c.start, c.length, c.points.iter().map(|(b, v)| format!("{}:{}", n(*b), n(*v))).collect()))
            .collect(),
        LaneData::Steps { clips, .. } => clips
            .iter()
            .map(|c| {
                let points = c.points.iter().map(|(b, v)| format!("{}:{}", n(*b), serde_json::to_string(v).unwrap()));
                row(&c.id, c.start, c.length, points.collect())
            })
            .collect(),
        LaneData::Audio(cs) => cs
            .iter()
            .map(|c| row(&c.id, c.start, c.length, vec![format!("offset {} fades {}/{}", n(c.offset), n(c.fade_in), n(c.fade_out))]))
            .collect(),
    }
}

/// Each note of a lane as it sounds: its pitch, its start and its end, in order.
fn sounding(s: &Session, lane: &str) -> Vec<(f64, f64, f64)> {
    let a = addr(lane);
    let mut out: Vec<(f64, f64, f64)> =
        s.accepted().compiled.data.notes(a.module.as_str(), a.lane.as_str()).iter().map(|n| (n.pitch, n.start, n.end)).collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    out
}

/// What the cutoff plays at `beat`; the knob's own is -1 here, which no point is.
fn cutoff(s: &Session, beat: f64) -> f64 {
    s.accepted().compiled.data.control("bass", "cutoff").value_at(beat, -1.0)
}

// ARR-10: half a beat later, a phrase's notes and its curve go together, as one edit. A note held
// over an edge keeps its length, a note on the first edge goes and one on the last stays, and the
// two points on beat 8 part: the last value before it stays, the one it steps to goes.
#[test]
fn a_phrase_moves_with_its_automation() {
    let (_f, mut s) = song();
    let done = go(&mut s, phrase(&LANES, 8.0, 16.0, 0.5));
    assert_eq!(lane(&s, "bass/notes"), ["b0000001 0+10 [40@6+4]", "* 8.5+10 [41@0+1 42@2+2 43@7+3]", "* 16+16 [44@0+1 45@4+2]"]);
    assert_eq!(lane(&s, "bass/cutoff"), ["c0000001 0+8.5 [0:300 8:500]", "* 8.5+8 [0:700 8:1500]", "* 16+16 [0:1500 16:2300]"]);
    assert_eq!(lane(&s, "hats/hits"), ["h0000001 8.5+8 [60@0+1 60@7+1]", "h0000002 16+8 [61@0+1]"], "a clip inside keeps its id");
    let made: Vec<String> = done.made.iter().map(|(l, _)| l.to_string()).collect();
    assert_eq!(made, ["bass/cutoff", "bass/cutoff", "bass/notes", "bass/notes"], "each new part is named (AGENT-30)");
    assert_eq!(done.files, ["data/bass/cutoff.json", "data/bass/notes.json", "data/hats/hits.json"]);
}

// ARR-10: every note sounds for as long as it did, the phrase's by the same half beat later, and
// the velocities go with them.
#[test]
fn no_note_is_cut_short() {
    let (_f, mut s) = song();
    let before = sounding(&s, "bass/notes");
    go(&mut s, phrase(&LANES, 8.0, 16.0, 0.5));
    let after: Vec<(f64, f64, f64)> = before
        .into_iter()
        .map(|(p, start, end)| if (8.0..16.0).contains(&start) { (p, start + 0.5, end + 0.5) } else { (p, start, end) })
        .collect();
    assert_eq!(sounding(&s, "bass/notes"), after);
    let velocity = |s: &Session| {
        let mut v: Vec<(f64, f64)> = s.accepted().compiled.data.notes("bass", "notes").iter().map(|n| (n.pitch, n.velocity)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    };
    assert_eq!(velocity(&s), [(40.0, 0.5), (41.0, 0.6), (42.0, 0.7), (43.0, 0.8), (44.0, 0.9), (45.0, 1.0)]);
}

// ARR-10: the beats a move leaves inside one curve hold the value played just before them, near
// and far, later and earlier: the knob's own value is never heard there.
#[test]
fn the_gap_a_move_leaves_holds_its_value() {
    for (by, held, at) in [
        // Half a beat later: beats 8 to 8.5 hold what beat 8 came from.
        (0.5, 500.0, &[8.0, 8.25, 8.49][..]),
        // Its own length later, and further: all of beats 8 to 16.
        (8.0, 500.0, &[8.0, 12.0, 15.99][..]),
        (12.0, 500.0, &[8.0, 12.0, 15.99][..]),
        // Half a beat earlier: beats 15.5 to 16 hold what the phrase ended on.
        (-0.5, 1500.0, &[15.5, 15.75, 15.99][..]),
    ] {
        let (_f, mut s) = song();
        go(&mut s, phrase(&["bass/cutoff"], 8.0, 16.0, by));
        for beat in at {
            assert_eq!(cutoff(&s, *beat), held, "moved by {by}, at beat {beat}");
        }
        for k in 0..32 * 16 {
            let beat = k as f64 / 16.0;
            assert!(cutoff(&s, beat) > 0.0, "moved by {by}, the knob's own value plays at beat {beat}");
        }
    }
    // Further back than it is long: beats 12 to 16 of a phrase moved 6 beats earlier.
    let (_f, mut s) = song();
    go(&mut s, phrase(&["bass/cutoff"], 12.0, 16.0, -6.0));
    assert_eq!([12.0, 14.0, 15.99].map(|b| cutoff(&s, b)), [1100.0; 3]);
    // Where nothing of the clip follows, nothing is held: the clip ends where its music does.
    let (_f, mut s) = song();
    go(&mut s, phrase(&["bass/cutoff"], 24.0, 32.0, 16.0));
    assert_eq!(cutoff(&s, 24.0), -1.0);
}

// ARR-10, FMT-8a: what the phrase lands on stays as it is, to the byte. Its notes play with the
// phrase's; of two curves, the one that starts later plays.
#[test]
fn what_it_lands_on_is_kept() {
    let (f, mut s) = song();
    f.write(
        "data/bass/cutoff.json",
        "{\"unit\": \"hz\", \"clips\": [\n  {\"id\": \"c0000001\", \"start\": 8, \"length\": 8, \"points\": [[0, 700], [8, 1500]]},\n  {\"id\": \"c0000002\", \"start\": 16, \"length\": 8, \"points\": [[0, 400], [8, 800]]}\n]}\n",
    );
    assert!(s.refresh());
    let line = |f: &Fixture, file: &str, id: &str| f.read(file).lines().find(|l| l.contains(id)).unwrap().trim_end_matches(',').to_string();
    let next = |f: &Fixture| (line(f, "data/bass/cutoff.json", "c0000002"), line(f, "data/hats/hits.json", "h0000002"));
    let was = next(&f);
    go(&mut s, phrase(&["bass/cutoff", "hats/hits"], 8.0, 16.0, 0.5));
    assert_eq!(next(&f), was);
    assert_eq!(sounding(&s, "hats/hits"), [(60.0, 8.5, 9.5), (60.0, 15.5, 16.5), (61.0, 16.0, 17.0)]);
    assert_eq!([15.75, 16.0, 20.0].map(|b| cutoff(&s, b)), [1425.0, 400.0, 600.0]);
    // Earlier, onto a curve that starts sooner: the phrase's plays.
    let (_f, mut s) = song();
    go(&mut s, phrase(&["bass/cutoff"], 8.0, 16.0, -0.5));
    assert_eq!([7.25, 7.5, 15.5].map(|b| cutoff(&s, b)), [481.25, 700.0, 1500.0]);
}

// ARR-10: of two curves that start together, the phrase's plays, whatever the ids: moved by just its
// own length, onto the beat a clip that stays starts on, and copied there. Ids are drawn, so each is
// tried often enough that luck can't pass it.
#[test]
fn it_plays_over_a_curve_that_starts_with_it() {
    let two = |a: &str, b: &str| {
        format!(
            "{{\"unit\": \"hz\", \"clips\": [\n  {{\"id\": \"{a}\", \"start\": 8, \"length\": 8, \"points\": [[0, 700]]}},\n  {{\"id\": \"{b}\", \"start\": 16, \"length\": 12, \"points\": [[0, 400]]}}\n]}}\n"
        )
    };
    let ids = |s: &Session| match &**s.accepted().compiled.data.lane("bass", "cutoff").unwrap() {
        LaneData::Control { clips, .. } => clips.iter().map(|c| c.id.clone().unwrap()).collect::<Vec<_>>(),
        _ => unreachable!(),
    };
    let (f, mut s) = song();
    for n in 0..12 {
        let tx = format!("tx-{n}");
        // Cut out of one curve: beat 16 is where the phrase lands and where the rest of it starts.
        go_as(&mut s, phrase(&["bass/cutoff"], 8.0, 16.0, 8.0), &tx);
        assert_eq!([16.0, 20.0, 24.0].map(|b| cutoff(&s, b)), [700.0, 1100.0, 1900.0], "{tx}");
        s.undo().unwrap();
        // Back to where the curve itself starts.
        go_as(&mut s, phrase(&["bass/cutoff"], 8.0, 16.0, -8.0), &tx);
        assert_eq!([0.0, 4.0, 12.0, 16.0].map(|b| cutoff(&s, b)), [700.0, 1100.0, 1500.0, 1500.0], "{tx}");
        s.undo().unwrap();
    }
    for (a, b, keeps) in [("c0000001", "c0000002", false), ("c0000002", "c0000001", true)] {
        f.write("data/bass/cutoff.json", two(a, b));
        assert!(s.refresh());
        for n in 0..12 {
            let tx = format!("tx-{a}-{n}");
            for g in [phrase(&["bass/cutoff"], 8.0, 16.0, 8.0), copied(&["bass/cutoff"], 8.0, 16.0, 8.0)] {
                let copy = matches!(g, Gesture::MovePhrase { copy: true, .. });
                go_as(&mut s, g, &tx);
                assert_eq!([16.0, 23.9, 24.0].map(|b| cutoff(&s, b)), [700.0, 700.0, 400.0], "{tx}");
                let now = ids(&s);
                assert!(now.contains(&b.to_string()), "what it lands on keeps its id: {now:?}");
                assert_eq!(now.contains(&a.to_string()), copy || keeps, "a new id only where the old one would lose: {now:?}");
                s.undo().unwrap();
            }
        }
    }
}

/// The cutoff's lane written with these clips, each `(id, start, length, points)`.
fn curves(f: &Fixture, s: &mut Session, clips: &[(&str, f64, f64, &str)]) -> String {
    let line = |(id, start, length, points): &(&str, f64, f64, &str)| {
        format!("  {{\"id\": \"{id}\", \"start\": {start}, \"length\": {length}, \"points\": [{points}]}}")
    };
    let text = format!("{{\"unit\": \"hz\", \"clips\": [\n{}\n]}}\n", clips.iter().map(line).collect::<Vec<_>>().join(",\n"));
    f.write("data/bass/cutoff.json", &text);
    assert!(s.refresh(), "{text}");
    text
}

/// The cutoff's clips, each with its id, its start as written and the first value in it.
fn placed(s: &Session) -> Vec<(String, f64, f64)> {
    match &**s.accepted().compiled.data.lane("bass", "cutoff").unwrap() {
        LaneData::Control { clips, .. } => clips.iter().map(|c| (c.id.clone().unwrap(), c.start, c.points[0].1)).collect(),
        _ => unreachable!(),
    }
}

// ARR-10, FMT-11 (F4 of #298): whatever id the clip it lands on has, up to the last but one there
// is, the phrase plays, moved or copied, and that clip keeps its id and its line. Undo and redo put
// back what was there to the byte.
#[test]
fn it_plays_over_the_highest_ids() {
    let (f, mut s) = song();
    for top in ["zzzzzzzy", "zzzzzzzz", "zzzzzzzz0", "zzzzzzzzzzzzzzz", "yzzzzzzzzzzzzzzz", "zzzzzzzzzzzzzzzy"] {
        for copy in [false, true] {
            let was = curves(&f, &mut s, &[("c0000001", 0.0, 4.0, "[0, 300]"), (top, 8.0, 4.0, "[0, 1500]")]);
            let g = if copy { copied(&["bass/cutoff"], 0.0, 4.0, 8.0) } else { phrase(&["bass/cutoff"], 0.0, 4.0, 8.0) };
            go(&mut s, g);
            assert_eq!([8.0, 10.0, 11.99].map(|b| cutoff(&s, b)), [300.0; 3], "over {top}, copy {copy}: {:?}", placed(&s));
            assert_eq!(cutoff(&s, 2.0), if copy { 300.0 } else { -1.0 });
            let line = was.lines().find(|l| l.contains(top)).unwrap().trim_end_matches(',');
            let now = f.read("data/bass/cutoff.json");
            assert!(now.lines().any(|l| l.trim_end_matches(',') == line), "{top} stays as it was: {now}");
            assert_eq!(now.contains("c0000001"), copy, "a new id only where the old one would lose");
            assert!(placed(&s).iter().all(|(id, ..)| ClipId::valid(id)), "{:?}", placed(&s));
            s.undo().unwrap();
            assert_eq!(f.read("data/bass/cutoff.json"), was);
            s.redo().unwrap();
            assert_eq!((f.read("data/bass/cutoff.json"), cutoff(&s, 8.0)), (now.clone(), 300.0));
            let again = opened(&f);
            assert_eq!(placed(&again), placed(&s), "closed and opened again");
        }
    }
}

// ARR-10 (F4 of #298): the sound, not only the lane: a phrase moved onto the clip `zzzzzzzz` renders
// as a song does whose cutoff has the phrase's clip there and no other.
#[test]
fn what_is_rendered_is_the_phrase() {
    let (f, mut s) = song();
    let sound = |s: &Session| {
        let rev = s.accepted();
        m2_runtime::Renderer::new(&rev.compiled.flat, &rev.compiled.data, &s.packages, 48_000).unwrap().render(6.5).unwrap()
    };
    curves(&f, &mut s, &[("zzzzzzzz", 8.0, 4.0, "[0, 1500]")]);
    let old = sound(&s);
    curves(&f, &mut s, &[("c0000001", 8.0, 4.0, "[0, 300]")]);
    let want = sound(&s);
    assert!(want != old, "the two are told apart");
    curves(&f, &mut s, &[("c0000001", 0.0, 4.0, "[0, 300]"), ("zzzzzzzz", 8.0, 4.0, "[0, 1500]")]);
    go(&mut s, phrase(&["bass/cutoff"], 0.0, 4.0, 8.0));
    assert!(sound(&s) == want, "the same samples");
}

// ARR-10 (F4 of #298): over the last id there is, sixteen `z`s, no id plays, so the phrase is refused
// in words on every lane it names; so are two that start together where only one id is left.
#[test]
fn it_is_refused_where_no_id_is_left() {
    let (f, mut s) = song();
    let n = |s: &Session| s.accepted().number;
    curves(&f, &mut s, &[("c0000001", 0.0, 4.0, "[0, 300]"), ("zzzzzzzzzzzzzzzz", 8.0, 4.0, "[0, 1500]")]);
    let was = n(&s);
    for g in [phrase(&LANES, 0.0, 4.0, 8.0), copied(&LANES, 0.0, 4.0, 8.0)] {
        let why = refused(&f, &mut s, g);
        assert!(why.contains("`zzzzzzzzzzzzzzzz`") && why.contains("bar 3") && why.contains("No id is left after"), "{why}");
    }
    curves(
        &f,
        &mut s,
        &[("a0000001", 0.0, 4.0, "[0, 200]"), ("c0000001", 0.0, 4.0, "[0, 300]"), ("zzzzzzzzzzzzzzzy", 8.0, 4.0, "[0, 1500]")],
    );
    refused(&f, &mut s, phrase(&LANES, 0.0, 4.0, 8.0));
    assert_eq!((n(&s), cutoff(&s, 8.0)), (was + 1, 1500.0), "one revision for the file written here, none for a refusal");
    // Beside it, and with an id left, it goes.
    go(&mut s, phrase(&["bass/cutoff"], 0.0, 4.0, 7.0));
    assert_eq!([7.0, 8.0].map(|b| cutoff(&s, b)), [300.0, 1500.0]);
}

// ARR-10, KIT-11 (F4 of #298): two places a millionth of a beat apart or less are one. A phrase whose
// sum misses the start of a clip that stays by a hair starts exactly there, and plays; one further
// off keeps its place, and the later of the two plays.
#[test]
fn a_hair_off_is_the_same_place() {
    let (f, mut s) = song();
    let third = 1.0 / 3.0;
    for (start, by, stays) in [
        // 0.1 + 0.7 is 0.7999999999999999.
        (0.1, 0.7, 0.8),
        (0.1, 0.7, 0.8 + 4e-7),
        (0.1, 0.7, 0.8 - 4e-7),
        (0.1, 0.7, 0.800001),
        (0.1, 0.7, 0.799999),
        (third, 2.0 * third, 1.0),
        (third, 1.0, 1.333333),
        (8.0, -7.3, 0.7),
        (100.1, 1.2, 101.3),
    ] {
        for (id, copy) in [("c0000002", false), ("a0000002", false), ("zzzzzzzz", false), ("c0000002", true)] {
            curves(&f, &mut s, &[("c0000001", start, 0.5, "[0, 300]"), (id, stays, 4.0, "[0, 1500]")]);
            let edges = (["bass/cutoff"], start, start + 0.5, by);
            go(&mut s, if copy { copied(&edges.0, edges.1, edges.2, edges.3) } else { phrase(&edges.0, edges.1, edges.2, edges.3) });
            let what = format!("{start} by {by} onto {id} at {stays}: {:?}", placed(&s));
            assert_eq!([stays, stays + 0.25, stays + 0.49].map(|b| cutoff(&s, b)), [300.0; 3], "{what}");
            assert_eq!(cutoff(&s, stays + 0.6), 1500.0, "{what}");
            let starts: Vec<f64> = placed(&s).iter().filter(|c| c.1 != start).map(|c| c.1).collect();
            assert_eq!(starts, [stays, stays], "{what}");
            assert!(placed(&s).iter().any(|c| c.0 == id && c.2 == 1500.0), "what stays keeps its id: {what}");
        }
    }
    // Three millionths apart are two places: the later start plays, and neither moves to the other.
    for (stays, plays) in [(0.800003, 1500.0), (0.799997, 300.0)] {
        curves(&f, &mut s, &[("c0000001", 0.1, 0.5, "[0, 300]"), ("c0000002", stays, 4.0, "[0, 1500]")]);
        go(&mut s, phrase(&["bass/cutoff"], 0.1, 0.6, 0.7));
        assert_eq!((cutoff(&s, 1.0), placed(&s).iter().any(|c| c.1 == stays)), (plays, true), "{:?}", placed(&s));
    }
}

// ARR-10: a phrase that lands on nothing carries no float noise: there and back is the same file, on
// every lane. What isn't noise is kept: a third of a beat isn't rounded to a millionth.
#[test]
fn a_start_carries_no_noise() {
    let (f, mut s) = song();
    for (start, by, lands) in [(0.1, 0.7, 0.8), (0.7, 0.1, 0.8), (2.25, 0.125, 2.375), (0.3, -0.1, 0.2)] {
        let was = curves(&f, &mut s, &[("c0000001", start, 0.5, "[0, 300]")]);
        f.write("data/hats/hits.json", format!("{{\"clips\": [\n  {{\"id\": \"h0000001\", \"start\": {start}, \"length\": 0.5, \"notes\": [\n    {{\"pitch\": \"C4\", \"start\": 0, \"length\": 0.25, \"velocity\": 0.8}}\n  ]}}\n]}}\n"));
        assert!(s.refresh());
        let hats = f.read("data/hats/hits.json");
        go(&mut s, phrase(&["bass/cutoff", "hats/hits"], start, start + 0.5, by));
        assert_eq!((placed(&s)[0].1, sounding(&s, "hats/hits")[0].1), (lands, lands), "{start} by {by}");
        go(&mut s, phrase(&["bass/cutoff", "hats/hits"], lands, lands + 0.5, -by));
        assert_eq!((f.read("data/bass/cutoff.json"), f.read("data/hats/hits.json")), (was, hats), "{start} by {by} and back");
    }
    let third = 1.0 / 3.0;
    curves(&f, &mut s, &[("c0000001", third, 0.5, "[0, 300]")]);
    go(&mut s, phrase(&["bass/cutoff"], third, third + 0.5, 1.0));
    assert_eq!(placed(&s)[0].1, third + 1.0);
}

// ARR-10: clips that started together, or were cut at one edge, play in the order they had: the one
// that played plays, in the phrase, where it lands and where it left. Ids are drawn, so each is tried
// often enough that luck can't pass it.
#[test]
fn curves_over_each_other_keep_their_order() {
    let (f, mut s) = song();
    let over = [
        // Two over both edges: the one that starts at beat 4 plays from there on.
        ("z0000001", 0.0, 32.0, "[0, 300]"),
        ("a0000001", 4.0, 20.0, "[0, 700]"),
    ];
    let edges = [
        // One over both edges, under one that starts at each.
        ("z0000001", 0.0, 32.0, "[0, 300]"),
        ("d0000001", 8.0, 4.0, "[0, 700]"),
        ("d0000002", 16.0, 4.0, "[0, 900]"),
    ];
    let hair = [("z0000001", 0.0, 32.0, "[0, 300]"), ("d0000001", 8.0 - 4e-7, 4.0, "[0, 700]"), ("d0000002", 16.0 - 4e-7, 4.0, "[0, 900]")];
    for n in 0..16 {
        let tx = format!("tx-{n}");
        curves(&f, &mut s, &over);
        go_as(&mut s, phrase(&["bass/cutoff"], 8.0, 16.0, 24.0), &tx);
        assert_eq!(
            [2.0, 5.0, 12.0, 17.0, 25.0, 33.0].map(|b| cutoff(&s, b)),
            [300.0, 700.0, 700.0, 700.0, 300.0, 700.0],
            "{tx}: {:?}",
            placed(&s)
        );
        curves(&f, &mut s, &over);
        go_as(&mut s, copied(&["bass/cutoff"], 8.0, 16.0, 24.0), &tx);
        assert_eq!([12.0, 25.0, 33.0].map(|b| cutoff(&s, b)), [700.0, 300.0, 700.0], "a copy, {tx}: {:?}", placed(&s));
        for lane in [&edges, &hair] {
            curves(&f, &mut s, lane);
            go_as(&mut s, phrase(&["bass/cutoff"], 8.0, 16.0, 32.0), &tx);
            assert_eq!(
                [7.0, 10.0, 17.0, 21.0, 41.0, 45.0].map(|b| cutoff(&s, b)),
                [300.0, 300.0, 900.0, 300.0, 700.0, 300.0],
                "{tx}: {:?}",
                placed(&s)
            );
            for (id, value) in [("d0000001", 700.0), ("d0000002", 900.0)] {
                assert!(placed(&s).iter().any(|c| c.0 == id && c.2 == value), "a clip uncut keeps its id, {tx}: {:?}", placed(&s));
            }
        }
        // Onto one that shares its start with another: over both.
        curves(&f, &mut s, &[("c0000001", 0.0, 4.0, "[0, 300]"), ("m0000001", 8.0, 4.0, "[0, 700]"), ("x0000001", 8.0, 2.0, "[0, 900]")]);
        go_as(&mut s, phrase(&["bass/cutoff"], 0.0, 1.0, 8.0), &tx);
        assert_eq!([8.5, 9.5, 11.0].map(|b| cutoff(&s, b)), [300.0, 900.0, 700.0], "{tx}: {:?}", placed(&s));
    }
    // A clip cut at the phrase's end goes on under the one that starts there: with the first id
    // there is, nothing goes under it.
    curves(&f, &mut s, &[("z0000001", 0.0, 32.0, "[0, 300]"), ("0", 16.0, 4.0, "[0, 900]")]);
    let why = refused(&f, &mut s, phrase(&["bass/cutoff"], 8.0, 16.0, 0.5));
    assert!(why.contains("`0`") && why.contains("bar 5") && why.contains("No id is left before"), "{why}");
    curves(&f, &mut s, &[("z0000001", 0.0, 32.0, "[0, 300]"), ("01", 16.0, 4.0, "[0, 900]")]);
    go(&mut s, phrase(&["bass/cutoff"], 8.0, 16.0, 0.5));
    assert_eq!([16.75, 21.0].map(|b| cutoff(&s, b)), [900.0, 300.0], "{:?}", placed(&s));
}

// ARR-10, FMT-12: clips that stay and have no id, or one an earlier clip has, get theirs in order
// too: the phrase plays over them, and they play among themselves as they did.
#[test]
fn it_plays_over_clips_without_an_id_of_their_own() {
    let (f, mut s) = song();
    for n in 0..16 {
        curves(
            &f,
            &mut s,
            &[
                ("c0000001", 0.0, 4.0, "[0, 300]"),
                ("c0000002", 4.0, 1.0, "[0, 400]"),
                ("c0000002", 8.0, 2.0, "[0, 1500]"),
                ("c0000002", 8.0, 4.0, "[0, 1600]"),
            ],
        );
        let was = cutoff(&s, 9.0);
        go_as(&mut s, phrase(&["bass/cutoff"], 0.0, 1.0, 8.0), &format!("tx-{n}"));
        assert_eq!([8.5, 9.5].map(|b| cutoff(&s, b)), [300.0, was], "{:?}", placed(&s));
        curves(&f, &mut s, &[("c0000001", 0.0, 4.0, "[0, 300]"), ("A clip", 8.0, 4.0, "[0, 1500]")]);
        go_as(&mut s, phrase(&["bass/cutoff"], 0.0, 4.0, 8.0), &format!("tx-{n}"));
        assert_eq!(cutoff(&s, 9.0), 300.0, "{:?}", placed(&s));
    }
}

// ARR-10, KIT-11: an edge written to a millionth, as the lane format writes beats, is on a clip at a
// third of a beat: no sliver of a clip is cut off, a note on the end stays, and two points on the
// edge part, though the sums miss each other by a hair.
#[test]
fn an_edge_is_a_place_too() {
    let (f, mut s) = song();
    let (from, until) = (8.0 / 3.0, 14.0 / 3.0);
    for (from, until) in [(from, until), (2.666667, 4.666667), (2.666666, 4.666666)] {
        curves(&f, &mut s, &[("c0000001", 8.0 / 3.0, 2.0, "[0, 300]"), ("c0000002", 14.0 / 3.0, 2.0, "[0, 900]")]);
        go(&mut s, phrase(&["bass/cutoff"], from, until, 32.0));
        let ids: Vec<String> = placed(&s).into_iter().map(|c| c.0).collect();
        assert_eq!(ids, ["c0000002", "c0000001"], "{from} to {until}: {:?}", placed(&s));
    }
    f.write(
        "data/bass/notes.json",
        format!(
            r#"{{"clips": [{{"id": "b0000001", "start": 0, "length": 8, "notes": [{{"pitch": 40, "start": {}, "length": 1}}, {{"pitch": 41, "start": {}, "length": 1}}]}}]}}"#,
            8.0 / 3.0,
            14.0 / 3.0
        ),
    );
    assert!(s.refresh());
    go(&mut s, phrase(&["bass/notes"], 2.666667, 4.666667, 32.0));
    let at: Vec<(f64, f64)> = sounding(&s, "bass/notes").iter().map(|n| (n.0, n.1.round())).collect();
    assert_eq!(at, [(41.0, 5.0), (40.0, 35.0)], "the first edge's note goes, the last edge's stays");
    // 0.8 - 0.1 is 0.7000000000000001: the points at 0.7 are on the edge all the same.
    curves(&f, &mut s, &[("c0000001", 0.1, 8.0, "[0, 400], [0.7, 500], [0.7, 700], [4, 700]")]);
    go(&mut s, phrase(&["bass/cutoff"], 0.8, 1.8, 0.5));
    assert_eq!([0.79, 1.0, 1.29, 1.31].map(|b| cutoff(&s, b).round()), [499.0, 500.0, 500.0, 700.0], "{:?}", lane(&s, "bass/cutoff"));
}

/// Hairs that leave a place where it is, and hairs that don't, in beats (KIT-11).
const ON: [f64; 6] = [0.0, 4e-7, -4e-7, 9e-7, 1e-6, -1e-6];
const OFF: [f64; 10] = [1.1e-6, -1.1e-6, 1.4e-6, -1.4e-6, -1.6e-6, 3e-6, 1.0004e-6, -1.0004e-6, 1.00001e-6, -1.00001e-6];
/// Beats to try them at, some of which are sums that miss what is meant.
const PLACES: [f64; 4] = [4.0, 13.0 / 3.0, 0.1 + 0.7 + 4.0, 1000.3];

/// Each clip of `lane`: its id, its start and its length.
fn clips_of(s: &Session, lane: &str) -> Vec<(String, f64, f64)> {
    let a = addr(lane);
    let row = |id: &Option<String>, start: f64, length: f64| (id.clone().unwrap(), start, length);
    match &**s.accepted().compiled.data.lane(a.module.as_str(), a.lane.as_str()).unwrap() {
        LaneData::Notes(cs) => cs.iter().map(|c| row(&c.id, c.start, c.length)).collect(),
        LaneData::Control { clips, .. } => clips.iter().map(|c| row(&c.id, c.start, c.length)).collect(),
        LaneData::Steps { clips, .. } => clips.iter().map(|c| row(&c.id, c.start, c.length)).collect(),
        LaneData::Audio(cs) => cs.iter().map(|c| row(&c.id, c.start, c.length)).collect(),
    }
}

/// `text` as the whole of `lane`, laid out as music2 saves it.
fn saved(f: &Fixture, s: &mut Session, lane: &str, text: String) {
    let (a, file) = (addr(lane), format!("data/{lane}.json"));
    f.write(&file, text);
    assert!(s.refresh());
    let own = m2_song::canonical(s.accepted().compiled.data.lane(a.module.as_str(), a.lane.as_str()).unwrap());
    f.write(&file, own);
    s.refresh();
}

/// `g`, then its undo and its redo, which put back each byte; the song is left as `g` makes it.
fn there_back_there(f: &Fixture, s: &mut Session, g: Gesture) {
    let before = files(f);
    go(s, g.clone());
    let after = files(f);
    s.undo().unwrap();
    assert_eq!(files(f), before, "undo of {g:?}");
    s.redo().unwrap();
    assert_eq!(files(f), after, "redo of {g:?}");
}

// KIT-11, ARR-10 (#316): a millionth of a beat apart is one place, and a hair more is two: at both
// edges of a phrase, for a note in its clip, moved and copied. The note on the edge or after it is
// in what starts there; the one before it, in what ends there.
#[test]
fn a_note_is_on_an_edge_to_a_millionth() {
    let (f, mut s) = song();
    // As Codex's review found it.
    let one = |at: f64| {
        format!(
            r#"{{"clips": [{{"id": "b0000001", "start": 0, "length": {}, "notes": [{{"pitch": 40, "start": {at}, "length": 0.5}}]}}]}}"#,
            at.ceil() + 4.0
        )
    };
    saved(&f, &mut s, "bass/notes", one(3.9999986));
    there_back_there(&f, &mut s, phrase(&["bass/notes"], 0.0, 4.0, 8.0));
    assert_eq!(sounding(&s, "bass/notes")[0].1, 11.9999986);
    for edge in PLACES {
        for hair in ON.into_iter().chain(OFF) {
            let (at, before) = (edge + hair, hair < 0.0 && OFF.contains(&hair));
            saved(&f, &mut s, "bass/notes", one(at));
            for (start, end, goes) in [(edge - 2.0, edge, before), (edge, edge + 2.0, !before)] {
                for copy in [false, true] {
                    let what = format!("a note {hair:e} off {edge}, {start} to {end}, copied: {copy}");
                    let g = if copy { copied(&["bass/notes"], start, end, 8.0) } else { phrase(&["bass/notes"], start, end, 8.0) };
                    if !goes {
                        assert!(refused(&f, &mut s, g).starts_with("Nothing on the lanes"), "{what}");
                        continue;
                    }
                    there_back_there(&f, &mut s, g);
                    let starts: Vec<f64> = sounding(&s, "bass/notes").iter().map(|n| n.1).collect();
                    let want = if copy { vec![at, at + 8.0] } else { vec![at + 8.0] };
                    // On an edge to a hair is on it.
                    let near = |(x, y): (&f64, &f64)| (x - y).abs() <= if before { 1e-9 } else { 1.001e-6 };
                    assert!(starts.len() == want.len() && starts.iter().zip(&want).all(near), "{what}: {starts:?}, not {want:?}");
                    s.undo().unwrap();
                }
            }
        }
    }
}

// KIT-11, ARR-10 (#316): to the last digit, as Codex's second review found it: four tenths of a
// billionth of a beat more than a millionth is more than a millionth, moved and copied, at both edges.
#[test]
fn a_note_is_on_an_edge_to_the_last_digit() {
    let (f, mut s) = song();
    for (at, before) in [
        ("3.9999986", true),
        ("3.9999989994", true),
        ("3.9999989996", true),
        ("3.9999989999999", true),
        ("3.999999", false),
        ("3.9999990001", false),
        ("4.0", false),
        ("4.000001", false),
        ("4.0000010004", false),
    ] {
        let one = format!(
            r#"{{"clips": [{{"id": "b0000001", "start": 0, "length": 8, "notes": [{{"pitch": 38, "start": 0.5, "length": 0.5}}, {{"pitch": 40, "start": {at}, "length": 0.5}}, {{"pitch": 41, "start": 5, "length": 0.5}}]}}]}}"#
        );
        saved(&f, &mut s, "bass/notes", one);
        let at: f64 = at.parse().unwrap();
        for (start, end, goes) in [(0.0, 4.0, before), (4.0, 8.0, !before)] {
            for copy in [false, true] {
                let lanes = &["bass/notes"];
                there_back_there(&f, &mut s, if copy { copied(lanes, start, end, 8.0) } else { phrase(lanes, start, end, 8.0) });
                let now: Vec<f64> = sounding(&s, "bass/notes").iter().filter(|n| n.0 == 40.0).map(|n| n.1).collect();
                // One on the edge to a hair starts with the clip that is cut there.
                let near = |x: &f64, y: f64| (x - y).abs() <= if before { 1e-9 } else { 1.001e-6 };
                let (stays, went) = (now.iter().any(|x| near(x, at)), now.iter().any(|x| near(x, at + 8.0)));
                assert_eq!((stays, went), (copy || !goes, goes), "the note at {at}, {start} to {end}, copied: {copy}: {now:?}");
                s.undo().unwrap();
            }
        }
    }
}

// KIT-11, ARR-10 (#316): a phrase that starts with a rest starts where it was asked to, not where
// its first clip does: by a millionth before the song it starts with it, and by a hair more it can't.
#[test]
fn a_rest_starts_with_the_song_to_the_last_digit() {
    let (f, mut s) = song();
    curves(&f, &mut s, &[("c0000001", 4.5, 0.25, "[0, 300]")]);
    let no = "can't start before the song starts";
    for (start, by, fits) in [
        (4.0, -4.0, true),
        (4.0, -4.0000009, true),
        (4.0, -4.000001, true),
        (4.0, -4.0000010000001, false),
        (4.0, -4.0000010004, false),
        (0.5, -0.500001, true),
        (0.5, -0.5000010004, false),
        (0.3, -0.300001, true),
        (0.3, -0.3000010004, false),
        (-0.000001, 1.0, true),
        (-0.0000010004, 1.0, false),
        (-0.0000010004, -1.0, false),
    ] {
        for copy in [false, true] {
            let lanes = &["bass/cutoff"];
            let g = if copy { copied(lanes, start, 5.0, by) } else { phrase(lanes, start, 5.0, by) };
            if fits {
                there_back_there(&f, &mut s, g);
                s.undo().unwrap();
            } else {
                assert!(refused(&f, &mut s, g).contains(no), "{start} by {by}, copied: {copy}");
            }
        }
    }
}

/// `n` ten-billionths of a beat, as a file or a command writes it: the nearest number to it.
fn beats(n: i64) -> f64 {
    format!("{}{}.{:010}", if n < 0 { "-" } else { "" }, n.abs() / 10_000_000_000, n.abs() % 10_000_000_000).parse().unwrap()
}

// KIT-11 (#316): a sum of beats misses what it means by a few of its last bits, and is that place
// all the same: a millionth from it is on it, and a ten-billionth more isn't, before it and after
// it. Past beat 20,000 (over an hour, at 300 beats a minute) that is four ten-billionths.
#[test]
fn a_sum_of_beats_is_the_place_it_means() {
    let (tenth, millionth) = (1_000_000_000, 10_000);
    let mut missed = 0;
    for a in [0, 1, 2, 3, 7, 11, 13, 999, 10_003, 77_777, 987_654] {
        for b in (0..60).chain([123, 4_567, 12_345]) {
            // The same place as a clip's start and a note's, and as three steps of a third of it.
            let place = (a + b) * tenth;
            let third = beats(b * tenth) / 3.0;
            for sum in [beats(a * tenth) + beats(b * tenth), beats(a * tenth) + 3.0 * third] {
                missed += usize::from(sum != beats(place));
                for off in [0, millionth / 2, millionth] {
                    for y in [beats(place + off), beats(place - off)] {
                        assert!(same_place(sum, y) && !before(sum, y) && !before(y, sum), "{sum:?} and {y:?}");
                    }
                }
                let more = millionth + if place > 20_000 * 10 * tenth { 4 } else { 1 };
                let (y, z) = (beats(place + more), beats(place - more));
                assert!(before(sum, y) && !before(y, sum) && !same_place(sum, y), "{sum:?} and {y:?}");
                assert!(before(z, sum) && !before(sum, z) && !same_place(sum, z), "{sum:?} and {z:?}");
            }
        }
    }
    assert!(missed > 100, "sums that miss are among them: {missed}");
    for (x, y) in [(0.1 + 0.7, 0.8), (4.0, 3.999999), (0.8, 0.800001), (0.1 + 0.7, 0.800001), (0.1 + 0.7, 0.799999)] {
        assert!(same_place(x, y) && same_place(y, x), "{x} and {y}");
    }
}

// KIT-11, ARR-10 (#316): the same for the sums a move makes: where a note is in the song is its
// clip's start and its own, and where a clip lands is its start and how far it goes, also from far
// into a long song back to its first beats.
#[test]
fn a_sum_of_beats_is_on_an_edge_and_on_a_landing() {
    let (f, mut s) = song();
    for (clip, note) in [(1_000_000_000, 7_000_000_000), (10_003_000_000_000, 7_000_000_000), (999_999_000_000_000, 2_000_000_000)] {
        let edge = clip + note;
        for (off, goes) in [(0, false), (-10_000, false), (-10_004, true), (10_000, false), (10_004, false)] {
            let one = format!(
                r#"{{"clips": [{{"id": "b0000001", "start": {}, "length": 8, "notes": [{{"pitch": 38, "start": 0, "length": 0.1}}, {{"pitch": 40, "start": {}, "length": 0.5}}]}}]}}"#,
                beats(clip),
                beats(note + off)
            );
            saved(&f, &mut s, "bass/notes", one);
            go(&mut s, phrase(&["bass/notes"], beats(clip), beats(edge), 64.0));
            let at = sounding(&s, "bass/notes").iter().find(|n| n.0 == 40.0).unwrap().1;
            assert_eq!(at > beats(edge) + 32.0, goes, "{off} off {}: {at}", beats(edge));
            s.undo().unwrap();
        }
    }
    let far = 10_003_000_000_000;
    for to in [8_000_000_000, 3_000_000_000, 13_000_000_000] {
        for (off, one) in [(0, true), (10_000, true), (-10_000, true), (10_004, false), (-10_004, false)] {
            let stays = beats(to + off);
            curves(&f, &mut s, &[("c0000001", stays, 4.0, "[0, 1500]"), ("c0000002", beats(far), 0.5, "[0, 300]")]);
            go(&mut s, phrase(&["bass/cutoff"], beats(far), beats(far) + 1.0, beats(to - far)));
            let there = placed(&s).iter().find(|c| c.2 == 300.0).unwrap().1;
            assert_eq!(there, if one { stays } else { beats(to) }, "{off} off {}: {:?}", beats(to), placed(&s));
            s.undo().unwrap();
        }
    }
}

// KIT-11, ARR-10 (#316): the same for where a clip of automation, of names or of audio starts and
// ends, at both edges: on the edge to a millionth it is cut nowhere, and moves whole or not at all.
#[test]
fn a_clip_is_on_an_edge_to_a_millionth() {
    let (f, mut s) = song();
    let (sung, mut voice) = song();
    let a = import::audio(&sung.0, Source::Bytes { name: "vox.wav".into(), bytes: wav() }, &mut |_| {}).unwrap();
    import::place(&mut voice, std::slice::from_ref(&a), &Target::Track { module: "keys".into(), beat: 0.0 }).unwrap();
    let vox = serde_json::from_str::<serde_json::Value>(&sung.read("data/vox/clips.json")).unwrap()["clips"][0]["hash"].to_string();
    let names = named_lane();
    let mut lead = opened(&names);
    let curve = |start: f64, length: f64| {
        format!(r#"{{"unit": "hz", "clips": [{{"id": "k0000001", "start": {start}, "length": {length}, "points": [[0, 300]]}}]}}"#)
    };
    let name = |start: f64, length: f64| {
        format!(r#"{{"unit": "choice", "clips": [{{"id": "k0000001", "start": {start}, "length": {length}, "points": [[0, "sine"]]}}]}}"#)
    };
    let audio = |start: f64, length: f64| {
        format!(
            r#"{{"clips": [{{"id": "k0000001", "start": {start}, "length": {length}, "asset": "vox.wav", "hash": {vox}, "offset": 1, "gain_db": 0, "fade_in": 0, "fade_out": 0, "reverse": false, "pitch": 0, "warp": []}}]}}"#
        )
    };
    type Lane<'a> = (&'a Fixture, &'a mut Session, &'a str, &'a dyn Fn(f64, f64) -> String);
    let lanes: [Lane; 3] =
        [(&names, &mut lead, "lead/shape", &name), (&f, &mut s, "bass/cutoff", &curve), (&sung, &mut voice, "vox/clips", &audio)];
    for (f, s, lane, text) in lanes {
        for edge in PLACES {
            for hair in ON.into_iter().chain(OFF) {
                let (at, off) = (edge + hair, OFF.contains(&hair));
                let (early, late) = (off && hair < 0.0, off && hair > 0.0);
                // The clip, the phrase, and the parts of the clip: what stays, and what goes.
                for (from, until, start, end, stays, goes) in [
                    // It starts on the phrase's start: before it, it is cut there.
                    (at, edge + 1.0, edge, edge + 2.0, early, true),
                    // It starts on the phrase's end: before it, that much goes.
                    (at, edge + 1.0, edge - 2.0, edge, true, early),
                    // It ends on the phrase's start: after it, that much goes.
                    (edge - 1.0, at, edge, edge + 2.0, true, late),
                    // It ends on the phrase's end: after it, it is cut there.
                    (edge - 1.0, at, edge - 2.0, edge, late, true),
                ] {
                    saved(f, s, lane, text(from, until - from));
                    let what = format!("{lane}: {from} to {until}, {hair:e} off {edge}, the phrase {start} to {end}");
                    for copy in [false, true] {
                        let g = if copy { copied(&[lane], start, end, 8.0) } else { phrase(&[lane], start, end, 8.0) };
                        if !goes {
                            assert!(refused(f, s, g).starts_with("Nothing on the lanes"), "{what}");
                            continue;
                        }
                        there_back_there(f, s, g);
                        let now = clips_of(s, lane);
                        // Where the part that goes starts, and how many clips there are.
                        let to = from.max(if stays && from < start { start } else { from }) + 8.0;
                        let there = now.iter().find(|c| (c.1 - to).abs() < 1e-9);
                        assert!(
                            there.is_some() && now.len() == 1 + usize::from(copy || stays),
                            "{what}, copied: {copy}: {now:?}, not at {to}"
                        );
                        assert!(now.iter().any(|c| c.0 == "k0000001"), "{what}: {now:?}");
                        if copy {
                            assert!(now.iter().any(|c| (c.1, c.2) == (from, until - from)), "a copy cuts nothing: {what}: {now:?}");
                        }
                        s.undo().unwrap();
                    }
                }
            }
        }
    }
}

// KIT-11, ARR-10 (#316): it lands on a clip that stays, or starts with the song, to a millionth.
#[test]
fn it_lands_on_a_place_to_a_millionth() {
    let (f, mut s) = song();
    for hair in ON.into_iter().chain(OFF) {
        let (stays, one) = (12.0 + hair, ON.contains(&hair));
        for copy in [false, true] {
            curves(&f, &mut s, &[("c0000001", 4.0, 0.5, "[0, 300]"), ("c0000002", stays, 4.0, "[0, 1500]")]);
            let g = if copy { copied(&["bass/cutoff"], 4.0, 5.0, 8.0) } else { phrase(&["bass/cutoff"], 4.0, 5.0, 8.0) };
            there_back_there(&f, &mut s, g);
            let there: Vec<f64> = placed(&s).iter().filter(|c| c.1 > 5.0 && c.2 == 300.0).map(|c| c.1).collect();
            assert_eq!(there, [if one { stays } else { 12.0 }], "{hair:e}, copied: {copy}: {:?}", placed(&s));
        }
        // Before the song by more than a millionth is before it: the phrase's start, and where it goes.
        curves(&f, &mut s, &[("c0000001", 4.0, 0.5, "[0, 300]")]);
        let before = !one && hair < 0.0;
        for (g, says) in [
            (phrase(&["bass/cutoff"], hair, 5.0, 8.0), "A phrase can't start before the song starts"),
            (copied(&["bass/cutoff"], hair, 5.0, 8.0), "A phrase can't start before the song starts"),
            (phrase(&["bass/cutoff"], 4.0, 5.0, -4.0 + hair), "The phrase can't start before the song starts"),
            (copied(&["bass/cutoff"], 4.0, 5.0, -4.0 + hair), "A copy of the phrase can't start before the song starts"),
            (phrase(&["bass/cutoff"], 0.3, 5.0, -0.1 - 0.2 + hair), "The phrase can't start before the song starts"),
        ] {
            if before {
                assert!(refused(&f, &mut s, g.clone()).starts_with(says), "{g:?}");
            } else {
                there_back_there(&f, &mut s, g);
                s.undo().unwrap();
            }
        }
    }
}

// KIT-11, ARR-10 (#316): the beat that was asked for says what is in the phrase, also where a clip
// a hair before it is where the lane is cut: two hairs are more than a millionth.
#[test]
fn the_beat_asked_for_says_what_is_in_it() {
    let (f, mut s) = song();
    // A clip 0.8 millionths before beat 4, so on it, and what is 1.6 millionths before it, so not.
    let (on, before) = (3.9999992, 3.9999984);
    saved(
        &f,
        &mut s,
        "bass/notes",
        format!(
            r#"{{"clips": [{{"id": "b0000001", "start": 0, "length": 8, "notes": [{{"pitch": 40, "start": {before}, "length": 1}}]}},
  {{"id": "b0000002", "start": {on}, "length": 4, "notes": [{{"pitch": 41, "start": 0, "length": 1}}]}}]}}"#
        ),
    );
    let starts = |s: &Session| sounding(s, "bass/notes").iter().map(|n| (n.0, n.1)).collect::<Vec<_>>();
    there_back_there(&f, &mut s, phrase(&["bass/notes"], 0.0, 4.0, 8.0));
    assert_eq!(starts(&s), [(41.0, on), (40.0, before + 8.0)], "the end: the note before it goes, the clip on it stays");
    s.undo().unwrap();
    there_back_there(&f, &mut s, phrase(&["bass/notes"], 4.0, 8.0, 8.0));
    assert_eq!(starts(&s), [(40.0, before), (41.0, on + 8.0)], "the start: the note before it stays, the clip on it goes");
    // Points before the edge aren't on it: the last of them is what the gap holds, and what goes.
    let two = format!("[0, 300], [{before}, 500], [{before}, 700], [12, 700]");
    curves(&f, &mut s, &[("c0000001", 0.0, 12.0, &two), ("c0000002", on, 0.5, "[0, 900]")]);
    there_back_there(&f, &mut s, phrase(&["bass/cutoff"], 4.0, 8.0, 8.0));
    assert_eq!([5.0, 12.2, 13.0].map(|b| cutoff(&s, b).round()), [700.0, 900.0, 700.0], "{:?}", lane(&s, "bass/cutoff"));
    // And the parts still start with the clip on the edge, under it as they were.
    let there: Vec<f64> = placed(&s).iter().map(|c| c.1).filter(|b| *b > 8.0).collect();
    assert_eq!(there, [on + 8.0; 2], "{:?}", placed(&s));
}

// ARR-10: the gap a move leaves is filled to the last number before the phrase, or before what
// follows it: 0.2 + (0.9 - 0.2) is less than 0.9, and the knob's own value would play there.
#[test]
fn the_parts_of_a_gap_meet() {
    let (f, mut s) = song();
    let mut short = 0;
    for start in 1..24 {
        for by in 1..30 {
            let (start, by) = (start as f64 / 10.0, by as f64 / 10.0);
            let (from, until) = (4.0, 7.0);
            for by in [by, -by] {
                // One that lands at the clip's start or before leaves no part ahead of it.
                if from + by < start + 1e-6 {
                    continue;
                }
                curves(&f, &mut s, &[("c0000001", start, 16.0, "[0, 300]")]);
                go(&mut s, phrase(&["bass/cutoff"], from, until, by));
                let mut at: Vec<f64> = placed(&s).iter().map(|c| c.1).collect();
                at.retain(|x| *x > start);
                assert_eq!(at.len(), 2);
                for x in at {
                    let just = x.next_down();
                    short += usize::from(start + (x - start) < x);
                    assert_eq!([just, x].map(|b| cutoff(&s, b)), [300.0; 2], "from {start} by {by}, at {just}: {:?}", placed(&s));
                }
            }
        }
    }
    assert!(short > 20, "sums that miss are among them: {short}");
}

// ARR-10, CARD-15: names and switches play by the same rule: over the last id but one, and over one a
// hair away.
#[test]
fn a_lane_of_names_plays_over_what_it_lands_on() {
    let f = named_lane();
    for (id, stays) in [("zzzzzzzz", 8.8), ("c0000002", 8.8), ("a0000002", 8.8 - 4e-7), ("zzzzzzzzzzzzzzzy", 8.8 + 4e-7)] {
        f.write(
            "data/lead/shape.json",
            format!(
                "{{\"unit\": \"choice\", \"clips\": [\n  {{\"id\": \"s0000001\", \"start\": 0.1, \"length\": 4, \"points\": [[0, \"sine\"], [2, \"square\"]]}},\n  {{\"id\": \"{id}\", \"start\": {stays}, \"length\": 8, \"points\": [[0, \"saw\"]]}}\n]}}\n"
            ),
        );
        let mut s = opened(&f);
        let was = f.read("data/lead/shape.json");
        go(&mut s, phrase(&["lead/shape"], 0.1, 4.1, 8.7));
        let plays = |s: &Session, b: f64| s.accepted().compiled.data.control("lead", "shape").value_at(b, -1.0);
        // saw, square and sine are 0, 1 and 2.
        assert_eq!(
            [stays, 9.0, 11.0, 13.0].map(|b| plays(&s, b)),
            [2.0, 2.0, 1.0, 0.0],
            "over {id} at {stays}: {:?}",
            lane(&s, "lead/shape")
        );
        assert!(f.read("data/lead/shape.json").contains(&format!("\"id\": \"{id}\", \"start\": {stays},")));
        s.undo().unwrap();
        assert_eq!((f.read("data/lead/shape.json"), plays(&s, 9.0)), (was, 0.0));
        s.redo().unwrap();
        assert_eq!(plays(&s, 9.0), 2.0);
    }
}

// ARR-10, said once more from what is heard, on made-up lanes: every note that starts in the
// phrase sounds `by` later for as long as it did, every other one as it did; and the curve plays
// the phrase's values where it is put, what it held where it left, and its own everywhere else.
#[test]
fn it_sounds_as_the_rule_says_on_made_up_lanes() {
    let (f, mut s) = song();
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    // A step of an eighth of a beat from 0 up to `n` beats.
    let mut at = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 % (n * 8) as f64 / 8.0
    };
    for case in 0..60 {
        let clips: Vec<String> = (0..3)
            .map(|k| {
                let notes: Vec<String> = (0..6)
                    .map(|_| {
                        format!(
                            "{{\"pitch\": {}, \"start\": {}, \"length\": {}, \"velocity\": 0.5}}",
                            40.0 + at(3) * 8.0,
                            at(14),
                            0.125 + at(6)
                        )
                    })
                    .collect();
                format!(
                    "{{\"id\": \"b000000{k}\", \"start\": {}, \"length\": 12, \"notes\": [{}]}}",
                    10.0 * k as f64 + at(4),
                    notes.join(", ")
                )
            })
            .collect();
        f.write("data/bass/notes.json", format!("{{\"clips\": [{}]}}", clips.join(", ")));
        let mut points: Vec<(f64, f64)> = (0..9).map(|_| (at(48), 100.0 + at(40) * 8.0)).collect();
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        let points: Vec<String> = points.iter().map(|(b, v)| format!("[{b}, {v}]")).collect();
        f.write(
            "data/bass/cutoff.json",
            format!(
                "{{\"unit\": \"hz\", \"clips\": [{{\"id\": \"c0000001\", \"start\": 0, \"length\": 48, \"points\": [{}]}}]}}",
                points.join(", ")
            ),
        );
        s.refresh();
        let (start, len) = (8.0 + at(12), 0.5 + at(12));
        let end = start + len;
        let by = match at(1) * 8.0 {
            0.0 => len,
            1.0 => -len.min(start),
            2.0 | 3.0 => 0.125 + at(20),
            _ => -(0.125 + at(7)),
        };
        let was = sounding(&s, "bass/notes");
        let curve = s.accepted().compiled.data.control("bass", "cutoff").clone();
        let old = |b: f64| curve.value_at(b, -1.0);
        go(&mut s, phrase(&["bass/notes", "bass/cutoff"], start, end, by));

        let mut now: Vec<_> =
            was.iter().map(|&(p, a, z)| if (start..end).contains(&a) { (p, a + by, z + by) } else { (p, a, z) }).collect();
        let mut heard = sounding(&s, "bass/notes");
        for v in [&mut now, &mut heard] {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        }
        assert_eq!(heard, now, "case {case}: {start} to {end} by {by}");

        let put = |b: f64| (start + by..end + by).contains(&b);
        let near = by.abs() <= len;
        for b in (0..48 * 8).map(|k| k as f64 / 8.0) {
            let want = match () {
                _ if put(b) && !(near && by > 0.0 && by < len && b >= end) => old(b - by),
                _ if !(start..end).contains(&b) => old(b),
                _ if near && by < 0.0 => old(end - 1e-9),
                _ => old(start - 1e-9),
            };
            let plays = cutoff(&s, b);
            assert!((plays - want).abs() < 1e-3, "case {case}: {start} to {end} by {by}, at {b}: {plays}, not {want}");
        }
    }

    // Up to five curves over each other, many of which start on one place, written as sums that
    // miss it by a hair, with ids up to the last there is. What plays is worked out here from
    // whole thirtieths of a beat and from the order the clips had, never from an id.
    // A clip: where it starts, its id, how long it is, and its points.
    type Made = (u64, String, u64, Vec<(u64, f64)>);
    let mut any = |n: u64| (at(1 << 20) * 8.0) as u64 % n;
    let (mut ties, mut no_id) = (0, 0);
    for case in 0..400 {
        let mut ids = vec!["0", "1", "c0000001", "k3f9q2zt", "zzzzzzzy", "zzzzzzzz", "zzzzzzzzzzzzzzzy", "zzzzzzzzzzzzzzzz"];
        // Places come from a few, so that clips meet; a beat is 30.
        let places = [0u64, 3, 10, 24, 30, 33, 50, 60, 72, 90];
        let mut made: Vec<Made> = (0..2 + any(4))
            .map(|_| {
                let (start, length) = (places[any(10) as usize], [6, 20, 27, 45, 80][any(5) as usize]);
                let id = ids.remove(any(ids.len() as u64) as usize).to_string();
                let mut points: Vec<(u64, f64)> = (0..1 + any(3)).map(|_| (any(length), 100.0 + any(900) as f64)).collect();
                points.sort_by_key(|p| p.0);
                (start, id, length, points)
            })
            .collect();
        made.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        // The clips that start together are written with one number, so that their ids order them.
        let beat = |n: u64| match n % 3 {
            0 => n as f64 / 30.0,
            1 => (n.max(3) - 3) as f64 / 30.0 + 0.1 * n.min(3) as f64 / 3.0,
            _ => n as f64 * (1.0 / 30.0),
        };
        let line = |(start, id, length, points): &Made| {
            let points: Vec<String> = points.iter().map(|(b, v)| format!("[{}, {v}]", beat(*b))).collect();
            format!("{{\"id\": \"{id}\", \"start\": {}, \"length\": {}, \"points\": [{}]}}", beat(*start), beat(*length), points.join(", "))
        };
        let lines: Vec<String> = made.iter().map(line).collect();
        let text = format!("{{\"unit\": \"hz\", \"clips\": [\n  {}\n]}}\n", lines.join(",\n  "));
        f.write("data/bass/cutoff.json", &text);
        assert!(s.refresh(), "{text}");
        let alone: Vec<ControlLane> = match &**s.accepted().compiled.data.lane("bass", "cutoff").unwrap() {
            LaneData::Control { clips, .. } => clips.iter().map(|c| ControlLane::new(vec![c.clone()])).collect(),
            _ => unreachable!(),
        };
        let start = places[any(8) as usize];
        let end = start + [6, 20, 27, 40][any(4) as usize];
        // Mostly onto the start of a clip, and never before the song.
        let to = if any(4) == 0 { any(100) } else { made[any(made.len() as u64) as usize].0 };
        if to == start {
            continue;
        }
        let (by, copy) = (to as i64 - start as i64, any(4) == 0);
        // Each part of each clip: where it starts, whether it is the phrase's, which clip's it is,
        // where it ends, and what it plays at a beat.
        type Part<'a> = (i64, bool, usize, i64, Box<dyn Fn(f64) -> f64 + 'a>);
        let mut parts: Vec<Part> = vec![];
        for (i, ((s0, _, length, _), curve)) in made.iter().zip(&alone).enumerate() {
            let (a, z, start, end) = (*s0 as i64, (s0 + length) as i64, start as i64, end as i64);
            let beats = |n: i64| n as f64 / 30.0;
            let own = move |b: f64| curve.value_at(b, f64::NAN);
            let (from, till) = (a.max(start), z.min(end));
            if till <= from || copy {
                parts.push((a, false, i, z, Box::new(own)));
            }
            if till <= from {
                continue;
            }
            let near = by.abs() <= till - from;
            // What it held just before the phrase, and at its end.
            let (held, last) = (own(beats(start) - 1e-7), own(beats(till) - 1e-7));
            if !copy && a < start {
                let ends = match () {
                    _ if by > 0 && near => from + by,
                    _ if !near && z > end => till,
                    _ => start,
                };
                parts.push((a, false, i, ends, Box::new(move |b| if b < beats(start) { own(b) } else { held })));
            }
            let ends = if !copy && by < 0 && near && z > end { till } else { till + by };
            parts.push((from + by, true, i, ends, Box::new(move |b| if b < beats(till + by) { own(b - beats(by)) } else { last })));
            if !copy && z > end {
                parts.push((end, false, i, z, Box::new(own)));
            }
        }
        let g = if copy {
            copied(&["bass/cutoff"], beat(start), beat(end), beat(to) - beat(start))
        } else {
            phrase(&["bass/cutoff"], beat(start), beat(end), beat(to) - beat(start))
        };
        if !parts.iter().any(|p| p.1) {
            refused(&f, &mut s, g);
            continue;
        }
        let what = format!("case {case}: {start} to {end} by {by} thirtieths{} of\n{text}", if copy { ", a copy," } else { "" });
        // Refused only where a clip that stays leaves no id for one that has to play over it, or under.
        if let Err(e) = edit(&mut s, &g) {
            let lost = |i: &usize| ["0", "1", "zzzzzzzzzzzzzzzy", "zzzzzzzzzzzzzzzz"].contains(&made[*i].1.as_str());
            assert!(e.to_string().contains("No id is left "), "{what}{e}");
            assert!(parts.iter().any(|p| !p.1 && lost(&p.2) && parts.iter().any(|q| q.0 == p.0 && (q.1, q.2) != (p.1, p.2))), "{what}{e}");
            no_id += 1;
            continue;
        }
        ties += usize::from(parts.iter().any(|p| p.1 && parts.iter().any(|q| !q.1 && q.0 == p.0)));
        for b in (0..200 * 4).map(|k| (k as f64 + 0.5) / 120.0) {
            let over = parts.iter().filter(|p| (p.0 as f64 / 30.0..p.3 as f64 / 30.0).contains(&b)).max_by_key(|p| (p.0, p.1, p.2));
            let (want, plays) = (over.map_or(-1.0, |p| p.4(b)), cutoff(&s, b));
            assert!((plays - want).abs() < 1e-3, "{what}at {b}: {plays}, not {want}, in\n{}", f.read("data/bass/cutoff.json"));
        }
    }
    assert!(ties > 100 && no_id > 5, "the made-up lanes meet: {ties} {no_id}");
}

// ARR-10, FMT-8a (#317): -0 is 0, so clips there start together, and the one with the greatest id
// plays, as in the file once it is saved. A clip that stays there keeps its id, whichever of the two
// its start was written as, and nothing is refused; undo puts each clip back, and redo.
#[test]
fn clips_at_minus_0_and_0_start_together() {
    let f = named_lane();
    let mut lead = opened(&f);
    let (g, mut bass) = song();
    // The shape's names, and the cutoff's numbers, each clip by the first of its points.
    for (f, s, lane, unit, says) in [
        (&f, &mut lead, "lead/shape", "choice", [r#""saw""#, r#""square""#, r#""sine""#]),
        (&g, &mut bass, "bass/cutoff", "hz", ["300", "500", "700"]),
    ] {
        let file = format!("data/{lane}.json");
        for zeros in [["-0.0", "0"], ["0", "-0.0"], ["-0", "-0.0"], ["0", "0"]] {
            for ids in [["z", "a"], ["a", "z"]] {
                let what = format!("{lane}: {ids:?} at {zeros:?}");
                let write = |s: &mut Session, long: f64| {
                    let clip = |id: &str, start: &str, length: f64, v: &str| {
                        format!(r#"  {{"id": "{id}", "start": {start}, "length": {length}, "points": [[0, {v}]]}}"#)
                    };
                    let clips =
                        [clip(ids[0], zeros[0], long, says[0]), clip(ids[1], zeros[1], long, says[1]), clip("m", "8", 4.0, says[2])];
                    f.write(&file, format!("{{\"unit\": \"{unit}\", \"clips\": [\n{}\n]}}\n", clips.join(",\n")));
                    assert!(s.refresh());
                };
                // Which of the two plays: the one with the greater id.
                let (under, over) = if ids[0] < ids[1] { (says[0], says[1]) } else { (says[1], says[0]) };
                // Each clip's id (`*` where it is a new one), start and first value, in the order they play.
                let now = || -> Vec<(String, f64, String)> {
                    let file: serde_json::Value = serde_json::from_str(&f.read(&file)).unwrap();
                    let mut clips: Vec<(String, f64, String)> = file["clips"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|c| {
                            (
                                c["id"].as_str().unwrap().to_string(),
                                c["start"].as_f64().unwrap(),
                                c["points"][0][1].to_string().replace(".0", ""),
                            )
                        })
                        .collect();
                    clips.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap().then(a.0.cmp(&b.0)));
                    clips.into_iter().map(|(id, at, v)| (if ["a", "m", "z"].contains(&&*id) { id } else { "*".into() }, at, v)).collect()
                };
                let row = |id: &str, at: f64, v: &str| (id.to_string(), at, v.to_string());
                let done = |s: &mut Session, long: f64, g: Gesture, want: &[(String, f64, String)]| {
                    write(s, long);
                    let before = by_id(s, lane);
                    go(s, g.clone());
                    assert_eq!(now(), want, "{what}: {g:?}");
                    let after = by_id(s, lane);
                    s.undo().unwrap();
                    assert_eq!(by_id(s, lane), before, "{what}: undo of {g:?}");
                    s.redo().unwrap();
                    assert_eq!(by_id(s, lane), after, "{what}: redo of {g:?}");
                };
                let both = [row("a", 0.0, under), row("z", 0.0, over)];
                // As Codex's review found it: a third clip moves, and the two are none of its business.
                done(s, 4.0, phrase(&[lane], 8.0, 12.0, 8.0), &[&both[..], &[row("m", 16.0, says[2])]].concat());
                done(s, 4.0, copied(&[lane], 8.0, 12.0, 8.0), &[&both[..], &[row("m", 8.0, says[2]), row("*", 16.0, says[2])]].concat());
                // It lands on them: it plays over both, and they keep their ids.
                done(s, 4.0, phrase(&[lane], 8.0, 12.0, -8.0), &[&both[..], &[row("*", 0.0, says[2])]].concat());
                // They are the phrase: moved whole they keep their ids; cut or copied, their order.
                done(s, 4.0, phrase(&[lane], 0.0, 4.0, 16.0), &[row("m", 8.0, says[2]), row("a", 16.0, under), row("z", 16.0, over)]);
                done(s, 4.0, phrase(&[lane], -0.0, 4.0, 8.0), &[row("m", 8.0, says[2]), row("*", 8.0, under), row("z", 8.0, over)]);
                done(
                    s,
                    4.0,
                    copied(&[lane], 0.0, 4.0, 16.0),
                    &[&both[..], &[row("m", 8.0, says[2]), row("*", 16.0, under), row("*", 16.0, over)]].concat(),
                );
                done(
                    s,
                    6.0,
                    phrase(&[lane], 0.0, 4.0, 16.0),
                    &[row("*", 4.0, under), row("*", 4.0, over), row("m", 8.0, says[2]), row("a", 16.0, under), row("z", 16.0, over)],
                );
            }
        }
    }
}

/// The first `seconds` of the song as the engine plays them, every sample.
fn heard(s: &Session, seconds: f64) -> Vec<[f32; 2]> {
    let rev = s.accepted();
    m2_runtime::Renderer::new(&rev.compiled.flat, &rev.compiled.data, &s.packages, 48_000).unwrap().render(seconds).unwrap()
}

// ARR-10, FMT-8a (#311), as Codex's review heard it: two cutoff clips start together, one written -0,
// and an edit elsewhere on the lane changed which of them bar 1 plays. The one with the greater id plays,
// sample by sample as if it were alone, before the edit as after it, its undo and its redo.
#[test]
fn an_edit_elsewhere_leaves_bar_1_as_it_plays() {
    let f = fixture("examples/first-song");
    let mut s = opened(&f);
    let file = "data/bass/cutoff.json";
    let mut plays = |text: &str| {
        f.write(file, text);
        assert!(s.refresh());
        heard(&s, 2.0)
    };
    let mut alone = |hz: u32| {
        plays(&format!(r#"{{"unit": "hz", "clips": [{{"id": "a", "start": 0, "length": 1, "points": [[0, {hz}], [1, {hz}]]}}]}}"#))
    };
    let (a, z) = (alone(1500), alone(300));
    assert!(a != z && z.iter().any(|x| x[0] != 0.0), "the bass is heard at each cutoff");
    let mixed = r#"{"unit": "hz", "clips": [
  {"id": "z", "start": -0.0, "length": 1, "points": [[0, 300], [1, 300]]},
  {"id": "a", "start": 0, "length": 1, "points": [[0, 1500], [1, 1500]]},
  {"id": "b", "start": 8, "length": 1, "points": [[0, 500], [1, 500]]}]}
"#;
    let said = |x: &[[f32; 2]]| match x {
        _ if x == a => "1500 Hz",
        _ if x == z => "300 Hz",
        _ => "neither",
    };
    let mut now = vec![("before", said(&plays(mixed)))];
    go(&mut s, phrase(&["bass/cutoff"], 8.0, 9.0, 8.0));
    now.push(("after", said(&heard(&s, 2.0))));
    s.undo().unwrap();
    let saved = f.read(file);
    now.push(("undo", said(&heard(&s, 2.0))));
    s.redo().unwrap();
    now.push(("redo", said(&heard(&s, 2.0))));
    assert_eq!(now, ["before", "after", "undo", "redo"].map(|when| (when, "300 Hz")));
    let lane = |text: &str| LaneData::read(text, &m2_song::LaneKind::Control { unit: Some("hz".into()) }).unwrap();
    assert_eq!(lane(&saved), lane(mixed), "undo saves the lane as it was");
}

/// A song whose one track plays lane `lead/play`: a saw at the pitch its curve says, or a kernel that plays the
/// place of the name its steps say.
fn heard_lane(names: bool) -> Fixture {
    let f = Fixture::new();
    let pack = crate::testing::fixtures().join("packs/kinds");
    f.write("music2.toml", format!("{MANIFEST}\"@test/kinds\" = {{ path = {:?} }}\n", pack.to_string_lossy()));
    let sound = match names {
        false => "osc.saw(lane.control(\"play\", \"hz\", 500))",
        true => "shape({ shape: lane.control(\"play\", \"choice\", \"saw\") })",
    };
    f.write(
        "song.ts",
        format!(
            "import {{ song, track }} from \"@m2/core\";\nimport {{ shape }} from \"@test/kinds\";\nimport {{ osc }} from \"std/dsp\";\n\
             const lead = track(\"lead\", ({{ lane }}) => {sound});\nexport default song(() => lead.out);\n"
        ),
    );
    f
}

// ARR-10, FMT-8a, CARD-15 (#311): the same for a curve and for a lane of names, whichever of the two is
// written -0, whichever id is the greater and whichever comes first in the file. A move or a copy of a third
// clip changes nothing before it; a clip moved onto the two plays over both; the two moved on, the same
// one plays. Undo and redo play what was there.
#[test]
fn what_plays_at_minus_0_is_what_plays_once_saved() {
    const LANE: [&str; 1] = ["lead/play"];
    for (names, unit, [first, second, third]) in
        [(false, "hz", ["300", "1500", "700"]), (true, "choice", [r#""square""#, r#""sine""#, r#""saw""#])]
    {
        let f = heard_lane(names);
        let mut s = opened(&f);
        let clip = |id: &str, start: &str, v: &str| format!(r#"{{"id": "{id}", "start": {start}, "length": 1, "points": [[0, {v}]]}}"#);
        let write = |s: &mut Session, clips: &[String]| {
            f.write("data/lead/play.json", format!(r#"{{"unit": "{unit}", "clips": [{}]}}"#, clips.join(", ")));
            assert!(s.refresh());
        };
        // Beats 0 to 2, a second, with one clip alone.
        let mut alone = |start: &str, v: &str| {
            write(&mut s, &[clip("a", start, v)]);
            heard(&s, 1.0)
        };
        let controls = [first, second].map(|v| [alone("0", v), alone("1", v)]);
        let landed = alone("0", third);
        assert!(controls[0][0] != controls[1][0] && controls[0][1] != controls[1][1] && landed != controls[1][0], "each is heard");
        for zeros in [["-0.0", "0"], ["0", "-0.0"], ["-0", "-0.0"], ["0", "0"]] {
            for ids in [["z", "a"], ["a", "z"]] {
                let [there, later] = &controls[usize::from(ids[1] > ids[0])];
                for turned in [false, true] {
                    let mut clips = vec![clip(ids[0], zeros[0], first), clip(ids[1], zeros[1], second), clip("m", "8", third)];
                    if turned {
                        clips.reverse();
                    }
                    for (g, after) in [
                        (phrase(&LANE, 8.0, 9.0, 8.0), there),
                        (copied(&LANE, 8.0, 9.0, 8.0), there),
                        (phrase(&LANE, 8.0, 9.0, -8.0), &landed),
                        (phrase(&LANE, 0.0, 1.0, 1.0), later),
                    ] {
                        let what = format!("{unit}: {ids:?} at {zeros:?}, turned {turned}, {g:?}");
                        write(&mut s, &clips);
                        assert!(heard(&s, 1.0) == *there, "{what}: before it");
                        go(&mut s, g);
                        assert!(heard(&s, 1.0) == *after, "{what}: after it");
                        s.undo().unwrap();
                        assert!(heard(&s, 1.0) == *there, "{what}: undone");
                        s.redo().unwrap();
                        assert!(heard(&s, 1.0) == *after, "{what}: done again");
                    }
                }
            }
        }
    }
}

/// `lane`'s clips by their ids: which of two at -0 and 0 comes first in a file isn't theirs to say.
fn by_id(s: &Session, lane: &str) -> LaneData {
    let a = addr(lane);
    let mut data = LaneData::clone(s.accepted().compiled.data.lane(a.module.as_str(), a.lane.as_str()).unwrap());
    match &mut data {
        LaneData::Control { clips, .. } => clips.sort_by(|a, b| a.id.cmp(&b.id)),
        LaneData::Steps { clips, .. } => clips.sort_by(|a, b| a.id.cmp(&b.id)),
        _ => unreachable!(),
    }
    data
}

// ARR-10: a copy leaves every clip as it was, uncut, and each clip it makes is new.
#[test]
fn a_copy_leaves_the_phrase_where_it_is() {
    let (f, mut s) = song();
    let before = files(&f);
    let done = go(&mut s, copied(&LANES, 8.0, 16.0, 32.0));
    assert_eq!(lane(&s, "bass/notes")[1..], ["* 40+10 [41@0+1 42@2+2 43@7+3]"]);
    assert_eq!(lane(&s, "bass/cutoff")[1..], ["* 40+8 [0:700 8:1500]"]);
    assert_eq!(lane(&s, "hats/hits")[2..], ["* 40+8 [60@0+1 60@7+1]"]);
    assert_eq!(done.made.len(), 3);
    for (file, text) in &before {
        // The last clip of a lane gets the comma of the one after it.
        for l in text.lines().filter(|l| l.contains("\"id\"") && !l.contains("0000002")) {
            assert!(f.read(file).contains(l.trim_end_matches(',')), "{file}: {l}");
        }
    }
    assert_eq!(sounding(&s, "bass/notes").len(), 9);
    s.undo().unwrap();
    assert_eq!(files(&f), before);
}

// ARR-10: a clip whose versions wait can't be cut (VER-4), and a move says so. It moves whole with
// them all; a copy of a part of it takes what plays.
#[test]
fn a_clip_with_versions_moves_whole_or_is_refused() {
    let versions = |start: f64| {
        format!(
            r#"{{"clips": [{{"id": "b0000001", "start": {start}, "length": 8, "notes": [{{"pitch": 40, "start": 1, "length": 1}}, {{"pitch": 41, "start": 5, "length": 1}}], "versions": [{{"name": "original"}}, {{"name": "busy", "notes": [{{"pitch": 50, "start": 5, "length": 1}}]}}]}}]}}"#
        )
    };
    let waiting = |s: &Session| match &**s.accepted().compiled.data.lane("bass", "notes").unwrap() {
        LaneData::Notes(cs) => cs.iter().map(|c| c.versions.len()).collect::<Vec<_>>(),
        _ => unreachable!(),
    };
    let f = fixture("examples/first-song");
    f.write("data/bass/notes.json", versions(4.0));
    let mut s = opened(&f);
    let why = refused(&f, &mut s, phrase(&["bass/notes"], 8.0, 16.0, 0.5));
    assert!(why.contains("versions that wait") && why.contains("Keep one version first"), "{why}");
    go(&mut s, copied(&["bass/notes"], 8.0, 16.0, 16.0));
    assert_eq!((lane(&s, "bass/notes").pop().unwrap(), waiting(&s)), ("* 24+4 [41@1+1]".to_string(), vec![2, 0]));
    drop(s);
    f.write("data/bass/notes.json", versions(8.0));
    let mut s = opened(&f);
    go(&mut s, phrase(&["bass/notes"], 8.0, 16.0, 0.5));
    assert_eq!((lane(&s, "bass/notes"), waiting(&s)), (vec!["b0000001 8.5+8 [40@1+1 41@5+1]".to_string()], vec![2]));
}

// ARR-10: a notes clip that crosses an edge with no note starting in the phrase is left as it is,
// though a note rings into it, and the lanes beside it move. A note past its clip's end stays
// hidden with the clip's last part, and one from before its start sounds as it did.
#[test]
fn only_notes_that_start_in_it_move() {
    let (f, mut s) = song();
    let bass = f.read("data/bass/notes.json");
    go(&mut s, phrase(&["bass/notes", "bass/cutoff"], 9.0, 10.0, 0.5));
    assert_eq!(f.read("data/bass/notes.json"), bass);
    assert_eq!(lane(&s, "bass/cutoff").len(), 3);

    let f = fixture("examples/first-song");
    f.write(
        "data/bass/notes.json",
        r#"{"clips": [{"id": "b0000001", "start": 8, "length": 16, "notes": [{"pitch": 40, "start": -1, "length": 3}, {"pitch": 41, "start": 4, "length": 1}, {"pitch": 42, "start": 17, "length": 1}]}]}"#,
    );
    let mut s = opened(&f);
    go(&mut s, phrase(&["bass/notes"], 8.0, 12.0, 0.5));
    assert_eq!(lane(&s, "bass/notes"), ["b0000001 8.5+4 [40@-1+3]", "* 12+12 [41@0+1 42@13+1]"]);
    assert_eq!(sounding(&s, "bass/notes"), [(40.0, 8.5, 10.5), (41.0, 12.0, 13.0)]);
}

/// A song with a lane of names, `lead/shape`: a saw, a square or a sine.
fn named_lane() -> Fixture {
    let f = Fixture::new();
    f.write("music2.toml", MANIFEST);
    f.write(
        "song.ts",
        "import { component, control, port, song, track } from \"@m2/core\";\nimport { osc } from \"std/dsp\";\n\
         const tone = component(\n  { id: \"tone\", controls: { shape: control.choice([\"saw\", \"square\", \"sine\"], \"saw\") }, output: port.audio() },\n  () => osc.saw(110),\n);\n\
         const lead = track(\"lead\", ({ lane }) => tone({ shape: lane.control(\"shape\", \"choice\", \"saw\") }));\n\
         export default song(() => lead.out);\n",
    );
    f
}

// ARR-10, CARD-15: a lane of names moves as a curve does: the name in effect at each edge goes on
// both sides of it, and the gap holds the one before.
#[test]
fn a_lane_of_names_moves_too() {
    let f = named_lane();
    f.write(
        "data/lead/shape.json",
        "{\"unit\": \"choice\", \"clips\": [\n  {\"id\": \"s0000001\", \"start\": 16, \"length\": 32, \"points\": [[0, \"sine\"], [12, \"square\"]]}\n]}\n",
    );
    let mut s = opened(&f);
    go(&mut s, phrase(&["lead/shape"], 24.0, 32.0, 2.0));
    assert_eq!(lane(&s, "lead/shape"), ["s0000001 16+10 [0:\"sine\"]", "* 26+8 [0:\"sine\" 4:\"square\"]", "* 32+16 [0:\"square\"]"]);
}

/// A 16-bit mono WAV, 30 seconds long.
fn wav() -> Vec<u8> {
    let spec = hound::WavSpec { channels: 1, sample_rate: 8_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut out = std::io::Cursor::new(vec![]);
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    (0..240_000).for_each(|i| w.write_sample(((i as f32 * 0.05).sin() * 16_000.0) as i16).unwrap());
    w.finalize().unwrap();
    out.into_inner()
}

// ARR-10: audio is cut as Split cuts it: each part goes on in its file by the seconds before it,
// with the tempo change inside the phrase counted, and a pitched clip that crosses is refused.
#[test]
fn audio_goes_with_it_over_a_tempo_change() {
    let f = fixture("examples/first-song");
    let a = {
        let mut s = f.open();
        let a = import::audio(&f.0, Source::Bytes { name: "vox.wav".into(), bytes: wav() }, &mut |_| {}).unwrap();
        import::place(&mut s, &[a], &Target::Track { module: "keys".into(), beat: 0.0 }).unwrap();
        let placed: serde_json::Value = serde_json::from_str(&f.read("data/vox/clips.json")).unwrap();
        placed["clips"][0]["hash"].as_str().unwrap().to_string()
    };
    let vox = |pitch: f64| {
        format!(
            r#"{{"clips": [{{"id": "v0000001", "start": 4, "length": 16, "asset": "vox.wav", "hash": "{a}", "offset": 1, "gain_db": 0, "fade_in": 0.01, "fade_out": 0.02, "reverse": false, "pitch": {pitch}, "warp": []}}]}}"#
        )
    };
    f.write(
        "data/arrangement.json",
        r#"{"tempo": [{"beat": 0, "bpm": 120}, {"beat": 12, "bpm": 60}], "meter": [{"beat": 0, "beats": 4, "unit": 4}]}"#,
    );
    f.write("data/bass/notes.json", BASS);
    f.write("data/vox/clips.json", vox(0.0));
    let mut s = opened(&f);
    go(&mut s, phrase(&["bass/notes", "vox/clips"], 8.0, 16.0, 0.5));
    assert_eq!(
        lane(&s, "vox/clips"),
        ["v0000001 4+4 [offset 1 fades 0.01/0]", "* 8.5+8 [offset 3 fades 0/0]", "* 16+4 [offset 9 fades 0/0.02]"]
    );
    drop(s);
    f.write("data/vox/clips.json", vox(3.0));
    let mut s = opened(&f);
    let why = refused(&f, &mut s, phrase(&["bass/notes", "vox/clips"], 20.5, 21.0, 0.5));
    assert!(why.contains("Nothing"), "{why}");
    let why = refused(&f, &mut s, phrase(&["bass/cutoff", "vox/clips"], 8.0, 16.0, 0.5));
    assert!(why.contains("its pitch is changed"), "{why}");
}

// ARR-10: moved half a beat and back, the song plays the same samples; undo puts every byte back,
// the whole phrase in one step; and a song closed and opened again has it where it was put.
#[test]
fn there_and_back_again() {
    let (f, mut s) = song();
    let before = files(&f);
    let plays = |s: &Session| {
        let rev = s.accepted();
        let sound = m2_runtime::Renderer::new(&rev.compiled.flat, &rev.compiled.data, &s.packages, 48_000).unwrap().render(9.0).unwrap();
        (sounding(s, "bass/notes"), sounding(s, "hats/hits"), sound)
    };
    let was = plays(&s);
    assert!(was.2.iter().any(|x| x[0] != 0.0));
    let done = go(&mut s, phrase(&LANES, 8.0, 16.0, 0.5));
    assert!(plays(&s).2 != was.2, "half a beat later is another song");
    let put = files(&f);
    let again = opened(&f);
    for l in LANES {
        assert_eq!(lane(&again, l), lane(&s, l));
    }
    drop(again);
    assert_eq!(files(&f), put, "opening it writes nothing");
    let mut clips: Vec<ClipRef> = vec![ClipRef { lane: addr("hats/hits"), id: Some("h0000001".into()), at: None, sha: None }];
    let moved = done.made.iter().filter(|(_, id)| done.starts[id] == 8.5);
    clips.extend(moved.map(|(lane, id)| ClipRef { lane: lane.clone(), id: Some(id.clone()), at: None, sha: None }));
    assert_eq!(clips.len(), 3);
    go(&mut s, Gesture::Move { clips, by: -0.5, to: None, copy: false });
    let now = plays(&s);
    assert_eq!((&now.0, &now.1), (&was.0, &was.1));
    assert!(now.2 == was.2, "the same samples");
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(files(&f), before);
}

// ARR-10: a lane with nothing in the phrase is left alone, one named twice counts once, and an
// edge a hair off a clip's (a tenth added up) cuts no sliver off it.
#[test]
fn lanes_and_edges_are_read_kindly() {
    let (f, mut s) = song();
    let kick = f.read("data/kick/hits.json");
    f.write("data/keys/chords.json", "{\"clips\": []}\n");
    assert!(s.refresh());
    let done = go(&mut s, phrase(&["hats/hits", "keys/chords", "hats/hits"], 8.0 + EPS / 4.0, 16.0 - EPS / 4.0, 1.0));
    assert_eq!(lane(&s, "hats/hits")[0], "h0000001 9+8 [60@0+1 60@7+1]");
    assert_eq!((done.made.len(), done.files), (0, vec!["data/hats/hits.json".to_string()]));
    assert_eq!(f.read("data/kick/hits.json"), kick, "a lane it doesn't name stays");
}

// ARR-10: what can't be done is refused in words, and nothing is written.
#[test]
fn it_is_refused_in_words() {
    let (f, mut s) = song();
    for (g, says) in [
        (phrase(&LANES, 8.0, 16.0, 0.0), "how far"),
        (phrase(&LANES, 8.0, 16.0, f64::NAN), "number of beats"),
        (phrase(&LANES, 16.0, 8.0, 1.0), "end after it starts"),
        (phrase(&LANES, 8.0, 8.0, 1.0), "end after it starts"),
        (phrase(&LANES, -4.0, 8.0, 8.0), "before the song starts"),
        (phrase(&LANES, 8.0, 16.0, -9.0), "before the song starts"),
        (phrase(&[], 8.0, 16.0, 1.0), "at least one lane"),
        (phrase(&LANES, 100.0, 104.0, 1.0), "Nothing on"),
        (phrase(&["bass/notes", "nobody/notes"], 8.0, 16.0, 1.0), "no track `nobody`"),
        (phrase(&["bass/notes", "bass/nothing"], 8.0, 16.0, 1.0), "has no lane `nothing`"),
        (copied(&LANES, 8.0, 16.0, 0.0), "how far"),
    ] {
        let why = refused(&f, &mut s, g.clone());
        assert!(why.contains(says), "{g:?}: {why}");
    }
}

// ARR-10 (F9 of #298): a phrase is its span, with the rests in it: it is refused where the span would
// start before the song, though no clip would, moved or copied, on one lane or on several, and the
// words say how far it can go. Nothing of the song changes: no file, no revision, no undo step.
#[test]
fn it_never_starts_before_the_song() {
    let (f, mut s) = song();
    // The curve starts two beats after the phrase does; the other lanes start at beats 0 and 8.
    curves(&f, &mut s, &[("c0000001", 2.0, 1.0, "[0, 300]"), ("c0000002", 6.0, 8.0, "[0, 700]")]);
    let (number, before) = (s.accepted().number, files(&f));
    for (lanes, start, end, by, far) in [
        // A leading rest, of a phrase at the song's start and of one after it.
        (&["bass/cutoff"][..], 0.0, 4.0, -1.0, "the phrase starts where the song does, so it can only go later"),
        (&["bass/cutoff"], 0.0, 4.0, -0.001, "it can only go later"),
        (&["bass/cutoff"], 1.0, 4.0, -1.5, "the phrase starts at bar 1 beat 2, so it can go 1 beat earlier at most"),
        (&["bass/cutoff"], 1.5, 4.0, -2.0, "the phrase starts at bar 1 beat 2.5, so it can go 1.5 beats earlier at most"),
        (&["hats/hits"], 4.0, 16.0, -5.0, "the phrase starts at bar 2, so it can go 4 beats earlier at most"),
        // Part of a clip, after a rest: the curve's second clip is cut at beat 8.
        (&["bass/cutoff"], 4.0, 8.0, -5.0, "it can go 4 beats earlier at most"),
        // On several lanes, on some of which nothing starts so early.
        (&LANES, 4.0, 16.0, -4.5, "it can go 4 beats earlier at most"),
        (&["bass/cutoff", "hats/hits"], 5.0, 16.0, -6.0, "it can go 5 beats earlier at most"),
        // Three millionths of a beat too far is too far.
        (&["bass/cutoff"], 1.0, 4.0, -1.000003, "it can go 1 beat earlier at most"),
    ] {
        for (g, what) in
            [(phrase(lanes, start, end, by), "The phrase can't"), (copied(lanes, start, end, by), "A copy of the phrase can't")]
        {
            let why = refused(&f, &mut s, g.clone());
            assert!(why.starts_with(&format!("{what} start before the song starts: ")) && why.contains(far), "{g:?}: {why}");
        }
    }
    for start in [-1.0, -0.001] {
        for g in [phrase(&["bass/cutoff"], start, 4.0, 2.0), copied(&["bass/cutoff"], start, 4.0, 2.0)] {
            assert_eq!(refused(&f, &mut s, g), "A phrase can't start before the song starts (bar 1).", "from {start}");
        }
    }
    assert_eq!((s.accepted().number, files(&f)), (number, before), "nothing written, and no step to undo");
    // As far as it can go it goes, with its rest: the curve starts a beat after the song does.
    go(&mut s, phrase(&["bass/cutoff"], 1.0, 4.0, -1.0));
    assert_eq!(placed(&s)[0], ("c0000001".into(), 1.0, 300.0));
}

// ARR-10, KIT-11 (F9 of #298): a sum that misses the song's start by a hair is at it, and is written
// as 0: 0.8 - 0.7999999999999999 isn't 0, and 0.8 - 0.8000000000000002 is less.
#[test]
fn a_hair_before_the_song_is_its_start() {
    let (f, mut s) = song();
    for (start, by) in [
        (0.8, -0.8),
        (0.8, -0.7999999999999999),
        (0.8, -0.8000000000000002),
        (0.8, -0.800001),
        (0.7999999999999999, -0.8),
        (0.1 + 0.2, -0.3),
        (0.3, -0.1 - 0.2),
        (1.0 / 3.0, -0.333333),
        (1.0 / 3.0, -0.333334),
    ] {
        for copy in [false, true] {
            curves(&f, &mut s, &[("c0000001", start, 0.5, "[0, 300]")]);
            let lanes = ["bass/cutoff"];
            go(&mut s, if copy { copied(&lanes, start, start + 0.5, by) } else { phrase(&lanes, start, start + 0.5, by) });
            let first = placed(&s)[0].1;
            // A third less 0.333333 is no float noise, but what was asked for.
            assert!(first.is_sign_positive() && first < 4e-7, "{start} by {by} {copy}: {first}");
            assert!(first == 0.0 || start == 1.0 / 3.0, "{start} by {by} {copy}: {first}");
            assert!((cutoff(&s, first), cutoff(&s, 0.49)) == (300.0, 300.0));
        }
    }
    // A phrase said to start a hair before the song, or at -0, starts with it.
    for start in [-0.0, -1e-16, -4e-7] {
        curves(&f, &mut s, &[("c0000001", 0.0, 0.5, "[0, 300]")]);
        go(&mut s, phrase(&["bass/cutoff"], start, 0.5, 2.0));
        assert_eq!(placed(&s), [("c0000001".into(), 2.0, 300.0)], "from {start}");
    }
}

// ARR-10, AGENT-2: a phrase is named by its beats, so a change to one of its lanes since it was
// drawn refuses it, though it touched another clip; one to a lane it doesn't name doesn't.
#[test]
fn a_phrase_from_before_anothers_change_is_refused() {
    let (f, mut s) = song();
    let nudge = |lane: &str, id: &str| Gesture::Move {
        clips: vec![ClipRef { lane: addr(lane), id: Some(id.into()), at: None, sha: None }],
        by: 8.0,
        to: None,
        copy: false,
    };
    let base = s.accepted().number;
    go(&mut s, nudge("hats/hits", "h0000002"));
    let before = files(&f);
    let late = edit_since(&mut s, &phrase(&LANES, 8.0, 16.0, 0.5), "tx-late", Some(base));
    match late {
        Err(EditError::Changed(files)) => assert_eq!(files[0].file, "data/hats/hits.json"),
        other => panic!("{other:?}"),
    }
    assert_eq!(files(&f), before, "nothing written");
    edit_since(&mut s, &phrase(&["bass/notes", "bass/cutoff"], 8.0, 16.0, 0.5), "tx-other", Some(base)).unwrap();
}
