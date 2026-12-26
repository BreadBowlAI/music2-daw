//! `m2 export <song> --web <folder>` (WEB-1 to WEB-6): the song's web bundle, read as `m2
//! controls` reads it and refused in words before anything is written. With `--watch` (WEB-50) it
//! exports again after each change to the song, until stopped: a change is one the app takes in
//! from outside (WRITE-19's settle rule, `m2_session::watch`), looked for every 100 ms; each bundle
//! is written into a new folder beside `<folder>`, which then takes its place, so a page never
//! reads half of one. One that doesn't export says `m2`'s words and keeps the last that did; a
//! folder that has come to hold anything but a bundle is left as it is, and said. Of each pack
//! recording it keeps what the song's notes reach, but for what `--whole` keeps whole (WEB-55).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use m2_editor::web::{self, Credit, PackCredit, Whole, Written};
use m2_session::Session;
use m2_session::watch::{self, Listing, Poll, Settle};
use m2_song::Sha;

/// How often `--watch` looks at the song's folder (WEB-50).
const LOOK: Duration = Duration::from_millis(100);

/// The song in `dir` exported into `to`, a new or empty folder outside it, and said; its recordings
/// kept whole as `whole` says.
pub fn once(dir: &Path, to: &Path, whole: &Whole) -> Result<()> {
    let s = crate::reader(dir)?;
    tracks(&s, whole)?;
    let plan = web::plan(&s, whole)?;
    let (credits, cut, packs) = (plan.credits.clone(), plan.said.clone(), plan.packs.clone());
    let w = plan.write(dir, to)?;
    said(&s, to, &credits, &packs, &cut, &w);
    Ok(())
}

/// Each track `--whole` names is one of the song's (a module's key), else the word is untaken
/// (AGENT-41), before anything is written.
fn tracks(s: &Session, whole: &Whole) -> Result<()> {
    let ir = &s.accepted().compiled.ir;
    let keys: Vec<&str> = ir.modules.iter().filter(|m| m.track).map(|m| m.key.as_str()).collect();
    match whole.tracks.iter().find(|t| !ir.modules.iter().any(|m| m.key == **t)) {
        Some(t) => Err(crate::words::untaken(web::no_track(t, &keys))),
        None => Ok(()),
    }
}

/// What an export says: each sample's licence (WEB-6), each pack whose licence asks the page to
/// credit it (WEB-59), what it kept of the recordings (WEB-55), then the folder, its files and
/// size, and the manifest's hash for a page's `integrity`.
fn said(s: &Session, to: &Path, credits: &[Credit], packs: &[PackCredit], cut: &[String], w: &Written) {
    if !credits.is_empty() {
        let n = credits.len();
        eprintln!(
            "warning: {} {} into the bundle, and anyone who opens the page can download {}. Their licences:",
            crate::count(n, "sample"),
            if n == 1 { "goes" } else { "go" },
            if n == 1 { "it" } else { "them" }
        );
        for c in credits {
            eprintln!("  {}: {}", c.path, c.words());
        }
    }
    let asking: Vec<&PackCredit> = packs.iter().filter(|p| p.asks()).collect();
    if let [one] = asking[..] {
        eprintln!(
            "warning: 1 pack asks to be credited where the page plays this song (its licence is CC BY). Name it near the player, with \
             its authors and licence:"
        );
        eprintln!("  {}", one.words());
        eprintln!("  A page reads this line as song.credits.");
    } else if !asking.is_empty() {
        eprintln!(
            "warning: {} packs ask to be credited where the page plays this song (their licences are CC BY). Name each near the \
             player, with its authors and licence:",
            asking.len()
        );
        for p in asking {
            eprintln!("  {}", p.words());
        }
        eprintln!("  A page reads these lines as song.credits.");
    }
    for line in cut {
        println!("{line}");
    }
    println!(
        "exported {} to {}: {}, {}",
        s.accepted().project.manifest.project.name,
        to.display(),
        crate::count(w.files, "file"),
        web::size(w.bytes)
    );
    println!("integrity {}", w.integrity);
}

