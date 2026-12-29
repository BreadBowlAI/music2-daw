//! Bringing audio files into a song (lane A's A2, FMT-14, WRITE-1).
//!
//! [`audio`] copies one file into the song's `assets/`: a WAV, a FLAC or an AIFF (told by its first
//! bytes, not its name: FMT-24), up to 3 hours, through a hidden part file that is locked at once, pushed,
//! decoded once (so what imports is what plays), then named create-only and its folder synced
//! (Q3, D2). A FLAC or an AIFF is written there as the WAV of its samples, with its bits, as `<name>.wav`, and
//! a note beside it says what it was made from: a song's clips stream WAV, which seeks exactly. Its
//! name is the file's own, made safe ([`AssetName::for_import`]), with a number when taken in any
//! capitals. The same bytes already in `assets/` are used again, with no copy (Q2), once they are
//! read whole too. A failure leaves nothing. music2 never deletes an asset (Q4).
//!
//! The app does it in two parts ([`stage`], then [`Staged::name`]), so the copy is made before the
//! session is asked, but becomes an asset only inside the change that places it, after that
//! change's check (AGENT-3): a part file is no file of the song, and one dropped unnamed goes.
//! Several files come in so too ([`bring`]): every one staged before [`name_all`] names the first,
//! so one that is refused leaves nothing of the others (AGENT-53). Every one of them is looked at
//! once more just before that, all together ([`still_there`]): a file used again is somebody else's,
//! and a copy ([`Part`]) lies in a folder others write to, so either may have changed since it was
//! staged, or while one of them is read again. A file another program put where a copy was is never
//! named, nor taken away.
//!
//! [`place`] puts the files' clips in the song as one Tx, one undo step, after taking the new
//! files in (D1): onto an audio lane, one after another; or onto a new audio track each
//! (`tracks::add_tracks`). A clip plays its file at its own speed from where it lands: it is as
//! long as the file at the song's tempo there (Q5).

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, Write};
use std::path::{Path, PathBuf};

use m2_runtime::aiff::{self, Aiff};
use m2_runtime::decode::{self, Blocks, Flac};
use m2_session::Session;
use m2_song::path::ASSETS;
use m2_song::{AssetName, HashCache, Key, LaneAddr, LaneKind, Look, Sha, Snapshot, TempoMap};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::clips::{self, Gesture};
pub use crate::copies::clear_up;
use crate::copies::{self, Listed};
use crate::render::{is_at, name_new};
use crate::tracks::{self, AUDIO_LANE, NewTrack, Play};
use crate::{EditError, Edited};

/// The longest file an import takes, in seconds: audio plays from the disk (RENDER-30), so this
/// only keeps an import's check and its waveform to a few minutes' work.
pub const LONGEST: f64 = 3.0 * 3600.0;
/// Frames an import's check decodes at a time: the file never sits whole in memory.
const PIECE: u64 = 65_536;
/// Times an import reads a file which somebody touches while it is read, before it is refused: once
/// is a backup's or a sync's doing, every time is somebody still writing it.
const LOOKS: usize = 3;
/// The sample rates an import takes.
pub const RATES: std::ops::RangeInclusive<u32> = 8_000..=384_000;

/// Where an imported file comes from: a file on this computer (the app, `m2`), or its bytes (a
/// browser's upload), with its own name.
pub enum Source {
    Path(PathBuf),
    Bytes { name: String, bytes: Vec<u8> },
}

impl Source {
    /// The file's own name, as the words say it.
    pub fn name(&self) -> String {
        match self {
            Source::Path(p) => p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned()),
            Source::Bytes { name, .. } => name.clone(),
        }
    }
}

/// A file in the song's `assets/`, ready for a clip to name.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub asset: AssetName,
    /// What the file was called where it came from.
    pub name: String,
    pub hash: Sha,
    pub seconds: f64,
    /// Its sample rate.
    pub rate: u32,
    /// Channels past the first two, which nothing plays (Q1).
    pub dropped_channels: u16,
    /// Whether the same bytes were in `assets/` already, so nothing was copied.
    pub reused: bool,
    /// The FLAC or the AIFF its WAV was made from (FMT-24); none for a WAV, copied as it was.
    pub made_from: Option<MadeFrom>,
}

impl Imported {
    /// As a program reads it (AGENT-53): what a Sampler's `regions` name, `path`, and its bytes'
    /// whole SHA-256.
    pub fn json(&self) -> Value {
        json!({
            "name": self.name,
            "asset": self.asset.as_str(),
            "path": format!("{ASSETS}/{}", self.asset),
            "sha256": self.hash.hex(),
            "seconds": self.seconds,
            "rate": self.rate,
            "reused": self.reused,
        })
    }
}

/// The FLAC or the AIFF a WAV in `assets/` was made from (FMT-24): its name where it came from,
/// which of the two it is, and the hash of its bytes. Its note says so.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeFrom {
    pub file: String,
    pub format: Format,
    pub hash: Sha,
}

impl MadeFrom {
    /// As the note says it: `{"file": "kick.flac", "format": "FLAC", "sha256": "…"}`.
    pub fn note(&self) -> Value {
        json!({ "file": self.file, "format": self.format.name(), "sha256": self.hash.hex() })
    }
}

