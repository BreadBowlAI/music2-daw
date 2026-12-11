//! `m2 markers` (AGENT-20): the song's markers, listed with their parts (GAME-10), one added on a
//! bar line and one removed by its name. Each change is one layout write of `layout.json`
//! (`m2_editor::markers::set_from`), made from the markers as they were read, through the write
//! path every `m2` edit takes: handed to the app while it has the song open (AGENT-1).

use std::path::Path;

use anyhow::{Result, anyhow, bail};
use m2_editor::markers::{self, Marker};
use m2_song::Arrangement;

/// Run it, with the words `words::read` handed on (`args[0]` is `markers`).
pub fn run(args: &[String]) -> Result<()> {
    let words = crate::words::places(args);
    let dir = Path::new(&words[0]);
    match words.get(1).map(String::as_str) {
        None => list(dir),
        Some("add") => add(dir, &words[2], &words[3]),
        Some("remove") => remove(dir, &words[2]),
        _ => unreachable!("its usage takes only these"),
    }
}

/// Where a marker or a clip is, as a musician says it: `bar 9`, or `bar 9 beat 2.5` off a bar line.
pub(crate) fn place(arrangement: &Arrangement, beat: f64) -> String {
    match arrangement.bar_at(beat) {
        (bar, into) if into.abs() < 1e-6 => format!("bar {}", bar + 1),
        _ => m2_editor::notes::place(arrangement, beat),
    }
}

/// `m2 markers <song>`: each marker by beat, its bar and its part's bars, or that it marks no music.
fn list(dir: &Path) -> Result<()> {
    let s = crate::reader(dir)?;
    let rev = s.accepted();
    let all = markers::on_disk(&rev.project.dir);
    if all.is_empty() {
        println!("The song has no markers: add one with m2 markers <song> add <name> <bar>.");
        return Ok(());
    }
    let arrangement = &rev.project.arrangement;
    let end = rev.compiled.data.end();
    let parts = markers::parts(&all, arrangement, end);
    let last = arrangement.bar_at(markers::last_bar_end(arrangement, end)).0;
    let width = all.iter().map(|m| m.name.chars().count()).max().unwrap_or(0);
    let places: Vec<String> = all.iter().map(|m| place(arrangement, m.beat)).collect();
    let at = places.iter().map(|p| p.chars().count()).max().unwrap_or(0);
    for (m, shown) in all.iter().zip(&places) {
        let part = parts.iter().find(|p| p.name == m.name && (p.start - m.beat).abs() < 1e-6);
        let what = match part {
            Some(p) => {
                let (from, to) = (arrangement.bar_at(p.start).0 + 1, arrangement.bar_at(p.end - 1e-6).0 + 1);
                match from == to {
                    true => format!("part: bar {from}"),
                    false => format!("part: bars {from}-{to}"),
                }
            }
            None => format!("marks no music: the song ends with bar {last}"),
        };
        println!("{:width$}  {shown:at$}  {what}", m.name);
    }
    Ok(())
}

/// `m2 markers <song> add <name> <bar>`: a marker on the first beat of bar `bar`, from 1.
fn add(dir: &Path, name: &str, bar: &str) -> Result<()> {
    let n = bar
        .parse::<u64>()
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| crate::words::untaken(format!("A marker goes on a bar line: give a bar, a whole number from 1, such as 9: not {bar}.")))?;
    let mut s = crate::session(dir)?;
    let was = markers::on_disk(&s.accepted().project.dir);
    let arrangement = s.accepted().project.arrangement.clone();
    if let Some(m) = was.iter().find(|m| m.name.eq_ignore_ascii_case(name.trim())) {
        bail!("A marker named {} is at {} already: remove it first, or give this one another name.", m.name, place(&arrangement, m.beat));
    }
    let beat = m2_editor::clips::bar_start(&arrangement, n - 1);
    let mut now = was.clone();
    now.push(Marker { beat, name: name.to_string() });
    let e = markers::set_from(&mut s, now, Some(was)).map_err(|e| anyhow!("{e}"))?;
    println!("added {} ({}: nothing heard changes)", e.after, e.file);
    Ok(())
}

/// `m2 markers <song> remove <name>`: the marker so named, as written, else in any case (ASCII).
fn remove(dir: &Path, name: &str) -> Result<()> {
    let mut s = crate::session(dir)?;
    let was = markers::on_disk(&s.accepted().project.dir);
    if was.is_empty() {
        bail!("The song has no markers.");
    }
    let found = was.iter().position(|m| m.name == name).or_else(|| was.iter().position(|m| m.name.eq_ignore_ascii_case(name)));
    let Some(i) = found else {
        let names: Vec<String> = was.iter().map(|m| m.name.clone()).collect();
        bail!("The song has no marker named {name}: its markers are {}.", m2_editor::listed(&names));
    };
    let mut now = was.clone();
    let gone = now.remove(i);
    let e = markers::set_from(&mut s, now, Some(was)).map_err(|e| anyhow!("{e}"))?;
    println!("removed {} ({}: nothing heard changes)", gone.name, e.file);
    Ok(())
}
