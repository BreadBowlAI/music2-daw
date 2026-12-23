//! `m2 listen` (AGENT-7, AGENT-46): measures and optional previews of the same bars.
//! An offline range render in this process, never the app's engine: at
//! background priority with its plugin host, off the cores playback needs, one at a time on the
//! machine. It reads the song's files (or a Tx it checks and never writes, `--with`), and writes
//! nothing into the song.
//!
//! The range: `--bars 9-16` (counted from 1), else the loop when one is on (the open app's, else
//! `.music2/view.json`'s), else the song to the end of its last clip; 2 bars of preroll, so it is
//! approximate unless the preroll reaches the start (RENDER-5). With `--with`, each revision turns
//! the same bars into its own seconds. `--as-heard` hears the listening mute and solo (the open
//! app's, else `.music2/overlays.json`), given to each revision by its tracks' keys, and says so
//! (MON-4). The open app is asked only for what the range or `--as-heard` need, before the lock,
//! and never waited on for long: a song it holds that it doesn't answer for is read from its files,
//! and the listen says so.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use m2_editor::clips::bar_start;
use m2_editor::listen::{self, Ask, Heard, Overlaid};
use m2_editor::render::Threads;
use m2_os::fs::{FileId, Rename};
use m2_server::graph::overlay::{self, Overlays};
use m2_session::{Revision, Session};
use m2_song::Sha;
use serde_json::{Value, json};

use crate::app;
use parts::Parts;

#[path = "listen_parts.rs"]
mod parts;

/// How `m2 listen` is called: its usage in the one table (AGENT-12).
fn usage() -> &'static str {
    crate::commands::find("listen").map_or("", |c| c.usage)
}
/// Bars rendered before the range and dropped (RENDER-4).
const PREROLL_BARS: u64 = 2;
/// How long `m2 listen` waits for the open app's answer before it reads the song's files instead.
const PATIENCE: Duration = Duration::from_secs(5);

/// What `m2 listen` was asked.
struct Args {
    dir: PathBuf,
    bars: Option<String>,
    tracks: Option<Vec<String>>,
    as_heard: bool,
    with: Option<String>,
    /// GAME-43: game values set for this listen, never written, each a name and a number.
    values: Vec<(String, f64)>,
    /// GAME-44: a stinger track, and its take from 1 when given.
    stinger: Option<String>,
    take: Option<String>,
    /// GAME-51: a move to a part, `<part>[@<at>]`, as written.
    to: Option<String>,
    png: Option<PathBuf>,
    wav: Option<PathBuf>,
    /// AGENT-54: the `--wav` preview as files of so many bars.
    every: Option<u64>,
    json: bool,
}

/// `--value`'s word, `<name>=<number>`, read; or why not, the fix first (GAME-43).
pub fn game_value(word: &str) -> Result<(String, f64)> {
    let read = word.split_once('=').and_then(|(n, v)| Some((n.trim(), v.trim().parse::<f64>().ok().filter(|v| v.is_finite())?)));
    match read {
        Some((name, v)) if !name.is_empty() => Ok((name.to_string(), v)),
        _ => Err(crate::words::untaken(format!("--value takes <name>=<number>, such as danger=1: not {word}."))),
    }
}

/// The arguments after `listen`: the song, then the flags, each once. A flag it doesn't know, a
/// second song, and a flag where a value should be are refused.
fn args(all: &[String]) -> Result<Args> {
    let mut a = Args {
        dir: PathBuf::new(),
        bars: None,
        tracks: None,
        as_heard: false,
        with: None,
        values: vec![],
        stinger: None,
        take: None,
        to: None,
        png: None,
        wav: None,
        every: None,
        json: false,
    };
    let mut dir: Option<PathBuf> = None;
    let mut it = all.iter().skip(1);
    let mut seen: Vec<&str> = vec![];
    while let Some(arg) = it.next() {
        if !arg.starts_with("--") {
            if dir.is_some() {
                bail!("m2 listen takes one song, not `{arg}` too: {}", usage());
            }
            dir = Some(PathBuf::from(arg));
            continue;
        }
        // A game value is given once for each (GAME-43).
        if seen.contains(&arg.as_str()) && arg != "--value" {
            bail!("{arg} is named twice: {}", usage());
        }
        seen.push(arg);
        let mut value = || -> Result<String> {
            match it.next() {
                Some(v) if !v.starts_with("--") => Ok(v.clone()),
                Some(v) => bail!("{arg} needs a value, not the flag {v}: {}", usage()),
                None => bail!("{arg} needs a value: {}", usage()),
            }
        };
        match arg.as_str() {
            "--bars" => a.bars = Some(value()?),
            "--tracks" => {
                let text = value()?;
                let mut keys: Vec<String> = vec![];
                for k in text.split(',').map(str::trim).filter(|k| !k.is_empty()) {
                    if !keys.iter().any(|x| x == k) {
                        keys.push(k.to_string());
                    }
                }
                a.tracks = Some(keys);
            }
            "--with" => a.with = Some(value()?),
            "--value" => a.values.push(game_value(&value()?)?),
            "--stinger" => a.stinger = Some(value()?),
            "--take" => a.take = Some(value()?),
            "--to" => a.to = Some(value()?),
            "--png" => a.png = Some(PathBuf::from(value()?)),
            "--wav" => a.wav = Some(PathBuf::from(value()?)),
            "--every" => {
                let word = value()?;
                let Some(n) = word.parse().ok().filter(|n| *n >= 1) else {
                    return Err(crate::words::untaken(format!(
                        "--every takes how many bars each file holds, such as --every 4: not {word}."
                    )));
                };
                a.every = Some(n);
            }
            "--as-heard" => a.as_heard = true,
            "--json" => a.json = true,
            other => bail!("m2 listen doesn't know {other}: {}", usage()),
        }
    }
    a.dir = dir.context(usage())?;
    if !a.values.is_empty() && a.with.is_some() {
        bail!("Give --value or --with, not both: write the values into the Tx.");
    }
    if a.take.is_some() && a.stinger.is_none() {
        bail!("--take is a stinger's take: give --stinger too.");
    }
    if a.every.is_some() && a.wav.is_none() {
        bail!("--every cuts the --wav preview into files of so many bars: give --wav too.");
    }
    if a.every.is_some() && a.to.is_some() {
        bail!("Give --every or --to, not both: after a move, the files wouldn't hold the bars they are named by.");
    }
    Ok(a)
}

/// The stinger `--stinger` and `--take` name, as `rev` has it (GAME-44): its track, its take from 0
/// and how many it has; or why not, the fix first.
fn stinger(rev: &Revision, track: &str, take: Option<&str>) -> Result<(listen::Stinger, usize)> {
    let Some(takes) = listen::stinger_takes(rev, track) else {
        let mut names: Vec<String> = rev.compiled.ir.modules.iter().filter(|m| m.stinger).map(|m| m.key.clone()).collect();
        names.sort();
        if names.is_empty() {
            bail!(
                "This song has no stinger track: declare one with stinger(\"win\", …) in its code, or add one with m2 add-track --stinger."
            );
        }
        bail!("--stinger names a stinger track of the song: {}. It has none named {track}.", either(&names));
    };
    let n = takes.len();
    if n == 0 {
        bail!("{track} has no take: put a clip on its notes lane first.");
    }
    let k = match take {
        None => 1,
        Some(word) => match word.parse::<usize>() {
            Ok(k) if (1..=n).contains(&k) => k,
            // A word that isn't a number isn't taken (AGENT-41); one past the takes is the song's answer.
            got => {
                let all: Vec<String> = (1..=n).map(|k| k.to_string()).collect();
                let s = if n == 1 { "" } else { "s" };
                let words = format!("{track} has {n} take{s}: give --take {}, not {word}.", either(&all));
                return Err(if got.is_err() { crate::words::untaken(words) } else { anyhow::anyhow!(words) });
            }
        },
    };
    Ok((listen::Stinger { track: track.to_string(), take: k - 1 }, n))
}

