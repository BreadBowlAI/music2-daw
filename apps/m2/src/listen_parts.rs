//! `m2 listen --wav --every <bars>` (AGENT-54): one render's mix, cut at the song's bar lines into
//! files that join up again, for a listener who takes only a few seconds at a time.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use m2_editor::clips::bar_start;
use m2_editor::listen::{Ask, Heard};
use m2_os::fs::FileId;
use m2_runtime::export::Out;
use m2_session::Revision;
use m2_song::Sha;
use serde_json::{Value, json};

use super::{Named, Picture, Range, Span, streamed};
use crate::outputs::{Inputs, NewFile, fits_a_wav, place};

/// The files of one render, in the song's order: each starts at the frame the one before ends at.
pub struct Parts {
    every: u64,
    rate: u32,
    /// The song rendered ([`m2_song::Snapshot::hash`]).
    song: Sha,
    files: Vec<Part>,
}

/// One file of them: its bars, from 1 and both in it, and its frames, counted from the song's
/// first, the end not in it.
struct Part {
    bars: (u64, u64),
    frames: (u64, u64),
    file: Closed,
}

impl Parts {
    /// The files for `range` as `rev` has it (`span`), `every` bars in each, made new and empty
    /// (AGENT-47): `wav` with `side` and its bars before `.wav`. None may take `picture`'s name.
    pub fn new(
        rev: &Revision,
        (range, span): (&Range, &Span),
        every: u64,
        (wav, side): (&Path, &str),
        inputs: &Inputs,
        picture: Option<&Picture>,
    ) -> Result<Parts> {
        let rate = rev.project.sample_rate();
        let cuts = cuts(rev, range, span, every);
        if cuts.iter().any(|(_, (start, end))| !fits_a_wav(end - start)) {
            bail!("--every: {every} bars won't fit in one WAV at {rate} Hz. Choose fewer bars for each file.");
        }
        let digits = cuts.last().map_or(0, |(bars, _)| bars.1.to_string().len()).max(2);
        let mut files = vec![];
        for (bars, frames) in cuts {
            let named = match bars {
                (a, b) if a == b => format!("{side}{a:0digits$}.wav"),
                (a, b) => format!("{side}{a:0digits$}-{b:0digits$}.wav"),
            };
            let path = wav.with_extension(named);
            if let Some(p) = picture
                && p.takes(&place(&path, "--wav", inputs)?)
            {
                bail!("--png {} is also a --wav name: nothing was rendered. Name a new file", p.path.display());
            }
            files.push(Part { bars, frames, file: Closed::new(NewFile::new(&path, "--wav", inputs)?) });
        }
        Ok(Parts { every, rate, song: rev.snapshot.hash(rev.compiled.data.kernel_assets()), files })
    }

    /// Hear `rev` as [`super::measure`] does, its mix written into these files as it reaches the
    /// meter. They are opened one at a time: there can be more than a program may hold open.
    pub fn measure(&mut self, rev: Arc<Revision>, packages: &m2_runtime::PackageSet, ask: &Ask) -> Result<(Heard, Value)> {
        let mut files = self.files.iter_mut();
        let mut open: Option<(Out<'static, BufWriter<File>>, usize, &mut Closed)> = None;
        let heard = streamed(rev, packages, ask, |mut frames| {
            while !frames.is_empty() {
                let (mut out, left, file) = match open.take() {
                    Some(o) => o,
                    None => {
                        let part = files.next().context("--every: the render is longer than its bars")?;
                        let out =
                            Out::new(BufWriter::new(part.file.open()?), self.rate, false, None).with_context(|| part.file.writing())?;
                        (out, (part.frames.1 - part.frames.0) as usize, &mut part.file)
                    }
                };
                let (now, later) = frames.split_at(left.min(frames.len()));
                out.push(now).with_context(|| file.writing())?;
                if now.len() < left {
                    open = Some((out, left - now.len(), file));
                } else {
                    out.finish().with_context(|| file.writing())?;
                    file.closed()?;
                }
                frames = later;
            }
            Ok(())
        })?;
        ensure!(open.is_none() && files.next().is_none(), "--every: the render is shorter than its bars");
        let mut report = heard.json();
        report["parts"] = self.json();
        Ok((heard, report))
    }

    fn json(&self) -> Value {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|Part { bars, frames: (start, end), file }| {
                json!({"path": file.path, "bars": [bars.0, bars.1], "start": start, "end": end, "frames": end - start})
            })
            .collect();
        json!({
            "every": self.every,
            "rate": self.rate,
            "channels": 2,
            "bits": 24,
            "music2": env!("CARGO_PKG_VERSION"),
            "song": self.song.prefixed(),
            "files": files,
        })
    }

    /// The listen succeeded: the files stay.
    pub fn keep(&mut self) {
        for part in &mut self.files {
            part.file.done = true;
        }
    }
}

