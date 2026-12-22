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
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use m2_editor::listen::Range;
use m2_editor::render::Threads;
use m2_runtime::PackageSet;
use m2_server::graph::matching::{self, Matching};
use m2_server::graph::overlay::Overlays;
use m2_session::Revision;
use m2_session::reference::Reference;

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

/// The song in `dir` before and after one of its channels got 3 dB louder. The folder ends as it was.
pub fn change(lab: &Lab, dir: &Path) -> Result<Sides> {
    let file = dir.join("song.ts");
    let was = std::fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
    let before = lab.session(dir)?.accepted_arc();
    std::fs::write(&file, louder(&was).with_context(|| format!("{} has no channel at a level to change", file.display()))?)?;
    let after = lab.session(dir).map(|s| s.accepted_arc());
    std::fs::write(&file, was)?;
    Ok([before, after?])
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

/// Measure `sides` over `range` as V does, alone: on a thread of its own, at background priority.
pub fn measure(sides: &Sides, packages: &PackageSet, range: Range) -> Result<Cost> {
    let held = || m2_os::process::memory().map(|m| m.footprint);
    let (before, most, done) = (held(), AtomicU64::new(0), AtomicBool::new(false));
    let (cpu, t) = (m2_os::process::cpu_time(), Instant::now());
    let found = std::thread::scope(|s| {
        let watch = s.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                most.fetch_max(held().unwrap_or(0), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        let found = s.spawn(|| as_v(sides, packages, range, &AtomicBool::new(false))).join();
        done.store(true, Ordering::Relaxed);
        let _ = watch.join();
        found
    });
    let Ok(Some(found)) = found else { bail!("the measurement stopped") };
    Ok(Cost {
        seconds: t.elapsed().as_secs_f64(),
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

/// Measurements at work beside a live run, one after another.
pub struct Compares {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Runs>,
}

/// Measure `sides` over `range` again and again until [`Compares::stop`].
pub fn start(sides: Sides, packages: Arc<PackageSet>, range: Range) -> Result<Compares> {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let thread = std::thread::Builder::new().name("m2-match".into()).spawn(move || {
        let mut ran = vec![];
        loop {
            let t = Instant::now();
            let Some(found) = as_v(&sides, &packages, range, &stopped) else { return (ran, Some(t.elapsed().as_secs_f64())) };
            let why = unmatched(&found);
            ran.push(Ran {
                ok: why.is_none(),
                seconds: t.elapsed().as_secs_f64(),
                said: why.unwrap_or_default(),
                background: None,
                host: None,
            });
        }
    })?;
    Ok(Compares { stop, thread })
}

impl Compares {
    /// Stop: the one at work is ended; whether one was at work to the end and every one before it
    /// ended with a match, and what they did in words. That none landed is an answer too: on slow
    /// cores V's bars can take longer than the run.
    pub fn stop(self) -> (bool, String) {
        self.stop.store(true, Ordering::Relaxed);
        let (ran, cut) = self.thread.join().unwrap_or_default();
        (cut.is_some() && ran.iter().all(|r| r.ok), Did::said(&ran, cut))
    }
}

/// The songs measured: the example, and the reference projects; with `--quick`, the example and
/// `--reference`'s small one.
fn songs(lab: &Lab, o: &Opts) -> Result<Vec<(String, std::path::PathBuf)>> {
    let mut all = vec![("first-song".to_string(), lab.copy(&crate::fixture("examples/first-song"), "first-song")?)];
    let references =
        if o.reference.tracks < Reference::P16.tracks { vec![o.reference.clone()] } else { vec![Reference::P16, Reference::P50] };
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
        let sides = change(lab, &dir)?;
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
    use super::*;

    struct Temp(std::path::PathBuf);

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
        let sides = change(&lab, &song).unwrap();
        assert_eq!(std::fs::read_to_string(song.join("song.ts")).unwrap(), was);
        let range = bars(&sides);
        assert_eq!(range.bars, (1, 8), "a short song from its start");
        let cost = measure(&sides, &lab.packages, range).unwrap();
        let Matching::Measured(found) = &cost.found else { panic!("{:?}", cost.found) };
        assert!(found.matched.is_some() && found.left_over.is_some_and(|db| db > -40.0), "{found:?}");
        assert!(cost.seconds > 0.0 && cost.cpu > 0.0 && cost.grew.is_some_and(|b| b > 0), "{cost:?}");
    }

    // G14: a long song is measured from bar 33, with its preroll, and never past V's limit.
    #[test]
    fn a_long_song_is_measured_past_its_start_and_within_vs_limit() {
        let (_dir, lab) = lab("long");
        let dir = lab.reference(&Reference { tracks: 3, ..Reference::P16 }).unwrap();
        let sides = change(&lab, &dir).unwrap();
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
        let sides = change(&lab, &song).unwrap();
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
}
