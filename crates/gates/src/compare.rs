//! G14 (the fair comparison's step 4; AGENT-50, AGENT-52): what V's measurement costs, so that we
//! can decide whether to make it as soon as a change lands, before the musician presses V.
//!
//! In short:
//! - **The change** is an agent's plainest: one channel 3 dB louder in `song.ts`. V then flips
//!   between the song before it and after it.
//! - **`compare`** ([`compare`]): the server's own measurement (`matching`), on a thread and at a
//!   priority like V's, of 3 songs with nothing beside it: the 8 bars V takes when nothing loops,
//!   3 times, and the longest stretch V takes. How long, how much processor time, how much more
//!   memory. The first counts too: it builds kernels the later ones find built.
//! - **`realtime --beside compare`** ([`start`]): the same measurement back to back beside G12's
//!   live run, which plays once alone and once with it, so the late blocks are its own.
//! - Judged everywhere: each measurement ends with a match. The times are recorded: the decision and
//!   its numbers are in `docs/designs/compare/design.md`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use m2_editor::listen::Range;
use m2_editor::render::Threads;
use m2_runtime::PackageSet;
use m2_server::graph::matching::{self, Matching};
use m2_server::graph::overlay::Overlays;
use m2_session::Revision;
use m2_session::reference::Reference;
use m2_song::{Project, Snapshot};

use crate::Lab;
use crate::gates::Opts;
use crate::realtime::beside::{Did, Ran, Runs};
use crate::report::Outcome;

/// The bar V is pressed in, in a song that has 8 bars from it: past the start, so each side is
/// rendered with its 2 bars of preroll (RENDER-4).
const BAR: u64 = 33;
/// How many times the 8 bars are measured.
const TIMES: usize = 3;
/// A longer stretch is measured when the 8 bars say it takes no longer than this, in seconds; else
/// what it would take is worked out from them.
const PATIENCE: f64 = 120.0;

/// The two sides V flips between.
pub type Sides = [Arc<Revision>; 2];

/// The song in `dir` before and after one of its channels got 3 dB louder. The folder is only read,
/// once: the second side is the files as they were read with `song.ts` changed in memory, so a
/// musician's own song can be given, open in the app or not.
pub fn change(dir: &Path) -> Result<Sides> {
    let mut packages = crate::load_std()?;
    let before = Snapshot::read(dir).with_context(|| format!("reading {}", dir.display()))?;
    let mut after = before.clone();
    let song = after.files.get_mut(Path::new("song.ts")).with_context(|| format!("{} has no song.ts", dir.display()))?;
    *song = louder(song).with_context(|| format!("{} has no channel at a level to change", dir.join("song.ts").display()))?.into();
    Ok([built(before, &mut packages)?, built(after, &mut packages).context("with a channel 3 dB louder")?])
}

/// The revision that `files` make, built with `packages`; an error when their code doesn't build.
fn built(files: Snapshot, packages: &mut PackageSet) -> Result<Arc<Revision>> {
    let project = Project::from_snapshot(&files).map_err(|d| anyhow!("{} doesn't open: {d:?}", files.dir.display()))?;
    let compiled = m2_session::compile(&project, packages).map_err(|d| anyhow!("{} doesn't build: {d:?}", files.dir.display()))?;
    Ok(Arc::new(Revision { number: 1, code_rev: 1, data_rev: 1, snapshot: files, project, compiled }))
}

/// `song`'s last channel with a level below 0, 3 dB up.
fn louder(song: &str) -> Option<String> {
    let at = song.rfind(".out, db: db(-")? + ".out, db: db(".len();
    let end = at + song[at..].find(')')?;
    let db: f64 = song[at..end].parse().ok()?;
    Some(format!("{}{}{}", &song[..at], db + 3.0, &song[end..]))
}

/// The bars V measures when nothing loops: 8 from bar 33, or from the start of a shorter song.
pub fn bars(sides: &Sides) -> Range {
    let data = &sides[1].compiled.data;
    let count = data.arrangement.bar_at((data.end() - 1e-9).max(0.0)).0 + 1;
    matching::range(&sides[1], None, if count >= BAR + matching::BARS - 1 { BAR } else { 1 })
}

