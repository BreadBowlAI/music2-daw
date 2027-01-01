//! A fair before and after (AGENT-52): two sides measured over the same bars, and the gain that
//! turns the louder one down to the other, by the meter of `m2 listen` ([`crate::listen`]). Its
//! design is `docs/designs/compare/design.md`.
//!
//! - [`matched`] works the match out: two measurements in, two gains or a reason out. No sound in
//!   it.
//! - [`in_files`] holds it to what the two files read, each turned and rounded as it is written.
//! - [`pair`] makes both sides, a song's bars or two files, measures and matches them by both. It
//!   hands over what to say ([`Compared`], which is also the JSON) and each side's sound
//!   ([`Sound`]) as it is: a gain is put on only when a side is played or written.
//! - [`order`] draws which side is heard first, for a blind compare.
//! - [`Ticket`] is what a measurement was made for, and [`may_use`] whether it may be used.
//!
//! Nothing here plays, opens a file to write, or knows of a window: its callers do. A meter is not
//! an ear, so the words say "matched", never "equal".

use std::collections::BTreeSet;
use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};
use m2_runtime::PackageSet;
use m2_runtime::export::{CHUNK, Out, Written, read_back};
use m2_session::Revision;
use m2_song::Sha;
use serde::{Serialize, Serializer};

use crate::listen::{self, Ask, Blocks, Measures, Meter, Overlaid, Range, Span, Wants};
use crate::render::Threads;

/// Two sides less than this apart, in dB, are the same loudness: too little to change a choice.
pub const SAME: f64 = 0.2;
/// A side under this many seconds is matched roughly: one loud hit decides its loudness.
pub const SHORT: f64 = 3.0;
/// The shortest sound the meter gives a loudness for, in seconds: one of its blocks.
pub const SHORTEST: f64 = 0.4;
/// A change with less than this left of it once matched, in dB under the song, was only volume.
pub const ONLY_VOLUME: f64 = -40.0;
/// The least [`left_over`] says, in dB under the song: the meter reads nothing there.
pub const NOTHING: f64 = -70.0;
/// How near the loudness both sides end at each file must read, in dB. The gains worked out are
/// within a hundredth of it, unless a part of a side is right at the meter's gate.
const NEAR: f64 = 0.05;
/// How many gains of one side are read back, at most, to find one that does.
const TRIES: usize = 12;
/// How many times both sides are taken down, at most, each time to the loudest a side read under the
/// last.
const ROUNDS: usize = 6;

// ---------------------------------------------------------------- the match

/// What a match is asked besides being fair, for files that leave music2. Off unless given.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Options {
    /// Neither side over this loudness, in LUFS: many pairs at one level.
    pub target: Option<f64>,
    /// Neither side's true peak over this, in dBTP: room for the peaks an MP3 adds.
    pub ceiling: Option<f64>,
}

/// Two sides matched.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Match {
    /// The loudness both sides end at, in LUFS.
    #[serde(serialize_with = "tenth")]
    pub target: f64,
    /// Each side's gain in dB, never above 0. In whole hundredths, so the gain said is the gain
    /// put on.
    pub gains: [f64; 2],
    /// They were less than [`SAME`] apart as they are.
    #[serde(skip)]
    pub same: bool,
    /// A side is under [`SHORT`] seconds: a rough match.
    #[serde(skip)]
    pub short: bool,
}

/// Why two sides can't be matched, with the side it is about: 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// So many of its samples aren't numbers (NaN or infinity).
    Broken(usize, u64),
    Silent(usize),
    /// Under [`SHORTEST`] seconds.
    TooShort(usize),
    /// All of it is under −70 LUFS, where the meter reads nothing.
    TooQuiet(usize),
    /// All of it is, once it is turned as far down as the other side or an option needs.
    TurnedUnder(usize),
    /// No gain tried holds it at the other side's loudness: a part of it is right at the gate.
    AtTheGate(usize),
}

