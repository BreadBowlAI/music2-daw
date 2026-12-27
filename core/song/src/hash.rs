//! Content hashes of assets and state blobs, and the cache that keeps compile from reading
//! them again (FMT-15, FMT-16).
//!
//! The cache is keyed by `(path, size, mtime, ctime, inode)`. An entry whose mtime lies
//! within the volume's timestamp resolution of the moment it was cached is unverified and is
//! hashed again on next use (git's racy-timestamp rule): a file rewritten in place with the
//! same length within that window would otherwise keep its old hash. The resolution is taken
//! as 2 seconds, the coarsest of the volumes a project may be on (FAT and exFAT), so a file
//! changed in the last 2 seconds before it was hashed is hashed once more.
//!
//! The cache lives in memory, and on disk only where a host asks ([`HashCache::persist_in`]):
//! the OS's cache folder (`m2_os::dirs::cache`) for the app and the CLI. Nothing here picks a
//! folder by itself, so tests never write outside their own.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The coarsest timestamp resolution of a volume a project may live on (exFAT).
const RESOLUTION_NS: i128 = 2_000_000_000;

/// The cache's file in its folder.
const FILE: &str = "hashes.json";

/// The hashes [`Sha::of_shared`] made, by the address of their text.
static SHARED: Mutex<BTreeMap<usize, (Weak<str>, Sha)>> = Mutex::new(BTreeMap::new());

/// A SHA-256 of a file's bytes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha([u8; 32]);

impl Sha {
    pub fn of(bytes: &[u8]) -> Sha {
        Sha(Sha256::digest(bytes).into())
    }

    /// The hash of a shared text, made once however many snapshots, bases and stores share it:
    /// a project's texts are shared between its revisions, and a one-note edit names its lane's
    /// hash several times (WRITE-12). Known by the text's address, held weakly, so an entry is only
    /// ever its own text's: an address is never reused while a `Weak` to it lives.
    pub fn of_shared(text: &Arc<str>) -> Sha {
        let key = Arc::as_ptr(text) as *const u8 as usize;
        let mine = |w: &Weak<str>| w.upgrade().is_some_and(|t| Arc::ptr_eq(&t, text));
        if let Some((_, sha)) = SHARED.lock().unwrap_or_else(|e| e.into_inner()).get(&key).filter(|(w, _)| mine(w)) {
            return *sha;
        }
        let sha = Sha::of(text.as_bytes());
        Sha::remember(text, sha);
        sha
    }

    /// Remember `sha` as `text`'s, which it is: made already by whoever has both.
    pub fn remember(text: &Arc<str>, sha: Sha) {
        debug_assert!(Sha::of(text.as_bytes()) == sha, "the hash remembered is the text's");
        let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        // Texts no longer shared by anything are let go as others come.
        shared.retain(|_, (w, _)| w.strong_count() > 0);
        shared.insert(Arc::as_ptr(text) as *const u8 as usize, (Arc::downgrade(text), sha));
    }

    /// Hash a file as it streams by.
    pub fn of_file(path: &Path) -> std::io::Result<Sha> {
        Sha::of_open(path, &File::open(path)?)
    }

    /// [`Self::of_file`], through `f`, which `path` was opened as.
    fn of_open(path: &Path, mut f: &File) -> std::io::Result<Sha> {
        let mut h = Sha256::new();
        let mut buf = vec![0u8; 1 << 16];
        loop {
            before_a_piece(path, f);
            let n = f.read(&mut buf)?;
            if n == 0 {
                return Ok(Sha(h.finalize().into()));
            }
            h.update(&buf[..n]);
        }
    }

    /// A reader that hashes what is read through it: `r`'s bytes as they go by, so a file read
    /// once is hashed as it was read ([`Hashing::sha`]).
    pub fn reading<R: Read>(r: R) -> Hashing<R> {
        Hashing { r, h: Sha256::new() }
    }

    /// All 64 hex digits.
    pub fn hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The asset pin: the first 16 hex digits (FMT-15).
    pub fn pin(&self) -> String {
        self.hex()[..16].to_string()
    }