/// The move `--to` names, as `rev` has its parts (GAME-51): `<part>[@<at>]`, the part by its name
/// as written, else in any case (GAME-10), and `at` one of GAME-12's, `bar` unless given; or why not,
/// the fix first.
fn move_to(rev: &Revision, word: &str) -> Result<listen::Move> {
    use m2_runtime::At;
    let (name, line) = word.split_once('@').unwrap_or((word, "bar"));
    let at = match line {
        "now" => At::Now,
        "beat" => At::Beat,
        "bar" => At::Bar,
        "end" => At::End,
        other => {
            return Err(crate::words::untaken(format!(
                "--to takes <part>@<at>, such as boss@bar: at is now, beat, bar or end, not {other}."
            )));
        }
    };
    let marks = m2_editor::markers::on_disk(&rev.project.dir);
    let parts = m2_editor::markers::parts(&marks, &rev.project.arrangement, rev.compiled.data.end());
    if parts.is_empty() {
        bail!(
            "Mark the song's parts first: each marker names a part, to the next marker (m2 markers <song> add <name> <bar>). This song has none."
        );
    }
    let Some(part) = parts.iter().find(|p| p.name == name).or_else(|| parts.iter().find(|p| p.name.eq_ignore_ascii_case(name))) else {
        let names: Vec<String> = parts.iter().map(|p| p.name.clone()).collect();
        bail!("--to names a part of the song: {}. It has none named {name}.", either(&names));
    };
    let mut lines: Vec<f64> = parts.iter().map(|p| p.start).collect();
    lines.extend(parts.last().map(|p| p.end));
    Ok(listen::Move { part: part.name.clone(), start: part.start, end: part.end, at, lines })
}

/// `at` as `--to` writes it.
fn at_word(at: m2_runtime::At) -> &'static str {
    match at {
        m2_runtime::At::Now => "now",
        m2_runtime::At::Beat => "beat",
        m2_runtime::At::Bar => "bar",
        m2_runtime::At::End => "end",
    }
}

/// "a", "a or b", "a, b or c".
fn either(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// The flags of a song's listen, which a file's refuses (AGENT-33).
const SONG_FLAGS: &[&str] = &["--bars", "--tracks", "--as-heard", "--with", "--value", "--stinger", "--take", "--to", "--wav", "--every"];

/// AGENT-33: `m2 listen <file.wav|file.flac> [--json] [--png out.png]`: the file measured whole,
/// with a song's mix's meters, decoded as a clip's file is. `file` is a file, not a folder.
fn listen_file(all: &[String], file: &Path) -> Result<()> {
    let (mut json, mut png) = (false, None);
    let mut it = all.iter().skip(1);
    while let Some(arg) = it.next() {
        if !arg.starts_with("--") {
            if Path::new(arg) != file {
                bail!("m2 listen takes one file, not `{arg}` too: {}", usage());
            }
            continue;
        }
        match arg.as_str() {
            "--json" => json = true,
            "--png" => match it.next() {
                Some(v) if !v.starts_with("--") => png = Some(PathBuf::from(v)),
                _ => bail!("--png needs a value: {}", usage()),
            },
            flag if SONG_FLAGS.contains(&flag) => bail!("{flag} is for a song: a file is measured whole."),
            other => bail!("m2 listen doesn't know {other}: {}", usage()),
        }
    }
    let name = file.file_name().map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().into_owned());
    let Some(kind) = m2_runtime::decode::kind_of(file).with_context(|| format!("reading {}", file.display()))? else {
        bail!(
            "m2 listen measures a song's folder, or a WAV or FLAC file: {name} is neither (music2 has no MP3 decoder). Measure the WAV or FLAC it was made from."
        );
    };
    if let Err(e) = m2_os::process::background() {
        eprintln!("m2: couldn't lower its priority ({e})");
    }
    // The picture's path, before anything is decoded: never the file measured (AGENT-47).
    let inputs = Inputs::of(None, &[file])?;
    let mut png = png.as_deref().map(|p| Picture::new(p, &inputs, &[], &[])).transpose()?;
    let h = m2_runtime::decode::header_of(file).with_context(|| format!("reading {name}"))?;
    let asset = m2_runtime::decode::load(file).with_context(|| format!("reading {name}"))?;
    let (m, bands) = m2_editor::listen::measure(&asset, png.is_some());
    let kind = match kind {
        m2_runtime::decode::Kind::Wav => "WAV",
        m2_runtime::decode::Kind::Flac => "FLAC",
    };
    let seconds = h.frames as f64 / h.rate.max(1) as f64;
    let mut out = json!({
        "file": file.canonicalize().unwrap_or(file.to_path_buf()),
        "kind": kind,
        "seconds": (seconds * 1000.0).round() / 1000.0,
        "rate": h.rate,
        "channels": h.channels,
        "bits": h.bits,
        "measures": m.json(),
    });
    if let (Some(picture), Some(bands)) = (&mut png, &bands) {
        let drawn = picture.publish(|to| listen::png::draw(&[bands], to))?;
        out["png"] = json!({
            "path": picture.path,
            "blocks": ["file"],
            "columns": drawn.columns,
            "column_ms": 50 * drawn.merged,
            "column_px": drawn.column_px,
            "row_px": listen::png::ROW_PX,
            "gap_px": listen::png::GAP_PX,
            "rows_hz": listen::THIRDS,
            "levels_dbfs": [listen::png::FLOOR as i64, listen::png::TOP as i64],
            "colours": listen::png::COLOURS,
        });
    }
    out["priority"] = priority();
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    let ch = match h.channels {
        1 => "mono".to_string(),
        2 => "stereo".to_string(),
        n => format!("{n} channels, the first two measured"),
    };
    let secs = (seconds * 100.0).round() / 100.0;
    let secs = if secs.fract() == 0.0 { format!("{secs:.0}") } else { format!("{secs}") };
    println!("{name}: a {kind} file, {secs} s, {} Hz, {ch}, {}-bit: measured whole", h.rate, h.bits);
    let mut said = m.summary();
    if m.non_finite > 0 {
        said.push_str(&format!("; {} samples weren't numbers and were read as 0", m.non_finite));
    }
    println!("{:<12} {said}", "file");
    if let Some(bands) = m.bands_said() {
        println!("{:<12} {bands} (Hz dBFS)", "  bands");
    }
    if let Some(p) = out["png"]["path"].as_str() {
        println!(
            "picture   {p}: one block, the file; 31 rows, a third of an octave each, 20 Hz at the bottom to 20 kHz at the top; a column for \
             each {} ms, left to right; a colour is a level: black at {} dBFS or quieter, through violet, magenta and orange, to pale \
             yellow at {} dBFS or louder",
            out["png"]["column_ms"],
            listen::png::FLOOR,
            listen::png::TOP
        );
    }
    println!("These are measures, not listening.");
    Ok(())
}