impl Why {
    /// In words, to follow "Not matched: ". `names` are the sides' ("Before" and "After").
    pub fn words(self, names: [&str; 2]) -> String {
        match self {
            Why::Broken(i, n) => format!("{} has {n} samples here that aren't numbers", names[i]),
            Why::Silent(i) => format!("{} is silent here", names[i]),
            Why::TooShort(i) => format!("{} is too short here to measure: under {SHORTEST} s", names[i]),
            Why::TooQuiet(i) => format!("{} is too quiet here to measure: all of it is under -70 LUFS", names[i]),
            Why::TurnedUnder(i) => {
                format!("{} is too quiet to measure once it is turned down: all of it is then under -70 LUFS", names[i])
            }
            Why::AtTheGate(i) => {
                format!(
                    "a part of {} is right at the level the meter stops counting at, and no gain tried reads the same as the other",
                    names[i]
                )
            }
        }
    }
}

/// The match of two sides by what the meter read of each, and how many seconds each lasts
/// (AGENT-52). Both go down to the quieter one's loudness: `min(L_A, L_B)`, or lower where
/// `options` ask for it, or a sample is over 0 dBFS, on the quieter side too: it would be cut off.
/// So a gain is never above 0 dB, and no matched side clips. Both then read within a hundredth of a
/// dB of each other, by the meter ([`Blocks::loudness`]).
///
/// Sides less than [`SAME`] apart keep a gain of 0, unless one of them is over what `options` ask,
/// or over 0 dBFS.
/// A side the meter has no loudness for, as it is or once turned down, or with a sample that isn't a
/// number, gives no gain.
pub fn matched(sides: [&Measures; 2], seconds: [f64; 2], options: &Options) -> Result<Match, Why> {
    for (i, side) in sides.iter().enumerate() {
        if side.non_finite > 0 {
            return Err(Why::Broken(i, side.non_finite));
        }
    }
    let loudness = |i: usize| match sides[i].lufs.filter(|l| l.is_finite()) {
        Some(lufs) => Ok(lufs),
        None if sides[i].silent => Err(Why::Silent(i)),
        None if seconds[i] < SHORTEST => Err(Why::TooShort(i)),
        None => Err(Why::TooQuiet(i)),
    };
    let lufs = [loudness(0)?, loudness(1)?];
    let short = seconds.iter().any(|&s| s < SHORT);
    let same = (lufs[0] - lufs[1]).abs() < SAME;
    let over = |x: Option<f64>, most: Option<f64>| x.zip(most).is_some_and(|(x, most)| x > most);
    let down = sides.iter().any(|s| over(s.lufs, options.target) || over(s.true_peak, options.ceiling) || over(s.peak, Some(0.0)));
    if same && !down {
        return Ok(Match { target: lufs[0].min(lufs[1]), gains: [0.0; 2], same, short });
    }
    let most = sides.map(|s| most(s, options));
    let mut target = options.target.unwrap_or(f64::INFINITY);
    for (i, side) in sides.iter().enumerate() {
        target = target.min(side.blocks.loudness(most[i]).ok_or(Why::TurnedUnder(i))?);
    }
    let gain = |i: usize| down_to(&sides[i].blocks, most[i], target).ok_or(Why::TurnedUnder(i));
    Ok(Match { target, gains: [gain(0)?, gain(1)?], same, short })
}

/// The highest gain a side may have: 0 dB, or what puts its true peak at the ceiling asked and its
/// loudest sample at 0 dBFS.
fn most(side: &Measures, options: &Options) -> f64 {
    let under = |ceiling: Option<f64>, peak: Option<f64>| ceiling.zip(peak).map_or(0.0, |(ceiling, peak)| ceiling - peak);
    under(options.ceiling, side.true_peak).min(under(Some(0.0), side.peak)).min(0.0)
}

