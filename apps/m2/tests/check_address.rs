//! GAME-86: `m2 check-address <url> --from <address>` asks a server what a page at `--from` gets
//! when `@music2/web` fetches a file from it: one GET with `Origin`, as a browser sends it, no
//! preflight, no redirect followed. It says in words whether the page may read it (CORS), what it
//! is and how big, and the rule to add when not. Against a small server on 127.0.0.1 in each test,
//! which answers by the path asked and keeps each request's head.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The game's address the tests ask from: never fetched, only sent as `Origin`.
const GAME: &str = "http://game.test";

/// An MP3's first bytes: an ID3 tag, then a frame's sync. What a file is, is read from them.
const MP3: &[u8] = b"ID3\x04\x00\x00\x00\x00\x00\x00\xff\xfb\x54\xc4";
const WAV: &[u8] = b"RIFF\x24\x00\x00\x00WAVEfmt \x10\x00\x00\x00";
const PAGE: &[u8] = b"<!doctype html><title>Not found</title>";
const MANIFEST: &str = r#"{"format":1,"music2":"0.4.0","ir":3,"abi":1,"song":{"name":"starter","sample_rate":48000,"seconds":16},"tracks":[],"packs":[],"credits":[],"files":[{"path":"ir.json","size":1000,"sha256":"sha256:0000000000000000000000000000000000000000000000000000000000000000"},{"path":"assets/a.wav","size":392000,"sha256":"sha256:0000000000000000000000000000000000000000000000000000000000000000"}]}"#;

/// The server: each connection's request head is kept, and answered by its path.
struct Server {
    port: u16,
    heads: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn new() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let heads = Arc::new(Mutex::new(vec![]));
        let kept = heads.clone();
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { return };
                let head = head(&mut s);
                kept.lock().unwrap().push(head.clone());
                let path = head.split(' ').nth(1).unwrap_or("/").to_string();
                let _ = s.write_all(&answer(&path, port));
                let _ = s.flush();
            }
        });
        Server { port, heads }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    fn heads(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }
}

/// A request's head, up to its blank line.
fn head(s: &mut TcpStream) -> String {
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut got = vec![];
    let mut b = [0u8; 1];
    while !got.ends_with(b"\r\n\r\n") {
        match s.read(&mut b) {
            Ok(1) => got.push(b[0]),
            _ => break,
        }
    }
    String::from_utf8_lossy(&got).into_owned()
}

/// What the server answers for `path`: by its first folder, the CORS header it sends; by its last
/// name, the file (`/any/unsized/roar.mp3` is roar.mp3 with no Content-Length).
fn answer(path: &str, port: u16) -> Vec<u8> {
    let dir = path.trim_start_matches('/').split('/').next().unwrap_or("");
    let file = path.rsplit('/').next().unwrap_or("");
    let cors: Vec<String> = match dir {
        "any" => vec!["*".into()],
        "game" => vec![GAME.into()],
        "other" => vec!["https://other.example".into()],
        "twice" => vec![GAME.into(), GAME.into()],
        "list" => vec![format!("{GAME}, https://other.example")],
        _ => vec![],
    };
    let mut head = String::new();
    for c in &cors {
        head += &format!("Access-Control-Allow-Origin: {c}\r\n");
    }
    let (status, kind, body): (&str, &str, &[u8]) = match file {
        "roar.mp3" => ("200 OK", "audio/mpeg", MP3),
        "step.wav" => ("200 OK", "audio/wav", WAV),
        "page.html" => ("200 OK", "text/html", PAGE),
        "m2web.json" => ("200 OK", "application/json", MANIFEST.as_bytes()),
        "moved.mp3" => {
            head += &format!("Location: http://127.0.0.1:{port}/any/roar.mp3\r\n");
            ("302 Found", "text/plain", b"")
        }
        _ => ("404 Not Found", "text/plain", b"no such file"),
    };
    let sized = !path.contains("unsized");
    let length = if sized { format!("Content-Length: {}\r\n", body.len()) } else { String::new() };
    let mut out = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\n{length}{head}Connection: close\r\n\r\n").into_bytes();
    out.extend_from_slice(body);
    out
}

