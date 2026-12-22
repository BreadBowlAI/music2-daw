//! Where a note's bend isn't heard (DIAG-7): `bend.unheard`, read from the graph and the lanes.

use std::path::Path;

use crate::compile;
use crate::gate_tests::{Fixture, std_packages};
use m2_song::{Diagnostic, Project, Severity};

/// A manifest that asks for every pack these songs play.
const MANIFEST: &str = "[project]\nname = \"bends\"\nformat = 1\nsample_rate = 48000\n\n[dependencies]\n\"@m2/core\" = \"2\"\nstd = \"0.10\"\n\
    \"@m2/drums\" = \"2\"\n\"@m2/keys\" = \"1\"\n\"@m2/notes\" = \"0.1\"\n\"@m2/synths\" = \"2\"\n";

/// What the songs import.
const IMPORTS: &str = "import { component, kernel, plugin, poly, port, semis, song, track } from \"@m2/core\";\nimport { osc } from \"std/dsp\";\n\
    import { sum } from \"std/math\";\nimport { sampler } from \"std/sampler\";\nimport { drums } from \"@m2/drums\";\n\
    import { organ } from \"@m2/keys\";\nimport { arp, chord } from \"@m2/notes\";\nimport { synth } from \"@m2/synths\";\n";

/// A lane file of one clip of 4 beats with `notes`.
fn clip(notes: &str) -> String {
    format!(r#"{{"clips": [{{"id": "a", "start": 0, "length": 4, "notes": [{notes}]}}]}}"#)
}

/// A note at beat `start`, a beat long, with `bend`.
fn note(start: f64, bend: &str) -> String {
    format!(r#"{{"pitch": 60, "start": {start}, "length": 1, "bend": {bend}}}"#)
}

/// A WAV file: a tenth of a second of a tone.
fn wav() -> Vec<u8> {
    let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut bytes = std::io::Cursor::new(vec![]);
    let mut w = hound::WavWriter::new(&mut bytes, spec).unwrap();
    for i in 0..4800 {
        w.write_sample(((i as f64 * 0.06).sin() * 16_000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    bytes.into_inner()
}

/// A song of `body` after [`IMPORTS`], with the data files `lanes`.
fn song(body: &str, lanes: &[(&str, String)]) -> Fixture {
    let f = Fixture::new();
    f.write("music2.toml", MANIFEST);
    f.write("song.ts", format!("{IMPORTS}{body}"));
    for (file, text) in lanes {
        f.write(file, text);
    }
    f
}

/// What `f` compiles to, as `m2 check` compiles it.
fn compiled(f: &Fixture) -> Vec<Diagnostic> {
    compile(&Project::open(&f.0).unwrap(), &mut std_packages()).unwrap_or_else(|d| panic!("{d:?}")).problems
}

/// The words of the `bend.unheard` problems among `problems`, each a Warning in its lane's own file.
fn said(problems: &[Diagnostic]) -> Vec<String> {
    let found = problems.iter().filter(|d| d.code == "bend.unheard");
    found
        .map(|d| {
            let (module, src) = (d.module.as_deref().unwrap(), d.src.as_deref().unwrap());
            assert_eq!(d.severity, Severity::Warning);
            assert!(src.starts_with(&format!("data/{module}/")), "{module}: {src}");
            d.message.clone()
        })
        .collect()
}

// DIAG-7: one notice for each lane and each thing that plays it and can't play a bend, by the name
// the app shows, with how many notes; none for what can. The song builds.
#[test]
fn a_bend_that_isnt_heard_is_said_once_for_each_thing_that_cant_play_it() {
    let body = r#"
const keys = track("keys", { name: "Keys" }, ({ lane }) => organ.vintage(lane.notes("notes")));
const lead = track("lead", { name: "Lead" }, ({ lane }) => synth.pluck(lane.notes("notes")));
const kick = track("kick", { name: "Kick" }, ({ lane }) => drums.drum(lane.notes("hits")));
const both = track("both", { name: "Both" }, ({ lane }) => {
  const notes = lane.notes("notes");
  return sum(organ.vintage(notes), synth.pluck(notes), drums.drum(notes));
});
const chords = track("chords", { name: "Stack" }, ({ lane }) => synth.pluck(arp(chord(lane.notes("notes")))));
const deaf = track("deaf", { name: "Deaf" }, ({ lane }) => poly(lane.notes("notes"), (n) => osc.saw(semis(60))));
const own = track("own", { name: "Own" }, ({ lane }) => poly(lane.notes("notes"), (n) => osc.saw(n.pitch)));
export default song(() => sum(keys.out, lead.out, kick.out, both.out, chords.out, deaf.out, own.out));
"#;
    let bent =
        clip(&[note(0.0, "[[0, 0], [1, 2]]"), note(1.0, "[[0, -1]]"), note(2.0, "[]"), note(3.0, "[[0.5, 0], [0.5, 1]]")].join(", "));
    let one = clip(&note(0.0, "[[0, 0], [1, 2]]"));
    let f = song(
        body,
        &[
            ("data/keys/notes.json", bent.clone()),
            ("data/lead/notes.json", bent.clone()),
            ("data/kick/hits.json", one.clone()),
            ("data/both/notes.json", bent.clone()),
            ("data/chords/notes.json", bent.clone()),
            ("data/deaf/notes.json", one),
            ("data/own/notes.json", bent),
        ],
    );
    assert_eq!(
        said(&compiled(&f)),
        [
            "Keys: 3 notes have a bend that Organ can't play. They sound at their written pitch.",
            "Kick: 1 note has a bend that Drum can't play. It sounds at its written pitch.",
            "Both: 3 notes have a bend that Organ can't play. They sound at their written pitch.",
            "Both: 3 notes have a bend that Drum can't play. They sound at their written pitch.",
            "Stack: 3 notes have a bend that Chord can't pass on. They play without it.",
            "Deaf: 1 note has a bend that the voice in its code can't play. It sounds at its written pitch.",
        ]
    );
}

// DIAG-7: what the note plays is what counts: a bend that only moves past the note's end or its
// clip's, a step exactly at the end, a level part at 0, a note its clip hides and a version that
// waits aren't heard, so they say nothing.
#[test]
fn only_a_bend_inside_what_the_note_plays_counts() {
    let body = "const keys = track(\"keys\", ({ lane }) => organ.vintage(lane.notes(\"notes\")));\nexport default song(() => keys.out);\n";
    let says = |notes: &str| said(&compiled(&song(body, &[("data/keys/notes.json", clip(notes))])));
    let counts = |n: usize| match n {
        0 => vec![],
        1 => vec!["keys: 1 note has a bend that Organ can't play. It sounds at its written pitch.".to_string()],
        n => vec![format!("keys: {n} notes have a bend that Organ can't play. They sound at their written pitch.")],
    };
    // Past the end, a step at the end, and 0 up to a step at the end.
    for bend in ["[[1, 0], [2, 5]]", "[[0, 0], [1, 0], [1, 5]]", "[[1.5, 0], [2, 5]]"] {
        assert_eq!(says(&note(0.0, bend)), counts(0), "{bend}");
    }
    // On its way at the end, level from its first point back to its start, and back at 0 by its end.
    for bend in ["[[0.9, 0], [1.1, 5]]", "[[3, 1]]", "[[0, 0], [0.5, 1], [1, 0]]", "[[0, 1], [1, 0]]", "[[-1, 0], [0, 3]]"] {
        assert_eq!(says(&note(0.0, bend)), counts(1), "{bend}");
    }
    // Its clip's end cuts it before it moves; its clip's start cuts all that moved.
    assert_eq!(says(&note(3.5, "[[0.5, 0], [1, 5]]")), counts(0));
    assert_eq!(says(&note(3.5, "[[0.4, 0], [1, 5]]")), counts(1));
    assert_eq!(says(&note(-0.5, "[[0, 5], [0.5, 0]]")), counts(0));
    assert_eq!(says(&note(-0.5, "[[0, 5], [0.6, 0]]")), counts(1));
    // Hidden whole.
    assert_eq!(says(&note(5.0, "[[0, 5]]")), counts(0));
    // The version that plays, never one that waits (VER-1).
    let waits = r#"{"clips": [{"id": "a", "start": 0, "length": 4, "notes": [{"pitch": 60, "start": 0, "length": 1}],
        "versions": [{"name": "A"}, {"name": "B", "notes": [{"pitch": 60, "start": 0, "length": 1, "bend": [[0, 5]]}]}]}]}"#;
    assert_eq!(said(&compiled(&song(body, &[("data/keys/notes.json", waits.into())]))), counts(0));
}

// DIAG-7: an instrument is one thing. A Sampler with regions counts its turns in a voice that never
// bends, and plays the bend in another. A lane an instrument only listens to (`cutBy`, PKG-18) isn't
// one it plays, here on another track.
#[test]
fn an_instrument_is_one_thing_and_a_lane_it_listens_to_isnt_played() {
    let body = r#"
const bank = track("bank", ({ lane }) => sampler(lane.notes("notes"), { regions: [
  { file: "a.wav", root: 60, round_robin: [1, 2], group: 1, off_by: 1 },
  { file: "a.wav", root: 60, round_robin: [2, 2], group: 1, off_by: 1 },
] }));
const kick = track("kick", { name: "Kick" }, ({ lane }) => {
  const hits = lane.notes("hits");
  return { out: synth.pluck(hits), hits };
});
const hats = track("hats", ({ lane }) => drums.drum(lane.notes("hits"), kick.hits));
const layer = track("layer", { name: "Layer" }, () => organ.vintage(kick.hits));
export default song(() => sum(bank.out, kick.out, hats.out, layer.out));
"#;
    let bent = clip(&note(0.0, "[[0, 0], [1, 2]]"));
    let f = song(body, &[("data/bank/notes.json", bent.clone()), ("data/kick/hits.json", bent)]);
    f.write("assets/a.wav", wav());
    assert_eq!(said(&compiled(&f)), ["Kick: 1 note has a bend that Organ on Layer can't play. It sounds at its written pitch."]);
}

// DIAG-7: what a track's own code makes in voices is one thing too, here a tone and a noise that
// doesn't follow it. A song's own component that calls a pack's is named by the pack's, and two of
// one kind on a track are said once.
#[test]
fn a_tracks_own_code_is_one_thing_and_its_parts_are_named_once() {
    let body = r#"
const layers = component({ id: "layers", label: "Layers", inputs: { notes: port.notes() }, controls: {} }, (notes) =>
  sum(organ.vintage(notes), organ.vintage(notes, { click: 0 })));
const own = track("own", { name: "Own" }, ({ lane }) => {
  const notes = lane.notes("notes");
  return sum(poly(notes, (n) => osc.saw(n.pitch)), poly(notes, (n) => osc.saw(semis(60))));
});
const pair = track("pair", { name: "Pair" }, ({ lane }) => layers(lane.notes("notes")));
export default song(() => sum(own.out, pair.out));
"#;
    let bent = clip(&note(0.0, "[[0, 0], [1, 2]]"));
    let f = song(body, &[("data/own/notes.json", bent.clone()), ("data/pair/notes.json", bent)]);
    assert_eq!(said(&compiled(&f)), ["Pair: 1 note has a bend that Organ can't play. It sounds at its written pitch."]);
}

// DIAG-7, ABI-16: a pack's kernel that takes notes itself plays a bend when its manifest says so.
#[test]
fn what_a_kernel_says_of_itself_is_what_counts() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let keys = |says: &str| -> Vec<String> {
        let f = Fixture::new();
        let pack = f.0.join("pack");
        let text = std::fs::read_to_string(repo.join("packs/@m2/keys/m2pkg.toml")).unwrap();
        let text = text.replacen("name = \"@m2/keys\"", "name = \"@test/keys\"", 1).replacen(
            "outputs = [\"out: audio<1>\", \"wheel: control<unit01>\"]\n",
            &format!("outputs = [\"out: audio<1>\", \"wheel: control<unit01>\"]\n{says}"),
            1,
        );
        f.write("pack/m2pkg.toml", text);
        f.write("pack/src/index.ts", "export {};\n");
        std::fs::create_dir_all(pack.join("kernels")).unwrap();
        std::fs::copy(repo.join("packs/@m2/keys/kernels/keys.wasm"), pack.join("kernels/keys.wasm")).unwrap();
        f.write("song/music2.toml", format!("{MANIFEST}\"@test/keys\" = {{ path = \"../pack\" }}\n"));
        f.write(
            "song/song.ts",
            format!(
                "{IMPORTS}const keys = track(\"keys\", ({{ lane }}) => kernel(\"@test/keys:organ\", {{ notes: lane.notes(\"notes\") }}));\n\
                 export default song(() => keys.out);\n"
            ),
        );
        f.write("song/data/keys/notes.json", clip(&note(0.0, "[[0, 1]]")));
        said(&compile(&Project::open(&f.0.join("song")).unwrap(), &mut std_packages()).unwrap_or_else(|d| panic!("{d:?}")).problems)
    };
    let words = "keys: 1 note has a bend that @test/keys:organ can't play. It sounds at its written pitch.";
    assert_eq!(keys(""), [words]);
    assert_eq!(keys("bends = false\n"), [words]);
    assert_eq!(keys("bends = true\n"), [] as [&str; 0]);
}

// DIAG-7: a plugin isn't given a bend yet (RENDER-44), so it says so by its own name. One that isn't
// installed plays nothing, and `plugin.missing` says that alone.
#[test]
fn a_plugin_is_named_and_a_missing_one_isnt() {
    m2_plugins::test_main_thread();
    m2_plugins::probe::install();
    let body = |id: &str| {
        format!(
            "const lead = track(\"lead\", {{ name: \"Lead\" }}, ({{ lane }}) => plugin(\"{id}\", {{ key: \"p\", notes: lane.notes(\"notes\") }}));\n\
             export default song(() => lead.out);\n"
        )
    };
    let bent = clip(&note(0.0, "[[0, 0], [1, 2]]"));
    let says = |id: &str| said(&compiled(&song(&body(id), &[("data/lead/notes.json", bent.clone())])));
    assert_eq!(says("clap:m2.probe"), ["Lead: 1 note has a bend that m2 probe can't play. It sounds at its written pitch."]);
    assert_eq!(says("clap:org.example.not-installed"), [] as [&str; 0]);
}

// DIAG-7: the notice follows the notes: drawn or erased in the open song, with no code built again.
#[test]
fn a_drawn_bend_is_said_and_an_erased_one_no_longer() {
    let body = "const keys = track(\"keys\", { name: \"Keys\" }, ({ lane }) => organ.vintage(lane.notes(\"notes\")));\nexport default song(() => keys.out);\n";
    let f = song(body, &[("data/keys/notes.json", clip(&note(0.0, "[]")))]);
    let mut s = f.open();
    assert_eq!(said(s.problems()), [] as [&str; 0]);
    let code = s.accepted().code_rev;
    f.write("data/keys/notes.json", clip(&note(0.0, "[[0, 1]]")));
    assert!(s.refresh());
    assert_eq!(said(s.problems()), ["Keys: 1 note has a bend that Organ can't play. It sounds at its written pitch."]);
    assert_eq!(s.accepted().code_rev, code, "the same build");
    f.write("data/keys/notes.json", clip(&note(0.0, "[]")));
    assert!(s.refresh());
    assert_eq!(said(s.problems()), [] as [&str; 0]);
}
