//! The game sounds template (GAME-30, GAME-32): `m2 new <folder> --template game-sounds` makes a
//! sound bank that builds, with the `AGENTS.md` every new song gets; the template stays under 1 MB,
//! and each recording in it is CC0 or public domain, with a note `m2 export --web` credits it by.
//! Each in a scratch folder, with a HOME of its own (PLAT-7).

mod app;

use std::path::{Path, PathBuf};
use std::process::Output;

use app::{Temp, said};
use serde_json::Value;

fn template() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/game-sounds")
}

/// `m2 args…` with the tests' home, which holds the packs this tree bundles.
fn m2(args: &[&str]) -> Output {
    app::m2_in(&m2_song::pack::test_home(), args, &[])
}

/// Every file under `dir`, with its size.
fn files(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                out.push((e.path(), e.metadata().unwrap().len()));
            }
        }
    }
    out.sort();
    out
}

// GAME-30: `m2 new --template game-sounds` makes the bank, which builds; it gets the AGENTS.md and
// CLAUDE.md every new song gets (FMT-23), the template bringing none of its own; and its lock is
// the template's, so it plays the packs it was made with from its first build (PACK-18).
#[test]
fn m2_new_makes_the_game_sounds_bank_and_it_builds() {
    let t = Temp::new("game-sounds");
    let song = t.0.join("sounds");
    let o = m2(&["new", song.to_str().unwrap(), "--template", "game-sounds"]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(said(&o).contains("from the game-sounds template"), "{}", said(&o));

    let o = m2(&["check", song.to_str().unwrap()]);
    assert!(o.status.success(), "m2 check: {}", said(&o));
    for key in ["click", "hover", "coin", "jump", "powerup", "laser", "hit", "explosion", "footstep", "door", "pickup", "lose"] {
        assert!(said(&o).contains(&format!("track {key} (")), "no track {key}: {}", said(&o));
    }

    assert!(
        !template().join("AGENTS.md").exists() && !template().join("CLAUDE.md").exists(),
        "the template brings its own AGENTS.md or CLAUDE.md"
    );
    let agents = std::fs::read_to_string(song.join("AGENTS.md")).unwrap();
    assert!(agents.starts_with("# Working on a music2 song\n"), "{agents}");
    assert_eq!(std::fs::read_to_string(song.join("CLAUDE.md")).unwrap().trim(), "@AGENTS.md");
    let lock = |dir: &Path| std::fs::read_to_string(dir.join("music2.lock")).unwrap();
    assert_eq!(lock(&song), lock(&template()), "the new song's lock is the template's");
    assert!(lock(&song).contains("[[pack]]"), "the template locks the packs it plays");
}

// GAME-32: the template is under 1 MB in all; each recording in its assets/ is CC0 or in the public
// domain, with a note saying its source, file, author, licence and address; `m2 export --web`
// credits each by it.
#[test]
fn the_template_is_small_and_credits_each_recording() {
    let all = files(&template());
    let bytes: u64 = all.iter().map(|(_, n)| n).sum();
    assert!(bytes < 1_000_000, "the template is {bytes} bytes, not under 1 MB");

    let wavs: Vec<&PathBuf> = all.iter().map(|(p, _)| p).filter(|p| p.extension().is_some_and(|x| x == "wav")).collect();
    assert!(!wavs.is_empty(), "the template has no recordings: the footstep and the door are");
    for wav in &wavs {
        let name = wav.file_name().unwrap().to_string_lossy();
        let note = wav.with_file_name(format!("{name}.json"));
        let text = std::fs::read_to_string(&note).unwrap_or_else(|_| panic!("{name} has no note beside it"));
        let v: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}'s note: {e}"));
        let from = &v["from"];
        for k in ["pack", "file", "author", "license", "url"] {
            assert!(from[k].as_str().is_some_and(|s| !s.trim().is_empty()), "{name}'s note says no {k}: {text}");
        }
        assert!(
            ["CC0-1.0", "public domain"].contains(&from["license"].as_str().unwrap()),
            "{name} is {}, not CC0 or public domain",
            from["license"]
        );
        assert!(from["url"].as_str().unwrap().starts_with("https://"), "{name}'s address: {}", from["url"]);
    }

    let t = Temp::new("game-sounds-web");
    let song = t.0.join("sounds");
    assert!(m2(&["new", song.to_str().unwrap(), "--template", "game-sounds"]).status.success());
    let o = m2(&["export", song.to_str().unwrap(), "--web", t.0.join("web").to_str().unwrap()]);
    assert!(o.status.success(), "{}", said(&o));
    for wav in &wavs {
        let name = wav.file_name().unwrap().to_string_lossy();
        assert!(
            said(&o).contains(&format!("assets/{name}: ")) && !said(&o).contains(&format!("assets/{name}: no licence")),
            "{name}: {}",
            said(&o)
        );
    }
}

// GAME-71: each sound has a stretch of the timeline of its own, after the sound before, and the
// bank's song.ts says so and where a new take goes.
#[test]
fn each_sound_has_a_stretch_of_its_own() {
    let mut spans: Vec<(f64, f64, String)> = vec![];
    for e in std::fs::read_dir(template().join("data")).unwrap().flatten().filter(|e| e.path().is_dir()) {
        let key = e.file_name().to_string_lossy().into_owned();
        let (mut first, mut end) = (f64::MAX, 0.0f64);
        for f in std::fs::read_dir(e.path()).unwrap().flatten() {
            let lane: Value = serde_json::from_str(&std::fs::read_to_string(f.path()).unwrap()).unwrap();
            for c in lane["clips"].as_array().unwrap() {
                let (start, length) = (c["start"].as_f64().unwrap(), c["length"].as_f64().unwrap());
                (first, end) = (first.min(start), end.max(start + length));
            }
        }
        spans.push((first, end, key));
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(spans.len(), 12);
    for w in spans.windows(2) {
        assert!(w[0].1 <= w[1].0, "{} ({}-{}) overlaps {} ({}-{})", w[0].2, w[0].0, w[0].1, w[1].2, w[1].0, w[1].1);
    }
    let code = std::fs::read_to_string(template().join("song.ts")).unwrap();
    assert!(!code.contains("in a bar of its own"), "the click and the hover share bar 1:\n{code}");
    for words in ["a stretch of the timeline of its own", "A new take goes", "after the last sound"] {
        assert!(code.contains(words), "song.ts doesn't say {words}:\n{code}");
    }
}
