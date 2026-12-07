//! Game values in the editor (GAME-5): one control by its name, however many calls read it; a set
//! writes every call's default, one Tx and one undo step; the view's knob on each call's node, with
//! the declaration's range, refusing Automate and a cable in words.

use serde_json::json;

use crate::testing::{Fixture, fixture};
use crate::{Gestures, undo};

const LAYERS: &str = "core/session/tests/fixtures/layers";

fn layers() -> Fixture {
    fixture(LAYERS)
}

// GAME-5: `danger`, read by the drums and the pad, each from its own call, is one control: its name
// is its id, it counts both, and the place of each call's default is in it. The numbers written at
// those calls aren't listed apart.
#[test]
fn a_game_value_is_one_control_by_its_name() {
    let f = layers();
    let s = f.open();
    let all = s.controls();
    let c = all.iter().find(|c| c.id == "danger").unwrap_or_else(|| panic!("{:?}", all.iter().map(|c| &c.id).collect::<Vec<_>>()));
    assert_eq!((c.value, c.unit, c.uses, c.written), (0.0, None, 2, true));
    assert_eq!((c.file.as_str(), c.literal.as_str()), ("tracks/drums.ts", "0"), "its first call's place");
    let game = c.game.as_ref().expect("its declaration");
    assert_eq!((game.name.as_str(), game.range, game.log), ("danger", Some([0.0, 1.0]), false));
    let also: Vec<&str> = c.also.iter().map(|x| x.file.as_str()).collect();
    assert_eq!(also, ["tracks/pad.ts"], "the other call's default");
    assert!(!all.iter().any(|x| x.origin.value.is_some() && x.id != "danger"), "never by where it is written");
}

// GAME-5, WRITE-10: setting it by its name writes the default of every call, one Values Tx and one
// undo step, and the song plays it (one value, so both reads move); a name carries across revisions.
#[test]
fn a_set_by_name_writes_every_call() {
    let f = layers();
    let mut s = f.open();
    let at = s.accepted().number;
    let done = s.write(at, "danger", &json!(0.5), None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((done.before.as_str(), done.after.as_str()), ("0", "0.5"));
    for file in ["tracks/drums.ts", "tracks/pad.ts"] {
        assert!(f.read(file).contains("value(\"danger\", 0.5, { range: [0, 1] })"), "{file}: {}", f.read(file));
    }
    let c = s.controls().into_iter().find(|c| c.id == "danger").unwrap();
    assert_eq!((c.value, c.uses), (0.5, 2));
    // Named at the revision before, it is still that value: its name doesn't move.
    s.set(at, "danger", 0.25, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(f.read("tracks/pad.ts").contains("value(\"danger\", 0.25, "));
    // One undo step each: back to 0.5 in both files, then 0.
    undo(&mut s).unwrap();
    assert!(f.read("tracks/drums.ts").contains("value(\"danger\", 0.5, ") && f.read("tracks/pad.ts").contains("value(\"danger\", 0.5, "));
    undo(&mut s).unwrap();
    assert!(f.read("tracks/drums.ts").contains("value(\"danger\", 0, ") && f.read("tracks/pad.ts").contains("value(\"danger\", 0, "));
}

// GAME-5: in the app it is a knob on the node of each call, named by what the code binds it to,
// with the declaration's range; it takes no lane and no cable, said in words.
#[test]
fn the_view_shows_a_knob_on_each_call() {
    let f = layers();
    let s = f.open();
    let view = crate::view::view(&s);
    for module in ["drums", "pad"] {
        let m = view.modules.iter().find(|m| m.key == module).unwrap();
        let (node, knob) = m
            .nodes
            .iter()
            .find_map(|n| n.knobs.iter().find(|k| k.id == "danger").map(|k| (n, k)))
            .unwrap_or_else(|| panic!("{module}: no knob danger"));
        assert_eq!((node.kind, node.label.as_str()), ("value", "danger"), "{module}");
        assert_eq!((knob.label.as_str(), knob.range, knob.log, knob.uses), ("danger", Some([0.0, 1.0]), false, 2), "{module}");
        let words = "Leave danger as a number: it is a game value, which the game sets while the song plays";
        assert!(knob.automate_refused.as_deref().is_some_and(|w| w.starts_with(words)), "{module}: {:?}", knob.automate_refused);
        assert!(knob.cable_refused.as_deref().is_some_and(|w| w.starts_with(words)), "{module}: {:?}", knob.cable_refused);
    }
}
