//! Game values (GAME-1 to GAME-3): `value(name, default, options)` in `@m2/core`, a named number a
//! game sets while the song plays, which the whole song reads. Each call makes a constant at its
//! module's top whose origin names the value; the IR's `values` declares each once.

use std::time::Duration;

use m2_ir::{GameValue, Node, Op, Unit};

use super::*;

fn build_of(files: &[(&str, &str)]) -> Result<Ir, Vec<Diagnostic>> {
    let code: BTreeMap<String, String> = files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect();
    let mut o = Options::new(code, "song.ts");
    o.packages.push(("std".into(), Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std")));
    o.dependencies.push("std".into());
    o.time_limit = Duration::from_secs(2);
    build(&o)
}

/// A song that mixes the tracks `drums` and `pad`, each from its own file.
const SONG: &str = "import { song } from \"@m2/core\";\nimport { mixer } from \"std/mix\";\nimport drums from \"./tracks/drums\";\n\
                    import pad from \"./tracks/pad\";\nexport default song(() => mixer({ drums: drums.out, pad: pad.out }));\n";

/// `tracks/<key>.ts`: a track that plays a sine at a level `body` gives (it may read `danger`).
fn track(key: &str, body: &str) -> String {
    format!(
        "import {{ track, value, hz, khz, db, poly }} from \"@m2/core\";\nimport {{ osc, vca }} from \"std/dsp\";\n\
         import {{ scale }} from \"std/math\";\n\nexport default track(\"{key}\", ({{ lane }}) => {{\n{body}\n}});\n"
    )
}

/// The song with `drums` and `pad` as given.
fn song(drums: &str, pad: &str) -> Result<Ir, Vec<Diagnostic>> {
    build_of(&[("song.ts", SONG), ("tracks/drums.ts", &track("drums", drums)), ("tracks/pad.ts", &track("pad", pad))])
}

const PLAIN: &str = "return osc.sine(220);";

/// A constant that names a game value: the value's name, the constant and its unit, its origin's
/// argument path, and whether it is at the module's top.
type Named = (String, f64, Option<Unit>, Vec<String>, bool);

/// Every constant of `m` (voices included) whose origin names a game value.
fn constants(m: &m2_ir::Module) -> Vec<Named> {
    fn walk(ns: &[Node], top: bool, out: &mut Vec<Named>) {
        for n in ns {
            if let (Op::Const { value, unit }, Some(o)) = (&n.op, &n.origin)
                && let Some(name) = &o.value
            {
                out.push((name.clone(), *value, *unit, o.arg.clone(), top));
            }
            if let Op::Poly { body, .. } = &n.op {
                walk(&body.nodes, false, out);
            }
        }
    }
    let mut out = vec![];
    walk(&m.nodes, true, &mut out);
    out
}

fn module<'a>(ir: &'a Ir, key: &str) -> &'a m2_ir::Module {
    ir.modules.iter().find(|m| m.key == key).unwrap_or_else(|| panic!("no module {key}"))
}