fn home() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("m2-check-address-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `m2 check-address <args>`.
fn m2(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_m2"))
        .env("HOME", home())
        .env("M2_AUDIO", "none")
        .env("M2_MIDI", "none")
        .env("M2_REGISTRY", "none")
        .arg("check-address")
        .args(args)
        .output()
        .unwrap()
}

/// What `m2 check-address` said, on stdout and stderr, and its exit status.
fn said(out: &Output) -> (String, i32) {
    (format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)), out.status.code().unwrap_or(-1))
}

// GAME-86: a file any page may read is said so, with its kind and its size; the request was one
// GET with Origin, as a browser sends it, and no preflight.
#[test]
fn a_file_a_page_may_read_says_so_with_its_kind_and_size() {
    let s = Server::new();
    let (words, code) = said(&m2(&[&s.url("/any/roar.mp3"), "--from", &format!("{GAME}/levels/one.html")]));
    assert_eq!(code, 0, "{words}");
    for want in [
        format!("A page at {GAME} may read it: its server lets any site read it (Access-Control-Allow-Origin: *)."),
        "It is an MP3 file (Content-Type: audio/mpeg).".into(),
        format!("Its size: {} bytes (Content-Length), so a loading bar counts it from the start.", MP3.len()),
        format!("A game at {GAME} can load it."),
    ] {
        assert!(words.contains(&want), "no \"{want}\" in:\n{words}");
    }
    let heads = s.heads();
    assert_eq!(heads.len(), 1, "one request, no preflight: {heads:?}");
    let h = heads[0].to_ascii_lowercase();
    assert!(h.starts_with("get /any/roar.mp3 http/1.1\r\n"), "{h}");
    assert!(h.contains(&format!("\r\norigin: {GAME}\r\n")), "Origin is the game's, its path left out: {h}");
    assert!(!h.contains("cookie") && !h.contains("referer"), "no cookie, no referrer: {h}");

    // Its own origin, named: allowed too.
    let (words, code) = said(&m2(&[&s.url("/game/step.wav"), "--from", GAME]));
    assert_eq!(code, 0, "{words}");
    assert!(words.contains(&format!("A page at {GAME} may read it: its server lets {GAME} read it.")), "{words}");
    assert!(words.contains("It is a WAV file (Content-Type: audio/wav)."), "{words}");
}

// GAME-86: a server with no CORS header is refused, and the words say the rule to add, for R2, S3
// and a plain server, naming the game's origin.
#[test]
fn a_file_without_cors_says_what_rule_to_add() {
    let s = Server::new();
    let (words, code) = said(&m2(&[&s.url("/none/roar.mp3"), "--from", "https://mygame.com/play/"]));
    assert_eq!(code, 1, "{words}");
    for want in [
        "A page at https://mygame.com may not read it: its server sends no Access-Control-Allow-Origin, so the browser stops the page reading it (CORS).",
        "Add a CORS rule that lets https://mygame.com read it (GET):",
        r#"[{ "AllowedOrigins": ["https://mygame.com"], "AllowedMethods": ["GET"] }]"#,
        "on R2, in the bucket's Settings ▸ CORS policy",
        "on S3, in the bucket's Permissions ▸ Cross-origin resource sharing (CORS)",
        "Access-Control-Allow-Origin: https://mygame.com",
        "A game at https://mygame.com can't load it until its server lets it.",
    ] {
        assert!(words.contains(want), "no \"{want}\" in:\n{words}");
    }
    // Still what it is, so the agent knows the rest is right.
    assert!(words.contains("It is an MP3 file"), "{words}");
}

// GAME-86: another origin allowed, the header twice, or a list in it: each refused as a browser
// refuses it, in words.
#[test]
fn an_origin_that_isnt_the_one_allowed_is_named() {
    let s = Server::new();
    let (words, code) = said(&m2(&[&s.url("/other/roar.mp3"), "--from", GAME]));
    assert_eq!(code, 1, "{words}");
    assert!(
        words.contains(&format!(
            "A page at {GAME} may not read it: its server lets only https://other.example read it (Access-Control-Allow-Origin: https://other.example)."
        )),
        "{words}"
    );
    let (words, code) = said(&m2(&[&s.url("/twice/roar.mp3"), "--from", GAME]));
    assert_eq!(code, 1, "{words}");
    assert!(words.contains("its server sends Access-Control-Allow-Origin twice, and a browser takes only one"), "{words}");
    let (words, code) = said(&m2(&[&s.url("/list/roar.mp3"), "--from", GAME]));
    assert_eq!(code, 1, "{words}");
    assert!(words.contains(&format!("its server names more than one site in Access-Control-Allow-Origin ({GAME}, https://other.example), and a browser takes only one: * or the game's own")), "{words}");
}

