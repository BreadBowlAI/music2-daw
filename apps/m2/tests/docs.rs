//! AGENT-12: `m2 docs` prints the guide built into this `m2`, the pages made from code are what
//! `m2` makes, a command `m2` doesn't know is refused, and the guide names only commands and
//! routes there are. (The command table's own tests, one table and every flag shown, are in
//! `src/commands.rs`: they read its consts.) FMT-23: `m2 new` gives a song AGENTS.md, naming this
//! `m2`, and CLAUDE.md.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A scratch HOME, removed after.
struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("m2-docs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        writable(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Make everything under `path` writable again, links not followed: `m2 new` installs music2's
/// own packs read-only in the scratch HOME (PACK-6).
fn writable(path: &Path) {
    let Ok(m) = std::fs::symlink_metadata(path) else { return };
    if m.file_type().is_symlink() {
        return;
    }
    let mut p = m.permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    p.set_readonly(false);
    let _ = std::fs::set_permissions(path, p);
    if m.is_dir() {
        for e in std::fs::read_dir(path).into_iter().flatten().flatten() {
            writable(&e.path());
        }
    }
}

fn m2_in(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_m2"))
        .env("HOME", home)
        .env("M2_AUDIO", "none")
        .env("M2_MIDI", "none")
        .env("M2_REGISTRY", "none")
        .args(args)
        .output()
        .unwrap()
}

fn m2(args: &[&str]) -> Output {
    let home = Home::new(&args.join("-").replace(['/', ' '], "_"));
    m2_in(&home.0, args)
}

fn stdout(args: &[&str]) -> String {
    let out = m2(args);
    assert!(out.status.success(), "m2 {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

// AGENT-46: give the agent a way to open what it can and measurements either way.
#[test]
fn wav_previews_are_in_the_agent_instructions() {
    for file in ["skills/music2/SKILL.md", "templates/song-agents.md", "templates/game-song-agents.md", "templates/game-agents.md"] {
        let page = std::fs::read_to_string(root().join(file)).unwrap();
        for word in ["--wav", "--png", "--json", "audio input"] {
            assert!(page.contains(word), "{file} should explain {word}");
        }
        assert!(!page.contains("You can't hear"), "{file}");
    }
}

// AGENT-55: whichever page an agent starts from sends it, before it judges a sound, to the one that
// says how to find out what it can take in and how to work with that.
#[test]
fn every_page_an_agent_starts_from_sends_it_to_how_an_agent_listens() {
    for (file, way) in [
        ("templates/song-agents.md", "`m2 docs agent-listening`"),
        ("templates/game-song-agents.md", "`npx @music2/web docs agent-listening`"),
        ("templates/game-agents.md", "`npx @music2/web docs agent-listening`"),
        ("skills/music2/SKILL.md", "`m2 docs agent-listening`"),
        ("docs/guide/for-agents.md", "](agent-listening.md)"),
        ("docs/guide/listening.md", "](agent-listening.md)"),
    ] {
        let page = std::fs::read_to_string(root().join(file)).unwrap();
        assert!(page.contains(way), "{file} should send an agent to {way}");
    }
    let page = expanded("agent-listening");
    for said in [
        "isn't hearing",
        "isn't seeing",
        "the name of a model",
        "never evidence of how the song sounds",
        "\n### How long a file reaches you whole\n",
        "\n## With sound\n",
        "\n## With pictures and numbers\n",
        "\n## With numbers alone\n",
        "\n## When something fails\n",
        "\n## The loop\n",
    ] {
        assert!(page.contains(said), "docs/guide/agent-listening.md should say {said:?}");
    }
}

/// The lines that follow `heading` on the page for an agent that listens, as they stand.
fn lines_after(heading: &str) -> String {
    let page = expanded("agent-listening");
    let from = page.split_once(&format!("\n{heading}\n")).expect("the page's test has its place").1;
    from.split_once("```bash\n").unwrap().1.split_once("```").unwrap().0.to_string()
}

/// The lines that follow `heading` on the page for an agent that listens, run with this m2 in a
/// scratch `home`, as they stand but for `with` (each once in them, and what it is here): what they
/// said, and the folder of their own that they keep their key in.
fn the_pages_lines(heading: &str, with: &[(&str, &str)], home: &Home) -> (String, PathBuf) {
    let lines = lines_after(heading);
    let lines = with.iter().fold(lines, |lines, (was, now)| {
        assert_eq!(lines.matches(was).count(), 1, "{was:?} is once in:\n{lines}");
        lines.replace(was, now)
    });
    let bin = Path::new(env!("CARGO_BIN_EXE_m2")).parent().unwrap();
    let out = Command::new("bash")
        .args(["-euc", &lines])
        .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()))
        .env("HOME", &home.0)
        .env("TMPDIR", &home.0)
        .env("M2_AUDIO", "none")
        .env("M2_MIDI", "none")
        .env("M2_REGISTRY", "none")
        .current_dir(&home.0)
        .output()
        .unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{said}");
    let check = std::fs::read_dir(&home.0)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.join("key.txt").is_file())
        .expect("the test keeps its key in a folder of its own");
    (said, check)
}

