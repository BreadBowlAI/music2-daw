//! Sounds and knobs for agents, from the cold test of the docs for agents note (track
//! `ref-sounds`): the sound reference, made from the code (AGENT-36); a sound added by the id
//! `m2 search` prints for it, with the app closed and open (AGENT-37); and every knob of
//! `m2 controls` named as `m2 graph` names it (AGENT-38). Each in a scratch folder, with a HOME of
//! its own (PLAT-7).

mod app;

use std::path::{Path, PathBuf};
use std::process::Output;

use app::{App, Temp, copy, example, said};
use serde_json::Value;

/// `m2 args…` with the tests' home, which holds the packs this tree bundles.
fn run(args: &[&str]) -> Output {
    app::m2_in(&m2_song::pack::test_home(), args, &[])
}

/// [`run`], which must succeed: what it printed.
fn m2(args: &[&str]) -> String {
    let o = run(args);
    assert!(o.status.success(), "m2 {}: {}", args.join(" "), said(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// [`run`], which must be refused: what it said.
fn refused(args: &[&str]) -> String {
    let o = run(args);
    assert!(!o.status.success(), "m2 {} wasn't refused: {}", args.join(" "), said(&o));
    said(&o)
}

/// A copy of example `name` in `t`.
fn song(t: &Temp, name: &str) -> PathBuf {
    let song = t.0.join(name);
    copy(&example(name), &song);
    song
}

fn read(song: &Path, file: &str) -> String {
    std::fs::read_to_string(song.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// Every file of the song under `dir` and its bytes, but music2's own folder.
fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.file_name().is_some_and(|n| n == ".music2") {
                continue;
            }
            if p.is_dir() { stack.push(p) } else { out.push((p.clone(), std::fs::read(&p).unwrap())) }
        }
    }
    out.sort();
    out
}

// ---------------------------------------------------------------- a sound by its id (AGENT-37)

// AGENT-37: the id `m2 search` prints for a sound adds its instrument on a new track with the
// sound's values written in its call, in the order the instrument declares them; it builds, and
// `m2 controls` reads each as written.
#[test]
fn a_sounds_id_from_m2_search_adds_its_instrument_with_its_values() {
    let t = Temp::new("sound-track");
    let song = song(&t, "first-song");
    let dir = song.to_str().unwrap();
    let found = m2(&["search", "electric", "piano", "soft", "--kind", "sound"]);
    let id = found.lines().find(|l| l.starts_with("Soft ")).and_then(|l| l.split_whitespace().last()).expect(&found).to_string();
    assert_eq!(id, "sound:std/@m2/keys:epiano/Soft");
    let out = m2(&["add-track", dir, &id, "--name", "EP"]);
    assert!(out.contains("added EP (Electric Piano, its sound Soft), ID ep, in tracks/ep.ts"), "{out}");
    let file = read(&song, "tracks/ep.ts");
    assert!(file.contains("epiano.vintage(lane.notes(\"notes\"), { bark: 0.15, bell: 0.25, decay: 21, tone: 0.35, depth: 0 })"), "{file}");
    let controls = m2(&["controls", dir]);
    for (slot, value) in [("bark", "0.15"), ("decay", "21"), ("depth", "0")] {
        let line = controls.lines().find(|l| l.starts_with("tracks/ep.ts#") && l.contains(&format!(".{slot} "))).expect(&controls);
        assert!(line.contains(&format!("`{value}`")), "{slot}: {line}");
    }
    // Without --name, the track is named as one playing the instrument is.
    let out = m2(&["add-track", dir, "sound:std/@m2/synths:synth-pluck/Soft"]);
    assert!(out.contains("added Synth pluck (Synth pluck, its sound Soft), ID synth-pluck"), "{out}");
}

// AGENT-37: an effect's sound goes after a call as the effect does, the values its insert writes
// replaced by the sound's; one of yours is found in your Presets folder.
#[test]
fn an_effects_sound_is_added_after_a_call_and_yours_are_found() {
    let t = Temp::new("sound-effect");
    let song = song(&t, "first-song");
    let dir = song.to_str().unwrap();
    let out = m2(&["add-effect", dir, "tracks/keys.ts#1", "sound:std/@m2/effects:delay/Slapback"]);
    assert!(out.contains("tracks/keys.ts:"), "{out}");
    let file = read(&song, "tracks/keys.ts");
    assert!(file.contains("delay(pluck(lane.notes(\"chords\")), { time: 0.09, feedback: 0.1, mix: 0.25 })"), "{file}");

    // Yours: a preset in the Presets folder of this HOME.
    let home = t.0.join("home");
    let presets = home.join("Music/music2/Presets/_m2_keys/epiano");
    std::fs::create_dir_all(&presets).unwrap();
    std::fs::write(
        presets.join("Mine.json"),
        "{\n  \"m2preset\": 1,\n  \"name\": \"Mine\",\n  \"sound\": \"@m2/keys:epiano\",\n  \"values\": {\n    \"gone\": 1,\n    \"tone\": 0.2\n  }\n}\n",
    )
    .unwrap();
    let o = app::m2_in(&home, &["add-track", dir, "sound:yours/@m2/keys:epiano/Mine"], &[]);
    assert!(o.status.success(), "{}", said(&o));
    // A value for a control the instrument hasn't got is left out, as loading leaves it.
    let file = read(&song, "tracks/electric-piano.ts");
    assert!(file.contains("epiano.vintage(lane.notes(\"notes\"), { tone: 0.2 })"), "{file}");
}

// AGENT-37: a sound given to the wrong command, a plugin's, and an id that is no sound are refused
// in words that say what to give instead, and nothing is written.
#[test]
fn a_sound_the_command_cant_add_is_refused_in_words() {
    let t = Temp::new("sound-refused");
    let song = song(&t, "first-song");
    let dir = song.to_str().unwrap();
    let before = tree(&song);
    let said = refused(&["add-effect", dir, "tracks/keys.ts#1", "sound:std/@m2/keys:epiano/Soft"]);
    assert!(said.contains("Soft is a sound of an instrument, Electric Piano: add it on a track of its own with m2 add-track"), "{said}");
    let said = refused(&["add-track", dir, "sound:std/@m2/effects:delay/Slapback"]);
    assert!(said.contains("Slapback is a sound of an effect, Delay: add it after a call with m2 add-effect"), "{said}");
    let said = refused(&["add-track", dir, "sound:std/@m2/keys:epiano/Loud"]);
    assert!(said.contains("Electric Piano has no sound Loud: its sounds are Bark, Classic, Soft and Suitcase"), "{said}");
    let said = refused(&["add-track", dir, "sound:std/@m2/keys:nothing/Soft"]);
    assert!(said.contains("There is no sound sound:std/@m2/keys:nothing/Soft: m2 search --kind sound lists them"), "{said}");
    let said = refused(&["add-track", dir, "sound:yours/clap:org.example.synth/Warm"]);
    assert!(said.contains("A plugin's sound can't be added from m2 yet"), "{said}");
    assert!(tree(&song) == before, "a refused sound wrote into the song");
}

// AGENT-37, AGENT-1: with the app open, a sound added by its id goes through the app, as one undo
// step there, the agent's, which `m2 undo` takes back whole.
#[test]
fn with_the_app_open_a_sound_is_one_undo_step_there() {
    let a = App::open("first-song", |_| {});
    let before = tree(&a.song);
    let o = a.m2(&["add-track", a.dir(), "sound:std/@m2/keys:epiano/Soft", "--name", "EP", "--as", "tester"]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(a.read("tracks/ep.ts").contains("{ bark: 0.15, bell: 0.25, decay: 21, tone: 0.35, depth: 0 }"), "{}", a.read("tracks/ep.ts"));
    let top = a.top();
    assert_eq!((&top["by"], &top["source"]), (&Value::from("tester"), &Value::from("agent")), "{top}");
    let o = a.m2(&["undo", a.dir(), "--as", "tester"]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(tree(&a.song) == before, "undo didn't take the whole sound back in one step");
    let o = a.m2(&["add-effect", a.dir(), "tracks/keys.ts#1", "sound:std/@m2/effects:reverb/Small room", "--as", "tester"]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(a.read("tracks/keys.ts").contains("size: 0.3"), "{}", a.read("tracks/keys.ts"));
    assert_eq!(a.top()["by"], Value::from("tester"));
}

// ---------------------------------------------------------------- every knob named (AGENT-38)

// AGENT-38: each line of `m2 controls` names its knob as `m2 graph` does: a channel's fader written
// `db(-2)`, whose id names no control, says its channel; every other line its module, call and
// knob. The id stays what `m2 set` takes.
#[test]
fn m2_controls_names_every_knob_as_m2_graph_does() {
    let t = Temp::new("controls-named");
    let song = t.0.join("starter");
    let dir = song.to_str().unwrap();
    m2(&["new", dir]);
    let out = m2(&["controls", dir]);
    let line =
        |id: &str| out.lines().find(|l| l.split_whitespace().next() == Some(id)).unwrap_or_else(|| panic!("{id}:\n{out}")).to_string();
    // `hats: { in: hats.out, db: db(-2), pan: 0.3 }`, `{ depth: db(-9) }` and `cutoff: hz(420)`.
    for (id, name) in
        [("song.ts#5/0", "song › mixer › hats.db"), ("song.ts#7/0", "song › duck › depth"), ("tracks/bass.ts#3/0", "bass › bass › cutoff")]
    {
        let l = line(id);
        assert!(l.contains(&format!(" {name} ")), "{id} isn't named {name}: {l}");
    }
    assert!(line("song.ts#3/0.hats.pan").contains(" song › mixer › hats.pan "), "{out}");
    for l in out.lines().skip(1) {
        assert!(l.contains(" › "), "a knob without a name: {l}");
    }
    // Set by its id, as before.
    let said = m2(&["set", dir, "song.ts#5/0", "-4"]);
    assert!(said.contains("`-2` → `-4`"), "{said}");
}

// ---------------------------------------------------------------- the sound reference (AGENT-36)

/// The packages the reference describes: std, and each pack this tree bundles.
fn own_packages() -> Vec<(String, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = vec![("std".to_string(), root.join("std"))];
    for dir in m2_song::pack::bundled(&root.join("packs")) {
        out.push((m2_song::pack::PkgManifest::at(&dir).unwrap().package.name.to_string(), dir));
    }
    out
}

/// The part of `page` from heading `from` to the next heading of its level or higher.
fn part<'a>(page: &'a str, from: &str) -> &'a str {
    let start = page.find(&format!("\n{from}\n")).unwrap_or_else(|| panic!("no heading {from}"));
    let level = from.split(' ').next().unwrap().len();
    let rest = &page[start + 1..];
    let end = rest[1..]
        .match_indices("\n#")
        .find(|(i, _)| rest[i + 2..].split(' ').next().is_some_and(|h| h.chars().all(|c| c == '#') && h.len() <= level))
        .map_or(rest.len(), |(i, _)| i + 1);
    &rest[..end]
}

// AGENT-36: the page starts as a made page does, and holds every instrument, effect and note
// effect `m2 search` finds of music2's own, each in its kind's part, by its id; and every sound,
// by its id.
#[test]
fn the_sound_reference_has_everything_m2_search_finds_of_music2s_own() {
    let page = m2(&["docs", "sound-reference"]);
    assert!(page.starts_with("<!-- Made by `m2 docs sound-reference`"), "{}", &page[..200.min(page.len())]);
    assert!(page.contains("\n# Sound reference\n\n**In short**\n"), "{}", &page[..400.min(page.len())]);
    assert!(page.contains("ci/guide.sh gen"));
    let items: Vec<Value> = serde_json::from_str(&m2(&["search", "--json"])).unwrap();
    let mut counted = 0;
    for i in items.iter().filter(|i| i["own"] == true) {
        let id = i["id"].as_str().unwrap();
        let heading = match i["kind"].as_str().unwrap() {
            "instrument" => "## Instruments",
            "effect" => "## Effects",
            "note-effect" => "## Note effects",
            "sound" => {
                assert!(page.contains(&format!("`{id}`")), "no sound {id}");
                continue;
            }
            _ => continue,
        };
        assert!(part(&page, heading).contains(&format!("\n- Id: `{id}`")), "{id} isn't under {heading}");
        counted += 1;
    }
    assert!(counted > 40, "only {counted} components");
}

// AGENT-36: each component's part has a row for each of its controls and settings, as its
// descriptor declares them, and each sound's row each value its preset sets; the Electric Piano's
// and the Delay's as written.
#[test]
fn the_sound_reference_has_every_knob_and_every_sounds_values() {
    let page = m2(&["docs", "sound-reference"]);
    let catalog = m2_session::describe(&own_packages());
    assert!(catalog.problems.is_empty(), "{:?}", catalog.problems);
    for d in catalog.components.values().filter(|d| d.editor.category.is_some()) {
        if !(d.is_instrument() || d.is_effect() || d.is_note_effect()) {
            continue;
        }
        let at = page.find(&format!("\n- Id: `{}`", d.id)).unwrap_or_else(|| panic!("no {}", d.id));
        let start = page[..at].rfind("\n### ").unwrap();
        let section = &page[start..at + page[at..].find("\n### ").unwrap_or(page.len() - at)];
        for c in &d.controls {
            let name = match &c.each {
                Some(_) => format!("| `{}.<key>.", c.name),
                None => format!("| `{}` |", c.name),
            };
            assert!(section.contains(&name), "{}: no row for {}:\n{section}", d.id, c.name);
        }
        for s in &d.settings {
            assert!(section.contains(&format!("| `{}` |", s.name)), "{}: no row for its setting {}:\n{section}", d.id, s.name);
        }
    }
    let ep = part(&page, "### Electric Piano");
    for row in [
        "\n- Id: `@m2/keys:epiano` (`m2 add-track <song> @m2/keys:epiano`)\n",
        "| `model` | model | choice | tine | tine, reed |",
        "| `decay` | decay | seconds | 19 | 0.5 … 40, log | The time a note takes to die away at middle C: longer low, shorter high. |",
        "| `rate` | tremolo rate | hz | 4.5 | 1 … 10, log | The tremolo: how often it moves and how far (0 is none). |",
        "| `voices` | int | 16 |",
        "| Soft | `sound:std/@m2/keys:epiano/Soft` | bark 0.15, bell 0.25, decay 21, tone 0.35, depth 0 |",
    ] {
        assert!(ep.contains(row), "the Electric Piano's part has no {row}:\n{ep}");
    }
    let delay = part(&page, "### Delay");
    for row in [
        "\n- Id: `@m2/effects:delay` (`m2 add-effect <song> <call> @m2/effects:delay`)\n",
        "| `time` | time | seconds | 0.25 | 0.001 … 2, log |",
        "| Slapback | `sound:std/@m2/effects:delay/Slapback` | time 0.09, feedback 0.1, mix 0.25 |",
    ] {
        assert!(delay.contains(row), "the Delay's part has no {row}:\n{delay}");
    }
}

// ---------------------------------------------------------------- ids a write moved (AGENT-43)

/// The kick's channel level in first-song, which its code leaves out: setting it writes `db(…)`, a
/// call, so the ids of the calls after it in song.ts move (`song.ts#3/0`, the hats' level, becomes
/// `song.ts#4/0`).
const KICK: &str = "song.ts#2/@channels.kick.db";

/// The line `m2` says after a write that moved the ids in song.ts, of the song in `dir`.
fn moved_line(dir: &str) -> String {
    format!("Knob ids in song.ts moved: an id listed before may name another knob now. List them again: m2 controls {dir}")
}

// AGENT-43: a write whose change moved knob ids says so after its own words: the file, and to list
// them again with `m2 controls`, the project as given. A value written where it was moves none and
// says nothing of it. `set` writing a level as a new call, and its undo, with the app closed and
// with it open.
#[test]
fn a_write_that_moves_knob_ids_says_so() {
    let t = Temp::new("moved-ids");
    let song = song(&t, "first-song");
    let dir = song.to_str().unwrap();
    let words = m2(&["set", dir, "song.ts#2/0.hats.pan", "0.45"]);
    assert!(!words.contains("moved"), "a value written where it was moves no id: {words}");
    let words = m2(&["set", dir, KICK, "-3"]);
    assert!(read(&song, "song.ts").contains("db(-3)"), "written as a new call");
    let lines: Vec<&str> = words.lines().collect();
    assert_eq!(lines.len(), 2, "{words}");
    assert!(lines[0].starts_with("song.ts: `kick: kick.out` → `kick: { in: kick.out, db: db(-3) }`"), "its own words first: {words}");
    assert_eq!(lines[1], moved_line(dir));
    let words = m2(&["undo", dir]);
    assert!(words.ends_with(&format!("{}\n", moved_line(dir))), "its undo moves them back: {words}");
    let words = m2(&["tempo", dir, "100"]);
    assert!(!words.contains("moved"), "the tempo is no knob's code: {words}");

    let a = App::open("first-song", |_| {});
    let o = a.m2(&["set", a.dir(), "song.ts#2/0.hats.pan", "0.45", "--as", "tester"]);
    assert!(o.status.success() && !said_out(&o).contains("moved"), "{}", said(&o));
    let o = a.m2(&["set", a.dir(), KICK, "-3", "--as", "tester"]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(said_out(&o).ends_with(&format!("{}\n", moved_line(a.dir()))), "the app open: {}", said(&o));
    let o = a.m2(&["undo", a.dir(), "--as", "tester"]);
    assert!(o.status.success(), "{}", said(&o));
    assert!(said_out(&o).ends_with(&format!("{}\n", moved_line(a.dir()))), "its undo in the app: {}", said(&o));
}

/// What `o` printed on standard output.
fn said_out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
