//! Matched V (AGENT-50, AGENT-51): the Compare pill's two sides measured over the same bars, and the
//! louder one turned down to the other while it plays (MON-16).
//!
//! What is fair, the gains and the words are [`m2_editor::compare`]'s, asked for nothing more, so V
//! and `m2 compare` can't decide differently. [`matching`] is that for V: two builds, the bars and
//! the mutes in, and out what the pill says ([`Matching::wire`]: the route's answer, the `compare`
//! event and the state's `comparing` have it word for word). V adds only its own reasons to match
//! nothing: plugins, and a loop longer than [`LONGEST`].
//!
//! The rest runs on the session's actor, the one thread that opens, flips and closes the pill:
//! - After each job, while the pill is open, [`Actor::rematch`] asks what is compared now ([`Made`]).
//!   When it isn't what was measured, or is being measured (the loop moved, a mute, a pack's code),
//!   what was found goes, both sides play as they are, and measuring starts again, unless this song
//!   was measured like that before ([`Kept`]).
//! - Measuring is a thread of its own at the lowest priority, one at a time. It holds a stop that is
//!   set when nothing wants it any more ([`Stop`]), and posts what it found to the actor, which drops
//!   it unless it was made for what is compared then ([`m2_editor::compare::may_use`]).
//! - A settle that plays a side sends its gain in the same message ([`Actor::settle_as`]).
//!   [`turned_to`] says it, 0 dB whenever anything is in doubt.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, Weak, mpsc};

use anyhow::{Context, Result, bail};
use m2_editor::compare::{Compared, Options, Sides, Ticket, may_use, pair};
use m2_editor::listen::Range;
use m2_editor::render::Threads;
use m2_ir::FOp;
use m2_runtime::PackageSet;
use m2_session::Revision;
use m2_song::Sha;
use parking_lot::Mutex;
use serde_json::{Value, json};

use super::actor::{Actor, Open};
use super::compare::Comparing;
use super::overlay::{self, Overlays};
use super::{Graph, Inner, Job};

/// What the pill calls its sides.
pub const NAMES: [&str; 2] = ["Before", "After"];
/// The bars measured with no loop: these many, from the one the playhead was in at the press.
pub const BARS: u64 = 8;
/// The longest loop that is matched, in seconds.
pub const LONGEST: f64 = 180.0;

// ---------------------------------------------------------------- the match, for V

/// How two sides are matched, as far as V knows.
#[derive(Clone, Debug, PartialEq)]
pub enum Matching {
    /// They are being measured.
    Measuring,
    /// They aren't matched, for this reason of V's own.
    Not(String),
    /// Measured: matched, or not and why.
    Measured(Box<Compared>),
}

/// The bars V compares in `rev`, the song as it is: the loop's when it is on, else [`BARS`] from
/// `bar` (counted from 1), or as many as the song has from there.
pub fn range(rev: &Revision, looped: Option<(f64, f64)>, bar: u64) -> Range {
    if let Some((start, end)) = looped {
        return Range::looped(rev, start, end);
    }
    let data = &rev.compiled.data;
    // The bar the last clip ends in; none in a song without a clip.
    let count = if data.end() > 0.0 { data.arrangement.bar_at((data.end() - 1e-9).max(0.0)).0 + 1 } else { 0 };
    let last = bar + BARS - 1;
    Range::of_bars(rev, bar, if bar > count { last } else { last.min(count) })
}

/// Why V doesn't match these two before it measures them, if it doesn't.
fn refused(revs: &[Arc<Revision>; 2], range: &Range) -> Option<&'static str> {
    // A render of a song's plugins borrows the ones that play, and playback pauses (RENDER-1).
    if revs.iter().any(|r| r.compiled.flat.nodes.iter().any(|n| matches!(n.op, FOp::Plugin { .. }))) {
        return Some("this song uses plugins");
    }
    let long = |r: &Arc<Revision>| {
        let span = range.span(r);
        span.to - span.from > LONGEST
    };
    revs.iter().any(long).then_some("the loop is over 3 minutes")
}