/// The whole hundredths of a dB in `gain`, down, never up past the target or the ceiling; the
/// millionth keeps -1.1 from becoming -1.11 by the last bit of a subtraction.
fn hundredths(gain: f64) -> f64 {
    (gain * 100.0 + 1e-6).floor()
}

/// The gain that brings a side down to `target`: the highest whole hundredth of a dB, `most` or
/// under, at which the meter reads `target` or less. None when it reads nothing there.
///
/// Each step takes off what the side still reads over the target, and asks the meter again: one
/// step, unless parts of it went under the meter's gate, where what is left reads louder. What a
/// side reads over its gain only rises as it goes down, so a step never passes a gain that would
/// do, and one that no block went out at is the last: there are never more steps than blocks.
fn down_to(side: &Blocks, most: f64, target: f64) -> Option<f64> {
    let mut gain = hundredths(most);
    loop {
        let over = side.loudness(gain / 100.0)? - target;
        if over <= 1e-8 {
            return Some(gain / 100.0);
        }
        gain = hundredths(gain / 100.0 - over).min(gain - 1.0);
    }
}

/// `by`, worked out from both sides as they were made, held to what their files read: `read` gives
/// what side 0 or 1 reads at a gain, turned and rounded as it is written. Its gains where they do
/// what they say there, else others that do, with what each side then reads.
///
/// What a file holds is the sound rounded to 24 bits, and its first sample starts it. Too little to
/// hear, but a steady part right at one of the meter's gates can so be in one reading and out of the
/// other, and the whole then reads up to several dB louder or quieter. So when a gain worked out
/// isn't [`NEAR`], both sides start again from the highest gains they may have, by what the files
/// read there, and go down step by step, each read back: [`TRIES`] at most. Where no step reads as
/// loud as the other side does, as a part goes in and out of the meter's gate, both go on down to the
/// loudest that was read under it: [`ROUNDS`] at most. Each round takes both sides alike, so the
/// answer is the same whichever is first.
///
/// An error is `read`'s own.
fn in_files(
    by: Match,
    sides: [&Measures; 2],
    options: &Options,
    read: &mut dyn FnMut(usize, f64) -> Result<Measures>,
) -> Result<Result<(Match, [Measures; 2]), Why>> {
    let within = |m: &Measures| {
        let under = |x: Option<f64>, most: Option<f64>| x.zip(most).is_none_or(|(x, most)| x <= most + 1e-4);
        under(m.lufs, options.target) && under(m.true_peak, options.ceiling)
    };
    let near = |m: &Measures, target: f64| m.lufs.is_some_and(|l| (l - target).abs() <= NEAR) && within(m);
    let first = [read(0, by.gains[0])?, read(1, by.gains[1])?];
    let holds = match by.gains == [0.0; 2] && by.same {
        true => first[0].lufs.zip(first[1].lufs).is_some_and(|(a, b)| (a - b).abs() < SAME) && first.iter().all(within),
        false => first.iter().all(|m| near(m, by.target)),
    };
    if holds {
        return Ok(Ok((by, first)));
    }
    // The highest gain each file may have. Its true peak can be over the render's: it may start in
    // the middle of a sound.
    let top = |i: usize| {
        let file = Measures { true_peak: first[i].true_peak.map(|p| p - by.gains[i]), ..Measures::default() };
        hundredths(most(sides[i], options).min(most(&file, options))) / 100.0
    };
    let mut gains = [top(0), top(1)];
    let mut now = [read(0, gains[0])?, read(1, gains[1])?];
    let mut target = options.target.unwrap_or(f64::INFINITY);
    for i in 0..2 {
        match now[i].lufs {
            Some(lufs) => target = target.min(lufs),
            None if gains[i] == 0.0 => return Ok(Err(Why::TooQuiet(i))),
            None => return Ok(Err(Why::TurnedUnder(i))),
        }
    }
    for _ in 0..ROUNDS {
        for i in 0..2 {
            let mut under: Option<(f64, Measures)> = None;
            let mut tries = 0;
            while !near(&now[i], target) {
                if now[i].lufs < Some(target) && under.as_ref().is_none_or(|(_, m)| m.lufs < now[i].lufs) {
                    under = Some((gains[i], now[i].clone()));
                }
                tries += 1;
                if tries > TRIES {
                    let Some(loudest) = under else { return Ok(Err(Why::AtTheGate(i))) };
                    (gains[i], now[i]) = loudest;
                    break;
                }
                // By what the file read last; at least a hundredth, which takes a part off the gate.
                let Some(down) = down_to(&now[i].blocks, 0.0, target) else { return Ok(Err(Why::TurnedUnder(i))) };
                gains[i] = hundredths(gains[i] + down.min(-0.01)) / 100.0;
                now[i] = read(i, gains[i])?;
            }
        }
        if now.iter().all(|m| near(m, target)) {
            // They are as far apart as their gains.
            let same = (gains[0] - gains[1]).abs() < SAME;
            return Ok(Ok((Match { target, gains, same, short: by.short }, now)));
        }
        target = now.iter().filter_map(|m| m.lufs).fold(target, f64::min);
    }
    Ok(Err(Why::AtTheGate(usize::from(now[0].lufs <= now[1].lufs))))
}

