//! `m2 compare` (AGENT-48, AGENT-49): the song as it is and with a change (`--with`, a Tx it checks
//! and never writes), or two audio files, matched in loudness: the numbers in words or in JSON,
//! and with `--wav` a file of each side, its gain said. Its design is
//! `docs/designs/compare/design.md`.
//!
//! What is fair is decided in one place, [`m2_editor::compare`] (AGENT-52), for this command and
//! for the app's V: every gain, the loudness both sides end at, the reason there is none and each
//! number's rounding come from there. This file reads the words given, makes the files and says
//! what was found. It runs as `m2 listen` does, with its helpers ([`crate::listen`]): a process of
//! its own at background priority, one at a time on the machine, the open app only asked.
//!
//! `--blind` writes the two sides with no name, in an order drawn at random. Nothing it says
//! depends on that order: which file is which is in the key alone.

use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, anyhow, bail};
use m2_editor::compare::{self, Match, NOTHING, Options, Pair, Sides};
use m2_editor::render::Threads;
use m2_runtime::decode::{Header, Kind};
use m2_song::Sha;
use serde_json::{Value, json};

use crate::listen::{self, Asked, Listening};
use crate::outputs::{Inputs, NewFile, fits_a_wav, place, taken};
use crate::words::{self, untaken};

/// This command, in what it says.
const M2_COMPARE: &str = "m2 compare";
/// The sides of a song's compare, as they are written, and as the words of the match name them.
const SONG_SIDES: ([&str; 2], [&str; 2]) = (["before", "after"], ["Before", "After"]);
/// The sides of two files.
const FILE_SIDES: [&str; 2] = ["a", "b"];

/// What `m2 compare` was asked.
struct Args {
    /// A song's folder, or two files.
    places: Vec<PathBuf>,
    with: Option<String>,
    bars: Option<String>,
    as_heard: bool,
    /// DIAG-9: refuse a song with a part left out, as it is or with the change.
    strict: bool,
    options: Options,
    out: Option<Output>,
    json: bool,
}

/// The files asked for.
struct Output {
    wav: PathBuf,
    /// Which of each side: as it is (true), turned down to match (false), or both, in this order.
    raws: &'static [bool],
    /// Blind, and where its key goes.
    key: Option<PathBuf>,
}

impl Args {
    /// The words after `compare`, which its usage took (AGENT-41): what a value can't be, and what
    /// is only for the files, is refused here.
    fn read(args: &[String]) -> Result<Args> {
        // Only the blind form has `--key`, and it hasn't `--target` or `--ceiling`.
        let blind = args.iter().any(|w| w == "--blind");
        let places: Vec<PathBuf> = words::places(args).into_iter().map(PathBuf::from).collect();
        let song = places.len() == 1;
        let of_song = |name: &str| if song { words::value(args, name) } else { None };
        let wav = words::value(args, "--wav");
        let levels = words::value(args, "--levels");
        let raws: &[bool] = match levels.as_deref() {
            None | Some("matched") => &[false],
            Some("raw") => &[true],
            Some("both") if !blind => &[false, true],
            Some(other) if blind => return Err(untaken(format!("--levels takes matched or raw with --blind, not {other}"))),
            Some(other) => return Err(untaken(format!("--levels takes matched, raw or both, not {other}"))),
        };
        let mut options = Options::default();
        if !blind {
            options.target = decibels(args, "--target", "a loudness in LUFS, such as -15")?;
            options.ceiling = decibels(args, "--ceiling", "a true peak in dBTP, 0 or under, such as -1")?;
            if options.ceiling.is_some_and(|c| c > 0.0) {
                return Err(untaken("--ceiling takes a true peak in dBTP, 0 or under, such as -1: over 0 the files would clip"));
            }
        }
        if wav.is_none() {
            let given = [("--levels", levels.is_some()), ("--target", options.target.is_some()), ("--ceiling", options.ceiling.is_some())];
            if let Some((flag, _)) = given.iter().find(|(_, given)| *given) {
                return Err(untaken(format!("{flag} is for the files: give --wav too, such as --wav out.wav")));
            }
        }
        let key = if blind { words::value(args, "--key").map(PathBuf::from) } else { None };
        Ok(Args {
            with: of_song("--with"),
            bars: of_song("--bars"),
            as_heard: song && words::on(args, "--as-heard"),
            strict: song && words::on(args, "--strict"),
            options,
            out: wav.map(|wav| Output { wav: PathBuf::from(wav), raws, key }),
            json: words::on(args, "--json"),
            places,
        })
    }
}