/// Two builds of a song, Before and After, measured over `range` with `set` muted and soloed, and
/// matched: the one way V does it (AGENT-50). None once `stop` is set.
pub fn matching(
    revs: [Arc<Revision>; 2],
    packages: &PackageSet,
    range: Range,
    set: &Overlays,
    threads: Threads,
    stop: &AtomicBool,
) -> Option<Matching> {
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    if let Some(why) = refused(&revs, &range) {
        return Some(Matching::Not(why.to_string()));
    }
    let set = set.clone();
    let overlays: Option<m2_editor::listen::Overlaid> = Some(Arc::new(move |rev: &Revision| overlay::rev_values(rev, &set)));
    let sides = Sides::Song { revs, packages, range, overlays, threads };
    let made = catch_unwind(AssertUnwindSafe(|| pair(sides, NAMES, &Options::default(), stop)));
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    Some(match made {
        Ok(Ok(p)) => Matching::Measured(Box::new(p.compared)),
        Ok(Err(e)) => Matching::Not(format!("it couldn't be measured (in detail: {e:#})")),
        Err(_) => Matching::Not("it couldn't be measured".to_string()),
    })
}

impl Matching {
    /// Each side's gain in dB, never above 0: 0 unless they are matched.
    pub fn gains(&self) -> [f64; 2] {
        match self {
            Matching::Measured(c) => c.gains(),
            _ => [0.0; 2],
        }
    }

    /// The `match` of the pill: [`Compared`]'s own JSON, null where nothing was measured, and with it
    /// the bars, V's `state` ("matching", "matched" or "not matched"), whether the switch is `on`
    /// (off, no side is turned down), and the pill's `words`, while Before plays and while After does.
    pub fn wire(&self, bars: (u64, u64), on: bool) -> Value {
        let mut v = match self {
            Matching::Measured(c) => serde_json::to_value(c).expect("a compare serialises"),
            _ => json!({"a": null, "b": null, "match": null, "left_over": null, "approximate": null, "moved": null}),
        };
        if let Matching::Not(why) = self {
            v["why"] = json!(why);
        }
        v["bars"] = json!(bars);
        v["state"] = json!(match self {
            Matching::Measuring => "matching",
            Matching::Measured(c) if c.matched.is_some() => "matched",
            _ => "not matched",
        });
        v["on"] = json!(on);
        v["words"] = json!(self.words(on));
        v
    }

    /// What the pill says while each side plays: the compare's own words first, "Matched" when it has
    /// none, and how far this side is turned down. With the switch off, how much louder or quieter
    /// it is.
    fn words(&self, on: bool) -> [String; 2] {
        let not = |why: &str| [0, 1].map(|_| format!("Not matched: {why}"));
        let c = match self {
            Matching::Measuring => return [if on { "Matching…" } else { "Match off" }; 2].map(String::from),
            Matching::Not(why) => return not(why),
            Matching::Measured(c) => c,
        };
        let Some(m) = &c.matched else { return not(c.why.as_deref().unwrap_or_default()) };
        // Words about one side, that it clips, are the hover's.
        let said = c.says.iter().find(|s| !NAMES.iter().any(|name| s.starts_with(name))).map_or("Matched", String::as_str);
        [0, 1].map(|i| {
            let (mine, other) = (m.gains[i], m.gains[1 - i]);
            match on {
                _ if m.same => said.to_string(),
                true if mine < 0.0 && !said.contains(" dB") => format!("{said} \u{2212}{:.1} dB", -mine),
                true => said.to_string(),
                false if mine < other => format!("{:.1} dB louder", other - mine),
                false => format!("{:.1} dB quieter", mine - other),
            }
        })
    }
}

// ---------------------------------------------------------------- what it was measured for

/// What a measurement is made for (AGENT-51): its ticket, and what each side is built with besides
/// the song's files, which [`Revision::content`] doesn't cover: std's and the packs' code and files.
/// music2's own version can't change while this runs, and nothing here outlives it.
#[derive(Clone, PartialEq)]
struct Made {
    ticket: Ticket,
    packs: [Sha; 2],
}

impl Made {
    /// Whether what was made for this may be used while `now` is what is compared.
    fn serves(&self, now: &Made) -> bool {
        may_use(&self.ticket, Some(&now.ticket)) && self.packs == now.packs
    }