/// The kinds of file an import takes (FMT-24). music2 plays the first two ([`decode::Kind`]); an
/// AIFF only comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Wav,
    Flac,
    Aiff,
}

impl Format {
    /// As a note and the words say it.
    pub fn name(self) -> &'static str {
        match self {
            Format::Wav => "WAV",
            Format::Flac => "FLAC",
            Format::Aiff => "AIFF",
        }
    }
}

/// What a file's header says: its kind, and what plays.
struct Header {
    kind: Format,
    channels: u16,
    rate: u32,
    frames: u64,
}

impl Header {
    /// What `from`, a file of `kind` at its first frame, says of itself.
    fn of(kind: Format, from: &impl Blocks) -> Header {
        let spec = from.spec();
        Header { kind, channels: spec.channels, rate: spec.sample_rate, frames: from.frames() }
    }
}

fn refused(why: String) -> EditError {
    EditError::Rejected(why)
}

/// The words for a file that is no WAV, FLAC or AIFF (Q1, FMT-24).
pub fn not_wav(name: &str) -> String {
    format!(
        "{name} isn't a WAV, FLAC or AIFF file. music2 reads WAV, FLAC and AIFF files. Save it as a WAV first: most audio apps can (Export, then WAV)."
    )
}

/// The words for a file of `kind` that doesn't read, `why` after.
fn doesnt_read(name: &str, kind: Format, why: &str) -> String {
    let a = if kind == Format::Aiff { "an" } else { "a" };
    format!("{name} doesn't read as {a} {} file ({why})", kind.name())
}

/// The name a FLAC or an AIFF called `name` comes in as (FMT-24): its WAV's, `<name>.wav`.
fn as_wav(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.contains(['/', '\\']) => format!("{stem}.wav"),
        _ => format!("{name}.wav"),
    }
}

/// Everything an import can know from the file before copying it: a WAV, a FLAC or an AIFF
/// (FMT-24), that reads, has sound, plays at a rate music2 takes and is at most 3 hours long (D31).
fn header(name: &str, r: Box<dyn Read + '_>) -> Result<Header, EditError> {
    let (kind, r) = decode::sniff(r).map_err(|e| refused(format!("{name} can't be read ({e})")))?;
    let h = match kind {
        Some(decode::Kind::Wav) => {
            let reader = hound::WavReader::new(r).map_err(|e| refused(doesnt_read(name, Format::Wav, &e.to_string())))?;
            let spec = reader.spec();
            Header { kind: Format::Wav, channels: spec.channels, rate: spec.sample_rate, frames: reader.duration() as u64 }
        }
        Some(decode::Kind::Flac) => {
            Header::of(Format::Flac, &Flac::new(r).map_err(|e| refused(doesnt_read(name, Format::Flac, &format!("{e:#}"))))?)
        }
        None if aiff::is(r.get_ref().0.get_ref()) => {
            Header::of(Format::Aiff, &Aiff::new(r).map_err(|e| refused(doesnt_read(name, Format::Aiff, &format!("{e:#}"))))?)
        }
        None => return Err(refused(not_wav(name))),
    };
    takes(name, &h)?;
    Ok(h)
}

/// Whether a file whose header is `h` is one an import takes (D31): it has sound, plays at a rate
/// music2 takes and is at most 3 hours long.
fn takes(name: &str, h: &Header) -> Result<(), EditError> {
    if !RATES.contains(&h.rate) {
        return Err(refused(format!("{name} plays at {} Hz: music2 takes files from 8,000 to 384,000 Hz.", h.rate)));
    }
    if h.frames == 0 || h.channels == 0 {
        return Err(refused(format!("{name} has no sound in it.")));
    }
    if h.frames as f64 / h.rate as f64 > LONGEST {
        return Err(refused(format!("{name} is longer than 3 hours: music2 takes files up to 3 hours.")));
    }
    Ok(())
}

/// Every file under `assets/` that could be an asset, by its name there.
pub(crate) fn assets_in(folder: &Path) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    let mut todo = vec![(String::new(), folder.to_path_buf())];
    while let Some((prefix, dir)) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let rel = format!("{prefix}{name}");
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push((format!("{rel}/"), e.path())),
                Ok(t) if t.is_file() => out.push((rel, e.path())),
                _ => {}
            }
        }
    }
    #[cfg(test)]
    tests::LISTED.with(|l| l.borrow().as_ref().map(|listed| listed(folder)));
    out
}

/// Copy the file `from` into `dir`'s `assets/` (Q2, Q3, D2): the asset it is now. Its check
/// decodes it in pieces (D12), each handed to `each` (its first two channels, in order), so a
/// waveform is made from the same decode; none when the same bytes were there (`reused`: nothing
/// was copied, and the file there, decoded all the same, has its own waveform). Checks all it can
/// before copying; a failure leaves nothing.
pub fn audio(dir: &Path, from: Source, each: &mut dyn FnMut(&[Vec<f32>])) -> Result<Imported, EditError> {
    clear_up(dir);
    stage(dir, from, each)?.name()
}

