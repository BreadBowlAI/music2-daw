//! The game preview (GAME-60 to GAME-65; `docs/designs/games/preview.md`): the open song played as a
//! game plays it, each act the web's own engine path.
//!
//! - **A move** to a part ([`Graph::game_to`]) is `Cmd::To` with the part the markers make
//!   (GAME-10), as a page's `to()` sends it; every plan the app sends holds the song's part lines,
//!   and the plan that plays gets new ones when the markers change ([`lines`], [`Game::sent`]).
//!   The engine says when it waits and what it loops once it lands: the app's loop follows it
//!   ([`Timing`]'s `moving`, read in `Inner::status`).
//! - **A stinger** ([`Graph::game_stinger`]) is `Msg::Stinger`, its take drawn as a page draws it.
//! - **A sound effect** ([`Graph::game_play`]) is its take baked as a page bakes it
//!   (`m2_runtime::take::bake`), off the actor, kept until another revision plays, and played over
//!   the engine's output (`Player::take`).
//! - **A game value** ([`Graph::game_value`]) is written to its cells listening only, and into every
//!   plan sent after, until it is put back or the song closes.
//! - **The draws** are mulberry32's, one generator for the open song ([`Random`]), as a page's.

use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasher, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use m2_runtime::take::Frames;
use m2_runtime::{At, Cmd, Renderer};
use m2_session::Revision;
use serde_json::{Value, json};

use super::{Graph, Timing};

/// How long a move waits for the engine to take it, so its answer says where it waits.
const TAKEN: Duration = Duration::from_secs(1);

/// mulberry32 (GAME-14, GAME-24): a number in [0, 1) each call, from a 32-bit seed, as a page's
/// `random.mjs` draws it.
pub(crate) struct Random(u32);

impl Random {
    pub(crate) fn new(seed: u32) -> Random {
        Random(seed)
    }

    /// Seeded from the system's random numbers (std's hash keys).
    fn any() -> Random {
        Random(std::collections::hash_map::RandomState::new().build_hasher().finish() as u32)
    }

    pub(crate) fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    /// The take to play of `n`, never `last` when there are two or more: one draw, the
    /// ⌊r × n⌋th the first time, after that the ⌊r × (n − 1)⌋th counting past `last`; with one or
    /// none, 0 and no draw (GAME-14).
    pub(crate) fn take(&mut self, n: usize, last: Option<usize>) -> usize {
        if n < 2 {
            return 0;
        }
        match last {
            None => (self.next() * n as f64).floor() as usize,
            Some(last) => {
                let k = (self.next() * (n - 1) as f64).floor() as usize;
                if k >= last { k + 1 } else { k }
            }
        }
    }
}

/// The open song's game preview, on the control plane: made new at each open.
pub(super) struct Game {
    random: Random,
    /// The take each track played last, by its key.
    last: HashMap<String, usize>,
    /// Game values set listening only, by name: the constant's value (GAME-64).
    pub(super) values: BTreeMap<String, f64>,
    /// The part lines the plan that plays holds.
    lines: Vec<f64>,
}

impl Game {
    /// A song just opened, its first plan holding `lines`.
    pub(super) fn opened(lines: Vec<f64>) -> Game {
        Game { random: Random::any(), last: HashMap::new(), values: BTreeMap::new(), lines }
    }

    /// Start the draws again from `seed`, as a page opened with it: no take played last.
    fn seed(&mut self, seed: Option<i64>) {
        if let Some(s) = seed {
            self.random = Random::new(s as u32);
            self.last.clear();
        }
    }

    /// Draw `track`'s take of `n`, and remember it.
    fn draw(&mut self, track: &str, n: usize) -> usize {
        let k = self.random.take(n, self.last.get(track).copied());
        self.last.insert(track.to_string(), k);
        k
    }

    /// A plan about to be sent (the actor's settle, under the control plane's lock): it holds
    /// `lines`, and each game value set listening only, from its first block.
    pub(super) fn ready(&self, r: &mut Renderer, lines: &[f64], controls: &HashMap<String, m2_editor::Control>) {
        r.set_part_lines(lines.to_vec());
        let map = r.cell_map();
        for (name, v) in &self.values {
            if let Some(c) = controls.get(name).filter(|c| c.game.is_some()) {
                r.set_cells(map.cells(&c.origin), *v);
            }
        }
    }