/// `m2 listen <project> …`, or `m2 listen <file.wav|file.flac> …` (AGENT-33).
pub fn listen(all: &[String]) -> Result<()> {
    // A file, not a song's folder: measured whole (AGENT-33). The first word that isn't a flag or
    // a flag's value.
    let mut given = all.iter().skip(1);
    let mut first = None;
    while let Some(w) = given.next() {
        if !w.starts_with("--") {
            first = Some(w);
            break;
        }
        if !["--as-heard", "--json"].contains(&w.as_str()) {
            given.next();
        }
    }
    if let Some(file) = first.filter(|w| Path::new(w).is_file()) {
        return listen_file(all, Path::new(file));
    }
    let a = args(all)?;
    // Its own process at background priority, every thread of it, and its plugin host too: first,
    // so every thread it starts takes it (AGENT-7).
    if let Err(e) = m2_os::process::background() {
        eprintln!("m2: couldn't lower its priority ({e})");
    }
    m2_plugins::background_host();
    // Every output before anything renders, none of them what this listen reads (AGENT-47): the
    // WAVs made new first, then the picture, which may take none of their names, the `--wav`
    // name a comparison was given included.
    let tx: Vec<&Path> = a.with.iter().filter(|w| *w != "-").map(Path::new).collect();
    let inputs = Inputs::of(Some(&a.dir), &tx)?;
    let claim = |p: &Path| NewWav::new(p, &inputs);
    let (mut before_wav, mut wav) = match a.wav.as_deref() {
        // Named by the song's bars, so made once it is read (AGENT-54).
        Some(_) if a.every.is_some() => (None, None),
        Some(p) if a.with.is_some() => (Some(claim(&p.with_extension("before.wav"))?), Some(claim(&p.with_extension("after.wav"))?)),
        Some(p) => (None, Some(claim(p)?)),
        None => (None, None),
    };
    let wav_place = a.wav.as_deref().map(|w| place(w, "--wav", &inputs)).transpose()?;
    let mut png = match a.png.as_deref() {
        None => None,
        Some(p) => {
            let wavs: Vec<&NewWav> = before_wav.iter().chain(&wav).collect();
            let mut names: Vec<Place> = wavs.iter().map(|w| w.place.clone()).collect();
            names.extend(wav_place.clone());
            Some(Picture::new(p, &inputs, &wavs, &names)?)
        }
    };
    // The open app, only for what the range or --as-heard need, before the lock: a busy app holds
    // up no other listen.
    let app = Asked::of(&a.dir, a.bars.is_none(), a.as_heard);
    let _one = one_at_a_time()?;
    let mut s = crate::reader(&a.dir)?;
    let mut rev = Arc::new(s.accepted().duplicate());
    // GAME-43: with game values set, the Tx `m2 set` would write for them, checked and never
    // written, as --with's is.
    if !a.values.is_empty() {
        let tx = m2_editor::value::game_values_tx(&s, &a.values).map_err(|e| anyhow::anyhow!("{e}"))?;
        if let Some(tx) = tx {
            let c = s.check(&tx).map_err(|r| anyhow::anyhow!("--value: nothing was rendered: {r}"))?;
            rev = Arc::new(c.candidate().duplicate());
        }
    }
    // GAME-44: the stinger, named as this revision has it.
    let sting = a.stinger.as_deref().map(|track| stinger(&rev, track, a.take.as_deref())).transpose()?;
    let range = range(&rev, a.bars.as_deref(), app.state(), &a.dir)?;
    let heard_as = a.as_heard.then(|| listening(app.state(), &a.dir));
    // AGENT-25: `--tracks` hears those tracks alone, as their listening solo does; with
    // `--as-heard`, the musician's mute holds, and a solo of theirs keeps only the tracks both name.
    let set = match (&heard_as, &a.tracks) {
        (h, None) => h.as_ref().map(|h| h.set.clone()),
        (h, Some(keys)) => {
            let mut mute = h.as_ref().map(|h| h.set.mute.clone()).unwrap_or_default();
            let mut solo: std::collections::BTreeSet<String> = keys.iter().cloned().collect();
            if let Some(theirs) = h.as_ref().map(|h| &h.set.solo).filter(|s| !s.is_empty()) {
                solo.retain(|k| theirs.contains(k));
                if solo.is_empty() {
                    // None both name: every one of them silent.
                    solo = keys.iter().cloned().collect();
                    mute.extend(keys.iter().cloned());
                }
            }
            Some(Overlays { mute, solo })
        }
    };
    let overlays: Option<Overlaid> = set.map(|set| Arc::new(move |rev: &Revision| values(rev, &set)) as Overlaid);
    let ask = |rev: &Revision| -> Result<(Span, Ask)> {
        let span = span(rev, &range);
        let ask = Ask {
            from: span.from,
            to: span.to,
            preroll: span.from - span.start,
            tracks: a.tracks.clone(),
            overlays: overlays.clone(),
            picture: png.is_some(),
            threads: Threads::Beside,
            stinger: sting.as_ref().map(|(st, _)| st.clone()),
            // GAME-51: the move, named as this revision has its parts.
            move_to: a.to.as_deref().map(|w| move_to(rev, w)).transpose()?,
        };
        Ok((span, ask))
    };
    let (span, first) = ask(&rev)?;
    let parts = |rev: &Revision, span: &Span, side: &str| {
        let (Some(every), Some(wav)) = (a.every, a.wav.as_deref()) else { return Ok(None) };
        Parts::new(rev, (&range, span), every, (wav, side), &inputs, png.as_ref()).map(Some)
    };
    // Where a move lands is said in the song as it is (GAME-51).
    let arrangement = rev.project.arrangement.clone();
    let mut out = json!({"song": a.dir.canonicalize().unwrap_or(a.dir.clone()), "bars": [range.bars.0, range.bars.1], "beats": [range.beats.0, range.beats.1], "range": range.from});
    // AGENT-54: the preview's files, when it is cut into several: one side's, or a comparison's two.
    let mut cuts: Vec<Parts> = vec![];
    let (heard, preroll) = match &a.with {
        None => {
            let mut cut = parts(&rev, &span, "")?;
            let (heard, report) = measure(rev, &s.packages, &first, wav.as_ref(), cut.as_mut())?;
            merge(&mut out, report);
            cuts.extend(cut);
            (heard, (span.preroll_bar, span.first_bar))
        }
        Some(file) => {
            // Checked on the session that read the song as it is: both share one base.
            let candidate = checked(&mut s, file)?;
            let (after_span, second) = ask(&candidate)?;
            let (mut before_cut, mut after_cut) = (parts(&rev, &span, "before.")?, parts(&candidate, &after_span, "after.")?);
            let (before, was) = measure(rev, &s.packages, &first, before_wav.as_ref(), before_cut.as_mut())?;
            let (after, now) = measure(candidate, &s.packages, &second, wav.as_ref(), after_cut.as_mut())?;
            cuts.extend(before_cut.into_iter().chain(after_cut));
            out["before"] = was;
            out["after"] = now;
            out["difference"] = listen::difference(&before, &after);
            for k in ["exact", "reproducible", "seconds"] {
                out[k] = out["after"][k].clone();
            }
            if (span.from - after_span.from).abs() > 5e-4 || (span.to - after_span.to).abs() > 5e-4 {
                out["moved"] = json!(format!(
                    "the change moves these bars from {:.3}-{:.3} s to {:.3}-{:.3} s: its tempo or meter changed, and both measure the same bars",
                    span.from, span.to, after_span.from, after_span.to
                ));
            }
            (after, (after_span.preroll_bar, after_span.first_bar))
        }
    };
    if !heard.exact {
        // AGENT-32: why, and where it started.
        let (from, first) = preroll;
        out["approximate"] = json!(format!(
            "it played from bar {from}, {} bars before bar {first}, so what rings on into bar {first} is heard; nothing before bar {from} \
             played, so a note held from before then, and the tails of what played earlier, are missing",
            first - from
        ));
    }
    if !a.values.is_empty() {
        out["values"] = Value::Object(a.values.iter().map(|(n, v)| (n.clone(), json!(v))).collect());
    }
    if let Some((st, n)) = &sting {
        out["stinger"] = json!({"track": st.track, "take": st.take + 1, "takes": n});
    }
    // GAME-51: where the move landed, in the song as it played before it.
    if let Some(mv) = &first.move_to {
        let arr = &arrangement;
        let bars = |p: f64, q: f64| [arr.bar_at(p).0 + 1, arr.bar_at((q - 1e-9).max(p)).0 + 1];
        let thousandth = |x: f64| (x * 1000.0).round() / 1000.0;
        let landed = heard.landed.map(|l| {
            // A line is at its beat's frame, rounded (RENDER-9a): its beat to a thousandth.
            let (bar, beat) = arr.bar_at(thousandth(l.beat));
            json!({"bar": bar + 1, "beat": thousandth(beat + 1.0), "seconds": thousandth(l.seconds)})
        });
        let inside = heard.landed.is_some_and(|l| l.seconds < heard.to - heard.from);
        out["to"] = json!({"part": mv.part, "at": at_word(mv.at), "bars": bars(mv.start, mv.end), "landed": landed, "in_range": inside});
    }
    out["as_heard"] = json!(heard_as.is_some());
    if let Some(h) = &heard_as {
        out["muted"] = json!(h.set.mute);
        out["soloed"] = json!(h.set.solo);
    }
    out["app"] = app.said(a.bars.is_none(), a.as_heard).map_or(Value::Null, Value::from);
    if let Asked::Answered(state) = &app {
        out["unsaved_plugins"] = json!(unsaved_plugins(state));
    }
    if let Some(picture) = &mut png {
        let blocks: Vec<&listen::Picture> = heard.pictures.iter().map(|p| &p.1).collect();
        let drawn = picture.publish(|to| listen::png::draw(&blocks, to))?;
        out["png"] = json!({
            "path": picture.path,
            "blocks": heard.pictures.iter().map(|p| &p.0).collect::<Vec<_>>(),
            "columns": drawn.columns,
            "column_ms": 50 * drawn.merged,
            "column_px": drawn.column_px,
            "row_px": listen::png::ROW_PX,
            "gap_px": listen::png::GAP_PX,
            "rows_hz": listen::THIRDS,
            // AGENT-25: what a colour is: the levels the colours span, and the colours, quiet first.
            "levels_dbfs": [listen::png::FLOOR as i64, listen::png::TOP as i64],
            "colours": listen::png::COLOURS,
        });
    }
    // Keep neither half of a comparison until both renders and any picture have succeeded.
    for file in before_wav.iter_mut().chain(&mut wav) {
        file.done = true;
    }
    cuts.iter_mut().for_each(Parts::keep);
    out["priority"] = priority();
    if a.json {
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    // AGENT-26: the musician can play the bars only while the app has the song open.
    words(&out, &heard, heard_as.as_ref(), a.with.is_some(), app::holder(&a.dir).is_some());
    Ok(())
}

/// AGENT-46: hear `rev`, its mix written into `wav` as it reaches the meter, or into `cut`'s files
/// (AGENT-54).
fn measure(
    rev: Arc<Revision>,
    packages: &m2_runtime::PackageSet,
    ask: &Ask,
    wav: Option<&NewWav>,
    cut: Option<&mut Parts>,
) -> Result<(Heard, Value)> {
    if let Some(cut) = cut {
        return cut.measure(rev, packages, ask);
    }
    let Some(wav) = wav else {
        let heard = listen::hear(rev, packages, ask)?;
        let report = heard.json();
        return Ok((heard, report));
    };
    let rate = rev.project.sample_rate();
    let frame = |s: f64| (s * rate as f64).round() as u64;
    if !fits_a_wav(frame(ask.to).saturating_sub(frame(ask.from))) {
        bail!("--wav: these bars won't fit in one WAV at {rate} Hz. Choose fewer bars with --bars, or cut them into files with --every.");
    }
    let writing = || format!("writing --wav {}", wav.path.display());
    let mut writer = m2_runtime::export::Out::new(BufWriter::new(&wav.file), rate, false, None).with_context(writing)?;
    let heard = streamed(rev, packages, ask, |frames| writer.push(frames).with_context(writing))?;
    let written = writer.finish().with_context(writing)?;
    let mut report = heard.json();
    report["wav"] = json!({"path":wav.path, "rate":rate, "channels":2, "bits":24, "frames":written.frames});
    Ok((heard, report))
}

/// Whether one WAV holds `frames` of a preview: RIFF counts bytes in a u32, a frame is two 24-bit
/// samples, and the header at most 68 bytes.
fn fits_a_wav(frames: u64) -> bool {
    frames <= (u32::MAX as u64 - 68) / 6
}

/// Hear `rev`, each block of its mix given to `write` as an export writes it (AGENT-46): in frames,
/// what isn't a number as 0.
fn streamed(
    rev: Arc<Revision>,
    packages: &m2_runtime::PackageSet,
    ask: &Ask,
    mut write: impl FnMut(&[[f32; 2]]) -> Result<()>,
) -> Result<Heard> {
    let mut block = [[0.0; 2]; m2_runtime::BLOCK];
    listen::hear_with_mix(rev, packages, ask, |left, right| {
        for (f, (&l, &r)) in block.iter_mut().zip(left.iter().zip(right)) {
            *f = [l, r].map(|x| if x.is_finite() { x } else { 0.0 });
        }
        write(&block[..left.len()])
    })
}

/// What a listen reads, which none of its outputs may be (AGENT-47): the song's folder, and the
/// files it measures or checks, by what they are, whatever names them.
struct Inputs {
    song: Option<FileId>,
    files: Vec<FileId>,
}

impl Inputs {
    fn of(song: Option<&Path>, files: &[&Path]) -> Result<Inputs> {
        let song = song.map(|s| m2_os::fs::file_id(s).with_context(|| format!("reading {}", s.display()))).transpose()?;
        // A file that can't be read is refused by what reads it, later.
        let files = files.iter().filter_map(|f| m2_os::fs::file_id(f).ok()).collect();
        Ok(Inputs { song, files })
    }
}

/// Where an output goes (AGENT-47): its folder as the disk has it, outside the song, and known by
/// what it is, so two spellings of one folder are one; and its name there.
#[derive(Clone)]
struct Place {
    folder: PathBuf,
    id: FileId,
    name: OsString,
}

fn place(path: &Path, flag: &str, inputs: &Inputs) -> Result<Place> {
    let said = path.display();
    let Some(name) = path.file_name() else {
        bail!("{flag} {said} names no file, so nothing was rendered. Name a new file");
    };
    let missing = || format!("{flag} {said}: its folder isn't there, so nothing was rendered");
    let folder = m2_os::fs::folder_of(path).canonicalize().with_context(missing)?;
    let id = m2_os::fs::file_id(&folder).with_context(missing)?;
    // The song by what it is, among the folder and every folder above it, however they are spelled.
    if inputs.song.is_some_and(|song| folder.ancestors().any(|f| m2_os::fs::file_id(f).is_ok_and(|f| f == song))) {
        bail!("{flag} {said} is in the song, and m2 listen writes nothing into the song: nothing was rendered. Name a path outside it");
    }
    Ok(Place { folder, id, name: name.to_os_string() })
}

/// The hidden name beside `name` that its picture is drawn into, byte for byte:
/// `.<name>.<pid>.listen.part`.
fn hidden_name(name: &OsStr) -> OsString {
    let mut hidden = OsString::from(".");
    hidden.push(name);
    hidden.push(format!(".{}.listen.part", std::process::id()));
    hidden
}

/// A WAV made new before anything renders (AGENT-46, AGENT-47): never a file or a link that was
/// there. Removed again unless the listen succeeds.
struct NewWav {
    path: PathBuf,
    place: Place,
    file: File,
    id: FileId,
    done: bool,
}

impl NewWav {
    fn new(path: &Path, inputs: &Inputs) -> Result<NewWav> {
        let said = path.display();
        let place = place(path, "--wav", inputs)?;
        let file = match File::options().write(true).create_new(true).open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                bail!("--wav {said} is already there, and m2 listen never replaces a file: nothing was rendered. Name a new file")
            }
            Err(e) => return Err(e).with_context(|| format!("--wav {said} can't be written, so nothing was rendered")),
        };
        let id = m2_os::fs::file_id_of(&file).with_context(|| format!("--wav {said} can't be read back, so nothing was rendered"))?;
        Ok(NewWav { path: path.to_path_buf(), place, file, id, done: false })
    }
}

