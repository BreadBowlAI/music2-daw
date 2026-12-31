//! `m2 export <song> --web <folder>` (WEB-1 to WEB-6): the web bundle a page plays a song from,
//! the refusals at export, and the samples' credits. Each in a scratch folder, with a HOME of its
//! own (PLAT-7).

mod app;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use app::{Temp, copy, said};
use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `m2 args…` with the tests' home, which holds the packs this tree bundles.
fn m2(args: &[&str]) -> Output {
    app::m2_in(&m2_song::pack::test_home(), args, &[])
}

/// `m2 export <song> --web <out>`, which must succeed: what it said.
fn export(song: &Path, out: &Path) -> String {
    let o = m2(&["export", song.to_str().unwrap(), "--web", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", said(&o));
    said(&o)
}

/// `m2 export`, which must be refused with exit 1: what it said.
fn refused(o: Output) -> String {
    assert_eq!(o.status.code(), Some(1), "{}", said(&o));
    said(&o)
}

/// Every setting of the cards in `v` (`m2 graph --json`), by id: its slot and label.
fn cards(v: &Value, out: &mut BTreeMap<String, (String, String)>) {
    match v {
        Value::Object(o) => {
            for s in o.get("settings").and_then(Value::as_array).into_iter().flatten() {
                let text = |k: &str| s[k].as_str().unwrap_or_default().to_string();
                out.insert(text("id"), (text("slot"), text("label")));
            }
            o.values().for_each(|v| cards(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| cards(v, out)),
        _ => {}
    }
}

/// Every file under `dir`, by its path there, `/`-separated, with its bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                let path = e.path();
                let rel: Vec<String> =
                    path.strip_prefix(dir).unwrap().components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                out.insert(rel.join("/"), std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

/// The version of the pack in `packs/<name>` (or std) this tree bundles.
fn version(dir: &str) -> String {
    let toml = std::fs::read_to_string(repo().join(dir).join("m2pkg.toml")).unwrap();
    let line = toml.lines().find_map(|l| l.strip_prefix("version = \"")).unwrap();
    line.trim_end_matches('"').to_string()
}

/// A copy of the starter template, as `m2 new` makes it, at `dir`.
fn starter(dir: &Path) {
    let o = m2(&["new", dir.to_str().unwrap()]);
    assert!(o.status.success(), "{}", said(&o));
}

// WEB-1, WEB-2, WEB-3: the starter's bundle is the folder the note shows: the IR, the controls, the
// song's manifest, lock and data files as they are, and std's, the drums' and the effects' kernels
// (not the synths', whose sounds are std's kernels), with each package's listing; no code. The
// manifest names every other file with its size and hash, each right, and its own hash is printed.
#[test]
fn the_starters_bundle_is_its_layout_with_each_hash_right() {
    let t = Temp::new("export-starter");
    let song = t.0.join("starter");
    starter(&song);
    let out = t.0.join("starter-web");
    let printed = export(&song, &out);

    let got = files(&out);
    let (std, drums, effects) = (version("std"), version("packs/@m2/drums"), version("packs/@m2/effects"));
    let mut want: Vec<String> = [
        "m2web.json",
        "ir.json",
        "controls.json",
        "music2.toml",
        "music2.lock",
        "data/arrangement.json",
        "data/bass/notes.json",
        "data/chords/notes.json",
        "data/hook/notes.json",
        "data/clap/hits.json",
        "data/hats/hits.json",
        "data/kick/hits.json",
    ]
    .map(String::from)
    .into();
    for (at, wasm) in
        [(format!("std/{std}"), "std"), (format!("@m2/drums/{drums}"), "drums"), (format!("@m2/effects/{effects}"), "effects")]
    {
        want.extend([format!("packs/{at}/m2pkg.toml"), format!("packs/{at}/m2pack.json"), format!("packs/{at}/kernels/{wasm}.wasm")]);
    }
    want.sort();
    assert_eq!(got.keys().cloned().collect::<Vec<_>>(), want);

    // As they are: the song's files, and the packages' as music2 ships them.
    for f in ["music2.toml", "music2.lock", "data/arrangement.json", "data/bass/notes.json", "data/kick/hits.json"] {
        assert!(got[f] == std::fs::read(song.join(f)).unwrap(), "{f} isn't the song's");
    }
    assert!(got[&format!("packs/std/{std}/kernels/std.wasm")] == std::fs::read(repo().join("std/kernels/std.wasm")).unwrap());
    assert!(got[&format!("packs/std/{std}/m2pkg.toml")] == std::fs::read(repo().join("std/m2pkg.toml")).unwrap());
    assert!(
        got[&format!("packs/@m2/drums/{drums}/kernels/drums.wasm")]
            == std::fs::read(repo().join("packs/@m2/drums/kernels/drums.wasm")).unwrap()
    );
    // std's listing is the one its record holds (PACK-17a); a pack's, the one its lock names.
    let std_listing = &got[&format!("packs/std/{std}/m2pack.json")];
    let std_listing = m2_song::Sha::of(std_listing);
    let v = m2_song::Version::parse(&std).unwrap();
    assert!(m2_song::pack::own(&m2_song::pack::PackName::new("std").unwrap(), &v, &std_listing));
    let lock = String::from_utf8(got["music2.lock"].clone()).unwrap();
    assert!(lock.contains(&m2_song::Sha::of(&got[&format!("packs/@m2/drums/{drums}/m2pack.json")]).prefixed()), "{lock}");

    // The IR is `m2 check --json`'s.
    let check = m2(&["check", song.to_str().unwrap(), "--json"]);
    assert!(check.status.success(), "{}", said(&check));
    let ir: Value = serde_json::from_slice(&got["ir.json"]).unwrap();
    assert_eq!(ir, serde_json::from_slice::<Value>(&check.stdout).unwrap());

    // The manifest: every other file, its size and hash right; what the song is.
    let m: Value = serde_json::from_slice(&got["m2web.json"]).unwrap();
    assert_eq!((m["format"].as_u64(), m["ir"].as_u64(), m["abi"].as_u64()), (Some(1), Some(2), Some(1)), "{m:#}");
    assert_eq!(m["music2"], env!("CARGO_PKG_VERSION"));
    assert_eq!((m["song"]["name"].as_str(), m["song"]["sample_rate"].as_u64()), (Some("starter"), Some(48000)), "{m:#}");
    assert!(m["song"]["seconds"].as_f64().is_some_and(|s| s > 10.0), "{m:#}");
    let listed: Vec<&str> = m["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert_eq!(listed, want.iter().filter(|p| *p != "m2web.json").map(String::as_str).collect::<Vec<_>>());
    for f in m["files"].as_array().unwrap() {
        let bytes = &got[f["path"].as_str().unwrap()];
        assert_eq!(f["size"].as_u64(), Some(bytes.len() as u64), "{f}");
        assert_eq!(f["sha256"].as_str(), Some(m2_song::Sha::of(bytes).prefixed().as_str()), "{f}");
    }
    let packs: Vec<(&str, &str)> =
        m["packs"].as_array().unwrap().iter().map(|p| (p["name"].as_str().unwrap(), p["version"].as_str().unwrap())).collect();
    assert_eq!(packs, [("@m2/drums", drums.as_str()), ("@m2/effects", effects.as_str()), ("std", std.as_str())]);
    assert_eq!(m["packs"][2]["hash"].as_str(), Some(std_listing.prefixed().as_str()));
    assert_eq!(m["credits"], serde_json::json!([]), "the starter plays no samples");
    let tracks: Vec<&str> = m["tracks"].as_array().unwrap().iter().map(|t| t["key"].as_str().unwrap()).collect();
    assert_eq!(tracks, ["bass", "chords", "clap", "hats", "hook", "kick"], "{m:#}");
    let bass = &m["tracks"][0];
    assert_eq!((&bass["label"], &bass["feed"], &bass["lanes"][0]["kind"]), (&"Bass".into(), &"notes".into(), &"notes".into()), "{bass}");

    // The controls are `m2 controls`'s, each with where it is in the IR.
    let controls: Value = serde_json::from_slice(&got["controls.json"]).unwrap();
    let listed = m2(&["controls", song.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&listed.stdout).into_owned();
    let ids: Vec<&str> = text.lines().skip(1).map(|l| l.split_whitespace().next().unwrap()).collect();
    let bundled: Vec<&str> = controls["controls"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert!(!bundled.is_empty() && bundled == ids, "{bundled:?} against {ids:?}");
    assert!(controls["controls"].as_array().unwrap().iter().all(|c| c["origin"]["site"].is_u64() && c["value"].is_f64()), "{controls:#}");
    // Beside them, every setting a card shows (`m2 graph --json`'s cards), by id, slot and label: a
    // page refuses a change to one in words (WEB-3, WEB-13).
    let graph: Value = serde_json::from_slice(&m2(&["graph", song.to_str().unwrap(), "--json"]).stdout).unwrap();
    let mut shown = BTreeMap::new();
    cards(&graph, &mut shown);
    let settings: BTreeMap<String, (String, String)> = controls["settings"]
        .as_array()
        .unwrap_or_else(|| panic!("controls.json has no settings: {controls:#}"))
        .iter()
        .map(|s| {
            (s["id"].as_str().unwrap().to_string(), (s["slot"].as_str().unwrap().to_string(), s["label"].as_str().unwrap().to_string()))
        })
        .collect();
    assert!(settings.contains_key("tracks/bass.ts#1/@voices") && settings == shown, "{settings:?} against {shown:?}");
    // It plays only std's and music2's own packs, so no sound a watchdog would name (WEB-3).
    assert_eq!(controls["sounds"], serde_json::json!([]), "{controls:#}");

    // The manifest's own hash, for a page's `integrity`.
    let integrity =
        printed.lines().find_map(|l| l.split_whitespace().find(|w| w.starts_with("sha256-"))).unwrap_or_else(|| panic!("{printed}"));
    assert_eq!(integrity, m2_editor::web::integrity(&got["m2web.json"]), "{printed}");
}

// WEB-2: the same song exports to the same bytes, from another folder and again: no date, no path.
#[test]
fn exporting_twice_gives_the_same_bytes() {
    let t = Temp::new("export-twice");
    let (a, b) = (t.0.join("one/starter"), t.0.join("two/elsewhere/starter"));
    starter(&a);
    copy(&a, &b);
    export(&a, &t.0.join("a-web"));
    export(&b, &t.0.join("b-web"));
    export(&a, &t.0.join("again-web"));
    let first = files(&t.0.join("a-web"));
    assert!(first == files(&t.0.join("b-web")), "another folder exports other bytes");
    assert!(first == files(&t.0.join("again-web")), "the same song exports other bytes");
    let home = m2_song::pack::test_home();
    for (path, bytes) in &first {
        let text = String::from_utf8_lossy(bytes);
        for machine in [t.0.to_string_lossy(), home.to_string_lossy()] {
            assert!(!text.contains(&*machine), "{path} names {machine}");
        }
    }
}

// WEB-5: a song with a plugin is refused, naming it and its track, before anything is written.
#[test]
fn a_plugin_song_is_refused_in_words() {
    let t = Temp::new("export-plugin");
    let song = t.0.join("with-plugins");
    copy(&app::example("with-plugins"), &song);
    let out = t.0.join("web");
    let said = refused(m2(&["export", song.to_str().unwrap(), "--web", out.to_str().unwrap()]));
    assert!(said.contains("This song plays plugins ("), "{said}");
    assert!(
        said.contains(", on the track Lead). A web page can't load plugins. In a copy of the song (Save As), bounce the track to audio (Bounce to audio) and delete the track with the plugins, then export the copy."),
        "{said}"
    );
    assert!(!out.exists(), "nothing is written");
}

/// A copy of the fixtures' pack `tiny` at 0.2.0 with a kernel of its own, `@test/tiny:sine`
/// (std's module under its name, with a section of its own), played by `tinyTone`.
fn tiny_with_kernel(t: &Temp) -> PathBuf {
    let dir = t.0.join("tiny-0.2.0");
    copy(&repo().join("core/session/tests/fixtures/packs/tiny"), &dir);
    let _ = std::fs::remove_file(dir.join("m2pack.json"));
    let toml =
        std::fs::read_to_string(dir.join("m2pkg.toml")).unwrap().replace("version = \"0.1.0\"", "version = \"0.2.0\"\nwasm = \"k.wasm\"");
    let toml = toml
        + "\n[[kernel]]\nname = \"sine\"\ndescription = \"A sine\"\ninputs = [\"freq: control<hz> = 440\"]\noutputs = [\"out: audio<1>\"]\n";
    std::fs::write(dir.join("m2pkg.toml"), toml).unwrap();
    let mut wasm = std::fs::read(repo().join("std/kernels/std.wasm")).unwrap();
    wasm.extend([0u8, 3, 2, b'm', b'2']);
    std::fs::write(dir.join("k.wasm"), &wasm).unwrap();
    let index = std::fs::read_to_string(dir.join("src/index.ts")).unwrap();
    let tone = "\nimport { hz } from \"@m2/core\";\n\n/** A sine of the pack's own kernel. */\nexport const tinyTone = component(\n  {\n    \
                id: \"tiny-tone\",\n    label: \"Tiny tone\",\n    signature: signature<(notes: Events) => Audio>(),\n    \
                inputs: { notes: port.notes() },\n    output: port.audio(),\n    editor: { category: \"Keys\", description: \"A sine\" },\n  },\n  \
                (_notes: Events): Audio => kernel(\"@test/tiny:sine\", { freq: hz(440) }),\n);\n";
    std::fs::write(dir.join("src/index.ts"), index + tone).unwrap();
    dir
}

// WEB-4, WEB-3, WEB-15: a song that plays a kernel of a pack that isn't music2's own goes into
// the bundle, its `m2pkg.toml`, module and listing with it; a page runs it only where its watchdog
// can stop it. `controls.json`'s `sounds` names each sound that runs its code as ABI-7's words do.
// Before track `web-watchdog` export refused it.
#[test]
fn a_strangers_pack_goes_into_the_bundle() {
    let t = Temp::new("export-stranger");
    let home = t.0.join("home");
    let run = |args: &[&str]| app::m2_in(&home, args, &[]);
    let o = run(&["pack", "install", tiny_with_kernel(&t).to_str().unwrap()]);
    assert!(o.status.success(), "{}", said(&o));
    let song = t.0.join("song");
    copy(&repo().join("core/session/tests/fixtures/packs/song-store"), &song);
    let manifest =
        std::fs::read_to_string(song.join("music2.toml")).unwrap().replace("\"@test/tiny\" = \"0.1\"", "\"@test/tiny\" = \"0.2\"");
    std::fs::write(song.join("music2.toml"), manifest).unwrap();
    std::fs::remove_file(song.join("music2.lock")).unwrap();
    let keys = "import { track } from \"@m2/core\";\nimport { tinyTone } from \"@test/tiny\";\n\nexport default track(\"keys\", { name: \"Keys\" }, ({ lane }) => tinyTone(lane.notes(\"notes\")));\n";
    std::fs::write(song.join("tracks/keys.ts"), keys).unwrap();
    std::fs::write(song.join("tracks/pluck.ts"), keys.replace("\"keys\", { name: \"Keys\" }", "\"pluck\", { name: \"Pluck\" }")).unwrap();
    let o = run(&["pack", "lock", song.to_str().unwrap()]);
    assert!(o.status.success(), "{}", said(&o));
    let out = t.0.join("web");
    let o = run(&["export", song.to_str().unwrap(), "--web", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", said(&o));
    let got = files(&out);

    // The pack as it was installed: its manifest, its module and its listing, each byte for byte.
    let installed = m2_os::dirs::packs_under(&home).join("@test/tiny/0.2.0");
    for file in ["m2pkg.toml", "k.wasm", "m2pack.json"] {
        let at = format!("packs/@test/tiny/0.2.0/{file}");
        assert_eq!(got.get(&at), Some(&std::fs::read(installed.join(file)).unwrap()), "{at} in {:?}", got.keys());
    }
    let m: Value = serde_json::from_slice(&got["m2web.json"]).unwrap();
    let tiny = m["packs"].as_array().unwrap().iter().find(|p| p["name"] == "@test/tiny").unwrap_or_else(|| panic!("{m:#}"));
    assert_eq!(tiny["version"], "0.2.0", "{tiny}");

    // Each sound that runs the stranger's code, by its node, named as ABI-7's words name it.
    let controls: Value = serde_json::from_slice(&got["controls.json"]).unwrap();
    let sounds: Vec<(&str, &str)> = controls["sounds"]
        .as_array()
        .unwrap_or_else(|| panic!("controls.json has no sounds: {controls:#}"))
        .iter()
        .map(|s| (s["node"].as_str().unwrap(), s["words"].as_str().unwrap()))
        .collect();
    let words: Vec<&str> = sounds.iter().map(|(_, w)| *w).collect();
    assert_eq!(words, ["Tiny tone on Keys, from @test/tiny,", "Tiny tone on Pluck, from @test/tiny,"], "{sounds:?}");
    assert!(sounds[0].0.starts_with("keys/") && sounds[1].0.starts_with("pluck/"), "{sounds:?}");
}

// WEB-4, PACK-17a: a std whose module isn't the one its record holds is refused: a page couldn't
// tell it from a stranger's module.
#[test]
fn a_changed_std_is_refused() {
    let t = Temp::new("export-std");
    let song = t.0.join("starter");
    starter(&song);
    let std = t.0.join("std");
    std::fs::create_dir_all(&std).unwrap();
    for part in ["m2pkg.toml", "kernels", "src", "samples", "samples.toml"] {
        let from = repo().join("std").join(part);
        if from.is_dir() { copy(&from, &std.join(part)) } else { std::fs::copy(&from, std.join(part)).map(drop).unwrap() }
    }
    let mut wasm = std::fs::read(std.join("kernels/std.wasm")).unwrap();
    wasm.extend([0u8, 2, 1, b'x']);
    std::fs::write(std.join("kernels/std.wasm"), wasm).unwrap();
    let out = t.0.join("web");
    let env = [("M2_STD", std.to_str().unwrap())];
    // It builds and plays here: only a page can't trust it.
    let o = app::m2_in(&m2_song::pack::test_home(), &["check", song.to_str().unwrap()], &env);
    assert!(o.status.success(), "{}", said(&o));
    let said = refused(app::m2_in(&m2_song::pack::test_home(), &["export", song.to_str().unwrap(), "--web", out.to_str().unwrap()], &env));
    assert!(said.contains("isn't std as music2 ships it"), "{said}");
    assert!(!out.exists(), "nothing is written");
}

// WEB-5: the folder must be new, or empty, and outside the song: else refused, and nothing written.
#[test]
fn the_folder_must_be_new_empty_and_outside_the_song() {
    let t = Temp::new("export-folder");
    let song = t.0.join("starter");
    starter(&song);
    let s = song.to_str().unwrap();
    let inside = song.join("web");
    let said = refused(m2(&["export", s, "--web", inside.to_str().unwrap()]));
    assert!(said.contains("Export to a new, empty folder outside the song."), "{said}");
    assert!(!inside.exists());
    let said = refused(m2(&["export", s, "--web", s]));
    assert!(said.contains("Export to a new, empty folder outside the song."), "{said}");
    let full = t.0.join("full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("index.html"), "<p>mine</p>").unwrap();
    let said = refused(m2(&["export", s, "--web", full.to_str().unwrap()]));
    assert!(said.contains("Export to a new, empty folder outside the song."), "{said}");
    assert_eq!(files(&full).len(), 1, "what was there stays, alone");
    // An empty folder that is there takes it.
    let empty = t.0.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    export(&song, &empty);
    assert!(empty.join("m2web.json").is_file());
}

// WEB-6: samples go in with their notes, and export says that anyone can download them, with each
// one's credit: a pack's sample by its pack, version, author and licence; a bounce of yours with no
// licence on record. The manifest carries the credits.
#[test]
fn samples_are_credited_and_said() {
    let t = Temp::new("export-samples");
    let song = t.0.join("resample");
    copy(&app::example("resample"), &song);
    let o = m2(&["add-sample", song.to_str().unwrap(), "sample:std:samples/kit/kick.wav"]);
    assert!(o.status.success(), "{}", said(&o));
    let out = t.0.join("web");
    let printed = export(&song, &out);
    assert!(
        printed.contains("2 samples go into the bundle, and anyone who opens the page can download them. Their licences:"),
        "{printed}"
    );
    let std = version("std");
    assert!(printed.contains(&format!("assets/kick.wav: std {std}, by music2, licence MIT OR Apache-2.0")), "{printed}");
    assert!(printed.contains("assets/keys-bounce.wav: no licence on record (your own)"), "{printed}");
    let got = files(&out);
    for f in ["assets/kick.wav", "assets/kick.wav.json", "assets/keys-bounce.wav", "assets/keys-bounce.wav.json"] {
        assert!(got[f] == std::fs::read(song.join(f)).unwrap(), "{f} isn't the song's");
    }
    let m: Value = serde_json::from_slice(&got["m2web.json"]).unwrap();
    let credits = m["credits"].as_array().unwrap();
    assert_eq!(credits.len(), 2, "{m:#}");
    assert_eq!((&credits[0]["path"], &credits[0]["from"]), (&"assets/keys-bounce.wav".into(), &Value::Null), "{m:#}");
    assert_eq!(credits[1]["path"], "assets/kick.wav");
    assert_eq!((&credits[1]["from"]["pack"], &credits[1]["from"]["license"]), (&"std".into(), &"MIT OR Apache-2.0".into()), "{m:#}");
}

/// `core/session/tests/fixtures/pack-cut`, with the test pack it plays from a folder beside it, as
/// its `music2.toml` finds it, copied into `t`: the song's folder.
fn pack_cut(t: &Temp) -> PathBuf {
    let fx = repo().join("core/session/tests/fixtures");
    copy(&fx.join("pack-cut"), &t.0.join("fx/pack-cut"));
    copy(&fx.join("packs/recorded"), &t.0.join("fx/packs/recorded"));
    t.0.join("fx/pack-cut")
}

/// The bundle's path of the test pack's file `f`.
fn recorded(f: &str) -> String {
    format!("packs/@test/recorded/0.1.0/{f}")
}

/// The manifest's `recordings` entry for `path`.
fn recording<'a>(m: &'a Value, path: &str) -> &'a Value {
    m["recordings"].as_array().unwrap().iter().find(|r| r["path"] == path).unwrap_or_else(|| panic!("no recording {path}: {m:#}"))
}

/// WEB-55's reach of a gated region a note matches, in frames: from the offset, (held + release) ×
/// its speed, a looped one never past its loop's end + release × its speed, then (128 + 2) × its
/// speed + 8 more. The fixture's song plays at 48 kHz, 120 bpm: a beat is 24,000 frames; its
/// recordings are 24 kHz, their regions with no tune or offset; its release 0.3 s.
fn reach(beats: f64, key: f64, root: f64, loop_end: Option<f64>) -> u64 {
    let step = 2f64.powf((key - root) / 12.0) * 24_000.0 / 48_000.0;
    let (held, release) = (beats * 24_000.0, 0.3 * 48_000.0);
    let mut pos = (held + release) * step;
    if let Some(end) = loop_end {
        pos = pos.min(end + release * step);
    }
    (pos + 130.0 * step + 8.0).ceil() as u64
}

// WEB-55: a web bundle keeps of each pack recording what the song's notes reach, the first part of
// the pack's own file: the WAV to the sample frame its farthest note reaches (B3, a quarter beat
// held, then its release); the looped FLAC to the end of the FLAC frame that holds its loop's end
// and release (C5 held 3 beats loops); the FLAC no note plays left out, its header alone. The
// manifest lists each recording with its whole length, rate and channels, what it kept and the pack
// file's own hash; the track says `cut`; its tune and release are limits, with WEB-57's words. The
// export prints what it kept, its bytes and memory, and what a page can't do with it.
#[test]
fn a_bundle_keeps_what_the_notes_reach_of_each_recording() {
    let t = Temp::new("export-cut");
    let song = pack_cut(&t);
    let out = t.0.join("web");
    let printed = export(&song, &out);
    let got = files(&out);
    let m: Value = serde_json::from_slice(&got["m2web.json"]).unwrap();
    let pack = |f: &str| std::fs::read(song.join("../packs/recorded").join(f)).unwrap();
    let listed = |path: &str| m["files"].as_array().unwrap().iter().find(|f| f["path"] == path).cloned().unwrap();

    let low_reach = [(0.25, 48.0), (0.5, 52.0), (0.25, 55.0), (0.25, 59.0)].map(|(b, k)| reach(b, k, 48.0, None));
    let high_reach = [reach(3.0, 72.0, 72.0, Some(18_000.0)), reach(0.5, 76.0, 72.0, Some(18_000.0))];
    let want = [
        ("samples/long-low.wav", 28_800, *low_reach.iter().max().unwrap()),
        ("samples/long-high.flac", 36_000, 7 * 4_096),
        ("samples/long-top.flac", 7_200, 0),
    ];
    let farthest = *high_reach.iter().max().unwrap();
    assert!(farthest > 6 * 4_096 && farthest <= 7 * 4_096, "the looped FLAC's reach is in its 7th frame: {high_reach:?}");
    // WEB-2: it holds recordings in part, so an older @music2/web refuses it in words.
    assert_eq!(m["format"], 2, "a bundle that holds a recording in part is format 2");
    for (f, frames, kept) in want {
        let r = recording(&m, &recorded(f));
        let whole = pack(f);
        assert_eq!(
            (&r["frames"], &r["rate"], &r["channels"], &r["bits"], &r["kept"]),
            (&frames.into(), &24_000.into(), &1.into(), &16.into(), &kept.into()),
            "{f}: {r}"
        );
        assert_eq!(r["sha256"], serde_json::json!(m2_song::Sha::of(&whole)), "{f}: the pack file's own hash");
        let cut = &got[&recorded(f)];
        assert!(cut.len() < whole.len() && whole.starts_with(cut), "{f}: the first part of the pack's own file");
        assert_eq!(listed(&recorded(f))["sha256"], serde_json::json!(m2_song::Sha::of(cut)), "{f}: its files entry is the cut's");
        assert_eq!(listed(&recorded(f))["size"], cut.len(), "{f}");
    }
    // The WAV on a sample frame: its 44 bytes of header, then 2 bytes a frame kept.
    assert_eq!(got[&recorded("samples/long-low.wav")].len() as u64, 44 + 2 * want[0].2);
    // The FLAC on a FLAC frame: the next frame's header is where the cut ends; left out, its header.
    let high = pack("samples/long-high.flac");
    let n = got[&recorded("samples/long-high.flac")].len();
    assert!(high[n] == 0xFF && high[n + 1] & 0xFE == 0xF8, "a frame starts where the cut ends");
    assert!(got[&recorded("samples/long-top.flac")].len() < 200, "its header alone");

    let tracks = m["tracks"].as_array().unwrap();
    assert_eq!(tracks[0]["cut"], true, "{m:#}");
    let limits: Vec<(String, f64, String)> = m["limits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["control"].as_str().unwrap().into(), l["most"].as_f64().unwrap(), l["words"].as_str().unwrap().into()))
        .collect();
    let raise = "in this bundle, and its recordings are cut to fit it: it can go lower, not higher. Export with --whole keys to raise it.";
    assert_eq!(
        limits,
        [
            ("tracks/keys.ts#1/@release".into(), 0.3, format!("Keys's release is 0.3 s {raise}")),
            ("tracks/keys.ts#1/@tune".into(), 0.0, format!("Keys's tune is 0 semitones {raise}")),
        ]
    );
    assert!(printed.contains("Keys: 3 recordings: 2 cut, 1 left out:"), "{printed}");
    // WEB-58's count: 16-bit mono, 2 bytes a frame held.
    let memory = 2 * want.iter().map(|w| w.2).sum::<u64>();
    assert!(
        printed.contains(&format!("and {} KB of memory as a page plays them", (memory as f64 / 1000.0).round())),
        "{memory}: {printed}"
    );
    assert!(
        printed.contains("A page can't open a feed on Keys, nor raise its tune or release: export with --whole keys for that."),
        "{printed}"
    );

    // A song with no recording has no limit and no cut track: the starter.
    let starter_song = t.0.join("starter");
    starter(&starter_song);
    let s = files(&{
        let o = t.0.join("starter-web");
        export(&starter_song, &o);
        o
    });
    let sm: Value = serde_json::from_slice(&s["m2web.json"]).unwrap();
    assert_eq!((&sm["recordings"], &sm["limits"]), (&Value::Array(vec![]), &Value::Array(vec![])), "{sm:#}");
    assert_eq!(sm["format"], 1, "one that holds none in part stays format 1");
    assert!(sm["tracks"].as_array().unwrap().iter().all(|t| t.get("cut").is_none()), "{sm:#}");
}

// WEB-55: `--whole` keeps every recording whole, the pack's own files, and `--whole <track>` those
// of that track; a key the song hasn't got is refused before anything is written.
#[test]
fn whole_keeps_a_tracks_recordings_whole() {
    let t = Temp::new("export-whole");
    let song = pack_cut(&t);
    let s = song.to_str().unwrap();
    for (n, args) in [vec!["--whole"], vec!["--whole", "keys"]].into_iter().enumerate() {
        let out = t.0.join(format!("web{n}"));
        let o = m2(&[&["export", s, "--web", out.to_str().unwrap()], &args[..]].concat());
        assert!(o.status.success(), "{}", said(&o));
        let got = files(&out);
        let m: Value = serde_json::from_slice(&got["m2web.json"]).unwrap();
        for f in ["samples/long-low.wav", "samples/long-high.flac", "samples/long-top.flac"] {
            assert!(got[&recorded(f)] == std::fs::read(song.join("../packs/recorded").join(f)).unwrap(), "{args:?}: {f} whole");
            assert_eq!(recording(&m, &recorded(f))["kept"], recording(&m, &recorded(f))["frames"], "{args:?}: {f}");
        }
        assert!(m["tracks"][0].get("cut").is_none() && m["limits"] == Value::Array(vec![]), "{args:?}: {m:#}");
        assert_eq!(m["format"], 1, "{args:?}: every recording whole, format 1 (WEB-2)");
        assert!(!said(&o).contains("A page can't"), "{}", said(&o));
    }
    let out = t.0.join("nope");
    let o = m2(&["export", s, "--web", out.to_str().unwrap(), "--whole", "drums"]);
    assert_eq!(o.status.code(), Some(2), "{}", said(&o));
    assert!(said(&o).contains("This song has no track drums: --whole takes a track's key: keys."), "{}", said(&o));
    assert!(!out.exists(), "nothing is written");
}

// WEB-55, RENDER-43: a sampler's `bend` bounds its recordings when it is the note's own or left out,
// and std's Sampler gives it the note's own (`a_bundle_keeps_what_the_notes_reach_of_each_recording`).
// Moved by anything else, its notes may read another recording than their pitches say, so the track
// is kept whole, and the export says why.
#[test]
fn a_sampler_bent_by_more_than_its_notes_is_kept_whole() {
    let t = Temp::new("export-bend");
    let song = pack_cut(&t);
    let keys = |bend: &str| {
        format!(
            "import {{ kernel, poly, track }} from \"@m2/core\";\n\
             export default track(\"keys\", {{ name: \"Keys\" }}, ({{ lane }}) => poly(lane.notes(\"notes\"), (n) =>\n\
             kernel(\"std:regions\", {{ pitch: n.pitch, gate: n.gate, velocity: n.velocity, count: n.keyCount, mode: 1, tune: 0, release: 0.3{bend} }},\n\
             {{ assets: [\"@test/recorded:samples/long-low.wav\"], values: [4, 0, 48, 36, 59] }})));\n"
        )
    };
    let half = ", bend: kernel(\"std:scale\", { in: n.bend, by: 0.5 })";
    for (n, (bend, whole)) in [("", false), (", bend: n.bend", false), (half, true)].into_iter().enumerate() {
        std::fs::write(song.join("tracks/keys.ts"), keys(bend)).unwrap();
        let out = t.0.join(format!("web{n}"));
        let printed = export(&song, &out);
        let m: Value = serde_json::from_slice(&std::fs::read(out.join("m2web.json")).unwrap()).unwrap();
        let r = recording(&m, &recorded("samples/long-low.wav"));
        assert_eq!(r["kept"] == r["frames"], whole, "`{bend}`: {r}");
        let why =
            "Keys is kept whole: its sampler's bend is moved by more than its notes, so the export can't tell how far its notes read.";
        assert_eq!(printed.contains(why), whole, "`{bend}`: {printed}");
    }
}

/// Note `k` of the fixture's keys lane, bent by `bend` (FMT-26).
fn bend_note(song: &Path, k: usize, bend: &Value) {
    let file = song.join("data/keys/notes.json");
    let mut lane: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    lane["clips"][0]["notes"][k]["bend"] = bend.clone();
    std::fs::write(&file, lane.to_string()).unwrap();
}

// WEB-55: a bend up plays its recording faster, so its note reads further into it: the reach counts
// the highest the bend gets in the note, its end included, as if it were there all along. A bend
// down, and a point past the note's end, reach no further than the other notes do.
#[test]
fn a_bend_up_reads_further_and_the_cut_counts_it() {
    let t = Temp::new("export-bent");
    let song = pack_cut(&t);
    // B3, a quarter beat, reaches farthest of the low recording's notes as they are.
    let (as_is, low) = (reach(0.25, 59.0, 48.0, None), recorded("samples/long-low.wav"));
    let up = reach(0.25, 48.0 + 12.0, 48.0, None);
    assert!(up > as_is && up < 28_800, "{up} is past {as_is}, inside the recording");
    let bends = [
        (serde_json::json!([[0.1, 0], [0.25, 12]]), up),
        (serde_json::json!([[0.05, 12], [0.1, 0]]), up),
        (serde_json::json!([[0, -12]]), as_is),
        (serde_json::json!([[0.25, 0], [0.5, 12]]), as_is),
    ];
    for (n, (bend, kept)) in bends.iter().enumerate() {
        // The first note, C3: a quarter beat, at the recording's own pitch.
        bend_note(&song, 0, bend);
        let out = t.0.join(format!("web{n}"));
        export(&song, &out);
        let m: Value = serde_json::from_slice(&std::fs::read(out.join("m2web.json")).unwrap()).unwrap();
        assert_eq!(recording(&m, &low)["kept"], *kept, "{bend}");
    }
}

// WEB-55, RENDER-43: a kernel given no `bend` can't tell a bent note from a higher one, so it picks
// by the pitch bent where the note starts, and that recording is the one kept.
#[test]
fn a_sampler_given_no_bend_keeps_what_the_bent_pitch_picks() {
    let t = Temp::new("export-no-bend");
    let song = pack_cut(&t);
    let keys = |bend: &str| {
        format!(
            "import {{ kernel, poly, track }} from \"@m2/core\";\n\
             export default track(\"keys\", {{ name: \"Keys\" }}, ({{ lane }}) => poly(lane.notes(\"notes\"), (n) =>\n\
             kernel(\"std:regions\", {{ pitch: n.pitch, gate: n.gate, velocity: n.velocity, count: n.keyCount, mode: 1, tune: 0, release: 0.3{bend} }},\n\
             {{ assets: [\"@test/recorded:samples/long-low.wav\", \"@test/recorded:samples/long-top.flac\"], values: [4, 0, 48, 36, 83, 1, 96, 84, 108] }})));\n"
        )
    };
    // C5 held 3 beats, two octaves up from its start: C7, the top keys' recording.
    bend_note(&song, 4, &serde_json::json!([[0, 24], [1, 0]]));
    for (n, (bend, picked)) in [("", true), (", bend: n.bend", false)].into_iter().enumerate() {
        std::fs::write(song.join("tracks/keys.ts"), keys(bend)).unwrap();
        let out = t.0.join(format!("web{n}"));
        export(&song, &out);
        let m: Value = serde_json::from_slice(&std::fs::read(out.join("m2web.json")).unwrap()).unwrap();
        let kept = recording(&m, &recorded("samples/long-top.flac"))["kept"].as_u64().unwrap();
        assert_eq!(kept > 0, picked, "`{bend}` kept {kept}");
    }
}

/// `pack-cut` with a sampler of a recording a key and one note: C4 (60) the WAV, C#4 (61) one FLAC, any
/// key above the other, each two octaves below its own pitch on its lowest key, and a release of 2 s. A
/// beat is 24,000 frames at the song's start.
struct OneNote {
    t: Temp,
    song: PathBuf,
    exports: usize,
}

impl OneNote {
    const FILES: [&str; 3] = ["samples/long-low.wav", "samples/long-high.flac", "samples/long-top.flac"];

    fn new(tag: &str) -> OneNote {
        let t = Temp::new(tag);
        let song = pack_cut(&t);
        OneNote { t, song, exports: 0 }
    }

    /// The frames the bundle keeps of each recording, or why the export was refused: the lane's one
    /// clip is `clip`, the song's tempo `tempo`, and the kernel is given the note's bend when `told`.
    fn kept(&mut self, clip: &Value, tempo: &Value, told: bool) -> Result<[u64; 3], String> {
        let bend = if told { ", bend: n.bend" } else { "" };
        let assets = Self::FILES.map(|f| format!("\"@test/recorded:{f}\"")).join(", ");
        let keys = format!(
            "import {{ kernel, poly, track }} from \"@m2/core\";\n\
             export default track(\"keys\", {{ name: \"Keys\" }}, ({{ lane }}) => poly(lane.notes(\"notes\"), (n) =>\n\
             kernel(\"std:regions\", {{ pitch: n.pitch, gate: n.gate, velocity: n.velocity, count: n.keyCount, mode: 1, tune: 0, release: 2{bend} }},\n\
             {{ assets: [{assets}], values: [4, 0, 84, 60, 60, 1, 85, 61, 61, 2, 86, 62, 127] }})));\n"
        );
        std::fs::write(self.song.join("tracks/keys.ts"), keys).unwrap();
        std::fs::write(self.song.join("data/keys/notes.json"), serde_json::json!({ "clips": [clip] }).to_string()).unwrap();
        std::fs::write(self.song.join("data/arrangement.json"), serde_json::json!({ "tempo": tempo, "meter": [] }).to_string()).unwrap();
        self.exports += 1;
        let out = self.t.0.join(format!("web{}", self.exports));
        let o = m2(&["export", self.song.to_str().unwrap(), "--web", out.to_str().unwrap()]);
        if !o.status.success() {
            return Err(said(&o).trim().to_string());
        }
        let m: Value = serde_json::from_slice(&std::fs::read(out.join("m2web.json")).unwrap()).unwrap();
        Ok(Self::FILES.map(|f| recording(&m, &recorded(f))["kept"].as_u64().unwrap()))
    }
}

/// A clip at `start` with one note at C4, `length` beats from `at` in the clip, bent by `bend`.
fn one_note(start: f64, at: f64, length: f64, bend: Value) -> Value {
    let mut note = serde_json::json!({ "pitch": 60, "start": at, "length": length, "velocity": 1 });
    if bend != serde_json::json!([]) {
        note["bend"] = bend;
    }
    serde_json::json!({ "id": "0nen0te1", "start": start, "length": 4, "notes": [note] })
}

// WEB-55, RENDER-43, RENDER-44: the recording kept is the one the engine plays, whose bends are on
// samples: points on the sample the note starts at are all there as it starts, and the last of them
// counts. So a kernel not told the bend picks by it, however far after the start in beats it is; one a
// sample later is on its way there. A kernel told the bend picks by the note's own key each time. The
// others, which no note plays, are left out.
#[test]
fn the_recording_kept_is_the_one_a_bend_on_samples_picks() {
    use serde_json::json;
    let at_120 = json!([{ "beat": 0, "bpm": 120 }]);
    // Slower from a third of a sample into the bend: where the tempo changes, the line has a point.
    let slows = json!([{ "beat": 0, "bpm": 120 }, { "beat": 0.000015, "bpm": 20 }]);
    // Each by its clip, its tempo, and the key a kernel not told the bend plays: 60, or 61.
    let cases = [
        ("no bend", one_note(0.0, 0.0, 1.0, json!([])), &at_120, 60),
        ("a point a quarter of a sample after the start", one_note(0.0, 0.0, 1.0, json!([[0, 0], [0.00001, 1]])), &at_120, 61),
        ("three points on the first sample", one_note(0.0, 0.0, 1.0, json!([[0, 0], [0.000005, 5], [0.00001, 1]])), &at_120, 61),
        ("two points a sample apart", one_note(0.0, 0.0, 1.0, json!([[0, 0], [1.0 / 24_000.0, 1]])), &at_120, 60),
        ("a bend later in the note", one_note(0.0, 0.0, 1.0, json!([[0.5, 0], [0.75, 1]])), &at_120, 60),
        ("a start the clip's edge hides", one_note(1.0, -0.5, 1.5, json!([[0, 0], [0.5, 0], [0.50001, 1]])), &at_120, 61),
        ("a bend all before the clip's edge", one_note(1.0, -0.5, 1.5, json!([[0, 0], [0.25, 1]])), &at_120, 61),
        ("a tempo change inside the bend", one_note(0.0, 0.0, 1.0, json!([[0, 0], [0.00004, 2]])), &slows, 61),
        ("a tempo change after the first sample", one_note(0.0, 0.0, 1.0, json!([[0, 0], [1, 1]])), &slows, 60),
    ];
    let mut song = OneNote::new("export-samples");
    let mut wrong = vec![];
    for (what, clip, tempo, untold) in cases {
        for (told, key) in [(false, untold), (true, 60)] {
            let want = if key == 60 { [true, false, false] } else { [false, true, false] };
            let got = song.kept(&clip, tempo, told);
            if got.as_ref().map(|k| k.map(|k| k > 0)) != Ok(want) {
                wrong.push(format!("{what}, a kernel {} the bend plays {key}'s: kept {got:?}", if told { "told" } else { "not told" }));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// WEB-55, RENDER-44: a bend's highest is where the engine has it. A point a quarter of a sample past the
// note's end is on the sample it is let go at, all the way up, and its release reads that fast: far
// past what the bend's value at the end's own beat would count, two seconds on.
#[test]
fn a_bend_whose_top_lands_on_the_notes_end_is_counted_to_its_top() {
    use serde_json::json;
    let tempo = json!([{ "beat": 0, "bpm": 120 }]);
    let clip = one_note(0.0, 0.0, 0.25, json!([[0, 0], [0.2499, 0], [0.25001, 12]]));
    // 6,000 frames held and 96,000 let go, a quarter of a frame of the 24 kHz WAV each at an octave up,
    // and the window (WEB-55).
    let reach = (102_000.0f64 * 0.25 + 130.0 * 0.25 + 8.0).ceil() as u64;
    let mut song = OneNote::new("export-top");
    let got = [false, true].map(|told| song.kept(&clip, &tempo, told));
    assert_eq!(got, [Ok([reach, 0, 0]), Ok([reach, 0, 0])], "a kernel not told the bend, and one told it");
}

// WEB-55, the web packs note's proof: in a copy of the pack, every frame of each recording from what
// the bundle keeps of it on set to silence (its length, rate, channels and bits kept; a FLAC's
// numbers written as a WAV, which plays the same bits, FMT-24), the song renders the very file it
// renders from the pack itself. So the cut keeps every frame the song plays.
#[test]
fn a_pack_silenced_past_each_cut_renders_the_same_bits() {
    let t = Temp::new("export-silenced");
    renders_the_same_silenced_past_each_cut(&t, &pack_cut(&t));
}

// WEB-55, FMT-26: the same proof for a song with a bend up of an octave on three of its notes: both C3s,
// which play the WAV from its root, and the held C5, which loops.
#[test]
fn a_pack_silenced_past_each_cut_renders_a_bend_up_the_same() {
    let t = Temp::new("export-silenced-bent");
    let song = pack_cut(&t);
    for k in [0, 4, 6] {
        bend_note(&song, k, &serde_json::json!([[0, 0], [0.05, 12]]));
    }
    renders_the_same_silenced_past_each_cut(&t, &song);
}

/// Exports `song`, a copy of `pack-cut` with a pack of its own beside it, silences each recording of
/// that pack from what the bundle keeps of it on, and checks that `song` renders the same file.
fn renders_the_same_silenced_past_each_cut(t: &Temp, song: &Path) {
    let out = t.0.join("web");
    export(song, &out);
    let m: Value = serde_json::from_slice(&std::fs::read(out.join("m2web.json")).unwrap()).unwrap();
    let real = t.0.join("real.wav");
    let o = m2(&["render", song.to_str().unwrap(), real.to_str().unwrap()]);
    assert!(o.status.success(), "{}", said(&o));

    let mut silenced = 0;
    for r in m["recordings"].as_array().unwrap() {
        let (frames, kept) = (r["frames"].as_u64().unwrap(), r["kept"].as_u64().unwrap());
        if kept == frames {
            continue;
        }
        let f = r["path"].as_str().unwrap().strip_prefix("packs/@test/recorded/0.1.0/").unwrap();
        let file = song.join("../packs/recorded").join(f);
        let a = m2_runtime::decode::load(&file).unwrap().floats();
        let h = m2_runtime::decode::header_of(&file).unwrap();
        assert_eq!(h.bits, 16, "{f}");
        let spec =
            hound::WavSpec { channels: h.channels, sample_rate: h.rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&file, spec).unwrap();
        for i in 0..frames as usize {
            for c in &a {
                let v = if (i as u64) < kept { (c[i] * 32_768.0) as i16 } else { 0 };
                w.write_sample(v).unwrap();
            }
        }
        w.finalize().unwrap();
        silenced += 1;
    }
    assert_eq!(silenced, 3, "the cut WAV, the cut FLAC and the one left out");
    let quiet = t.0.join("silenced.wav");
    let o = m2(&["render", song.to_str().unwrap(), quiet.to_str().unwrap()]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(std::fs::read(&real).unwrap() == std::fs::read(&quiet).unwrap(), "the same file, bit for bit");
}

// WEB-59: after each sample's licence (WEB-6), the export names each pack whose licence asks to be
// credited where the page plays the song: the test pack, CC BY 4.0, by its authors, and "cut by
// music2" where the bundle cut it; std, MIT OR Apache-2.0, never. A song that plays no such pack
// (the starter) prints no such lines.
#[test]
fn the_export_says_which_packs_ask_for_a_credit() {
    let t = Temp::new("export-credit");
    let song = pack_cut(&t);
    let s = song.to_str().unwrap();
    let head = "warning: 1 pack asks to be credited where the page plays this song (its licence is CC BY). Name it near the player, \
                with its authors and licence:";
    let line = "  @test/recorded 0.1.0, by music2, licence CC-BY-4.0";
    let last = "  A page reads this line as song.credits.";
    let printed = export(&song, &t.0.join("web"));
    let block = |printed: &str| -> Vec<String> {
        let lines: Vec<&str> = printed.lines().collect();
        let at = lines.iter().position(|l| *l == head).unwrap_or_else(|| panic!("no credit lines: {printed}"));
        lines[at + 1..].iter().take_while(|l| l.starts_with("  ")).map(|l| l.to_string()).collect()
    };
    assert_eq!(block(&printed), [format!("{line}, cut by music2"), last.to_string()], "{printed}");
    // Kept whole, the bundle didn't change the pack's recordings.
    let o = m2(&["export", s, "--web", t.0.join("whole").to_str().unwrap(), "--whole"]);
    assert!(o.status.success(), "{}", said(&o));
    assert_eq!(block(&said(&o)), [line.to_string(), last.to_string()], "{}", said(&o));
    // The starter plays std and music2's own packs, MIT OR Apache-2.0: none asks.
    let starter_song = t.0.join("starter");
    starter(&starter_song);
    let printed = export(&starter_song, &t.0.join("starter-web"));
    assert!(!printed.contains("to be credited"), "{printed}");
}

// GAME-41: the manifest says the song's length in music: `beats`, to the end of its last bar that
// plays, and `bars`, counted by its meter: the parts' 24 beats are 6 bars of 4/4, 8 of 3/4, and in
// 5/4 the fifth bar holds their end, so 25 beats; the starter is 8 bars.
#[test]
fn the_manifest_says_the_songs_length_in_beats_and_bars() {
    let t = Temp::new("export-length");
    let length = |song: &Path, name: &str| {
        export(song, &t.0.join(name));
        let manifest: Value = serde_json::from_slice(&std::fs::read(t.0.join(name).join("m2web.json")).unwrap()).unwrap();
        (manifest["song"]["beats"].clone(), manifest["song"]["bars"].clone())
    };
    let song = t.0.join("parts");
    copy(&repo().join("core/session/tests/fixtures/parts"), &song);
    assert_eq!(length(&song, "web-44"), (serde_json::json!(24.0), serde_json::json!(6)));
    let arrangement = std::fs::read_to_string(song.join("data/arrangement.json")).unwrap();
    for (beats, bars, name) in [(3, (24.0, 8), "web-34"), (5, (25.0, 5), "web-54")] {
        std::fs::write(song.join("data/arrangement.json"), arrangement.replace("\"beats\": 4", &format!("\"beats\": {beats}"))).unwrap();
        assert_eq!(length(&song, name), (serde_json::json!(bars.0), serde_json::json!(bars.1)), "{beats}/4");
    }
    let plain = t.0.join("starter");
    starter(&plain);
    assert_eq!(length(&plain, "plain-web"), (serde_json::json!(32.0), serde_json::json!(8)));
}

// GAME-10, WEB-2: the song's markers are its parts, in the manifest: each from its marker to the
// next, the last to the end of the last bar that plays, as `m2 sections` counts a marker's bars;
// a marker past that end is no part. A stinger track says so (GAME-13). The starter, with no
// markers, has no parts.
#[test]
fn the_markers_are_the_manifests_parts() {
    let t = Temp::new("export-parts");
    let song = t.0.join("parts");
    copy(&repo().join("core/session/tests/fixtures/parts"), &song);
    // A marker past the song's end, beat 24 being the end of its last bar.
    let layout = std::fs::read_to_string(song.join("layout.json")).unwrap();
    std::fs::write(
        song.join("layout.json"),
        layout
            .replace("{\"beat\": 16, \"name\": \"boss\"}", "{\"beat\": 16, \"name\": \"boss\"},\n    {\"beat\": 30, \"name\": \"after\"}"),
    )
    .unwrap();
    export(&song, &t.0.join("web"));
    let manifest: Value = serde_json::from_slice(&std::fs::read(t.0.join("web/m2web.json")).unwrap()).unwrap();
    assert_eq!(
        manifest["parts"],
        serde_json::json!([
            {"name": "explore", "start": 0.0, "end": 8.0},
            {"name": "fight", "start": 8.0, "end": 16.0},
            {"name": "boss", "start": 16.0, "end": 24.0}
        ])
    );
    let stingers: Vec<(&str, bool)> = manifest["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["key"].as_str().unwrap(), t.get("stinger").and_then(Value::as_bool).unwrap_or(false)))
        .collect();
    assert_eq!(stingers, [("beat", false), ("lose", true), ("pad", false), ("win", true)]);
    assert!(!files(&t.0.join("web")).contains_key("layout.json"), "the markers go into the manifest, not the file (WEB-1)");
    let plain = t.0.join("starter");
    starter(&plain);
    export(&plain, &t.0.join("plain-web"));
    let manifest: Value = serde_json::from_slice(&std::fs::read(t.0.join("plain-web/m2web.json")).unwrap()).unwrap();
    assert_eq!(manifest["parts"], serde_json::json!([]), "no markers, no parts");
    assert!(manifest["tracks"].as_array().unwrap().iter().all(|t| t.get("stinger").is_none()));
}

/// `m2 export … --watch`, started: the process, and every line it prints, standard output's and
/// standard error's, as it comes.
fn watching(song: &Path, out: &Path) -> (Child, Receiver<String>) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_m2"));
    c.args(["export", song.to_str().unwrap(), "--web", out.to_str().unwrap(), "--watch"])
        .env("HOME", m2_song::pack::test_home())
        .env("M2_AUDIO", "none")
        .env("M2_MIDI", "none")
        .env("M2_REGISTRY", "none")
        .env_remove("M2_AS");
    let mut child = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    for pipe in [Box::new(child.stdout.take().unwrap()) as Box<dyn std::io::Read + Send>, Box::new(child.stderr.take().unwrap())] {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
    }
    (child, rx)
}

/// The lines `rx` gives until one says `what`; fails, with what came, after 120 s or once the
/// program has ended without saying it.
fn until(rx: &Receiver<String>, what: &str) -> Vec<String> {
    let mut got = vec![];
    while let Ok(l) = rx.recv_timeout(Duration::from_secs(120)) {
        let done = l.contains(what);
        got.push(l);
        if done {
            return got;
        }
    }
    panic!("nothing said `{what}`: {got:?}");
}

/// The bundle in `dir` is whole: its manifest names every other file there, each its size.
fn whole(dir: &Path) -> bool {
    let manifest: Value = serde_json::from_slice(&std::fs::read(dir.join("m2web.json")).unwrap()).unwrap();
    let listed: BTreeMap<String, u64> = manifest["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["path"].as_str().unwrap().to_string(), f["size"].as_u64().unwrap()))
        .collect();
    let mut there = files(dir);
    there.remove("m2web.json");
    there.len() == listed.len() && there.iter().all(|(p, b)| listed.get(p) == Some(&(b.len() as u64)))
}

// WEB-50: `m2 export --watch` exports, then again after each change to the song, each bundle whole
// and in the folder's place, nothing left beside it; a song that doesn't build says m2's words and
// keeps the last bundle; mended, it exports again. A file put in the folder meanwhile is never
// replaced. Started again on the bundle it wrote, it goes on; a folder holding something else, or
// inside the song, is refused before anything is written.
#[test]
fn export_watch_exports_again_after_each_change() {
    let t = Temp::new("export-watch");
    let song = t.0.join("starter");
    starter(&song);
    let site = t.0.join("site");
    let out = site.join("music");
    let manifest = || std::fs::read(out.join("m2web.json")).unwrap();
    let code = std::fs::read_to_string(song.join("song.ts")).unwrap();
    assert!(code.contains("hook: { in: hook.out, db: db(4) },"), "the starter's hook line");
    let (mut child, rx) = watching(&song, &out);
    let first = until(&rx, "exported");
    assert!(first[0].starts_with("watching "), "it says what it watches first: {first:?}");
    until(&rx, "integrity sha256-");
    assert!(whole(&out));
    let a = manifest();

    // A change: the hook 3 dB quieter.
    std::fs::write(song.join("song.ts"), code.replace("db: db(4) },", "db: db(1) },")).unwrap();
    until(&rx, "exported");
    until(&rx, "integrity sha256-");
    let b = manifest();
    assert_ne!(a, b, "a new bundle");
    assert!(whole(&out));
    let beside: Vec<String> = std::fs::read_dir(&site).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(beside, ["music"], "nothing left beside the folder");

    // Broken: m2's words, and the last bundle stays.
    std::fs::write(
        song.join("song.ts"),
        code.replace("hook: { in: hook.out, db: db(4) },", "hook: { in: hook.out, db: db(4) }, oops: nope.out,"),
    )
    .unwrap();
    let words = until(&rx, "didn't export");
    let last = words.last().unwrap();
    assert_eq!(
        last,
        &format!(
            "The song didn't export, so {} keeps the last bundle that did. Fix the song and save it: it exports again.",
            out.display()
        )
    );
    assert!(words.iter().any(|l| l.starts_with("error: ") && l.contains("song.ts")), "m2's words, naming the file: {words:?}");
    assert_eq!(manifest(), b, "the last bundle that did");
    assert!(whole(&out));

    // Mended (2 dB): it exports again.
    std::fs::write(song.join("song.ts"), code.replace("db: db(4) },", "db: db(2) },")).unwrap();
    until(&rx, "exported");
    until(&rx, "integrity sha256-");
    let c = manifest();
    assert!(c != a && c != b, "the mended song's bundle");

    // A file of the page's own put in the folder meanwhile: never replaced, and said; the bundle
    // stays as it was. Taken out again, the next change exports.
    std::fs::write(out.join("mine.txt"), "mine").unwrap();
    std::fs::write(song.join("song.ts"), code.replace("db: db(4) },", "db: db(3) },")).unwrap();
    let words = until(&rx, "leaves it as it is");
    assert_eq!(
        words.last().unwrap(),
        &format!(
            "{} now holds files that aren't the bundle's, so --watch leaves it as it is. Take them out, or stop it and export to a new folder.",
            out.display()
        )
    );
    assert_eq!(std::fs::read_to_string(out.join("mine.txt")).unwrap(), "mine", "the page's own file stays");
    assert_eq!(manifest(), c, "the bundle as it was");
    std::fs::remove_file(out.join("mine.txt")).unwrap();
    std::fs::write(song.join("song.ts"), code.replace("db: db(4) },", "db: db(2) },")).unwrap();
    until(&rx, "integrity sha256-");
    assert_eq!(manifest(), c, "the same song: the same bundle");
    assert!(whole(&out));
    child.kill().unwrap();
    child.wait().unwrap();

    // Started again on the folder it wrote: it goes on, the same bundle.
    let (mut again, rx) = watching(&song, &out);
    until(&rx, "integrity sha256-");
    assert_eq!(manifest(), c);
    again.kill().unwrap();
    again.wait().unwrap();

    // Anything else in the folder, or a folder inside the song: refused, nothing written.
    let full = t.0.join("full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("index.html"), "<p>mine</p>").unwrap();
    let s = song.to_str().unwrap();
    let said = refused(m2(&["export", s, "--web", full.to_str().unwrap(), "--watch"]));
    assert!(said.contains("Export to a new, empty folder outside the song."), "{said}");
    assert_eq!(files(&full).len(), 1, "what was there stays, alone");
    std::fs::copy(song.join("song.ts"), out.join("extra.ts")).unwrap();
    let said = refused(m2(&["export", s, "--web", out.to_str().unwrap(), "--watch"]));
    assert!(said.contains("Export to a new, empty folder outside the song."), "a bundle with a file it doesn't list: {said}");
    let inside = song.join("web");
    let said = refused(m2(&["export", s, "--web", inside.to_str().unwrap(), "--watch"]));
    assert!(said.contains("Export to a new, empty folder outside the song."), "{said}");
    assert!(!inside.exists());
}

// WEB-49: copy-engine is in m2's one table (AGENT-12), but the launcher runs it: m2 itself, with no
// npm package beside it, copies nothing and says where it runs.
#[test]
fn copy_engine_from_m2_itself_says_it_runs_from_npm() {
    let t = Temp::new("copy-engine");
    let to = t.0.join("public/music2-web");
    let words = refused(m2(&["copy-engine", to.to_str().unwrap()]));
    assert_eq!(
        words.trim(),
        "error: copy-engine copies the engine that comes with @music2/web on npm, which this m2 hasn't got: in a project that installed @music2/web, run npx @music2/web copy-engine <folder>."
    );
    assert!(!t.0.join("public").exists(), "nothing made");
    let help = m2(&["copy-engine", "--help"]);
    assert!(help.status.success() && said(&help).contains("m2 copy-engine <folder>"), "{}", said(&help));
}
