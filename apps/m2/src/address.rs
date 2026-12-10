//! `m2 check-address <url> --from <address>` (GAME-86): what a web page at `--from`, a game, gets
//! when `@music2/web` loads `url` from another site. An agent can't open a browser to see a CORS
//! error, so this asks the server as a browser would: one GET with `Origin`, no preflight (the
//! page's fetch is a GET with no header of its own, for which a browser sends none), no redirect
//! followed (music2 follows none, NET-7), through `m2_editor::fetch` (NET-1). Then it says, in
//! plain words: whether the page may read the answer, and the rule to add when not; the answer;
//! what the file is, by its first bytes; and its size. Then what a game's code needs (track
//! `dogfood-5`): a bundle's parts, stinger tracks, tracks and game values (its `controls.json`,
//! asked next); a plain file's length, and a WAV's or a FLAC's loudness as `m2 listen` measures a
//! file (AGENT-33); and when no player could load it at all: an address on this computer or a
//! private network for a game that isn't, or plain http for an https game. Like `m2 agents`, it
//! needs no song and no app: `main` answers it before anything else starts.

use std::net::IpAddr;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use m2_editor::fetch::{self, Asked};
use serde_json::Value;

/// The most of an answer read: enough to say what a file is, and a bundle's manifest.
const FIRST: usize = 64 << 10;
/// The longest plain file a game loads unless told (GAME-81's `maxSeconds`), and the most bytes such
/// a file can be: 768,000 a second, two channels of 32-bit floats at 96 kHz. A plain file is read
/// whole up to it, to measure it.
const MAX_SECONDS: f64 = 120.0;
const WHOLE: usize = 120 * 768_000;
/// The most of a bundle's `controls.json` read.
const CONTROLS: usize = 4 << 20;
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

/// The host of an `http://` or `https://` address, without its port or brackets, in lower case.
fn host_of(address: &str) -> Option<String> {
    let origin = origin_of(address)?;
    let authority = origin.split_once("://")?.1;
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.rsplit_once(':').filter(|(_, p)| p.chars().all(|c| c.is_ascii_digit())).map_or(authority, |(h, _)| h),
    };
    Some(host.to_string())
}

/// Whether `host` is this computer: what a browser fetches over http with no mixed content.
fn loopback(host: &str) -> bool {
    host == "localhost" || host.ends_with(".localhost") || host.parse::<IpAddr>().is_ok_and(|a| a.is_loopback())
}

/// Whether `host` is this computer or a private network, where each player's browser looks on its
/// own device: loopback, 10/8, 172.16/12, 192.168/16, link-local, the unique local IPv6 addresses
/// (fc00::/7) and the link-local ones (fe80::/10), and a name ending `.local`.
fn nearby(host: &str) -> bool {
    if loopback(host) || host.ends_with(".local") {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => a.is_private() || a.is_link_local() || a.is_unspecified(),
        Ok(IpAddr::V6(a)) => {
            let first = a.segments()[0];
            first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80 || a.is_unspecified()
        }
        Err(_) => false,
    }
}