    /// The same, whichever opening of the pill it was made for: for a number kept.
    fn is_kept_for(&self, now: &Made) -> bool {
        Made { ticket: Ticket { opening: now.ticket.opening, ..self.ticket.clone() }, packs: self.packs }.serves(now)
    }
}

/// One opening of the pill: its number, used once; the bar the playhead was in at the press, from 1;
/// what is compared, how it is matched, and what stops its measuring.
#[derive(Clone)]
pub(super) struct Opening {
    number: u64,
    bar: u64,
    made: Option<Arc<Made>>,
    found: Arc<Matching>,
    measuring: Option<Arc<Stop>>,
}

/// Stops a measurement once the last that wants it lets it go: the pill closed, what it compares
/// changed, or the session ended.
#[derive(Default)]
struct Stop(Arc<AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Opening {
    /// The pill's `match`.
    pub(super) fn wire(&self, on: bool) -> Value {
        self.found.wire(self.made.as_ref().map_or((self.bar, self.bar), |m| m.ticket.range.bars), on)
    }
}

/// The most measurements a song keeps: the newest.
const KEPT: usize = 32;

/// What a song's compares found, kept while it is open and found again by what was measured, so V
/// again on the same change waits for nothing.
#[derive(Default)]
pub(super) struct Kept {
    found: Vec<(Arc<Made>, Arc<Matching>)>,
    /// The hashes of the builds compared last: each is a hash of every file, asked for at each flip.
    hashes: Vec<(Weak<Revision>, (Sha, Sha))>,
}

impl Kept {
    fn find(&self, now: &Made) -> Option<Arc<Matching>> {
        self.found.iter().find(|(made, _)| made.is_kept_for(now)).map(|(_, found)| found.clone())
    }

    fn keep(&mut self, made: Arc<Made>, found: Arc<Matching>) {
        if self.found.len() == KEPT {
            self.found.remove(0);
        }
        self.found.push((made, found));
    }

    /// `rev`'s content, and its packs'.
    fn hashes(&mut self, rev: &Arc<Revision>) -> (Sha, Sha) {
        if let Some((_, h)) = self.hashes.iter().find(|(r, _)| std::ptr::eq(r.as_ptr(), Arc::as_ptr(rev)) && r.strong_count() > 0) {
            return *h;
        }
        let h = (rev.content(), packs(rev));
        self.hashes.retain(|(r, _)| r.strong_count() > 0);
        self.hashes.push((Arc::downgrade(rev), h));
        h
    }
}

/// What `rev` was built with besides the song's files: std, its packs and the sounds their kernels
/// read, by the hash of each file.
fn packs(rev: &Revision) -> Sha {
    let c = &rev.compiled;
    let loaded: Vec<_> = c.view.packages().map(|p| (&p.name, &p.version, &p.files)).collect();
    let read: Vec<_> = c.package_files.iter().map(|f| (&f.path, &f.sha256)).collect();
    let sounds: Vec<_> = c.data.kernel_assets().iter().map(|(name, sha)| (name, sha.hex())).collect();
    Sha::of(&serde_json::to_vec(&(loaded, read, sounds)).expect("names and hashes serialise"))
}

/// What the pill `c` compares now, in song `o`.
fn made_now(inner: &Inner, o: &mut Open, c: &Comparing) -> Made {
    let after = o.session.accepted_arc();
    let looped = inner.timing.lock().as_ref().and_then(|t| t.range.filter(|_| t.on));
    let set = inner.control.lock().open.as_ref().filter(|p| p.engine.token == o.token).map(|p| p.overlays.set.clone());
    let Overlays { mute, solo } = set.unwrap_or_default();
    let range = range(&after, looped, c.opening.bar);
    let ((before, before_packs), (after, after_packs)) = (o.matches.hashes(&c.before), o.matches.hashes(&after));
    let ticket = Ticket { opening: c.opening.number, sides: [before, after], range, mute, solo };
    Made { ticket, packs: [before_packs, after_packs] }
}

/// The gain of the side a settle of `o` plays, in dB: Before while `hear` is it, else the song as it
/// is. 0 unless the pill is open on undo's newest step, the switch is on, and what was found was
/// made for what is compared now, all of it (AGENT-51).
pub(super) fn turned_to(inner: &Inner, o: &mut Open, hear: Option<&Arc<Revision>>) -> f64 {
    let Some(c) = inner.comparing.lock().clone().filter(|c| c.token == o.token) else { return 0.0 };
    let gain = c.opening.found.gains()[usize::from(hear.is_none())];
    if gain == 0.0 || !inner.matcher.on() || o.session.step_names().0.is_none_or(|t| t.id != c.step) {
        return 0.0;
    }
    let now = made_now(inner, o, &c);
    if c.opening.made.as_ref().is_some_and(|m| m.serves(&now)) { gain } else { 0.0 }
}

// ---------------------------------------------------------------- measuring, on the actor

/// What matching needs of the app, on [`Inner`].
pub(super) struct Matcher {
    /// The pill's switch: on until the musician turns it off, for every song (AGENT-50).
    on: AtomicBool,
    /// How many times the pill opened: each opening's number is used once.
    openings: AtomicU64,
    /// Held by the measuring that runs: one at a time.
    one: Arc<Mutex<()>>,
    /// The actor's jobs, held weakly, so a measurement never keeps a session alive.
    actor: OnceLock<Weak<mpsc::Sender<Job>>>,
    /// Tests: run by a measurement once it is made, before it is posted, with its ticket.
    #[cfg(test)]
    pub(super) made: Mutex<Option<Hold>>,
    /// Tests: how many arrived at the actor, used or dropped.
    #[cfg(test)]
    pub(super) arrived: AtomicU64,
}

#[cfg(test)]
pub(super) type Hold = Arc<dyn Fn(&Ticket) + Send + Sync>;

impl Default for Matcher {
    fn default() -> Matcher {
        Matcher {
            on: AtomicBool::new(true),
            openings: AtomicU64::default(),
            one: Arc::default(),
            actor: OnceLock::new(),
            #[cfg(test)]
            made: Mutex::default(),
            #[cfg(test)]
            arrived: AtomicU64::default(),
        }
    }
}

impl Matcher {
    pub(super) fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// Where measurements are posted, once.
    pub(super) fn posts_to(&self, actor: &Arc<mpsc::Sender<Job>>) {
        let _ = self.actor.set(Arc::downgrade(actor));
    }
}

impl Inner {
    /// A new opening of the pill, at the bar the playhead is in, in `rev`.
    pub(super) fn opening(&self, rev: &Revision) -> Opening {
        Opening {
            number: self.matcher.openings.fetch_add(1, Ordering::Relaxed) + 1,
            bar: rev.compiled.data.arrangement.bar_at(self.status().beat).0 + 1,
            made: None,
            found: Arc::new(Matching::Measuring),
            measuring: None,
        }
    }
}

impl Actor {
    /// `c` asked again what it compares: as it is when that didn't change, else with what is known
    /// of the match now, which its measuring adds to once it is started ([`Actor::rematch`]).
    pub(super) fn asked_now(&mut self, mut c: Comparing) -> (Comparing, bool) {
        let Some(o) = self.open.as_mut().filter(|o| o.token == c.token) else { return (c, false) };
        let now = made_now(&self.inner, o, &c);
        if c.opening.made.as_ref().is_some_and(|m| m.serves(&now)) {
            return (c, false);
        }
        let found = match refused(&[c.before.clone(), o.session.accepted_arc()], &now.ticket.range) {
            Some(why) => Arc::new(Matching::Not(why.to_string())),
            None => o.matches.find(&now).unwrap_or_else(|| Arc::new(Matching::Measuring)),
        };
        (c.opening.made, c.opening.found, c.opening.measuring) = (Some(Arc::new(now)), found, None);
        (c, true)
    }

    /// After every job, while the pill is open: what is compared may have changed (the loop, a mute,
    /// a pack's code). Then what was found goes, told and heard, and what isn't measured is.
    pub(super) fn rematch(&mut self) {
        let Some(c) = self.inner.comparing.lock().clone() else { return };
        let (c, changed) = self.asked_now(c);
        if changed {
            self.told_match(c);
        }
        self.measure();
    }

    /// Tell the pill as `c` has it, and turn what plays to it.
    fn told_match(&mut self, mut c: Comparing) {
        c.n = self.told_compare(&c, c.after, None);
        *self.inner.comparing.lock() = Some(c);
        self.settle_as(vec![], false);
    }

    /// Start measuring what the pill compares, unless it is found, or being measured.
    fn measure(&mut self) {
        let Some(mut c) = self.inner.comparing.lock().clone() else { return };
        let Some(o) = self.open.as_ref().filter(|o| o.token == c.token) else { return };
        let (Some(made), Matching::Measuring, None) = (c.opening.made.clone(), &*c.opening.found, &c.opening.measuring) else { return };
        let (revs, packages) = ([c.before.clone(), o.session.accepted_arc()], o.session.packages.clone());
        let stop = Arc::new(Stop::default());
        let (one, actor, stopped) = (self.inner.matcher.one.clone(), self.inner.matcher.actor.get().cloned(), stop.0.clone());
        #[cfg(test)]
        let hold = self.inner.matcher.made.lock().clone();
        let work = move || {
            // Under everything that plays, whatever the machine gives it: said by nobody, as it
            // changes no answer.
            let _ = m2_os::thread::background();
            let Ticket { range, mute, solo, .. } = made.ticket.clone();
            let found = {
                let _one = one.lock();
                matching(revs, &packages, range, &Overlays { mute, solo }, Threads::Beside, &stopped)
            };
            let Some(found) = found else { return };
            #[cfg(test)]
            if let Some(hold) = hold {
                hold(&made.ticket);
            }
            if let Some(actor) = actor.and_then(|a| a.upgrade()) {
                let _ = actor.send(Box::new(move |a: &mut Actor| a.measured(made, found)));
            }
        };
        match std::thread::Builder::new().name("m2-match".into()).spawn(work) {
            Ok(_) => {
                c.opening.measuring = Some(stop);
                *self.inner.comparing.lock() = Some(c);
            }
            Err(e) => {
                c.opening.found = Arc::new(Matching::Not(format!("it couldn't be measured (in detail: {e})")));
                self.told_match(c);
            }
        }
    }

    /// A measurement made for `made` arrived. It is used only for that very opening, builds, bars and
    /// mutes, asked here and now; anything else drops it (AGENT-51).
    fn measured(&mut self, made: Arc<Made>, found: Matching) {
        #[cfg(test)]
        self.inner.matcher.arrived.fetch_add(1, Ordering::SeqCst);
        let Some(mut c) = self.inner.comparing.lock().clone() else { return };
        let Some(o) = self.open.as_mut().filter(|o| o.token == c.token) else { return };
        if !made.serves(&made_now(&self.inner, o, &c)) {
            return;
        }
        let found = Arc::new(found);
        if let Matching::Measured(_) = &*found {
            o.matches.keep(made.clone(), found.clone());
        }
        (c.opening.made, c.opening.found, c.opening.measuring) = (Some(made), found, None);
        self.told_match(c);
    }
}

impl Graph {
    /// The pill's switch (AGENT-50): with it off, no side is turned down. The musician's alone, for
    /// every song; what it was measured to be is still told. Answers `{comparing}`.
    pub fn compare_match(&self, token: u64, on: bool) -> Result<Value> {
        self.call(move |a| {
            if a.caller.is_agent() {
                bail!("agents can't do this: Compare is the musician's (V in the app)");
            }
            a.open.as_ref().context("no project is open")?.check_token(token)?;
            let was = a.inner.matcher.on.swap(on, Ordering::Relaxed);
            let c = a.inner.comparing.lock().clone();
            if let Some(c) = c.filter(|_| was != on) {
                a.told_match(c);
            }
            Ok(json!({"comparing": a.inner.compared(token)}))
        })
    }

    /// The switch as this computer keeps it, before a song is open.
    pub fn set_match(&self, on: bool) {
        self.inner.matcher.on.store(on, Ordering::Relaxed);
    }

    /// The loop or a mute changed, which waits for no job: while the pill is open, the actor asks
    /// again what it compares.
    pub(super) fn compared_anew(&self) {
        if self.inner.comparing.lock().is_some() {
            let _ = self.jobs.send(Box::new(|_: &mut Actor| {}));
        }
    }
}

#[cfg(test)]
#[path = "matching_tests.rs"]
mod tests;
