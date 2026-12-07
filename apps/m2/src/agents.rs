//! `m2 agents [<folder>]` (AGENT-15): music2's block, what a coding agent needs to know of
//! `@music2/web` and where its docs are, written into a game's `AGENTS.md` (or its `CLAUDE.md`,
//! when it has only that) between `<!-- BEGIN:music2 -->` and `<!-- END:music2 -->`. It keeps every
//! other byte, writes nothing when the block is already this one, and writes no other file. The
//! block's text is one committed file, `templates/game-agents.md` (AGENT-16). Like `m2 docs`, it
//! needs no song and no app: `main` answers it before anything else starts.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The line that starts the block.
pub const BEGIN: &str = "<!-- BEGIN:music2 -->";
/// The line that ends it.
pub const END: &str = "<!-- END:music2 -->";
/// The block's text (AGENT-16), built into this `m2`.
const TEXT: &str = include_str!("../../../templates/game-agents.md");
/// The files an agent reads first, in the order the block looks for itself in them.
const FILES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];

/// music2's block, as it is written: its text between the two marker lines.
pub fn block() -> String {
    format!("{BEGIN}\n{TEXT}{END}\n")
}

/// What `m2 agents` did to its file.
#[derive(Debug, PartialEq)]
pub enum Did {
    /// A new file, the block alone.
    Made,
    /// The block at the end of a file that hadn't got it.
    Added,
    /// The block in its file replaced.
    Updated,
    /// The block was this one already: nothing written.
    Same,
}

/// `m2 agents [<folder>]`, `args[0]` being `agents`.
pub fn command(args: &[String]) -> ExitCode {
    let folder = PathBuf::from(args.get(1).map_or(".", String::as_str));
    match write(&folder) {
        Ok((file, did)) => {
            let at = file.display();
            match did {
                Did::Made => println!("made {at}: music2's block, which tells a coding agent how this game's sound works"),
                Did::Added => println!("added music2's block to the end of {at}"),
                Did::Updated => println!("updated music2's block in {at}"),
                Did::Same => println!("music2's block in {at} is up to date: nothing written"),
            }
            for w in warnings(&folder, &file) {
                eprintln!("warning: {w}");
            }
            ExitCode::SUCCESS
        }
        Err(words) => {
            eprintln!("error: {words}");
            ExitCode::FAILURE
        }
    }
}

/// The block written into the project in `folder`: the file, and what was done to it. Refused in
/// words, the fix first, before anything is written.
pub fn write(folder: &Path) -> Result<(PathBuf, Did), String> {
    if !folder.is_dir() {
        return Err(format!("Give m2 agents the game's folder, the one with package.json: there's no folder {}.", folder.display()));
    }
    if folder.join("music2.toml").is_file() {
        return Err(format!(
            "Run m2 agents in the game's folder, the one with package.json: {} is a music2 song, which has an AGENTS.md of its own (m2 new wrote it).",
            folder.display()
        ));
    }
    // Each of the two files that is there, its text and where the block is in it: every one is
    // read and its markers checked before anything is written.
    let mut there = vec![];
    for name in FILES {
        let path = folder.join(name);
        if !path.exists() {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("Couldn't read {}: {e}.", path.display()))?;
        let at = place(&text).map_err(|what| {
            format!(
                "Leave one pair of the lines {BEGIN} and {END} in {}, or delete them, then run m2 agents again: it has {what}.",
                path.display()
            )
        })?;
        there.push((name, path, text, at));
    }
    let new = block();
    // The file that holds the block; else AGENTS.md, else CLAUDE.md, when there; else a new AGENTS.md.
    let pick = there.iter().position(|t| t.3.is_some()).or_else(|| (!there.is_empty()).then_some(0));
    let Some(i) = pick else {
        let path = folder.join(FILES[0]);
        std::fs::write(&path, &new).map_err(|e| format!("Couldn't write {}: {e}.", path.display()))?;
        return Ok((path, Did::Made));
    };
    let (_, path, text, at) = &there[i];
    let (out, did) = match at {
        Some(range) => (splice(text, range.clone(), &new), Did::Updated),
        None if text.is_empty() => (new, Did::Added),
        None if text.ends_with('\n') => (format!("{text}\n{new}"), Did::Added),
        None => (format!("{text}\n\n{new}"), Did::Added),
    };
    if out == *text {
        return Ok((path.clone(), Did::Same));
    }
    std::fs::write(path, &out).map_err(|e| format!("Couldn't write {}: {e}.", path.display()))?;
    Ok((path.clone(), did))
}