/// WEB-50: `m2 export <song> --web <folder> --watch`. `to` must be new, empty or a web bundle,
/// outside the song: refused before anything is written otherwise. Runs until it is stopped, or
/// nobody reads what it says.
pub fn watch(dir: &Path, to: &Path, whole: &Whole) -> Result<()> {
    web::replaceable(dir, to)?;
    let (next, old) = (beside(to, "m2-export"), beside(to, "m2-old"));
    println!("watching {}: each change to the song exports it again into {} (Ctrl-C stops)", dir.display(), to.display());
    let git = watch::git_dir(dir);
    let mut hash = |p: &Path| std::fs::read(dir.join(p)).ok().map(|b| Sha::of(&b));
    loop {
        // Looked at before the export reads the song: a change while it exports is one more.
        let (listing, read) = (look(dir), wall());
        // Looked at again before each export: a file put in the folder meanwhile is never replaced.
        if let Err(e) = web::replaceable(dir, to) {
            eprintln!("error: {e:#}");
            eprintln!(
                "{} now holds files that aren't the bundle's, so --watch leaves it as it is. Take them out, or stop it and export to a new folder.",
                to.display()
            );
        } else if let Err(e) = into(dir, to, &next, &old, whole) {
            eprintln!("error: {e:#}");
            if to.join(web::MANIFEST).is_file() {
                eprintln!(
                    "The song didn't export, so {} keeps the last bundle that did. Fix the song and save it: it exports again.",
                    to.display()
                );
            } else {
                eprintln!("The song didn't export, so {} has no bundle yet. Fix the song and save it: it exports then.", to.display());
            }
        }
        // Nobody hears of the next one (AGENT-13).
        if crate::pipe::gone() {
            return Ok(());
        }
        let mut settle = Settle::new(&listing, read);
        loop {
            std::thread::sleep(LOOK);
            if let Poll::Ready(_) = settle.poll(Instant::now(), wall(), &look(dir), watch::git(git.as_deref()), &mut hash) {
                break;
            }
        }
    }
}

/// One export of `--watch`: into `next`, which then takes `to`'s place (by way of `old`), said.
/// `next` and `old` left by a run that was stopped half way are its own: taken away first.
fn into(dir: &Path, to: &Path, next: &Path, old: &Path, whole: &Whole) -> Result<()> {
    for d in [next, old] {
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
    }
    let s = crate::reader(dir)?;
    tracks(&s, whole)?;
    let plan = web::plan(&s, whole)?;
    let (credits, cut, packs) = (plan.credits.clone(), plan.said.clone(), plan.packs.clone());
    let w = plan.write(dir, next)?;
    if to.exists() {
        std::fs::rename(to, old)?;
    }
    std::fs::rename(next, to)?;
    if old.exists() {
        std::fs::remove_dir_all(old)?;
    }
    said(&s, to, &credits, &packs, &cut, &w);
    Ok(())
}

/// The folder beside `to` that `--watch` writes or moves a bundle through: `.<name>.<tag>`.
fn beside(to: &Path, tag: &str) -> PathBuf {
    let name = to.file_name().map_or_else(|| "bundle".into(), |n| n.to_string_lossy().into_owned());
    to.with_file_name(format!(".{name}.{tag}"))
}

/// The song's folder as the settle rule looks at it: every revision input, and every asset by its
/// stamp (one a lane plays may be rewritten in place).
fn look(dir: &Path) -> Listing {
    let all = watch::listing_stamped(dir, &BTreeSet::new());
    let assets: BTreeSet<String> = all.entries.keys().filter(|p| p.starts_with("assets/")).cloned().collect();
    if assets.is_empty() { all } else { watch::listing_stamped(dir, &assets) }
}

/// The wall clock, in nanoseconds: what the settle rule reads a file's time against.
fn wall() -> i128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i128)
}
