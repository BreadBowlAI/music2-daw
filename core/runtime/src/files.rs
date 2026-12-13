//! Where the engine reads the files a render plays (PLAT-3, RENDER-30): from the disk, as the app
//! does, or from bytes its caller gave, as the web does, which has no files (the web engine note,
//! `docs/designs/live/web-engine.md`, track `runtime-web`). Every file a render reads goes through
//! here: each package's `m2pkg.toml`, module and listing ([`crate::PackageSet::with_files`]), the
//! song's assets (a clip's file, read in place as it plays; a Sampler's samples, decoded whole) and
//! the package files its kernels read ([`crate::audio::Cache`]).
//!
//! [`Files`] are the bytes, by the paths the song's data and its packages name: a render that was
//! given them reads those alone, never the disk, and a path not among them is a file that isn't
//! there. Each is hashed once, as it is given: what the hash cache's stamp is for a file on disk.
//! Each file a kernel reads is decoded once for every render made with them, which share it,
//! read-only; once held ([`Files::hold`]), a recording's bytes are let go (WEB-58).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use m2_song::{DataSet, LaneData, Sha};

use crate::audio::{Asset, Found};
use crate::decode::Cut;

/// Files given as bytes, by path: what a render reads instead of the disk.
#[derive(Clone, Debug, Default)]
pub struct Files {
    by_path: BTreeMap<PathBuf, Given>,
    /// The files that are a web bundle's cut of a recording, its first part (WEB-56): what each holds.
    cuts: BTreeMap<PathBuf, Cut>,
    /// Each file a kernel reads, decoded once: shared by every copy of these files and every render
    /// made with them (WEB-58).
    decoded: Arc<Decoded>,
}

/// One file's bytes, and their SHA-256. Its bytes are none once it was decoded and let go
/// ([`Files::hold`]).
#[derive(Clone, Debug)]
struct Given {
    bytes: Option<Arc<[u8]>>,
    sha: Sha,
}

/// The files kernels read, decoded, by their hash and how they are held (whole, or a web bundle's
/// cut): what each was decoded to, kept while the files are.
#[derive(Default)]
struct Decoded(Mutex<HashMap<Decode, Found<Asset>>>);

/// A file a kernel reads, as [`Decoded`] knows it: its hash, and its cut when it is one.
type Decode = (Sha, Option<Cut>);

impl std::fmt::Debug for Decoded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let n = self.0.lock().unwrap_or_else(PoisonError::into_inner).len();
        write!(f, "Decoded({n})")
    }
}

impl Files {
    pub fn new() -> Files {
        Files::default()
    }

    /// The file at `path` holds `bytes`, replacing any it held.
    pub fn insert(&mut self, path: impl Into<PathBuf>, bytes: impl Into<Arc<[u8]>>) {
        let bytes = bytes.into();
        let sha = Sha::of(&bytes);
        self.by_path.insert(path.into(), Given { bytes: Some(bytes), sha });
    }

    /// The file at `path` is a web bundle's cut of a recording (WEB-56): its first part, as `cut`
    /// says, read as [`crate::decode::load_cut`] reads it.
    pub fn cut(&mut self, path: impl Into<PathBuf>, cut: Cut) {
        self.cuts.insert(path.into(), cut);
    }

    /// The bytes of the file at `path`, when it was given and they weren't let go.
    pub fn get(&self, path: &Path) -> Option<&[u8]> {
        self.by_path.get(path).and_then(|g| g.bytes.as_deref())
    }

    /// Every file, by path, in path order, with its SHA-256, worked out as it was given; a
    /// recording whose bytes were let go ([`Files::hold`]) with none.
    pub fn iter(&self) -> impl Iterator<Item = (&Path, &[u8], Sha)> {
        self.by_path.iter().map(|(p, g)| (p.as_path(), g.bytes.as_deref().unwrap_or_default(), g.sha))
    }

    /// WEB-58: decode once each file `data`'s kernels read among these files, held as every render
    /// made with them shares it ([`crate::audio::Cache`]), and let go of its bytes: nothing reads
    /// them again but a clip, which reads its file's bytes as it plays, so a file a clip of `data`
    /// plays keeps them.
    pub fn hold(&mut self, data: &DataSet) {
        let clips: BTreeSet<PathBuf> = data
            .lanes()
            .flat_map(|(_, d)| match &**d {
                LaneData::Audio(clips) => clips.as_slice(),
                _ => &[],
            })
            .filter_map(|c| data.asset_path(&c.asset))
            .collect();
        for name in data.kernel_assets().keys() {
            let Some(path) = data.asset_path(name) else { continue };
            let Some(sha) = self.by_path.get(&path).filter(|g| g.bytes.is_some()).map(|g| g.sha) else { continue };
            self.decoded(&path, sha, || Found::of(crate::decode::load_given(self, &path), Asset::is_empty));
            if !clips.contains(&path)
                && let Some(g) = self.by_path.get_mut(&path)
            {
                g.bytes = None;
            }
        }
    }

    /// What the file at `path`, whose hash is `sha`, decodes to: decoded by `decode` the first time,
    /// then the same for every render made with these files, read-only.
    fn decoded(&self, path: &Path, sha: Sha, decode: impl FnOnce() -> Found<Asset>) -> Found<Asset> {
        let mut held = self.decoded.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.entry((sha, self.cuts.get(path).copied())).or_insert_with(decode).clone()
    }

