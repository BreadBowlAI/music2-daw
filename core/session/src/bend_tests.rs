//! Where a note's bend isn't heard (DIAG-7): `bend.unheard`, read from the graph and the lanes; and
//! which recording a Sampler plays for a bent note (RENDER-43).

use std::path::Path;

use crate::compile;
use crate::gate_tests::{Fixture, std_packages};
use m2_runtime::{PackageSet, Renderer};
use m2_script::Descriptor;
use m2_script::component::PortKind;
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
    tone(460.0, 4800)
}

/// A WAV file: `frames` of a tone of `hz`.
fn tone(hz: f64, frames: u32) -> Vec<u8> {
    let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut bytes = std::io::Cursor::new(vec![]);
    let mut w = hound::WavWriter::new(&mut bytes, spec).unwrap();
    for i in 0..frames {
        w.write_sample(((i as f64 * hz / 48_000.0 * std::f64::consts::TAU).sin() * 16_000.0) as i16).unwrap();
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

/// A song of `parts`, the song's own components, and one track, Hats, of `hats`, after a track Kick
/// that plays its own hits and gives them out under two names. The lanes hold a bent note each, but
/// `plain`, whose note has no bend.
fn hats(parts: &str, hats: &str) -> Fixture {
    let body = format!(
        r#"
{parts}
const kick = track("kick", {{ name: "Kick" }}, ({{ lane }}) => {{
  const hits = lane.notes("hits");
  return {{ out: synth.pluck(hits), hits, again: hits }};
}});
const hats = track("hats", {{ name: "Hats" }}, ({{ lane }}) => {{
  const [hits, cuts, plain] = [lane.notes("hits"), lane.notes("cuts"), lane.notes("plain")];
  return {hats};
}});
export default song(() => sum(kick.out, hats.out));
"#
    );
    let bent = clip(&note(0.0, "[[0, 0], [1, 2]]"));
    let lanes = ["kick/hits", "hats/hits", "hats/cuts"].map(|l| (format!("data/{l}.json"), bent.clone()));
    let f = song(&body, &lanes.each_ref().map(|(file, text)| (file.as_str(), text.clone())));
    f.write("data/hats/plain.json", clip(&note(0.0, "[]")));
    f
}

/// The song's own components that play notes and are cut by others' (PKG-18), as a drum is.
const KEYED: &str = r#"
const keyed = (id, label, body) => component({ id, label, inputs: { notes: port.notes(), cutBy: port.notes({ sidechain: true }) }, controls: {} }, body);
const click = (notes) => poly(notes, (n) => osc.saw(semis(60)));
const bends = keyed("bends", "Bends", (notes, cutBy) => sum(click(cutBy), click(notes), poly(notes, (n) => osc.saw(n.pitch))));
const flat = keyed("flat", "Flat", (notes, cutBy) => sum(click(notes), click(notes), click(cutBy)));
const wrap = keyed("wrap", "Wrap", (notes, cutBy) => drums.drum(notes, cutBy));
const lead = keyed("lead", "Lead", (notes, cutBy) => sum(click(cutBy), synth.pluck(notes)));
const pad = keyed("pad", "Pad", (notes, cutBy) => sum(click(cutBy), organ.vintage(notes)));
const beat = component({ id: "beat", label: "Beat", inputs: { notes: port.notes(), hits: port.notes(), cutBy: port.notes({ sidechain: true }) }, controls: {} },
  (notes, hits, cutBy) => sum(synth.pluck(notes), drums.drum(hits, cutBy)));
"#;

// DIAG-7: a lane given to one instrument both to play and to listen to is one it plays, whichever
// way it got there, so a bend that it can't play is said: once for each lane and instrument, in the
// lane's own file.
#[test]
fn a_lane_an_instrument_plays_and_listens_to_is_played() {
    let says = |lane: &str, what: &str| format!("{lane}: 1 note has a bend that {what} can't play. It sounds at its written pitch.");
    let (drum, organ) = (says("Hats", "Drum"), says("Hats", "Organ"));
    let hits = "data/hats/hits.json";
    let cases = [
        ("a drum cut by its own hits", "drums.drum(hits, hits)", vec![(hits, drum.clone())]),
        ("another track's, both", "drums.drum(kick.hits, kick.hits)", vec![("data/kick/hits.json", says("Kick", "Drum on Hats"))]),
        ("one lane by two names", "drums.drum(kick.hits, kick.again)", vec![("data/kick/hits.json", says("Kick", "Drum on Hats"))]),
        (
            "two drums cut by it, one not, and more",
            "sum(drums.drum(hits, hits), drums.drum(hits), drums.drum(hits, hits), organ.vintage(hits), synth.pluck(hits))",
            vec![(hits, drum.clone()), (hits, organ.clone())],
        ),
        ("two voices that play and one that cuts", "flat(hits, hits)", vec![(hits, says("Hats", "Flat"))]),
        ("a drum in the song's own component", "wrap(hits, hits)", vec![(hits, drum.clone())]),
        ("an organ in one that listens by itself", "pad(hits, hits)", vec![(hits, organ)]),
    ];
    let found = cases.each_ref().map(|(name, hats_code, _)| {
        let problems = compiled(&hats(KEYED, hats_code));
        let words = said(&problems);
        let files = problems.iter().filter(|d| d.code == "bend.unheard").map(|d| d.src.clone().unwrap());
        (*name, files.zip(words).collect::<Vec<_>>())
    });
    let want = cases.map(|(name, _, want)| (name, want.into_iter().map(|(file, words)| (file.to_string(), words)).collect::<Vec<_>>()));
    assert_eq!(found, want);
}

// DIAG-7: a lane that an instrument only listens to is still none it plays, and one it plays both
// ways says nothing where the bend is heard, or where no note is bent.
#[test]
fn a_lane_only_listened_to_or_heard_says_nothing() {
    let drum = |lane: &str| format!("{lane}: 1 note has a bend that Drum can't play. It sounds at its written pitch.");
    let cases = [
        ("a lane of its own to be cut by", "drums.drum(hits, cuts)", vec![drum("Hats")]),
        ("cut by a bent lane, playing a plain one", "drums.drum(plain, cuts)", vec![]),
        ("cut by another track's hits", "drums.drum(plain, kick.hits)", vec![]),
        ("a plain lane, both", "drums.drum(plain, plain)", vec![]),
        ("one voice of three plays the bend", "bends(hits, hits)", vec![]),
        ("a synth in one that listens by itself", "lead(hits, hits)", vec![]),
        ("a synth plays it, a drum beside it is cut by it", "beat(hits, plain, hits)", vec![]),
        ("the same, and the drum plays it", "beat(plain, hits, hits)", vec![drum("Hats")]),
    ];
    let found = cases.each_ref().map(|(name, hats_code, _)| (*name, said(&compiled(&hats(KEYED, hats_code)))));
    assert_eq!(found, cases.map(|(name, _, want)| (name, want)));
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

/// Each component of std and the packs that plays notes, called on the lane `n`: an instrument
/// alone, a note effect into a synth that plays bends. `DRUMS` is every sound of the Drum's menu.
const PLAYERS: [(&str, &str); 30] = [
    ("@m2/drums:drum", "sum(...DRUMS.map((drum) => drums.drum(n, { drum })))"),
    ("@m2/drums:drum-kit", "drums.kit(n)"),
    ("@m2/keys:clav", "clav.vintage(n)"),
    ("@m2/keys:clav-custom", "clav.custom(n)"),
    ("@m2/keys:epiano", "epiano.vintage(n)"),
    ("@m2/keys:epiano-custom", "epiano.custom(n)"),
    ("@m2/keys:epiano-reed", "epiano.reed(n)"),
    ("@m2/keys:organ", "organ.vintage(n)"),
    ("@m2/keys:organ-custom", "organ.custom(n)"),
    ("@m2/notes:arp", "synth.lead(arp(n))"),
    ("@m2/notes:chord", "synth.lead(chord(n))"),
    ("@m2/notes:echo", "synth.lead(echo(n))"),
    ("@m2/notes:lock-to-key", "synth.lead(lockToKey(n))"),
    ("@m2/synths:bass", "bass(n)"),
    ("@m2/synths:fm-bell", "fm.bell(n)"),
    ("@m2/synths:fm-custom", "fm.custom(n)"),
    ("@m2/synths:fm-keys", "fm.keys(n)"),
    ("@m2/synths:fm-metal", "fm.metal(n)"),
    ("@m2/synths:pad", "pad(n)"),
    ("@m2/synths:pluck", "pluck(n)"),
    ("@m2/synths:synth-bass", "synth.bass(n)"),
    ("@m2/synths:synth-custom", "synth.custom(n)"),
    ("@m2/synths:synth-lead", "synth.lead(n)"),
    ("@m2/synths:synth-pad", "synth.pad(n)"),
    ("@m2/synths:synth-pluck", "synth.pluck(n)"),
    ("@m2/synths:synth-strings", "synth.strings(n)"),
    ("@m2/synths:synth-sub", "synth.sub(n)"),
    ("@m2/synths:synth-supersaw", "synth.supersaw(n)"),
    ("@m2/wavetable:wavetable", "wavetable(n)"),
    ("std:sampler", "sampler(n, { sample: \"a.wav\" })"),
];

/// What `call` plays of the lane `notes`, a second and a half of it, and what is said of its bends.
fn played(packages: &mut PackageSet, call: &str, drums: &str, notes: &str) -> (Vec<[u32; 2]>, Vec<String>) {
    let f = Fixture::new();
    f.write("music2.toml", format!("{MANIFEST}\"@m2/wavetable\" = \"1\"\n"));
    f.write(
        "song.ts",
        format!(
            "import {{ song, track }} from \"@m2/core\";\nimport {{ sum }} from \"std/math\";\nimport {{ sampler }} from \"std/sampler\";\n\
             import {{ drums }} from \"@m2/drums\";\nimport {{ clav, epiano, organ }} from \"@m2/keys\";\n\
             import {{ arp, chord, echo, lockToKey }} from \"@m2/notes\";\nimport {{ bass, fm, pad, pluck, synth }} from \"@m2/synths\";\n\
             import {{ wavetable }} from \"@m2/wavetable\";\n\nconst DRUMS = {drums} as const;\n\
             const t = track(\"t\", ({{ lane }}) => {{\n  const n = lane.notes(\"notes\");\n  return {call};\n}});\nexport default song(() => t.out);\n"
        ),
    );
    f.write("data/t/notes.json", clip(notes));
    f.write("assets/a.wav", wav());
    let built = compile(&Project::open(&f.0).unwrap(), packages).unwrap_or_else(|d| panic!("{call}: {d:?}"));
    let sound = Renderer::new(&built.flat, &built.data, packages, 48_000).unwrap().render(1.5).unwrap();
    (sound.iter().map(|f| f.map(f32::to_bits)).collect(), said(&built.problems))
}

// DIAG-7: the notice is true. A bent note through every instrument of std and the packs, and through
// each note effect: a notice, by the name the app shows, exactly where the bend changes no bit of
// the sound. A new component that plays notes fails here until PLAYERS has it.
#[test]
fn a_notice_is_said_exactly_where_a_bend_changes_no_bit() {
    let mut packages = std_packages();
    let components = crate::catalog(&packages).components;
    let plays_notes = |d: &Descriptor| d.inputs.iter().any(|i| i.kind == PortKind::Notes && !i.sidechain);
    let all: Vec<&str> = components.iter().filter(|(_, d)| plays_notes(d)).map(|(id, _)| id.as_str()).collect();
    assert_eq!(all, PLAYERS.map(|(id, _)| id), "every component that plays notes is here");
    let menu = components["@m2/drums:drum"].controls.iter().find(|c| c.name == "drum").unwrap().options().unwrap();
    let menu = format!("{:?}", menu.names());
    // The kit plays each drum on its own key (KIT-2); all else plays middle C.
    let keys = |id: &str| if id == "@m2/drums:drum-kit" { (36..=75).collect() } else { vec![60] };
    let notes = |id: &str, bend: &str| -> String {
        let of = |(i, key): (usize, u32)| format!(r#"{{"pitch": {key}, "start": {}, "length": 1, "bend": {bend}}}"#, i as f64 * 0.05);
        keys(id).into_iter().enumerate().map(of).collect::<Vec<_>>().join(", ")
    };
    for (id, call) in PLAYERS {
        let (straight, none) = played(&mut packages, call, &menu, &notes(id, "[]"));
        assert!(straight.iter().any(|f| f.map(f32::from_bits).iter().any(|x| x.abs() > 0.01)), "{id} sounds");
        assert_eq!(none, [] as [&str; 0], "{id}: with no bend, nothing is said");
        let (bent, says) = played(&mut packages, call, &menu, &notes(id, "[[0, -0.6], [0.5, 2]]"));
        let d = &components[id];
        let does = if d.output.as_ref().is_some_and(|o| o.kind == PortKind::Notes) { "pass on" } else { "play" };
        let heard = bent != straight;
        assert_eq!(says.len(), usize::from(!heard), "{id}: the bend changes the sound: {heard}; said: {says:?}");
        assert!(says.iter().all(|w| w.contains(&format!("a bend that {} can't {does}.", d.label))), "{id}: {says:?}");
    }
}

// RENDER-43, PKG-16 rule 1: a Sampler with a recording for each octave, C2 to C6, plays a bent note
// with its written pitch's recording, at the bent speed: also where the note starts bent into the
// next octave's keys, or a whole octave down, or on a quarter tone. With regions that take turns, the
// turn too. Each recording is a tone of its own, so the tone heard says which it is and how fast.
#[test]
fn a_bent_note_plays_its_own_octaves_recording_at_the_bent_speed() {
    let octaves = [(36, [300.0, 370.0]), (48, [430.0, 530.0]), (60, [650.0, 790.0]), (72, [970.0, 1190.0]), (84, [1450.0, 1770.0])];
    // The ends of the octaves' keys, and quarter tones by them.
    let keys = [48.0, 59.0, 59.5, 60.0, 60.5, 71.0];
    // Each bend, and how far up it is over the note's last half.
    let bends = [
        ("[]", 0.0),
        ("[[0, -12]]", -12.0),
        ("[[0, -0.6]]", -0.6),
        ("[[0, 0.6]]", 0.6),
        ("[[0, 0.5]]", 0.5),
        ("[[0, -12], [0.5, 0]]", 0.0),
    ];
    let bent: Vec<_> = keys.iter().flat_map(|k| bends.map(|(bend, up)| (*k, bend, up))).collect();
    let zones = octaves.map(|(root, _)| format!("{root}: \"{root}-0.wav\"")).join(", ");
    let region = |root: i32, turn: usize| {
        format!("{{ file: \"{root}-{turn}.wav\", root: {root}, keys: [{root}, {}], round_robin: [{}, 2] }}", root + 11, turn + 1)
    };
    let regions = octaves.map(|(root, _)| format!("{}, {}", region(root, 0), region(root, 1))).join(", ");
    for (how, turns) in [(format!("zones: {{ {zones} }}"), 1), (format!("regions: [{regions}]"), 2)] {
        // A beat each, half a second.
        let note = |(i, (key, bend, _)): (usize, &(f64, &str, f64))| {
            format!(r#"{{"pitch": {key}, "start": {i}, "length": 0.95, "velocity": 1, "bend": {bend}}}"#)
        };
        let notes = bent.iter().enumerate().map(note).collect::<Vec<_>>().join(", ");
        let clips = format!(r#"{{"clips": [{{"id": "a", "start": 0, "length": {}, "notes": [{notes}]}}]}}"#, bent.len());
        let body = format!(
            "const t = track(\"t\", ({{ lane }}) => sampler(lane.notes(\"notes\"), {{ {how}, mode: \"gate\" }}));\nexport default song(() => t.out);\n"
        );
        let f = song(&body, &[("data/t/notes.json", clips)]);
        for (root, tones) in octaves {
            for (turn, hz) in tones.into_iter().enumerate() {
                f.write(&format!("assets/{root}-{turn}.wav"), tone(hz, 60_000));
            }
        }
        let mut packages = std_packages();
        let built = compile(&Project::open(&f.0).unwrap(), &mut packages).unwrap_or_else(|d| panic!("{how}: {d:?}"));
        assert_eq!(said(&built.problems), [] as [&str; 0]);
        let sound = Renderer::new(&built.flat, &built.data, &packages, 48_000).unwrap().render(bent.len() as f64 / 2.0).unwrap();
        for (i, (key, bend, up)) in bent.iter().enumerate() {
            let heard = hz_of(&sound[i * 24_000 + 13_000..i * 24_000 + 22_000]);
            // A quarter tone is the key above's, as with no bend (PKG-16, rule 1).
            let (root, tones) = octaves.iter().rev().find(|(root, _)| f64::from(*root) <= key.round()).unwrap();
            let want = tones[i % turns] * f64::exp2((key + up - f64::from(*root)) / 12.0);
            let cents = 1200.0 * f64::log2(heard / want);
            assert!(cents.abs() < 1.0, "{}: note {key} bent {bend}: {heard:.2} Hz, not {want:.2}", how.split(':').next().unwrap());
        }
    }
}

/// How many times a second the tone `sound` goes round, from its first rise through 0 to its last.
fn hz_of(sound: &[[f32; 2]]) -> f64 {
    let rise = |(i, w): (usize, &[[f32; 2]])| {
        let (a, b) = (w[0][0], w[1][0]);
        (a < 0.0 && b >= 0.0).then(|| i as f64 + f64::from(-a / (b - a)))
    };
    let rises: Vec<f64> = sound.windows(2).enumerate().filter_map(rise).collect();
    (rises.len() - 1) as f64 * 48_000.0 / (rises[rises.len() - 1] - rises[0])
}