// AGENT-55: the lines of the page's test, run as they stand with this m2. They make five sounds and
// five pictures, each what the key says it is, and nothing said on the way gives an answer away.
#[test]
fn the_pages_own_test_makes_files_that_match_its_key() {
    let home = Home::new("agent-listening");
    let (said, check) = the_pages_lines("## Find out what reaches you", &[], &home);
    assert!(!said.contains("kick") && !said.contains("hats"), "it gives an answer away: {said}");
    let song = check.join("song");
    // What each answer names, made again by itself.
    let made = |track: &str, kind: &str| {
        let file = home.0.join(format!("{track}.{kind}"));
        let out = m2_in(
            &home.0,
            &["listen", song.to_str().unwrap(), "--bars", "1", "--tracks", track, &format!("--{kind}"), file.to_str().unwrap()],
        );
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        std::fs::read(file).unwrap()
    };
    let key = std::fs::read_to_string(check.join("key.txt")).unwrap();
    let answers: Vec<_> = key.lines().map(|l| l.split_once(' ').unwrap()).collect();
    assert_eq!(answers.iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"], "{key}");
    for kind in ["wav", "png"] {
        let (kick, hats) = (made("kick", kind), made("hats", kind));
        assert_ne!(kick, hats);
        if kind == "wav" {
            assert_eq!(kick.len(), hats.len(), "a sound's length gives its answer away");
        }
        for (n, track) in answers.iter().filter(|(n, _)| (n.parse::<u32>().unwrap() > 5) == (kind == "png")) {
            let file = std::fs::read(check.join(format!("files/{n}.{kind}"))).unwrap();
            assert!(file == *if *track == "kick" { &kick } else { &hats }, "{n}.{kind} isn't the {track} the key says");
        }
    }
    assert_eq!(std::fs::read_dir(check.join("files")).unwrap().count(), 10);
    // The two are as far apart as the page says: one low, one high.
    let band = |track: &str, hz: &str| {
        let out = m2_in(&home.0, &["listen", home.0.join(format!("{track}.wav")).to_str().unwrap(), "--json"]);
        let said: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        said["measures"]["bands"][hz].as_f64().unwrap()
    };
    assert!(band("kick", "63") > band("kick", "8000") + 20.0);
    assert!(band("hats", "8000") > band("hats", "63") + 20.0);
}

// AGENT-55 (#319): the lines of the page's test of length, run with this m2. Two files of each
// length, longer and longer, with a kick on every beat and claps in the last bar alone, as many as
// the key says: a file that is left out, or that comes without its end, has no answer. Its two
// longest are left out here: the same lines make them, in four times the work of the others together.
#[test]
fn the_pages_test_of_length_says_if_a_file_came_whole() {
    let home = Home::new("agent-length");
    let lengths = ("for bars in 1 2 4 8 16; do", "for bars in 1 2 4; do");
    let (said, check) = the_pages_lines("### How long a file reaches you whole", &[lengths], &home);
    assert_eq!(said.trim(), check.to_str().unwrap(), "it says where the files are, and nothing else");
    let key = std::fs::read_to_string(check.join("key.txt")).unwrap();
    let answers: Vec<_> = key.lines().map(|l| l.split_once(' ').unwrap()).collect();
    let names = ["1a", "1b", "2a", "2b", "4a", "4b"];
    assert_eq!(answers.iter().map(|(n, _)| *n).collect::<Vec<_>>(), names, "{key}");
    assert_eq!(std::fs::read_dir(check.join("files")).unwrap().count(), names.len());
    let mut sizes = std::collections::BTreeMap::new();
    for (n, claps) in answers {
        let (bars, claps) = (n.trim_end_matches(['a', 'b']).parse::<usize>().unwrap(), claps.parse::<usize>().unwrap());
        assert!((1..=4).contains(&claps), "{key}");
        let at = check.join(format!("files/{n}.wav"));
        let size = std::fs::metadata(&at).unwrap().len();
        assert_eq!(*sizes.entry(bars).or_insert(size), size, "{n}: a file's size gives its answer away");
        let mut wav = hound::WavReader::open(&at).unwrap();
        let rate = f64::from(wav.spec().sample_rate);
        let left: Vec<f64> = wav.samples::<i32>().step_by(2).map(|x| f64::from(x.unwrap()) / f64::from(1 << 23)).collect();
        // The starter song goes at 116 beats a minute, four to a bar.
        let beat = 60.0 / 116.0 * rate;
        assert!((left.len() as f64 - bars as f64 * 4.0 * beat).abs() < 2.0, "{n} isn't {bars} bars long");
        // A clap has far more of the highest sound than a kick: how much each sample differs from the last.
        let high = |b: usize| {
            let from = (b as f64 * beat) as usize;
            left[from..from + (rate * 0.12) as usize].windows(2).map(|x| (x[1] - x[0]).powi(2)).sum::<f64>()
        };
        let heard: Vec<usize> = (0..bars * 4).filter(|b| high(*b) > 2.0).collect();
        let last = bars * 4 - 4;
        assert_eq!(heard, (last..last + claps).collect::<Vec<_>>(), "{n}: the beats with a clap");
        assert!((0..bars * 4).all(|b| high(b) > 0.1), "{n} has a kick on every beat, so its end can be told from silence");
    }
}

/// A program at `path`, for the lines of a page to find in place of the real one.
#[cfg(unix)]
fn stand_in(path: &Path, lines: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, format!("#!/bin/sh\n{lines}")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

// AGENT-55: both tests of the page keep their files in a new folder of the temporary one the agent
// was given, on a Mac too: there `mktemp -d` alone takes the user's own, whatever TMPDIR says. So
// each run says which folder is its own, and to delete that one leaves another run's. The lines run
// as they stand, with stand-ins for a Mac's `mktemp` and, to be quick, for `m2`: the two tests above
// run them with the real ones.
#[cfg(unix)]
#[test]
fn the_pages_tests_keep_their_files_in_the_temporary_folder_they_are_given() {
    let home = Home::new("agent-folders");
    let (tools, users) = (home.0.join("tools"), home.0.join("the user's own"));
    for d in [&tools, &users] {
        std::fs::create_dir(d).unwrap();
    }
    stand_in(
        &tools.join("mktemp"),
        "for a; do case $a in -*) ;; *) command -p mktemp \"$@\"; exit;; esac; done\ncommand -p mktemp \"$@\" \"$USERS/tmp.XXXXXX\"\n",
    );
    stand_in(
        &tools.join("m2"),
        "if [ \"$1\" = new ]; then mkdir -p \"$2/data/kick\" \"$2/data/clap\"; exit; fi\n\
         for a; do case $was in --wav | --png) echo sound > \"$a\";; esac; was=$a; done\n",
    );
    let plain = home.0.join("tmp");
    let spaced = home.0.join("a folder of mine");
    for d in [&plain, &spaced] {
        std::fs::create_dir(d).unwrap();
    }
    let slashed = PathBuf::from(format!("{}/", plain.display()));
    for heading in ["## Find out what reaches you", "### How long a file reaches you whole"] {
        let run = |tmp: Option<&Path>| {
            let mut bash = Command::new("bash");
            bash.args(["-euc", &lines_after(heading)])
                .env("PATH", format!("{}:{}", tools.display(), std::env::var("PATH").unwrap()))
                .env("USERS", &users)
                .env("HOME", &home.0)
                .env_remove("TMPDIR")
                .current_dir(&home.0);
            if let Some(tmp) = tmp {
                bash.env("TMPDIR", tmp);
            }
            let out = bash.output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(String::from_utf8_lossy(&out.stderr), "", "{heading}");
            PathBuf::from(String::from_utf8(out.stdout).unwrap().trim_end())
        };
        // With no TMPDIR it is /tmp, as for every program.
        for (tmp, root) in [
            (Some(plain.as_path()), plain.as_path()),
            (Some(slashed.as_path()), plain.as_path()),
            (Some(spaced.as_path()), spaced.as_path()),
            (None, Path::new("/tmp")),
            (Some(Path::new("")), Path::new("/tmp")),
        ] {
            let (one, other) = (run(tmp), run(tmp));
            let whole = |at: &Path| {
                let key = std::fs::read_to_string(at.join("key.txt")).unwrap_or_default();
                (key.lines().count(), std::fs::read_dir(at.join("files")).map_or(0, Iterator::count)) == (10, 10)
            };
            let (at, both) = (one.parent().map(Path::to_path_buf), whole(&one) && whole(&other));
            // Each removes its own, as the page says, before anything here can fail.
            let removed = std::fs::remove_dir_all(&one).is_ok();
            let left = !one.exists() && whole(&other);
            let _ = std::fs::remove_dir_all(&other);
            assert_eq!(at.as_deref(), Some(root), "{heading} with TMPDIR {tmp:?} worked in {}", one.display());
            assert_ne!(one, other, "{heading}: two runs share a folder");
            assert!(both, "{heading} with TMPDIR {tmp:?}: ten files and ten answers in {} and {}", one.display(), other.display());
            assert!(removed && left, "{heading}: to delete {} touched {}", one.display(), other.display());
        }
        assert_eq!(std::fs::read_dir(&users).unwrap().count(), 0, "{heading} left something in the user's own temporary folder");
    }
}

/// The pages `docs/guide/SUMMARY.md` names, in order: their topics.
fn summary() -> Vec<String> {
    let text = std::fs::read_to_string(root().join("docs/guide/SUMMARY.md")).unwrap();
    text.lines()
        .filter_map(|l| l.split_once("](").map(|(_, rest)| rest.trim_end().trim_end_matches(')').trim_end_matches(".md").to_string()))
        .collect()
}

/// A page of the guide with each whole-line `{{#include}}` filled in, as mdBook shows it.
fn expanded(topic: &str) -> String {
    let path = root().join("docs/guide").join(format!("{topic}.md"));
    let mut out = String::new();
    for line in std::fs::read_to_string(&path).unwrap().split_inclusive('\n') {
        match line.trim().strip_prefix("{{#include ").and_then(|r| r.strip_suffix("}}")) {
            Some(file) => out += &std::fs::read_to_string(path.parent().unwrap().join(file)).unwrap(),
            None => out += line,
        }
    }
    out
}

/// Pages `m2 docs` makes from code rather than the committed copy, and the agents' page, which
/// names this m2.
const MADE: &[&str] = &[
    "commands",
    "routes",
    // AGENT-36.
    "sound-reference",
];

// AGENT-12: a page made from code that differs from the committed one fails, saying how to make
// it again.
#[test]
fn the_pages_made_from_code_are_fresh() {
    for page in MADE {
        let made = stdout(&["docs", page]);
        let committed = std::fs::read_to_string(root().join(format!("docs/guide/{page}.md"))).unwrap();
        assert!(made == committed, "docs/guide/{page}.md isn't what `m2 docs {page}` makes now: run ci/guide.sh gen, and commit the page");
    }
}

// AGENT-12: `m2 docs` lists every page of SUMMARY.md, in its order, with its title.
#[test]
fn m2_docs_lists_every_page_in_the_menus_order() {
    let list = stdout(&["docs"]);
    let listed: Vec<String> =
        list.lines().filter(|l| l.starts_with("  ")).map(|l| l.split_whitespace().next().unwrap().to_string()).collect();
    assert_eq!(listed, summary(), "{list}");
    for topic in summary() {
        let title = expanded(&topic).lines().find_map(|l| l.strip_prefix("# ").map(str::to_string)).unwrap();
        assert!(list.lines().any(|l| l.trim_start().starts_with(&topic) && l.ends_with(&title)), "{topic}: {title}\n{list}");
    }
}

// AGENT-12: each page prints as its Markdown, includes filled in; `all` prints them all, in order.
#[test]
fn each_page_prints_as_its_markdown_with_includes_filled_in() {
    let mut all = vec![];
    for topic in summary() {
        let printed = stdout(&["docs", &topic]);
        if !MADE.contains(&topic.as_str()) && topic != "agents" {
            assert!(printed == expanded(&topic), "m2 docs {topic} isn't docs/guide/{topic}.md with its includes filled in");
        }
        assert!(!printed.contains("{{#"), "m2 docs {topic} prints an mdBook command");
        all.push(printed);
    }
    assert!(stdout(&["docs", "all"]) == all.join("\n"), "m2 docs all isn't every page in the menu's order");
    // A link's own spelling works too.
    assert!(stdout(&["docs", "window.md"]) == expanded("window"));
}

/// templates/song-agents.md as a song made by this m2 gets it: its m2 line naming this m2.
fn agents_md() -> String {
    let me = Path::new(env!("CARGO_BIN_EXE_m2")).canonicalize().unwrap();
    agents_with(&format!("m2 for this song: `{}`", me.display()))
}

/// templates/song-agents.md with `line` as its m2 line.
fn agents_with(line: &str) -> String {
    let template = std::fs::read_to_string(root().join("templates/song-agents.md")).unwrap();
    let lines: Vec<&str> = template.lines().map(|l| if l.starts_with("m2 for this song: ") { line } else { l }).collect();
    assert!(lines.contains(&line), "templates/song-agents.md has no m2 line");
    lines.join("\n") + "\n"
}

// The song's AGENTS.md text is the guide's agents page (the owner's D3); `m2 docs agents` prints
// it as a song this m2 makes gets it, naming this m2 (AGENT-12, FMT-23).
#[test]
fn the_agents_page_is_the_songs_agents_md_naming_this_m2() {
    let template = std::fs::read_to_string(root().join("templates/song-agents.md")).unwrap();
    assert_eq!(expanded("agents"), template);
    assert_eq!(stdout(&["docs", "agents"]), agents_md());
}

// FMT-23: `m2 new` makes a song with AGENTS.md, naming this m2, and CLAUDE.md, which imports it.
#[test]
fn m2_new_gives_the_song_agents_md_and_claude_md() {
    let home = Home::new("new");
    let song = home.0.join("songs/Night drive");
    let out = m2_in(&home.0, &["new", song.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(song.join("AGENTS.md")).unwrap(), agents_md());
    assert_eq!(std::fs::read_to_string(song.join("CLAUDE.md")).unwrap(), "@AGENTS.md\n");
}

// FMT-8, FMT-23: a song that went elsewhere, to an m2 that doesn't know something in it. The m2 says
// so with its own version, leaves the file as it is and plays the rest; and the song's page for agents
// says to keep what m2 doesn't know, and where to look when the m2 it names isn't there.
#[test]
fn a_song_of_another_music2_says_so() {
    let home = Home::new("other");
    let made = home.0.join("made/song");
    let out = m2_in(&home.0, &["new", made.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let song = home.0.join("moved");
    std::fs::rename(&made, &song).unwrap();
    let bass = song.join("data/bass/notes.json");
    let text = std::fs::read_to_string(&bass).unwrap().replacen("\"velocity\"", "\"glow\": [[0, 0], [1, 2]], \"velocity\"", 1);
    assert!(text.contains("glow"));
    std::fs::write(&bass, &text).unwrap();
    for args in [&["check", song.to_str().unwrap()][..], &["clips", song.to_str().unwrap(), "delete", "bass/notes@1.1.1"]] {
        let out = m2_in(&home.0, args);
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), args[0] == "check", "{said}");
        for word in
            ["data/bass/notes.json", concat!("music2 ", env!("CARGO_PKG_VERSION")), "another music2", "keep `glow`", "[lane.invalid]"]
        {
            assert!(said.contains(word), "no {word:?} in: {said}");
        }
        assert_eq!(std::fs::read_to_string(&bass).unwrap(), text, "the file is left as it is");
    }
    let page = std::fs::read_to_string(song.join("AGENTS.md")).unwrap();
    for word in ["another music2", "/Applications/music2.app/Contents/MacOS/m2", "/usr/bin/m2"] {
        assert!(page.contains(word), "no {word:?} in the song's AGENTS.md");
    }
    for file in ["templates/game-song-agents.md", "skills/music2/SKILL.md"] {
        assert!(std::fs::read_to_string(root().join(file)).unwrap().contains("another music2"), "{file}");
    }
}

// FMT-23: an `m2` started by @music2/web's launcher (`npx @music2/web`), which says so in its environment
// (WEB-31), names `npx @music2/web` in a new song's AGENTS.md, not its path inside node_modules, which a
// reinstall moves. Another launcher's word is no launcher's.
#[test]
fn m2_new_from_the_launcher_names_npx_m2() {
    let home = Home::new("npx");
    let made = |launcher: &str, name: &str| {
        let song = home.0.join(name);
        let out = Command::new(env!("CARGO_BIN_EXE_m2"))
            .env("HOME", &home.0)
            .env("M2_AUDIO", "none")
            .env("M2_MIDI", "none")
            .env("M2_REGISTRY", "none")
            .env("M2_LAUNCHER", launcher)
            .args(["new", song.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        std::fs::read_to_string(song.join("AGENTS.md")).unwrap()
    };
    let printed = |launcher: &str, at: &Path| {
        let out = Command::new(env!("CARGO_BIN_EXE_m2"))
            .env("HOME", &home.0)
            .env("M2_LAUNCHER", launcher)
            .current_dir(at)
            .args(["docs", "agents"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    // A game: a folder whose package.json names @music2/web, here among its devDependencies.
    let package = |dir: &str, json: &str| {
        std::fs::create_dir_all(home.0.join(dir)).unwrap();
        std::fs::write(home.0.join(dir).join("package.json"), json).unwrap();
    };
    package("game", r#"{ "name": "game", "private": true, "devDependencies": { "vite": "^6.0.0", "@music2/web": "^0.5.0" } }"#);
    // AGENT-22: a song made in a game, in a folder inside it, gets the game's page, as it is, which
    // names npx @music2/web on its one m2 line; `m2 docs agents` in the game's folders prints the same.
    let npx = made("npm", "game/audio/music");
    let game = std::fs::read_to_string(root().join("templates/game-song-agents.md")).unwrap();
    assert_eq!(npx, game);
    let line = "m2 for this song: `npx @music2/web`, the m2 that @music2/web installed: type `npx @music2/web` where this page says `m2`, in the game's folder or a folder inside it";
    assert_eq!(npx.lines().filter(|l| l.starts_with("m2 for this song: ")).collect::<Vec<_>>(), [line]);
    assert_eq!(printed("npm", &home.0.join("game")), game);
    assert_eq!(printed("npm", &home.0.join("game/audio/music")), game);
    // The launcher alone isn't a game: a song made where no package.json names @music2/web gets
    // FMT-23's page, its m2 line naming npx @music2/web, and so does `m2 docs agents` run there.
    package("site", r#"{ "name": "site", "dependencies": { "music2-web-fan": "1.0.0" }, "description": "not @music2/web" }"#);
    let song_page = agents_with(
        "m2 for this song: `npx @music2/web`, the m2 from npm: type `npx @music2/web` where this page says `m2` (never `npx m2`, an unrelated package)",
    );
    assert_eq!(made("npm", "from-npm"), song_page, "outside any game");
    assert_eq!(made("npm", "site/music"), song_page, "under a package.json that doesn't name @music2/web");
    assert_eq!(printed("npm", &home.0), song_page);
    // Only from the launcher: this m2, run directly in a game, names itself as it always did.
    assert_eq!(made("yarn", "from-yarn"), agents_md());
    assert_eq!(made("yarn", "game/audio/sounds"), agents_md());
}

// AGENT-12: an unknown page is said, exit 1; a command m2 doesn't know is refused, exit 2. Neither
// writes anything, nor does `m2 docs`.
#[test]
fn unknown_pages_and_commands_are_refused_and_nothing_is_written() {
    let home = Home::new("refused");
    let out = m2_in(&home.0, &["docs", "nope"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("there's no page nope: m2 docs lists them"));
    let out = m2_in(&home.0, &["nosuch", "song"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("m2 has no command `nosuch`"), "{out:?}");
    assert!(out.stdout.is_empty());
    // --as or --why put first isn't an unknown command: m2 says where they go (the review's R5).
    for first in ["--as", "--why"] {
        let out = m2_in(&home.0, &[first, "Claude", "set", "song", "id", "1"]);
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(said.contains("--as and --why go at the end, after the command's own arguments"), "{said}");
    }
    for args in [&["docs"][..], &["docs", "all"], &["docs", "commands"]] {
        assert!(m2_in(&home.0, args).status.success());
    }
    let left: Vec<_> = std::fs::read_dir(&home.0).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(left.is_empty(), "m2 docs wrote into HOME: {left:?}");
    // The usage, with no command or asked for.
    for args in [&[][..], &["help"], &["--help"]] {
        let out = m2_in(&home.0, args);
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("  m2 docs [<page> | all]"));
    }
}

// AGENT-12: a word that is a command's second word is refused still, and the refusal says the
// command meant, with the words after it when that command takes them.
#[test]
fn a_commands_second_word_says_the_command() {
    let home = Home::new("second-word");
    for (args, meant) in [
        (&["get", "@m2/grand-piano"][..], "m2 pack get @m2/grand-piano"),
        (&["get", "pack", "@m2/grand-piano@1.0.0"], "m2 pack get @m2/grand-piano@1.0.0"),
        (&["get", "pack"], "m2 pack get"),
        (&["install", "my packs/keys"], "m2 pack install"),
        (&["remove", "@m2/drums"], "m2 pack remove"),
        (&["get", "one", "two"], "m2 pack get"),
        (&["pending"], "m2 registry pending"),
    ] {
        let out = m2_in(&home.0, args);
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {said}");
        let line = format!("error: m2 has no command `{}`: did you mean `{meant}`? m2 alone lists them", args[0]);
        assert!(said.starts_with(&line), "{args:?}: {said}");
        assert!(out.stdout.is_empty(), "{args:?} ran");
    }
    // A word that is no command's says nothing it might have meant.
    let out = m2_in(&home.0, &["nosuch", "@m2/drums"]);
    assert!(!String::from_utf8_lossy(&out.stderr).contains("did you mean"), "{out:?}");
    let left: Vec<_> = std::fs::read_dir(&home.0).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(left.is_empty(), "written into HOME: {left:?}");
}

// PLAT-8: `m2 --version` (or `-V`) says which m2 this is, as a release's check asks it, and needs
// no song, no app and nothing in HOME.
#[test]
fn m2_says_its_version() {
    let home = Home::new("version");
    for flag in ["--version", "-V"] {
        let out = m2_in(&home.0, &[flag]);
        assert!(out.status.success(), "m2 {flag}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(String::from_utf8(out.stdout).unwrap(), format!("m2 {}\n", env!("CARGO_PKG_VERSION")));
    }
    let left: Vec<_> = std::fs::read_dir(&home.0).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(left.is_empty(), "m2 --version wrote into HOME: {left:?}");
    assert!(stdout(&[]).contains("m2 --version"), "the usage says how to ask");
}

/// The words a Markdown text shows as code: its code spans and the lines of its code blocks.
fn code(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut block = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            block = !block;
            continue;
        }
        if block {
            out.push(line.to_string());
        } else {
            out.extend(line.split('`').skip(1).step_by(2).map(String::from));
        }
    }
    out
}

// AGENT-12: the guide names only commands m2 has, and routes the route table has.
#[test]
fn the_guide_names_only_real_commands_and_routes() {
    let commands: BTreeSet<String> = stdout(&["docs", "commands"])
        .lines()
        .filter_map(|l| l.strip_prefix("## m2 ").map(str::to_string))
        // check's other name, and the word that prints the usage.
        .chain(["build".to_string(), "help".to_string()])
        .collect();
    assert!(commands.contains("listen") && commands.contains("docs"), "{commands:?}");
    let routes: serde_json::Value = serde_json::from_str(&stdout(&["routes", "--json"])).unwrap();
    let paths: BTreeSet<String> = routes.as_array().unwrap().iter().map(|r| r["path"].as_str().unwrap().to_string()).collect();
    let mut pages: Vec<(String, String)> = summary().iter().map(|t| (format!("docs/guide/{t}.md"), expanded(t))).collect();
    pages.push(("README.md".into(), std::fs::read_to_string(root().join("README.md")).unwrap()));
    let mut bad = vec![];
    for (file, text) in &pages {
        for c in code(text) {
            let words: Vec<&str> = c.split_whitespace().collect();
            for w in words.windows(2) {
                let program = w[0].rsplit('/').next().unwrap();
                if program == "m2" && w[1].chars().next().is_some_and(|ch| ch.is_ascii_lowercase()) && !commands.contains(w[1]) {
                    bad.push(format!("{file}: `m2 {}`, which is no command", w[1]));
                }
            }
            for (i, _) in c.match_indices("/api/") {
                let path: String = c[i..].chars().take_while(|ch| ch.is_ascii_alphanumeric() || "/-_".contains(*ch)).collect();
                let path = path.trim_end_matches('/');
                if !paths.contains(path) {
                    bad.push(format!("{file}: `{path}`, which the route table hasn't got"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// AGENT-12, the review's R2: the made commands page keeps what the manual's table said, which
// agents parse: m2 watch's lines, m2 focus's fields, m2 routes --json's shape, and what m2 call
// and m2 point say.
#[test]
fn the_commands_page_keeps_what_the_manual_said() {
    let page = stdout(&["docs", "commands"]);
    let section = |name: &str| {
        let start = page.find(&format!("\n## m2 {name}\n")).unwrap_or_else(|| panic!("no m2 {name}"));
        let rest = &page[start + 1..];
        rest[..rest[3..].find("\n## ").map_or(rest.len(), |e| e + 3)].to_string()
    };
    for (name, said) in [
        (
            "watch",
            &[
                "{\"t\":\"watch\",\"session\":…}",
                "`transport`",
                "every quarter second",
                "{\"t\":\"closed\",\"why\":\"app\"}",
                "exits 0",
                "{\"t\":\"closed\",\"why\":\"song\"}",
                "1,024 lines",
                "never takes a message",
            ][..],
        ),
        ("focus", &["`{track, lane, id}`", "`range`", "`pitch`, `start` and `length`", "`seen`", "`comparing`", "`midi`", "null"]),
        ("routes", &["`[{method, path, limit, writes, agents, words, example}]`", "`limit` being the largest body"]),
        ("call", &["On standard error it says the undo step a write made", "a body bigger than the route takes"]),
        ("point", &["so does their OK", "saying how many bars it has"]),
    ] {
        let text = section(name);
        for s in said {
            assert!(text.contains(s), "m2 {name} on the commands page doesn't say {s}:\n{text}");
        }
    }
    // Said once: the clips page's json sentence (R3).
    assert_eq!(section("clips").matches("`json` takes any gesture").count(), 1, "{}", section("clips"));
}
