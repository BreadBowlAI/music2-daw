mod app;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Resets this machine sent so far.
fn rsts() -> u64 {
    let out = std::process::Command::new("netstat").args(["-s", "-p", "tcp"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    text.lines().filter(|l| l.contains("reset") || l.contains("RST")).filter_map(|l| l.split_whitespace().next()?.parse::<u64>().ok()).sum()
}

#[test]
fn count() {
    let app = app::App::open("first-song", |_| {});
    let addr = app.running.url.trim_start_matches("http://").to_string();
    let n: usize = std::env::var("N").ok().and_then(|n| n.parse().ok()).unwrap_or(4000);
    // How long after the head its four-byte body goes: none sends no body, 0 sends both in one write.
    for late in [None, Some(0), Some(5), Some(20), Some(50), Some(100), Some(200), Some(400), Some(1000), Some(3000)] {
        let bad = std::sync::Mutex::new(std::collections::BTreeMap::<String, usize>::new());
        let before = rsts();
        std::thread::scope(|t| {
            for _ in 0..8 {
                t.spawn(|| {
                    for _ in 0..n / 8 {
                        let mut s = TcpStream::connect(&addr).unwrap();
                        s.set_nodelay(true).unwrap();
                        let body = if late.is_some() { "null" } else { "" };
                        let head = format!("GET /api/graph HTTP/1.1\r\nhost: {addr}\r\nx-m2-token: page\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                        let w = match late {
                            None | Some(0) => s.write_all((head + body).as_bytes()),
                            Some(us) => s.write_all(head.as_bytes()).and_then(|()| {
                                let at = Instant::now();
                                while at.elapsed() < Duration::from_micros(us) {}
                                s.write_all(body.as_bytes())
                            }),
                        };
                        let mut answer = String::new();
                        let r = s.read_to_string(&mut answer);
                        if w.is_err() || r.is_err() {
                            let whole = answer.split_once("\r\n\r\n").is_some_and(|(_, b)| serde_json::from_str::<serde_json::Value>(b).is_ok());
                            *bad.lock().unwrap().entry(format!("write {:?} read {:?}, the whole answer had come: {whole}", w.map_err(|e| e.kind()), r.map_err(|e| e.kind()))).or_default() += 1;
                        }
                    }
                });
            }
        });
        println!("PROBE body {late:?} us late: {n} requests, resets counted on this machine {}, client errors {:?}", rsts() - before, bad.into_inner().unwrap());
    }
}