/// [`audio`] for every file of one import (AGENT-53): all of them staged before one is an asset, so
/// one that is refused leaves nothing of the others, nor an `assets/` this made.
pub fn bring(dir: &Path, from: Vec<Source>, each: &mut dyn FnMut(&[Vec<f32>])) -> Result<Vec<Imported>, EditError> {
    let folder = dir.join(ASSETS);
    let made_folder = !folder.exists();
    clear_up(dir);
    let staged = from.into_iter().map(|f| stage(dir, f, each)).collect::<Result<Vec<_>, _>>();
    let done = staged.and_then(name_all);
    if done.is_err() && made_folder {
        // Only while it is empty: a file named before the disk failed keeps it.
        let _ = std::fs::remove_dir(&folder);
    }
    done
}

/// [`Staged::name`] for every file of one import, in order (AGENT-53), once every one is seen to be
/// there still, unchanged: one whose bytes an earlier one of them has is that one's asset. A name the
/// disk refuses ends it, saying what came in before; what didn't goes.
pub fn name_all(staged: Vec<Staged>) -> Result<Vec<Imported>, EditError> {
    let (looks, mut taken) = still_there(&staged)?;
    let mut named: Vec<Imported> = vec![];
    for (mut f, look) in staged.into_iter().zip(looks) {
        if let Some(same) = named.iter().find(|n| n.hash == f.file.hash) {
            f.is_there_as(same.asset.clone());
        }
        match f.named(look, &mut taken, None) {
            Ok((file, _)) => named.push(file),
            Err(EditError::Io(why)) => {
                let new: Vec<String> = named.iter().filter(|n| !n.reused).map(|n| format!("{ASSETS}/{}", n.asset)).collect();
                let before = match &new[..] {
                    [] => String::new(),
                    [one] => format!("; one file came in before it, as {one}"),
                    many => format!("; {} files came in before it, as {}", many.len(), many.join(", ")),
                };
                return Err(EditError::Io(format!("{why}{before}")));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(named)
}

/// Refuses an import when one of `files` isn't what it was as it was staged (AGENT-53): one found in
/// the song, or a copy, which anybody may have changed since. It is read again only if its stamp
/// changed (or is too new to tell), which can take a while, so its hash counts only if the file stood
/// still meanwhile. The names the new ones can't have are listed next, which takes a while in a big
/// folder; and the last thing asked, with nothing left to read, is if every file is still the one
/// that was read. What happens after that no file system tells before it is done. Returned: how each
/// was seen, and those names.
fn still_there(files: &[Staged]) -> Result<(Vec<Look>, Vec<String>), EditError> {
    let mut looks = files.iter().map(Staged::look).collect::<Result<Vec<_>, _>>()?;
    let mut read = 1;
    loop {
        let new = files.iter().find(|f| f.part.is_some());
        let taken = new.map_or(vec![], |f| assets_in(&f.folder).into_iter().flat_map(|(n, _)| takes_names(n)).collect());
        let changed: Vec<usize> = (0..files.len()).filter(|&i| !files[i].holds(&looks[i])).collect();
        let Some(&first) = changed.first() else { return Ok((looks, taken)) };
        if read == LOOKS {
            return Err(files[first].kept_changing());
        }
        for i in changed {
            looks[i] = files[i].look()?;
        }
        read += 1;
    }
}

/// The names an asset called `name` takes: its own, and a note's name (`kick.wav.json`) its asset's
/// too.
fn takes_names(name: String) -> impl Iterator<Item = String> {
    let noted = name.strip_suffix(".json").map(String::from);
    std::iter::once(name).chain(noted)
}

/// The hidden file a new recording is copied to until it is named: open and locked all along, so no
/// sweep takes it. A path says nothing of what is there now, so the part is found by its file, never
/// by its name alone (AGENT-53): a file somebody moved there, or a link, is neither read, named nor
/// taken away. Dropped unnamed, it goes.
struct Part {
    path: PathBuf,
    file: File,
    /// Its own hashes: a part is no file of the song, for the kept ones to hold.
    hashes: HashCache,
    /// It on the song's list of copies, for the next import if this one is stopped. It goes after the
    /// file is named, or taken away.
    listed: Option<Listed>,
}

impl Part {
    /// One in `song`'s `folder` (its `assets/`) for `wanted`, made create-only, locked, and put on the
    /// song's list of copies: what a stopped import left is known by that alone.
    fn new(song: &Path, folder: &Path, wanted: &AssetName) -> std::io::Result<Part> {
        let (id, path, file) = past_taken(folder, |id| {
            let path = folder.join(copies::copy_name(wanted.as_str(), id));
            #[cfg(test)]
            tests::MAKING.with(|m| m.borrow().as_ref().map(|making| making(&path)));
            let file = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path)?;
            Ok((id.to_string(), path, file))
        })?;
        let mut part = Part { path, file, hashes: HashCache::new(), listed: None };
        if m2_os::fs::try_lock(&part.file).is_ok_and(|taken| taken) {
            copies::settle(&part.file)?;
            part.listed = copies::list(song, &id, copies::copy_name(wanted.as_str(), &id), &part.file);
        }
        Ok(part)
    }

    /// Whether its path is still its file's.
    fn is_ours(&self) -> bool {
        is_at(&self.file, &self.path)
    }

    /// Its bytes, looked at by its path, as naming it will find them; None when they can't be read,
    /// or are another file's.
    fn look(&self) -> Option<Look> {
        let look = self.is_ours().then(|| self.hashes.look(&self.path).ok()).flatten();
        look.filter(|_| self.is_ours())
    }

    /// `from`'s bytes copied in and pushed: the hash of what was written.
    fn fill(&self, from: &Source) -> std::io::Result<Sha> {
        let mut read = Sha::reading(match from {
            Source::Path(p) => Box::new(File::open(p)?) as Box<dyn Read>,
            Source::Bytes { bytes, .. } => Box::new(&bytes[..]),
        });
        let mut to = std::io::BufWriter::with_capacity(1 << 16, &self.file);
        let written = std::io::copy(&mut read, &mut to)?;
        to.flush()?;
        drop(to);
        if written == 0 {
            // Emptied meanwhile: nothing went over the byte it was settled with.
            self.file.set_len(0)?;
        }
        m2_os::fs::push(&self.file)?;
        Ok(read.sha())
    }

    /// The header of what is in it, for a file called `name`.
    fn header(&self, name: &str) -> Result<Header, EditError> {
        let mut file = &self.file;
        file.rewind().map_err(|e| refused(format!("{name} can't be read ({e})")))?;
        header(name, Box::new(file))
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        // Its file is open still, so no other one can have its number.
        if self.is_ours() && std::fs::remove_file(&self.path).is_err() {
            // There still: its entry stays too, for the next import.
            std::mem::forget(self.listed.take());
        }
    }
}

/// What `make` gives with a name in `folder` that nothing has (AGENT-53). Each try's has 128 new
/// random bits in it, so the files there, whatever they are called and however many, don't have it
/// but by a chance that never comes. Each one found taken is then another file in `folder`: a disk
/// that calls more of them taken than it had files there, when the first was, is told of.
fn past_taken<T>(folder: &Path, mut make: impl FnMut(&str) -> std::io::Result<T>) -> std::io::Result<T> {
    let mut files = None;
    loop {
        match make(&drawn()) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                let left = files.get_or_insert_with(|| std::fs::read_dir(folder).map_or(0, Iterator::count));
                if *left == 0 {
                    return Err(e);
                }
                *left -= 1;
            }
            made => return made,
        }
    }
}

