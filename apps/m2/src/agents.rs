//! `m2 agents [<folder>]` (AGENT-15): music2's block written into a game's `AGENTS.md`, or its
//! `CLAUDE.md` when it has only that ([`m2_server::agents`], which writes it). Like `m2 docs`, it
//! needs no song and no app: `main` answers it before anything else starts.

use std::path::PathBuf;
use std::process::ExitCode;

use m2_server::agents::{Did, warnings, write};

/// `m2 agents [<folder>]`, `args[0]` being `agents`.
pub fn command(args: &[String]) -> ExitCode {
    let folder = PathBuf::from(args.get(1).map_or(".", String::as_str));
    match write(&folder) {
        Ok((file, did)) => {
            let at = file.display();
            match did {
                Did::Made => println!("made {at}: music2's block, which tells a coding agent how this game's sound works"),
                Did::Added => println!("added music2's block to the end of {at}"),
                // WEB-37: where to read what changed, as a block updated means a new version.
                Did::Updated => println!(
                    "updated music2's block in {at}. What changed in @music2/web, version by version: node_modules/@music2/web/CHANGELOG.md"
                ),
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
