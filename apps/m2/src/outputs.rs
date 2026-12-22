//! What a command of `m2` writes, checked before anything renders (AGENT-47): never into the song,
//! never over what it reads, and never over a file that is there. `m2 listen`'s WAVs and picture
//! are made with it, and any other command that writes a WAV uses the same.

use std::ffi::OsString;
use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use m2_os::fs::FileId;

/// What a listen reads, which none of its outputs may be (AGENT-47): the song's folder, and the
/// files it measures or checks, by what they are, whatever names them.
pub struct Inputs {
    pub song: Option<FileId>,
    pub files: Vec<FileId>,
}

impl Inputs {
    pub fn of(song: Option<&Path>, files: &[&Path]) -> Result<Inputs> {
        let song = song.map(|s| m2_os::fs::file_id(s).with_context(|| format!("reading {}", s.display()))).transpose()?;
        // A file that can't be read is refused by what reads it, later.
        let files = files.iter().filter_map(|f| m2_os::fs::file_id(f).ok()).collect();
        Ok(Inputs { song, files })
    }
}

/// Where an output goes (AGENT-47): its folder as the disk has it, outside the song, and known by
/// what it is, so two spellings of one folder are one; and its name there.
#[derive(Clone)]
pub struct Place {
    pub folder: PathBuf,
    pub id: FileId,
    pub name: OsString,
}

/// Where `path`, given to `flag`, goes; or why it can't, with nothing rendered.
pub fn place(path: &Path, flag: &str, inputs: &Inputs) -> Result<Place> {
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

/// A WAV made new before anything renders (AGENT-46, AGENT-47): never a file or a link that was
/// there. Removed again unless the listen succeeds.
pub struct NewWav {
    pub path: PathBuf,
    pub place: Place,
    pub file: File,
    pub id: FileId,
    /// Set once all of the command's work has succeeded, so the file is kept.
    pub done: bool,
}

impl NewWav {
    pub fn new(path: &Path, inputs: &Inputs) -> Result<NewWav> {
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