// ---------------------------------------------------------------- the sound

/// A side's sound as it is, whole, at its own sample rate. A sample that wasn't a number is 0.
#[derive(Clone, PartialEq)]
pub struct Sound {
    pub rate: u32,
    pub frames: Vec<[f32; 2]>,
}

impl Sound {
    /// Write it into `to` as a stereo 24-bit WAV, turned by `gain` dB. At 0 dB a song's side is bit
    /// for bit what `m2 listen --wav` writes; at any other it is that sound times the gain, put on
    /// before what is over 0 dBFS is cut off.
    pub fn write<W: Write + Seek>(&self, to: W, gain: f64) -> Result<Written> {
        let mut out = Out::new(to, self.rate, false, None)?;
        for turned in self.turned(gain) {
            out.push(&turned)?;
        }
        out.finish()
    }

    /// What the meter reads of the file [`Sound::write`] makes at `gain`, with no file made. Once
    /// `stop` is set it ends with an error.
    pub fn written(&self, gain: f64, stop: &AtomicBool) -> Result<Measures> {
        let mut meter = Meter::new(self.rate, Wants::default());
        for turned in self.turned(gain) {
            go_on(stop)?;
            let side = |i: usize| -> Vec<f32> { turned.iter().map(|f| read_back(f[i])).collect() };
            meter.push(&side(0), &side(1));
        }
        meter.end();
        Ok(meter.measures())
    }

    /// It turned by `gain` dB, a [`CHUNK`] at a time.
    fn turned(&self, gain: f64) -> impl Iterator<Item = Vec<[f32; 2]>> {
        let by = factor(gain);
        self.frames.chunks(CHUNK).map(move |frames| frames.iter().map(|f| f.map(|s| s * by)).collect())
    }

    fn seconds(&self) -> f64 {
        self.frames.len() as f64 / self.rate as f64
    }
}

/// What is left when one side, matched, is taken from the other, matched: how loud it is, in dB
/// under the song, from [`NOTHING`] up. Under [`ONLY_VOLUME`], the change was only volume. The
/// meter that matched them reads it, so a small change in one bar isn't thinned out over the bars
/// where nothing changed. None at two sample rates, where no frame of one is a frame of the other.
pub fn left_over(sounds: [&Sound; 2], by: &Match) -> Option<f64> {
    let [a, b] = sounds;
    if a.rate != b.rate {
        return None;
    }
    // Each side so that the matched song reads 0 LUFS: what the meter then reads is under it.
    let [turn_a, turn_b] = by.gains.map(|g| factor(g - by.target));
    let mut meter = Meter::new(a.rate, Wants::default());
    let at = |s: &Sound, i: usize| s.frames.get(i).copied().unwrap_or_default();
    let frames = a.frames.len().max(b.frames.len());
    for from in (0..frames).step_by(CHUNK) {
        let left = |side: usize| -> Vec<f32> {
            (from..frames.min(from + CHUNK)).map(|i| at(a, i)[side] * turn_a - at(b, i)[side] * turn_b).collect()
        };
        meter.push(&left(0), &left(1));
    }
    Some(meter.measures().lufs.map_or(NOTHING, |l| l.max(NOTHING)))
}

