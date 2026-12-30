//! AGENT-53: a stopped import's hidden copies are found by the list music2 keeps, and by nothing a
//! file says of itself.

use std::cell::RefCell;

use super::*;
use crate::testing::fixture;

/// What a test runs as a copy is cleared up.
type During = Option<Box<dyn Fn(&Path)>>;

/// All that a volume says of which file one is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Said {
    pub(crate) number: u64,
    pub(crate) made: u64,
    pub(crate) mark: Option<String>,
}

/// What a test's volume says of a file, given with what its own volume does.
type Says = Option<Box<dyn Fn(&File, Said) -> Said>>;

thread_local! {
    /// Run once a copy is found to be one to take away, before its path is asked again: what another
    /// program does meanwhile.
    pub(crate) static CLEARING: RefCell<During> = const { RefCell::new(None) };
    /// Asked each time music2 asks which file one is: another kind of volume than the one the tests run
    /// on.
    static VOLUME: RefCell<Says> = const { RefCell::new(None) };
    /// The files whose bytes are on the disk by now, by the numbers they have here: those pushed, and
    /// those a killed import had open.
    pub(crate) static PUSHED: RefCell<Vec<u64>> = const { RefCell::new(vec![]) };
    /// The files that got room on the disk by being made longer while they were empty, and those a killed
    /// import had open, by the same numbers.
    pub(crate) static ROOM: RefCell<Vec<u64>> = const { RefCell::new(vec![]) };
    /// Run once a new copy's first byte is pushed, just before music2 asks which file it is.
    pub(crate) static ASKING: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// `file` is empty but for being made longer, if it was.
pub(super) fn made_longer(file: &File) {
    if file.metadata().unwrap().len() > 0 {
        ROOM.with(|r| r.borrow_mut().push(m2_os::fs::file_id_of(file).unwrap().index()));
    }
}

/// `file` is pushed: by now it has the number it keeps here, whatever volume the test runs on.
pub(super) fn pushed(file: &File) {
    PUSHED.with(|p| p.borrow_mut().push(m2_os::fs::file_id_of(file).unwrap().index()));
    ASKING.with(|a| a.borrow().as_ref().map(|asking| asking()));
}

/// What the volume says of `file`, `own` being what the one it is on does. Where the tests run on a
/// volume that has no marks (a container's, a USB stick), they are given one that does.
pub(super) fn said(file: &File, own: Said) -> Said {
    let own = Said { mark: own.mark.or_else(|| Some(stand_in(own.number, own.made))), ..own };
    VOLUME.with(|v| match v.borrow().as_ref() {
        Some(says) => says(file, own),
        None => own,
    })
}

/// `run` on a volume that says `says` of its files.
pub(crate) fn on_one_that_says<T>(says: impl Fn(&File, Said) -> Said + 'static, run: impl FnOnce() -> T) -> T {
    for known in [&PUSHED, &ROOM] {
        known.with(|k| k.borrow_mut().clear());
    }
    VOLUME.with(|v| *v.borrow_mut() = Some(Box::new(says)));
    let r = run();
    VOLUME.with(|v| *v.borrow_mut() = None);
    r
}

/// `run` on a volume that numbers its files by `numbered`.
pub(crate) fn on_volume<T>(numbered: impl Fn(&File, u64) -> u64 + 'static, run: impl FnOnce() -> T) -> T {
    on_one_that_says(move |file, own| Said { number: numbered(file, own.number), ..own }, run)
}

/// As APFS, ext4 and NTFS number a file: once, as it is made.
pub(crate) fn as_made(_: &File, number: u64) -> u64 {
    number
}

/// By where its bytes are, as soon as it has some: an empty file has none yet, and gets a number from
/// the other end until it does.
pub(crate) fn by_its_bytes(file: &File, number: u64) -> u64 {
    if file.metadata().unwrap().len() == 0 { u64::MAX - number } else { number }
}

/// As exFAT and FAT32 on macOS 26 number one that is written to: by where its bytes are on the disk, so
/// one that isn't pushed or closed yet still has a number from the other end.
pub(crate) fn by_its_bytes_on_the_disk(file: &File, number: u64) -> u64 {
    if PUSHED.with(|p| p.borrow().contains(&number)) { by_its_bytes(file, number) } else { u64::MAX - number }
}

/// As FAT32 on macOS 15 numbers one: writing to it and pushing it gives it no number of its own while it
/// is open, only making it longer does.
pub(crate) fn by_its_room(file: &File, number: u64) -> u64 {
    if ROOM.with(|r| r.borrow().contains(&number)) { by_its_bytes(file, number) } else { u64::MAX - number }
}

/// A mark for a file that has none, good enough while no test deletes it and makes another there.
fn stand_in(number: u64, made: u64) -> String {
    format!("no mark, {number}, {made}")
}

/// The mark of the file at `p`, as the tests' volume has it.
pub(crate) fn mark_of(p: &Path) -> String {
    let (number, made) = number_and_time(p);
    m2_os::fs::mark(&File::open(p).unwrap()).unwrap_or_else(|_| stand_in(number, made))
}

/// A number and a nanosecond, asked apart from the code: what anybody can read of the file at `p`.
pub(crate) fn number_and_time(p: &Path) -> (u64, u64) {
    let f = File::open(p).unwrap();
    let made = f.metadata().unwrap().created().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    (m2_os::fs::file_id_of(&f).unwrap().index(), made.try_into().unwrap())
}

/// `song`'s list: each entry's file name, and what it says.
pub(crate) fn listed(song: &Path) -> Vec<(String, serde_json::Value)> {
    let Ok(entries) = std::fs::read_dir(song.join(".music2/imports")) else { return vec![] };
    let all = entries.map(|e| e.unwrap()).map(|e| {
        let text = std::fs::read(e.path()).unwrap();
        (e.file_name().to_string_lossy().into_owned(), serde_json::from_slice(&text).unwrap_or_default())
    });
    all.collect()
}

/// The copy for `asset` that a killed import leaves in `song`: on the list, and held by nobody.
/// (Never one that was held: a program another test starts holds its lock too, until it runs.)
pub(crate) fn dead(song: &Path, asset: &str, bytes: &[u8]) -> PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = format!("c{:032x}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let name = copy_name(asset, &id);
    let path = song.join("assets").join(&name);
    std::fs::create_dir_all(song.join("assets")).unwrap();
    std::fs::write(&path, bytes).unwrap();
    std::mem::forget(list(song, &id, name, &File::open(&path).unwrap()).expect("listed"));
    path
}

/// The entry of the copy at `copy`.
fn entry_of(song: &Path, copy: &Path) -> PathBuf {
    let id = copy.to_string_lossy().rsplit('.').nth(1).unwrap().to_string();
    song.join(format!(".music2/imports/{id}.json"))
}

fn text(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

// A copy on the list is taken away while it is the very file that was listed, by its number, the time it
// was made and its mark, whatever the asset is called. Any other file under its name stays, and so does
// the copy under any other name. A render's sweep takes none of them.
#[test]
fn a_part_with_its_files_number_is_swept_only_while_it_is_that_file() {
    for asset in ["take.wav", "a.f1.wav", ".f2", "one.f3.4", "b.f5-6", "kick.wav.12"] {
        let song = fixture("examples/first-song");
        let song = &song.0;
        // Moved aside, so its number stays taken, and another file put there.
        let own = dead(song, asset, b"ours");
        crate::render::sweep(&song.join("assets"));
        assert_eq!(text(&own), "ours", "{asset}: no render's");
        let aside = song.join("assets/aside");
        std::fs::rename(&own, &aside).unwrap();
        std::fs::write(&own, "theirs").unwrap();
        clear_up(song);
        assert_eq!((text(&own), text(&aside)), ("theirs".into(), "ours".into()), "{asset}");
        assert!(listed(song).is_empty(), "{asset}: that copy isn't there any more");
        // Its number and mark, made some other time; its time and mark, and another number; its number and
        // time, and another mark.
        for other in ["file", "made", "mark"] {
            let own = dead(song, asset, b"ours");
            let at = entry_of(song, &own);
            let mut entry: serde_json::Value = serde_json::from_str(&text(&at)).unwrap();
            entry[other] = match entry[other].as_u64() {
                Some(n) => (n + 1).into(),
                None => format!("{}0", entry[other].as_str().unwrap()).into(),
            };
            std::fs::write(&at, entry.to_string()).unwrap();
            clear_up(song);
            assert_eq!(text(&own), "ours", "{asset}: another {other}");
            assert!(!at.exists(), "{asset}: another {other}");
        }
        // Gone.
        let own = dead(song, asset, b"ours");
        std::fs::remove_file(&own).unwrap();
        clear_up(song);
        assert!(listed(song).is_empty(), "{asset}: gone");
        // Itself.
        let own = dead(song, asset, b"ours");
        clear_up(song);
        assert!(!own.exists() && listed(song).is_empty(), "{asset}");
    }
}

// Another file put where a copy was, once it was looked at, stays.
#[test]
fn a_file_put_where_a_copy_was_while_it_is_cleared_up_stays() {
    let song = fixture("examples/first-song");
    let copy = dead(&song.0, "take.wav", b"ours");
    CLEARING.with(|c| {
        *c.borrow_mut() = Some(Box::new(|p: &Path| {
            std::fs::rename(p, p.with_file_name("aside")).unwrap();
            std::fs::write(p, "theirs").unwrap();
        }))
    });
    clear_up(&song.0);
    CLEARING.with(|c| *c.borrow_mut() = None);
    assert_eq!(text(&copy.with_file_name("aside")), "ours", "it was looked at");
    assert_eq!(text(&copy), "theirs");
}

// A copy that an import holds stays, and so does its entry, for when that import is stopped.
#[test]
fn a_copy_that_is_held_stays_on_the_list() {
    let song = fixture("examples/first-song");
    let copy = dead(&song.0, "take.wav", b"ours");
    let held = File::open(&copy).unwrap();
    assert!(m2_os::fs::try_lock(&held).unwrap());
    clear_up(&song.0);
    assert_eq!(text(&copy), "ours");
    assert!(entry_of(&song.0, &copy).exists());
}

// An entry that can't be read, one that says another id's copy and one that leads out of `assets/`
// take nothing away, nor are they taken away: one of them may be just being written.
#[test]
fn an_entry_that_is_no_copys_takes_nothing_away() {
    let song = fixture("examples/first-song");
    let whole = |copy: &Path, name: &str| {
        let (file, made) = number_and_time(copy);
        serde_json::json!({"copy": name, "file": file, "made": made, "mark": mark_of(copy)}).to_string()
    };
    let without = move |copy: &Path, name: &str, what: &str| {
        let mut entry: serde_json::Value = serde_json::from_str(&whole(copy, name)).unwrap();
        entry.as_object_mut().unwrap().remove(what).expect("it was there");
        entry.to_string()
    };
    let out = song.0.join("tracks/kick.ts");
    let was = text(&out);
    type Say = Box<dyn Fn(&Path, &str) -> String>;
    let says: [(&str, Say); 10] = [
        ("nothing", Box::new(|_, _| String::new())),
        ("half", Box::new(move |c, n| whole(c, n)[..40].to_string())),
        ("no time", Box::new(move |c, n| without(c, n, "made"))),
        ("no number", Box::new(move |c, n| without(c, n, "file"))),
        ("no mark", Box::new(move |c, n| without(c, n, "mark"))),
        ("another id", Box::new(move |c, n| whole(c, &n.replace(".part", "0.part")))),
        ("no copy's name", Box::new(move |c, _| whole(c, "take.wav"))),
        (
            "out of the folder",
            Box::new({
                let out = out.clone();
                move |_, _| whole(&out, "../tracks/kick.ts")
            }),
        ),
        ("out of it, hidden", Box::new(move |c, n| whole(c, &format!("./../assets/{n}")))),
        ("out of it, a Windows way", Box::new(move |c, n| whole(c, &format!(".\\..\\assets\\{n}")))),
    ];
    for (what, say) in says {
        let copy = dead(&song.0, "take.wav", b"ours");
        let at = entry_of(&song.0, &copy);
        let said = say(&copy, copy.file_name().unwrap().to_str().unwrap());
        std::fs::write(&at, &said).unwrap();
        clear_up(&song.0);
        assert_eq!(text(&copy), "ours", "{what}");
        assert_eq!(text(&at), said, "{what}");
    }
    assert_eq!(text(&out), was);
}

// A folder, a link and a named pipe where a copy was are somebody else's: they stay, nothing waits
// for them, and what a link leads to stays too, even the copy itself.
#[cfg(unix)]
#[test]
fn what_is_no_file_where_a_copy_was_stays() {
    let song = fixture("examples/first-song");
    let aside = song.0.join("assets/aside");
    for what in ["a folder", "a link to the copy", "a pipe"] {
        let copy = dead(&song.0, "take.wav", b"ours");
        std::fs::rename(&copy, &aside).unwrap();
        match what {
            "a folder" => std::fs::create_dir(&copy).unwrap(),
            "a pipe" => assert!(std::process::Command::new("mkfifo").arg(&copy).status().unwrap().success()),
            _ => std::os::unix::fs::symlink(&aside, &copy).unwrap(),
        }
        clear_up(&song.0);
        assert!(copy.symlink_metadata().is_ok_and(|m| !m.is_file()), "{what}");
        assert_eq!(text(&aside), "ours", "{what}");
        assert!(listed(&song.0).is_empty(), "{what}");
    }
}

// In a copy of the whole song, `.music2/` and hidden files too, the files are others: they stay.
#[test]
fn a_song_that_was_copied_keeps_its_files() {
    let song = fixture("examples/first-song");
    let copy = dead(&song.0, "take.wav", b"ours");
    let (other, name) = (fixture("examples/first-song"), copy.file_name().unwrap());
    let there = other.0.join("assets").join(name);
    for folder in ["assets", ".music2/imports"] {
        std::fs::create_dir_all(other.0.join(folder)).unwrap();
        for e in std::fs::read_dir(song.0.join(folder)).unwrap().flatten() {
            std::fs::copy(e.path(), other.0.join(folder).join(e.file_name())).unwrap();
        }
    }
    clear_up(&other.0);
    assert_eq!(text(&there), "ours");
    assert_eq!(text(&copy), "ours");
    clear_up(&song.0);
    assert!(!copy.exists());
}