/// Seconds as words say them: `4`, `2.61`.
fn secs(s: f64) -> String {
    let r = (s * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

/// A file's channels in words.
fn channels(n: u16) -> String {
    match n {
        1 => "mono".into(),
        2 => "stereo".into(),
        n => format!("{n} channels"),
    }
}

/// A plain file's length, `said` as words give it ("4 s", "about 2.6 s"), against the 120 s a game
/// loads unless told (GAME-81).
fn length_words(seconds: f64, said: &str, what: &str) -> String {
    if seconds > MAX_SECONDS {
        let more = seconds.ceil() as u64;
        format!(
            "Its length: {said} ({what}): longer than the {MAX_SECONDS} s a game loads unless told. Give load() or gameAudio() maxSeconds: {more} or more, or cut it."
        )
    } else {
        format!("Its length: {said} ({what}): a game loads a file of up to {MAX_SECONDS} s unless told (maxSeconds).")
    }
}

/// An MP3's length from its frames' headers, never decoded: the samples of each whole frame from
/// the first (past an ID3v2 tag), as `(seconds, rate, channels)`; None with no whole frame.
fn mp3_length(b: &[u8]) -> Option<(f64, u32, u16)> {
    // MPEG-1's bitrates by layer (I, II, III), then MPEG-2 and 2.5's (I; II and III), in kbit/s.
    const ONE: [[u32; 15]; 3] = [
        [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448],
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
        [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
    ];
    const TWO: [[u32; 15]; 2] = [
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256],
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
    ];
    let mut i = 0;
    if b.len() >= 10 && &b[..3] == b"ID3" {
        let size = b[6..10].iter().fold(0usize, |n, &x| (n << 7) | (x & 0x7f) as usize);
        i = 10 + size + if b[5] & 0x10 != 0 { 10 } else { 0 };
    }
    let (mut samples, mut rate, mut ch, mut frames) = (0u64, 0u32, 0u16, 0usize);
    while i + 4 <= b.len() {
        let h = &b[i..i + 4];
        let (version, layer) = ((h[1] >> 3) & 3, (h[1] >> 1) & 3);
        let (bits, at, pad) = ((h[2] >> 4) as usize, ((h[2] >> 2) & 3) as usize, ((h[2] >> 1) & 1) as u32);
        if h[0] != 0xff || h[1] & 0xe0 != 0xe0 || version == 1 || layer == 0 || bits == 0 || bits == 15 || at == 3 {
            // Bytes before the first frame are passed over; after it, a frame's end is the audio's.
            if frames == 0 {
                i += 1;
                continue;
            }
            break;
        }
        let hz = [[11025, 12000, 8000], [0, 0, 0], [22050, 24000, 16000], [44100, 48000, 32000]][version as usize][at];
        let kbps = match (version, layer) {
            (3, l) => ONE[(3 - l) as usize][bits],
            (_, 3) => TWO[0][bits],
            _ => TWO[1][bits],
        };
        let (per, len) = match layer {
            3 => (384, (12 * kbps * 1000 / hz + pad) * 4),
            2 => (1152, 144 * kbps * 1000 / hz + pad),
            _ if version == 3 => (1152, 144 * kbps * 1000 / hz + pad),
            _ => (576, 72 * kbps * 1000 / hz + pad),
        };
        if i + len as usize > b.len() {
            break;
        }
        samples += per;
        frames += 1;
        rate = hz;
        ch = if h[3] >> 6 == 3 { 1 } else { 2 };
        i += len as usize;
    }
    (frames > 0).then(|| (samples as f64 / rate as f64, rate, ch))
}

/// What a bundle offers a game's code, from its manifest and its `controls.json` (`None` when its
/// manifest lists none; `Err` when it didn't come): a line each.
fn offers(m: &Value, controls: Option<Result<Value, String>>) -> Vec<String> {
    let names = |v: &Value, field: &str, keep: &dyn Fn(&Value) -> bool| -> Vec<String> {
        v.as_array().into_iter().flatten().filter(|x| keep(x)).filter_map(|x| x[field].as_str().map(str::to_string)).collect()
    };
    let listed = |n: &[String], none: &str| if n.is_empty() { none.to_string() } else { n.join(", ") };
    let parts = names(&m["parts"], "name", &|_| true);
    let stingers = names(&m["tracks"], "key", &|t| t["stinger"] == true);
    let tracks = names(&m["tracks"], "key", &|t| t["stinger"] != true);
    let mut out = vec![
        format!("Its parts (what to() moves to): {}.", listed(&parts, "none, as it has no markers")),
        format!("Its stinger tracks (what stinger() plays): {}.", listed(&stingers, "none")),
        format!("Its tracks, which are its sounds as a sound bank (what play() plays): {}.", listed(&tracks, "none")),
    ];
    out.push(match controls {
        None => "Its game values (what set() sets by name): not known, as its manifest lists no controls.json.".into(),
        Some(Err(why)) => format!("Its game values (what set() sets by name): not known, as its controls.json didn't come ({why})."),
        Some(Ok(c)) => {
            let values: Vec<String> = c["controls"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| x["origin"]["value"].is_string())
                .filter_map(|x| {
                    let name = x["id"].as_str()?;
                    let range = x["range"].as_array().filter(|r| r.len() == 2).and_then(|r| Some((r[0].as_f64()?, r[1].as_f64()?)));
                    Some(match range {
                        Some((lo, hi)) => format!("{name}, {} to {}", crate::number(lo), crate::number(hi)),
                        None => name.to_string(),
                    })
                })
                .collect();
            format!(
                "Its game values (what set() sets by name): {}.",
                if values.is_empty() { "none".to_string() } else { values.join("; ") }
            )
        }
    });
    out
}

/// What a plain file's bytes measure, when it is a WAV or a FLAC (read whole), or an MP3 (its
/// frames' headers): its length, and a WAV's or a FLAC's loudness as `m2 listen` measures a file.
/// `cut`: it is bigger than a file of 120 s may be, and only that much came.
fn measured(name: &str, b: &[u8], cut: bool) -> Vec<String> {
    let head = &b[..b.len().min(64)];
    let wav_or_flac =
        m2_runtime::decode::kind(head).is_some() || (head.starts_with(b"ID3") && b.windows(4).take(1 << 16).any(|w| w == b"fLaC"));
    let mp3 = !wav_or_flac && matches!(kind(head), Kind::Audio("an MP3 file"));
    if cut && (wav_or_flac || mp3) {
        return vec![format!(
            "It is bigger than a file of {MAX_SECONDS} s can be ({}): a game loads it only with a larger maxSeconds, so its length and loudness aren't read here.",
            size(WHOLE as u64)
        )];
    }
    if wav_or_flac {
        return match m2_runtime::decode::load_bytes(Arc::from(b), Path::new(name)) {
            Ok((h, asset)) => {
                let seconds = h.frames as f64 / h.rate.max(1) as f64;
                let (m, _) = m2_editor::listen::measure(&asset, false);
                let n = |x: Option<f64>| x.map_or_else(|| "—".into(), |x| format!("{:.1}", (x * 10.0).round() / 10.0));
                let loud = if m.silent {
                    "Its loudness, as m2 listen measures a file: silent.".to_string()
                } else {
                    format!(
                        "Its loudness, as m2 listen measures a file: {} LUFS, short-term max {}; true peak {} dBTP; crest {} dB.",
                        n(m.lufs),
                        n(m.lufs_short_max),
                        n(m.true_peak),
                        n(m.crest)
                    )
                };
                vec![length_words(seconds, &format!("{} s", secs(seconds)), &format!("{} Hz, {}", h.rate, channels(h.channels))), loud]
            }
            Err(e) => vec![format!("Its length and loudness aren't read: music2 can't decode it ({e:#}); a browser may.")],
        };
    }
    if mp3 {
        let mut out = vec![];
        match mp3_length(b) {
            Some((s, rate, ch)) => out.push(length_words(s, &format!("about {s:.1} s"), &format!("{rate} Hz, {}", channels(ch)))),
            None => out.push("Its length isn't read: no whole MP3 frame came.".into()),
        }
        out.push("Its loudness isn't measured: music2 has no MP3 decoder. Measure the WAV or FLAC it was made from with m2 listen.".into());
        return out;
    }
    vec!["Its length isn't read here: only a WAV's, a FLAC's and an MP3's are.".into()]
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
    // Plain http for a game served over https: browsers block it (mixed content), besides music2.
    let host = host_of(url);
    let mixed = from.to_ascii_lowercase().starts_with("https://")
        && url.to_ascii_lowercase().starts_with("http://")
        && !host.as_deref().is_some_and(loopback);
    // A plain file is read whole, up to what a file of 120 s may be, to measure it.
    let most = if folder { FIRST } else { WHOLE + 1 };
    let a = fetch::ask_as_page(&asked, &origin, most, WITHIN, &AtomicBool::new(false)).map_err(|e| match mixed {
        true => format!(
            "{e}. A page served over https can't load an http file either: browsers block it (mixed content). Serve the file over https."
        ),
        false => e.to_string(),
    })?;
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

    // An address no player's browser reaches: on this computer or a private network, for a game
    // that isn't there.
    let reach = match (&host, host_of(from)) {
        (Some(h), Some(f)) if nearby(h) && !nearby(&f) => {
            out.push(format!(
                "{} is on this computer or a private network, and a game at {origin} isn't: players' browsers look on their own device, where the file isn't. Put it on a public server.",
                a.host
            ));
            false
        }
        _ => true,
    };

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
                    // What a game's code calls: its controls.json, asked as the manifest was.
                    let controls = files.iter().any(|f| f["path"] == "controls.json").then(|| {
                        fetch::ask_as_page(&format!("{path}controls.json"), &origin, CONTROLS, WITHIN, &AtomicBool::new(false))
                            .map_err(|e| e.to_string())
                            .and_then(|c| match c.status {
                                200..=299 => serde_json::from_slice::<Value>(&c.first).map_err(|_| "it isn't JSON".to_string()),
                                _ => Err(reason(&c)),
                            })
                    });
                    out.extend(offers(&m, controls));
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
            if matches!(kind(&a.first), Kind::Audio(_) | Kind::Some(_)) {
                let name = path.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or("the file");
                out.extend(measured(name, &a.first[..a.first.len().min(WHOLE)], a.first.len() > WHOLE));
            }
        }
    }

    out.push(match (ok && cors && reach, cors) {
        (true, _) => format!("A game at {origin} can load it."),
        (false, false) if reach => format!("A game at {origin} can't load it until its server lets it."),
        _ => format!("A game at {origin} can't load it."),
    });
    Ok((out, ok && cors && reach))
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

    // GAME-86 (track dogfood-5): an address no player's browser reaches is told by its host.
    #[test]
    fn an_address_on_this_computer_or_a_private_network_is_told() {
        assert_eq!(host_of("http://127.0.0.1:9400/roar.mp3").as_deref(), Some("127.0.0.1"));
        assert_eq!(host_of("https://[::1]:8443/x").as_deref(), Some("::1"));
        assert_eq!(host_of("https://Pub-1.R2.dev/level2/").as_deref(), Some("pub-1.r2.dev"));
        for near in [
            "localhost",
            "127.0.0.1",
            "::1",
            "10.0.4.1",
            "172.16.0.1",
            "172.31.255.1",
            "192.168.1.20",
            "169.254.1.1",
            "fd00::1",
            "fe80::1",
            "mac.local",
            "app.localhost",
        ] {
            assert!(nearby(near), "{near}");
        }
        for far in ["studio.github.io", "8.8.8.8", "172.32.0.1", "192.169.1.1", "11.0.0.1", "2001:db8::1", "pub-1.r2.dev"] {
            assert!(!nearby(far), "{far}");
        }
        assert!(loopback("localhost") && loopback("127.0.0.2") && loopback("::1") && !loopback("192.168.1.20"));
    }

    // GAME-86 (track dogfood-5): an MP3's length from its frames, MPEG-1, 2 and 2.5, padded or not,
    // past an ID3v2 tag and bytes before the first frame; a file's length against the 120 s.
    #[test]
    fn an_mp3s_length_is_its_frames_samples() {
        let frames = |header: [u8; 4], len: usize, n: usize| -> Vec<u8> {
            (0..n)
                .flat_map(|_| {
                    let mut f = vec![0u8; len];
                    f[..4].copy_from_slice(&header);
                    f
                })
                .collect()
        };
        // MPEG-1 Layer III, 128 kbit/s, 44.1 kHz: 417 bytes; padded, 418; mono.
        let (s, rate, ch) = mp3_length(&frames([0xff, 0xfb, 0x90, 0xc0], 417, 10)).unwrap();
        assert_eq!((rate, ch), (44_100, 1));
        assert!((s - 11_520.0 / 44_100.0).abs() < 1e-9, "{s}");
        let mut tagged = b"ID3\x04\x00\x00\x00\x00\x00\x03abc\x00\x00".to_vec();
        tagged.extend(frames([0xff, 0xfb, 0x92, 0x00], 418, 3));
        assert_eq!(mp3_length(&tagged).map(|x| x.0 * 44_100.0), Some(3.0 * 1152.0));
        // MPEG-2 Layer III, 64 kbit/s, 24 kHz: 576 samples, 192 bytes.
        let (s, rate, _) = mp3_length(&frames([0xff, 0xf3, 0x84, 0x00], 192, 25)).unwrap();
        assert_eq!(rate, 24_000);
        assert!((s - 0.6).abs() < 1e-9, "{s}");
        // A frame cut short isn't counted; no frame at all is none.
        assert_eq!(mp3_length(&frames([0xff, 0xfb, 0x90, 0x00], 417, 2)[..600]).map(|x| x.0 * 44_100.0), Some(1152.0));
        assert_eq!(mp3_length(b"no frames here"), None);
        assert_eq!(
            length_words(150.2, "150.2 s", "48000 Hz, stereo"),
            "Its length: 150.2 s (48000 Hz, stereo): longer than the 120 s a game loads unless told. Give load() or gameAudio() maxSeconds: 151 or more, or cut it."
        );
        assert_eq!((secs(4.0), secs(2.612), secs(0.5)), ("4".to_string(), "2.61".to_string(), "0.5".to_string()));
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