impl Drop for NewWav {
    fn drop(&mut self) {
        // Only the file it made: a file someone put there since stays.
        if !self.done && m2_os::fs::entry(&self.path).is_ok_and(|e| e.id == self.id) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// PNG's first eight bytes.
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// A picture as m2 listen checked it (AGENT-47): which file, and the SHA-256 of its bytes, read
/// through one open. An edit in place keeps the file and changes only its bytes: its size can stay
/// the same, and so can its time on a volume whose clock counts whole seconds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Seen {
    id: FileId,
    sha: Sha,
}

impl Seen {
    /// The file at `path` read whole, and whether it starts as a PNG does.
    fn read(path: &Path) -> std::io::Result<(Seen, bool)> {
        let f = File::open(path)?;
        let id = m2_os::fs::file_id_of(&f)?;
        let mut bytes = Sha::reading(f);
        let mut head = [0u8; 8];
        let png = match bytes.read_exact(&mut head) {
            Ok(()) => head == *PNG_SIGNATURE,
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => false,
            Err(e) => return Err(e),
        };
        std::io::copy(&mut bytes, &mut std::io::sink())?;
        Ok((Seen { id, sha: bytes.sha() }, png))
    }

    /// Whether `path` itself, a link not followed, is still this picture: the same plain file,
    /// with one name and the same bytes.
    fn at(self, path: &Path) -> bool {
        m2_os::fs::entry(path).is_ok_and(|e| e.file && !e.link && e.names == 1 && e.id == self.id)
            && Seen::read(path).is_ok_and(|(now, _)| now == self)
    }
}

/// The picture (AGENT-47): checked before anything renders, drawn into a hidden file made new
/// beside it, then put at its path only if what is there is still what was checked. Its path is
/// never opened to write, and a rename replaces a link itself, never what it points at. Until
/// then the picture that was there stays as it was; the hidden file goes on failure.
struct Picture {
    path: PathBuf,
    place: Place,
    /// `path` in its folder as the disk has it.
    target: PathBuf,
    hidden: PathBuf,
    file: Option<File>,
    /// The hidden file made: the one file a failed listen removes.
    drawing: FileId,
    /// What was at the path when checked: nothing, or a PNG with one name.
    was: Option<Seen>,
    published: bool,
}

impl Picture {
    /// `wavs`: this listen's new WAVs; `names`: every place a WAV takes or was given (a comparison's
    /// `--wav` name too, though nothing is written there). The hidden file is made first: it proves
    /// the folder can be written, and the volume tells by it which names are the picture's.
    fn new(path: &Path, inputs: &Inputs, wavs: &[&NewWav], names: &[Place]) -> Result<Picture> {
        let said = path.display();
        let place = place(path, "--png", inputs)?;
        let refuse = |why: &str| anyhow!("--png {said} {why}: nothing was rendered. Name a new file, or a picture m2 listen drew");
        let hidden = place.folder.join(hidden_name(&place.name));
        let unwritable = || format!("--png {said} can't be written, so nothing was rendered");
        let file = File::options().write(true).create_new(true).open(&hidden).with_context(unwritable)?;
        let drawing = match m2_os::fs::file_id_of(&file) {
            Ok(id) => id,
            Err(e) => {
                let _ = std::fs::remove_file(&hidden);
                return Err(e).with_context(unwritable);
            }
        };
        // From here a refusal removes the hidden file (`Drop`).
        let target = place.folder.join(&place.name);
        let mut picture =
            Picture { path: path.to_path_buf(), place, target, hidden, file: Some(file), drawing, was: None, published: false };
        if names.iter().any(|n| picture.takes(n)) {
            return Err(refuse("is also a --wav name"));
        }
        picture.was = match m2_os::fs::entry(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e).with_context(|| format!("--png {said} can't be read, so nothing was rendered")),
            Ok(e) if e.link => return Err(refuse("is a link, and m2 listen writes through none")),
            Ok(e) if !e.file => return Err(refuse("isn't a file")),
            Ok(e) if inputs.files.contains(&e.id) => return Err(refuse("is what this listen reads")),
            Ok(e) if wavs.iter().any(|w| w.id == e.id) => return Err(refuse("is also a --wav file")),
            Ok(e) if e.names > 1 => return Err(refuse("has other names (hard links), and m2 listen writes over none")),
            Ok(e) => {
                let (seen, png) = Seen::read(path).with_context(|| format!("--png {said} can't be read, so nothing was rendered"))?;
                if seen.id != e.id {
                    bail!("--png {said} changed while m2 listen looked at it, so nothing was rendered. Try again");
                }
                if !png {
                    return Err(refuse("isn't a PNG, and m2 listen replaces only a picture"));
                }
                Some(seen)
            }
        };
        Ok(picture)
    }