/// What a sample is multiplied by for `gain` dB.
fn factor(gain: f64) -> f32 {
    10f64.powf(gain / 20.0) as f32
}

// ---------------------------------------------------------------- the pair

/// A loudness, in LUFS, and a true peak, in dBTP. None where the meter read none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Level {
    #[serde(serialize_with = "tenths")]
    pub lufs: Option<f64>,
    #[serde(serialize_with = "tenths")]
    pub true_peak: Option<f64>,
}

impl Measures {
    /// Its loudness and its true peak.
    pub fn level(&self) -> Level {
        Level { lufs: self.lufs, true_peak: self.true_peak }
    }
}

/// One side's numbers: its own, and apart from them its gain and what it reads after it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Reading {
    /// The song's own, as the meter read them: no gain is ever in them.
    #[serde(flatten)]
    pub own: Level,
    /// Its gain in dB, never above 0. None when the sides aren't matched.
    pub gain: Option<f64>,
    /// What its file reads after its gain ([`Sound::written`]), asked for or not.
    pub matched: Option<Level>,
}

/// Two sides compared: all a caller says of them, and the design note's JSON.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Compared {
    /// The bars both were measured over, from 1; None for two files, each measured whole.
    pub bars: Option<(u64, u64)>,
    pub a: Reading,
    pub b: Reading,
    #[serde(rename = "match")]
    pub matched: Option<Match>,
    /// Why there is no match ([`Why::words`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// What else to say of it, in words: "Same loudness", "Only louder: 2.0 dB", "Short: a rough
    /// match", a side that clips.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    /// What is left once matched, in dB under the song ([`left_over`]). None when they aren't
    /// matched, or don't line up: other seconds, or another sample rate.
    #[serde(serialize_with = "tenths")]
    pub left_over: Option<f64>,
    /// Why the render isn't exactly the song's: it began a few bars before these (AGENT-32).
    pub approximate: Option<String>,
    /// That the change moved these bars to other seconds.
    pub moved: Option<String>,
}

impl Compared {
    /// The gain to play or write each side at: 0 dB when they aren't matched.
    pub fn gains(&self) -> [f64; 2] {
        self.matched.map_or([0.0; 2], |m| m.gains)
    }
}

/// The two sides to compare.
pub enum Sides<'a> {
    /// Two builds of one song, over `range` of it, each at its own tempo. `overlays` is what is
    /// muted and soloed, as `m2 listen --as-heard` has it; None: nothing.
    Song { revs: [Arc<Revision>; 2], packages: &'a PackageSet, range: Range, overlays: Option<Overlaid>, threads: Threads },
    /// Two WAV or FLAC files, each whole.
    Files([PathBuf; 2]),
}

/// Two sides compared, and the sound of each as it is, whole in memory: about 23 MB for each side's
/// minute at 48 kHz.
#[derive(Clone, PartialEq)]
pub struct Pair {
    pub compared: Compared,
    pub sounds: [Sound; 2],
}