/// 128 random bits as hex, after a letter: no copy's name ends in it as in a process id.
fn drawn() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    let half = || RandomState::new().build_hasher().finish();
    format!("c{:016x}{:016x}", half(), half())
}

/// A file on its way into a song's `assets/` (AGENT-3): copied to a hidden part file there, pushed
/// and decoded; or the same bytes found there already, and decoded. It is no file of the song yet:
/// [`Staged::name`] makes it an asset, inside the change that places it. Dropped unnamed, its part
/// goes, and nothing of it is left.
pub struct Staged {
    /// What it will be: the asset's name it asks for, until it is named.
    file: Imported,
    /// Its part file, until it is named.
    part: Option<Part>,
    folder: PathBuf,
}

impl Staged {
    /// What it will be once named; its asset's name may take a number then.
    pub fn file(&self) -> &Imported {
        &self.file
    }

    /// Make it an asset: its part given the first free name, create-only, and its folder synced (a
    /// file whose bytes were there already is that asset); refused if either changed since. A name
    /// whose note's name (`kick.wav.json`, LIB-7) is taken is taken too, so no file inherits
    /// another's note. The lock goes after. A FLAC's or an AIFF's WAV gets its note, saying what it
    /// was made from (FMT-24).
    pub fn name(self) -> Result<Imported, EditError> {
        self.name_noted(None).map(|(file, _)| file)
    }

    /// [`Self::name`], then its note written beside it, before anything names the file (LIB-7,
    /// WRITE-1): `from`, a sample's credit, and what a FLAC's or an AIFF's WAV was made from (FMT-24). Whether
    /// a note was written now (one there already is kept, but for a note of yours).
    pub fn name_noted(self, from: Option<&Value>) -> Result<(Imported, bool), EditError> {
        let (looks, mut taken) = still_there(std::slice::from_ref(&self))?;
        let look = looks.into_iter().next().expect("one for its file");
        self.named(look, &mut taken, from)
    }

    /// The file in the song whose bytes it has, or its own copy, looked at again: refused when they
    /// are others now.
    fn look(&self) -> Result<Look, EditError> {
        let Imported { name, asset, hash, .. } = &self.file;
        let now = match &self.part {
            None => HashCache::global().look(&self.folder.join(asset.as_str())).ok(),
            Some(part) => part.look(),
        };
        now.filter(|now| now.sha == *hash).ok_or_else(|| match self.part {
            None => refused(format!(
                "{name} was in the song already, as {ASSETS}/{asset}, but that file changed while the import went on, so nothing came in. \
                 Import again: {name} gets a file of its own"
            )),
            Some(_) => copy_changed(name),
        })
    }

    /// Why it is refused when it never stood still while it was read.
    fn kept_changing(&self) -> EditError {
        let Imported { name, asset, .. } = &self.file;
        let (there, what) = match self.part {
            None => (format!("is in the song already, as {ASSETS}/{asset}"), "file"),
            Some(_) => ("was copied into the song".into(), "copy"),
        };
        refused(format!(
            "{name} {there}, but another program kept changing that {what} while it was read, so nothing came in. \
             Import again once it is done"
        ))
    }

