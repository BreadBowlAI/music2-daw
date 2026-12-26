//! A phrase cut from its clips (ARR-10): what of one clip is in a span of beats, and what stays
//! before and after it. The gesture `move_phrase` (`clips.rs`) does this to each clip of the lanes
//! it names, and puts what was in the span somewhere else.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use m2_song::{ClipId, NoteClip, TempoMap};

use crate::EditError;
use crate::clips::{Clip, apart, clean};

/// How far a sum of beats misses the one that is meant, at most: 0.1 + 0.7 is 0.7999999999999999.
/// Less than the lane format writes, so a third of a beat isn't one.
pub(crate) const EPS: f64 = 1e-9;

/// Whether `x` and `y` are one place: a millionth of a beat apart or less (KIT-11), so no edge
/// leaves a sliver of a clip behind.
fn same_place(x: f64, y: f64) -> bool {
    (-1.0..=1.0).contains(&apart(x, y))
}

/// Whether beat `x` is before beat `y`, and not on its place.
pub(crate) fn before(x: f64, y: f64) -> bool {
    apart(x, y) < -1.0
}

/// An edge of a phrase on one lane: the beat `at` that was asked for, which says what is in the
/// phrase, and `cut`, on its place, where the lane's clips are cut there.
#[derive(Clone, Copy)]
pub(crate) struct Edge {
    at: f64,
    cut: f64,
}

/// Edge `x` of a phrase on a lane whose clips start at `starts`: cut where the first that starts on
/// its place does, so that what is cut there starts with that clip, and not a hair after it.
pub(crate) fn edge(x: f64, starts: impl Iterator<Item = f64>) -> Edge {
    Edge { at: x, cut: starts.filter(|s| same_place(*s, x)).fold(x, f64::min) }
}

/// Where a clip that would start at `x` goes: where the last of `stays` on its place starts, so that
/// the two start together, else `x` without what the sum missed by. A hair before the song is its
/// start.
pub(crate) fn landing(x: f64, stays: &[f64]) -> f64 {
    let x = x.max(0.0);
    let there = stays.iter().copied().filter(|s| same_place(*s, x)).max_by(f64::total_cmp);
    let near = Some(clean(x)).filter(|c| (c - x).abs() < EPS);
    there.or(near).unwrap_or(x)
}

/// Make clip `c` last until beat `end`, never a rounding less: 0.2 + (0.9 - 0.2) is under 0.9.
fn until(c: &mut Clip, end: f64) {
    let length = end - c.start();
    c.set_length(if c.start() + length < end { length.next_up() } else { length });
}

/// Put the points of automation clip `c` that are on edge `x`'s place where it is cut.
fn points_on(c: &mut Clip, x: Edge) {
    let (at, cut) = (x.at - c.start(), x.cut - c.start());
    let beats: Vec<&mut f64> = match c {
        Clip::Control(c) => c.points.iter_mut().map(|p| &mut p.0).collect(),
        Clip::Steps(c) => c.points.iter_mut().map(|p| &mut p.0).collect(),
        _ => return,
    };
    beats.into_iter().filter(|b| same_place(**b, at)).for_each(|b| *b = cut);
}

/// A clip cut at a phrase's edges, each part where it was. The first part has the clip's id, the
/// others none. A notes clip's parts are of what plays: whoever cuts one whose versions wait says so
/// first (VER-4).
pub(crate) struct Cut {
    pub(crate) before: Option<Clip>,
    pub(crate) inside: Clip,
    pub(crate) after: Option<Clip>,
}

impl Cut {
    /// Clip `c` cut at the edges `start` and `end`, or None where nothing of it is inside.
    pub(crate) fn of(c: &Clip, start: Edge, end: Edge, tempo: &TempoMap) -> Result<Option<Cut>, EditError> {
        let (starts_before, ends_after) = (before(c.start(), start.at), before(end.at, c.end()));
        if !before(c.start(), end.at) || (starts_before && !before(start.at, c.end())) {
            return Ok(None);
        }
        let mut cut = Cut { before: None, inside: c.clone(), after: None };
        if !starts_before && !ends_after {
            return Ok(Some(cut));
        }
        if let Clip::Notes(n) = c {
            return Ok(notes(n, starts_before.then_some(start), ends_after.then_some(end)));
        }
        if starts_before {
            points_on(&mut cut.inside, start);
            let (before, rest) = cut.inside.split(start.cut, tempo)?;
            (cut.before, cut.inside) = (Some(before), rest);
        }
        if ends_after {
            points_on(&mut cut.inside, end);
            let (inside, after) = cut.inside.split(end.cut, tempo)?;
            (cut.inside, cut.after) = (inside, Some(after));
        }
        Ok(Some(cut))
    }

