//! A note's bend from the terminal (FMT-26): `m2 check` says where one isn't heard (DIAG-7).

mod app;

use app::{App, Temp, copy, example, m2_in, said};
use serde_json::{Value, json};

const UNHEARD: &str = "Kick: 2 notes have a bend that Drum can't play. They sound at their written pitch.";

/// The first `count` notes of the song's lane `file`, bent by `bend`.
fn bend(song: &std::path::Path, file: &str, count: usize, bend: &Value) {
    let path = song.join(file);
    let mut lane: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for n in &mut lane["clips"][0]["notes"].as_array_mut().unwrap()[..count] {
        n["bend"] = bend.clone();
    }
    std::fs::write(&path, lane.to_string()).unwrap();
}

// DIAG-7: `m2 check` says a bend that isn't heard, beside `--json`'s graph as without it, and the
// app that has the song open has it in the problems it shows. The song builds and opens all the
// same, and one whose bends are heard says nothing.
#[test]
fn a_bend_that_isnt_heard_is_said_by_check_and_by_the_app() {
    let app = App::open("first-song", |song| {
        bend(song, "data/kick/hits.json", 2, &json!([[0.1, 0], [0.2, -5]]));
        bend(song, "data/bass/notes.json", 1, &json!([[0.1, 2]]));
    });
    let home = m2_song::pack::test_home();
    for args in [&["check", app.dir()][..], &["check", app.dir(), "--json"]] {
        let o = m2_in(&home, args, &[]);
        assert!(o.status.success(), "{args:?}: {}", said(&o));
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        let bends: Vec<&str> = err.lines().filter(|l| l.contains("bend")).collect();
        assert_eq!(bends.len(), 1, "{args:?}: {err}");
        assert!(bends[0].starts_with("warning: ") && bends[0].contains("bend.unheard") && bends[0].contains(UNHEARD), "{args:?}: {err}");
        if args.contains(&"--json") {
            serde_json::from_slice::<Value>(&o.stdout).expect("the graph alone on the output");
        }
    }
    let state = app.running.state.graph.state().unwrap();
    let problems: Vec<&Value> = state["problems"].as_array().unwrap().iter().filter(|p| p["code"] == "bend.unheard").collect();
    assert_eq!(problems.len(), 1, "{}", state["problems"]);
    let said = |key: &str| problems[0][key].as_str().unwrap_or_default();
    assert_eq!((said("severity"), said("src"), said("message")), ("warning", "data/kick/hits.json", UNHEARD));
}

// DIAG-7: a drum cut by its own hits plays them as any drum does, so a bend among them is said by
// `m2 check` as it is for a drum that nothing cuts: once, and in the hits' own file.
#[test]
fn a_bend_a_drum_cut_by_its_own_hits_cant_play_is_said_by_check() {
    let song = Temp::new("bends");
    copy(&example("first-song"), &song.0);
    // The hats' notes are a tenth of a beat long.
    bend(&song.0, "data/hats/hits.json", 2, &json!([[0, 0], [0.05, -5]]));
    let words = "Hats: 2 notes have a bend that Drum can't play. They sound at their written pitch.";
    for call in ["drums.drum(hits)", "drums.drum(hits, hits)"] {
        let code = format!(
            "import {{ track }} from \"@m2/core\";\nimport {{ drums }} from \"@m2/drums\";\n\n\
             export default track(\"hats\", {{ name: \"Hats\" }}, ({{ lane }}) => {{\n  const hits = lane.notes(\"hits\");\n  return {call};\n}});\n"
        );
        std::fs::write(song.0.join("tracks/hats.ts"), code).unwrap();
        let o = m2_in(&m2_song::pack::test_home(), &["check", song.0.to_str().unwrap()], &[]);
        assert!(o.status.success(), "{call}: {}", said(&o));
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        let bends: Vec<&str> = err.lines().filter(|l| l.contains("bend")).collect();
        assert_eq!(bends.len(), 1, "{call}: {err}");
        assert!(["warning: ", "bend.unheard", "data/hats/hits.json", words].iter().all(|w| bends[0].contains(w)), "{call}: {err}");
    }
}
