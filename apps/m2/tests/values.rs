//! Game values in `m2` (GAME-5): `m2 controls` lists one by its name, however many calls read it;
//! `m2 set <song> <name> <value>` writes the default of every call; and `m2 export --web` carries it
//! in `controls.json`, with its name as its id. On `layers`, whose drums and pad each read `danger`.
//! Each in a scratch folder, with a HOME of its own (PLAT-7).

mod app;

use std::path::{Path, PathBuf};
use std::process::Output;

use app::{Temp, copy, said};
use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `m2 args…` with the tests' home, which holds the packs this tree bundles.
fn m2(args: &[&str]) -> Output {
    let o = app::m2_in(&m2_song::pack::test_home(), args, &[]);
    assert!(o.status.success(), "m2 {}: {}", args.join(" "), said(&o));
    o
}

fn layers(t: &Temp) -> PathBuf {
    let song = t.0.join("layers");
    copy(&repo().join("core/session/tests/fixtures/layers"), &song);
    song
}

// GAME-5: one line by its name: its value, its unit, its first call's place and how many read it;
// never a line for each call's number.
#[test]
fn m2_controls_lists_a_game_value_by_its_name() {
    let t = Temp::new("values-controls");
    let song = layers(&t);
    let out = said(&m2(&["controls", song.to_str().unwrap()]));
    let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("danger ")).collect();
    assert_eq!(lines.len(), 1, "{out}");
    let line = lines[0];
    for words in [" 0 number ", "tracks/drums.ts:8 `0`", "(2 uses)", "a game value"] {
        assert!(line.split_whitespace().collect::<Vec<_>>().join(" ").contains(words.trim()), "{words}: {line}");
    }
    assert!(!out.contains("tracks/drums.ts#1/1") && !out.contains("tracks/pad.ts#1/1"), "{out}");
}

// GAME-5: `m2 set` by its name writes the default of every call, and the bundle's controls.json
// carries it by its name, with its declaration's label, range, log and default, and its origin,
// which names it.
#[test]
fn m2_set_writes_every_call_and_export_carries_it_by_name() {
    let t = Temp::new("values-set");
    let song = layers(&t);
    let out = said(&m2(&["set", song.to_str().unwrap(), "danger", "0.5"]));
    assert!(out.contains("`0` → `0.5`"), "{out}");
    for file in ["tracks/drums.ts", "tracks/pad.ts"] {
        let text = std::fs::read_to_string(song.join(file)).unwrap();
        assert!(text.contains("value(\"danger\", 0.5, { range: [0, 1] })"), "{file}: {text}");
    }
    let web = t.0.join("layers-web");
    m2(&["export", song.to_str().unwrap(), "--web", web.to_str().unwrap()]);
    let controls: Value = serde_json::from_slice(&std::fs::read(web.join("controls.json")).unwrap()).unwrap();
    let danger: Vec<&Value> = controls["controls"].as_array().unwrap().iter().filter(|c| c["origin"]["value"] == "danger").collect();
    assert_eq!(danger.len(), 1, "{controls}");
    let c = danger[0];
    assert_eq!(
        (&c["id"], &c["label"], &c["unit"], &c["value"], &c["range"], &c["log"], &c["default"]),
        (&"danger".into(), &"danger".into(), &Value::Null, &0.5.into(), &serde_json::json!([0.0, 1.0]), &false.into(), &0.5.into())
    );
    let ir: Value = serde_json::from_slice(&std::fs::read(web.join("ir.json")).unwrap()).unwrap();
    assert_eq!(ir["values"], serde_json::json!([{"name": "danger", "default": 0.5, "range": [0.0, 1.0]}]));
}
