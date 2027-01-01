//! A note's bend as it plays (RENDER-44): the points of its lane's file (FMT-26) as segments in
//! frames, worked out off the audio thread, and the line a voice's pitch is on, worked out from the
//! count of frames since it began, so it is the same however the frames are split into blocks.

use std::ops::Range;

use m2_song::TempoMap;

use crate::BLOCK;
use crate::event::{Event, Expression};

/// A line one note's pitch is on, in semitones from its written pitch: `from` at frame `start`, `to`
/// from `len` frames later on, or at once when `len` is 0. Its frames are the transport's in a lane's
/// data, a scheduler's own in what it sent, and the engine's in a voice.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Bend {
    pub(crate) start: u64,
    pub(crate) len: u32,
    pub(crate) from: f32,
    pub(crate) to: f32,
}

impl Bend {
    /// Where the pitch is at frame `t`, never before `start`: `from + (to - from) × k ÷ len` at the
    /// `k`th frame, and exactly `to` from the `len`th on.
    pub(crate) fn at(&self, t: u64) -> f32 {
        let k = t.wrapping_sub(self.start);
        if k >= self.len as u64 {
            return self.to;
        }
        let (from, to) = (self.from as f64, self.to as f64);
        (from + (to - from) * k as f64 / self.len as f64) as f32
    }

    /// Whether it is still on its way at frame `t`.
    pub(crate) fn moving(&self, t: u64) -> bool {
        t.wrapping_sub(self.start) < self.len as u64
    }
}

/// A note's place in its song, as its bend is laid on it: the beat its bend's points count from, the
/// beat it starts to sound at (later, when its clip's edge hides its start), and the frames it sounds
/// from and to.
pub(crate) struct Laid {
    pub(crate) zero: f64,
    pub(crate) beat: f64,
    pub(crate) start: u64,
    pub(crate) end: u64,
}

/// The bend at beat `b` of its points, as automation is read (FMT-26): a straight line between two
/// points, level before the first and after the last, and past a step where two share a beat.
fn value(points: &[(f64, f64)], b: f64) -> f64 {
    let i = points.partition_point(|p| p.0 <= b);
    match (i.checked_sub(1).map(|i| points[i]), points.get(i)) {
        (Some((b0, v0)), Some(&(b1, v1))) => v0 + (v1 - v0) * (b - b0) / (b1 - b0),
        (Some((_, v)), None) | (None, Some(&(_, v))) => v,
        (None, None) => 0.0,
    }
}

/// Add to `out` what a note sends for the bend `points` (FMT-26) where it is `laid`: its jumps and its
/// moving segments, by their frame, each once and none for a level part, with a point more wherever
/// `tempo` changes inside one, so the line is straight in beats. A bend that starts at 0 sends
/// nothing until it moves. Nothing comes at the note's end or later: a segment that crosses it keeps
/// its own end, and the note's Off stops it on its way.
pub(crate) fn segments(points: &[(f64, f64)], laid: &Laid, tempo: &TempoMap, rate: f64, out: &mut Vec<Bend>) {
    if points.is_empty() {
        return;
    }
    let Laid { zero, beat, start, end } = *laid;
    let frame = |b: f64| crate::transport::frame_of(tempo, zero + b, rate).max(start);
    let changes = tempo.segments();
    // The points it plays, from where it starts to sound, in frames, up to the first past its end.
    let head = beat - zero;
    let mut last = (head, value(points, head));
    let mut played = vec![(start, last.1)];
    for &(b, v) in points.iter().filter(|p| p.0 > head) {
        if v != last.1 {
            let inside = changes.iter().map(|t| t.beat - zero).filter(|t| *t > last.0 && *t < b);
            played.extend(inside.map(|t| (frame(t), last.1 + (v - last.1) * (t - last.0) / (b - last.0))));
        }
        played.push((frame(b), v));
        last = (b, v);
        if frame(b) >= end {
            break;
        }
    }
    // Points on one frame are one: the first is where the line before them goes, the last where the
    // line after them starts.
    let mut at = 0.0f32;
    let mut i = 0;
    while i < played.len() && played[i].0 < end {
        let from = played[i].0;
        while played.get(i + 1).is_some_and(|p| p.0 == from) {
            i += 1;
        }
        let leaves = played[i].1 as f32;
        if leaves != at {
            out.push(Bend { start: from, len: 0, from: leaves, to: leaves });
            at = leaves;
        }
        i += 1;
        if let Some(&(until, v)) = played.get(i)
            && v as f32 != at
        {
            // A line longer than an event can say (a day) is cut there: no note sounds as long.
            let (len, to) = match u32::try_from(until - from) {
                Ok(len) => (len, v as f32),
                Err(_) => (u32::MAX, (at as f64 + (v - at as f64) * u32::MAX as f64 / (until - from) as f64) as f32),
            };
            out.push(Bend { start: from, len, from: at, to });
            at = to;
        }
    }
}

