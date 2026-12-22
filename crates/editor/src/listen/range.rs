//! A range in a song's bars, and in each build's own seconds: what a listen and a compare render,
//! by one arithmetic, so both read the same frames (AGENT-7, AGENT-52).

use m2_session::Revision;

use crate::clips::bar_start;

/// Bars rendered before the range and dropped (RENDER-4).
const PREROLL_BARS: u64 = 2;

/// What names a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    /// Its bars: each build's own bars of those numbers, whatever its meter.
    Bars,
    /// The loop's beats, the same in each build.
    Loop,
    /// The whole song's beats, the same in each build.
    Song,
}

impl Named {
    /// As `m2 listen --json`'s `range` says it.
    pub fn word(self) -> &'static str {
        match self {
            Named::Bars => "bars",
            Named::Loop => "loop",
            Named::Song => "song",
        }
    }
}

/// What a listen renders, in music: its bars (from 1), its beats, and which of them name it. Each
/// revision turns it into seconds of its own ([`Range::span`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub bars: (u64, u64),
    pub beats: (f64, f64),
    pub named: Named,
}

/// A range in one revision's seconds: where its render starts (its preroll), and the range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub start: f64,
    pub from: f64,
    pub to: f64,
    pub preroll_bar: u64,
    /// The first bar of the range, counted from 1: the preroll ends where it starts.
    pub first_bar: u64,
}

impl Range {
    /// Bars `first` to `last` of `rev`, counted from 1.
    pub fn of_bars(rev: &Revision, first: u64, last: u64) -> Range {
        let arr = &rev.compiled.data.arrangement;
        Range { bars: (first, last), beats: (bar_start(arr, first - 1), bar_start(arr, last)), named: Named::Bars }
    }

    /// The loop from beat `start` to beat `end` of `rev`. Its bars are those it plays any of.
    pub fn looped(rev: &Revision, start: f64, end: f64) -> Range {
        let bar = |beat: f64| rev.compiled.data.arrangement.bar_at(beat).0 + 1;
        Range { bars: (bar(start), bar((end - 1e-9).max(start))), beats: (start, end), named: Named::Loop }
    }

    /// The range in `rev`'s own tempo and meter: bars named are those bars of it, and a loop or the
    /// whole song the same beats.
    pub fn span(&self, rev: &Revision) -> Span {
        let data = &rev.compiled.data;
        let arr = &data.arrangement;
        let (beats, first) = match self.named {
            Named::Bars => ((bar_start(arr, self.bars.0 - 1), bar_start(arr, self.bars.1)), self.bars.0),
            Named::Loop | Named::Song => (self.beats, arr.bar_at(self.beats.0).0 + 1),
        };
        let preroll_bar = first.saturating_sub(PREROLL_BARS).max(1);
        let tempo = data.tempo();
        Span {
            start: tempo.seconds_at(bar_start(arr, preroll_bar - 1)),
            from: tempo.seconds_at(beats.0),
            to: tempo.seconds_at(beats.1),
            preroll_bar,
            first_bar: first,
        }
    }
}

impl Span {
    /// Why a render of it that doesn't start at the song's start is approximate, and where it
    /// started (AGENT-32).
    pub fn approximate(&self) -> String {
        let (from, first) = (self.preroll_bar, self.first_bar);
        format!(
            "it played from bar {from}, {} bars before bar {first}, so what rings on into bar {first} is heard; nothing before bar {from} \
             played, so a note held from before then, and the tails of what played earlier, are missing",
            first - from
        )
    }

    /// That a change moves the range, when it is at other seconds `after` it than here, before it.
    pub fn moved(&self, after: &Span) -> Option<String> {
        ((self.from - after.from).abs() > 5e-4 || (self.to - after.to).abs() > 5e-4).then(|| {
            format!(
                "the change moves these bars from {:.3}-{:.3} s to {:.3}-{:.3} s: its tempo or meter changed, and both measure the same bars",
                self.from, self.to, after.from, after.to
            )
        })
    }
}