    /// After the settle sent what it sent: a new plan holds `lines` already; the plan that plays on
    /// gets them when they changed, and its values again when the code's were written over them.
    pub(super) fn sent(
        &mut self,
        lines: Vec<f64>,
        renderer: bool,
        reached: bool,
        plays: Option<&super::lease::PlaysView>,
        player: Option<&m2_play::Player>,
        controls: &HashMap<String, m2_editor::Control>,
    ) {
        let (Some(p), Some(player)) = (plays, player) else {
            self.lines = lines;
            return;
        };
        if !renderer
            && lines != self.lines
            && let Err(e) = player.part_lines(p.generation, lines.clone())
        {
            eprintln!("music2: couldn't send the song's parts: {e:#}");
        }
        self.lines = lines;
        if reached && !renderer {
            for (name, v) in &self.values {
                if let Some(t) = controls.get(name).and_then(|c| p.target_of(name, &c.origin)) {
                    player.set_cells(&t.cells, *v);
                }
            }
        }
    }
}

/// A move sent and taken, until it lands or is taken away: its part, its line's kind, its beats.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Moving {
    pub part: String,
    pub at: &'static str,
    pub start: f64,
    pub end: f64,
}

/// The song's parts (GAME-10): its markers as `m2 sections` and an export read them.
pub(super) fn parts(rev: &Revision) -> Vec<m2_editor::markers::Part> {
    let markers = m2_editor::markers::on_disk(&rev.project.dir);
    m2_editor::markers::parts(&markers, &rev.project.arrangement, rev.compiled.data.end())
}

/// The song's part lines (GAME-61): each part's start, and the last one's end, as a page's plan
/// holds them.
pub(super) fn lines(rev: &Revision) -> Vec<f64> {
    let parts = parts(rev);
    let mut lines: Vec<f64> = parts.iter().map(|p| p.start).collect();
    lines.extend(parts.last().map(|p| p.end));
    lines
}