    /// Whether what `look` saw is there still: stats, nothing read.
    fn holds(&self, look: &Look) -> bool {
        look.holds() && self.part.as_ref().is_none_or(Part::is_ours)
    }

    /// Named, and noted, once `look` saw it with every other file of its import. `taken`: the names
    /// that are, its own added.
    fn named(self, look: Look, taken: &mut Vec<String>, from: Option<&Value>) -> Result<(Imported, bool), EditError> {
        let song = self.folder.parent().map(Path::to_path_buf).unwrap_or_default();
        let file = self.name_only(look, taken)?;
        let mut note = serde_json::Map::new();
        if let Some(from) = from {
            note.insert("from".into(), from.clone());
        }
        if let Some(m) = &file.made_from {
            note.insert("made_from".into(), m.note());
        }
        if note.is_empty() {
            return Ok((file, false));
        }
        taken.push(format!("{}.json", file.asset));
        let noted = crate::library::samples::write_note(&song, file.asset.as_str(), &Value::Object(note))
            .map_err(|e| EditError::Io(format!("couldn't write the note of {}: {e}", file.asset)))?;
        Ok((file, noted))
    }

    /// Its bytes became `asset` since it was staged: it is that asset, and its part goes.
    fn is_there_as(&mut self, asset: AssetName) {
        self.part = None;
        self.file = Imported { asset, reused: true, ..self.file.clone() };
    }

    fn name_only(self, look: Look, taken: &mut Vec<String>) -> Result<Imported, EditError> {
        let Some(part) = &self.part else { return Ok(self.file) };
        let named = (|| -> std::io::Result<AssetName> {
            loop {
                let name = self.file.asset.untaken_folded(taken.iter().map(String::as_str));
                #[cfg(test)]
                tests::NAMING.with(|n| n.borrow().as_ref().map(|naming| naming(&part.path)));
                // The files named before it took a moment: what is there may be another's by now.
                if !self.holds(&look) && !self.look().is_ok_and(|now| self.holds(&now)) {
                    return Err(std::io::Error::other("another program changed its copy just before it was named"));
                }
                match name_new(&part.path, &self.folder.join(name.as_str())) {
                    Ok(()) => {
                        taken.extend(takes_names(name.as_str().to_string()));
                        m2_os::fs::sync_dir(&self.folder)?;
                        return Ok(name);
                    }
                    // Made a moment ago by someone else: the next number.
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => taken.push(name.as_str().to_string()),
                    Err(e) => return Err(e),
                }
            }
        })();
        match named {
            Ok(asset) => Ok(Imported { asset, ..self.file }),
            Err(e) => Err(EditError::Io(format!("couldn't bring {} in: {e}", self.file.name))),
        }
    }
}

/// `name`'s own copy isn't what it was.
fn copy_changed(name: &str) -> EditError {
    refused(format!(
        "{name} was copied into the song, but another program changed that copy before it was named, so nothing came in. Import again"
    ))
}