    /// All 64 hex digits, lowercase, back to a hash.
    pub fn parse(hex: &str) -> Option<Sha> {
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return None;
        }
        let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect::<Option<_>>()?;
        Some(Sha(bytes.try_into().ok()?))
    }

    /// `sha256:<64 hex digits>`: how a Tx, a journal and a delta write a hash (WRITE-12).
    pub fn prefixed(&self) -> String {
        format!("sha256:{}", self.hex())
    }

    /// [`Sha::prefixed`]'s form back to a hash.
    pub fn parse_prefixed(s: &str) -> Option<Sha> {
        Sha::parse(s.strip_prefix("sha256:")?)
    }
}

/// A reader that hashes the bytes read through it ([`Sha::reading`]).
pub struct Hashing<R> {
    r: R,
    h: Sha256,
}

impl<R> Hashing<R> {
    /// The hash of every byte read through it so far.
    pub fn sha(self) -> Sha {
        Sha(self.h.finalize().into())
    }
}

impl<R: Read> Read for Hashing<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.r.read(buf)?;
        self.h.update(&buf[..n]);
        Ok(n)
    }
}

/// A SHA-256 its maker hashed as the bytes went by: a download, hashed as it is written (NET-5).
impl From<[u8; 32]> for Sha {
    fn from(digest: [u8; 32]) -> Sha {
        Sha(digest)
    }
}

impl fmt::Display for Sha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.prefixed())
    }
}

impl Serialize for Sha {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.prefixed())
    }
}

impl<'de> Deserialize<'de> for Sha {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Sha, D::Error> {
        let s = String::deserialize(d)?;
        Sha::parse_prefixed(&s).ok_or_else(|| serde::de::Error::custom(format!("`{s}` is not `sha256:` and 64 lowercase hex digits")))
    }
}

impl fmt::Debug for Sha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha({})", self.pin())
    }
}

/// Something a test does while a file is hashed ([`Sha::of_file`]), until it is dropped: what a
/// program beside music2 does to a file music2 is reading, at one place of the reading every time.
#[cfg(any(test, feature = "testing"))]
pub struct WhileHashed(PathBuf);

#[cfg(any(test, feature = "testing"))]
type Doing = Arc<dyn Fn(u64) + Send + Sync>;

/// By the file's real path. Tests hash other files beside these.
#[cfg(any(test, feature = "testing"))]
static DOING: Mutex<BTreeMap<PathBuf, Doing>> = Mutex::new(BTreeMap::new());

#[cfg(any(test, feature = "testing"))]
impl WhileHashed {
    /// `what` is run before each piece of the file at `path` is read, on the thread that reads it,
    /// with how many of its bytes were read by then: 0 first, all of them last.
    pub fn new(path: &Path, what: impl Fn(u64) + Send + Sync + 'static) -> WhileHashed {
        let path = path.canonicalize().expect("a file to hash");
        DOING.lock().unwrap_or_else(|e| e.into_inner()).insert(path.clone(), Arc::new(what));
        WhileHashed(path)
    }
}

#[cfg(any(test, feature = "testing"))]
impl Drop for WhileHashed {
    fn drop(&mut self) {
        DOING.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
    }
}

#[cfg(any(test, feature = "testing"))]
fn before_a_piece(path: &Path, mut f: &File) {
    let doing = |p: PathBuf| DOING.lock().unwrap_or_else(|e| e.into_inner()).get(&p).cloned();
    if let Some(what) = path.canonicalize().ok().and_then(doing) {
        what(std::io::Seek::stream_position(&mut f).expect("a plain file"));
    }
}

#[cfg(not(any(test, feature = "testing")))]
fn before_a_piece(_: &Path, _: &File) {}

/// What identifies a file's version on disk without reading it: `m2_os::fs::Stamp`'s four
/// numbers, in the form the cache file saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    size: u64,
    mtime: i128,
    ctime: i128,
    inode: u64,
}