    /// The bytes of the file at `path`, given: refused when it wasn't, or they were let go.
    pub(crate) fn bytes(&self, path: &Path) -> io::Result<Arc<[u8]>> {
        self.given(path)?.bytes.clone().ok_or_else(|| io::Error::other(format!("the bytes of {} were let go once decoded", path.display())))
    }

    /// What a web bundle's cut at `path` holds (WEB-56), when the file there is one.
    pub(crate) fn cut_of(&self, path: &Path) -> Option<Cut> {
        self.cuts.get(path).copied()
    }

    /// How many files it holds.
    pub fn len(&self) -> usize {
        self.by_path.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_path.is_empty()
    }

    fn given(&self, path: &Path) -> io::Result<&Given> {
        self.by_path
            .get(path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{} isn't among the files given", path.display())))
    }
}

/// How the engine reads files: from the disk, from the bytes given alone, or from the disk but for
/// the files given, read from their bytes (the export's checking render, which plays a web bundle's
/// cuts: WEB-55).
#[derive(Clone, Debug, Default)]
pub(crate) enum Reads {
    #[default]
    Disk,
    Given(Arc<Files>),
    Over(Arc<Files>),
}

impl Reads {
    /// What the file at `path`, whose hash is `sha`, decodes to, `decode` decoding it: from the disk,
    /// each time; from the files given, once for every render made with them (WEB-58).
    pub(crate) fn decoded(&self, path: &Path, sha: Sha, decode: impl FnOnce() -> Found<Asset>) -> Found<Asset> {
        match self.files(path) {
            None => decode(),
            Some(f) => f.decoded(path, sha, decode),
        }
    }

    /// The files given that a read of `path` reads: none when it reads the disk.
    pub(crate) fn files(&self, path: &Path) -> Option<&Files> {
        match self {
            Reads::Disk => None,
            Reads::Given(f) => Some(f),
            Reads::Over(f) => f.by_path.contains_key(path).then_some(&**f),
        }
    }

    /// The whole file at `path`.
    pub(crate) fn read(&self, path: &Path) -> io::Result<Arc<[u8]>> {
        match self.files(path) {
            None => std::fs::read(path).map(Arc::from),
            Some(f) => f.bytes(path),
        }
    }

    /// The file at `path` as text: refused, as a file on the disk is, when it isn't UTF-8.
    pub(crate) fn read_to_string(&self, path: &Path) -> io::Result<String> {
        match self.files(path) {
            None => std::fs::read_to_string(path),
            Some(f) => String::from_utf8(f.bytes(path)?.to_vec())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "stream did not contain valid UTF-8")),
        }
    }

    /// The SHA-256 of the file at `path`: on the disk the hash cache's, a stamp lookup when it is
    /// unchanged; given, the hash of its bytes, worked out once.
    pub(crate) fn hash(&self, path: &Path) -> io::Result<Sha> {
        match self.files(path) {
            None => m2_song::HashCache::global().hash(path),
            Some(f) => Ok(f.given(path)?.sha),
        }
    }

    /// The file at `path`, open to be read in place.
    pub(crate) fn open(&self, path: &Path) -> io::Result<Opened> {
        match self.files(path) {
            None => File::open(path).map(Opened::File),
            Some(f) => Ok(Opened::Bytes(f.bytes(path)?)),
        }
    }
}

/// A file open to be read in place (RENDER-30): on the disk, read with `m2_os::fs::read_at` and
/// never mapped; or given, its bytes, copied from. The same reads give the same bytes either way.
#[derive(Debug)]
pub(crate) enum Opened {
    File(File),
    Bytes(Arc<[u8]>),
}

impl Opened {
    /// Up to `buf.len()` bytes from `offset`: how many it read, 0 at the end.
    pub(crate) fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        match self {
            Opened::File(f) => m2_os::fs::read_at(f, buf, offset),
            Opened::Bytes(b) => Ok(copy_at(b, buf, offset)),
        }
    }

    /// `buf.len()` bytes from `offset`, read in pieces of `piece` from a file: fewer only at its
    /// end. How many it read.
    pub(crate) fn read_full_at(&self, buf: &mut [u8], offset: u64, piece: usize) -> io::Result<usize> {
        match self {
            Opened::File(f) => m2_os::fs::read_full_at(f, buf, offset, piece),
            Opened::Bytes(b) => Ok(copy_at(b, buf, offset)),
        }
    }

    /// Its length in bytes.
    pub(crate) fn len(&self) -> io::Result<u64> {
        match self {
            Opened::File(f) => Ok(f.metadata()?.len()),
            Opened::Bytes(b) => Ok(b.len() as u64),
        }
    }
}

/// Copy what `bytes` hold from `offset` into `buf`, as much as fits: how many.
fn copy_at(bytes: &[u8], buf: &mut [u8], offset: u64) -> usize {
    let from = usize::try_from(offset).map_or(bytes.len(), |o| o.min(bytes.len()));
    let n = buf.len().min(bytes.len() - from);
    buf[..n].copy_from_slice(&bytes[from..from + n]);
    n
}