/// The first part of [`audio`]: `from` checked, copied to a hidden part file in `dir`'s `assets/`
/// and decoded (each piece to `each`), or the same bytes found there and decoded; not yet an asset.
/// An import begins with one [`clear_up`], whatever it stages.
pub fn stage(dir: &Path, from: Source, each: &mut dyn FnMut(&[Vec<f32>])) -> Result<Staged, EditError> {
    let name = from.name();
    // One read for its header and its hash, so what is said of it is of the bytes looked for.
    let mut read = Sha::reading(match &from {
        Source::Path(p) => Box::new(File::open(p).map_err(|e| refused(format!("{name} can't be read ({e})")))?) as Box<dyn Read>,
        Source::Bytes { bytes, .. } => Box::new(&bytes[..]),
    });
    let h = header(&name, Box::new(&mut read))?;
    let io = |e: std::io::Error| EditError::Io(format!("couldn't bring {name} in: {e}"));
    let folder = dir.join(ASSETS);
    m2_os::fs::make_dirs(&folder).map_err(io)?;
    let copy_err = |e: Copy| match e {
        Copy::Io(e) => io(e),
        Copy::Decode(why) => refused(doesnt_read(&name, h.kind, &why)),
        Copy::Refused(e) => e,
    };
    if h.kind != Format::Wav {
        // FMT-24: the WAV of its samples, made first, from one read of the file: its hash, its
        // header and its audio are the same bytes (review F6). Then the same bytes there are that
        // asset.
        let wanted = AssetName::for_import(&as_wav(&name));
        let part = Part::new(dir, &folder, &wanted).map_err(io)?;
        let written = match &from {
            Source::Path(p) => File::open(p).map_err(Copy::Io).and_then(|f| as_wav_in(&name, h.kind, f, &part)),
            Source::Bytes { bytes, .. } => as_wav_in(&name, h.kind, &bytes[..], &part),
        };
        let (hash, h, source) = written.map_err(copy_err)?;
        let made_from = Some(MadeFrom { file: name.clone(), format: h.kind, hash: source });
        let wav_size = part.file.metadata().map_err(io)?.len();
        let there = same_bytes(&folder, wav_size, hash);
        // Read whole either way: the bytes there may be a damaged WAV's, and what is said is of the
        // WAV, not of the file it was made from (AGENT-53). The peaks of one there are there too.
        let mut unasked = |_: &[Vec<f32>]| {};
        let wav = checked(&part, &name, h.kind, hash, if there.is_some() { &mut unasked } else { each })?;
        let reused = there.is_some();
        let file = Imported {
            asset: there.unwrap_or(wanted),
            name,
            hash,
            seconds: wav.frames as f64 / wav.rate as f64,
            rate: wav.rate,
            dropped_channels: h.channels.saturating_sub(2),
            reused,
            made_from,
        };
        return Ok(Staged { file, part: (!reused).then_some(part), folder });
    }
    std::io::copy(&mut read, &mut std::io::sink()).map_err(io)?;
    let hash = read.sha();
    let size = match &from {
        Source::Path(p) => std::fs::metadata(p).map_err(io)?.len(),
        Source::Bytes { bytes, .. } => bytes.len() as u64,
    };
    let said = |h: Header, asset, hash, reused| {
        let (seconds, dropped_channels) = (h.frames as f64 / h.rate as f64, h.channels.saturating_sub(2));
        Imported { asset, name: name.clone(), hash, seconds, rate: h.rate, dropped_channels, reused, made_from: None }
    };
    // The same bytes already there: that asset, with no copy; but read whole, as it will play, all
    // the same: a damaged one is refused as it would be coming in new (AGENT-53).
    if let Some(asset) = same_bytes(&folder, size, hash) {
        let there = folder.join(asset.as_str());
        #[cfg(test)]
        tests::DURING.with(|d| d.borrow().as_ref().map(|during| during(&there)));
        decode(&there, &mut |_| {}).map_err(|e| copy_err(Copy::Decode(e.root_cause().to_string())))?;
        return Ok(Staged { file: said(h, asset, hash, true), part: None, folder });
    }
    let wanted = AssetName::for_import(&name);
    let part = Part::new(dir, &folder, &wanted).map_err(io)?;
    // The bytes written, as the clip pins them: a file still being written elsewhere may have
    // changed since it was first read.
    let hash = part.fill(&from).map_err(io)?;
    #[cfg(test)]
    tests::DURING.with(|d| d.borrow().as_ref().map(|during| during(&part.path)));
    let h = checked(&part, &name, h.kind, hash, each)?;
    Ok(Staged { file: said(h, wanted, hash, false), part: Some(part), folder })
}

/// The copy in `part` of the file `name` (of `kind`), whose bytes hashed to `hash` as they were
/// written, read whole as it will play: refused if it doesn't, or if it isn't the one that was
/// written any more, whatever it reads as (the app keeps the peaks it made of `each`, by the hash,
/// from then on). Its header, so what is said of it is of the copy as its hash is: the file may be
/// another since its own was read.
fn checked(part: &Part, name: &str, kind: Format, hash: Sha, each: &mut dyn FnMut(&[Vec<f32>])) -> Result<Header, EditError> {
    // Its own file or nothing: a pipe put there would be waited for.
    let read = part.is_ours().then(|| decode(&part.path, each));
    let same = part.look().is_some_and(|now| now.sha == hash);
    let read = read.filter(|_| same).ok_or_else(|| copy_changed(name))?;
    read.map_err(|e| refused(doesnt_read(name, kind, &e.root_cause().to_string())))?;
    part.header(name)
}

/// The asset in `folder` (`assets/`) whose bytes are `size` long and hash to `hash`, if any: size
/// first, then the hash.
fn same_bytes(folder: &Path, size: u64, hash: Sha) -> Option<AssetName> {
    assets_in(folder).into_iter().find_map(|(rel, p)| {
        let same = std::fs::metadata(&p).is_ok_and(|m| m.len() == size) && HashCache::global().hash(&p).is_ok_and(|s| s == hash);
        same.then(|| AssetName::new(&rel).ok()).flatten()
    })
}

/// The FLAC or the AIFF `name` (`kind`), read from `from` once, written into the part file `part` as
/// the WAV of its samples (FMT-24), then pushed: the hash of the WAV's bytes, the file's header as
/// it was read and checked (as an import checks one, D31), and the hash of every byte read (what
/// follows its frames too).
fn as_wav_in(name: &str, kind: Format, from: impl Read, part: &Part) -> Result<(Sha, Header, Sha), Copy> {
    #[cfg(test)]
    tests::DURING.with(|d| d.borrow().as_ref().map(|during| during(&part.path)));
    let from = Sha::reading(from);
    let doesnt = |e: anyhow::Error| Copy::Decode(format!("{e:#}"));
    let (h, mut rest) = match kind {
        Format::Aiff => write_checked(name, kind, Aiff::new(from).map_err(doesnt)?, &part.file)?,
        _ => write_checked(name, kind, Flac::new(from).map_err(doesnt)?, &part.file)?,
    };
    // The rest of the file (a tag after its frames), so the hash is of every byte read.
    std::io::copy(&mut rest, &mut std::io::sink())?;
    m2_os::fs::push(&part.file)?;
    #[cfg(test)]
    tests::WRITTEN.with(|w| w.borrow().as_ref().map(|written| written(&part.path)));
    // Read once: a WAV's lengths are written last, at its start, so no hash made on the way is its.
    let copy = part.look().ok_or_else(|| Copy::Refused(copy_changed(name)))?;
    Ok((copy.sha, h, rest.sha()))
}