/// The number `flag` was given, when it was: `what` says what it takes.
fn decibels(args: &[String], flag: &str, what: &str) -> Result<Option<f64>> {
    let Some(word) = words::value(args, flag) else { return Ok(None) };
    match word.parse::<f64>().ok().filter(|v| v.is_finite()) {
        Some(v) => Ok(Some(v)),
        None => Err(untaken(format!("{flag} takes {what}, not {word}"))),
    }
}

/// `m2 compare <project> --with …`, or `m2 compare <a.wav> <b.wav> …`.
pub fn compare(args: &[String]) -> Result<()> {
    let a = Args::read(args)?;
    listen::in_background();
    match &a.places[..] {
        [song] => compare_song(&a, song),
        [one, two] => compare_files(&a, [one, two]),
        _ => bail!("{M2_COMPARE} takes a song, or two files"),
    }
}

/// The song at `dir` as it is, and with the change.
fn compare_song(a: &Args, dir: &Path) -> Result<()> {
    if dir.is_file() {
        bail!("{M2_COMPARE} --with is for a song: {} is a file. Two files are compared with {M2_COMPARE} <a.wav> <b.wav>", dir.display());
    }
    let with = a.with.as_deref().context("a song is compared with a change: --with <tx.json>")?;
    let tx: Vec<&Path> = if with == "-" { vec![] } else { vec![Path::new(with)] };
    let inputs = Inputs::of(M2_COMPARE, Some(dir), &tx)?;
    let files = a.out.as_ref().map(|out| Files::claim(out, SONG_SIDES.0, &inputs)).transpose()?;
    // The open app before the lock, as a listen asks it: a busy one holds up no other.
    let app = Asked::of(dir, a.bars.is_none(), a.as_heard);
    let _one = listen::one_at_a_time("m2 listen or m2 compare")?;
    let mut s = crate::reader(dir)?;
    let before = Arc::new(s.accepted().duplicate());
    let after = listen::checked(&mut s, with)?;
    // DIAG-9: before anything is rendered or written, and before the bars: a song whose only clips
    // are left out has none.
    if a.strict {
        listen::whole(&s, &before, Some(&*after), a.json)?;
    }
    let range = listen::range(&before, a.bars.as_deref(), app.state(), dir, M2_COMPARE)?;
    let heard_as = a.as_heard.then(|| listen::listening(app.state(), dir));
    if a.out.is_some() {
        for rev in [&before, &after] {
            let span = range.span(rev);
            listen::bars_fit(span.from, span.to, rev.project.sample_rate(), "")?;
        }
    }
    let overlays = heard_as.as_ref().map(|h| listen::overlaid(h.set.clone()));
    let sides = Sides::Song { revs: [before, after], packages: &s.packages, range, overlays, threads: Threads::Beside };
    let pair = compare::pair(sides, SONG_SIDES.1, &a.options, &AtomicBool::new(false))?;
    let about = json!({
        "song": dir.canonicalize().unwrap_or(dir.to_path_buf()),
        "beats": [range.beats.0, range.beats.1],
        "range": range.named.word(),
        "as_heard": a.as_heard,
        "app": app.said(a.bars.is_none(), a.as_heard),
    });
    let mut report = Report::of(SONG_SIDES.0, &pair, about)?;
    if a.strict {
        report.out["ok"] = json!(true);
    }
    if let Some(h) = &heard_as {
        listen::merge(&mut report.out, json!({"muted": h.set.mute, "soloed": h.set.solo}));
    }
    if let Some(state) = app.state() {
        report.out["unsaved_plugins"] = json!(listen::unsaved_plugins(state));
    }
    report.blind = format!("{}: the song as it is, and with the change", listen::bars_words(&report.out));
    report.nothing = "Nothing was played, and the song is as it was.";
    report.heard_as = heard_as;
    report.finish(a, &pair, files)
}

