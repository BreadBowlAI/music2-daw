//! The list of the hidden copies imports are making in a song's `assets/` (AGENT-53): a small file
//! for each in `.music2/imports/` (FMT-20). Anybody can give a file any name, and read off a file's
//! number and time and put them in it, so no name says who made a file. This list does: music2
//! writes it, and what a stopped import left is found by it, never by the names in `assets/`.

use std::fs::File;
use std::io::{ErrorKind, Seek, Write};
use std::path::{Path, PathBuf};

use m2_song::path::{ASSETS, LOCAL};
use serde::{Deserialize, Serialize};

use crate::render::is_at;

/// Where the list is, in [`LOCAL`].
const LIST: &str = "imports";

/// One copy: its name in `assets/`, and which file it is.
#[derive(Serialize, Deserialize)]
struct Entry {
    copy: String,
    #[serde(flatten)]
    which: Which,
}

/// Which file one is: its number on the disk, the nanosecond it was made, and its mark
/// ([`m2_os::fs::mark`]). The mark alone is never another file's: FAT32 on a Mac gives a file made where
/// one was just deleted that one's number, and the same time for two seconds.
#[derive(Serialize, Deserialize, PartialEq)]
struct Which {
    file: u64,
    made: u64,
    mark: String,
}

/// A copy on the list, until this goes.
pub(crate) struct Listed(PathBuf);

impl Drop for Listed {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `id`'s copy in `folder`: the name of a hidden file for `asset`. No render's: those end in a
/// process id, and `id` starts with a letter.
pub(crate) fn copy_name(asset: &str, id: &str) -> String {
    format!(".{asset}.{id}.part")
}

/// Have the volume give `file`, a new one, the number it keeps. exFAT and FAT32 on a Mac number a file
/// by where its bytes are, so an empty one has a passing number until it has room on the disk: macOS 26
/// gives it that when a byte of it is pushed, macOS 15 not before it is closed, both when it is made
/// longer. What is written next goes over that byte: cut to nothing, the file would lose its number again.
pub(crate) fn settle(mut file: &File) -> std::io::Result<()> {
    file.set_len(1)?;
    #[cfg(test)]
    tests::made_longer(file);
    file.write_all(&[0])?;
    push(file)?;
    file.rewind()
}

/// [`m2_os::fs::push`], which a test's volume hears of.
fn push(file: &File) -> std::io::Result<()> {
    m2_os::fs::push(file)?;
    #[cfg(test)]
    tests::pushed(file);
    Ok(())
}

/// Put `copy` ([`copy_name`]) of `id`, which is `file` ([`settle`]d), on `song`'s list. Its lock is held by now,
/// so nobody clears it up. None if it can't be told from another file, or the list can't be
/// written: then it is never cleared up, only left.
pub(crate) fn list(song: &Path, id: &str, copy: String, file: &File) -> Option<Listed> {
    let entry = serde_json::to_vec(&Entry { copy, which: which(file)? }).ok()?;
    let folder = song.join(LOCAL).join(LIST);
    std::fs::create_dir_all(&folder).ok()?;
    let at = folder.join(format!("{id}.json"));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&at).ok()?;
    let listed = Listed(at);
    f.write_all(&entry).ok()?;
    Some(listed)
}

/// Take away the copies on `song`'s list that nobody holds: imports that were stopped left them. An
/// entry goes with its copy, or when that isn't there any more. One that can't be read stays, as it
/// may be one just being written.
pub fn clear_up(song: &Path) {
    let Ok(entries) = std::fs::read_dir(song.join(LOCAL).join(LIST)) else { return };
    for e in entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())) {
        let at = e.path();
        if read(&at).is_some_and(|entry| is_gone(&song.join(ASSETS).join(&entry.copy), &entry)) {
            let _ = std::fs::remove_file(at);
        }
    }
}

/// The entry at `at`, if it is of a copy of its own id's name: never a path to somewhere else.
fn read(at: &Path) -> Option<Entry> {
    let id = at.file_name()?.to_str()?.strip_suffix(".json")?;
    let entry: Entry = serde_json::from_slice(&std::fs::read(at).ok()?).ok()?;
    let asset = entry.copy.strip_prefix('.')?.strip_suffix(&format!(".{id}.part"))?;
    (!asset.contains(['/', '\\'])).then_some(entry)
}

/// Whether the copy at `path` isn't there, once it is taken away if it is and nobody holds it.
/// Another file there is somebody else's, and stays.
fn is_gone(path: &Path, entry: &Entry) -> bool {
    match m2_os::fs::entry(path) {
        // A pipe there would be waited for, a link followed.
        Ok(there) if !there.file => return true,
        Err(e) if e.kind() == ErrorKind::NotFound => return true,
        Err(_) => return false,
        Ok(_) => {}
    }
    let Ok(f) = File::open(path) else { return false };
    let Some(now) = which(&f) else { return false };
    if now != entry.which {
        return true;
    }
    if !m2_os::fs::try_lock(&f).is_ok_and(|taken| taken) {
        return false;
    }
    #[cfg(test)]
    tests::CLEARING.with(|c| c.borrow().as_ref().map(|clearing| clearing(path)));
    // Asked of its path last: another file may be there since it was opened.
    !is_at(&f, path) || std::fs::remove_file(path).is_ok()
}

/// Which file `file` is. None on a volume that has no marks, or doesn't say when a file was made: there
/// nothing tells a dead copy from a file somebody made in its place, so none is listed or taken away.
fn which(file: &File) -> Option<Which> {
    let made = file.metadata().ok()?.created().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    let made = u64::try_from(made.as_nanos()).ok().filter(|made| *made != 0)?;
    let number = m2_os::fs::file_id_of(file).ok()?.index();
    let mark = m2_os::fs::mark(file).ok();
    #[cfg(test)]
    let tests::Said { number, made, mark } = tests::said(file, tests::Said { number, made, mark });
    Some(Which { file: number, made, mark: mark? })
}

#[cfg(test)]
#[path = "copies_tests.rs"]
pub(crate) mod tests;