/// The longest stretch V measures: the whole song, or as much from its start as V's limit lets it.
fn longest(sides: &Sides) -> Range {
    let data = &sides[1].compiled.data;
    let limit = sides.iter().map(|r| r.compiled.data.tempo().beat_at(matching::LONGEST)).fold(data.end(), f64::min);
    matching::range(&sides[1], Some((0.0, limit)), 1)
}

/// One measurement as V makes it, and what it cost.
#[derive(Clone, Debug)]
pub struct Cost {
    pub seconds: f64,
    /// Processor time, of every thread it used, in seconds.
    pub cpu: f64,
    /// How much more memory the process held than before it, at the most, in bytes; None when the
    /// OS doesn't say.
    pub grew: Option<u64>,
    pub found: Matching,
}

/// Measure `sides` over `range` as V does, alone: on a thread of its own, at background priority. Its
/// answer comes over a channel, as V's does. On a Mac a thread that waits for another to end lends it
/// its own priority, so a measurement joined while it works would run on the fast cores and say too
/// short a time.
pub fn measure(sides: &Sides, packages: &PackageSet, range: Range) -> Result<Cost> {
    let held = || m2_os::process::memory().map(|m| m.footprint);
    let (before, most, done) = (held(), AtomicU64::new(0), AtomicBool::new(false));
    let (cpu, t) = (m2_os::process::cpu_time(), Instant::now());
    let (found, seconds) = std::thread::scope(|s| {
        let watch = s.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                most.fetch_max(held().unwrap_or(0), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        let (tell, told) = mpsc::channel();
        let work = s.spawn(move || {
            let _ = tell.send(as_v(sides, packages, range, &AtomicBool::new(false)));
        });
        let (found, seconds) = (told.recv(), t.elapsed().as_secs_f64());
        let _ = work.join();
        done.store(true, Ordering::Relaxed);
        let _ = watch.join();
        (found, seconds)
    });
    let Ok(Some(found)) = found else { bail!("the measurement stopped") };
    Ok(Cost {
        seconds,
        cpu: (m2_os::process::cpu_time() - cpu).as_secs_f64(),
        grew: before.map(|b| most.load(Ordering::Relaxed).saturating_sub(b)),
        found,
    })
}

/// V's own measurement, on the calling thread, which it makes background work as V's thread is.
fn as_v(sides: &Sides, packages: &PackageSet, range: Range, stop: &AtomicBool) -> Option<Matching> {
    let _ = m2_os::thread::background();
    matching::matching(sides.clone(), packages, range, &Overlays::default(), Threads::Beside, stop)
}

/// Why `found` isn't a match, in words; None when it is one.
fn unmatched(found: &Matching) -> Option<String> {
    match found {
        Matching::Measured(c) if c.matched.is_some() => None,
        Matching::Measured(c) => Some(c.why.clone().unwrap_or_default()),
        Matching::Not(why) => Some(why.clone()),
        Matching::Measuring => Some("still measuring".into()),
    }
}

/// Measurements at work beside a live run, one after another. Letting go of it ends them too, as a
/// run that fails does.
pub struct Compares {
    stop: Arc<AtomicBool>,
    /// None once it was waited for.
    thread: Option<JoinHandle<Runs>>,
}

/// Measure `sides` over `range` again and again until [`Compares::stop`], or until one isn't a match.
pub fn start(sides: Sides, packages: Arc<PackageSet>, range: Range) -> Result<Compares> {
    begin(move |stop| as_v(&sides, &packages, range, stop))
}

/// [`work`] on a thread of its own.
fn begin(measure: impl FnMut(&AtomicBool) -> Option<Matching> + Send + 'static) -> Result<Compares> {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let thread = std::thread::Builder::new().name("m2-match".into()).spawn(move || work(measure, &stopped))?;
    Ok(Compares { stop, thread: Some(thread) })
}

/// One measurement after another, until `stop` is set or one isn't a match: what each found, and how
/// long the one at work at the stop had run. What V says no to it says no to every time, at once, so
/// going on would only fill the memory, and nothing would be at work beside the run.
fn work(mut measure: impl FnMut(&AtomicBool) -> Option<Matching>, stop: &AtomicBool) -> Runs {
    let mut ran = vec![];
    loop {
        let t = Instant::now();
        let found = if stop.load(Ordering::Relaxed) { None } else { measure(stop) };
        let Some(found) = found else { return (ran, Some(t.elapsed().as_secs_f64())) };
        let (why, seconds) = (unmatched(&found), t.elapsed().as_secs_f64());
        let ok = why.is_none();
        ran.push(Ran { ok, seconds, said: why.unwrap_or_default(), background: None, host: None });
        if !ok {
            return (ran, None);
        }
    }
}

impl Compares {
    /// Stop: the one at work is ended; whether one was at work to the end and every one before it
    /// ended with a match, and what they did in words. That none landed is an answer too: on slow
    /// cores V's bars can take longer than the run.
    pub fn stop(mut self) -> (bool, String) {
        let (ran, cut) = self.end();
        (cut.is_some() && ran.iter().all(|r| r.ok), Did::said(&ran, cut))
    }

    /// Set the stop and wait for the thread's end; what it did, the first time.
    fn end(&mut self) -> Runs {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().and_then(|t| t.join().ok()).unwrap_or_default()
    }
}

impl Drop for Compares {
    fn drop(&mut self) {
        self.end();
    }
}

/// The songs measured: the example, and the reference projects; with `--quick`, the example and
/// `--reference`'s small one.
fn songs(lab: &Lab, o: &Opts) -> Result<Vec<(String, std::path::PathBuf)>> {
    let mut all = vec![("first-song".to_string(), lab.copy(&crate::fixture("examples/first-song"), "first-song")?)];
    let references = if o.reference.tracks < Reference::P16.tracks { vec![o.reference] } else { vec![Reference::P16, Reference::P50] };
    for r in references {
        all.push((r.name(), lab.reference(&r)?));
    }
    Ok(all)
}

/// G14's own part: each song's 8 bars, then the longest stretch V takes, measured with nothing beside.
pub fn compare(lab: &mut Lab, o: &Opts) -> Result<Outcome> {
    let mut out = Outcome::new("G14", "AGENT-50, AGENT-52", "V's measurement alone, at background priority");
    let cores = m2_os::process::cores();
    out.info("cores", format!("{} fast, {} slow: it renders on {}", cores.fast, cores.slow, Threads::Beside.count(&cores)));
    for (name, dir) in songs(lab, o)? {
        let sides = change(&dir)?;
        let range = bars(&sides);
        let mut costs = vec![];
        for _ in 0..TIMES {
            costs.push(measure(&sides, &lab.packages, range)?);
        }
        let label = format!("{name}, bars {}-{}", range.bars.0, range.bars.1);
        tell(&mut out, &label, &sides, range, &costs);
        let long = longest(&sides);
        let label = format!("{name}, {} from the start", minutes(heard(&sides, long)));
        let expected = costs[TIMES - 1].seconds * rendered(&sides, long) / rendered(&sides, range);
        if expected <= PATIENCE {
            let cost = measure(&sides, &lab.packages, long)?;
            tell(&mut out, &label, &sides, long, &[cost]);
        } else {
            out.info(label, format!("not measured: by the 8 bars it would take about {expected:.0} s"));
        }
    }
    Ok(out)
}

/// The seconds of `range` that are heard, and that are rendered for it (its preroll too), of both
/// sides together for the second.
fn heard(sides: &Sides, range: Range) -> f64 {
    let span = range.span(&sides[1]);
    span.to - span.from
}

fn rendered(sides: &Sides, range: Range) -> f64 {
    sides.iter().map(|r| range.span(r)).map(|s| s.to - s.start).sum()
}

fn minutes(seconds: f64) -> String {
    format!("{}:{:02}", seconds as u64 / 60, seconds as u64 % 60)
}

/// One stretch's measurements: whether each is a match (judged), and what they cost.
fn tell(out: &mut Outcome, label: &str, sides: &Sides, range: Range, costs: &[Cost]) {
    let missed: Vec<String> = costs.iter().filter_map(|c| unmatched(&c.found)).collect();
    let detail = match (missed.first(), &costs[0].found) {
        (Some(why), _) => format!("{} of {} aren't: {why}", missed.len(), costs.len()),
        (None, found) => {
            let [a, b] = found.gains();
            format!("{} of {}, Before {a:+.2} dB, After {b:+.2} dB", costs.len(), costs.len())
        }
    };
    out.check(format!("{label}: matched"), missed.is_empty(), detail);
    let each = |f: &dyn Fn(&Cost) -> String| costs.iter().map(f).collect::<Vec<_>>().join(", ");
    out.info(
        format!("{label}: cost"),
        format!(
            "{} s for {:.1} s of music, {:.1} s of it rendered; processor time {} s; {} MB more memory at the most",
            each(&|c| format!("{:.2}", c.seconds)),
            heard(sides, range),
            rendered(sides, range),
            each(&|c| format!("{:.2}", c.cpu)),
            each(&|c| c.grew.map_or_else(|| "?".into(), |b| format!("{:.0}", b as f64 / 1e6))),
        ),
    );
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicUsize;
    use std::time::SystemTime;

    use super::*;

    struct Temp(PathBuf);

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn lab(tag: &str) -> (Temp, Lab) {
        let dir = Temp(std::env::temp_dir().join(format!("m2-gates-g14-{tag}-{}", std::process::id())));
        let lab = Lab::new(&dir.0).unwrap();
        (dir, lab)
    }

    // G14: the change is one channel, 3 dB up, whatever level it had.
    #[test]
    fn one_channel_gets_louder() {
        let song = "a: { in: a.out, db: db(-6), pan: 0.3 },\nb: { in: b.out, db: db(-5), pan: 0 },\nc: duck(c.out, { depth: db(-9) })";
        assert_eq!(louder(song).unwrap(), song.replace("db(-5)", "db(-2)"));
        assert_eq!(louder("b: { in: b.out, db: db(-1.5) }").unwrap(), "b: { in: b.out, db: db(1.5) }");
        assert_eq!(louder("b: b.out"), None);
    }

    // G14: what it times is V's own measurement of a real pair: the two sides differ (what is left
    // once they are matched is the keys, 3 dB up), and the song's folder is as it was. Its cost is a
    // cost: time, processor time of the threads that rendered, and memory.
    #[test]
    fn it_measures_a_real_pair_and_leaves_the_song_as_it_was() {
        let (_dir, lab) = lab("pair");
        let song = lab.copy(&crate::fixture("examples/first-song"), "song").unwrap();
        let was = std::fs::read_to_string(song.join("song.ts")).unwrap();
        let sides = change(&song).unwrap();
        assert_eq!(std::fs::read_to_string(song.join("song.ts")).unwrap(), was);
        let range = bars(&sides);
        assert_eq!(range.bars, (1, 8), "a short song from its start");
        let cost = measure(&sides, &lab.packages, range).unwrap();
        let Matching::Measured(found) = &cost.found else { panic!("{:?}", cost.found) };
        assert!(found.matched.is_some() && found.left_over.is_some_and(|db| db > -40.0), "{found:?}");
        assert!(cost.seconds > 0.0 && cost.cpu > 0.0 && cost.grew.is_some_and(|b| b > 0), "{cost:?}");
    }

    /// Every file and folder of the song in `dir`: its bytes, and when it was last written.
    fn kept(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
        let mut all = BTreeMap::new();
        let mut left = vec![dir.to_path_buf()];
        while let Some(p) = left.pop() {
            let m = std::fs::metadata(&p).unwrap();
            if m.is_dir() {
                left.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
            }
            let bytes = if m.is_dir() { vec![] } else { std::fs::read(&p).unwrap() };
            all.insert(p, (bytes, m.modified().unwrap()));
        }
        all
    }

    /// The song in `dir` as last written a long time ago, so that a write shows, one that is put
    /// back too.
    fn aged(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
        let then = SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
        for p in kept(dir).keys() {
            std::fs::File::open(p).unwrap().set_modified(then).unwrap();
        }
        kept(dir)
    }

    /// A song nothing can write to, until this goes.
    struct Sealed(Vec<(PathBuf, std::fs::Permissions)>);

    impl Sealed {
        fn new(dir: &Path) -> Sealed {
            let was: Vec<_> =
                kept(dir).into_keys().map(|p| (std::fs::metadata(&p).unwrap().permissions(), p)).map(|(m, p)| (p, m)).collect();
            for (p, mode) in was.iter().rev() {
                let mut mode = mode.clone();
                mode.set_readonly(true);
                std::fs::set_permissions(p, mode).unwrap();
            }
            Sealed(was)
        }
    }

    impl Drop for Sealed {
        fn drop(&mut self) {
            for (p, mode) in &self.0 {
                let _ = std::fs::set_permissions(p, mode.clone());
            }
        }
    }

    // G14 (#256): the song given is a musician's own (`--song`), so it is only read. Nothing in its
    // folder is written, not for a moment, and nothing is added: closed, opened before, open in the
    // app now, or where nothing can be written. The second side is made all the same.
    #[test]
    fn the_song_given_is_only_read() {
        let (_dir, lab) = lab("given");
        let mut wrong = vec![];
        for case in ["closed", "opened before", "open in the app", "read-only"] {
            let song = lab.copy(&crate::fixture("examples/first-song"), "mine").unwrap();
            let app = matches!(case, "opened before" | "open in the app").then(|| lab.session(&song).unwrap());
            let _app = app.filter(|_| case == "open in the app");
            let was = aged(&song);
            let sealed = (case == "read-only").then(|| Sealed::new(&song));
            let sides = change(&song);
            drop(sealed);
            let now = kept(&song);
            let written = now.iter().filter(|(p, k)| was.get(*p) != Some(k)).map(|(p, _)| p.strip_prefix(&song).unwrap());
            let gone = was.keys().filter(|p| !now.contains_key(*p)).map(|p| p.strip_prefix(&song).unwrap());
            let changed: Vec<_> = written.chain(gone).collect();
            if !changed.is_empty() {
                wrong.push(format!("{case}: the song was written to: {changed:?}"));
            }
            match sides {
                Err(e) => wrong.push(format!("{case}: {e:#}")),
                Ok([a, b]) if a.content() == b.content() => wrong.push(format!("{case}: the sides are one song")),
                Ok(_) => {}
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    // G14 (#256): a second side that can't be made is said, and the song is as it was: one with no
    // channel to turn up, one that doesn't build once it is louder, and one that never built.
    #[test]
    fn a_side_that_cant_be_made_is_said_and_the_song_is_as_it_was() {
        let (_dir, lab) = lab("refused");
        let guard = "import { db as level } from \"@m2/core\";\n\
                     const db = (x: number) => { if (x > -4) throw new Error(\"too loud\"); return level(x); };\n";
        type Edit<'a> = &'a dyn Fn(&str) -> String;
        let cases: [(&str, Edit, &[&str]); 3] = [
            ("no channel at a level", &|s| s.replace(", db: db(-", ", db: 0 * db(-"), &["no channel at a level"]),
            ("doesn't build louder", &|s| format!("{guard}{}", s.replace("song, db }", "song }")), &["3 dB louder", "too loud"]),
            ("never built", &|s| s.replace("master(", "nobody("), &["nobody"]),
        ];
        let mut wrong = vec![];
        for (case, edit, why) in cases {
            let song = lab.copy(&crate::fixture("examples/first-song"), "mine").unwrap();
            let file = song.join("song.ts");
            let (text, now) = (std::fs::read_to_string(&file).unwrap(), edit(&std::fs::read_to_string(&file).unwrap()));
            assert_ne!(text, now, "{case}");
            std::fs::write(&file, now).unwrap();
            let was = aged(&song);
            let said = change(&song).err().map(|e| format!("{e:#}"));
            if kept(&song) != was {
                wrong.push(format!("{case}: the song was written to"));
            }
            if said.as_ref().is_none_or(|s| !why.iter().all(|w| s.contains(w))) {
                wrong.push(format!("{case}: said {said:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    // G14: Before is the song as it is on disk, After the same with one channel 3 dB up, so the keys
    // heard alone are matched by just that, and the hats, which nothing touched, by nothing.
    #[test]
    fn the_two_sides_are_the_song_and_one_channel_3_db_louder() {
        let (_dir, lab) = lab("sides");
        let song = lab.copy(&crate::fixture("examples/first-song"), "mine").unwrap();
        let sides = change(&song).unwrap();
        let text = std::fs::read_to_string(song.join("song.ts")).unwrap();
        let said = |r: &Revision| r.snapshot.files[Path::new("song.ts")].to_string();
        assert_eq!(said(&sides[0]), text);
        assert_eq!(said(&sides[1]), text.replace("keys.out, db: db(-5)", "keys.out, db: db(-2)"));
        assert_ne!(said(&sides[0]), said(&sides[1]));
        for (key, gain) in [("keys", -3.0), ("hats", 0.0)] {
            let solo = Overlays { solo: [key.to_string()].into(), ..Overlays::default() };
            let found =
                matching::matching(sides.clone(), &lab.packages, bars(&sides), &solo, Threads::Beside, &AtomicBool::new(false)).unwrap();
            let Matching::Measured(c) = &found else { panic!("{key}: {found:?}") };
            assert!(c.matched.is_some(), "{key}: {c:?}");
            assert_eq!(found.gains(), [0.0, gain], "{key} alone: {c:?}");
        }
    }

    // G14: a long song is measured from bar 33, with its preroll, and never past V's limit.
    #[test]
    fn a_long_song_is_measured_past_its_start_and_within_vs_limit() {
        let (_dir, lab) = lab("long");
        let dir = lab.reference(&Reference { tracks: 3, ..Reference::P16 }).unwrap();
        let sides = change(&dir).unwrap();
        let (eight, long) = (bars(&sides), longest(&sides));
        assert_eq!(eight.bars, (33, 40));
        assert!(rendered(&sides, eight) > 2.0 * heard(&sides, eight), "its preroll is counted");
        let heard = heard(&sides, long);
        assert!(heard <= matching::LONGEST && heard > matching::LONGEST - 0.01, "{heard}");
    }

    // G14 live: they run one after another until they are stopped, and stopping ends the one at
    // work: it isn't counted as a failure, and what landed before it is.
    #[test]
    fn measurements_run_until_they_are_stopped() {
        let (_dir, lab) = lab("beside");
        let song = lab.copy(&crate::fixture("examples/first-song"), "song").unwrap();
        let sides = change(&song).unwrap();
        let one = measure(&sides, &lab.packages, bars(&sides)).unwrap().seconds;
        let compares = start(sides.clone(), lab.packages.clone(), bars(&sides)).unwrap();
        std::thread::sleep(Duration::from_secs_f64(one * 4.0 + 0.5));
        let t = Instant::now();
        let (ok, said) = compares.stop();
        assert!(ok && !said.starts_with('0') && !said.contains("failed") && said.contains("still at work"), "{said}");
        assert!(t.elapsed() < Duration::from_secs(5), "it stopped after {:?}", t.elapsed());
        // One still at work when the run ends was beside it all the same.
        let (ok, said) = start(sides.clone(), lab.packages.clone(), bars(&sides)).unwrap().stop();
        assert!(ok && said.starts_with("0 landed; one was still at work"), "{said}");
        // A pair that can't be matched isn't what V would have had at work.
        let silent = Range { bars: (400, 407), ..bars(&sides) };
        let compares = start(sides, lab.packages.clone(), silent).unwrap();
        std::thread::sleep(Duration::from_secs_f64(one * 4.0 + 0.5));
        assert!(!compares.stop().0);
    }

    /// How long a test waits for what should come at once, on a machine with much else to do.
    const SOON: Duration = Duration::from_secs(60);
    /// More measurements than any test here needs: one that makes this many has run away, and ends
    /// there instead of filling the memory.
    const MANY: usize = 100;

    /// `measure`, counted, and a channel that closes when the worker that has it ends.
    fn counted(
        mut measure: impl FnMut(&AtomicBool) -> Option<Matching> + Send + 'static,
    ) -> (impl FnMut(&AtomicBool) -> Option<Matching> + Send + 'static, Arc<AtomicUsize>, mpsc::Receiver<()>) {
        let (count, (ends, ended)) = (Arc::new(AtomicUsize::new(0)), mpsc::channel());
        let made = count.clone();
        let counted = move |stop: &AtomicBool| {
            let _ends = &ends;
            assert!(made.fetch_add(1, Ordering::Relaxed) < MANY, "it measures for ever");
            measure(stop)
        };
        (counted, count, ended)
    }

    /// Whether the worker behind `ended` ended.
    fn has_ended(ended: &mpsc::Receiver<()>) -> bool {
        ended.recv_timeout(SOON) == Err(mpsc::RecvTimeoutError::Disconnected)
    }

    /// `c` stopped, by a thread of its own so that one that never ends fails the test.
    fn stopped(c: Compares) -> (bool, String) {
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || tell.send(c.stop()));
        told.recv_timeout(SOON).expect("it stopped")
    }

    /// The example before and after, and the match V finds.
    fn a_match(lab: &Lab) -> (Sides, Matching) {
        let sides = change(&lab.copy(&crate::fixture("examples/first-song"), "song").unwrap()).unwrap();
        let found = as_v(&sides, &lab.packages, bars(&sides), &AtomicBool::new(false)).unwrap();
        assert_eq!(unmatched(&found), None);
        (sides, found)
    }

    // G14 (#257): what V says no to it says no to every time, so the first no ends the worker: it is
    // the one thing it found, with V's own reason, and the run it was beside fails with it. A song
    // that plays a plugin, 8 bars of 8/4 at 20 beats a minute (192 s, over V's 180), and a recording
    // that is gone by the time it is read.
    #[test]
    fn a_song_v_doesnt_match_ends_the_worker_with_vs_reason() {
        let (_dir, lab) = lab("no");
        let song = |example: &str, file: &str, was: &str, now: &str| {
            let dir = lab.copy(&crate::fixture(example), "song").unwrap();
            let text = std::fs::read_to_string(dir.join(file)).unwrap();
            assert!(text.contains(was), "{file} has no {was}");
            std::fs::write(dir.join(file), text.replace(was, now)).unwrap();
            dir
        };
        let plugins = change(&song("examples/with-plugins", "song.ts", "duck(lead.out, kick.env, { depth: db(-6) })", "lead.out")).unwrap();
        let slow = r#"{"tempo": [{"beat": 0, "bpm": 20}], "meter": [{"beat": 0, "beats": 8, "unit": 4}]}"#;
        let arrangement = std::fs::read_to_string(crate::fixture("examples/first-song/data/arrangement.json")).unwrap();
        let slow = change(&song("examples/first-song", "data/arrangement.json", &arrangement, slow)).unwrap();
        let long = matching::range(&slow[1], Some((0.0, 64.0)), 1);
        assert_eq!((long.bars, heard(&slow, long)), ((1, 8), 192.0));
        let gone = song("examples/sampler", "song.ts", "sampler", "sampler");
        let sampler = change(&gone).unwrap();
        std::fs::remove_dir_all(gone.join("assets")).unwrap();
        let cases = [
            ("plugins", plugins.clone(), bars(&plugins), "this song uses plugins"),
            ("over 3 minutes", slow, long, "the loop is over 3 minutes"),
            ("can't be measured", sampler.clone(), bars(&sampler), "it couldn't be measured"),
        ];
        let mut wrong = vec![];
        for (case, sides, range, why) in cases {
            let packages = lab.packages.clone();
            let (measure, count, ended) = counted(move |stop| as_v(&sides, &packages, range, stop));
            let compares = begin(measure).unwrap();
            assert!(has_ended(&ended), "{case}: it is still at work");
            let ((ok, said), count) = (stopped(compares), count.load(Ordering::Relaxed));
            if ok || count != 1 || !said.starts_with("0 landed; 1 failed, the first: ") || !said.contains(why) {
                wrong.push(format!("{case}: measured {count} times, ok: {ok}, said: {said}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    // G14 (#257): the worker looks for its stop itself, whatever a measurement gives back: set
    // before the first, nothing is measured; set during one that ends with a match all the same,
    // that one counts and is the last.
    #[test]
    fn a_stop_is_heard_whatever_the_measurement_gives_back() {
        let (_dir, lab) = lab("heard");
        let (_, found) = a_match(&lab);
        let (measure, count, _ended) = counted(|_| panic!("it measured after its stop"));
        let (ran, cut) = work(measure, &AtomicBool::new(true));
        assert!(ran.is_empty() && cut.is_some() && count.load(Ordering::Relaxed) == 0);
        let made = found.clone();
        let mut left = 3;
        let (measure, count, _ended) = counted(move |stop| {
            left -= 1;
            stop.store(left == 0, Ordering::Relaxed);
            Some(made.clone())
        });
        let (ran, cut) = work(measure, &AtomicBool::new(false));
        assert_eq!((ran.len(), count.load(Ordering::Relaxed)), (3, 3));
        assert!(ran.iter().all(|r| r.ok) && cut.is_some());
    }

    // G14 live (#257): a stop in the middle of a song's own measurement ends it, and those before it
    // are what landed. The middle is certain: the measurement says when it builds its first side,
    // and goes on once the stop is set.
    #[test]
    fn a_stop_ends_the_measurement_at_work() {
        let (_dir, lab) = lab("middle");
        let (sides, found) = a_match(&lab);
        let ((began, begun), (go, gone)) = (mpsc::channel(), mpsc::channel::<()>());
        let gone = std::sync::Mutex::new(gone);
        let hold: m2_editor::listen::Overlaid = Arc::new(move |rev: &Revision| {
            let _ = began.send(());
            let _ = gone.lock().unwrap().recv_timeout(SOON);
            m2_server::graph::overlay::rev_values(rev, &Overlays::default())
        });
        let (packages, mut left) = (lab.packages.clone(), 3);
        let (measure, count, ended) = counted(move |stop| {
            left -= 1;
            if left > 0 {
                return Some(found.clone());
            }
            let (range, overlays) = (bars(&sides), Some(hold.clone()));
            let sides =
                m2_editor::compare::Sides::Song { revs: sides.clone(), packages: &packages, range, overlays, threads: Threads::Beside };
            let made = m2_editor::compare::pair(sides, matching::NAMES, &Default::default(), stop);
            assert_eq!(made.err().map(|e| e.to_string()).as_deref(), Some("the compare was stopped"));
            None
        });
        let compares = begin(measure).unwrap();
        begun.recv_timeout(SOON).expect("the third measurement began");
        compares.stop.store(true, Ordering::Relaxed);
        drop(go);
        assert!(has_ended(&ended));
        let (ok, said) = stopped(compares);
        assert!(ok && said.starts_with("2 landed") && said.contains("one was still at work"), "{said}");
        assert_eq!(count.load(Ordering::Relaxed), 3);
    }

    // G14 live (#257): the run beside can end in an error, and then nobody stops the worker: letting
    // go of it does, and waits for its end.
    #[test]
    fn letting_go_of_the_worker_ends_it() {
        let (began, begun) = mpsc::channel();
        let (measure, _, ended) = counted(move |stop| {
            let _ = began.send(());
            let t = Instant::now();
            while !stop.load(Ordering::Relaxed) && t.elapsed() < SOON {
                std::thread::yield_now();
            }
            None
        });
        let compares = begin(measure).unwrap();
        begun.recv_timeout(SOON).expect("it began");
        drop(compares);
        assert_eq!(ended.try_recv(), Err(mpsc::TryRecvError::Disconnected), "the worker was left at work");
    }
}