// GAME-86: a redirect, a missing file, a web page in a file's place and a file of no size said:
// each in words, and only a readable audio file exits 0.
#[test]
fn a_redirect_a_missing_file_a_page_and_no_size_are_said() {
    let s = Server::new();
    let (words, code) = said(&m2(&[&s.url("/any/moved.mp3"), "--from", GAME]));
    assert_eq!(code, 1, "{words}");
    let host = format!("127.0.0.1:{}", s.port);
    assert!(
        words.contains(&format!("{host} answered 302 Found: it sends the file elsewhere (a redirect, to {host}), and music2 fetches only from the address it is given. Give it the address the server sends it to.")),
        "{words}"
    );
    assert_eq!(s.heads().len(), 1, "the redirect isn't followed: {:?}", s.heads());

    let (words, code) = said(&m2(&[&s.url("/any/gone.mp3"), "--from", GAME]));
    assert_eq!(code, 1, "{words}");
    assert!(words.contains(&format!("{host} answered 404 Not Found: it hasn't that file. Check the address.")), "{words}");

    let (words, code) = said(&m2(&[&s.url("/any/page.html"), "--from", GAME]));
    assert_eq!(code, 1, "{words}");
    assert!(
        words.contains("It is a web page (HTML), not audio (Content-Type: text/html): a game can't play it. Check the address."),
        "{words}"
    );

    let (words, code) = said(&m2(&[&s.url("/any/unsized/roar.mp3"), "--from", GAME]));
    assert_eq!(code, 0, "{words}");
    assert!(words.contains("Its size isn't said (no Content-Length), so a loading bar counts it only as it comes."), "{words}");
}

// GAME-86: an address ending in `/` is a bundle's folder: its m2web.json is asked and read.
#[test]
fn a_bundle_folder_is_asked_for_its_manifest() {
    let s = Server::new();
    let (words, code) = said(&m2(&[&s.url("/any/bundle/"), "--from", GAME]));
    assert_eq!(code, 0, "{words}");
    assert!(words.contains(r#"It is a music2 web bundle: the song "starter", 2 files, 393 KB in all."#), "{words}");
    assert!(words.contains("Its files come from the same server, so the same CORS rule lets the page read them."), "{words}");
    assert!(s.heads()[0].starts_with("GET /any/bundle/m2web.json HTTP/1.1\r\n"), "{:?}", s.heads());
}

// GAME-86: a file on the game's own site needs no CORS; a --from that isn't an address is refused,
// and so is a url music2 doesn't fetch, before anything is sent.
#[test]
fn the_games_own_site_needs_no_cors_and_bad_words_are_refused() {
    let s = Server::new();
    let from = format!("http://127.0.0.1:{}/index.html", s.port);
    let (words, code) = said(&m2(&[&s.url("/none/roar.mp3"), "--from", &from]));
    assert_eq!(code, 0, "{words}");
    assert!(
        words.contains(&format!("It is on the game's own site (http://127.0.0.1:{}): a page there reads it with no CORS rule.", s.port)),
        "{words}"
    );

    let (words, code) = said(&m2(&[&s.url("/any/roar.mp3"), "--from", "mygame.com"]));
    assert_eq!(code, 1, "{words}");
    assert!(words.contains("--from takes the game's address, https:// or http://, such as https://mygame.com: not mygame.com."), "{words}");

    let (words, code) = said(&m2(&["http://example.com/roar.mp3", "--from", GAME]));
    assert_eq!(code, 1, "{words}");
    assert!(words.contains("music2 downloads only over https, so it won't ask example.com over plain http"), "{words}");

    let (words, code) = said(&m2(&[&s.url("/any/roar.mp3")]));
    assert_eq!(code, 2, "--from is needed: {words}");
    assert_eq!(s.heads().len(), 1, "only the first asked anything: {:?}", s.heads());
}