/// A sounding note's own bend, as its voice plays it: the line its pitch is on, none until it is
/// bent, and the engine sample its key was let go at, `u64::MAX` until it is. It stays where it is from
/// there on: through its release, and while the pedal holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Own {
    line: Option<Bend>,
    up: u64,
}

impl Own {
    /// A note's that starts: at its written pitch.
    pub(crate) const NONE: Own = Own { line: None, up: u64::MAX };

    /// Whether it was ever bent: a note that wasn't has nothing added to its pitch.
    pub(crate) fn bent(&self) -> bool {
        self.line.is_some()
    }

    /// Where it is at engine sample `t`.
    pub(crate) fn at(&self, t: u64) -> f32 {
        self.line.map_or(0.0, |l| l.at(t.min(self.up)))
    }

    /// From where it is at engine sample `t`, go to `value` in `length` samples.
    pub(crate) fn to(&mut self, t: u64, value: f32, length: u32) {
        if t < self.up {
            self.line = Some(Bend { start: t, len: length, from: self.at(t), to: value });
        }
    }

    /// Its key is let go at engine sample `at`.
    pub(crate) fn let_go(&mut self, at: u64) {
        self.up = self.up.min(at);
    }

    /// The bend of note `id` in the frames `part` of a block that starts at engine sample `start`, into
    /// `out`, with what the block's `events` bring it there. False while it isn't bent: `out` says
    /// nothing then.
    pub(crate) fn play(&mut self, events: &[Event], id: u32, start: u64, part: Range<usize>, out: &mut [f32; BLOCK]) -> bool {
        if !self.bent() && events.is_empty() {
            return false;
        }
        let mut at = part.start;
        for e in events {
            match *e {
                Event::NoteExpression { frame, id: of, kind: Expression::Pitch, value, length }
                    if of == id && (frame as usize) < part.end =>
                {
                    self.fill(start, at..frame as usize, out);
                    at = frame as usize;
                    self.to(start + frame as u64, value, length);
                }
                _ => {}
            }
        }
        self.fill(start, at..part.end, out);
        self.bent()
    }

    fn fill(&self, start: u64, frames: Range<usize>, out: &mut [f32; BLOCK]) {
        let t = start + frames.start as u64;
        let out = &mut out[frames];
        if t < self.up && self.line.is_some_and(|l| l.moving(t)) {
            out.iter_mut().zip(t..).for_each(|(x, t)| *x = self.at(t));
        } else {
            out.fill(self.at(t));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // RENDER-44: at its `k`th sample a line of `n` is at `from + (to - from) × k ÷ n`, from the count
    // and not from the sample before, and exactly at `to` from the `n`th on; a jump is there at once.
    #[test]
    fn a_line_is_worked_out_from_its_count() {
        let b = Bend { start: 1000, len: 7, from: -0.1, to: 0.7 };
        for k in 0..7u64 {
            let want = (-0.1f32 as f64 + (0.7f32 as f64 - -0.1f32 as f64) * k as f64 / 7.0) as f32;
            assert_eq!((b.at(1000 + k), b.moving(1000 + k)), (want, true), "{k}");
        }
        assert_eq!((b.at(1007), b.at(u64::MAX), b.moving(1007)), (0.7, 0.7, false));
        let jump = Bend { start: 1000, len: 0, from: -0.1, to: 0.7 };
        assert_eq!((jump.at(1000), jump.moving(1000)), (0.7, false));
    }

    // RENDER-44: a key let go keeps its bend where it was then: a bend that came after moves it no more.
    #[test]
    fn a_note_let_go_bends_no_further() {
        let mut own = Own::NONE;
        own.to(1000, 2.0, 100);
        own.let_go(1050);
        assert_eq!((own.at(1049), own.at(1050), own.at(5000)), (0.98, 1.0, 1.0));
        own.to(1060, 5.0, 0);
        own.let_go(1080);
        assert_eq!((own.at(1070), own.at(5000)), (1.0, 1.0));
    }

    // RENDER-44, FMT-26: a line longer than an event's length says goes as far as it says, on its
    // way: no sum overflows.
    #[test]
    fn a_line_of_more_than_a_day_is_cut_on_its_way() {
        // A beat is a minute: 2 000 of them are 5 760 000 000 frames.
        let tempo = TempoMap::constant(1.0);
        let mut out = vec![];
        let laid = Laid { zero: 0.0, beat: 0.0, start: 0, end: 48_000 * 60 * 2000 };
        segments(&[(0.0, 0.0), (2000.0, 2.0)], &laid, &tempo, 48_000.0, &mut out);
        let to = (2.0 * u32::MAX as f64 / 5.76e9) as f32;
        assert_eq!(out, [Bend { start: 0, len: u32::MAX, from: 0.0, to }]);
    }
}
