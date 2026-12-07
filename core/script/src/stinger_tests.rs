//! Stinger tracks (GAME-13): `stinger(key, fn)` is a track whose clips no render plays where they
//! sit; a page plays its notes only as a stinger (GAME-14). It has no audio lane.

use std::time::Duration;

use super::*;

fn build_of(song: &str) -> Result<Ir, Vec<Diagnostic>> {
    let files: BTreeMap<String, String> = [("song.ts".to_string(), song.to_string())].into();
    let mut o = Options::new(files, "song.ts");
    o.packages.push(("std".into(), Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std")));
    o.dependencies.push("std".into());
    o.time_limit = Duration::from_secs(2);
    build(&o)
}

/// A song with a `lead` track and a `win` stinger declared as `win`, both played.
fn with_win(win: &str) -> Result<Ir, Vec<Diagnostic>> {
    build_of(&format!(
        "import {{ kernel, song, stinger, track }} from \"@m2/core\";\n\
         const lead = track(\"lead\", ({{ lane }}) => {{ lane.notes(\"notes\"); return kernel(\"std:saw\", {{ freq: 220 }}); }});\n\
         const win = {win};\n\
         export default song(() => kernel(\"std:add\", {{ a: lead.out, b: win.out }}));\n"
    ))
}

// GAME-13: `stinger()` makes a track (`track: true`, `stinger: true`) with its name and lanes, as
// `track()` does; a track keeps no `stinger` (ID-11).
#[test]
fn a_stinger_is_a_track_marked_so() {
    let ir = with_win(
        "stinger(\"win\", { name: \"Win\" }, ({ lane }) => { lane.notes(\"notes\"); return kernel(\"std:saw\", { freq: 440 }); })",
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let win = ir.modules.iter().find(|m| m.key == "win").unwrap();
    assert!(win.track && win.stinger && !win.bus && win.label.as_deref() == Some("Win"));
    assert_eq!(win.lanes.iter().map(|l| l.key.as_str()).collect::<Vec<_>>(), ["notes"]);
    let lead = ir.modules.iter().find(|m| m.key == "lead").unwrap();
    assert!(lead.track && !lead.stinger);
    let json = serde_json::to_value(&ir).unwrap();
    let modules = json["modules"].as_array().unwrap();
    assert!(modules.iter().filter(|m| m["key"] != "win").all(|m| m.get("stinger").is_none()), "only the stinger says so");
    // Without options, too.
    let bare = with_win("stinger(\"win\", () => kernel(\"std:saw\", { freq: 440 }))").unwrap_or_else(|e| panic!("{e:?}"));
    assert!(bare.modules.iter().any(|m| m.key == "win" && m.stinger));
}

// GAME-13: a stinger plays notes: an audio lane is refused as the call runs, the fix first; and a
// stinger's key is a track key, unique among tracks.
#[test]
fn a_stinger_has_no_audio_lane() {
    let e = with_win("stinger(\"win\", ({ lane }) => { lane.audio(\"take\"); return kernel(\"std:saw\", { freq: 440 }); })").unwrap_err();
    assert!(
        e.iter().any(|d| d.message.contains(
            "Put the stinger \"win\"'s sound in a notes lane: a stinger plays notes, so it can't have an audio lane (\"take\")."
        )),
        "{e:?}"
    );
    let e = with_win("stinger(\"lead\", () => kernel(\"std:saw\", { freq: 440 }))").unwrap_err();
    assert!(e.iter().any(|d| d.code == "key.duplicate"), "{e:?}");
}