/// Make both sides, one after the other, measure them and match them. `names` are what the words
/// call them. Two sides that can't be matched are a [`Pair`] too, which says why; an error is a
/// side that can't be rendered or read.
///
/// Once `stop` is set it ends with an error. It is looked at before each side, at each block of the
/// range and of what is read back, but not while a render plays the bars before the range (two at
/// most).
pub fn pair(sides: Sides, names: [&str; 2], options: &Options, stop: &AtomicBool) -> Result<Pair> {
    let (mut bars, mut approximate, mut moved) = (None, None, None);
    let [a, b] = match sides {
        Sides::Song { revs: [before, after], packages, range, overlays, threads } => {
            let spans = [range.span(&before), range.span(&after)];
            let side = |rev, span| rendered(rev, packages, span, &overlays, threads, stop);
            let (a, b) = (side(before, &spans[0])?, side(after, &spans[1])?);
            bars = Some(range.bars);
            approximate = [&a, &b].iter().zip(&spans).rfind(|(s, _)| !s.exact).map(|(_, span)| span.approximate());
            moved = spans[0].moved(&spans[1]);
            [a, b]
        }
        Sides::Files([a, b]) => [read(&a, stop)?, read(&b, stop)?],
    };
    let reads = [&a.measures, &b.measures];
    let found = match matched(reads, [&a, &b].map(|s| s.sound.seconds()), options) {
        Ok(by) => in_files(by, reads, options, &mut |i, gain| [&a, &b][i].sound.written(gain, stop))?,
        Err(why) => Err(why),
    };
    let (matched, in_file, why) = match found {
        Ok((m, [a, b])) => (Some(m), [Some(a), Some(b)], None),
        Err(why) => (None, [None, None], Some(why.words(names))),
    };
    let left_over = matched.filter(|_| moved.is_none()).and_then(|m| left_over([&a.sound, &b.sound], &m));
    let says = says(reads, names, matched.as_ref(), left_over);
    let [a_side, b_side] = [0, 1].map(|i| reading(reads[i], matched.map(|m| m.gains[i]).zip(in_file[i].as_ref())));
    let compared = Compared { bars, a: a_side, b: b_side, matched, why, says, left_over, approximate, moved };
    Ok(Pair { compared, sounds: [a.sound, b.sound] })
}

/// A side made: what the meter read of it, its sound, and whether that is exactly the song's.
struct Side {
    measures: Measures,
    sound: Sound,
    exact: bool,
}

fn go_on(stop: &AtomicBool) -> Result<()> {
    if stop.load(Ordering::Relaxed) {
        bail!("the compare was stopped");
    }
    Ok(())
}

/// `span` of `rev`, by the render and the meter of `m2 listen`.
fn rendered(
    rev: Arc<Revision>,
    packages: &PackageSet,
    span: &Span,
    overlays: &Option<Overlaid>,
    threads: Threads,
    stop: &AtomicBool,
) -> Result<Side> {
    go_on(stop)?;
    let ask = Ask {
        from: span.from,
        to: span.to,
        preroll: span.from - span.start,
        // The mix alone: no track is measured.
        tracks: Some(vec![]),
        overlays: overlays.clone(),
        picture: false,
        threads,
        stinger: None,
        move_to: None,
    };
    let mut sound = Sound { rate: rev.project.sample_rate(), frames: vec![] };
    let heard = listen::hear_with_mix(rev, packages, &ask, |left, right| {
        go_on(stop)?;
        sound.frames.extend(left.iter().zip(right).map(|(&l, &r)| [l, r].map(number)));
        Ok(())
    })?;
    let mut measures = heard.mix;
    // One a kernel made is silenced before the meter hears it: the render counts those.
    measures.non_finite = measures.non_finite.max(heard.non_finite);
    Ok(Side { measures, sound, exact: heard.exact })
}

/// The file at `path`, as `m2 listen` reads it: a mono one on both sides.
fn read(path: &Path, stop: &AtomicBool) -> Result<Side> {
    go_on(stop)?;
    let asset = m2_runtime::decode::load(path)?;
    let (measures, _) = listen::measure(&asset, false);
    let channels = asset.floats();
    let left = channels.first().map_or(&[][..], Vec::as_slice);
    let right = channels.get(1).map_or(left, Vec::as_slice);
    let frames = left.iter().zip(right).map(|(&l, &r)| [l, r].map(number)).collect();
    Ok(Side { measures, sound: Sound { rate: asset.sample_rate.round() as u32, frames }, exact: true })
}

