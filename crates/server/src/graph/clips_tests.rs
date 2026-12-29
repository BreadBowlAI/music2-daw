//! Clip gestures on the server (8b.5): the data path, the answer's new clips, and undo.

use m2_editor::clips::{ClipRef, Gesture};
use m2_song::LaneAddr;

use super::super::tests::{Fixture, KICK, eventually, generation, synced};
use super::*;

fn session(graph: &Graph) -> u64 {
    graph.state().unwrap()["session"].as_u64().unwrap()
}

fn done(a: Answer) -> Value {
    match a {
        Answer::Done(v) => v,
        Answer::Changed(why) => panic!("changed: {why}"),
    }
}

// PLANE-1, RENDER-26: a clip gesture is a data-only Tx: no QuickJS run, the same renderer plays
// on with the lane swapped in, and the answer names the clip it made. Undo goes the same way.
#[test]
fn a_clip_gesture_takes_the_data_path() {
    let fixture = Fixture::new();
    fixture.write(KICK);
    let graph = fixture.open();
    graph.transport("play").unwrap();
    eventually("it plays", || graph.status().playing);
    let first = generation(&graph);
    let builds = graph.inspect(|_| m2_script::builds());
    let token = session(&graph);
    let hits = LaneAddr::new("kick", "hits").unwrap();
    let made = done(graph.clips(token, Gesture::Create { lane: hits.clone(), start: 0.0, length: Some(4.0) }).unwrap());
    assert_eq!((made["file"].as_str(), made["after"].as_str()), (Some("data/kick/hits.json"), Some("clip at bar 1 (1 bar)")));
    let id = made["made"][0]["id"].as_str().unwrap().to_string();
    assert_eq!((made["made"][0]["module"].as_str(), made["made"][0]["lane"].as_str()), (Some("kick"), Some("hits")));
    let clip = ClipRef { lane: hits.clone(), id: Some(id.clone()), at: None, sha: None };
    let notes = vec![m2_song::Note { pitch: 24.0, start: 0.0, length: 0.25, velocity: 1.0, bend: vec![] }];
    // Notes aren't drawn by a gesture yet (B7): a whole clip put is.
    let put = json!({"id": id, "start": 0, "length": 4, "notes": notes});
    done(graph.clips(token, Gesture::Set { lane: hits.clone(), put: vec![put], delete: vec![] }).unwrap());
    done(graph.clips(token, Gesture::Move { clips: vec![clip], by: 4.0, to: None, copy: true }).unwrap());
    let state = graph.state().unwrap();
    let shown = &state["timeline"]["tracks"][0]["lanes"][0]["clips"];
    assert_eq!((shown[0]["start"].as_f64(), shown[1]["start"].as_f64()), (Some(0.0), Some(4.0)), "{shown}");
    assert_eq!(graph.inspect(|_| m2_script::builds()), builds, "no QuickJS run");
    assert_eq!(generation(&graph), first, "no new renderer: the lane was swapped in");
    assert!(synced(&graph));
    graph.undo(token).unwrap();
    assert_eq!(generation(&graph), first);
    assert!(synced(&graph));
    // Another session's gesture is refused.
    assert!(graph.clips(token + 1, Gesture::Create { lane: hits, start: 8.0, length: None }).is_err());
}

// AGENT-27, FMT-8a: an edit reads the same whichever route it takes: the roll's, or a write of the
// whole lane as the file would have it. A clip that starts at `-0` starts at beat 0 for both, and what
// the answer says is what undo and redo say.
#[test]
fn a_louder_note_beside_a_clip_at_minus_0_reads_the_same_by_both_routes() {
    for zero in ["-0.0", "0"] {
        for by_roll in [true, false] {
            let fixture = Fixture::new();
            fixture.write(KICK);
            let line = |id: &str, start: &str, length: u32, pitch: u32, velocity: f64| {
                format!(
                    r#"{{"id": "{id}", "start": {start}, "length": {length}, "notes": [{{"pitch": {pitch}, "start": 0, "length": 0.25, "velocity": {velocity}}}]}}"#
                )
            };
            let a = |velocity: f64| line("a", "0", 2, 57, velocity);
            fixture.put("data/kick/hits.json", &format!("{{\"clips\": [{}, {}]}}\n", a(0.5), line("z", zero, 4, 70, 0.5)));
            let graph = fixture.open();
            let state = graph.state().unwrap();
            let (token, revision) = (state["session"].as_u64().unwrap(), state["view"]["revision"].as_u64().unwrap());
            let louder: m2_song::NoteClip = serde_json::from_str(&a(0.85)).unwrap();
            let said = if by_roll {
                let clip = ClipRef { lane: LaneAddr::new("kick", "hits").unwrap(), id: Some("a".into()), at: None, sha: None };
                done(graph.clips(token, Gesture::Notes { clip, notes: louder.notes, length: None }).unwrap())
            } else {
                let z = serde_json::from_str(&line("z", "0", 4, 70, 0.5)).unwrap();
                graph.write_notes(token, revision, "kick", "hits", &[louder, z]).unwrap()
            };
            let (soft, loud) = ("A3 at bar 1 beat 1, velocity 50%", "A3 at bar 1 beat 1, velocity 85%");
            let case = format!("z at {zero}, by {}", if by_roll { "the roll" } else { "a lane write" });
            let words = |v: &Value| (v["before"].as_str().unwrap().to_string(), v["after"].as_str().unwrap().to_string());
            assert_eq!(words(&said), (soft.into(), loud.into()), "{case}");
            assert_eq!(words(&graph.undo(token).unwrap()), (loud.into(), soft.into()), "{case}: undone");
            assert_eq!(words(&graph.redo(token).unwrap()), (soft.into(), loud.into()), "{case}: redone");
            assert!(synced(&graph), "{case}");
        }
    }
}