// GAME-1, GAME-3: each call makes one constant at its module's top, named by the value; the IR
// declares the value once, with its default in base units, its unit, range and log.
#[test]
fn each_call_is_a_constant_and_the_ir_declares_the_value_once() {
    let ir = song(
        "const danger = value(\"danger\", 0, { range: [0, 1] });\nreturn vca(osc.sine(110), scale(danger, danger));",
        "const danger = value(\"danger\", 0, { range: [0, 1] });\nconst cutoff = value(\"cutoff\", khz(0.8), { range: [200, 4000], log: true });\n\
         const level = value(\"level\", -6, { unit: \"db\" });\nreturn vca(osc.sine(220), danger);",
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let decl = |name: &str, default: f64, unit: Option<Unit>, range: Option<[f64; 2]>, log: bool| GameValue {
        name: name.into(),
        default,
        unit,
        range,
        log,
    };
    assert_eq!(
        ir.values,
        [
            decl("cutoff", 800.0, Some(Unit::Hz), Some([200.0, 4000.0]), true),
            decl("danger", 0.0, None, Some([0.0, 1.0]), false),
            decl("level", -6.0, Some(Unit::Db), None, false),
        ],
        "each once, sorted by name"
    );
    // A plain number's constant is written at the call's second argument; a quantity's at its own
    // call's first, times its scale.
    let one = |name: &str, value: f64, unit: Option<Unit>, arg: &[&str]| {
        (name.to_string(), value, unit, arg.iter().map(|a| a.to_string()).collect(), true)
    };
    assert_eq!(constants(module(&ir, "drums")), [one("danger", 0.0, None, &["1"])]);
    assert_eq!(
        constants(module(&ir, "pad")),
        [one("danger", 0.0, None, &["1"]), one("cutoff", 800.0, Some(Unit::Hz), &["0"]), one("level", -6.0, Some(Unit::Db), &["1"])]
    );
    let pad = module(&ir, "pad");
    let cutoff = pad.nodes.iter().find_map(|n| n.origin.as_ref().filter(|o| o.value.as_deref() == Some("cutoff"))).unwrap();
    assert_eq!(cutoff.scale, Some(1000.0), "khz(0.8)");
    assert!(module(&ir, "song").nodes.iter().all(|n| n.origin.as_ref().is_none_or(|o| o.value.is_none())), "the song reads none");

    // Read in a voice, it is still made at the module's top, and the voice reads it from there.
    let ir = song("return poly(lane.notes(\"hits\"), (n) => vca(osc.sine(n.pitch), value(\"danger\", 0)));", PLAIN)
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(constants(module(&ir, "drums")), [one("danger", 0.0, None, &["1"])]);

    // A song without game values keeps its IR's bytes: no `values`, no origin's `value`.
    let ir = song(PLAIN, PLAIN).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(ir.values.is_empty());
    let json = serde_json::to_string(&ir).unwrap();
    assert!(!json.contains("\"values\"") && !json.contains("\"value\":\""), "{json}");
}

// GAME-1: what a call gives is checked as it runs, and refused in words, the fix first.
#[test]
fn a_call_is_refused_in_words() {
    for (body, code, words) in [
        ("value(\"Danger\", 0)", "key.invalid", "the game value's name \"Danger\" is not a valid key"),
        ("value(\"Danger\", 0)", "key.invalid", "Write \"danger\" instead"),
        ("value(\"danger\")", "code.build", "Give value(\"danger\") its default, as value(\"danger\", 0)"),
        ("value(\"danger\", \"0\")", "code.build", "its default is a number, as 0, or a quantity, as hz(800); not \"0\""),
        ("value(\"danger\", Number.NaN)", "code.build", "its default is a number, as 0, or a quantity, as hz(800); not NaN"),
        ("value(\"danger\", 0, { rnage: [0, 1] })", "code.build", "unknown option \"rnage\" (options: unit, range, log)"),
        ("value(\"danger\", 0, { unit: \"volts\" })", "code.build", "no unit \"volts\" (units: hz, db,"),
        ("value(\"cutoff\", hz(800), { unit: \"db\" })", "code.build", "its default hz(800) is in hz, and unit says db: give it one unit"),
        ("value(\"danger\", 0, { range: [1, 0] })", "code.build", "a range is [lo, hi], two numbers with lo below hi, not [1, 0]"),
        ("value(\"danger\", 0, { range: 1 })", "code.build", "a range is [lo, hi], two numbers with lo below hi, not 1"),
        ("value(\"cutoff\", 800, { log: true })", "code.build", "log needs a range above 0, as range: [20, 20000]"),
        ("value(\"cutoff\", 800, { range: [0, 1], log: true })", "code.build", "log needs a range above 0"),
        ("value(\"danger\", 0, { log: \"yes\" })", "code.build", "log is true or false, not \"yes\""),
    ] {
        let e = song(&format!("{body};\nreturn osc.sine(110);"), PLAIN).expect_err(body);
        assert_eq!((e[0].code, e.len()), (code, 1), "{body}: {}", e[0]);
        assert!(e[0].message.contains(words), "{body}: {}", e[0]);
    }
}

// GAME-2: one name is one value. Called again the same way, in one file or another, it is the same;
// with another default, unit, range or log it is `value.conflict`, at that call, the fix first.
#[test]
fn one_name_says_one_thing_everywhere() {
    let same = "const d = value(\"danger\", 0, { range: [0, 1] });\nreturn vca(osc.sine(110), d);";
    let twice =
        "value(\"danger\", 0, { range: [0, 1] });\nconst d = value(\"danger\", 0, { range: [0, 1] });\nreturn vca(osc.sine(220), d);";
    let ir = song(same, twice).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(ir.values.len(), 1);
    assert_eq!(constants(module(&ir, "pad")).len(), 2, "each call its constant");

    for (pad, words) in [
        (
            "value(\"danger\", 0.5, { range: [0, 1] });",
            "Write the same default, unit and range in both, or give this one another name: the game value \"danger\" is 0, from 0 to 1, at tracks/drums.ts:",
        ),
        ("value(\"danger\", 0.5, { range: [0, 1] });", "and 0.5, from 0 to 1, at tracks/pad.ts:"),
        ("value(\"danger\", 0);", "and 0 at tracks/pad.ts:"),
        ("value(\"danger\", 0, { range: [0, 2] });", "and 0, from 0 to 2, at"),
        ("value(\"danger\", 0, { range: [0, 1], unit: \"unit01\" });", "and 0 unit01, from 0 to 1, at"),
        ("value(\"danger\", 0, { range: [0.001, 1], log: true });", "and 0, from 0.001 to 1 on a log scale, at"),
    ] {
        let e = song(same, &format!("{pad}\nreturn osc.sine(220);")).expect_err(pad);
        assert_eq!((e[0].code, e.len()), ("value.conflict", 1), "{pad}: {}", e[0]);
        assert!(e[0].message.contains(words), "{pad}: {}", e[0]);
    }
}

// PACK-22: game values are an addition, so a minor.
#[test]
fn game_values_are_core_2_6() {
    assert_eq!(SDK_VERSION, "2.7.0", "value(), game values, in 2.6.0; a note's bend in 2.7.0");
}
