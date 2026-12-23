//! A phrase cut from its clips (ARR-10): what of one clip is in a span of beats, and what stays
//! before and after it. The gesture `move_phrase` (`clips.rs`) does this to each clip of the lanes
//! it names, and puts what was in the span somewhere else.

use m2_song::{NoteClip, TempoMap};

use crate::EditError;
use crate::clips::Clip;

/// How near a beat is to an edge to be on it: beats added up from tenths miss by less, and a clip
/// must not leave a sliver behind.
pub(crate) const EPS: f64 = 1e-9;

/// A clip cut at a phrase's edges, each part where it was. The first part has the clip's id, the
/// others none. A notes clip's parts are of what plays: whoever cuts one whose versions wait says so
/// first (VER-4).
pub(crate) struct Cut {
    pub(crate) before: Option<Clip>,
    pub(crate) inside: Clip,
    pub(crate) after: Option<Clip>,
}

impl Cut {
    /// Clip `c` cut at the edges of beats `start` to `end`, or None where nothing of it is inside.
    pub(crate) fn of(c: &Clip, start: f64, end: f64, tempo: &TempoMap) -> Result<Option<Cut>, EditError> {
        if c.end() <= start + EPS || c.start() >= end - EPS {
            return Ok(None);
        }
        let (starts_before, ends_after) = (c.start() < start - EPS, c.end() > end + EPS);
        let mut cut = Cut { before: None, inside: c.clone(), after: None };
        if !starts_before && !ends_after {
            return Ok(Some(cut));
        }
        if let Clip::Notes(n) = c {
            return Ok(notes(n, starts_before.then_some(start), ends_after.then_some(end)));
        }
        if starts_before {
            let (before, rest) = cut.inside.split(start, tempo)?;
            (cut.before, cut.inside) = (Some(before), rest);
        }
        if ends_after {
            let (inside, after) = cut.inside.split(end, tempo)?;
            (cut.inside, cut.after) = (inside, Some(after));
        }
        Ok(Some(cut))
    }

    /// Whether all of the clip is inside, so nothing is cut.
    pub(crate) fn whole(&self) -> bool {
        self.before.is_none() && self.after.is_none()
    }

    /// The cut with what is inside moved by `by` beats. Automation holds the value played just
    /// before the beats that leaves inside the clip, so the knob's own never sounds there; notes
    /// and audio leave them silent.
    pub(crate) fn moved(mut self, by: f64) -> Cut {
        let (from, to) = (self.inside.start(), self.inside.end());
        self.inside.set_start(from + by);
        // As near the part after it as the edges are read: on its first beat, not a hair off it.
        if (from + by - to).abs() < EPS && self.after.is_some() {
            self.inside.set_start(to);
        }
        if !matches!(self.inside, Clip::Control(_) | Clip::Steps(_)) {
            return self;
        }
        let far = by.abs() > to - from + EPS;
        let (before, after) = (self.before.as_mut(), self.after.is_some());
        match (by > 0.0, far) {
            // Later: the part before it plays on, up to the phrase, or to the part after it.
            (true, false) => before.into_iter().for_each(|b| b.set_length(from + by - b.start())),
            (true, true) if after => before.into_iter().for_each(|b| b.set_length(to - b.start())),
            // Earlier: the phrase plays on up to the part after it. Further than it is long, it lies
            // over the part before it, which plays on.
            (false, false) if after => self.inside.set_length(to - self.inside.start()),
            (false, true) if after => before.into_iter().for_each(|b| b.set_length(to - b.start())),
            _ => {}
        }
        self
    }
}

/// Notes clip `c` cut at beats `start` and `end` (None where it doesn't cross that edge), or None
/// where no note of it starts between them. A note goes whole with the part it starts in, which
/// lasts until it ends; one that starts past the clip's end is silent, and stays so in the last part.
fn notes(c: &NoteClip, start: Option<f64>, end: Option<f64>) -> Option<Cut> {
    // Where each part starts and ends, in beats from the clip's start.
    let from = start.map_or(0.0, |x| x - c.start);
    let to = end.map_or(c.length, |x| x - c.start);
    let mut parts = [(0.0, from, vec![]), (from, to, vec![]), (to, c.length, vec![])];
    let mut any = false;
    for n in &c.notes {
        let sounds = n.start.max(0.0);
        let k = match () {
            _ if n.start >= c.length => 1 + usize::from(end.is_some()),
            _ if start.is_some() && sounds < from - EPS => 0,
            _ if end.is_none() || sounds < to - EPS => 1,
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
        inside: clip(start.unwrap_or(c.start), inside, start.is_none()),
        after: end.map(|x| clip(x, after, false)),
    })
}

/// Give each automation clip of the phrase, `moved` (with whether the gesture made it), an id that
/// plays it over those of `stays` that start on its beat: of two that start together the greater id
/// plays (FMT-8a), and where a phrase is put, it is the phrase that is meant. One that plays already
/// keeps its id.
pub(crate) fn on_top(moved: &mut [(Clip, bool)], mut stays: Vec<&mut Clip>, mint: &mut dyn FnMut() -> String) {
    for k in 0..moved.len() {
        let (put, rest) = moved.split_at_mut(k);
        let (clip, made) = &mut rest[0];
        if !matches!(clip, Clip::Control(_) | Clip::Steps(_)) {
            return;
        }
        let here = clip.start();
        for c in stays.iter_mut().filter(|c| c.start() == here && c.named().is_none()) {
            c.set_id(Some(mint()));
        }
        let under = stays.iter().map(|c| &**c).chain(put.iter().map(|(c, _)| c)).filter(|c| c.start() == here);
        let Some(top) = under.filter_map(|c| c.named().map(str::to_string)).max() else { continue };
        if clip.named().is_some_and(|id| *id > *top) {
            continue;
        }
        // An id is 40 random bits, so one above `top` comes soon unless `top` is all but the last.
        if let Some(id) = std::iter::repeat_with(&mut *mint).take(1 << 12).find(|id| *id > top) {
            clip.set_id(Some(id));
            *made = true;
        }
    }
}

#[cfg(test)]
#[path = "phrase_tests.rs"]
mod tests;
