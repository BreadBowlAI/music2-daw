//! The monitor gain (MON-16): what plays, turned down for listening. V turns the louder of its two
//! sides down to the quieter one's loudness with it (AGENT-50), so the ears compare the change and
//! not the level.
//!
//! The live engine multiplies each block by it after its plan renders it, so after every tap and
//! meter, and before the metronome and the takes, which aren't the song ([`crate::Engine`]). Only the
//! live engine has one: offline renders and exports never make an engine (RENDER-1, RENDER-3). At 0 dB
//! and not moving it touches no sample, so the output keeps every bit (RENDER-33), and it is never
//! above 0 dB. Plain fields: no allocation, no lock (RENDER-28).

use crate::{BLOCK, CellId, LaneSwap};

/// How long a gain takes to come with its sound: a flip's, in seconds.
const FLIP: f32 = 0.010;
/// How long a gain takes to come to a sound that plays already.
const GLIDE: f32 = 0.5;

/// A gain to go to, and how fast: from where the gain is then, in a straight line, ending on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    gain: f32,
    over: f32,
}

impl Turn {
    /// `db` with the sound it is for: over 10 ms, inside the crossfade a flip has anyway.
    pub fn flip(db: f64) -> Turn {
        Turn { gain: factor(db), over: FLIP }
    }

    /// `db` for what plays already: over half a second, too slow to hear as a jump.
    pub fn glide(db: f64) -> Turn {
        Turn { gain: factor(db), over: GLIDE }
    }

    /// The factor it ends at: 1 is 0 dB.
    pub fn gain(self) -> f32 {
        self.gain
    }
}

/// `db` as a factor, never above 0 dB. A number that is none is 0 dB: in doubt, nothing is turned.
fn factor(db: f64) -> f32 {
    if db.is_finite() && db < 0.0 { libm::pow(10.0, db / 20.0) as f32 } else { 1.0 }
}

/// A flip that needs no new plan: the values and the lanes of the side it goes to, for one message
/// ([`crate::Msg::Flip`]), so they and the gain are heard from one block line. The same box carries
/// the lanes it replaced away, to be dropped off the audio thread.
#[derive(Default)]
pub struct Flip {
    /// The cells whose values wait in their slots, armed ([`crate::CellSlots::arm`]).
    pub cells: Vec<CellId>,
    /// New data by lane slot, then what it replaced (always there: an option, so it can be swapped).
    pub swaps: Vec<(u32, Option<LaneSwap>)>,
}

/// The gain on the audio thread.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Monitor {
    now: f32,
    to: f32,
    /// Frames until it is there.
    left: u32,
}

impl Default for Monitor {
    fn default() -> Monitor {
        Monitor { now: 1.0, to: 1.0, left: 0 }
    }
}

impl Monitor {
    /// Go to `turn` from where it is, at `rate`, from the next block on.
    pub(crate) fn turn(&mut self, turn: Turn, rate: f64) {
        self.to = turn.gain;
        self.left = if self.now == turn.gain { 0 } else { (turn.over as f64 * rate).round().max(1.0) as u32 };
    }

    /// Be there at once: nothing sounds that could jump.
    pub(crate) fn arrive(&mut self) {
        (self.now, self.left) = (self.to, 0);
    }

    /// Where it is.
    pub(crate) fn now(&self) -> f32 {
        self.now
    }

    /// Turn one block. At 0 dB and not moving it leaves every sample as it is.
    pub(crate) fn mix(&mut self, frames: &mut [[f32; 2]; BLOCK]) {
        if self.left == 0 && self.now == 1.0 {
            return;
        }
        for f in frames {
            if self.left > 0 {
                self.now += (self.to - self.now) / self.left as f32;
                self.left -= 1;
                if self.left == 0 {
                    self.now = self.to;
                }
            }
            *f = [f[0] * self.now, f[1] * self.now];
        }
    }
}
