//! AGENT-15: `m2 agents [<folder>]` writes music2's block, between `<!-- BEGIN:music2 -->` and
//! `<!-- END:music2 -->`, into a game's `AGENTS.md`, or its `CLAUDE.md` when it has only that; it
//! keeps every other byte, changes nothing on a second run, writes nothing else, and refuses in
//! words. AGENT-16: the block is `templates/game-agents.md`, at most 8 KB.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;

const BEGIN: &str = "<!-- BEGIN:music2 -->";
const END: &str = "<!-- END:music2 -->";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A scratch folder: `home` for m2's HOME, `game` for the project. Removed after.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("m2-agents-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("home")).unwrap();
        std::fs::create_dir_all(dir.join("game")).unwrap();
        std::fs::write(dir.join("game/package.json"), "{ \"name\": \"game\", \"private\": true }\n").unwrap();
        Self(dir)
    }

    fn game(&self) -> PathBuf {
        self.0.join("game")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.game().join(name)
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.file(name)).unwrap()
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.file(name), text).unwrap();
    }

    /// `m2 <args>`, run in `dir`.
    fn m2_at(&self, dir: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_m2"))
            .current_dir(dir)
            .env("HOME", self.0.join("home"))
            .env("M2_AUDIO", "none")
            .env("M2_MIDI", "none")
            .env("M2_REGISTRY", "none")
            .args(args)
            .output()
            .unwrap()
    }

    /// `m2 agents <game>`: what it said on stdout and stderr, which must be a success.
    fn agents(&self) -> (String, String) {
        let out = self.m2_at(&self.0, &["agents", self.game().to_str().unwrap()]);
        let (said, warned) = (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap());
        assert!(out.status.success(), "m2 agents failed:\n{said}{warned}");
        (said, warned)
    }

    /// `m2 agents <game>` refused: its words, once it exited 1.
    fn refused(&self) -> String {
        let out = self.m2_at(&self.0, &["agents", self.game().to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        String::from_utf8(out.stderr).unwrap()
    }

    /// The names in the game's folder, sorted.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> =
            std::fs::read_dir(self.game()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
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

/// music2's block as `m2 agents` writes it: the template between the two marker lines.
fn block() -> String {
    let text = std::fs::read_to_string(root().join("templates/game-agents.md")).unwrap();
    assert!(text.ends_with('\n') && !text.contains(BEGIN) && !text.contains(END));
    format!("{BEGIN}\n{text}{END}\n")
}

// AGENT-16: the block is one committed file, at most 8 KB with its markers, and m2 writes exactly it.
#[test]
fn the_block_is_one_file_and_at_most_8_kb() {
    let b = block();
    assert!(b.len() <= 8192, "music2's block is {} bytes: AGENT-16 allows 8,192", b.len());
    let s = Scratch::new("size");
    s.agents();
    assert_eq!(s.read("AGENTS.md"), b);
}

// AGENT-15: a project with neither file gets a new AGENTS.md holding the block alone, and nothing else.
#[test]
fn a_project_without_one_gets_a_new_agents_md() {
    let s = Scratch::new("new");
    let (said, _) = s.agents();
    assert_eq!(s.read("AGENTS.md"), block());
    assert_eq!(s.names(), ["AGENTS.md", "package.json"], "m2 agents wrote only AGENTS.md");
    assert!(said.contains("made") && said.contains("AGENTS.md"), "{said}");
    // The folder is `.` unless given.
    let s = Scratch::new("here");
    let out = s.m2_at(&s.game(), &["agents"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(s.read("AGENTS.md"), block());
}

// AGENT-15: a file without the block gets it at its end, after a blank line; every byte before it kept.
#[test]
fn a_file_without_the_block_gets_it_at_its_end() {
    for (before, sep) in [("# My game\n\nUse tabs.\n", "\n"), ("# My game\n\nUse tabs.", "\n\n"), ("", "")] {
        let s = Scratch::new("end");
        s.write("AGENTS.md", before);
        let (said, _) = s.agents();
        assert_eq!(s.read("AGENTS.md"), format!("{before}{sep}{}", block()), "{before:?}");
        assert!(said.contains("added"), "{said}");
    }
}

// AGENT-15: a block already there is replaced in place, from its BEGIN line to its END line, and
// every other byte is kept.
#[test]
fn the_block_is_updated_in_place_and_the_rest_kept() {
    let s = Scratch::new("update");
    let before = "# My game\r\n\r\nUse tabs.\r\n\r\n";
    let after = "\n## Our own rules\n\nNo semicolons.";
    s.write("AGENTS.md", &format!("{before}{BEGIN}\nAn older block.\nIt said less.\n{END}\n{after}"));
    let (said, _) = s.agents();
    assert_eq!(s.read("AGENTS.md"), format!("{before}{}{after}", block()));
    assert!(said.contains("updated"), "{said}");
    // Track dogfood-5: and where to read what changed (WEB-37's CHANGELOG.md).
    assert!(said.contains("What changed in @music2/web, version by version: node_modules/@music2/web/CHANGELOG.md"), "{said}");
    // An END line with no newline after it, at the file's end, is the block's end too.
    let s = Scratch::new("update-end");
    s.write("AGENTS.md", &format!("{before}{BEGIN}\nold\n{END}"));
    s.agents();
    assert_eq!(s.read("AGENTS.md"), format!("{before}{}", block()));
}

// AGENT-15: a second run changes nothing: the file isn't written, and m2 says the block is up to date.
#[test]
fn a_second_run_changes_nothing() {
    let s = Scratch::new("twice");
    s.write("AGENTS.md", "# My game\n");
    s.agents();
    let first = s.read("AGENTS.md");
    let when = std::fs::metadata(s.file("AGENTS.md")).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let (said, _) = s.agents();
    assert_eq!(s.read("AGENTS.md"), first);
    let again: SystemTime = std::fs::metadata(s.file("AGENTS.md")).unwrap().modified().unwrap();
    assert_eq!(again, when, "the second run wrote AGENTS.md");
    assert!(said.contains("up to date"), "{said}");
}

// AGENT-15: a project with a CLAUDE.md and no AGENTS.md gets the block in CLAUDE.md, as Claude
// Code reads AGENTS.md only where there is no CLAUDE.md.
#[test]
fn claude_md_alone_gets_the_block() {
    let s = Scratch::new("claude");
    s.write("CLAUDE.md", "# My game\n\nRun npm test.\n");
    let (said, warned) = s.agents();
    assert_eq!(s.read("CLAUDE.md"), format!("# My game\n\nRun npm test.\n\n{}", block()));
    assert_eq!(s.names(), ["CLAUDE.md", "package.json"], "no AGENTS.md is made");
    assert!(said.contains("CLAUDE.md"), "{said}");
    assert!(!warned.contains("@AGENTS.md"), "{warned}");
}

// AGENT-15: with both files, the block goes into AGENTS.md, and m2 says when CLAUDE.md doesn't
// import it; a block already in CLAUDE.md is updated there.
#[test]
fn with_both_files_the_block_goes_where_claude_code_reads_it() {
    let s = Scratch::new("both");
    s.write("AGENTS.md", "# Rules\n");
    s.write("CLAUDE.md", "# Claude\n");
    let (_, warned) = s.agents();
    assert_eq!(s.read("AGENTS.md"), format!("# Rules\n\n{}", block()));
    assert_eq!(s.read("CLAUDE.md"), "# Claude\n", "CLAUDE.md is never changed for it");
    assert!(warned.contains("Add the line @AGENTS.md to CLAUDE.md"), "{warned}");

    let s = Scratch::new("both-imported");
    s.write("AGENTS.md", "# Rules\n");
    s.write("CLAUDE.md", "@AGENTS.md\n");
    let (_, warned) = s.agents();
    assert!(!warned.contains("@AGENTS.md"), "{warned}");

    let s = Scratch::new("in-claude");
    s.write("AGENTS.md", "# Rules\n");
    s.write("CLAUDE.md", &format!("# Claude\n\n{BEGIN}\nold\n{END}\n"));
    let (said, _) = s.agents();
    assert_eq!(s.read("CLAUDE.md"), format!("# Claude\n\n{}", block()));
    assert_eq!(s.read("AGENTS.md"), "# Rules\n");
    assert!(said.contains("CLAUDE.md"), "{said}");
}

// AGENT-15: it says when the docs the block names aren't installed yet, and not when they are.
#[test]
fn it_says_when_the_docs_are_not_there_yet() {
    let s = Scratch::new("docs");
    let (_, warned) = s.agents();
    assert!(warned.contains("Run npm install @music2/web here"), "{warned}");
    let s = Scratch::new("docs-there");
    std::fs::create_dir_all(s.file("node_modules/@music2/web/docs")).unwrap();
    let (_, warned) = s.agents();
    assert!(!warned.contains("npm install"), "{warned}");
}

// AGENT-15: refused in words, exit 1, writing nothing: no folder, a song's folder, markers that
// aren't one BEGIN line and one END line after it.
#[test]
fn refusals_say_the_fix_first_and_write_nothing() {
    let s = Scratch::new("refused");
    let out = s.m2_at(&s.0, &["agents", s.0.join("nowhere").to_str().unwrap()]);
    let words = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{words}");
    assert!(words.contains("nowhere") && !s.0.join("nowhere").exists(), "{words}");

    let song = s.0.join("song");
    let made = s.m2_at(&s.0, &["new", song.to_str().unwrap()]);
    assert!(made.status.success(), "{made:?}");
    let agents = std::fs::read_to_string(song.join("AGENTS.md")).unwrap();
    let out = s.m2_at(&s.0, &["agents", song.to_str().unwrap()]);
    let words = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{words}");
    assert!(
        words.contains("Run m2 agents in the game's folder, the one with package.json:") && words.contains("is a music2 song"),
        "{words}"
    );
    assert_eq!(std::fs::read_to_string(song.join("AGENTS.md")).unwrap(), agents, "the song's AGENTS.md is kept");

    for (text, said) in [
        (format!("# Rules\n{BEGIN}\nold\n"), "a BEGIN line with no END line after it"),
        (format!("{BEGIN}\nold\n{END}\n{BEGIN}\nold\n{END}\n"), "a BEGIN line twice"),
        (format!("# Rules\n{END}\n{BEGIN}\nold\n{END}\n"), "an END line with no BEGIN line before it"),
    ] {
        let s = Scratch::new("markers");
        s.write("AGENTS.md", &text);
        let words = s.refused();
        assert!(
            words.contains("Leave one pair of the lines <!-- BEGIN:music2 --> and <!-- END:music2 --> in") && words.contains(said),
            "{said}: {words}"
        );
        assert_eq!(s.read("AGENTS.md"), text, "nothing written");
        assert_eq!(s.names(), ["AGENTS.md", "package.json"]);
    }
}
