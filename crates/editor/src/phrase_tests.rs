//! A phrase moved with its automation (ARR-10), on the first song with lanes of its own: a bass
//! line held over both edges of beats 8 to 16, a cutoff curve through them with two points on beat
//! 8, and hats in clips of their own.

use std::collections::BTreeMap;

use m2_session::Session;
use m2_song::{ClipId, LaneAddr, LaneData};

use super::EPS;
use crate::EditError;
use crate::clips::{ClipRef, ClipsEdited, Gesture, edit, edit_since};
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

// ARR-10, CARD-15: a lane of names moves as a curve does: the name in effect at each edge goes on
// both sides of it, and the gap holds the one before.
#[test]
fn a_lane_of_names_moves_too() {
    let f = Fixture::new();
    f.write("music2.toml", MANIFEST);
    f.write(
        "song.ts",
        "import { component, control, port, song, track } from \"@m2/core\";\nimport { osc } from \"std/dsp\";\n\
         const tone = component(\n  { id: \"tone\", controls: { shape: control.choice([\"saw\", \"square\", \"sine\"], \"saw\") }, output: port.audio() },\n  () => osc.saw(110),\n);\n\
         const lead = track(\"lead\", ({ lane }) => tone({ shape: lane.control(\"shape\", \"choice\", \"saw\") }));\n\
         export default song(() => lead.out);\n",
    );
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