/// Where the files start and end: every `every` bars from the range's first, each file's bars
/// (from 1, both in it) and its frames. A bar's frame is its line's second, rounded as the
/// render's own ends are.
fn cuts(rev: &Revision, range: &Range, span: &Span, every: u64) -> Vec<((u64, u64), (u64, u64))> {
    let data = &rev.compiled.data;
    let (arr, tempo, rate) = (&data.arrangement, data.tempo(), rev.project.sample_rate() as f64);
    let frame = |s: f64| (s.max(0.0) * rate).round() as u64;
    let last = match range.named {
        Named::Bars => range.bars.1,
        _ => arr.bar_at((range.beats.1 - 1e-9).max(range.beats.0)).0 + 1,
    };
    let end = frame(span.to);
    let (mut out, mut bar, mut start) = (vec![], span.first_bar, frame(span.from));
    while bar <= last {
        let next = bar.saturating_add(every);
        let stop = if next > last { end } else { frame(tempo.seconds_at(bar_start(arr, next - 1))).min(end) };
        if stop > start {
            out.push(((bar, last.min(next - 1)), (start, stop)));
        }
        (bar, start) = (next, start.max(stop));
    }
    out
}

/// The lines that name `parts`' files (a report's, as [`Parts::measure`] gives it), one each.
pub fn words(label: &str, parts: &Value) {
    let files = parts["files"].as_array().map_or(&[][..], Vec::as_slice);
    let n = files.len();
    println!(
        "{label:<10}{n} file{}, cut from one render at the bar lines: joined, they are the whole range",
        if n == 1 { "" } else { "s" }
    );
    for f in files {
        let (a, b) = (f["bars"][0].as_u64().unwrap_or(1), f["bars"][1].as_u64().unwrap_or(1));
        let bars = if a == b { format!("bar {a}") } else { format!("bars {a}-{b}") };
        println!("  {bars:<12}{}", f["path"].as_str().unwrap_or(""));
    }
}

/// A WAV made new, then closed until its turn to be written (AGENT-47). Removed again unless the
/// listen succeeds.
struct Closed {
    path: PathBuf,
    id: FileId,
    /// How long it was when it was closed; None while it is open. A volume gives a removed file's
    /// index to the next one made, so a closed file is known by its length too.
    len: Option<u64>,
    done: bool,
}

impl Closed {
    fn new(mut made: NewFile) -> Closed {
        // It is this one's to remove now.
        made.done = true;
        Closed { path: made.path.clone(), id: made.id, len: Some(0), done: false }
    }

    fn writing(&self) -> String {
        format!("writing --wav {}", self.path.display())
    }

    /// Whether what is at its path is still the file it made.
    fn there(&self) -> bool {
        m2_os::fs::entry(&self.path).is_ok_and(|e| e.file && !e.link && e.id == self.id)
            && self.len.is_none_or(|len| std::fs::metadata(&self.path).is_ok_and(|m| m.len() == len))
    }

    /// The file, open to write: only if it is still the empty one it made.
    fn open(&mut self) -> Result<File> {
        let changed = || format!("--wav {} changed while m2 listen ran, so it was left as it is", self.path.display());
        ensure!(self.there(), changed());
        let file = File::options().write(true).open(&self.path).with_context(changed)?;
        ensure!(m2_os::fs::file_id_of(&file).is_ok_and(|id| id == self.id), changed());
        self.len = None;
        Ok(file)
    }

    /// It is written and closed.
    fn closed(&mut self) -> Result<()> {
        self.len = Some(std::fs::metadata(&self.path).with_context(|| self.writing())?.len());
        Ok(())
    }
}

impl Drop for Closed {
    fn drop(&mut self) {
        // Only the file it made: a file someone put there since stays.
        if !self.done && self.there() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A folder of its own for one test, removed after.
    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    // AGENT-54, AGENT-47: a file waits closed for its turn, so what is at its path then may be
    // someone else's: another file in its place, or its own written into. It is left as it is, and
    // stays when the listen fails. One that is still its own is written, and removed if the listen
    // fails after.
    #[test]
    fn a_file_that_changed_before_its_turn_is_left_as_it_is() {
        let f = Folder(std::env::temp_dir().join(format!("m2-listen-parts-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&f.0);
        std::fs::create_dir_all(&f.0).unwrap();
        let path = f.0.join("mix.01.wav");
        let new = || Closed::new(NewFile::new(&path, "--wav", &Inputs { by: "m2 listen", song: None, files: vec![] }).unwrap());

        let mut it = new();
        std::fs::write(f.0.join("theirs"), "").unwrap();
        std::fs::rename(f.0.join("theirs"), &path).unwrap();
        let e = it.open().unwrap_err();
        assert!(format!("{e:#}").contains("changed while m2 listen ran"), "{e:#}");
        drop(it);
        assert!(std::fs::read(&path).unwrap().is_empty(), "another file, empty as its own was");
        std::fs::remove_file(&path).unwrap();

        let mut it = new();
        std::fs::write(&path, "theirs").unwrap();
        assert!(it.open().is_err());
        drop(it);
        assert_eq!(std::fs::read(&path).unwrap(), b"theirs");
        std::fs::remove_file(&path).unwrap();

        let mut it = new();
        std::fs::remove_file(&path).unwrap();
        assert!(it.open().is_err(), "gone");
        drop(it);

        for kept in [false, true] {
            let mut it = new();
            it.open().unwrap().write_all(b"mine").unwrap();
            it.closed().unwrap();
            it.done = kept;
            drop(it);
            assert_eq!(path.exists(), kept);
        }
    }
}