/// A sample, or 0 for one that isn't a number, as the meter reads it.
fn number(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

/// A side's numbers: `own`, and with its gain what its file reads.
fn reading(own: &Measures, file: Option<(f64, &Measures)>) -> Reading {
    // The peak is its own and the gain, to the last bit, where rounding is all the file adds.
    let peak = |g: f64, read: Option<f64>| {
        let turned = own.true_peak.map(|p| p + g);
        if turned.zip(read).is_some_and(|(t, r)| (t - r).abs() < 1e-3) { turned } else { read }
    };
    Reading {
        own: own.level(),
        gain: file.map(|(g, _)| g),
        matched: file.map(|(g, m)| Level { true_peak: peak(g, m.true_peak), ..m.level() }),
    }
}

/// [`Compared::says`].
fn says(sides: [&Measures; 2], names: [&str; 2], matched: Option<&Match>, left_over: Option<f64>) -> Vec<String> {
    let mut says = vec![];
    if let Some(m) = matched {
        let louder = m.gains[0] - m.gains[1];
        if m.same {
            says.push("Same loudness".to_string());
        } else if left_over.is_some_and(|l| l < ONLY_VOLUME) {
            says.push(format!("Only {}: {:.1} dB", if louder > 0.0 { "louder" } else { "quieter" }, louder.abs()));
        }
        if m.short {
            says.push("Short: a rough match".to_string());
        }
    }
    for (side, name) in sides.iter().zip(names).filter(|(s, _)| s.clipped > 0) {
        says.push(format!("{name} has {} samples over 0 dBFS: played as it is, it clips", side.clipped));
    }
    says
}

/// A level in JSON: to a tenth of a dB, as `m2 listen --json` gives one.
fn tenth<S: Serializer>(x: &f64, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64((x * 10.0).round() / 10.0)
}

fn tenths<S: Serializer>(x: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match x {
        Some(x) => tenth(x, s),
        None => s.serialize_none(),
    }
}

// ---------------------------------------------------------------- a blind order, and the ticket

/// Which side comes first and which second, each order as likely as the other: `[1, 0]` is the
/// second side first. `source` fills its bytes with random ones: the operating system's, or a
/// test's own. A source that fails gives no order, never a usual one.
pub fn order<E>(source: impl FnOnce(&mut [u8]) -> Result<(), E>) -> Result<[usize; 2], E> {
    let mut byte = [0];
    source(&mut byte)?;
    let first = (byte[0] & 1) as usize;
    Ok([first, 1 - first])
}

/// What a measurement was made for. Measuring takes seconds, and in that time the pill may close,
/// the loop move or another change land; an old number must never touch new sound (the design
/// note's "An old number can never touch new sound").
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    /// This opening of the pill, by a number used once: closing and opening it again on the same
    /// pair is another. A flip isn't an opening.
    pub opening: u64,
    /// Both sides, by [`Revision::content`]: their revision numbers don't tell two apart, as a
    /// Before or a candidate has the numbers of the revision it was made from.
    pub sides: [Sha; 2],
    /// The bars measured.
    pub range: Range,
    /// The tracks muted and soloed, by key.
    pub mute: BTreeSet<String>,
    pub solo: BTreeSet<String>,
}

/// Whether a result made for `made_for` may be used while `open` is what is compared: only when it
/// is the same in every part. None: nothing is compared now, and nothing may be used. Ask at the
/// moment of use, on the thread that opens and closes what is compared.
pub fn may_use(made_for: &Ticket, open: Option<&Ticket>) -> bool {
    open == Some(made_for)
}

#[cfg(test)]
#[path = "compare_tests.rs"]
mod tests;