    /// Whether `n` is this picture's name, as the folder's volume compares names (AGENT-47): the
    /// same folder, and the same name or one the volume treats as the same (other capitals, another
    /// Unicode form), so that `n`'s hidden twin finds this picture's hidden file. The volume
    /// answers, so a name no file has taken yet counts too.
    fn takes(&self, n: &Place) -> bool {
        n.id == self.place.id
            && (n.name == self.place.name || m2_os::fs::entry(&n.folder.join(hidden_name(&n.name))).is_ok_and(|e| e.id == self.drawing))
    }

    /// Draw into the hidden file, push it to the disk, and put it at the path if what is there is
    /// still what was checked; else leave that as it is and say so.
    fn publish<T>(&mut self, draw: impl FnOnce(&mut dyn Write) -> Result<T>) -> Result<T> {
        let said = self.path.display();
        let file = self.file.take().context("a picture is drawn once")?;
        let mut out = BufWriter::new(file);
        let drawn = draw(&mut out).with_context(|| format!("drawing --png {said}"))?;
        let file = out.into_inner().map_err(|e| e.into_error()).with_context(|| format!("writing --png {said}"))?;
        m2_os::fs::push(&file).with_context(|| format!("writing --png {said}"))?;
        drop(file);
        match self.was {
            None => self.put_new()?,
            Some(seen) if !seen.at(&self.target) => return Err(self.changed()),
            Some(seen) => self.put_over(seen)?,
        }
        self.published = true;
        Ok(drawn)
    }

    fn changed(&self) -> anyhow::Error {
        anyhow!("--png {} changed while m2 listen ran, so it was left as it is", self.path.display())
    }

    /// Where nothing was: only where nothing is still. Where the volume can't rename so, the
    /// drawing is copied into a file made new at the path, never over one that came meanwhile.
    fn put_new(&self) -> Result<()> {
        let put = match m2_os::fs::rename(&self.hidden, &self.target, Rename::Excl) {
            Err(e) if e.kind() == ErrorKind::Unsupported => copy_new(&self.hidden, &self.target).map(|()| {
                let _ = std::fs::remove_file(&self.hidden);
            }),
            put => put,
        };
        match put {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(self.changed()),
            put => put.with_context(|| format!("writing --png {}", self.path.display())),
        }
    }

    /// Over the PNG checked: the two names swapped in one step where the volume can, so the PNG
    /// replaced is then at the hidden name, read again, and swapped back if it changed since the
    /// check; else removed. Where the volume can't swap, the check just made is the last.
    fn put_over(&self, seen: Seen) -> Result<()> {
        let writing = || format!("writing --png {}", self.path.display());
        match m2_os::fs::rename(&self.hidden, &self.target, Rename::Swap) {
            Ok(()) if seen.at(&self.hidden) => {
                let _ = std::fs::remove_file(&self.hidden);
                Ok(())
            }
            Ok(()) => match m2_os::fs::rename(&self.hidden, &self.target, Rename::Swap) {
                Ok(()) => Err(self.changed()),
                Err(e) => Err(e).with_context(|| {
                    format!(
                        "--png {} changed while m2 listen ran, and couldn't be put back: it is at {}, and the new picture at its path",
                        self.path.display(),
                        self.hidden.display()
                    )
                }),
            },
            Err(e) if e.kind() == ErrorKind::NotFound => Err(self.changed()),
            Err(e) if e.kind() == ErrorKind::Unsupported => std::fs::rename(&self.hidden, &self.target).with_context(writing),
            Err(e) => Err(e).with_context(writing),
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        // Only the drawing: after a swap that couldn't be put back, the hidden name holds the PNG
        // that was at the path.
        if !self.published && m2_os::fs::entry(&self.hidden).is_ok_and(|e| e.id == self.drawing) {
            let _ = std::fs::remove_file(&self.hidden);
        }
    }
}

/// `from`'s bytes in a file made new at `to`, pushed to the disk: never over a file there
/// (`AlreadyExists`). What it made goes again if the copy fails.
fn copy_new(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut out = File::options().write(true).create_new(true).open(to)?;
    let made = m2_os::fs::file_id_of(&out);
    let copied = File::open(from).and_then(|mut f| std::io::copy(&mut f, &mut out)).and_then(|_| m2_os::fs::push(&out));
    if copied.is_err() && made.is_ok_and(|id| m2_os::fs::entry(to).is_ok_and(|e| e.id == id)) {
        let _ = std::fs::remove_file(to);
    }
    copied
}

/// The open app, as far as a listen asked it.
enum Asked {
    /// Not asked: it doesn't have the song open, or the listen needs nothing from it.
    Not,
    /// Its state, for this song.
    Answered(Value),
    /// It has the song open, but didn't answer in time or couldn't be reached: its pid.
    Silent(u32),
}

impl Asked {
    /// Ask the app that has the song at `dir` open, when the listen needs its loop (`range`) or
    /// its mute and solo (`as_heard`), waiting no longer than [`PATIENCE`].
    fn of(dir: &Path, range: bool, as_heard: bool) -> Asked {
        if !range && !as_heard {
            return Asked::Not;
        }
        let Some(holder) = app::holder(dir) else { return Asked::Not };
        match app::looking_within(dir, &holder, PATIENCE) {
            Ok(a) => Asked::Answered(a.state().clone()),
            Err(_) => Asked::Silent(holder.pid),
        }
    }

    fn state(&self) -> Option<&Value> {
        match self {
            Asked::Answered(v) => Some(v),
            _ => None,
        }
    }