/// `from`, a file of `kind` called `name` at its first frame, checked as an import checks one and
/// written into `part` as the WAV of its samples: its header, and its stream after its last frame.
fn write_checked<B: Blocks>(name: &str, kind: Format, from: B, part: &File) -> Result<(Header, B::From), Copy> {
    let h = Header::of(kind, &from);
    takes(name, &h).map_err(Copy::Refused)?;
    // A write that fails (a full disk) is the disk's; anything else is the file's.
    let from = decode::write_wav(from, std::io::BufWriter::new(part)).map_err(|e| match e.downcast::<hound::Error>() {
        Ok(hound::Error::IoError(e)) => Copy::Io(e),
        Ok(e) => Copy::Decode(e.to_string()),
        Err(e) => match e.downcast::<std::io::Error>() {
            Ok(e) => Copy::Io(e),
            Err(e) => Copy::Decode(format!("{e:#}")),
        },
    })?;
    Ok((h, from.into_inner()))
}

enum Copy {
    Io(std::io::Error),
    Decode(String),
    /// Refused in words of its own.
    Refused(EditError),
}

impl From<std::io::Error> for Copy {
    fn from(e: std::io::Error) -> Copy {
        Copy::Io(e)
    }
}

/// Decode the WAV at `path` in pieces, as it will play, each to `each`: its rate, once every
/// sample read.
pub fn decode(path: &Path, each: &mut dyn FnMut(&[Vec<f32>])) -> anyhow::Result<u32> {
    let wav = m2_runtime::stream::Wav::open(path)?;
    if wav.frames() == 0 {
        anyhow::bail!("it holds no samples");
    }
    let (mut bytes, mut piece) = (vec![], vec![vec![]; wav.channels()]);
    let mut at = 0;
    while at < wav.frames() {
        let to = wav.frames().min(at + PIECE);
        wav.read(at, to, &mut bytes, &mut piece)?;
        each(&piece);
        at = to;
    }
    Ok(wav.rate as u32)
}

/// Where imported files go (Q6, Q7), as the drop layer says it: onto an audio lane at a beat; onto
/// a new audio track after track `module`; or onto new audio tracks at the end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Target {
    Lane { module: String, lane: String, beat: f64 },
    Track { module: String, beat: f64 },
    Below { beat: f64 },
}

impl Target {
    pub fn beat(&self) -> f64 {
        match self {
            Target::Lane { beat, .. } | Target::Track { beat, .. } | Target::Below { beat } => *beat,
        }
    }
}

/// What [`place`] did: the edit, the clips it made (to select), and the tracks it added.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub edited: Edited,
    pub made: Vec<(LaneAddr, String)>,
    /// Each track added: its key and its name.
    pub tracks: Vec<(String, String)>,
}

/// How long a clip of a file of `seconds` is, placed at `beat` (Q5): the file at its own speed,
/// under the song's tempo there.
pub fn length_at(tempo: &TempoMap, beat: f64, seconds: f64) -> f64 {
    tempo.beat_at(tempo.seconds_at(beat) + seconds) - beat
}

/// A clip playing `f` from `start` for `length` beats, as the lane format writes it.
pub fn clip_json(f: &Imported, start: f64, length: f64) -> serde_json::Value {
    json!({
        "start": start, "length": length, "asset": f.asset.as_str(), "hash": f.hash.pin(),
        "offset": 0, "gain_db": 0, "fade_in": 0, "fade_out": 0, "reverse": false, "pitch": 0, "warp": [],
    })
}

/// "Lead vox" for `lead vox.wav`: a file's name as a track's.
pub fn track_label(f: &Imported) -> String {
    let stem = f.name.rsplit_once('.').map_or(f.name.as_str(), |(s, _)| s).trim();
    let mut c = stem.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => "Audio".into(),
    }
}

/// Take the imported files in, before a Tx names them (D1): the accepted revision then lists each
/// by its hash, so the clip plays it from the start, with no `asset.missing` until the folder's
/// watcher catches up.
pub fn take_in(s: &mut Session, files: &[Imported]) -> Result<(), EditError> {
    take_in_assets(s, files.iter().map(|f| &f.asset))
}

/// [`take_in`] for files already named into `assets/`, by their names: a bounce's (RENDER-40).
pub(crate) fn take_in_assets<'a>(s: &mut Session, assets: impl Iterator<Item = &'a AssetName>) -> Result<(), EditError> {
    let paths: BTreeSet<PathBuf> = assets.map(|a| Path::new(ASSETS).join(a.as_str())).collect();
    let dir = s.accepted().project.dir.clone();
    let snapshot = Snapshot::read_paths(&dir, &paths, &|_| true, BTreeSet::new()).map_err(|e| EditError::Io(format!("{e:#}")))?;
    s.take_in_only(snapshot, &paths);
    Ok(())
}

/// Put the clips of `files` in the song as one Tx, one undo step (Q4, Q6): onto lane `at` one
/// after another, or each onto a new audio track named after it.
pub fn place(s: &mut Session, files: &[Imported], at: &Target) -> Result<Placed, EditError> {
    place_with(s, files, at, &[])
}