/// Two files, each whole.
fn compare_files(a: &Args, paths: [&PathBuf; 2]) -> Result<()> {
    let name = |p: &PathBuf| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
    let names = paths.map(name);
    let mut headers = vec![];
    for (path, name) in paths.iter().zip(&names) {
        if path.is_dir() {
            bail!("{M2_COMPARE} compares two WAV or FLAC files: {name} is a folder. A song is compared with a change, --with <tx.json>");
        }
        if m2_runtime::decode::kind_of(path).with_context(|| format!("reading {}", path.display()))?.is_none() {
            bail!(
                "{M2_COMPARE} compares two WAV or FLAC files: {name} is neither (music2 has no MP3 decoder). Compare the WAV or FLAC it was made from."
            );
        }
        let header = m2_runtime::decode::header_of(path).with_context(|| format!("reading {name}"))?;
        if a.out.is_some() && !fits_a_wav(header.frames) {
            bail!("--wav: {name} won't fit in one WAV. Choose a shorter file.");
        }
        headers.push(header);
    }
    let inputs = Inputs::of(M2_COMPARE, None, &paths.map(PathBuf::as_path))?;
    let files = a.out.as_ref().map(|out| Files::claim(out, FILE_SIDES, &inputs)).transpose()?;
    let _one = listen::one_at_a_time("m2 listen or m2 compare")?;
    let called = [0, 1].map(|i| format!("{} ({})", FILE_SIDES[i], names[i]));
    let sides = Sides::Files(paths.map(PathBuf::clone));
    let pair = compare::pair(sides, [&called[0], &called[1]], &a.options, &AtomicBool::new(false))?;
    let mut report = Report::of(FILE_SIDES, &pair, json!({}))?;
    for (i, letter) in LETTERS.iter().enumerate() {
        let Header { kind, channels, rate, bits, .. } = headers[i];
        let kind = match kind {
            Kind::Wav => "WAV",
            Kind::Flac => "FLAC",
        };
        let file = paths[i].canonicalize().unwrap_or(paths[i].clone());
        listen::merge(&mut report.out[letter], json!({"file": file, "kind": kind, "rate": rate, "channels": channels, "bits": bits}));
    }
    report.blind = format!("{} and {}, each whole", names[0], names[1]);
    report.names = Some(names);
    report.finish(a, &pair, files)
}

// ---------------------------------------------------------------- the files

/// A side's file, made new before anything renders.
struct Claimed {
    side: usize,
    raw: bool,
    file: NewFile,
}

/// The files a compare writes, each made new before anything renders (AGENT-47), and removed again
/// unless all of them are written: dropped, each goes that isn't done.
struct Files {
    /// In the order they are written: blind, 1 then 2.
    wavs: Vec<Claimed>,
    /// Blind (AGENT-49): which file is which.
    key: Option<NewFile>,
}

impl Files {
    /// The files `out` asks for, of the sides so named: `out.before.wav`, or blind `out.1.wav`.
    fn claim(out: &Output, sides: [&str; 2], inputs: &Inputs) -> Result<Files> {
        let wav = place(&out.wav, "--wav", inputs)?;
        if let Some(key) = &out.key {
            // The folder the files are in is handed over as it is, with the folders in it.
            let at = place(key, "--key", inputs)?;
            if at.folder.ancestors().any(|f| m2_os::fs::file_id(f).is_ok_and(|f| f == wav.id)) {
                return Err(untaken(format!(
                    "--key {} is in the folder of the files, so who gets them would get the answer: name a file in another folder",
                    key.display()
                )));
            }
        }
        // The name itself is only what the files are named from, but one that is there was likely meant.
        if m2_os::fs::entry(&out.wav).is_ok() {
            return Err(taken(&out.wav, "--wav", inputs));
        }
        let claim = |side: usize, raw: bool, name: String| -> Result<Claimed> {
            Ok(Claimed { side, raw, file: NewFile::new(&out.wav.with_extension(name), "--wav", inputs)? })
        };
        let Some(key) = &out.key else {
            let both = out.raws.len() > 1;
            let name = |side: usize, raw: bool| format!("{}{}.wav", sides[side], if both && raw { ".raw" } else { "" });
            let wavs = out.raws.iter().flat_map(|&raw| [0, 1].map(|side| claim(side, raw, name(side, raw))));
            return Ok(Files { wavs: wavs.collect::<Result<_>>()?, key: None });
        };
        let raw = out.raws[0];
        let wavs = draw()?.iter().zip(["1.wav", "2.wav"]).map(|(&side, name)| claim(side, raw, name.to_string())).collect::<Result<_>>()?;
        Ok(Files { wavs, key: Some(NewFile::new(key, "--key", inputs)?) })
    }