// AGENT-27, as Codex's review found it: the same of two clips with no ids that start together, last as
// long and hold one note, when that of one is made louder than the other's.
#[test]
fn a_note_past_the_next_clips_velocity_reads_the_same_by_both_routes() {
    for (zero, by_roll) in [("-0.0", true), ("-0.0", false), ("0", true), ("0", false)] {
        let fixture = Fixture::new();
        fixture.write(KICK);
        let line = |start: &str, velocity: f64| {
            format!(r#"{{"start": {start}, "length": 4, "notes": [{{"pitch": 57, "start": 0, "length": 0.25, "velocity": {velocity}}}]}}"#)
        };
        fixture.put("data/kick/hits.json", &format!("{{\"clips\": [{}, {}]}}\n", line("0", 0.5), line(zero, 0.65)));
        let graph = fixture.open();
        let state = graph.state().unwrap();
        let (token, revision) = (state["session"].as_u64().unwrap(), state["view"]["revision"].as_u64().unwrap());
        let louder: m2_song::NoteClip = serde_json::from_str(&line("0", 0.85)).unwrap();
        let said = if by_roll {
            let clip = ClipRef { lane: LaneAddr::new("kick", "hits").unwrap(), id: None, at: Some((0.0, 0)), sha: None };
            done(graph.clips(token, Gesture::Notes { clip, notes: louder.notes, length: None }).unwrap())
        } else {
            let next = serde_json::from_str(&line("0", 0.65)).unwrap();
            graph.write_notes(token, revision, "kick", "hits", &[louder, next]).unwrap()
        };
        let (soft, loud) = ("A3 at bar 1 beat 1, velocity 50%", "A3 at bar 1 beat 1, velocity 85%");
        let case = format!("the next at {zero}, by {}", if by_roll { "the roll" } else { "a lane write" });
        let words = |v: &Value| (v["before"].as_str().unwrap().to_string(), v["after"].as_str().unwrap().to_string());
        assert_eq!(words(&said), (soft.into(), loud.into()), "{case}");
        assert_eq!(words(&graph.undo(token).unwrap()), (loud.into(), soft.into()), "{case}: undone");
        assert_eq!(words(&graph.redo(token).unwrap()), (soft.into(), loud.into()), "{case}: redone");
        assert!(synced(&graph), "{case}");
    }
}

// WRITE-12, G6: every clip in the published timeline carries its `sha`; a gesture that names a
// clip with the `sha` it was drawn with goes ahead, and one drawn before an outside change is
// answered 409's words, naming the clip, and changes nothing.
#[test]
fn the_timeline_carries_each_clips_sha_and_a_stale_one_is_refused() {
    let fixture = Fixture::new();
    fixture.write(KICK);
    fixture.put(
        "data/kick/hits.json",
        "{\"clips\": [{\"id\": \"a\", \"start\": 0, \"length\": 4, \"notes\": []}, {\"start\": 4, \"length\": 4, \"notes\": []}]}\n",
    );
    let graph = fixture.open();
    let token = session(&graph);
    let clips = |graph: &Graph| graph.state().unwrap()["timeline"]["tracks"][0]["lanes"][0]["clips"].clone();
    let shown = clips(&graph);
    let line = "{\"id\": \"a\", \"start\": 0, \"length\": 4, \"notes\": []}";
    assert_eq!(shown[0]["sha"], json!(m2_editor::clips::sha(line)), "{shown}");
    assert_eq!(shown[1]["sha"].as_str().map(str::len), Some(16), "an anonymous clip has one too");
    let hits = LaneAddr::new("kick", "hits").unwrap();
    let seen = |sha: &Value| ClipRef { lane: hits.clone(), id: Some("a".into()), at: None, sha: sha.as_str().map(str::to_string) };
    done(graph.clips(token, Gesture::Move { clips: vec![seen(&shown[0]["sha"])], by: 8.0, to: None, copy: false }).unwrap());
    let moved = clips(&graph);
    assert_ne!(moved[1]["sha"], shown[0]["sha"], "the moved clip's line, and its sha, changed");

    let text = fixture.read("data/kick/hits.json").replacen("\"start\": 8", "\"start\": 12", 1);
    fixture.put("data/kick/hits.json", &text);
    let stale = || Gesture::Delete { clips: vec![seen(&moved[1]["sha"])] };
    // Not taken in yet: the commit finds the clip changed on disk (WRITE-3).
    match graph.clips(token, stale()).unwrap() {
        Answer::Changed(why) => assert!(why.contains("clip `a`") && why.contains("changed since"), "{why}"),
        Answer::Done(v) => panic!("deleted a clip changed since: {v}"),
    }
    // Taken in: the window's `sha` is stale.
    assert!(graph.poll());
    match graph.clips(token, stale()).unwrap() {
        // By who changed it: a file saved outside, taken in (AGENT-2).
        Answer::Changed(why) => assert!(why.contains("clip `a`") && why.contains("was changed outside the app"), "{why}"),
        Answer::Done(v) => panic!("deleted a clip changed since: {v}"),
    }
    assert_eq!(fixture.read("data/kick/hits.json"), text);
}