    /// What was read from the app, or instead of it, in words: None when it wasn't asked.
    fn said(&self, range: bool, as_heard: bool) -> Option<String> {
        let what = match (range, as_heard) {
            (true, true) => "its loop and its listening mute and solo",
            (true, false) => "its loop",
            _ => "its listening mute and solo",
        };
        match self {
            Asked::Not => None,
            Asked::Answered(_) => Some(format!("music2 has this song open: {what} were read from it")),
            Asked::Silent(pid) => Some(format!(
                "music2 has this song open (pid {pid}) but didn't answer in {} s: {what} were read from the song's .music2 files instead, \
                 which may not be what it plays",
                PATIENCE.as_secs()
            )),
        }
    }
}

/// The plugins whose window changed their sound, not saved yet, in the app's state: by their
/// track's and their own names where the view names them, else their node's.
fn unsaved_plugins(state: &Value) -> Vec<String> {
    let named = |node: &str| -> Option<String> {
        state["view"]["modules"].as_array()?.iter().find_map(|m| {
            let n = m["nodes"].as_array()?.iter().find(|n| n["plugin"].as_str() == Some(node))?;
            Some(format!("{}'s {}", m["label"].as_str()?, n["label"].as_str()?))
        })
    };
    let Some(plugins) = state["plugins"].as_object() else { return vec![] };
    plugins.iter().filter(|(_, p)| p["unsaved"] == json!(true)).map(|(node, _)| named(node).unwrap_or_else(|| node.clone())).collect()
}

/// One `m2 listen` at a time on this machine (AGENT-7): `~/.music2/listen.lock`, held while it
/// runs. A second waits, saying so.
fn one_at_a_time() -> Result<File> {
    let home = m2_os::dirs::home().context("no home folder for ~/.music2/listen.lock")?;
    let path = home.join(".music2").join("listen.lock");
    std::fs::create_dir_all(path.parent().expect("in .music2"))?;
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path)?;
    if !m2_os::fs::try_lock(&f).unwrap_or(true) {
        eprintln!("waiting for another m2 listen to finish (one at a time on a machine: {})", path.display());
        f.lock()?;
    }
    Ok(f)
}

/// What a listen renders, in music: its bars (from 1), its beats, and where it came from: `bars`,
/// `loop` or `song`. Each revision turns it into seconds of its own ([`span`]).
struct Range {
    bars: (u64, u64),
    beats: (f64, f64),
    from: &'static str,
}

/// A song with no clips has no bars to listen to.
const NO_CLIPS: &str = "the song has no clips, so it has no bars to listen to: m2 listen measures a song's bars up to the end of its last \
                        clip, or the loop when one is on";

/// The range `--bars` names, else the loop when one is on, else the whole song.
fn range(rev: &Revision, bars: Option<&str>, app: Option<&Value>, dir: &Path) -> Result<Range> {
    let data = &rev.compiled.data;
    let arr = &data.arrangement;
    let end = data.end();
    // The song's bars: as many as start before its last clip ends.
    let mut count = 0;
    while count < 100_000 && bar_start(arr, count) < end - 1e-9 {
        count += 1;
    }
    let ((first, last), beats, from) = match bars {
        Some(_) if count == 0 => bail!("{NO_CLIPS}"),
        Some(text) => {
            let bar = |s: &str| s.trim().parse::<u64>().ok().filter(|n| *n >= 1);
            let (a, b) = match text.split_once('-') {
                Some((a, b)) => (bar(a), bar(b)),
                None => (bar(text), bar(text)),
            };
            // Words that aren't bars aren't taken (AGENT-41); bars past the end are the song's answer.
            let (Some(a), Some(b)) = (a, b) else {
                return Err(crate::words::untaken(format!("--bars counts from 1: --bars 9-16 or --bars 9, not {text}")));
            };
            if b < a {
                return Err(crate::words::untaken(format!("--bars {text} ends before it starts")));
            }
            if b > count {
                let one = if count == 1 { "bar" } else { "bars" };
                bail!("the song has {count} {one}, so --bars {text} is past its end");
            }
            ((a, b), (bar_start(arr, a - 1), bar_start(arr, b)), "bars")
        }
        None => match looped(app, dir) {
            Some((start, stop)) => {
                let bar = |beat: f64| arr.bar_at(beat).0 + 1;
                ((bar(start), bar((stop - 1e-9).max(start))), (start, stop), "loop")
            }
            None if count == 0 => bail!("{NO_CLIPS}"),
            None => ((1, count), (0.0, end), "song"),
        },
    };
    Ok(Range { bars: (first, last), beats, from })
}

/// A range in one revision's seconds: where its render starts (its preroll), and the range.
struct Span {
    start: f64,
    from: f64,
    to: f64,
    preroll_bar: u64,
    /// The first bar of the range, counted from 1: the preroll ends where it starts.
    first_bar: u64,
}

/// `r` in `rev`'s own tempo and meter: bars named are those bars of it, and a loop or the whole
/// song the same beats.
fn span(rev: &Revision, r: &Range) -> Span {
    let data = &rev.compiled.data;
    let arr = &data.arrangement;
    let (beats, first) = match r.from {
        "bars" => ((bar_start(arr, r.bars.0 - 1), bar_start(arr, r.bars.1)), r.bars.0),
        _ => (r.beats, arr.bar_at(r.beats.0).0 + 1),
    };
    let preroll_bar = first.saturating_sub(PREROLL_BARS).max(1);
    let tempo = data.tempo();
    Span {
        start: tempo.seconds_at(bar_start(arr, preroll_bar - 1)),
        from: tempo.seconds_at(beats.0),
        to: tempo.seconds_at(beats.1),
        preroll_bar,
        first_bar: first,
    }
}

/// The loop's beats when one is on: the open app's, else the one `.music2/view.json` keeps.
fn looped(app: Option<&Value>, dir: &Path) -> Option<(f64, f64)> {
    let (start, end, on) = match app {
        Some(state) => {
            let l = &state["loop"];
            (l["start"].as_f64()?, l["end"].as_f64()?, l["on"].as_bool().unwrap_or(false))
        }
        None => {
            let ((start, end), on) = m2_server::graph::view_file::looped(dir)?;
            (start, end, on)
        }
    };
    (on && end > start).then_some((start, end))
}

/// The listening mute and solo, and where they were read.
struct Listening {
    set: Overlays,
    /// From the open app; else `.music2/overlays.json`.
    from_app: bool,
}

/// The listening mute and solo: the open app's, else `.music2/overlays.json`'s.
fn listening(app: Option<&Value>, dir: &Path) -> Listening {
    match app {
        Some(state) => {
            let keys =
                |k: &str| state["overlays"][k].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect();
            Listening { set: Overlays { mute: keys("mute"), solo: keys("solo") }, from_app: true }
        }
        None => Listening { set: overlay::read(dir), from_app: false },
    }
}

/// Each overlay site's value in `rev` that the mute and solo `set` give, by its tracks' keys (MON-3).
fn values(rev: &Revision, set: &Overlays) -> Vec<f32> {
    let flat = &rev.compiled.flat;
    let sites: Vec<overlay::Site> = flat.overlays.iter().map(|s| (s.module.clone(), s.into.clone())).collect();
    overlay::values(&sites, &flat.routes, set, &flat.muted, &overlay::tracks(rev))
}

/// The candidate of the Tx in `file`, checked on `s`, the read-only session that read the song as
/// it is, and written nowhere (AGENT-7). A Tx that doesn't read or apply is refused, as
/// `m2 tx --check` would.
fn checked(s: &mut Session, file: &str) -> Result<Arc<Revision>> {
    let mut tx = match crate::read_tx(file)? {
        Ok(tx) => tx,
        Err(d) => {
            let r = m2_session::Refusal::Rejected { diagnostics: d, unexpected: None };
            bail!("--with {file} isn't a Tx: nothing was rendered: {r}")
        }
    };
    crate::text_bases(s, &mut tx);
    let c = s.check(&tx).map_err(|r| anyhow::anyhow!("--with {file}: nothing was rendered: {r}"))?;
    Ok(Arc::new(c.candidate().duplicate()))
}

/// What `m2 listen` says of its own priority, as the OS has it (AGENT-7): its threads', and its
/// plugin host's when one runs.
fn priority() -> Value {
    let said = |b: Option<bool>| match b {
        Some(true) => json!("background"),
        Some(false) => json!("normal"),
        None => Value::Null,
    };
    json!({
        "threads": said(m2_os::process::in_background(std::process::id())),
        "plugin_host": m2_plugins::host_process().map_or(Value::Null, |pid| said(m2_os::process::in_background(pid))),
    })
}

