//! `m2 check-address <url> --from <address>` (GAME-86): what a web page at `--from`, a game, gets
//! when `@music2/web` loads `url` from another site. An agent can't open a browser to see a CORS
//! error, so this asks the server as a browser would: one GET with `Origin`, no preflight (the
//! page's fetch is a GET with no header of its own, for which a browser sends none), no redirect
//! followed (music2 follows none, NET-7), through `m2_editor::fetch` (NET-1). Then it says, in
//! plain words: whether the page may read the answer, and the rule to add when not; the answer;
//! what the file is, by its first bytes; and its size. Like `m2 agents`, it needs no song and no
//! app: `main` answers it before anything else starts.

use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use m2_editor::fetch::{self, Asked};

/// The most of an answer read: enough to say what a file is, and a bundle's manifest.
const FIRST: usize = 64 << 10;
/// The longest it waits for the whole of it.
const WITHIN: Duration = Duration::from_secs(60);

/// `m2 check-address <url> --from <address>`, `args[0]` being `check-address`.
pub fn command(args: &[String]) -> ExitCode {
    let url = crate::words::places(args).into_iter().next().unwrap_or_default();
    let from = crate::words::value(args, "--from").unwrap_or_default();
    match check(&url, &from) {
        Ok((lines, ok)) => {
            for line in lines {
                println!("{line}");
            }
            if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(words) => {
            eprintln!("error: {words}");
            ExitCode::FAILURE
        }
    }
}

/// The origin of a web address, as a browser sends it in `Origin`: its scheme and host in lower
/// case, and its port unless it is the scheme's own (`https://mygame.com`); none when it isn't an
/// `http://` or `https://` address.
fn origin_of(address: &str) -> Option<String> {
    let (scheme, rest) = address.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("").to_ascii_lowercase();
    if host.is_empty() || host.starts_with(':') {
        return None;
    }
    let host = match (scheme.as_str(), host.rsplit_once(':')) {
        ("https", Some((h, "443"))) | ("http", Some((h, "80"))) => h.to_string(),
        _ => host,
    };
    Some(format!("{scheme}://{host}"))
}

/// A size in words, as `m2 export` and `@music2/web` say it: `14 bytes`, `393 KB`, `1.8 MB`.
fn size(b: u64) -> String {
    if b < 1000 {
        return format!("{b} bytes");
    }
    if b < 1_000_000 {
        return format!("{} KB", (b as f64 / 1000.0).round());
    }
    let mb = format!("{:.1}", b as f64 / 1e6);
    format!("{} MB", mb.strip_suffix(".0").unwrap_or(&mb))
}

/// What a file's first bytes say it is: its words, and whether a game plays it.
enum Kind {
    Audio(&'static str),
    /// Audio that not every browser plays.
    Some(&'static str),
    Page,
    Unknown,
}

fn kind(b: &[u8]) -> Kind {
    let at = |i: usize, s: &[u8]| b.get(i..i + s.len()) == Some(s);
    let start = b.iter().position(|c| !c.is_ascii_whitespace() && *c != 0xef && *c != 0xbb && *c != 0xbf);
    if at(0, b"ID3") || (b.len() > 1 && b[0] == 0xff && b[1] & 0xe0 == 0xe0 && (b[1] >> 1) & 3 != 0) {
        Kind::Audio("an MP3 file")
    } else if b.len() > 1 && b[0] == 0xff && b[1] & 0xf6 == 0xf0 {
        Kind::Audio("an AAC file")
    } else if at(0, b"RIFF") && at(8, b"WAVE") {
        Kind::Audio("a WAV file")
    } else if at(4, b"ftyp") {
        Kind::Audio("an M4A (MP4) file")
    } else if at(0, b"fLaC") {
        Kind::Audio("a FLAC file")
    } else if at(0, b"OggS") {
        Kind::Some("an Ogg file")
    } else if start.is_some_and(|i| b[i] == b'<') {
        Kind::Page
    } else {
        Kind::Unknown
    }
}

/// The words for `url` asked from `from`, and whether a game there can load it; or why it couldn't
/// be asked.
fn check(url: &str, from: &str) -> Result<(Vec<String>, bool), String> {
    let origin = origin_of(from)
        .ok_or_else(|| format!("--from takes the game's address, https:// or http://, such as https://mygame.com: not {from}."))?;
    // A bundle's folder: its manifest says what it is.
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let folder = path.ends_with('/');
    let asked = if folder { format!("{path}m2web.json") } else { url.to_string() };
    let a = fetch::ask_as_page(&asked, &origin, FIRST, WITHIN, &AtomicBool::new(false)).map_err(|e| e.to_string())?;
    let mut out = vec![];
    let mut ok = true;

    // The answer.
    let reason = |a: &Asked| if a.reason.is_empty() { a.status.to_string() } else { format!("{} {}", a.status, a.reason) };
    match a.status {
        200..=299 => out.push(format!("{} answered {}.", a.host, reason(&a))),
        300..=399 => {
            ok = false;
            let to = a
                .header("location")
                .first()
                .map(|l| origin_of(l).map_or_else(|| a.host.clone(), |o| o.split_once("://").map_or(o.clone(), |(_, h)| h.to_string())));
            out.push(format!(
                "{} answered {}: it sends the file elsewhere (a redirect, to {}), and music2 fetches only from the address it is given. Give it the address the server sends it to.",
                a.host,
                reason(&a),
                to.unwrap_or_else(|| "nowhere it says".into())
            ));
        }
        404 | 410 => {
            ok = false;
            out.push(format!("{} answered {}: it hasn't that file. Check the address.", a.host, reason(&a)));
        }
        401 | 403 => {
            ok = false;
            out.push(format!(
                "{} answered {}: it won't give that file to a page. A private file takes a signed address (R2's and S3's presigned URLs).",
                a.host,
                reason(&a)
            ));
        }
        _ => {
            ok = false;
            out.push(format!("{} answered {}, not the file.", a.host, reason(&a)));
        }
    }

    // CORS: what the browser checks of the answer before the page may read it.
    let same = origin_of(url).is_some_and(|o| o == origin);
    let allows = a.header("access-control-allow-origin");
    let cors = if same {
        out.push(format!("It is on the game's own site ({origin}): a page there reads it with no CORS rule."));
        true
    } else {
        let refused = match allows.as_slice() {
            [] => Some("its server sends no Access-Control-Allow-Origin, so the browser stops the page reading it (CORS)".to_string()),
            [one] => {
                let v = one.trim();
                if v == "*" {
                    out.push(format!("A page at {origin} may read it: its server lets any site read it (Access-Control-Allow-Origin: *)."));
                    None
                } else if v == origin {
                    out.push(format!("A page at {origin} may read it: its server lets {origin} read it."));
                    None
                } else if v.contains([',', ' ']) {
                    Some(format!(
                        "its server names more than one site in Access-Control-Allow-Origin ({v}), and a browser takes only one: * or the game's own"
                    ))
                } else {
                    Some(format!("its server lets only {v} read it (Access-Control-Allow-Origin: {v})"))
                }
            }
            _ => Some("its server sends Access-Control-Allow-Origin twice, and a browser takes only one".to_string()),
        };
        match refused {
            None => true,
            Some(why) => {
                out.push(format!("A page at {origin} may not read it: {why}."));
                out.push(format!("Add a CORS rule that lets {origin} read it (GET):"));
                out.push("  on R2, in the bucket's Settings ▸ CORS policy, and on S3, in the bucket's Permissions ▸ Cross-origin resource sharing (CORS):".into());
                out.push(format!(r#"    [{{ "AllowedOrigins": ["{origin}"], "AllowedMethods": ["GET"] }}]"#));
                out.push(format!("  on a plain server, send this header with each file: Access-Control-Allow-Origin: {origin}"));
                false
            }
        }
    };

    // What it is, and its size: only of an answer that is the file.
    if (200..300).contains(&a.status) {
        let ty = a.header("content-type").first().map_or_else(|| "no Content-Type".to_string(), |t| format!("Content-Type: {t}"));
        if folder {
            match serde_json::from_slice::<serde_json::Value>(&a.first)
                .ok()
                .filter(|m| m.get("format").is_some() && m.get("files").is_some())
            {
                Some(m) => {
                    let files = m["files"].as_array().map_or(&[][..], |f| f.as_slice());
                    let bytes = a.first.len() as u64 + files.iter().filter_map(|f| f["size"].as_u64()).sum::<u64>();
                    let name = m["song"]["name"].as_str().unwrap_or("with no name");
                    out.push(format!("It is a music2 web bundle: the song \"{name}\", {} files, {} in all.", files.len(), size(bytes)));
                    out.push("Its files come from the same server, so the same CORS rule lets the page read them.".into());
                }
                None => {
                    ok = false;
                    out.push(format!("Its m2web.json isn't a music2 web bundle's manifest ({ty}): check the address, a folder that m2 export --web wrote."));
                }
            }
        } else {
            match kind(&a.first) {
                Kind::Audio(what) => out.push(format!("It is {what} ({ty}).")),
                Kind::Some(what) => out.push(format!(
                    "It is {what} ({ty}): not every browser plays it (an iPhone may not). An MP3, M4A or WAV file plays everywhere."
                )),
                Kind::Page => {
                    ok = false;
                    out.push(format!("It is a web page (HTML), not audio ({ty}): a game can't play it. Check the address."));
                }
                Kind::Unknown => {
                    ok = false;
                    out.push(format!(
                        "Its first bytes aren't audio music2 knows ({ty}): a browser may not play it. Make it an MP3, M4A or WAV file."
                    ));
                }
            }
            match a.header("content-length").first().and_then(|l| l.trim().parse::<u64>().ok()) {
                Some(n) => out.push(format!("Its size: {} (Content-Length), so a loading bar counts it from the start.", size(n))),
                None => out.push("Its size isn't said (no Content-Length), so a loading bar counts it only as it comes.".into()),
            }
        }
    }

    out.push(match (ok && cors, cors) {
        (true, _) => format!("A game at {origin} can load it."),
        (false, false) => format!("A game at {origin} can't load it until its server lets it."),
        (false, true) => format!("A game at {origin} can't load it."),
    });
    Ok((out, ok && cors))
}

#[cfg(test)]
mod tests {
    use super::*;

    // GAME-86: an origin as a browser sends it.
    #[test]
    fn an_origin_is_a_scheme_and_a_host() {
        assert_eq!(origin_of("https://MyGame.com/play/index.html?x=1").as_deref(), Some("https://mygame.com"));
        assert_eq!(origin_of("https://mygame.com:443/").as_deref(), Some("https://mygame.com"));
        assert_eq!(origin_of("http://127.0.0.1:5173").as_deref(), Some("http://127.0.0.1:5173"));
        assert_eq!(origin_of("http://me@game.test/").as_deref(), Some("http://game.test"));
        assert_eq!(origin_of("mygame.com"), None);
        assert_eq!(origin_of("ftp://mygame.com/"), None);
        assert_eq!(origin_of("https://"), None);
    }

    #[test]
    fn a_files_first_bytes_say_what_it_is() {
        let said = |b: &[u8]| match kind(b) {
            Kind::Audio(w) | Kind::Some(w) => w,
            Kind::Page => "page",
            Kind::Unknown => "unknown",
        };
        assert_eq!(said(b"ID3\x04"), "an MP3 file");
        assert_eq!(said(b"\xff\xfb\x90\x64"), "an MP3 file");
        assert_eq!(said(b"\xff\xf1\x50\x80"), "an AAC file");
        assert_eq!(said(b"RIFF\x00\x00\x00\x00WAVEfmt "), "a WAV file");
        assert_eq!(said(b"\x00\x00\x00\x20ftypM4A "), "an M4A (MP4) file");
        assert_eq!(said(b"OggS\x00"), "an Ogg file");
        assert_eq!(said(b"\xef\xbb\xbf  <!doctype html>"), "page");
        assert_eq!(said(b"hello"), "unknown");
        assert_eq!(size(14), "14 bytes");
        assert_eq!(size(393_420), "393 KB");
        assert_eq!(size(1_800_000), "1.8 MB");
        assert_eq!(size(2_000_000), "2 MB");
    }
}