/// Where the block is in `text`: the bytes from its BEGIN line's start to its END line's end (its
/// line break too), or None when it has neither line. Refused, in words that say what is wrong,
/// unless its marker lines are one BEGIN and, after it, one END.
pub fn place(text: &str) -> Result<Option<std::ops::Range<usize>>, &'static str> {
    let (mut begin, mut end) = (None, None);
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        match line.trim() {
            BEGIN if begin.is_some() => return Err("a BEGIN line twice"),
            BEGIN => begin = Some(at),
            END if begin.is_none() => return Err("an END line with no BEGIN line before it"),
            END if end.is_some() => return Err("an END line twice"),
            END => end = Some(at + line.len()),
            _ => {}
        }
        at += line.len();
    }
    match (begin, end) {
        (None, _) => Ok(None),
        (Some(_), None) => Err("a BEGIN line with no END line after it"),
        (Some(b), Some(e)) => Ok(Some(b..e)),
    }
}

/// `text` with the bytes `range` replaced by `with`.
pub fn splice(text: &str, range: std::ops::Range<usize>, with: &str) -> String {
    format!("{}{with}{}", &text[..range.start], &text[range.end..])
}

/// What `m2 agents` says beside what it did, and changes nothing for: that Claude Code won't read
/// the block, and that the docs it names aren't installed yet.
fn warnings(folder: &Path, file: &Path) -> Vec<String> {
    let mut out = vec![];
    let claude = folder.join(FILES[1]);
    if file.file_name().is_some_and(|n| n == FILES[0])
        && let Ok(text) = std::fs::read_to_string(&claude)
        && !text.lines().any(|l| l.trim() == "@AGENTS.md")
    {
        out.push("Add the line @AGENTS.md to CLAUDE.md: Claude Code reads AGENTS.md only through it, where both are.".into());
    }
    if !folder.join("node_modules/@music2/web/docs").is_dir() {
        out.push("Run npm install @music2/web here: the block names docs in node_modules/@music2/web/docs/, which come with it.".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // AGENT-15: the block's lines are found by their text alone, spaces and a CR around them
    // allowed; any other mix of markers is refused.
    #[test]
    fn the_markers_are_one_begin_line_then_one_end_line() {
        assert_eq!(place("# Rules\n"), Ok(None));
        let text = format!("a\n  {BEGIN}\r\nold\n{END}\nb");
        let r = place(&text).unwrap().unwrap();
        assert_eq!(&text[r.clone()], format!("  {BEGIN}\r\nold\n{END}\n"));
        assert_eq!(splice(&text, r, "X\n"), "a\nX\nb");
        // A marker written inside a line is no marker.
        assert_eq!(place(&format!("say {BEGIN} here\n")), Ok(None));
        assert_eq!(place(&format!("{BEGIN}\n{END}\n{END}\n")), Err("an END line twice"));
    }

    // AGENT-16: the block's text holds no marker line of its own, and ends its last line.
    #[test]
    fn the_text_has_no_marker_and_ends_its_line() {
        assert!(TEXT.ends_with('\n'));
        assert_eq!(place(TEXT), Ok(None));
        assert_eq!(place(&block()), Ok(Some(0..block().len())));
    }
}