    /// Write each side of `pair` at its gain, and say of each what it is and what it reads.
    fn write(&self, pair: &Pair, sides: [&str; 2]) -> Result<Vec<Value>> {
        let compared = &pair.compared;
        let mut said = vec![];
        for Claimed { side, raw, file } in &self.wavs {
            let reading = [&compared.a, &compared.b][*side];
            let gain = if *raw { 0.0 } else { compared.gains()[*side] };
            let sound = &pair.sounds[*side];
            // What this file reads: a raw one over 0 dBFS is cut off there, and reads less than its sound.
            let with_gain = match reading.matched {
                Some(read) if reading.gain == Some(gain) => read,
                _ => sound.written(gain, &AtomicBool::new(false))?.level(),
            };
            said.push(json!({
                "path": file.path, "side": sides[*side], "levels": levels_word(*raw), "gain": gain,
                "without_gain": reading.own, "with_gain": with_gain,
                "rate": sound.rate, "channels": 2, "bits": 24, "frames": sound.frames.len(),
            }));
        }
        // Every file is measured before the first is written, and all say one time (AGENT-49): how
        // long a side took to measure would tell which it is.
        for Claimed { side, raw, file } in &self.wavs {
            let gain = if *raw { 0.0 } else { compared.gains()[*side] };
            pair.sounds[*side].write(BufWriter::new(&file.file), gain).with_context(|| format!("writing {}", file.path.display()))?;
        }
        let now = std::time::SystemTime::now();
        for Claimed { file, .. } in &self.wavs {
            // A disk that can't: they were written one after the other, whichever is first.
            let _ = file.file.set_modified(now);
        }
        Ok(said)
    }

    /// All of the command's work is done: keep them.
    fn keep(mut self) {
        for file in self.wavs.iter_mut().map(|w| &mut w.file).chain(&mut self.key) {
            file.done = true;
        }
    }
}

fn levels_word(raw: bool) -> &'static str {
    if raw { "raw" } else { "matched" }
}

/// Which side is 1 and which 2, by the operating system's random numbers, drawn anew at each run
/// (AGENT-49). No order is guessed when it gives none.
fn draw() -> Result<[usize; 2]> {
    compare::order(|bytes| {
        // The mirror test needs both orders of one pair. Debug builds only: a release `m2` always draws.
        #[cfg(debug_assertions)]
        if let Some(first) = std::env::var_os("M2_BLIND_FIRST") {
            bytes.fill(u8::from(first == "2"));
            return Ok(());
        }
        getrandom::fill(bytes)
    })
    .map_err(|e| anyhow!("--blind needs the operating system's random numbers, and it gave none ({e}): nothing was rendered"))
}

// ---------------------------------------------------------------- what it says

/// The sides' names in the JSON, whatever they are of.
const LETTERS: [&str; 2] = ["a", "b"];