    /// Whether all of the clip is inside, so nothing is cut.
    pub(crate) fn whole(&self) -> bool {
        self.before.is_none() && self.after.is_none()
    }

    /// The cut with what is inside moved to start at `to`. Automation holds the value played just
    /// before the beats that leaves inside the clip, so the knob's own never sounds there; notes
    /// and audio leave them silent.
    pub(crate) fn moved(mut self, to: f64) -> Cut {
        let from = self.inside.start();
        // Where the part after it starts, or the clip ends.
        let end = self.after.as_ref().map_or(self.inside.end(), Clip::start);
        self.inside.set_start(to);
        if !matches!(self.inside, Clip::Control(_) | Clip::Steps(_)) {
            return self;
        }
        let far = before(end - from, (to - from).abs());
        let (before, after) = (self.before.as_mut(), self.after.is_some());
        match (to > from, far) {
            // Later: the part before it plays on, up to the phrase, or to the part after it.
            (true, false) => before.into_iter().for_each(|b| until(b, to)),
            (true, true) if after => before.into_iter().for_each(|b| until(b, end)),
            // Earlier: the phrase plays on up to the part after it. Further than it is long, it lies
            // over the part before it, which plays on.
            (false, false) if after => until(&mut self.inside, end),
            (false, true) if after => before.into_iter().for_each(|b| until(b, end)),
            _ => {}
        }
        self
    }
}

/// Notes clip `c` cut at edges `start` and `end` (None where it doesn't cross that edge), or None
/// where no note of it starts between them. A note goes whole with the part it starts in, which
/// lasts until it ends; one that starts past the clip's end is silent, and stays so in the last part.
fn notes(c: &NoteClip, start: Option<Edge>, end: Option<Edge>) -> Option<Cut> {
    // Where each part starts and ends, in beats from the clip's start.
    let from = start.map_or(0.0, |x| x.cut - c.start);
    let to = end.map_or(c.length, |x| x.cut - c.start);
    let sounds_before = |sounds: f64, x: Option<Edge>| x.is_some_and(|x| before(sounds, x.at - c.start));
    let mut parts = [(0.0, from, vec![]), (from, to, vec![]), (to, c.length, vec![])];
    let mut any = false;
    for n in &c.notes {
        let sounds = n.start.max(0.0);
        let k = match () {
            _ if n.start >= c.length => 1 + usize::from(end.is_some()),
            _ if sounds_before(sounds, start) => 0,
            _ if end.is_none() || sounds_before(sounds, end) => 1,
            _ => 2,
        };
        any |= k == 1 && n.start < c.length;
        let (at, ends, notes) = &mut parts[k];
        if n.start < c.length {
            *ends = ends.max((n.start + n.length).min(c.length));
        }
        // On the edge to a hair is on it; one from before the clip's start stays before it.
        let rebased = n.start - *at;
        let start = if *at > 0.0 { rebased.max(0.0) } else { rebased };
        notes.push(m2_song::Note { start, ..n.clone() });
    }
    if !any {
        return None;
    }
    let [before, inside, after] = parts;
    let clip = |at: f64, (from, ends, notes): (f64, f64, Vec<m2_song::Note>), first: bool| {
        let (id, other_id) = if first { (c.id.clone(), c.other_id.clone()) } else { (None, None) };
        Clip::Notes(NoteClip { id, other_id, versions: vec![], start: at, length: ends - from, notes })
    };
    Some(Cut {
        before: start.map(|_| clip(c.start, before, true)),
        inside: clip(start.map_or(c.start, |x| x.cut), inside, start.is_none()),
        after: end.map(|x| clip(x.cut, after, false)),
    })
}

/// The order automation clips play in, the last over the others (FMT-8a): by start, and by id where
/// they start together. A start of -0 is 0, as the file has it once it is saved.
pub(crate) fn plays(a: &Clip, b: &Clip) -> Ordering {
    by_start(a, b).then_with(|| a.id().cmp(&b.id()))
}

/// Clips by where they start, -0 as 0 (which adding 0 makes it).
fn by_start(a: &Clip, b: &Clip) -> Ordering {
    (a.start() + 0.0).total_cmp(&(b.start() + 0.0))
}

/// An automation clip on the lane a phrase is put on: `made` says whether the gesture made it, and is
/// None for one that stays. `own` is its id, if it names it.
struct Slot<'a> {
    clip: &'a mut Clip,
    made: Option<&'a mut bool>,
    own: Option<String>,
}

