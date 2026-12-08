//! `m2`'s words in a game (AGENT-26): started by `@music2/web`'s launcher (`M2_LAUNCHER=npm`,
//! WEB-31), every line it prints names a command as a game types it, `npx @music2/web <command>`,
//! where it would say `m2 <command>`. Made here, in one place: `main.rs`'s `print!`, `println!`,
//! `eprint!` and `eprintln!` pass each line through [`said`], so every hint, error and usage of
//! `m2` and of the crates whose words it prints is right, the ones yet to be written too. `m2 docs`
//! prints the guide as written, with `std`'s own macros.

use std::borrow::Cow;
use std::sync::OnceLock;

/// What a game types for `m2`.
const NPX: &str = "npx @music2/web";

/// Whether `m2` was started by `@music2/web`'s launcher, read once.
fn in_a_game() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(m2_server::resources::by_npm)
}

/// `text` as `m2` prints it: in a game, each `m2 <command>` made `npx @music2/web <command>`.
pub fn said(text: &str) -> Cow<'_, str> {
    if in_a_game() && text.contains("m2 ") { Cow::Owned(as_npx(text)) } else { Cow::Borrowed(text) }
}

/// Each `m2` in `text` that names a command made `npx @music2/web`: the word `m2` on its own (not
/// `@m2/core`, `m2_web` or `music2`), then a space and a command of the one table (AGENT-12),
/// `<command>`, or `alone`. Every other `m2` stays: `m2 0.4.0`, `m2's`.
pub fn as_npx(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let (mut from, mut last) = (0, 0);
    while let Some(k) = text[from..].find("m2 ") {
        let at = from + k;
        let alone = text[..at].chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || "_-./@~\\".contains(c)));
        let rest = &text[at + 3..];
        let word: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let named = rest.starts_with('<') || word == "alone" || (!word.is_empty() && crate::commands::find(&word).is_some());
        if alone && named {
            out.push_str(&text[last..at]);
            out.push_str(NPX);
            last = at + 2;
        }
        from = at + 3;
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // AGENT-26: each `m2` that names a command, and only those.
    #[test]
    fn each_m2_that_names_a_command_is_npx_music2_web() {
        for (text, now) in [
            ("Delete it with m2 delete-data song assets/door.wav", "Delete it with npx @music2/web delete-data song assets/door.wav"),
            ("usage: m2 listen <project> [--bars 9-16]", "usage: npx @music2/web listen <project> [--bars 9-16]"),
            ("name a command first: m2 <command> … --as <name>", "name a command first: npx @music2/web <command> … --as <name>"),
            (
                "(`m2 markers <song> add <name> <bar>`, or m2 check)",
                "(`npx @music2/web markers <song> add <name> <bar>`, or npx @music2/web check)",
            ),
            ("m2 has no command `frob`: m2 alone lists them", "m2 has no command `frob`: npx @music2/web alone lists them"),
            ("m2 0.4.0", "m2 0.4.0"),
            ("@m2/core 2 and std/m2 check", "@m2/core 2 and std/m2 check"),
            ("music2 check, xm2 check, m2 checks", "music2 check, xm2 check, m2 checks"),
        ] {
            assert_eq!(as_npx(text), now, "{text}");
        }
    }
}