/// What a compare found: its JSON, and what only the words need.
struct Report {
    out: Value,
    sides: [&'static str; 2],
    /// Two files' names, as each is said.
    names: Option<[String; 2]>,
    /// What was compared, said without saying which file is which.
    blind: String,
    /// What it didn't do.
    nothing: &'static str,
    heard_as: Option<Listening>,
}

impl Report {
    /// Of `pair`, with `about` what was compared.
    fn of(sides: [&'static str; 2], pair: &Pair, about: Value) -> Result<Report> {
        let mut out = serde_json::to_value(&pair.compared)?;
        listen::merge(&mut out, about);
        for (i, letter) in LETTERS.iter().enumerate() {
            listen::merge(&mut out[letter], json!({"side": sides[i], "seconds": seconds(pair, i)}));
        }
        Ok(Report { out, sides, names: None, blind: String::new(), nothing: "Nothing was played.", heard_as: None })
    }

    /// Write the files asked for, then say all of it: in JSON, or in words.
    fn finish(mut self, a: &Args, pair: &Pair, files: Option<Files>) -> Result<()> {
        let raw_only = a.out.as_ref().is_some_and(|out| out.raws == [true]);
        if let (Some(why), Some(_), false) = (&pair.compared.why, &files, raw_only) {
            bail!("Not matched: {why}. No file was written: --levels raw writes both sides as they are.");
        }
        self.out["files"] = match &files {
            Some(files) => json!(files.write(pair, self.sides)?),
            None => json!([]),
        };
        self.out["priority"] = listen::priority();
        let blind = match files.as_ref().and_then(|f| f.key.as_ref()) {
            Some(key) => Some(self.write_key(pair, key, raw_only)?),
            None => None,
        };
        if let Some(files) = files {
            files.keep();
        }
        let said = blind.as_ref().unwrap_or(&self.out);
        if a.json {
            println!("{}", serde_json::to_string_pretty(said)?);
            return Ok(());
        }
        let lines = match blind {
            Some(blind) => self.blind_words(&blind),
            None => self.words(a.out.is_some(), raw_only, pair.compared.matched.as_ref()),
        };
        println!("{}", lines.join("\n"));
        Ok(())
    }

    /// The report in words, a line each.
    fn words(&self, wrote: bool, raw_only: bool, matched: Option<&Match>) -> Vec<String> {
        let out = &self.out;
        let mut lines = vec![];
        match &self.names {
            Some(names) => {
                for (i, letter) in LETTERS.iter().enumerate() {
                    let side = &out[letter];
                    let channels = match side["channels"].as_u64() {
                        Some(1) => "mono".to_string(),
                        Some(2) => "stereo".to_string(),
                        n => format!("{} channels, the first two compared", n.unwrap_or(0)),
                    };
                    lines.push(format!("{letter}: {}, {:.1} s, {} Hz, {channels}", names[i], number(&side["seconds"]), side["rate"]));
                }
            }
            None => lines.push(format!("{}, {:.1} s", listen::bars_words(out), number(&out["a"]["seconds"]))),
        }
        lines.extend(self.rows());
        let gains = |m: &Match| both_decimals(&m.gains);
        let start = self.approximate();
        match (matched, raw_only) {
            (Some(m), true) => {
                let [a, b] = gains(m);
                let target = number(&out["match"]["target"]);
                lines.push(format!("raw: each side as it is. Matched at {target:.1} LUFS, the gains would be {a} and {b} dB.{start}"));
            }
            (Some(_), false) => lines.push(format!("matched at {:.1} LUFS.{start}", number(&out["match"]["target"]))),
            (None, raw) => {
                if raw {
                    lines.push("raw: each side as it is.".to_string());
                }
                lines.push(format!("Not matched: {}.{start}", out["why"].as_str().unwrap_or_default()));
            }
        }
        lines.extend(strings(&out["says"]));
        lines.extend(out["left_over"].as_f64().map(left_words));
        lines.extend(out["moved"].as_str().map(|moved| format!("moved: {moved}")));
        lines.extend(self.how());
        if !wrote {
            lines.push("No file was written: --wav out.wav writes both sides.".to_string());
        }
        lines.push(self.nothing.to_string());
        lines
    }

    /// A line for each file, or for each side when there are none: what it reads as it is, the gain
    /// put on, and its path.
    fn rows(&self) -> Vec<String> {
        let files: Vec<&Value> = self.out["files"].as_array().into_iter().flatten().collect();
        // A row's side in the JSON, its gain, and the file.
        let rows: Vec<(usize, Option<f64>, Option<&Value>)> = match files.is_empty() {
            true => (0..2).map(|i| (i, self.out[LETTERS[i]]["gain"].as_f64(), None)).collect(),
            false => {
                let side = |f: &Value| usize::from(f["side"] == self.sides[1]);
                files.iter().map(|f| (side(f), f["gain"].as_f64(), Some(*f))).collect()
            }
        };
        let kinds = files.iter().any(|f| f["levels"] == "raw");
        let gains = decimals(&rows.iter().filter_map(|r| r.1).collect::<Vec<_>>());
        let level = |i: usize, what: &str| self.out[LETTERS[i]][what].as_f64().map(|v| format!("{:.1}", v + 0.0));
        let levels: Vec<[Option<String>; 2]> = rows.iter().map(|r| [level(r.0, "lufs"), level(r.0, "true_peak")]).collect();
        let wide = |of: usize| levels.iter().filter_map(|l| l[of].as_ref()).map(String::len).max().unwrap_or(0);
        let (lufs, peak) = (wide(0), wide(1));
        let name = self.sides.iter().map(|s| s.len()).max().unwrap_or(0);
        let mut gains = gains.into_iter();
        let mut lines = vec![];
        for ((side, gain, file), said) in rows.into_iter().zip(levels) {
            let [loud, high] = said;
            let loud = loud.map_or("no loudness".to_string(), |l| format!("{l:>lufs$} LUFS"));
            let high = high.map_or("no peak".to_string(), |p| format!("peak {p:>peak$} dBTP"));
            let gain = gain.and_then(|_| gains.next()).map_or("no gain".to_string(), |g| format!("gain {g} dB"));
            let mut line = format!("{:<name$}  {loud}, {high}   {gain}", self.sides[side]);
            if let Some(file) = file {
                let kind = if kinds { format!(", {}", file["levels"].as_str().unwrap_or_default()) } else { String::new() };
                // As wide as ", matched", so that the paths line up when both kinds are there.
                let wide = if files.iter().any(|f| f["levels"] != file["levels"]) { 9 } else { 0 };
                line.push_str(&format!("{kind:<wide$}   {}", file["path"].as_str().unwrap_or_default()));
            }
            lines.push(line);
        }
        lines
    }

    /// Why it isn't exactly the song's (AGENT-32), as the end of a line: where it began. The JSON says
    /// what that leaves out.
    fn approximate(&self) -> String {
        let why = self.out["approximate"].as_str().and_then(|why| why.split(", ").next());
        why.map_or(String::new(), |why| format!(" Approximate: {why}."))
    }

    /// How it was heard: what the app was asked, what is muted and soloed, plugins not saved yet.
    fn how(&self) -> Vec<String> {
        let mut lines: Vec<String> = self.out["app"].as_str().map(|app| format!("app: {app}")).into_iter().collect();
        lines.extend(self.heard_as.as_ref().map(Listening::words));
        lines.extend(listen::unsaved_words(&self.out, "compare"));
        lines
    }
}

/// How many seconds side `i` lasts, to a thousandth.
fn seconds(pair: &Pair, i: usize) -> f64 {
    let sound = &pair.sounds[i];
    (sound.frames.len() as f64 / sound.rate as f64 * 1000.0).round() / 1000.0
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect()
}

/// Gains as they are, in whole hundredths: each with as many decimals as the one that needs the
/// most, one at least, and as wide as the widest.
fn decimals(gains: &[f64]) -> Vec<String> {
    let tenths = gains.iter().all(|g| ((g * 100.0).round() as i64) % 10 == 0);
    let places = if tenths { 1 } else { 2 };
    let said: Vec<String> = gains.iter().map(|g| format!("{:.places$}", g + 0.0)).collect();
    let wide = said.iter().map(String::len).max().unwrap_or(0);
    said.into_iter().map(|g| format!("{g:>wide$}")).collect()
}

/// Two gains in a sentence.
fn both_decimals(gains: &[f64; 2]) -> [String; 2] {
    let said = decimals(gains);
    [0, 1].map(|i| said[i].trim_start().to_string())
}

/// How much is left of the change once its loudness is taken away.
fn left_words(left: f64) -> String {
    if left <= NOTHING {
        return "once matched, nothing differs".to_string();
    }
    format!("once matched, what differs is {:.1} dB {} the song", left.abs(), if left > 0.0 { "over" } else { "under" })
}

// ---------------------------------------------------------------- blind

impl Report {
    /// Write the key (AGENT-49), all of the report with which file is which and both files' SHA-256,
    /// and give what may be said instead: the same whichever side is 1.
    fn write_key(&self, pair: &Pair, key: &NewFile, raw: bool) -> Result<Value> {
        let may_tell = may_tell(pair, raw);
        let mut whole = self.out.clone();
        let mut shown = vec![];
        for (i, file) in whole["files"].as_array_mut().into_iter().flatten().enumerate() {
            let path = file["path"].as_str().unwrap_or_default().to_string();
            file["number"] = json!(i + 1);
            file["sha256"] = json!(Sha::of_file(Path::new(&path)).with_context(|| format!("reading {path}"))?.hex());
            shown.push(json!({"number": i + 1, "path": path, "levels": file["levels"], "channels": 2, "bits": 24}));
        }
        for i in 0..2 {
            whole[(i + 1).to_string()] = whole["files"][i]["side"].clone();
        }
        whole["may_tell"] = json!(may_tell);
        let writing = || format!("writing --key {}", key.path.display());
        let mut to = BufWriter::new(&key.file);
        writeln!(to, "{}", serde_json::to_string_pretty(&whole)?).and_then(|()| to.flush()).with_context(writing)?;

        let mut said =
            json!({"blind": true, "compared": self.blind, "matched": !raw, "may_tell": may_tell, "key": key.path, "files": shown});
        // Only what is of both sides alike. No number, gain or name of one, nor a word about one.
        for name in
            ["ok", "song", "bars", "beats", "range", "approximate", "as_heard", "muted", "soloed", "app", "unsaved_plugins", "priority"]
        {
            if let Some(v) = self.out.get(name) {
                said[name] = v.clone();
            }
        }
        if !lengths_differ(pair) {
            said["seconds"] = self.out["a"]["seconds"].clone();
        }
        Ok(said)
    }