/// `a, b or c`, as a page lists names.
fn either(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

fn at_of(word: Option<&str>, default: At, allowed: &[(&'static str, At)]) -> Result<(&'static str, At)> {
    let word = word.unwrap_or(match default {
        At::Now => "now",
        At::Beat => "beat",
        At::Bar => "bar",
        At::End => "end",
    });
    if let Some(&(w, at)) = allowed.iter().find(|(w, _)| *w == word) {
        return Ok((w, at));
    }
    let names: Vec<String> = allowed.iter().map(|(w, _)| format!("\"{w}\"")).collect();
    bail!("at is {}, not \"{word}\".", either(&names))
}

const MOVES: [(&str, At); 4] = [("now", At::Now), ("beat", At::Beat), ("bar", At::Bar), ("end", At::End)];
const STINGS: [(&str, At); 2] = [("beat", At::Beat), ("bar", At::Bar)];

/// What a stinger track or a sound effect is to a game: its key, label and takes.
fn tracks(rev: &Revision, stingers: bool) -> Vec<(String, String, Vec<m2_runtime::take::Take>)> {
    let takes = m2_runtime::take::takes(&rev.compiled.ir, &rev.compiled.data);
    let mut out: Vec<(String, String, Vec<m2_runtime::take::Take>)> = vec![];
    for t in takes {
        let Some(m) = rev.compiled.ir.modules.iter().find(|m| m.key == t.track) else { continue };
        if m.stinger != stingers {
            continue;
        }
        match out.last_mut() {
            Some((k, _, list)) if *k == t.track => list.push(t),
            _ => out.push((t.track.clone(), m.label().to_string(), vec![t])),
        }
    }
    // A stinger track with no clip is one still: it plays nothing (GAME-14).
    if stingers {
        for m in rev.compiled.ir.modules.iter().filter(|m| m.stinger && m.track) {
            if !out.iter().any(|(k, ..)| *k == m.key) {
                out.push((m.key.clone(), m.label().to_string(), vec![]));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
    }
    out
}

/// The bakes kept, for one revision: each take's frames by its track and place among its takes.
#[derive(Default)]
pub(super) struct Bakes {
    of: Option<Arc<Revision>>,
    pub(super) frames: HashMap<(String, usize), Frames>,
}

impl Graph {
    /// The open song's session, checked against `session` when one is given (GAME-65), and its
    /// accepted revision.
    fn game_song(&self, session: Option<u64>) -> Result<(u64, Arc<Revision>)> {
        let cp = self.inner.control.lock();
        let p = cp.open.as_ref().context("no project is open")?;
        if session.is_some_and(|s| s != p.engine.token) {
            bail!("the open project changed; refresh the graph before editing");
        }
        if !p.engine.accepted.has_code() {
            bail!("Fix the code first: it doesn't compile right now, so nothing plays.");
        }
        Ok((p.engine.token, p.engine.accepted.clone()))
    }

    /// What the open song gives a game (GAME-65): its parts, stinger tracks, sound effects and game
    /// values, and the move waiting.
    pub fn game(&self) -> Result<Value> {
        let (_, rev) = self.game_song(None)?;
        let parts: Vec<Value> = parts(&rev).iter().map(|p| json!({"name": p.name, "start": p.start, "end": p.end})).collect();
        let listed = |stingers: bool| -> Vec<Value> {
            tracks(&rev, stingers)
                .into_iter()
                .map(|(track, label, takes)| json!({"track": track, "label": label, "takes": takes.len()}))
                .collect()
        };
        let values: Vec<Value> = {
            let cp = self.inner.control.lock();
            let p = cp.open.as_ref().context("no project is open")?;
            let mut values: Vec<&m2_editor::Control> = p.engine.controls.values().filter(|c| c.game.is_some()).collect();
            values.sort_by(|a, b| a.id.cmp(&b.id));
            values
                .into_iter()
                .map(|c| {
                    let g = c.game.as_ref().expect("a game value");
                    let set = p.game.values.get(&c.id).copied();
                    json!({"name": c.id, "value": set.unwrap_or(c.value), "song": c.value, "set": set.is_some(),
                           "unit": g.unit.map(|u| u.name()), "range": g.range, "log": g.log})
                })
                .collect()
        };
        Ok(
            json!({"music": {"parts": parts, "stingers": listed(true)}, "sounds": listed(false), "values": values, "waiting": self.game_waiting()}),
        )
    }

    /// The move that waits, as the engine last said: `{part, at, beat}`, or null.
    fn game_waiting(&self) -> Value {
        let Some(d) = self.inner.current_device() else { return Value::Null };
        let waiting = d.player.status().waiting;
        let timing = self.inner.timing.lock();
        match (timing.as_ref().and_then(|t| t.moving.as_ref()), waiting) {
            (Some(m), Some(beat)) => json!({"part": m.part, "at": m.at, "beat": beat}),
            _ => Value::Null,
        }
    }

    /// Move the open song to part `part` on the next line of `at` and loop it, as a page's `to()`
    /// does (GAME-61): `Cmd::To`, waited for until the engine takes it, so the answer says where
    /// it waits.
    pub fn game_to(&self, session: Option<u64>, part: &str, at: Option<&str>) -> Result<Value> {
        let (_, rev) = self.game_song(session)?;
        let parts = parts(&rev);
        if parts.is_empty() {
            bail!(
                "Mark the song's parts first: each marker names a part, to the next marker (m2 markers <song> add <name> <bar>, or the app's ruler). This song has none."
            );
        }
        let p = parts.iter().find(|p| p.name == part).or_else(|| parts.iter().find(|p| p.name.eq_ignore_ascii_case(part)));
        let Some(p) = p else {
            let names: Vec<String> = parts.iter().map(|p| p.name.clone()).collect();
            bail!("Name one of the song's parts: {}. It has no part {part}.", either(&names));
        };
        let (word, at) = at_of(at, At::Bar, &MOVES)?;
        let player = self.inner.device()?.player;
        // Stopped (a play sent counts as playing), it lands at once at the part's start, looping it.
        let playing = player.status().playing;
        let seq = player.transport(Cmd::To { start: p.start, end: p.end, at })?;
        let waiting = match playing {
            false => None,
            true => {
                // Taken: the engine says the line it waits for.
                let t0 = Instant::now();
                while player.applied(seq).is_none() && t0.elapsed() < TAKEN {
                    std::thread::sleep(Duration::from_millis(1));
                }
                player.status().waiting
            }
        };
        let moving = Moving { part: p.name.clone(), at: word, start: p.start, end: p.end };
        if let Some(t) = self.inner.timing.lock().as_mut() {
            match waiting {
                Some(_) => t.moving = Some(moving),
                None if !playing => t.landed(Some((p.start, p.end))),
                // Landed already (on a line at the block line), or the engine said nothing in time.
                None => t.landed(player.status().looping),
            }
        }
        Ok(json!({"part": p.name, "at": word, "start": p.start, "end": p.end, "waiting": waiting}))
    }

    /// Play one take of stinger track `track` over the song from the next line of `at`, drawn as a
    /// page draws it (GAME-62).
    pub fn game_stinger(&self, session: Option<u64>, track: &str, at: Option<&str>, seed: Option<i64>) -> Result<Value> {
        let (_, rev) = self.game_song(session)?;
        let stingers = tracks(&rev, true);
        if stingers.is_empty() {
            bail!(
                "Declare a stinger track in the song's code first: stinger(\"win\", fn), whose clips play only as a stinger. This song has none."
            );
        }
        let Some((key, _, takes)) = stingers.iter().find(|(k, ..)| k == track) else {
            if rev.compiled.ir.modules.iter().any(|m| m.track && m.key == track) {
                bail!(
                    "Declare {track} with stinger(\"{track}\", …) in the song's code, so its clips don't also play in the arrangement: a stinger plays a stinger track."
                );
            }
            let names: Vec<String> = stingers.iter().map(|(k, ..)| k.clone()).collect();
            bail!("Name one of the song's stinger tracks: {}. It has no stinger track {track}.", either(&names));
        };
        let (_, at) = at_of(at, At::Beat, &STINGS)?;
        let device = self.inner.device()?;
        let mut cp = self.inner.control.lock();
        let p = cp.open.as_mut().context("no project is open")?;
        p.game.seed(seed);
        if takes.is_empty() {
            return Ok(json!({"track": key, "take": null, "takes": 0, "clip": null}));
        }
        let k = p.game.draw(key, takes.len());
        let take = &takes[k];
        let plays =
            p.engine.plays.as_ref().filter(|v| v.epoch == device.epoch).context("nothing plays: the song's sound isn't ready yet")?;
        let notes = |l: &m2_runtime::LaneRef| l.module == *key && l.lane == take.lane && matches!(l.kind, m2_ir::Kind::Events(_));
        let slot =
            plays.info.lanes.iter().position(|l| notes(&l.lane)).with_context(|| format!("{key}'s lane {} doesn't play", take.lane))?;
        device.player.stinger(plays.generation, slot as u32, take.index as u32, at)?;
        Ok(json!({"track": key, "take": k + 1, "takes": takes.len(), "clip": take.clip}))
    }

    /// Play one take of sound effect `sound` now, as a page's `play()` does (GAME-63): drawn, baked
    /// from the revision that plays (once), and played over the engine's output.
    pub fn game_play(&self, session: Option<u64>, sound: &str, seed: Option<i64>) -> Result<Value> {
        self.game_song(session)?;
        let device = self.inner.device()?;
        // What plays, and the packages it was built with: a bake runs its kernels, off the actor.
        let (rev, packages) = self.call(|a| {
            let o = a.open.as_ref().context("no project is open")?;
            let rev = o.plays.as_ref().map_or_else(|| o.session.accepted_arc(), |p| p.revision.clone());
            Ok((rev, o.session.packages.clone()))
        })?;
        let sounds = tracks(&rev, false);
        let Some((key, _, takes)) = sounds.iter().find(|(k, ..)| k == sound) else {
            if let Some(m) = rev.compiled.ir.modules.iter().find(|m| m.key == sound && m.stinger) {
                bail!("{} is a stinger track: play it as a stinger, with POST /api/game/stinger.", m.key);
            }
            if rev.compiled.ir.modules.iter().any(|m| m.track && !m.stinger && m.key == sound) {
                bail!("Put a clip on the track {sound} of the sound bank: it has no clip, so there is nothing to play.");
            }
            if sounds.is_empty() {
                bail!("Put a clip on a track of the sound bank: it has none, so there is nothing to play.");
            }
            let names: Vec<String> = sounds.iter().map(|(k, ..)| k.clone()).collect();
            bail!("Play a sound the bank has: {}. It has no sound named \"{sound}\".", either(&names));
        };
        let k = {
            let mut cp = self.inner.control.lock();
            let p = cp.open.as_mut().context("no project is open")?;
            p.game.seed(seed);
            p.game.draw(key, takes.len())
        };
        let take = &takes[k];
        let kept = {
            let b = self.inner.bakes.lock();
            b.of.as_ref().filter(|r| Arc::ptr_eq(r, &rev)).and_then(|_| b.frames.get(&(key.clone(), k)).cloned())
        };
        let frames = match kept {
            Some(f) => f,
            None => {
                let song: &dyn m2_editor::render::Song = &*rev;
                let seen = m2_editor::render::seen(song, &packages);
                let made = m2_runtime::take::bake(song.flat(), song.data(), &seen, rev.project.sample_rate(), take)
                    .map_err(|e| anyhow!("{sound} couldn't be made: {e:#}"))?;
                let f: Frames = made.into();
                let mut b = self.inner.bakes.lock();
                if !b.of.as_ref().is_some_and(|r| Arc::ptr_eq(r, &rev)) {
                    *b = Bakes { of: Some(rev.clone()), frames: HashMap::new() };
                }
                b.frames.insert((key.clone(), k), f.clone());
                f
            }
        };
        let seconds = frames.len() as f64 / rev.project.sample_rate() as f64;
        device.player.take(frames)?;
        Ok(json!({"sound": key, "take": k + 1, "takes": takes.len(), "clip": take.clip, "seconds": seconds}))
    }

    /// Set game value `name` listening only (GAME-64): its cells in what plays and every plan after,
    /// never the files; None puts back the code's.
    pub fn game_value(&self, session: Option<u64>, name: &str, value: Option<f64>) -> Result<Value> {
        self.game_song(session)?;
        if value.is_some_and(|v| !v.is_finite()) {
            bail!("value takes a number, or null for the song's own.");
        }
        let device = self.inner.current_device();
        let mut cp = self.inner.control.lock();
        let p = cp.open.as_mut().context("no project is open")?;
        let Some(c) = p.engine.controls.get(name).filter(|c| c.game.is_some()).cloned() else {
            let mut names: Vec<String> = p.engine.controls.values().filter(|c| c.game.is_some()).map(|c| c.id.clone()).collect();
            if names.is_empty() {
                bail!("This song has no game value: declare one in its code, value(\"danger\", 0).");
            }
            names.sort();
            bail!("Name a game value of the song: {}. It has none named {name}.", either(&names));
        };
        match value {
            Some(v) => p.game.values.insert(c.id.clone(), v),
            None => p.game.values.remove(&c.id),
        };
        let plays = p.engine.plays.as_ref().filter(|v| device.as_ref().is_some_and(|d| d.epoch == v.epoch));
        if let (Some(t), Some(d)) = (plays.and_then(|v| v.target_of(&c.id, &c.origin)), &device) {
            d.player.set_cells(&t.cells, value.unwrap_or(c.value));
        }
        Ok(json!({"name": c.id, "value": value.unwrap_or(c.value), "song": c.value}))
    }
}

impl Timing {
    /// A move landed, or left with the loop `looping` (the engine's): the app's loop is it, on, and
    /// no move waits. Not kept in the song's view file: the game's, not the musician's.
    pub(super) fn landed(&mut self, looping: Option<(f64, f64)>) {
        self.moving = None;
        match looping {
            Some(range) => (self.range, self.on) = (Some(range), true),
            None => self.on = false,
        }
    }
}