fn merge(out: &mut Value, more: Value) {
    if let (Some(o), Value::Object(m)) = (out.as_object_mut(), more) {
        o.extend(m);
    }
}

/// In words: the range, how it was heard, the measures, and that they are numbers, not listening.
fn words(out: &Value, heard: &Heard, as_heard: Option<&Listening>, with: bool, app_open: bool) {
    let (a, b) = (out["bars"][0].as_u64().unwrap_or(1), out["bars"][1].as_u64().unwrap_or(1));
    let bars = if a == b { format!("bar {a}") } else { format!("bars {a}-{b}") };
    let from = match out["range"].as_str() {
        Some("loop") => " (the loop)",
        Some("song") => " (the whole song)",
        _ => "",
    };
    println!("{bars}{from}: {:.1} s from {:.1} s", heard.to - heard.from, heard.from);
    if let Some(words) = out["approximate"].as_str() {
        println!("approximate: {words}");
    }
    if let Some(words) = out["app"].as_str() {
        println!("app: {words}");
    }
    if let Some(h) = as_heard {
        let mut how = vec![];
        if !h.set.mute.is_empty() {
            how.push(format!("muted {}", h.set.mute.iter().cloned().collect::<Vec<_>>().join(", ")));
        }
        if !h.set.solo.is_empty() {
            how.push(format!("soloed {}", h.set.solo.iter().cloned().collect::<Vec<_>>().join(", ")));
        }
        let how = if how.is_empty() { "nothing muted or soloed".to_string() } else { how.join("; ") };
        let source = if h.from_app { "" } else { " (as .music2/overlays.json keeps it)" };
        println!("as you hear it{source}: {how}");
    }
    let unsaved: Vec<&str> = out["unsaved_plugins"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !unsaved.is_empty() {
        println!(
            "unsaved: {} changed in its window and not saved yet: this listen hears the saved state, not what plays in the app",
            unsaved.join(", ")
        );
    }
    if let Some(values) = out["values"].as_object() {
        let set: Vec<String> = values.iter().map(|(n, v)| format!("{n} = {}", crate::number(v.as_f64().unwrap_or(0.0)))).collect();
        println!("with {} (--value): as the game sets it, never written", set.join(", "));
    }
    if let Some(st) = out["stinger"].as_object() {
        println!(
            "stinger {}, take {} of {}, from the first beat of bar {a}, over the music (--stinger)",
            st["track"].as_str().unwrap_or(""),
            st["take"],
            st["takes"],
        );
    }
    if let Some(to) = out["to"].as_object() {
        let part = to["part"].as_str().unwrap_or("");
        let at = to["at"].as_str().unwrap_or("bar");
        let bars = (to["bars"][0].as_u64().unwrap_or(1), to["bars"][1].as_u64().unwrap_or(1));
        let bars = if bars.0 == bars.1 { format!("bar {}", bars.0) } else { format!("bars {}-{}", bars.0, bars.1) };
        let landed = &to["landed"];
        let place = format!("bar {} beat {}", landed["bar"], crate::number(landed["beat"].as_f64().unwrap_or(1.0)));
        let when = match to["in_range"].as_bool() {
            Some(true) => format!("{:.2} s in; from there {part} ({bars}) loops", landed["seconds"].as_f64().unwrap_or(0.0)),
            _ => "after these bars: listen to more bars to hear it".to_string(),
        };
        println!("to {part} (--to {part}@{at}): asked just after bar {a} starts, it lands on {place}, {when}");
    }
    if with {
        println!("with the change (--with), checked and never written: as it would be after it");
        if let Some(moved) = out["moved"].as_str() {
            println!("moved: {moved}");
        }
    }
    println!("{}", heard.words());
    if with {
        println!("{}", listen::difference_words(&out["difference"]));
    }
    for (label, result) in [("preview", out), ("before", &out["before"]), ("after", &out["after"])] {
        if let Some(path) = result["wav"]["path"].as_str() {
            println!("{label:<10}{path}");
        }
        if result["parts"].is_object() {
            parts::words(label, &result["parts"]);
        }
    }
    if let Some(p) = out["png"]["path"].as_str() {
        // AGENT-25: what the picture shows, so it can be read.
        let png = &out["png"];
        let blocks: Vec<&str> = png["blocks"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        println!(
            "picture   {p}: blocks top to bottom: {}; in each, 31 rows, a third of an octave each, 20 Hz at the bottom to 20 kHz at the \
             top; a column for each {} ms, left to right; a colour is a level: black at {} dBFS or quieter, through violet, magenta \
             and orange, to pale yellow at {} dBFS or louder",
            blocks.join(", "),
            png["column_ms"],
            listen::png::FLOOR,
            listen::png::TOP
        );
    }
    // AGENT-26: only the open app has a musician to play the bars, and a V to press.
    match app_open {
        true => println!(
            "These are measures, not listening. To hear them, point at the bars (m2 point <song> bars:{a}-{b} \"…\") and ask the musician \
             to play them; after a change, they press V to hear before and after."
        ),
        false => println!("These are measures, not listening."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for one test, removed after.
    struct Folder(PathBuf);

    impl Folder {
        fn new(tag: &str) -> Folder {
            let d = std::env::temp_dir().join(format!("m2-listen-unit-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Folder(d)
        }

        fn names(&self) -> Vec<String> {
            let mut all: Vec<String> =
                std::fs::read_dir(&self.0).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            all.sort();
            all
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn picture(at: &Path) -> Result<Picture> {
        Picture::new(at, &Inputs { song: None, files: vec![] }, &[], &[])
    }

    // AGENT-47: a picture is put in place only if what is at its path is still what was checked.
    // A file that came where nothing was, and a new file in place of the PNG checked, stay as they
    // are; the drawing is thrown away, and so is its hidden file. Unchanged, a redraw replaces the PNG.
    #[test]
    fn a_picture_leaves_a_path_that_changed_as_it_is() {
        let f = Folder::new("changed");
        let new = f.0.join("new.png");
        let mut p = picture(&new).unwrap();
        std::fs::write(&new, "theirs").unwrap();
        let e = p.publish(|to| Ok(to.write_all(b"\x89PNG\r\n\x1a\nmine")?)).unwrap_err();
        assert!(format!("{e:#}").contains("changed while m2 listen ran"), "{e:#}");
        drop(p);
        assert_eq!((std::fs::read(&new).unwrap(), f.names()), (b"theirs".to_vec(), vec!["new.png".to_owned()]));

        let old = f.0.join("old.png");
        std::fs::write(&old, b"\x89PNG\r\n\x1a\nold").unwrap();
        let mut p = picture(&old).unwrap();
        // Made before the old one goes, so it can't take the old one's index.
        let swap = f.0.join("swap");
        std::fs::write(&swap, b"\x89PNG\r\n\x1a\nanother").unwrap();
        std::fs::rename(&swap, &old).unwrap();
        assert!(p.publish(|to| Ok(to.write_all(b"\x89PNG\r\n\x1a\nmine")?)).is_err());
        drop(p);
        assert_eq!(std::fs::read(&old).unwrap(), b"\x89PNG\r\n\x1a\nanother");

        let mut p = picture(&old).unwrap();
        p.publish(|to| Ok(to.write_all(b"\x89PNG\r\n\x1a\nmine")?)).unwrap();
        drop(p);
        assert_eq!(
            (std::fs::read(&old).unwrap(), f.names()),
            (b"\x89PNG\r\n\x1a\nmine".to_vec(), vec!["new.png".to_owned(), "old.png".to_owned()])
        );
    }

    // AGENT-47: a drawing that fails (an encoder's error, a disk's) leaves the PNG that was there
    // as it was, and no hidden file.
    #[test]
    fn a_failed_drawing_keeps_the_old_picture() {
        let f = Folder::new("failed");
        let old = f.0.join("old.png");
        std::fs::write(&old, b"\x89PNG\r\n\x1a\nold").unwrap();
        let mut p = picture(&old).unwrap();
        assert_eq!(f.names().len(), 2, "the hidden file, made before anything renders");
        let e = p
            .publish(|to| -> Result<()> {
                to.write_all(b"\x89PNG half")?;
                bail!("the encoder failed")
            })
            .unwrap_err();
        assert!(format!("{e:#}").contains("the encoder failed"), "{e:#}");
        drop(p);
        assert_eq!((std::fs::read(&old).unwrap(), f.names()), (b"\x89PNG\r\n\x1a\nold".to_vec(), vec!["old.png".to_owned()]));
    }

    /// Write `bytes` into the file at `path` itself, as an editor saving in place does: the same
    /// file, cut to nothing first, never renamed.
    fn rewrite_in_place(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        File::options().write(true).truncate(true).open(path)?.write_all(bytes)
    }

    // AGENT-47 (the second review, reproduced twice on a Mac): a PNG rewritten in place while the
    // listen draws keeps its id, and was replaced all the same, its writer's bytes lost and the
    // listen said to succeed. Now it stays as its writer left it, whether its new bytes are no
    // picture or another PNG of the same length; the drawing and its hidden file go.
    #[test]
    fn a_picture_edited_in_place_is_kept() {
        let f = Folder::new("in-place");
        let old = f.0.join("old.png");
        for theirs in [&b"not a picture"[..], b"\x89PNG\r\n\x1a\nnew!"] {
            std::fs::write(&old, b"\x89PNG\r\n\x1a\nold!").unwrap();
            let id = m2_os::fs::file_id(&old).unwrap();
            let mut p = picture(&old).unwrap();
            let e = p
                .publish(|to| {
                    rewrite_in_place(&old, theirs)?;
                    Ok(to.write_all(b"\x89PNG\r\n\x1a\nmine")?)
                })
                .unwrap_err();
            assert!(format!("{e:#}").contains("changed while m2 listen ran"), "{e:#}");
            assert_eq!(m2_os::fs::file_id(&old).unwrap(), id, "the same file");
            drop(p);
            assert_eq!((std::fs::read(&old).unwrap(), f.names()), (theirs.to_vec(), vec!["old.png".to_owned()]));
        }
    }

    // AGENT-47: a PNG edited in place after the last check, just before the swap: the swap's own
    // second read of what it replaced finds it, and swaps it back, as its writer left it; the
    // drawing goes with its hidden file. Unedited, the swap puts the drawing in place, and the old
    // PNG goes.
    #[test]
    fn a_swap_puts_back_a_picture_edited_after_the_check() {
        let f = Folder::new("swap");
        let old = f.0.join("old.png");
        std::fs::write(&old, b"\x89PNG\r\n\x1a\nold!").unwrap();
        let p = picture(&old).unwrap();
        rewrite_in_place(&old, b"\x89PNG\r\n\x1a\nnew!").unwrap();
        let e = p.put_over(p.was.unwrap()).unwrap_err();
        assert!(format!("{e:#}").contains("changed while m2 listen ran"), "{e:#}");
        drop(p);
        assert_eq!((std::fs::read(&old).unwrap(), f.names()), (b"\x89PNG\r\n\x1a\nnew!".to_vec(), vec!["old.png".to_owned()]));

        let mut p = picture(&old).unwrap();
        p.file.take().unwrap().write_all(b"\x89PNG\r\n\x1a\nmine").unwrap();
        p.put_over(p.was.unwrap()).unwrap();
        p.published = true;
        drop(p);
        assert_eq!((std::fs::read(&old).unwrap(), f.names()), (b"\x89PNG\r\n\x1a\nmine".to_vec(), vec!["old.png".to_owned()]));
    }

    // AGENT-47: where a volume can't rename only where nothing is, a new picture is copied into a
    // file made new at its path, and never over a file that came there meanwhile, which stays as
    // it is. The first build renamed over it.
    #[test]
    fn a_new_picture_is_never_copied_over_a_file() {
        let f = Folder::new("copy");
        let (from, to) = (f.0.join("drawn"), f.0.join("new.png"));
        std::fs::write(&from, b"\x89PNG\r\n\x1a\nmine").unwrap();
        copy_new(&from, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"\x89PNG\r\n\x1a\nmine");
        std::fs::write(&to, b"theirs").unwrap();
        assert_eq!(copy_new(&from, &to).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&to).unwrap(), b"theirs");
    }

    /// Whether the volume of `dir` treats capitals as the same letters: a probe file made there,
    /// looked up in other capitals, then removed.
    fn ignores_capitals(dir: &Path) -> bool {
        let probe = dir.join("capitals-probe");
        let made = m2_os::fs::file_id_of(&File::options().write(true).create_new(true).open(&probe).unwrap()).unwrap();
        let one = m2_os::fs::entry(&dir.join("CAPITALS-PROBE")).is_ok_and(|e| e.id == made);
        std::fs::remove_file(&probe).unwrap();
        one
    }

    // AGENT-47 (the second review, reproduced twice on a Mac volume that ignores capitals):
    // `--png MIX.wav` drew at a comparison's `--wav mix.wav`, a name no file had taken yet. A name
    // is the picture's where its volume says so: the picture's hidden file answers to the other
    // name's hidden twin. This volume is asked how it compares capitals; where it tells them apart,
    // a hard link stands in for a volume that doesn't, making the two hidden names one file. The
    // same name is the picture's in any spelling of its folder, and refused before anything
    // renders, leaving nothing; another name, or the same in another folder, never is.
    #[test]
    fn a_picture_knows_the_names_its_volume_treats_as_one() {
        let f = Folder::new("names");
        std::fs::create_dir(f.0.join("x")).unwrap();
        let inputs = Inputs { song: None, files: vec![] };
        let at = |name: &str| place(&f.0.join(name), "--wav", &inputs).unwrap();
        let p = picture(&f.0.join("MIX.wav")).unwrap();
        assert!(p.takes(&at("MIX.wav")) && p.takes(&at("x/../MIX.wav")));
        assert!(!p.takes(&at("other.wav")) && !p.takes(&at("x/MIX.wav")));
        let folds = ignores_capitals(&f.0);
        assert_eq!(p.takes(&at("mix.wav")), folds);
        if !folds {
            std::fs::hard_link(&p.hidden, f.0.join(hidden_name("mix.wav".as_ref()))).unwrap();
            assert!(p.takes(&at("mix.wav")));
            assert!(!p.takes(&at("max.wav")));
        }
        drop(p);
        for name in ["mix.wav", "MIX.wav"] {
            std::fs::remove_file(f.0.join(hidden_name(name.as_ref()))).ok();
        }
        let e = Picture::new(&f.0.join("y.png"), &inputs, &[], &[at("x/../y.png")]).err().unwrap();
        assert!(format!("{e:#}").contains("is also a --wav name"), "{e:#}");
        assert_eq!(f.names(), ["x"]);
    }

    // The review of ag-listen, F12: the song, then flags it knows, each once, a value after each
    // that takes one; --tracks keeps each key once.
    #[test]
    fn the_arguments_are_what_m2_listen_knows() {
        let of = |s: &str| args(&s.split(' ').map(str::to_string).collect::<Vec<_>>());
        let a = of("listen song --bars 2-3 --tracks kick,bass,kick --as-heard --json").unwrap();
        assert_eq!((a.dir, a.bars.as_deref(), a.tracks), (PathBuf::from("song"), Some("2-3"), Some(vec!["kick".into(), "bass".into()])));
        assert!(a.as_heard && a.json && a.with.is_none() && a.png.is_none());
        for (bad, says) in [
            ("listen song --bras 1-2", "--bras"),
            ("listen song --track kick", "--track"),
            ("listen song --bars 2 --png --json", "--png needs a value"),
            ("listen song --png", "--png needs a value"),
            ("listen song --bars 1 --bars 2", "named twice"),
            ("listen song other", "one song"),
            ("listen --json", "m2 listen <project>"),
        ] {
            let e = of(bad).err().map(|e| e.to_string()).unwrap_or_default();
            assert!(e.contains(says), "{bad}: {e}");
        }
    }

    // The review of ag-listen, F17: the plugins whose window changed their sound, not saved yet, as
    // the app's state says, by their names in the view.
    #[test]
    fn the_unsaved_plugins_are_named() {
        let state = json!({
            "plugins": {"p/n2": {"window": "open", "latched": [], "unsaved": true}, "q/n1": {"window": "closed", "latched": [], "unsaved": false}},
            "view": {"modules": [{"label": "Lead", "nodes": [{"label": "Probe", "plugin": "p/n2"}]}]},
        });
        assert_eq!(unsaved_plugins(&state), ["Lead's Probe"]);
        assert_eq!(unsaved_plugins(&json!({})), Vec::<String>::new());
    }
}