impl Stamp {
    fn of(meta: &std::fs::Metadata) -> Stamp {
        let m2_os::fs::Stamp { size, mtime, ctime, inode } = m2_os::fs::Stamp::of(meta);
        Stamp { size, mtime, ctime, inode }
    }

    /// Of what is at `path`, links followed; None when nothing is.
    fn at(path: &Path) -> Option<Stamp> {
        std::fs::metadata(path).ok().map(|m| Stamp::of(&m))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    stamp: Stamp,
    /// When it was hashed, in nanoseconds since the epoch.
    cached: i128,
    sha: String,
}

impl Entry {
    /// Whether the file can't have changed within its mtime's resolution after it was hashed.
    fn verified(&self) -> bool {
        self.stamp.mtime < self.cached - RESOLUTION_NS
    }

    /// [`Self::verified`], by the time of its last change too: a file saved with an older time (a
    /// copy that keeps it, a sync) was changed when it was saved, not when its mtime says.
    fn settled(&self) -> bool {
        self.verified() && self.stamp.ctime < self.cached - RESOLUTION_NS
    }
}

/// A file as it was hashed ([`HashCache::look`]).
#[derive(Debug)]
pub struct Look {
    pub sha: Sha,
    path: PathBuf,
    /// The stamp it kept from before its first byte was read until after its last; None when it
    /// changed meanwhile, or something else took its place.
    stamp: Option<Stamp>,
}

impl Look {
    /// Whether the path still names the file [`Self::sha`] is of, with nothing written to it since
    /// its first byte was read. By its stamp: a stat, nothing read. What a stamp can't tell, this
    /// can't: a write within the tick of the volume's clock the last one before it was in.
    pub fn holds(&self) -> bool {
        self.stamp.is_some() && Stamp::at(&self.path) == self.stamp
    }
}

/// Hashes by absolute path, checked against each file's stamp before use.
pub struct HashCache {
    entries: Mutex<HashMap<PathBuf, Entry>>,
    /// Where it is saved, if anywhere, and whether it changed since.
    disk: Mutex<(Option<PathBuf>, bool)>,
    /// Files hashed by reading them, for tests.
    reads: std::sync::atomic::AtomicUsize,
}

impl HashCache {
    pub fn new() -> HashCache {
        HashCache { entries: Mutex::default(), disk: Mutex::default(), reads: Default::default() }
    }

    /// The process's cache.
    pub fn global() -> &'static HashCache {
        static CACHE: OnceLock<HashCache> = OnceLock::new();
        CACHE.get_or_init(HashCache::new)
    }

    /// Keep the cache in `dir` (`m2_os::dirs::cache`): load what is there, and save to it from now
    /// on. A missing or unreadable cache file is an empty cache.
    pub fn persist_in(&self, dir: &Path) {
        let file = dir.join(FILE);
        if let Ok(text) = std::fs::read_to_string(&file)
            && let Ok(saved) = serde_json::from_str::<HashMap<PathBuf, Entry>>(&text)
        {
            let mut entries = self.entries.lock().expect("not poisoned");
            for (p, e) in saved {
                entries.entry(p).or_insert(e);
            }
        }
        *self.disk.lock().expect("not poisoned") = (Some(file), false);
    }

    /// The SHA-256 of the file at `path`, from the cache when its stamp still matches and the
    /// entry is verified, and otherwise by reading it.
    pub fn hash(&self, path: &Path) -> std::io::Result<Sha> {
        self.seen(path, Entry::verified).map(|l| l.sha)
    }

    /// [`Self::hash`], for what must be done with that very file, or not at all: with what says,
    /// after anything else that takes a while, if the hash is still of what is there. A kept hash
    /// serves only when the file wasn't changed just before it was made, whatever its mtime says.
    pub fn look(&self, path: &Path) -> std::io::Result<Look> {
        self.seen(path, Entry::settled)
    }