/// The clip that leaves no id for one that must play over it (`over`), or under it: its id, and where
/// it starts.
pub(crate) struct NoId {
    pub(crate) id: String,
    pub(crate) at: f64,
    pub(crate) over: bool,
}

/// Give the automation clips of a lane that start together ids in the order they play (FMT-8a, the
/// greatest plays): first those that `stay`, then the phrase's, `moved` (with whether the gesture
/// made it), and each of the two as they come here, in the order they played before (ARR-10). One
/// that stays keeps its id, and one of the phrase's does where it isn't out of order. Every clip
/// gets an id of its own, as `finished` gives them.
pub(crate) fn in_order(stay: Vec<&mut Clip>, moved: &mut [(Clip, bool)], mint: &mut dyn FnMut() -> String) -> Result<(), NoId> {
    if !matches!(moved.first(), Some((Clip::Control(_) | Clip::Steps(_), _))) {
        return Ok(());
    }
    let mut taken = BTreeSet::new();
    let phrase = moved.iter_mut().map(|(clip, made)| (clip, Some(made)));
    let mut slots: Vec<Slot> = (stay.into_iter().map(|clip| (clip, None)).chain(phrase))
        .map(|(clip, made)| {
            let own = clip.named().filter(|id| taken.insert(id.to_string())).map(String::from);
            Slot { clip, made, own }
        })
        .collect();
    slots.sort_by(|a, b| by_start(a.clip, b.clip));
    for together in slots.chunk_by_mut(|a, b| by_start(a.clip, b.clip).is_eq()) {
        let ids = ordered(together, &taken, mint)?;
        for (slot, id) in together.iter_mut().zip(ids) {
            if slot.own.as_ref() == Some(&id) {
                continue;
            }
            taken.insert(id.clone());
            slot.clip.set_id(Some(id));
            slot.made.iter_mut().for_each(|made| **made = true);
        }
    }
    Ok(())
}

/// The ids of `slots`, which start together, each after the one before it.
fn ordered(slots: &[Slot], taken: &BTreeSet<String>, mint: &mut dyn FnMut() -> String) -> Result<Vec<String>, NoId> {
    // The phrase's clips keep their ids where that leaves room for every other, and else none does.
    for keep in [true, false] {
        let mut ids: Vec<String> = vec![];
        for (k, slot) in slots.iter().enumerate() {
            let stays = slot.made.is_none();
            let Some(own) = slot.own.as_deref().filter(|_| stays || keep) else { continue };
            // Those before it with no id yet go between the last one that has, and it.
            match between(ids.last().map_or("", String::as_str), Some(own), k - ids.len(), taken, mint) {
                Some(new) => ids.extend(new.into_iter().chain([own.to_string()])),
                None if stays => return Err(NoId { id: own.to_string(), at: slot.clip.start(), over: false }),
                None => {}
            }
        }
        if let Some(new) = between(ids.last().map_or("", String::as_str), None, slots.len() - ids.len(), taken, mint) {
            ids.extend(new);
            return Ok(ids);
        }
    }
    let top = slots.iter().rfind(|s| s.made.is_none() && s.own.is_some()).expect("without one that stays, any id will do");
    Err(NoId { id: top.own.clone().unwrap_or_default(), at: top.clip.start(), over: true })
}

/// `n` ids after `low` and before `high`, in order, that no clip of the lane has: drawn ones, as new
/// ids are, where enough of a few fit, else the next in text order (FMT-11). None where there are
/// fewer.
fn between(low: &str, high: Option<&str>, n: usize, taken: &BTreeSet<String>, mint: &mut dyn FnMut() -> String) -> Option<Vec<String>> {
    let under = |id: &str| high.is_none_or(|h| id < h);
    if n == 0 {
        return under(low).then(Vec::new);
    }
    let mut drawn = BTreeSet::new();
    for id in std::iter::repeat_with(&mut *mint).take(64 * n) {
        if ClipId::valid(&id) && *id > *low && under(&id) && !taken.contains(&id) && drawn.insert(id) && drawn.len() == n {
            return Some(drawn.into_iter().collect());
        }
    }
    let next = std::iter::successors(ClipId::after(low), |id| ClipId::after(id));
    let ids: Vec<String> = next.take_while(|id| under(id)).filter(|id| !taken.contains(id)).take(n).collect();
    (ids.len() == n).then_some(ids)
}

#[cfg(test)]
#[path = "phrase_tests.rs"]
mod tests;