    /// A blind report in words: what was compared, the two files, and where the key is.
    fn blind_words(&self, said: &Value) -> Vec<String> {
        let seconds = said["seconds"].as_f64().map_or(String::new(), |s| format!(", {s:.1} s each"));
        let mut lines = vec![format!("{}{seconds}", self.blind), "blind: which is 1 and which is 2 was drawn at random".to_string()];
        for file in said["files"].as_array().into_iter().flatten() {
            lines.push(format!("{}  {}", file["number"], file["path"].as_str().unwrap_or_default()));
        }
        let start = self.approximate();
        match said["matched"] == true {
            true => lines.push(format!("matched in loudness, by the meter.{start}")),
            false => lines.push(format!("raw: each side as it is.{start}")),
        }
        lines.extend(strings(&said["may_tell"]));
        lines.extend(self.how());
        lines.push(format!("which is which, and every number: {}. Keep it from who listens.", said["key"].as_str().unwrap_or_default()));
        lines.push(self.nothing.to_string());
        lines
    }
}

/// What the files can't hide (AGENT-49): two that aren't matched, or not as long, or not at one
/// sample rate.
fn may_tell(pair: &Pair, raw: bool) -> Vec<&'static str> {
    let [a, b] = &pair.sounds;
    let mut may = vec![];
    if raw {
        may.push("not matched: the loudness may tell");
    }
    if a.rate != b.rate {
        may.push("different sample rates: the files may tell");
    }
    if lengths_differ(pair) {
        may.push("different lengths: the files may tell");
    }
    may
}

/// Whether one side lasts longer, by a frame or more.
fn lengths_differ(pair: &Pair) -> bool {
    let [a, b] = &pair.sounds;
    a.frames.len() as u64 * b.rate as u64 != b.frames.len() as u64 * a.rate as u64
}