    fn seen(&self, path: &Path, good: fn(&Entry) -> bool) -> std::io::Result<Look> {
        let seen = |sha, stamp| Look { sha, path: path.to_path_buf(), stamp };
        let meta = std::fs::metadata(path)?;
        let stamp = Stamp::of(&meta);
        if let Some(e) = self.entries.lock().expect("not poisoned").get(path)
            && e.stamp == stamp
            && good(e)
            && let Some(sha) = Sha::parse(&e.sha)
        {
            return Ok(seen(sha, Some(stamp)));
        }
        let cached = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i128);
        let f = File::open(path)?;
        // Of the file that is open: the path may name another by now.
        let stamp = Stamp::of(&f.metadata()?);
        let sha = Sha::of_open(path, &f)?;
        self.reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // A write during the read, or another file moved over this one, and the hash is of no file
        // that is there: it's what was read, but nothing to keep.
        if Stamp::of(&f.metadata()?) != stamp || Stamp::at(path) != Some(stamp) {
            return Ok(seen(sha, None));
        }
        self.entries.lock().expect("not poisoned").insert(path.to_path_buf(), Entry { stamp, cached, sha: sha.hex() });
        self.disk.lock().expect("not poisoned").1 = true;
        Ok(seen(sha, Some(stamp)))
    }

    /// Save the cache, if it is kept on disk and changed. Failing to is not an error: the
    /// cache can always be rebuilt.
    pub fn save(&self) {
        let mut disk = self.disk.lock().expect("not poisoned");
        let (Some(file), true) = (&disk.0, disk.1) else { return };
        let text = serde_json::to_string(&*self.entries.lock().expect("not poisoned")).expect("entries serialise");
        let part = file.with_extension(format!("{}.part", std::process::id()));
        let saved = file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok())
            && std::fs::write(&part, text).is_ok()
            && std::fs::rename(&part, file).is_ok();
        if saved {
            disk.1 = false;
        } else {
            std::fs::remove_file(&part).ok();
        }
    }

    #[cfg(test)]
    fn reads(&self) -> usize {
        self.reads.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl Default for HashCache {
    fn default() -> HashCache {
        HashCache::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("m2-hash-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn pins_are_the_first_16_hex_digits() {
        let sha = Sha::of(b"abc");
        assert_eq!(sha.hex(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha.pin(), "ba7816bf8f01cfea");
        assert_eq!(Sha::parse(&sha.hex()), Some(sha));
        assert_eq!(Sha::parse("ba78"), None);
        assert_eq!(Sha::parse(&sha.hex().to_uppercase()), None, "one spelling");
        assert_eq!(sha.prefixed(), format!("sha256:{}", sha.hex()));
        assert_eq!(Sha::parse_prefixed(&sha.prefixed()), Some(sha));
        assert_eq!(Sha::parse_prefixed(&sha.hex()), None);
        assert_eq!(serde_json::to_string(&sha).unwrap(), format!("\"{}\"", sha.prefixed()));
        assert_eq!(serde_json::from_str::<Sha>(&format!("\"{}\"", sha.prefixed())).unwrap(), sha);
    }

    // FMT-16: an unchanged, verified file is not read again; a changed one is.
    #[test]
    fn cached_by_stamp() {
        let d = dir("stamp");
        let f = d.join("a.wav");
        std::fs::write(&f, b"one").unwrap();
        // Old enough that the entry is verified when cached.
        let old = SystemTime::now() - std::time::Duration::from_secs(60);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
        let cache = HashCache::new();
        assert_eq!(cache.hash(&f).unwrap(), Sha::of(b"one"));
        assert_eq!(cache.hash(&f).unwrap(), Sha::of(b"one"));
        assert_eq!(cache.reads(), 1, "the second use comes from the cache");
        std::fs::write(&f, b"two!").unwrap();
        assert_eq!(cache.hash(&f).unwrap(), Sha::of(b"two!"));
        assert_eq!(cache.reads(), 2);
        std::fs::remove_dir_all(d).ok();
    }

    // FMT-16, AGENT-53: a hash is of the file that is there only if that file was one and the same
    // from before its first byte was read until after its last. One that changed meanwhile, in what
    // was read already or as a whole, is told apart, whatever its time says, and its hash isn't kept.
    #[test]
    fn a_file_that_changes_while_it_is_read_is_no_file_that_was_read() {
        use std::io::{Seek, SeekFrom, Write};
        type Change = fn(&Path);
        fn moved_over(p: &Path) {
            std::fs::write(p.with_extension("next"), b"another file").unwrap();
            std::fs::rename(p.with_extension("next"), p).unwrap();
        }
        fn written(p: &Path) {
            let mut f = File::options().write(true).open(p).unwrap();
            f.seek(SeekFrom::Start(100)).unwrap();
            f.write_all(b"new!").unwrap();
        }
        fn touched(p: &Path) {
            File::options().write(true).open(p).unwrap().set_modified(SystemTime::now()).unwrap();
        }
        let cases: [(&str, Change); 5] = [
            ("another moved over it", moved_over),
            ("written over behind the reading", written),
            ("made longer", |p| File::options().append(true).open(p).unwrap().write_all(b"more").map(drop).unwrap()),
            ("gone", |p| std::fs::remove_file(p).unwrap()),
            ("touched", touched),
        ];
        let whole: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
        // As the first piece is about to be read, half way, and with every byte read.
        for when in [0, 131_072, 200_000] {
            for (what, change) in cases {
                let d = dir("while-read");
                let f = d.join("a.wav");
                std::fs::write(&f, &whole).unwrap();
                File::options().write(true).open(&f).unwrap().set_modified(SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
                let (cache, at) = (HashCache::new(), f.clone());
                let look = {
                    let _changing = WhileHashed::new(&f, move |read| {
                        if read == when {
                            change(&at)
                        }
                    });
                    cache.look(&f).unwrap()
                };
                assert!(!look.holds(), "{what} at {when}");
                assert!(cache.entries.lock().unwrap().is_empty(), "{what} at {when}: nothing kept");
                if let Ok(now) = std::fs::read(&f) {
                    let again = cache.look(&f).unwrap();
                    assert!(again.sha == Sha::of(&now) && again.holds(), "{what} at {when}: the next look is of what is there");
                }
                std::fs::remove_dir_all(d).ok();
            }
        }
    }

    // AGENT-53: a look holds for as long as nobody changes the file after it, a kept one too, and
    // asking reads nothing.
    #[test]
    fn a_look_holds_until_the_file_changes() {
        for kept in [false, true] {
            let d = dir("holds");
            let f = d.join("a.wav");
            std::fs::write(&f, b"one").unwrap();
            let old = SystemTime::now() - std::time::Duration::from_secs(60);
            File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
            let cache = HashCache::new();
            let look = || cache.look(&f).unwrap();
            if kept {
                look();
                // As if it had been hashed long after it was saved, not just after.
                cache.entries.lock().unwrap().get_mut(&f).unwrap().cached += 60 * 1_000_000_000;
            }
            let first = look();
            assert!(first.holds() && first.holds() && first.sha == Sha::of(b"one"));
            assert_eq!(cache.reads(), 1, "read once, kept: {kept}");
            std::fs::write(&f, b"two").unwrap();
            assert!(!first.holds(), "written over, kept: {kept}");
            let second = look();
            assert!(second.holds() && second.sha == Sha::of(b"two") && !first.holds());
            std::fs::write(d.join("b.wav"), b"two").unwrap();
            std::fs::rename(d.join("b.wav"), &f).unwrap();
            assert!(!second.holds(), "another file, of the same bytes");
            std::fs::remove_file(&f).unwrap();
            assert!(!second.holds(), "gone");
            std::fs::remove_dir_all(d).ok();
        }
    }

    // FMT-16: git's racy-timestamp rule. A file written in place with the same length and the
    // same mtime right after it was hashed must not keep the old hash.
    #[test]
    fn racy_entries_are_hashed_again() {
        let d = dir("racy");
        let f = d.join("a.wav");
        std::fs::write(&f, b"aaaa").unwrap();
        let cache = HashCache::new();
        assert_eq!(cache.hash(&f).unwrap(), Sha::of(b"aaaa"));
        // Same length, and the mtime put back: only the content changed.
        let mtime = std::fs::metadata(&f).unwrap().modified().unwrap();
        std::fs::write(&f, b"bbbb").unwrap();
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(mtime).unwrap();
        assert_eq!(cache.hash(&f).unwrap(), Sha::of(b"bbbb"), "an entry cached within the resolution is unverified");
        std::fs::remove_dir_all(d).ok();
    }

    // FMT-16: the rule itself. ctime alone catches most rewrites on Unix, but not on volumes
    // whose timestamps are 2 seconds apart.
    #[test]
    fn an_entry_is_verified_only_past_the_resolution() {
        let at = |mtime: i128, cached: i128| Entry { stamp: Stamp { size: 1, mtime, ctime: mtime, inode: 1 }, cached, sha: String::new() };
        let s = 1_000_000_000;
        assert!(!at(10 * s, 10 * s).verified());
        assert!(!at(10 * s, 11 * s).verified());
        assert!(!at(10 * s, 12 * s).verified());
        assert!(at(10 * s, 12 * s + 1).verified());
        assert!(at(10 * s, 60 * s).verified());
    }

    // AGENT-53: a look goes by the time of a file's last change too, which nobody can set. A file
    // saved with an older time (a copy that keeps it, a sync) was changed when it was saved, not when
    // it says, and can be again in the same tick, with the same time again.
    #[test]
    fn a_look_at_a_new_file_with_an_old_time_reads_it() {
        let at = |ctime: i128, cached: i128| Entry { stamp: Stamp { size: 1, mtime: 10, ctime, inode: 1 }, cached, sha: String::new() };
        let s = 1_000_000_000;
        assert!(!at(60 * s, 60 * s).settled());
        assert!(!at(60 * s, 62 * s).settled());
        assert!(at(60 * s, 62 * s + 1).settled());
        assert!(at(0, 62 * s).settled(), "a volume that has no such time");

        let d = dir("old-time");
        let f = d.join("a.wav");
        let old = SystemTime::now() - std::time::Duration::from_secs(3_600);
        let cache = HashCache::new();
        for i in 0..500u32 {
            let bytes = i.to_le_bytes();
            std::fs::write(&f, bytes).unwrap();
            File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
            assert_eq!(cache.look(&f).unwrap().sha, Sha::of(&bytes), "save {i}");
        }
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn persists_where_asked() {
        let d = dir("persist");
        let f = d.join("a.wav");
        std::fs::write(&f, b"x").unwrap();
        let old = SystemTime::now() - std::time::Duration::from_secs(60);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
        let cache = HashCache::new();
        cache.persist_in(&d.join("cache"));
        cache.hash(&f).unwrap();
        cache.save();
        let again = HashCache::new();
        again.persist_in(&d.join("cache"));
        assert_eq!(again.hash(&f).unwrap(), Sha::of(b"x"));
        assert_eq!(again.reads(), 0, "read from the saved cache");
        std::fs::remove_dir_all(d).ok();
    }

    // WRITE-12 (the G11 fix's A.6): a shared text's hash is made once and is always its own: texts
    // with the same bytes agree, and a text made where a freed one was never gets the old hash.
    #[test]
    fn a_shared_texts_hash_is_its_own() {
        let a: Arc<str> = Arc::from("one text");
        let b: Arc<str> = Arc::from("one text");
        assert_eq!(Sha::of_shared(&a), Sha::of(b"one text"));
        assert_eq!(Sha::of_shared(&b), Sha::of_shared(&a));
        for i in 0..2000 {
            // Freed and made again, likely at the same address.
            let t: Arc<str> = Arc::from(format!("text {i}").as_str());
            assert_eq!(Sha::of_shared(&t), Sha::of(t.as_bytes()), "{i}");
            Sha::remember(&t, Sha::of(t.as_bytes()));
        }
        assert_eq!(Sha::of_shared(&a), Sha::of(b"one text"));
    }
}