/// A clip of `f` from `start`: as long as the file at the song's tempo there; or, following a
/// loop's own tempo `bpm` (LIB-7), as long as its beats, with Follow tempo's warp markers made
/// from that tempo, so it plays in time with the song.
fn clip_at(f: &Imported, start: f64, tempo: &TempoMap, bpm: Option<f64>) -> serde_json::Value {
    match bpm {
        None => clip_json(f, start, length_at(tempo, start, f.seconds)),
        Some(bpm) => {
            let beats = crate::library::samples::loop_beats(f.seconds, bpm, f.rate);
            let mut clip = clip_json(f, start, beats);
            clip["warp"] = json!([[0.0, 0.0], [f.seconds, beats]]);
            clip
        }
    }
}

/// [`place`], each file following the tempo `follow` gives it, if any (by its index): a loop added
/// from the library (LIB-7).
pub fn place_with(s: &mut Session, files: &[Imported], at: &Target, follow: &[Option<f64>]) -> Result<Placed, EditError> {
    let follows = |i: usize| follow.get(i).copied().flatten();
    if files.is_empty() {
        return Err(refused("No file to bring in.".into()));
    }
    check_target(s, at)?;
    take_in(s, files)?;
    let tempo = s.accepted().compiled.data.tempo().clone();
    let beat = at.beat();
    match at {
        Target::Lane { module, lane, .. } => {
            let addr = LaneAddr { module: Key::new(module).map_err(refused)?, lane: Key::new(lane).map_err(refused)? };
            let mut start = beat;
            let mut put = vec![];
            for (i, f) in files.iter().enumerate() {
                let clip = clip_at(f, start, &tempo, follows(i));
                start += clip["length"].as_f64().expect("a clip's length");
                put.push(clip);
            }
            let done = clips::edit(s, &Gesture::Set { lane: addr, put, delete: vec![] })?;
            Ok(Placed { edited: done.edited, made: done.made, tracks: vec![] })
        }
        Target::Track { .. } | Target::Below { .. } => {
            // A new audio track for each file, named after it, its clip at the beat: one Tx.
            let after = match at {
                Target::Track { module, .. } => Some(module.as_str()),
                _ => None,
            };
            let new: Vec<NewTrack> = files
                .iter()
                .enumerate()
                .map(|(i, f)| NewTrack {
                    play: Play::Audio,
                    label: Some(track_label(f)),
                    clips: vec![clip_at(f, beat, &tempo, follows(i))],
                    ..NewTrack::default()
                })
                .collect();
            let made = tracks::add_tracks(s, &new, after, None)?;
            let data = &s.accepted().compiled.data;
            let mut clips = vec![];
            for m in &made {
                let lane = LaneAddr { module: Key::new(&m.module).map_err(refused)?, lane: Key::new(AUDIO_LANE).map_err(refused)? };
                let ids = data
                    .lane(&m.module, AUDIO_LANE)
                    .map(|d| d.ids().into_iter().flatten().map(str::to_string).collect::<Vec<_>>())
                    .unwrap_or_default();
                clips.extend(ids.into_iter().map(|id| (lane.clone(), id)));
            }
            let edited = made[0].edited.clone();
            Ok(Placed { edited, made: clips, tracks: made.into_iter().map(|m| (m.module, m.label)).collect() })
        }
    }
}

/// Whether clips can go at `at` in the accepted revision, in words: a beat in the song, on an audio
/// lane, or after a track that is there. Checked before a file is named into `assets/` (LIB-7), so a
/// refusal leaves nothing behind.
pub fn check_target(s: &Session, at: &Target) -> Result<(), EditError> {
    let beat = at.beat();
    if !(beat.is_finite() && beat >= 0.0) {
        return Err(refused("A clip can't start before the song starts.".into()));
    }
    match at {
        Target::Lane { module, lane, .. } => {
            audio_lane(s, &LaneAddr { module: Key::new(module).map_err(refused)?, lane: Key::new(lane).map_err(refused)? })
        }
        Target::Track { module, .. } if !s.accepted().compiled.ir.modules.iter().any(|m| m.key == *module) => {
            Err(EditError::Missing(format!("There's no track `{module}`.")))
        }
        _ => Ok(()),
    }
}

/// Whether `addr` is an audio lane of the accepted revision, in words.
fn audio_lane(s: &Session, addr: &LaneAddr) -> Result<(), EditError> {
    let rev = s.accepted();
    let m = rev.compiled.ir.modules.iter().find(|m| m.key == addr.module.as_str());
    let m = m.ok_or_else(|| EditError::Missing(format!("There's no track `{}`.", addr.module)))?;
    let decl = m
        .lanes
        .iter()
        .find(|l| l.key == addr.lane.as_str())
        .ok_or_else(|| EditError::Missing(format!("{} has no lane `{}`.", m.label(), addr.lane)))?;
    match m2_runtime::lane_kind(decl.kind) {
        LaneKind::Audio => Ok(()),
        _ => Err(refused(format!("{}'s {} lane plays notes or automation: drop audio on an audio track.", m.label(), decl.label()))),
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
