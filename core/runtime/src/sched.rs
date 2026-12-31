//! Notes-lane schedulers (RENDER-12, RENDER-26a): each block, a scheduler fills its lane's
//! event buffer from the transport, and it owns the notes it has turned on and not yet off.
//!
//! A lane's notes are prepared off the audio thread ([`NotesData`]): in samples, in the order
//! today's renders play them, each named by its `(clip, pitch, start beat)`. A jump ends every
//! sounding note and seeks the cursor; notes already sounding at the target are not chased
//! (RENDER-11). A swap ([`NoteScheduler::swap`]) keeps the sounding notes the new data still
//! has, reschedules their offs, and ends the rest.
//!
//! A scheduler also holds the notes played on its lane live (MON-7): audition today. They aren't
//! in the data. Each is sent at a block's first frame, and ends only by its Off, its source's
//! release or a panic: a jump or a swap never touches them.
//!
//! It sends each note's bend too (RENDER-44): an event for each of its segments that starts while the
//! note sounds, and after a swap what changed of it.
//!
//! And its lane's pitch wheel and mod wheel, as live input last set them (RENDER-14, D8 of track
//! pm), and its sustain pedal (RENDER-35): one slot each, the latest wins, sent at the next block's
//! first frame before the notes. A source's release or a panic puts back at rest what it moved; a
//! new plan's consumers hear them again at its first block. A seek or a Stop lets the pedal up
//! (RENDER-36).

use std::sync::Arc;

use m2_song::{ClipId, ControlLane, Note, NoteClip, TempoMap};

use crate::bend::{Bend, Laid};
use crate::event::{Event, Events, Expression};
use crate::transport::{Jump, Run, Runs};

/// The clip a note comes from: its id, or for a clip without a valid one, its start beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipKey {
    Id([u8; 16], u8),
    Start(u64),
    /// A feed's note (FEED-2): no clip, its own data.
    Feed,
}

impl ClipKey {
    fn of(clip: &NoteClip) -> ClipKey {
        match clip.id.as_deref().filter(|id| ClipId::valid(id)) {
            Some(id) => {
                let mut b = [0; 16];
                b[..id.len()].copy_from_slice(id.as_bytes());
                ClipKey::Id(b, id.len() as u8)
            }
            // `-0` is `0`, as its file is saved (FMT-8a).
            None => ClipKey::Start((clip.start + 0.0).to_bits()),
        }
    }
}

/// A note's identity across edits: its clip, pitch and absolute start beat (as bits). Moving a
/// clip moves its notes' start beats, so they end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteKey {
    pub clip: ClipKey,
    pub pitch: u64,
    pub start: u64,
}

#[derive(Clone, Copy, Debug)]
struct SchedNote {
    start: u64,
    end: u64,
    end_beat: f64,
    pitch: f32,
    velocity: f32,
    key: NoteKey,
    /// Its place among the notes with the same key (usually 0).
    ord: u16,
    /// Its bend's events among its data's, from the first to past the last (RENDER-44): none for a
    /// note without a bend.
    bends: (u32, u32),
}

/// What a scheduler must hold: the most notes sounding at once, the most that start in any 128
/// frames, and its bends' events: two for each bent note of the most sounding at once, as a swap may
/// send a jump and a segment for each, and the most that fall in any 128 frames (RENDER-44).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    pub sounding: usize,
    pub ons: usize,
    pub bends: usize,
}

impl Caps {
    /// Room every scheduler has at least, so most edits swap in place.
    pub const FLOOR: Caps = Caps { sounding: 256, ons: 128, bends: 64 };

    pub fn max(self, o: Caps) -> Caps {
        Caps { sounding: self.sounding.max(o.sounding), ons: self.ons.max(o.ons), bends: self.bends.max(o.bends) }
    }

    /// These and a feed's room (FEED-2): what a notes lane's buffer can hold, and so what each of
    /// its consumers is sized for (ABI-8, RENDER-42).
    pub fn with_feed(self) -> Caps {
        Caps { sounding: self.sounding + FEED.sounding, ons: self.ons + FEED.ons, bends: self.bends + FEED.bends }
    }

    /// Whether data that needs `needs` fits these.
    pub fn fits(&self, needs: Caps) -> bool {
        needs.sounding <= self.sounding && needs.ons <= self.ons && needs.bends <= self.bends
    }

    /// Events one block can hold: an Off for every sounding note, two runs of Ons, each with its
    /// Off, and the bends of two runs with those a swap sends again or puts back at 0.
    pub fn events(&self) -> usize {
        self.sounding + 4 * self.ons + 3 * self.bends + 8
    }
}

/// A note as a lane plays it, for what must know that without playing it: the web export's reach
/// (WEB-55).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedNote {
    /// As written.
    pub pitch: f32,
    pub velocity: f32,
    /// The frames from its On to its Off.
    pub held: u64,
    /// What its bend adds to its pitch as it starts, in semitones, and the most until it is let go
    /// (RENDER-44).
    pub bend: f32,
    pub highest: f32,
}

/// A notes lane, ready for the audio thread.
#[derive(Debug, Default)]
pub struct NotesData {
    /// By start, as today's renders order them.
    notes: Vec<SchedNote>,
    /// Indexes of `notes` by key, then end, velocity and index: a total order.
    by_key: Vec<u32>,
    /// What its notes' bends send, each note's together and in order, in the frames its notes are in.
    bends: Vec<Bend>,
    needs: Caps,
    /// Its clips in their file's order, each by its key, with the frames where it starts and ends:
    /// a stinger's takes (GAME-14).
    clips: Vec<(ClipKey, u64, u64)>,
}

impl NotesData {
    /// The notes of `clips` at `rate` in `tempo`: the same notes, in the same order and with the
    /// same samples, as today's offline renders (`m2_song::lane::notes`).
    pub fn build(clips: &[NoteClip], tempo: &TempoMap, rate: f64) -> NotesData {
        let at = |beat: f64| (tempo.seconds_at(beat) * rate).round().max(0.0) as u64;
        let mut bends = vec![];
        let notes: Vec<SchedNote> = m2_song::lane::notes_keyed(clips)
            .into_iter()
            .map(|(n, c, i)| {
                let (start, end) = (at(n.start), at(n.end));
                // A note its clip's edge hides the start of plays its bend from part-way along.
                let zero = clips[c].start + clips[c].notes[i].start;
                let laid = Laid { zero, beat: n.start, start, end };
                SchedNote {
                    start,
                    end,
                    end_beat: n.end,
                    pitch: n.pitch as f32,
                    velocity: n.velocity as f32,
                    key: NoteKey { clip: ClipKey::of(&clips[c]), pitch: n.pitch.to_bits(), start: n.start.to_bits() },
                    ord: 0,
                    bends: lay(&clips[c].notes[i].bend, &laid, tempo, rate, &mut bends),
                }
            })
            .filter(|n| n.end > n.start)
            .collect();
        let takes = clips.iter().map(|c| (ClipKey::of(c), at(c.start), at(c.start + c.length))).collect();
        NotesData { clips: takes, ..NotesData::from_notes(notes, bends) }
    }

    fn from_notes(mut notes: Vec<SchedNote>, bends: Vec<Bend>) -> NotesData {
        let mut by_key: Vec<u32> = (0..notes.len() as u32).collect();
        by_key.sort_unstable_by(|&a, &b| {
            let (x, y) = (&notes[a as usize], &notes[b as usize]);
            x.key.cmp(&y.key).then(x.end.cmp(&y.end)).then(x.velocity.to_bits().cmp(&y.velocity.to_bits())).then(a.cmp(&b))
        });
        for k in 1..by_key.len() {
            let (prev, i) = (by_key[k - 1] as usize, by_key[k] as usize);
            if notes[prev].key == notes[i].key {
                notes[i].ord = notes[prev].ord.saturating_add(1);
            }
        }
        let mut bent: Vec<u64> = bends.iter().map(|b| b.start).collect();
        bent.sort_unstable();
        let needs = Caps {
            sounding: at_once(notes.iter()),
            ons: in_a_block(notes.iter().map(|n| n.start)),
            bends: 2 * at_once(notes.iter().filter(|n| n.bends.0 < n.bends.1)) + in_a_block(bent.into_iter()),
        };
        NotesData { notes, by_key, bends, needs, clips: vec![] }
    }

    pub fn empty() -> NotesData {
        NotesData::default()
    }

    /// A feed's notes (FEED-2), `start` in song beats, at `rate` in `tempo`: each keyed by its pitch
    /// and start, as a clip's are, in the order a lane's would play them.
    pub fn feed(notes: &[Note], tempo: &TempoMap, rate: f64) -> NotesData {
        let at = |beat: f64| (tempo.seconds_at(beat) * rate).round().max(0.0) as u64;
        let mut bends = vec![];
        let mut notes: Vec<SchedNote> = notes
            .iter()
            .filter(|n| n.length > 0.0 && n.start >= 0.0)
            .map(|n| {
                let (start, end) = (at(n.start), at(n.start + n.length));
                SchedNote {
                    start,
                    end,
                    end_beat: n.start + n.length,
                    pitch: n.pitch as f32,
                    velocity: n.velocity.clamp(0.0, 1.0) as f32,
                    key: NoteKey { clip: ClipKey::Feed, pitch: n.pitch.to_bits(), start: n.start.to_bits() },
                    ord: 0,
                    bends: lay(&n.bend, &Laid { zero: n.start, beat: n.start, start, end }, tempo, rate, &mut bends),
                }
            })
            .filter(|n| n.end > n.start)
            .collect();
        notes.sort_by(|a, b| a.start.cmp(&b.start).then(a.pitch.total_cmp(&b.pitch)).then(a.end.cmp(&b.end)));
        NotesData::from_notes(notes, bends)
    }

    pub fn needs(&self) -> Caps {
        self.needs
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// Its notes as they play, by start: what the scheduler sends for each, its bend's segments among
    /// it, so a bend is on the same samples here as in the sound (RENDER-44).
    pub fn played(&self) -> impl Iterator<Item = PlayedNote> + '_ {
        self.notes.iter().map(|n| {
            let bends = &self.bends[n.bends.0 as usize..n.bends.1 as usize];
            // The last that starts with the note: a line on its way comes after a jump to where it leaves.
            let bend = bends.iter().take_while(|b| b.start == n.start).last().map_or(0.0, |b| b.at(n.start));
            // A line's highest is at one of its ends, and where the note's Off stops it.
            let highest = bends.iter().map(|b| b.at(n.end.min(b.start + b.len as u64))).fold(bend, f32::max);
            PlayedNote { pitch: n.pitch, velocity: n.velocity, held: n.end - n.start, bend, highest }
        })
    }

    /// The notes whose key is `key`, in `by_key` order. Never allocates.
    fn group(&self, key: &NoteKey) -> &[u32] {
        let lo = self.by_key.partition_point(|&i| self.notes[i as usize].key < *key);
        let hi = lo + self.by_key[lo..].partition_point(|&i| self.notes[i as usize].key == *key);
        &self.by_key[lo..hi]
    }

    /// The first note that starts at or after transport frame `at`.
    fn seek(&self, at: u64) -> usize {
        self.notes.partition_point(|n| n.start < at)
    }
}

/// Lay the bend `points` (FMT-26) of a note: what it sends goes to the end of `bends`. Its place there.
fn lay(points: &[(f64, f64)], laid: &Laid, tempo: &TempoMap, rate: f64, bends: &mut Vec<Bend>) -> (u32, u32) {
    let from = bends.len() as u32;
    crate::bend::segments(points, laid, tempo, rate, bends);
    (from, bends.len() as u32)
}

/// The most of `notes` sounding at once: an end and a start at one frame don't overlap.
fn at_once<'a>(notes: impl Iterator<Item = &'a SchedNote>) -> usize {
    let mut edges: Vec<(u64, i8)> = notes.flat_map(|n| [(n.start, 1), (n.end, -1)]).collect();
    edges.sort_unstable();
    let (mut now, mut most) = (0i64, 0i64);
    for (_, d) in edges {
        now += d as i64;
        most = most.max(now);
    }
    most as usize
}

/// The most of `frames`, in order, in any 128 frames.
fn in_a_block(frames: impl Iterator<Item = u64> + Clone) -> usize {
    let (mut most, mut now, mut oldest) = (0, 0, frames.clone().peekable());
    for f in frames {
        now += 1;
        while oldest.next_if(|o| o + crate::BLOCK as u64 <= f).is_some() {
            now -= 1;
        }
        most = most.max(now);
    }
    most
}

/// New data for one lane, built off the audio thread (RENDER-26). `SwapLane` carries notes and
/// control data; an audio lane's new renders come only in an activation, which crossfades them.
#[derive(Clone, Debug)]
pub enum LaneSwap {
    Notes(Arc<NotesData>),
    /// A notes lane's feed half (FEED-2).
    Feed(Arc<NotesData>),
    Control(Arc<ControlLane>),
    Audio(Arc<crate::audio::AudioLane>),
}

/// A note the scheduler turned on and hasn't turned off.
#[derive(Clone, Copy, Debug)]
struct Sounding {
    id: u32,
    end: u64,
    end_beat: f64,
    key: NoteKey,
    ord: u16,
    bending: Bending,
}

/// A stinger's note sounding (GAME-14): the frames from the next block line to its Off, by the
/// engine's clock; and for its bend, which note of the data it is and the frame of the data that
/// line is at.
#[derive(Clone, Copy, Debug)]
struct Over {
    id: u32,
    left: u64,
    key: NoteKey,
    ord: u16,
    start: u64,
    at: u64,
    bending: Bending,
}

/// How far a sounding note is through its bend (RENDER-44): its events still to send, by their places
/// in the data, and the line the last one sent put its pitch on, as the data has it, by the
/// scheduler's clock.
#[derive(Clone, Copy, Debug, Default)]
struct Bending {
    next: u32,
    end: u32,
    on: Bend,
}

/// Where a block's first frame is: in the frames of the data being played, below 0 where the block
/// starts before them, and by the scheduler's clock.
#[derive(Clone, Copy)]
struct Origin {
    data: i64,
    clock: u64,
}

impl Bending {
    fn of(n: &SchedNote) -> Bending {
        Bending { next: n.bends.0, end: n.bends.1, on: Bend::default() }
    }

    /// Send note `id`'s bend events before the data's frame `until`, from the first not sent yet.
    fn send(&mut self, bends: &[Bend], id: u32, until: u64, zero: Origin, events: &mut Events) {
        while self.next < self.end && bends[self.next as usize].start < until {
            let b = bends[self.next as usize];
            self.next += 1;
            let frame = (b.start as i64 - zero.data) as u32;
            events.push(Event::NoteExpression { frame, id, kind: Expression::Pitch, value: b.to, length: b.len });
            self.on = Bend { start: zero.clock + frame as u64, ..b };
        }
    }

    /// Note `id` goes on, at the block's frame `frame`, as `n` of new data (RENDER-26a). A bend that is
    /// the same there sends nothing: the same line, as far along it, or a rest at the same place.
    /// Another goes to its value there and on along its line; one taken off goes to 0. Its events from
    /// there on are still to send.
    fn meet(&mut self, bends: &[Bend], n: &SchedNote, id: u32, frame: u32, zero: Origin, events: &mut Events) {
        let now = (zero.data + frame as i64) as u64;
        let (first, end) = n.bends;
        let mine = &bends[first as usize..end as usize];
        let past = mine.partition_point(|b| b.start < now);
        (self.next, self.end) = (first + past as u32, end);
        let is = past.checked_sub(1).map(|i| mine[i]).unwrap_or_default();
        let (clock, gone) = (zero.clock + frame as u64, now.wrapping_sub(is.start));
        let same = match (is.moving(now), self.on.moving(clock)) {
            (true, true) => (is.from, is.to, is.len, gone) == (self.on.from, self.on.to, self.on.len, clock.wrapping_sub(self.on.start)),
            (false, false) => is.to == self.on.to,
            _ => false,
        };
        if same {
            return;
        }
        let mut say = |value, length| {
            events.push(Event::NoteExpression { frame, id, kind: Expression::Pitch, value, length });
        };
        // Its own jump at this frame says where it is.
        if mine.get(past).is_none_or(|b| b.start != now || b.len != 0) {
            say(is.at(now), 0);
        }
        if is.moving(now) {
            say(is.to, is.len - gone as u32);
        }
        self.on = Bend { start: clock.wrapping_sub(gone), ..is };
    }
}

/// The room a scheduler has for its feed (FEED-2), beside its clips': a feed that needs more is
/// refused.
pub const FEED: Caps = Caps { sounding: 128, ons: 64, bends: 32 };

/// The feed of a scheduler that has none: one for every scheduler, held here, so the audio thread
/// can drop a count of it and never free it (RENDER-28): a scheduler that grows takes the feed of
/// the one it replaces in place of this one.
fn no_feed() -> Arc<NotesData> {
    static NONE: std::sync::OnceLock<Arc<NotesData>> = std::sync::OnceLock::new();
    NONE.get_or_init(|| Arc::new(NotesData::empty())).clone()
}

/// Live notes one lane holds at once (MON-7): more than two hands, few enough to scan each block.
pub const LIVE: usize = 16;
/// Its table's room: as many again let go whose Offs wait for the next block, so a key let go and
/// another struck at one block line never refuse each other. Each sends at most one event a block,
/// and a consumer holds no more of them.
pub const LIVE_ROOM: usize = 2 * LIVE;

/// A note played on a lane live, not from its data (MON-7): audition, a MIDI keyboard. Each
/// belongs to a source (a window, a keyboard), which names its own notes by handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LiveEv {
    On {
        source: u32,
        handle: u32,
        pitch: f32,
        velocity: f32,
    },
    Off {
        source: u32,
        handle: u32,
    },
    /// Every note of the source, on every lane, and the wheels it moved back at rest.
    Release {
        source: u32,
    },
    /// A wheel of the lane (RENDER-14's `Midi`, D8): pitch bend, the mod wheel (CC 1) or reset all
    /// controllers (CC 121), on any channel; [`is_wheel`] says which bytes are one.
    Midi {
        source: u32,
        bytes: [u8; 3],
    },
}

/// The controllers a lane keeps, its "wheels": the pitch wheel, the mod wheel and the sustain pedal
/// (RENDER-35).
pub const WHEELS: usize = 3;
/// The events a block's controllers may take: one for each wheel, and the pedal let up by a seek or
/// a Stop (RENDER-36). A buffer has this much more room.
pub const WHEEL_EVENTS: usize = WHEELS + 1;

/// The pedal's slot among the wheels.
pub(crate) const PEDAL: usize = 2;

/// Whether `bytes` is a wheel a lane keeps (D8, RENDER-35): pitch bend, CC 1, CC 64 (the sustain
/// pedal) or CC 121, on any channel, with 7-bit data.
pub fn is_wheel([status, d1, d2]: [u8; 3]) -> bool {
    (d1 | d2) < 0x80 && (status & 0xF0 == 0xE0 || (status & 0xF0 == 0xB0 && matches!(d1, 1 | 64 | 121)))
}

/// A wheel as live input last set it, and the source that did: its raw value (pitch bend's 14 bits,
/// centred at 8192; the mod wheel's and the pedal's 7, at rest at 0). A note effect's guard keeps
/// the wheels its kernel passed the same way (RENDER-42).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wheel {
    value: u16,
    rest: u16,
    source: u32,
    /// Moved: sent at the next block.
    send: bool,
}

impl Wheel {
    pub(crate) const AT_REST: [Wheel; WHEELS] = [
        Wheel { value: 8192, rest: 8192, source: 0, send: false },
        Wheel { value: 0, rest: 0, source: 0, send: false },
        Wheel { value: 0, rest: 0, source: 0, send: false },
    ];

    fn set(&mut self, source: u32, value: u16, send: bool) {
        (self.value, self.source, self.send) = (value, source, send);
    }

    pub(crate) fn moved(&self) -> bool {
        self.value != self.rest
    }

    /// Sent again at the next block, when it is away from rest.
    pub(crate) fn again(&mut self) {
        self.send |= self.moved();
    }

    /// Back at rest, which the next block says when it was away (a reset).
    pub(crate) fn rest_later(&mut self) {
        (self.send, self.value) = (self.moved(), self.rest);
    }

    /// Back at rest now, when it was away: the event wheel `k` sends to say so.
    pub(crate) fn let_go(&mut self, k: usize) -> Option<[u8; 3]> {
        self.moved().then(|| {
            (self.value, self.send) = (self.rest, false);
            self.bytes(k)
        })
    }

    /// The event wheel `k` sends at a block's first frame, when it waits to be sent.
    pub(crate) fn take_send(&mut self, k: usize) -> Option<[u8; 3]> {
        std::mem::take(&mut self.send).then(|| self.bytes(k))
    }

    /// The event wheel `k` sends: on channel 1, as a lane's notes are (D8: every channel).
    fn bytes(&self, k: usize) -> [u8; 3] {
        match k {
            0 => [0xE0, (self.value & 0x7F) as u8, (self.value >> 7) as u8],
            PEDAL => [0xB0, 64, self.value as u8],
            _ => [0xB0, 1, self.value as u8],
        }
    }
}

/// Turn `wheels` as `bytes`, a wheel ([`is_wheel`]), says, for `source`; each one moved is sent at
/// the next block when `send`.
pub(crate) fn turn(wheels: &mut [Wheel; WHEELS], source: u32, [status, d1, d2]: [u8; 3], send: bool) {
    match (status & 0xF0, d1) {
        (0xE0, _) => wheels[0].set(source, u16::from(d1) | u16::from(d2) << 7, send),
        (0xB0, 1) => wheels[1].set(source, u16::from(d2), send),
        (0xB0, 64) => wheels[PEDAL].set(source, u16::from(d2), send),
        (0xB0, 121) => wheels.iter_mut().for_each(|w| w.set(source, w.rest, send)),
        _ => debug_assert!(false, "not a wheel: `Renderer::live` and the guard refuse it"),
    }
}

/// A live note the scheduler holds, from its On until its Off is sent.
#[derive(Clone, Copy, Debug)]
struct LiveNote {
    source: u32,
    handle: u32,
    id: u32,
    pitch: f32,
    velocity: f32,
    /// Its On waits for the next block.
    on: bool,
    /// It was let go: its Off waits for the next block.
    off: bool,
}

pub struct NoteScheduler {
    data: Arc<NotesData>,
    /// The next note to turn on.
    cursor: usize,
    sounding: Vec<Sounding>,
    /// New data arrived: match the sounding notes to it in the next block.
    swapped: bool,
    events: Events,
    caps: Caps,
    /// Notes played live (MON-7). Boxed: a lane slot stays small.
    live: Box<[Option<LiveNote>; LIVE_ROOM]>,
    /// The pitch wheel, the mod wheel and the pedal, as live input last set them. Boxed as the notes are.
    wheels: Box<[Wheel; WHEELS]>,
    /// Its feed's notes (FEED-2), in [`FEED`]'s room, and the next of them to turn on.
    feed: Arc<NotesData>,
    feed_cursor: usize,
    /// A new feed arrived: match the sounding feed notes to it in the next block.
    feed_swapped: bool,
    /// A stinger track's lane (GAME-13): the transport plays none of its notes.
    stinger: bool,
    /// Its stinger, playing or waiting (GAME-14), and its notes sounding: by the engine's clock, not
    /// the transport's.
    phrase: Option<Phrase>,
    over: Vec<Over>,
    /// A Stop came: what the stinger sounds ends at the next block's first frame.
    over_ends: bool,
    /// The frames it has run: what its notes' bends are timed by (RENDER-44), as a tempo change moves
    /// the transport's frames under a note that sounds.
    clock: u64,
}

/// A stinger (GAME-14): the frames of it played before the next block (below 0 while it waits for
/// its line), the next of its lane's notes to look at, and its take: the clip whose notes it plays,
/// by its place among the data's clips (new data ends it, so the place holds). Small, so a lane's
/// slot stays small.
#[derive(Clone, Copy, Debug)]
struct Phrase {
    done: i64,
    cursor: usize,
    clip: u32,
}

impl NoteScheduler {
    /// A scheduler with room for `data` and at least [`Caps::FLOOR`], and for live notes.
    pub fn new(data: Arc<NotesData>) -> NoteScheduler {
        let caps = data.needs.max(Caps::FLOOR);
        NoteScheduler {
            data,
            cursor: 0,
            sounding: Vec::with_capacity(caps.sounding + FEED.sounding),
            swapped: false,
            events: Events::with_capacity(caps.with_feed().events() + LIVE_ROOM + WHEEL_EVENTS),
            caps,
            live: Box::new([None; LIVE_ROOM]),
            wheels: Box::new(Wheel::AT_REST),
            feed: no_feed(),
            feed_cursor: 0,
            feed_swapped: false,
            stinger: false,
            phrase: None,
            over: Vec::with_capacity(caps.sounding),
            over_ends: false,
            clock: 0,
        }
    }

    /// Whether the lane is a stinger track's (GAME-13): the transport plays none of its notes, and
    /// a stinger plays them all. Set by each plan.
    pub fn set_stinger(&mut self, on: bool) {
        self.stinger = on;
    }

    pub fn is_stinger(&self) -> bool {
        self.stinger
    }

    /// Play take `clip`, the lane's clip at that place in its file, as a stinger (GAME-14), from
    /// `wait` frames after the next block line: its notes alone, timed from its start, by the
    /// engine's clock; what plays or waits of another ends where this one starts. Only on a stinger
    /// track's lane, and a clip it has. Never allocates.
    pub fn stinger(&mut self, wait: u64, clip: usize) {
        let Some(&(_, from, _)) = self.data.clips.get(clip).filter(|_| self.stinger) else { return };
        self.phrase = Some(Phrase { done: -(wait as i64), cursor: self.data.seek(from), clip: clip as u32 });
    }

    /// A Stop (GAME-14): a stinger waiting is gone, and what one sounds ends at the next block's
    /// first frame.
    pub fn stop_stinger(&mut self) {
        self.phrase = None;
        self.over_ends = !self.over.is_empty();
    }

    /// Whether a stinger waits or sounds: the engine doesn't idle then.
    pub fn stinger_held(&self) -> bool {
        self.phrase.is_some() || !self.over.is_empty()
    }

    pub fn caps(&self) -> Caps {
        self.caps
    }

    pub fn events(&self) -> &Events {
        &self.events
    }

    /// Notes turned on and not yet off.
    pub fn held(&self) -> usize {
        self.sounding.len()
    }

    /// Whether note `id` is sounding: one of its data's, or one played live.
    pub fn is_sounding(&self, id: u32) -> bool {
        self.sounding.iter().any(|s| s.id == id) || self.live.iter().flatten().any(|n| n.id == id)
    }

    /// Live notes held: struck, and their Off not yet sent (MON-7).
    pub fn live_held(&self) -> usize {
        self.live.iter().flatten().count()
    }

    /// Whether a wheel is away from rest: the bend off centre, or the mod wheel or the pedal above 0.
    pub fn wheels_moved(&self) -> bool {
        self.wheels.iter().any(Wheel::moved)
    }

    /// The wheels away from rest are sent again at the next block: a new plan's consumers hear
    /// them, and those that kept them hear what they have.
    pub(crate) fn resend_wheels(&mut self) {
        self.wheels.iter_mut().for_each(Wheel::again);
    }

    /// Take a live note's On or Off, or its source's release (MON-7), sent at the next block's
    /// first frame. A struck note takes the id `next` holds: the engine's, so a live note's id never
    /// meets a scheduled one's. A key struck again before its Off ends first. With [`LIVE`] notes
    /// held, an On is refused and counted with the dropped Ons. Never allocates.
    pub(crate) fn live(&mut self, ev: LiveEv, next: &mut u32) {
        match ev {
            LiveEv::On { source, handle, pitch, velocity } => {
                self.end_live(|n| n.source == source && n.handle == handle);
                let held = self.live.iter().flatten().filter(|n| !n.off).count();
                match self.live.iter_mut().find(|n| n.is_none()).filter(|_| held < LIVE) {
                    Some(free) => {
                        // A key played live: its id has the live bit (RENDER-14).
                        let id = crate::event::take_id(next) | crate::event::LIVE_BIT;
                        *free = Some(LiveNote { source, handle, id, pitch, velocity, on: true, off: false });
                    }
                    None => self.events.drop_on(),
                }
            }
            LiveEv::Off { source, handle } => self.end_live(|n| n.source == source && n.handle == handle),
            LiveEv::Release { source } => {
                self.end_live(|n| n.source == source);
                for w in self.wheels.iter_mut().filter(|w| w.source == source && w.moved()) {
                    w.set(source, w.rest, true);
                }
            }
            LiveEv::Midi { source, bytes } => turn(&mut self.wheels, source, bytes, true),
        }
    }

    /// Let go of the live notes `which` picks.
    fn end_live(&mut self, which: impl Fn(&LiveNote) -> bool) {
        for n in self.live.iter_mut().flatten().filter(|n| !n.off && which(n)) {
            n.off = true;
        }
    }

    /// This block's live events, at its first frame: each wheel moved since the last block, the On
    /// of each note struck since then, and the Off of each let go. One struck and let go since then sends its On now and its
    /// Off at the next block: at one frame an Off sorts first, and would leave the note on.
    fn send_live(&mut self) {
        let Self { live, events, wheels, .. } = self;
        for (k, w) in wheels.iter_mut().enumerate() {
            if let Some(bytes) = w.take_send(k) {
                events.push(Event::Midi { frame: 0, bytes });
            }
        }
        for slot in live.iter_mut() {
            let Some(n) = slot else { continue };
            if n.on {
                n.on = false;
                events.push(Event::On { frame: 0, id: n.id, pitch: n.pitch, velocity: n.velocity, from_pitch: None });
            } else if n.off {
                events.push(Event::Off { frame: 0, id: n.id, velocity: 0.0 });
                *slot = None;
            }
        }
    }

    /// The pitch and velocity of note `id` while it sounds, as its data has them now: what starts
    /// it again in a plugin an export borrowed (RENDER-1). Never allocates.
    pub(crate) fn sounding_note(&self, id: u32) -> Option<(f32, f32)> {
        if let Some(n) = self.live.iter().flatten().find(|n| n.id == id) {
            return Some((n.pitch, n.velocity));
        }
        let s = self.sounding.iter().find(|s| s.id == id)?;
        let data = if s.key.clip == ClipKey::Feed { &self.feed } else { &self.data };
        let i = *data.group(&s.key).get(s.ord as usize)?;
        let n = &data.notes[i as usize];
        Some((n.pitch, n.velocity))
    }

    /// Take over the notes `small` turned on and hasn't turned off, with their ids: this scheduler
    /// replaces it on its lane at an activation, sized for data that outgrew it (RENDER-26a). At its
    /// first block they are matched against this scheduler's data as a swap's are. Its live notes
    /// come as they are (MON-7). Never allocates: it is the bigger of the two.
    pub(crate) fn take_state(&mut self, small: &NoteScheduler) {
        *self.live = *small.live;
        *self.wheels = *small.wheels;
        // Its feed too (FEED-2): a count taken, nothing allocated; `small` leaves off the audio
        // thread with its own.
        self.feed = small.feed.clone();
        self.feed_swapped = true;
        (self.phrase, self.over_ends, self.clock) = (small.phrase, small.over_ends, small.clock);
        for &o in &small.over {
            if self.over.len() < self.caps.sounding {
                self.over.push(o);
            }
        }
        for s in &small.sounding {
            if self.sounding.len() == self.sounding.capacity() {
                debug_assert!(false, "a grown scheduler has less room than the one it replaces");
                break;
            }
            self.sounding.push(*s);
        }
        self.swapped = true;
    }

    /// Play `data` from the next block on. Returns the data replaced, to retire off the audio
    /// thread, or `data` itself when it needs more room than this scheduler has.
    pub fn swap(&mut self, data: Arc<NotesData>) -> Result<Arc<NotesData>, Arc<NotesData>> {
        if !self.caps.fits(data.needs) {
            return Err(data);
        }
        self.swapped = true;
        Ok(std::mem::replace(&mut self.data, data))
    }

    /// Play `data` as its feed from the next block on (FEED-2). Returns the feed replaced, to retire
    /// off the audio thread, or `data` itself when it needs more room than [`FEED`].
    pub fn swap_feed(&mut self, data: Arc<NotesData>) -> Result<Arc<NotesData>, Arc<NotesData>> {
        if !FEED.fits(data.needs) {
            return Err(data);
        }
        self.feed_swapped = true;
        Ok(std::mem::replace(&mut self.feed, data))
    }

    /// Back to the state after building, without Offs: the voices they would reach were reset.
    /// Live notes end too (a panic, A10). Ids are the engine's, so none is reused. A wheel away
    /// from rest goes back, and says so at the next block: a plugin may keep it through a reset.
    pub fn reset(&mut self) {
        self.phrase = None;
        self.over.clear();
        self.over_ends = false;
        self.cursor = 0;
        self.feed_cursor = 0;
        self.sounding.clear();
        *self.live = [None; LIVE_ROOM];
        self.wheels.iter_mut().for_each(Wheel::rest_later);
        self.swapped = false;
        self.feed_swapped = false;
        self.events.clear();
    }

    /// Fill this block's events for `runs`, giving each note it starts the id `next` holds and
    /// counting it on: the engine's, so ids never repeat across lanes or plans (RENDER-26a). Live
    /// notes come first, at frame 0, whether the transport moves or not; a jump never ends them
    /// (MON-7). Never allocates.
    pub fn run(&mut self, runs: &Runs, next: &mut u32) {
        let swapped = self.swapped;
        self.events.clear();
        self.send_live();
        for (i, run) in runs.as_slice().iter().enumerate() {
            if run.jump != Jump::None {
                // RENDER-9: a jump ends every sounding note, and the cursor seeks. A plan's first
                // block with no other jump (Enter) ends nothing: the scheduler moved into it with
                // the notes its consumers hold, which go on.
                if run.jump != Jump::Enter {
                    for s in self.sounding.drain(..) {
                        self.events.push(Event::Off { frame: run.off, id: s.id, velocity: 0.0 });
                    }
                }
                // RENDER-36: a seek or a Stop lets the pedal up, there, before the Offs.
                if let Some(bytes) = matches!(run.jump, Jump::Seek | Jump::Stop).then(|| self.wheels[PEDAL].let_go(PEDAL)).flatten() {
                    self.events.push(Event::Midi { frame: run.off, bytes });
                }
                self.cursor = self.data.seek(run.at);
                self.feed_cursor = self.feed.seek(run.at);
            }
            if (self.swapped || self.feed_swapped) && i == 0 {
                self.reconcile(run);
                if std::mem::take(&mut self.swapped) {
                    self.cursor = self.data.seek(run.at);
                }
                if std::mem::take(&mut self.feed_swapped) {
                    self.feed_cursor = self.feed.seek(run.at);
                }
            }
            if run.moving {
                self.play(run, next);
            }
        }
        if self.stinger {
            // New notes: the stinger that played the old ones stops starting any.
            if swapped {
                self.phrase = None;
            }
            self.play_stinger(swapped, next);
        }
        self.events.sort();
        self.clock += crate::BLOCK as u64;
    }

    /// This block's stinger notes (GAME-14), by the engine's clock: what sounds ends at its Off,
    /// where a new stinger starts, or at the block's first frame after a Stop; then the notes that
    /// start in the block, each timed from the lane's first clip. A note sounding whose lane was
    /// `swapped` keeps its Off, and its bend is matched to the new data's (RENDER-44): one no longer
    /// there stays where its bend is going. Never allocates.
    fn play_stinger(&mut self, swapped: bool, next: &mut u32) {
        let block = crate::BLOCK as i64;
        let Self { data, phrase, over, over_ends, events, caps, clock, .. } = self;
        let clock = *clock;
        let starts = phrase.filter(|p| p.done <= 0 && p.done > -block).map(|p| (-p.done) as u64);
        let stop = std::mem::take(over_ends);
        over.retain_mut(|o| {
            let end = if stop { 0 } else { starts.map_or(o.left, |s| o.left.min(s)) };
            if swapped && end > 0 {
                match data.group(&o.key).get(o.ord as usize).map(|&i| data.notes[i as usize]) {
                    Some(n) => {
                        (o.start, o.at) = (n.start, n.start + (o.at - o.start));
                        o.bending.meet(&data.bends, &n, o.id, 0, Origin { data: o.at as i64, clock }, events);
                    }
                    None => o.bending.next = o.bending.end,
                }
            }
            let until = o.at + end.min(crate::BLOCK as u64);
            o.bending.send(&data.bends, o.id, until, Origin { data: o.at as i64, clock }, events);
            if end < crate::BLOCK as u64 {
                events.push(Event::Off { frame: end as u32, id: o.id, velocity: 0.0 });
                return false;
            }
            o.left -= crate::BLOCK as u64;
            o.at += crate::BLOCK as u64;
            true
        });
        let Some(p) = phrase else { return };
        let Some(&(key, from, until)) = data.clips.get(p.clip as usize) else {
            *phrase = None;
            return;
        };
        let (lo, hi) = (p.done, p.done + block);
        while p.cursor < data.notes.len() && data.notes[p.cursor].start < until {
            let n = data.notes[p.cursor];
            let rel = n.start as i64 - from as i64;
            if rel >= hi {
                break;
            }
            p.cursor += 1;
            // Another clip's note is no part of this take.
            if n.key.clip != key || rel < lo {
                continue;
            }
            if !events.room(2) || over.len() >= caps.sounding {
                debug_assert!(false, "a stinger is out of room");
                events.drop_on();
                continue;
            }
            let id = crate::event::take_id(next);
            events.push(Event::On { frame: (rel - lo) as u32, id, pitch: n.pitch, velocity: n.velocity, from_pitch: None });
            let end = n.end as i64 - from as i64;
            // The next block line, in the data's frames: past the note's start, so never below 0.
            let at = (from as i64 + hi) as u64;
            let mut bending = Bending::of(&n);
            bending.send(&data.bends, id, n.end.min(at), Origin { data: from as i64 + lo, clock }, events);
            if end < hi {
                events.push(Event::Off { frame: (end - lo) as u32, id, velocity: 0.0 });
            } else {
                over.push(Over { id, left: (end - hi) as u64, key: n.key, ord: n.ord, start: n.start, at, bending });
            }
        }
        p.done = hi;
        if p.cursor >= data.notes.len() || data.notes[p.cursor].start >= until {
            *phrase = None;
        }
    }

    /// RENDER-26a: a sounding note the new data no longer has, or whose new end is at or before
    /// the transport, ends now; one whose end moved is rescheduled. Equal keys are matched by
    /// their place among equals.
    /// A feed's notes are matched against the feed, a clip's against the lane's data, each only when
    /// it was swapped (FEED-2). Its bend goes on as the new data has it (RENDER-44).
    fn reconcile(&mut self, run: &Run) {
        let Self { data, feed, sounding, events, swapped, feed_swapped, clock, .. } = self;
        let zero = Origin { data: run.at as i64 - run.off as i64, clock: *clock };
        sounding.retain_mut(|s| {
            let fed = s.key.clip == ClipKey::Feed;
            if (fed && !*feed_swapped) || (!fed && !*swapped) {
                return true;
            }
            let data = if fed { &*feed } else { &*data };
            match data.group(&s.key).get(s.ord as usize) {
                Some(&i) if data.notes[i as usize].end > run.at => {
                    let n = &data.notes[i as usize];
                    (s.end, s.end_beat) = (n.end, n.end_beat);
                    s.bending.meet(&data.bends, n, s.id, run.off, zero, events);
                    true
                }
                _ => {
                    events.push(Event::Off { frame: run.off, id: s.id, velocity: 0.0 });
                    false
                }
            }
        });
    }

    fn play(&mut self, run: &Run, next_id: &mut u32) {
        let end = run.at + run.n as u64;
        let Self { data, cursor, sounding, events, feed, feed_cursor, stinger, clock, .. } = self;
        let zero = Origin { data: run.at as i64 - run.off as i64, clock: *clock };
        sounding.retain_mut(|s| {
            let bends = if s.key.clip == ClipKey::Feed { &feed.bends } else { &data.bends };
            s.bending.send(bends, s.id, s.end.min(end), zero, events);
            if s.end >= end {
                return true;
            }
            debug_assert!(s.end >= run.at, "a sounding note ended before the run");
            events.push(Event::Off { frame: run.off + s.end.saturating_sub(run.at) as u32, id: s.id, velocity: 0.0 });
            false
        });
        // The clips' notes, then the feed's (FEED-2). A stinger track's clips play only as a stinger
        // (GAME-13).
        if !*stinger {
            start_notes(data, cursor, run, zero, sounding, events, next_id);
        }
        start_notes(feed, feed_cursor, run, zero, sounding, events, next_id);
    }
}

/// Turn on `data`'s notes that start in `run`, from `cursor` on: each with the next id, what its bend
/// sends in the run, and its Off when it ends in the run, else a place among the sounding. Never
/// allocates.
fn start_notes(
    data: &NotesData,
    cursor: &mut usize,
    run: &Run,
    zero: Origin,
    sounding: &mut Vec<Sounding>,
    events: &mut Events,
    next_id: &mut u32,
) {
    let end = run.at + run.n as u64;
    {
        while *cursor < data.notes.len() && data.notes[*cursor].start < end {
            let n = data.notes[*cursor];
            *cursor += 1;
            if n.start < run.at {
                // Only after a jump this scheduler missed: never chased, never an On before the run.
                debug_assert!(false, "a note before the run");
                continue;
            }
            // An On needs room for itself and its Off, and a place among the sounding.
            if !events.room(2) || (n.end >= end && sounding.len() == sounding.capacity()) {
                debug_assert!(false, "the scheduler is out of room");
                events.drop_on();
                continue;
            }
            let id = crate::event::take_id(next_id);
            let frame = run.off + (n.start - run.at) as u32;
            events.push(Event::On { frame, id, pitch: n.pitch, velocity: n.velocity, from_pitch: None });
            let mut bending = Bending::of(&n);
            bending.send(&data.bends, id, n.end.min(end), zero, events);
            if n.end < end {
                events.push(Event::Off { frame: run.off + (n.end - run.at) as u32, id, velocity: 0.0 });
            } else {
                sounding.push(Sounding { id, end: n.end, end_beat: n.end_beat, key: n.key, ord: n.ord, bending });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use m2_song::{LaneData, LaneKind};
    use serde_json::{Value, json};

    use super::*;
    use crate::transport::{Cmd, Transport};

    const RATE: f64 = 48_000.0;

    fn clips(v: Value) -> Vec<NoteClip> {
        match LaneData::read(&v.to_string(), &LaneKind::Notes).unwrap() {
            LaneData::Notes(c) => c,
            _ => unreachable!(),
        }
    }

    fn data(v: Value) -> Arc<NotesData> {
        Arc::new(NotesData::build(&clips(v), &TempoMap::constant(120.0), RATE))
    }

    /// A scheduler and the note ids it gives, which are the engine's (RENDER-26a).
    struct Sched(NoteScheduler, u32);

    impl Sched {
        fn new(data: Arc<NotesData>) -> Sched {
            Sched(NoteScheduler::new(data), 1)
        }

        fn run(&mut self, runs: &Runs) {
            self.0.run(runs, &mut self.1);
        }
    }

    impl std::ops::Deref for Sched {
        type Target = NoteScheduler;
        fn deref(&self) -> &NoteScheduler {
            &self.0
        }
    }

    impl std::ops::DerefMut for Sched {
        fn deref_mut(&mut self) -> &mut NoteScheduler {
            &mut self.0
        }
    }

    /// Every event of `blocks` blocks, with its transport frame.
    fn drive(s: &mut Sched, t: &mut Transport, blocks: usize) -> Vec<(u64, Event)> {
        let mut out = vec![];
        for _ in 0..blocks {
            let runs = t.advance();
            s.run(&runs);
            out.extend(s.events().as_slice().iter().map(|e| (runs.frame(e.frame()), *e)));
        }
        out
    }

    fn ids(events: &[(u64, Event)], on: bool) -> Vec<u32> {
        events
            .iter()
            .filter_map(|(_, e)| match (e, on) {
                (Event::On { id, .. }, true) | (Event::Off { id, .. }, false) => Some(*id),
                _ => None,
            })
            .collect()
    }

    /// Each On and Off of `blocks` blocks, by its engine frame (blocks from 0): (frame, on, pitch).
    fn by_clock(
        s: &mut Sched,
        t: &mut Transport,
        blocks: usize,
        before: &mut dyn FnMut(usize, &mut Sched, &mut Transport),
    ) -> Vec<(u64, bool, f32)> {
        let pitch = |id: u32, ev: &[(u64, bool, f32, u32)]| ev.iter().rev().find(|e| e.3 == id).map_or(0.0, |e| e.2);
        let mut seen: Vec<(u64, bool, f32, u32)> = vec![];
        for k in 0..blocks {
            before(k, s, t);
            let runs = t.advance();
            s.run(&runs);
            for e in s.events().as_slice() {
                let at = (k * crate::BLOCK) as u64 + e.frame() as u64;
                match *e {
                    Event::On { id, pitch, .. } => seen.push((at, true, pitch, id)),
                    Event::Off { id, .. } => {
                        let p = pitch(id, &seen);
                        seen.push((at, false, p, id));
                    }
                    _ => {}
                }
            }
        }
        seen.iter().map(|e| (e.0, e.1, e.2)).collect()
    }

    // GAME-13, GAME-14: a stinger lane plays no note by the transport; told to, it plays its notes
    // from the frames it is told, timed from its first clip's start, by the engine's clock: a wrap
    // or a seek neither moves nor ends them, a Stop ends them, and a second ends the first where it
    // starts.
    #[test]
    fn a_stinger_lane_plays_its_notes_only_when_told() {
        // 120 bpm: a beat is 24,000 frames. The clip starts at beat 2; its notes at 0 and 0.5.
        let d = || {
            data(json!({"clips": [{"start": 2, "length": 2, "notes": [
            {"pitch": 60, "start": 0, "length": 0.25}, {"pitch": 64, "start": 0.5, "length": 1}]}]}))
        };
        let mut s = Sched::new(d());
        s.set_stinger(true);
        let mut t = Transport::new(0, true);
        assert!(by_clock(&mut s, &mut t, 1000, &mut |_, _, _| {}).is_empty(), "the transport plays none of it");
        // Told at block 10 to start 1,000 frames after its line; a loop wraps meanwhile, and a seek.
        let tempo = TempoMap::constant(120.0);
        let mut s = Sched::new(d());
        s.set_stinger(true);
        let mut t = Transport::new(0, true);
        t.apply(Cmd::Loop(Some((0.0, 0.5))), &tempo, RATE);
        let ev = by_clock(&mut s, &mut t, 600, &mut |k, s, t| {
            if k == 10 {
                s.stinger(1_000, 0);
            }
            if k == 200 {
                t.apply(Cmd::Seek(9.0), &tempo, RATE);
            }
        });
        let start = 10 * 128 + 1_000;
        assert_eq!(ev, [(start, true, 60.0), (start + 6_000, false, 60.0), (start + 12_000, true, 64.0), (start + 36_000, false, 64.0)]);
        assert!(!s.stinger_held(), "done");
        // A Stop ends it, sounding or waiting; a second ends the first where it starts.
        let mut s = Sched::new(d());
        s.set_stinger(true);
        let mut t = Transport::new(0, true);
        let ev = by_clock(&mut s, &mut t, 400, &mut |k, s, t| match k {
            0 => s.stinger(0, 0),
            100 => {
                t.apply(Cmd::Stop, &tempo, RATE);
                s.stop_stinger();
            }
            101 => s.stinger(5_000, 0),
            102 => {
                s.stop_stinger();
                s.stinger(500, 0)
            }
            110 => s.stinger(100, 0),
            _ => {}
        });
        assert_eq!(
            ev,
            [
                (0, true, 60.0),
                (6_000, false, 60.0),
                (12_000, true, 64.0),
                (100 * 128, false, 64.0),
                (102 * 128 + 500, true, 60.0),
                (110 * 128 + 100, false, 60.0),
                (110 * 128 + 100, true, 60.0),
                (110 * 128 + 6_100, false, 60.0),
                (110 * 128 + 12_100, true, 64.0),
                (110 * 128 + 36_100, false, 64.0),
            ],
            "the Stop ends the first, the third replaces the second before it starts, and the fourth ends the third where it starts"
        );
    }

    // GAME-14: a stinger plays one take, the clip it is given, alone: its notes timed from its own
    // start; a clip the lane hasn't plays nothing.
    #[test]
    fn a_stinger_plays_the_take_it_is_given() {
        // 120 BPM. Three clips, which a lane holds by their starts, as its file is read: at 0 (two
        // notes, one where the last clip sits), at 4 and at 8.
        let d = data(json!({"clips": [
            {"id": "c", "start": 8, "length": 1, "notes": [{"pitch": 67, "start": 0.5, "length": 0.25}]},
            {"id": "a", "start": 0, "length": 12, "notes": [{"pitch": 60, "start": 0, "length": 1}, {"pitch": 61, "start": 8.5, "length": 0.25}]},
            {"id": "b", "start": 4, "length": 1, "notes": [{"pitch": 64, "start": 0, "length": 0.5}]}]}));
        let heard = |clip: usize| {
            let mut s = Sched::new(d.clone());
            s.set_stinger(true);
            let mut t = Transport::new(0, true);
            by_clock(&mut s, &mut t, 2000, &mut |k, s, _| {
                if k == 2 {
                    s.stinger(100, clip);
                }
            })
        };
        let at = 2 * 128 + 100;
        assert_eq!(
            heard(0),
            [
                (at as u64, true, 60.0),
                (at as u64 + 24_000, false, 60.0),
                (at as u64 + 204_000, true, 61.0),
                (at as u64 + 210_000, false, 61.0)
            ]
        );
        assert_eq!(heard(1), [(at as u64, true, 64.0), (at as u64 + 12_000, false, 64.0)]);
        assert_eq!(heard(2), [(at as u64 + 12_000, true, 67.0), (at as u64 + 18_000, false, 67.0)], "its own note alone");
        assert!(heard(3).is_empty(), "no such clip: nothing");
    }

    // RENDER-12: the scheduler plays today's notes, in today's order, at today's samples.
    #[test]
    fn notes_come_in_todays_order_at_todays_samples() {
        let c = clips(json!({"clips": [
            {"id": "b", "start": 2, "length": 2, "notes": [{"pitch": 55, "start": -0.5, "length": 1}]},
            {"id": "a", "start": 0, "length": 8, "notes": [
                {"pitch": 64, "start": 0.25, "length": 1}, {"pitch": 60, "start": 0, "length": 1}, {"pitch": 60, "start": 0, "length": 1}]}]}));
        let tempo = TempoMap::constant(120.0);
        let d = NotesData::build(&c, &tempo, RATE);
        let today: Vec<(u64, u64, f32)> = m2_song::lane::notes(&c)
            .iter()
            .map(|n| ((tempo.seconds_at(n.start) * RATE).round() as u64, (tempo.seconds_at(n.end) * RATE).round() as u64, n.pitch as f32))
            .collect();
        let ours: Vec<(u64, u64, f32)> = d.notes.iter().map(|n| (n.start, n.end, n.pitch)).collect();
        assert_eq!(ours, today);
        assert_eq!(d.needs(), Caps { sounding: 3, ons: 2, bends: 0 });
        assert_eq!(d.notes.iter().map(|n| n.ord).collect::<Vec<_>>(), [0, 1, 0, 0], "the duplicate is second among equals");
    }

    // RENDER-12, RENDER-13: Ons at their frames, Offs at their ends; a note ending on a block
    // line gets its Off at frame 0 of the next block.
    #[test]
    fn ons_and_offs_land_on_their_frames() {
        // 120 bpm: beat 0.01 is 240 frames; 128 frames is 0.0053 beats.
        let mut s = Sched::new(data(json!({"clips": [{"start": 0, "length": 4, "notes": [
            {"pitch": 60, "start": 0.01, "length": 0.01}, {"pitch": 62, "start": 0, "length": 0.016}]}]})));
        let mut t = Transport::new(0, true);
        let ev = drive(&mut s, &mut t, 6);
        let at: Vec<(u64, bool)> = ev.iter().map(|(f, e)| (*f, matches!(e, Event::On { .. }))).collect();
        assert_eq!(at, [(0, true), (240, true), (384, false), (480, false)]);
        assert_eq!(ev[2].1.frame(), 0, "an end on the block line is the next block's frame 0");
        assert_eq!(s.held(), 0);
    }

    // RENDER-9, RENDER-11: a jump ends every sounding note at its frame and seeks; a note
    // sounding at the target is not chased.
    #[test]
    fn a_jump_ends_notes_and_never_chases() {
        let tempo = TempoMap::constant(120.0);
        let mut s = Sched::new(data(json!({"clips": [{"start": 0, "length": 8, "notes": [
            {"pitch": 60, "start": 0, "length": 4}, {"pitch": 64, "start": 2, "length": 1}]}]})));
        let mut t = Transport::new(0, true);
        drive(&mut s, &mut t, 2);
        assert_eq!(s.held(), 1);
        t.apply(Cmd::Seek(1.0), &tempo, RATE);
        let ev = drive(&mut s, &mut t, 1);
        assert_eq!(ev.iter().map(|e| e.1).collect::<Vec<_>>(), [Event::Off { frame: 0, id: 1, velocity: 0.0 }]);
        assert_eq!(s.held(), 0, "the long note isn't chased");
        let ev = drive(&mut s, &mut t, 400);
        assert_eq!(ids(&ev, true), [2], "the next note plays");
        t.apply(Cmd::Seek(2.5), &tempo, RATE);
        assert!(drive(&mut s, &mut t, 1).is_empty());
        assert_eq!(s.held(), 0, "2.5 is inside the second note: not chased");
    }

    // RENDER-26a, step 3 gate (G4): a swap ends a deleted note, keeps a lengthened one,
    // reschedules a shortened one and ends one shortened behind the transport. Nothing hangs.
    #[test]
    fn swaps_reconcile_the_sounding_notes() {
        let base = |len: f64, extra: bool| {
            let mut notes = vec![json!({"pitch": 60, "start": 0, "length": len})];
            if extra {
                notes.push(json!({"pitch": 67, "start": 0, "length": 4}));
            }
            data(json!({"clips": [{"id": "a", "start": 0, "length": 8, "notes": notes}]}))
        };
        let tempo = TempoMap::constant(120.0);
        let start = || {
            let mut s = Sched::new(base(4.0, true));
            let mut t = Transport::new(0, false);
            t.apply(Cmd::Play, &tempo, RATE);
            drive(&mut s, &mut t, 100); // 12 800 frames: beat 0.53
            assert_eq!(s.held(), 2);
            (s, t)
        };
        // Deleted.
        let (mut s, mut t) = start();
        s.swap(base(4.0, false)).unwrap();
        let ev = drive(&mut s, &mut t, 1);
        assert_eq!(ev.iter().map(|e| e.1).collect::<Vec<_>>(), [Event::Off { frame: 0, id: 2, velocity: 0.0 }]);
        assert_eq!(s.held(), 1);
        // Shortened ahead of the transport: its Off moves there.
        let (mut s, mut t) = start();
        s.swap(base(1.0, true)).unwrap();
        let ev = drive(&mut s, &mut t, 200);
        let off: Vec<u64> = ev.iter().filter(|e| matches!(e.1, Event::Off { id: 1, .. })).map(|(f, _)| *f).collect();
        assert_eq!(off, [24_000]);
        // Shortened behind it: Off now. Lengthened: still sounding at the old end.
        let (mut s, mut t) = start();
        s.swap(base(0.25, true)).unwrap();
        assert_eq!(ids(&drive(&mut s, &mut t, 1), false), [1]);
        let (mut s, mut t) = start();
        s.swap(base(6.0, true)).unwrap();
        drive(&mut s, &mut t, 900); // past beat 4
        assert!(s.is_sounding(1) && !s.is_sounding(2));
        // A moved clip: the start beat changed, so its notes end.
        let (mut s, mut t) = start();
        s.swap(data(json!({"clips": [{"id": "a", "start": 0.25, "length": 8, "notes": [
            {"pitch": 60, "start": 0, "length": 4}, {"pitch": 67, "start": 0, "length": 4}]}]})))
            .unwrap();
        let ev = drive(&mut s, &mut t, 1);
        assert_eq!(ids(&ev, false), [1, 2]);
        // Stopped, then swapped: nothing sounds, nothing breaks.
        let (mut s, mut t) = start();
        t.apply(Cmd::Stop, &tempo, RATE);
        drive(&mut s, &mut t, 1);
        s.swap(base(4.0, false)).unwrap();
        assert!(drive(&mut s, &mut t, 1).is_empty());
        assert_eq!(s.held(), 0);
    }

    // RENDER-26a: notes with equal keys (duplicates, layered clips with one id, anonymous clips
    // at one start) are matched by their place among equals: a no-op swap keeps every note,
    // and deleting one of two duplicates ends exactly one.
    #[test]
    fn equal_keys_are_matched_by_ordinal() {
        let lane = |n: usize| {
            let dup: Vec<Value> = (0..n).map(|k| json!({"pitch": 60, "start": 0, "length": 2 + k})).collect();
            json!({"clips": [
                {"id": "a", "start": 0, "length": 8, "notes": dup},
                {"id": "l", "start": 0, "length": 8, "notes": [{"pitch": 64, "start": 0, "length": 3}]},
                {"id": "l", "start": 0, "length": 8, "notes": [{"pitch": 64, "start": 0, "length": 3}]},
                {"start": 1, "length": 8, "notes": [{"pitch": 67, "start": 0, "length": 3}]},
                {"start": 1, "length": 8, "notes": [{"pitch": 67, "start": 0, "length": 3}]}]})
        };
        let mut s = Sched::new(data(lane(2)));
        let mut t = Transport::new(0, true);
        drive(&mut s, &mut t, 200); // beat 1.07
        assert_eq!(s.held(), 6);
        s.swap(data(lane(2))).unwrap();
        assert!(drive(&mut s, &mut t, 1).is_empty(), "a no-op swap changes nothing");
        assert_eq!(s.held(), 6);
        s.swap(data(lane(1))).unwrap();
        assert_eq!(ids(&drive(&mut s, &mut t, 1), false).len(), 1, "one of the duplicates ends");
        let ev = drive(&mut s, &mut t, 2000);
        assert_eq!(ids(&ev, false).len(), 5);
        assert_eq!(s.held(), 0);
    }

    // RENDER-26a, FMT-8a (#311): -0 is 0. An edit elsewhere in a lane writes its file again, with 0 where
    // it said -0: a note that sounds there plays on, whether its clip is known by its id or its start.
    #[test]
    fn a_note_at_minus_0_plays_on_once_it_is_saved_as_0() {
        for id in [json!("a"), Value::Null] {
            let lane = |zero: f64| {
                let clip = |start: f64, pitch: f64| {
                    let mut c = json!({"id": id, "start": start, "length": 8, "notes": [{"pitch": pitch, "start": start, "length": 4}]});
                    c.as_object_mut().unwrap().retain(|_, v| !v.is_null());
                    c
                };
                json!({"clips": [clip(zero, 60.0), clip(zero, zero)]})
            };
            let mut s = Sched::new(data(lane(-0.0)));
            let mut t = Transport::new(0, true);
            assert_eq!(ids(&drive(&mut s, &mut t, 200), true).len(), 2);
            s.swap(data(lane(0.0))).unwrap();
            assert!(drive(&mut s, &mut t, 1).is_empty(), "{id}: nothing ends and nothing starts again");
            assert_eq!(s.held(), 2);
        }
    }

    // RENDER-26a: a swap that needs more room than the scheduler has is refused (an activation
    // grows the lane instead).
    #[test]
    fn a_swap_past_the_room_is_refused() {
        let mut s = Sched::new(data(json!({"clips": [{"start": 0, "length": 8, "notes": [{"pitch": 60, "start": 0, "length": 4}]}]})));
        let many: Vec<Value> = (0..300).map(|k| json!({"pitch": k % 128, "start": 0, "length": 1})).collect();
        let big = data(json!({"clips": [{"start": 0, "length": 8, "notes": many}]}));
        assert_eq!(big.needs(), Caps { sounding: 300, ons: 300, bends: 0 });
        assert!(s.swap(big).is_err());
        assert_eq!(Caps::FLOOR.events(), 256 + 4 * 128 + 3 * 64 + 8);
    }

    // RENDER-26a: a lane that outgrows its scheduler gets a bigger one at an activation, which
    // takes over the sounding notes with their ids. At its first block (Enter) they go on: one its
    // data dropped ends at frame 0, the rest end where its data says, and new notes take the
    // engine's next ids.
    #[test]
    fn take_state_keeps_sounding_notes() {
        let lane = |top: bool, extra: usize| {
            let mut ns = vec![json!({"pitch": 60, "start": 0, "length": 1}), json!({"pitch": 67, "start": 2, "length": 1})];
            if top {
                ns.push(json!({"pitch": 64, "start": 0, "length": 1}));
            }
            ns.extend((0..extra).map(|k| json!({"pitch": k % 100, "start": 4, "length": 1})));
            data(json!({"clips": [{"id": "c", "start": 0, "length": 8, "notes": ns}]}))
        };
        let mut old = Sched::new(lane(true, 0));
        let mut t = Transport::new(0, true);
        drive(&mut old, &mut t, 100); // beat 0.53
        assert_eq!(old.held(), 2);
        let mut big = Sched::new(lane(false, 300));
        assert!(big.caps().sounding > old.caps().sounding);
        big.1 = old.1; // the engine's next id, as the activation takes it over
        big.take_state(&old);
        t.enter();
        let runs = t.advance();
        assert_eq!(runs.first().jump, Jump::Enter);
        big.run(&runs);
        assert_eq!(big.events().as_slice(), [Event::Off { frame: 0, id: 2, velocity: 0.0 }], "the note the data dropped");
        assert!(big.is_sounding(1) && big.held() == 1);
        let ev = drive(&mut big, &mut t, 900); // past beat 2
        assert_eq!(ev.iter().find(|e| matches!(e.1, Event::Off { id: 1, .. })).map(|e| e.0), Some(24_000), "at its own end");
        assert_eq!(ids(&ev, true).first(), Some(&3), "the next note takes the next id");
        // Enter alone, on a scheduler that took nothing: nothing sounds, nothing ends.
        let mut fresh = Sched::new(lane(false, 0));
        let mut t = Transport::new(12_800, true);
        t.enter();
        fresh.run(&t.advance());
        assert!(fresh.events().as_slice().is_empty() && fresh.held() == 0);
    }

    // RENDER-9a: a wrap ends the sounding notes at its frame and plays the loop's start again.
    #[test]
    fn a_wrap_ends_notes_at_its_frame() {
        let tempo = TempoMap::constant(120.0);
        let mut s = Sched::new(data(json!({"clips": [{"start": 0, "length": 8, "notes": [
            {"pitch": 60, "start": 0.5, "length": 4}]}]})));
        let mut t = Transport::new(0, true);
        t.apply(Cmd::Loop(Some((0.0, 1.0))), &tempo, RATE);
        // One On per lap, mid-loop, and one Off at each wrap, by engine frame.
        let (mut engine, mut frames) = (0u64, vec![]);
        for _ in 0..400 {
            s.run(&t.advance());
            frames.extend(s.events().as_slice().iter().map(|e| (engine + e.frame() as u64, matches!(e, Event::On { .. }))));
            engine += 128;
        }
        assert_eq!(&frames[..4], [(12_000, true), (24_000, false), (36_000, true), (48_000, false)].as_slice());
    }
}

#[cfg(test)]
mod feed_tests {
    use m2_song::{LaneData, LaneKind, Note};
    use serde_json::json;

    use super::*;
    use crate::transport::{Cmd, Transport};

    const RATE: f64 = 48_000.0;
    /// Frames in a beat at 120 bpm.
    const BEAT: u64 = 24_000;

    fn clips(v: serde_json::Value) -> Arc<NotesData> {
        let LaneData::Notes(c) = LaneData::read(&v.to_string(), &LaneKind::Notes).unwrap() else { unreachable!() };
        Arc::new(NotesData::build(&c, &TempoMap::constant(120.0), RATE))
    }

    /// A feed's notes, each `(pitch, start, length)` in song beats.
    fn feed(notes: &[(f64, f64, f64)]) -> Arc<NotesData> {
        let notes: Vec<Note> =
            notes.iter().map(|&(pitch, start, length)| Note { pitch, start, length, velocity: 0.8, bend: vec![] }).collect();
        Arc::new(NotesData::feed(&notes, &TempoMap::constant(120.0), RATE))
    }

    /// Every On and Off of `blocks` blocks: its transport frame, whether it is an On, its pitch
    /// (an Off's is 0) and its id.
    fn drive(s: &mut NoteScheduler, t: &mut Transport, next: &mut u32, blocks: usize) -> Vec<(u64, bool, f32, u32)> {
        let mut out = vec![];
        for _ in 0..blocks {
            let runs = t.advance();
            s.run(&runs, next);
            for e in s.events().as_slice() {
                match *e {
                    Event::On { frame, pitch, id, .. } => out.push((runs.frame(frame), true, pitch, id)),
                    Event::Off { frame, id, .. } => out.push((runs.frame(frame), false, 0.0, id)),
                    _ => {}
                }
            }
        }
        out
    }

    // FEED-2: a feed's notes play with the clips' notes, each on its own frame, in song beats.
    #[test]
    fn a_feed_plays_with_the_clips_on_its_frames() {
        let mut s =
            NoteScheduler::new(clips(json!({"clips": [{"start": 0, "length": 8, "notes": [{"pitch": 60, "start": 0, "length": 1}]}]})));
        assert!(s.swap_feed(feed(&[(64.0, 1.0, 0.5), (67.0, 2.25, 0.25)])).is_ok());
        let (mut t, mut next) = (Transport::new(0, true), 1);
        let ev = drive(&mut s, &mut t, &mut next, 700);
        let ons: Vec<(u64, f32)> = ev.iter().filter(|e| e.1).map(|e| (e.0, e.2)).collect();
        assert_eq!(ons, [(0, 60.0), (BEAT, 64.0), (2 * BEAT + BEAT / 4, 67.0)]);
        let offs: Vec<u64> = ev.iter().filter(|e| !e.1).map(|e| e.0).collect();
        assert_eq!(offs, [BEAT, BEAT + BEAT / 2, 2 * BEAT + BEAT / 2]);
        assert_eq!(s.held(), 0);
    }

    // FEED-2, RENDER-26a: a feed swap ends a sounding feed note it no longer has, at the swap's
    // frame, keeps one it still has, and reschedules one whose end moved; a clip note is untouched.
    // A clip swap never ends a feed note.
    #[test]
    fn a_feed_swap_ends_a_removed_note_and_keeps_the_rest() {
        let mut s = NoteScheduler::new(clips(
            json!({"clips": [{"id": "a", "start": 0, "length": 8, "notes": [{"pitch": 48, "start": 0, "length": 4}]}]}),
        ));
        s.swap_feed(feed(&[(60.0, 0.0, 4.0), (64.0, 0.0, 4.0), (67.0, 0.0, 4.0)])).unwrap();
        let (mut t, mut next) = (Transport::new(0, true), 1);
        drive(&mut s, &mut t, &mut next, 100); // beat 0.53
        assert_eq!(s.held(), 4);
        let at = t.pos();
        // 64 gone, 67 shortened to end at beat 1.
        s.swap_feed(feed(&[(60.0, 0.0, 4.0), (67.0, 0.0, 1.0)])).unwrap();
        let ev = drive(&mut s, &mut t, &mut next, 1);
        assert_eq!(ev.len(), 1, "{ev:?}");
        assert_eq!((ev[0].0, ev[0].1), (at, false), "the removed note ends at the swap's frame");
        assert_eq!(s.held(), 3);
        let ev = drive(&mut s, &mut t, &mut next, 100); // past beat 1
        assert_eq!(ev.iter().filter(|e| !e.1).map(|e| e.0).collect::<Vec<_>>(), [BEAT], "the shortened one ends at its new end");
        // A clip swap that keeps the clip's note ends no feed note.
        s.swap(clips(json!({"clips": [{"id": "a", "start": 0, "length": 8, "notes": [{"pitch": 48, "start": 0, "length": 4}]}]}))).unwrap();
        assert!(drive(&mut s, &mut t, &mut next, 1).is_empty());
        assert_eq!(s.held(), 2);
        // An empty feed (Close) ends every feed note at once, and leaves the clip's.
        let at = t.pos();
        s.swap_feed(Arc::new(NotesData::empty())).unwrap();
        let ev = drive(&mut s, &mut t, &mut next, 1);
        assert_eq!(ev.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(), [(at, false)]);
        assert_eq!(s.held(), 1);
    }

    // FEED-2, RENDER-9: a jump ends sounding feed notes and seeks the feed too: back over a loop,
    // what was written there plays again.
    #[test]
    fn a_jump_ends_feed_notes_and_seeks_them() {
        let tempo = TempoMap::constant(120.0);
        let mut s = NoteScheduler::new(Arc::new(NotesData::empty()));
        s.swap_feed(feed(&[(60.0, 0.5, 2.0)])).unwrap();
        let (mut t, mut next) = (Transport::new(0, true), 1);
        t.apply(Cmd::Loop(Some((0.0, 2.0))), &tempo, RATE);
        let ev = drive(&mut s, &mut t, &mut next, 1200); // three laps and more
        let ons: Vec<u64> = ev.iter().filter(|e| e.1).map(|e| e.0).collect();
        assert_eq!(ons, [BEAT / 2, BEAT / 2, BEAT / 2], "once a lap");
        assert_eq!(ev.iter().filter(|e| !e.1).count(), 3, "each lap's ends at the wrap");
        t.apply(Cmd::Seek(1.0), &tempo, RATE);
        drive(&mut s, &mut t, &mut next, 1);
        assert_eq!(s.held(), 0, "a note sounding at the target isn't chased");
    }

    // FEED-2: a feed has room of its own, beside the clips'; a feed that needs more is refused and
    // changes nothing.
    #[test]
    fn a_feed_outgrowing_its_room_is_refused() {
        let mut s = NoteScheduler::new(Arc::new(NotesData::empty()));
        let many: Vec<(f64, f64, f64)> = (0..FEED.sounding + 1).map(|k| (k as f64 % 128.0, k as f64 * 0.001, 8.0)).collect();
        assert!(s.swap_feed(feed(&many)).is_err());
        let fits: Vec<(f64, f64, f64)> = (0..FEED.sounding).map(|k| (k as f64 % 128.0, k as f64 * 0.01, 8.0)).collect();
        assert!(s.swap_feed(feed(&fits)).is_ok());
        // With the clips' room full too, every note still sounds.
        let clip: Vec<serde_json::Value> =
            (0..Caps::FLOOR.sounding).map(|k| json!({"pitch": k % 128, "start": k as f64 * 0.01, "length": 6})).collect();
        s.swap(clips(json!({"clips": [{"start": 0, "length": 8, "notes": clip}]}))).unwrap();
        let (mut t, mut next) = (Transport::new(0, true), 1);
        drive(&mut s, &mut t, &mut next, 600); // beat 3.2: every note started
        assert_eq!(s.held(), FEED.sounding + Caps::FLOOR.sounding);
        assert_eq!(s.events().dropped_ons(), 0);
    }

    // FEED-2: a scheduler that grows at an activation takes the feed with it, and its notes.
    #[test]
    fn a_grown_scheduler_keeps_the_feed() {
        let mut small = NoteScheduler::new(Arc::new(NotesData::empty()));
        small.swap_feed(feed(&[(60.0, 0.0, 4.0), (62.0, 2.0, 1.0)])).unwrap();
        let (mut t, mut next) = (Transport::new(0, true), 1);
        drive(&mut small, &mut t, &mut next, 100);
        assert_eq!(small.held(), 1);
        let many: Vec<serde_json::Value> = (0..300).map(|k| json!({"pitch": k % 100, "start": 6, "length": 1})).collect();
        let mut big = NoteScheduler::new(clips(json!({"clips": [{"start": 0, "length": 8, "notes": many}]})));
        big.take_state(&small);
        t.enter();
        let ev = drive(&mut big, &mut t, &mut next, 500);
        assert_eq!(ev.iter().filter(|e| e.1).map(|e| (e.0, e.2)).collect::<Vec<_>>(), [(2 * BEAT, 62.0)], "the feed plays on");
        assert!(ev.iter().any(|e| !e.1 && e.0 == 2 * BEAT + BEAT), "its own note ends where it does");
    }
}

#[cfg(test)]
mod pedal_tests {
    use super::*;
    use crate::transport::{Cmd, Transport};

    const PEDAL_UP: Event = Event::Midi { frame: 0, bytes: [0xB0, 64, 0] };

    fn pedal(v: u8) -> LiveEv {
        LiveEv::Midi { source: 1, bytes: [0xB3, 64, v] }
    }

    /// The events of the next block, from `t`.
    fn block(s: &mut NoteScheduler, t: &mut Transport) -> Vec<Event> {
        s.run(&t.advance(), &mut 1);
        s.events().as_slice().to_vec()
    }

    // RENDER-35: the sustain pedal is the lane's, as its wheels are: CC 64 on any channel, sent at the
    // next block's first frame on channel 1, the latest value; CC 121, its source's release and a
    // panic put it back up, and it is sent again where it isn't up.
    #[test]
    fn the_pedal_reaches_the_lane_as_the_wheels_do() {
        assert!(is_wheel([0xB5, 64, 127]) && !is_wheel([0xB0, 64, 128]) && !is_wheel([0xB0, 65, 127]));
        let mut s = NoteScheduler::new(Arc::new(NotesData::empty()));
        let mut t = Transport::new(0, false);
        s.live(pedal(20), &mut 1);
        s.live(pedal(127), &mut 1);
        assert_eq!(block(&mut s, &mut t), [Event::Midi { frame: 0, bytes: [0xB0, 64, 127] }], "the latest, on channel 1");
        assert!(s.wheels_moved());
        assert!(block(&mut s, &mut t).is_empty(), "once");
        s.live(LiveEv::Midi { source: 1, bytes: [0xB0, 121, 0] }, &mut 1);
        assert!(block(&mut s, &mut t).contains(&PEDAL_UP), "reset all controllers");
        s.live(pedal(100), &mut 1);
        s.live(LiveEv::Release { source: 1 }, &mut 1);
        assert!(block(&mut s, &mut t).contains(&PEDAL_UP), "its source let go");
        assert!(!s.wheels_moved());
        s.live(pedal(100), &mut 1);
        block(&mut s, &mut t);
        s.resend_wheels();
        assert_eq!(block(&mut s, &mut t), [Event::Midi { frame: 0, bytes: [0xB0, 64, 100] }], "a new plan hears it");
        s.reset();
        assert_eq!(block(&mut s, &mut t), [PEDAL_UP], "a panic");
    }

    // RENDER-36: a seek or a Stop lets the pedal up at the jump's frame, before the Offs there; a
    // loop's wrap and Play leave it down.
    #[test]
    fn a_seek_or_stop_lets_the_pedal_up() {
        let clips = m2_song::LaneData::read(
            &serde_json::json!({"clips": [{"start": 0, "length": 8, "notes": [{"pitch": 60, "start": 0, "length": 4}]}]}).to_string(),
            &m2_song::LaneKind::Notes,
        )
        .unwrap();
        let m2_song::LaneData::Notes(clips) = clips else { unreachable!() };
        let tempo = m2_song::TempoMap::constant(120.0);
        let mut s = NoteScheduler::new(Arc::new(NotesData::build(&clips, &tempo, 48_000.0)));
        let mut t = Transport::new(0, false);
        s.live(pedal(127), &mut 1);
        t.apply(Cmd::Play, &tempo, 48_000.0);
        assert!(block(&mut s, &mut t).contains(&Event::Midi { frame: 0, bytes: [0xB0, 64, 127] }), "Play leaves it down");
        t.apply(Cmd::Loop(Some((0.0, 0.01))), &tempo, 48_000.0);
        for _ in 0..4 {
            let ev = block(&mut s, &mut t);
            assert!(!ev.iter().any(|e| matches!(e, Event::Midi { .. })), "a wrap leaves it down: {ev:?}");
        }
        t.apply(Cmd::Loop(None), &tempo, 48_000.0);
        t.apply(Cmd::Seek(0.5), &tempo, 48_000.0);
        let ev = block(&mut s, &mut t);
        assert_eq!(ev[0], PEDAL_UP, "first at the jump's frame: {ev:?}");
        assert!(matches!(ev[1], Event::Off { frame: 0, .. }), "then the Offs: {ev:?}");
        assert!(!s.wheels_moved());
        s.live(pedal(127), &mut 1);
        block(&mut s, &mut t);
        t.apply(Cmd::Stop, &tempo, 48_000.0);
        assert_eq!(block(&mut s, &mut t), [PEDAL_UP], "a Stop");
        assert!(block(&mut s, &mut t).is_empty());
    }
}

#[cfg(test)]
mod bend_tests {
    use m2_song::{LaneData, LaneKind};
    use serde_json::{Value, json};

    use super::*;
    use crate::transport::{Cmd, Transport};

    const RATE: f64 = 48_000.0;

    fn data_in(notes: Value, tempo: &TempoMap) -> Arc<NotesData> {
        let v = json!({"clips": [{"id": "c", "start": 0, "length": 16, "notes": notes}]});
        let LaneData::Notes(c) = LaneData::read(&v.to_string(), &LaneKind::Notes).unwrap() else { unreachable!() };
        Arc::new(NotesData::build(&c, tempo, RATE))
    }

    /// A lane of `notes` at 120 BPM: a beat is 24 000 frames.
    fn data(notes: Value) -> Arc<NotesData> {
        data_in(notes, &TempoMap::constant(120.0))
    }

    /// A note at `start` for `length`, bent.
    fn note(pitch: u8, start: impl Into<f64>, length: impl Into<f64>, bend: Value) -> Value {
        json!({"pitch": pitch, "start": start.into(), "length": length.into(), "bend": bend})
    }

    /// What a scheduler sends, each event by its frame since the first block.
    struct Play {
        s: NoteScheduler,
        t: Transport,
        next: u32,
        block: u64,
    }

    impl Play {
        fn new(data: Arc<NotesData>) -> Play {
            Play { s: NoteScheduler::new(data), t: Transport::new(0, true), next: 1, block: 0 }
        }

        fn cmd(&mut self, cmd: Cmd) {
            self.t.apply(cmd, &TempoMap::constant(120.0), RATE);
        }

        /// The next `blocks` blocks, in words.
        fn run(&mut self, blocks: usize) -> Vec<String> {
            let mut out = vec![];
            for _ in 0..blocks {
                self.s.run(&self.t.advance(), &mut self.next);
                let at = |f: u32| self.block * crate::BLOCK as u64 + f as u64;
                out.extend(self.s.events().as_slice().iter().map(|e| match *e {
                    Event::On { frame, id, .. } => format!("{}: on {id}", at(frame)),
                    Event::Off { frame, id, .. } => format!("{}: off {id}", at(frame)),
                    Event::NoteExpression { frame, id, kind: Expression::Pitch, value, length: 0 } => {
                        format!("{}: bend {id} to {value}", at(frame))
                    }
                    Event::NoteExpression { frame, id, kind: Expression::Pitch, value, length } => {
                        format!("{}: bend {id} to {value} in {length}", at(frame))
                    }
                    Event::Midi { frame, bytes } => format!("{}: midi {bytes:?}", at(frame)),
                    e => panic!("{e:?}"),
                }));
                self.block += 1;
            }
            out
        }
    }

    /// What `notes` send, played from the top for two beats.
    fn sent(notes: Value) -> Vec<String> {
        Play::new(data(notes)).run(375)
    }

    // RENDER-14, RENDER-44, the design's 3.5: what a lane sends for each row of the order at one
    // frame: the controllers, the Offs, the Ons, then the bends; one event for a jump or a line, and
    // none for a level part, a start at 0, or what comes at its note's end.
    #[test]
    fn a_bends_events_come_in_the_order_of_one_frame() {
        // No bend; a note that starts bent; bent and moving; moving from its own pitch.
        assert_eq!(sent(json!([note(60, 0.25, 0.5, json!([]))])), ["6000: on 1", "18000: off 1"]);
        assert_eq!(
            sent(json!([note(60, 0.25, 0.5, json!([[0, -1], [0.1, -1], [0.2, -1]]))])),
            ["6000: on 1", "6000: bend 1 to -1", "18000: off 1"]
        );
        assert_eq!(
            sent(json!([note(60, 0.25, 0.5, json!([[0, -1], [0.25, 0]]))])),
            ["6000: on 1", "6000: bend 1 to -1", "6000: bend 1 to 0 in 6000", "18000: off 1"]
        );
        assert_eq!(
            sent(json!([note(60, 0.25, 0.5, json!([[0, 0], [0.25, 2]]))])),
            ["6000: on 1", "6000: bend 1 to 2 in 6000", "18000: off 1"]
        );
        // A bend held level, then on its way: nothing until it moves.
        assert_eq!(
            sent(json!([note(60, 0, 1, json!([[0.75, 0], [1, -0.7]]))])),
            ["0: on 1", "18000: bend 1 to -0.7 in 6000", "24000: off 1"]
        );
        // Struck again on its key where it ends: the old note's Off, the new On, the new one's jump.
        assert_eq!(
            sent(json!([note(60, 0, 0.5, json!([[0, 1]])), note(60, 0.5, 0.25, json!([[0, -1]]))])),
            ["0: on 1", "0: bend 1 to 1", "12000: off 1", "12000: on 2", "12000: bend 2 to -1", "18000: off 2"]
        );
        // Two notes on one key at once: both on, then each one's bend.
        assert_eq!(
            sent(json!([note(60, 0, 0.5, json!([[0, -1]])), note(60, 0, 0.5, json!([[0, 1], [0.25, 3]]))])),
            ["0: on 1", "0: on 2", "0: bend 1 to -1", "0: bend 2 to 1", "0: bend 2 to 3 in 6000", "12000: off 1", "12000: off 2"]
        );
        // A line that ends with its note, one that goes past its end, a step at its end, and points
        // after it: the Off alone.
        for bend in [json!([[0, 0], [0.5, 1]]), json!([[0, 0], [0.5, 1], [0.5, 5], [0.75, 7]])] {
            assert_eq!(sent(json!([note(60, 0, 0.5, bend)])), ["0: on 1", "0: bend 1 to 1 in 12000", "12000: off 1"]);
        }
        assert_eq!(sent(json!([note(60, 0, 0.5, json!([[0, 0], [1, 2]]))])), ["0: on 1", "0: bend 1 to 2 in 24000", "12000: off 1"]);
        // Two steps on one beat, and points a few samples' part apart: one jump, to the last.
        for bend in [json!([[0.1, 0], [0.1, 1], [0.1, 2]]), json!([[0.1, 0], [0.1000001, 1], [0.1000002, 2]])] {
            assert_eq!(sent(json!([note(60, 0, 0.5, bend)])), ["0: on 1", "2400: bend 1 to 2", "12000: off 1"]);
        }
        // An end exactly where two blocks meet: its Off is the next block's first event.
        let end = 10.0 * 128.0 / 24_000.0;
        let mut p = Play::new(data(json!([note(60, 0, end, json!([[0, 0], [1, 2]]))])));
        assert_eq!(p.run(10), ["0: on 1", "0: bend 1 to 2 in 24000"]);
        assert_eq!(p.run(1), ["1280: off 1"]);
        assert_eq!(p.s.events().as_slice()[0].frame(), 0);
    }

    // RENDER-44, 3.5: at a loop's end the Offs, then the next pass's Ons, then their bends; a seek and
    // a Stop send the pedal up and the Offs, and no bend for a note that has ended.
    #[test]
    fn a_loop_a_seek_and_a_stop_end_notes_before_any_bend() {
        let notes = json!([note(60, 0, 2, json!([[0, 1], [1, 2]])), note(64, 0, 0.1, json!([[0, -1]]))]);
        let mut p = Play::new(data(notes.clone()));
        p.cmd(Cmd::Loop(Some((0.0, 0.25))));
        let pass = |at: u64, id: u32| {
            [
                format!("{at}: on {id}"),
                format!("{at}: on {}", id + 1),
                format!("{at}: bend {id} to 1"),
                format!("{at}: bend {id} to 2 in 24000"),
                format!("{at}: bend {} to -1", id + 1),
                format!("{}: off {}", at + 2400, id + 1),
            ]
        };
        assert_eq!(p.run(93), [pass(0, 1).to_vec(), vec!["6000: off 1".into()], pass(6000, 3).to_vec()].concat());
        for cmd in [Cmd::Stop, Cmd::Seek(8.0)] {
            let mut p = Play::new(data(notes.clone()));
            p.s.live(LiveEv::Midi { source: 1, bytes: [0xB0, 64, 127] }, &mut 1);
            p.run(50);
            p.cmd(cmd);
            assert_eq!(p.run(100), ["6400: midi [176, 64, 0]", "6400: off 1"], "{cmd:?}");
        }
    }

    // RENDER-44, RENDER-26a: a swap that leaves a sounding note's bend as it was sends nothing for it, on
    // its line or at rest. One that changed goes to its new value at the block, and on to its next
    // point in the samples left; taken off, it goes to 0; and Offs of notes that are gone, Ons, then
    // bends.
    #[test]
    fn a_swap_sends_only_the_bends_that_changed() {
        let line = json!([[0, 0], [0.5, 2], [0.75, 2], [1, 1]]);
        let with = |bend: Value| json!([note(60, 0, 2, bend)]);
        let edited = |blocks: usize, next: Value| {
            let mut p = Play::new(data(json!([note(60, 0, 2, line.clone())])));
            p.run(blocks);
            p.s.swap(data(next)).unwrap();
            p.run(1)
        };
        // 50 blocks in it is on its first line, at 6 400 of 12 000; 100 in it rests at 2; 200 in it
        // rests at 1.
        for blocks in [50, 100, 150, 200] {
            assert!(edited(blocks, with(line.clone())).is_empty(), "the same, {blocks} blocks in");
            let other = note(72, 0.1, 1.5, json!([[0, 3], [1, -3]]));
            assert!(edited(blocks, json!([note(60, 0, 2, line.clone()), other])).is_empty(), "a note more, already past");
            assert!(edited(blocks, json!([note(60, 0, 1.75, line.clone())])).is_empty(), "its end");
        }
        // What is changed is still to come: nothing now.
        assert!(edited(100, with(json!([[0, 0], [0.5, 2], [0.8, 2], [1, -5]]))).is_empty());
        // On another line; at rest elsewhere; taken off.
        assert_eq!(
            edited(50, with(json!([[0, 0], [1, 4]]))),
            [format!("6400: bend 1 to {}", (4.0 * 6400.0 / 24000.0) as f32), "6400: bend 1 to 4 in 17600".into()]
        );
        assert_eq!(edited(50, with(json!([[0, -1]]))), ["6400: bend 1 to -1"]);
        for blocks in [50, 100] {
            let at = blocks * 128;
            assert_eq!(edited(blocks, with(json!([]))), [format!("{at}: bend 1 to 0")]);
        }
        // A line of its own that starts on the block's first frame: its jump there is the only one.
        let here = 6400.0 / 24000.0;
        assert_eq!(edited(50, with(json!([[0, -1], [here, -1], [here, 3], [1, 0]]))), ["6400: bend 1 to 3", "6400: bend 1 to 0 in 17600"]);
        // A note gone, one that starts here, and one that changed.
        let mut p = Play::new(data(json!([note(60, 0, 2, json!([[0, 1]])), note(64, 0, 2, json!([[0, 1]]))])));
        p.run(50);
        p.s.swap(data(json!([note(64, 0, 2, json!([[0, 2]])), note(67, here, 1, json!([[0, 3]]))]))).unwrap();
        assert_eq!(p.run(1), ["6400: off 1", "6400: on 3", "6400: bend 2 to 2", "6400: bend 3 to 3"]);
        // A swap back sends it back, and a note with no bend is given one.
        let mut p = Play::new(data(with(json!([]))));
        p.run(50);
        p.s.swap(data(with(json!([[0, 0], [1, 4]])))).unwrap();
        assert_eq!(p.run(1).len(), 2);
        p.s.swap(data(with(json!([])))).unwrap();
        assert_eq!(p.run(1), ["6528: bend 1 to 0"]);
        assert!(p.run(100).is_empty());
    }

    // RENDER-44, RENDER-26a: a scheduler that grows at an activation takes over where each sounding
    // note's bend is: unchanged, it goes on with nothing sent; changed, it goes to the new one.
    #[test]
    fn a_grown_scheduler_goes_on_with_its_notes_bends() {
        let line = json!([[0, 0], [0.5, 2], [1, 1]]);
        let grown = |bend: Value| {
            let mut p = Play::new(data(json!([note(60, 0, 2, line.clone())])));
            p.run(50);
            let mut ns: Vec<Value> = (0..300).map(|k| note((k % 100) as u8, 8, 1, json!([[0, 1]]))).collect();
            ns.push(note(60, 0, 2, bend));
            let mut big = NoteScheduler::new(data(json!(ns)));
            assert!(big.caps().bends > p.s.caps().bends);
            big.take_state(&p.s);
            p.s = big;
            p.t.enter();
            p.run(375)
        };
        assert_eq!(grown(line.clone()), ["12000: bend 1 to 1 in 12000", "48000: off 1"]);
        assert_eq!(grown(json!([[0, -1]])), ["6400: bend 1 to -1", "48000: off 1"]);
    }

    // RENDER-44, the design's test 9: a tempo change written inside a bent note, a step and a ramp of
    // steps: the bend has a point at the change, on the line in beats, so it is straight in beats.
    #[test]
    fn a_tempo_change_in_a_bent_note_keeps_its_line_straight_in_beats() {
        let tempo = r#"{"tempo": [{"beat": 0, "bpm": 120}, {"beat": 0.5, "bpm": 60}, {"beat": 3, "bpm": 90}]}"#;
        let tempo = m2_song::Arrangement::read(tempo).unwrap().tempo_map();
        let d = data_in(json!([note(60, 0.25, 1.5, json!([[0, 0], [1, 2]]))]), &tempo);
        // A quarter of a beat at 120 (6 000 frames) then three at 60 (36 000).
        let mut p = Play::new(d);
        assert_eq!(p.run(600), ["6000: on 1", "6000: bend 1 to 0.5 in 6000", "12000: bend 1 to 2 in 36000", "72000: off 1"]);
        // A change on a point, and one in a level part, add nothing.
        let d = data_in(json!([note(60, 0, 1.5, json!([[0, 0], [0.5, 2], [1.5, 2]]))]), &tempo);
        assert_eq!(Play::new(d).run(700), ["0: on 1", "0: bend 1 to 2 in 12000", "60000: off 1"]);
    }

    /// What the scheduler sends for the one note of `data`: the bend it has on its first frame, once
    /// that frame's events are in, the highest from there to the frame of its Off, and those frames. A
    /// line counts to its very end, though a step there leaves it a sample before.
    fn heard(data: Arc<NotesData>) -> (f32, f32, u64) {
        let (mut p, mut line, mut on) = (Play::new(data), Bend::default(), None);
        let (mut first, mut highest) = (0.0, f32::MIN);
        for block in 0..4_000 {
            p.s.run(&p.t.advance(), &mut p.next);
            let events = p.s.events().as_slice();
            for k in 0..crate::BLOCK as u32 {
                let t = block * crate::BLOCK as u64 + k as u64;
                let mut off = false;
                if on.is_some() {
                    highest = highest.max(line.at(t));
                }
                for e in events.iter().filter(|e| e.frame() == k) {
                    match *e {
                        Event::On { .. } => on = Some(t),
                        Event::Off { .. } => off = true,
                        Event::NoteExpression { value, length, .. } => line = Bend { start: t, len: length, from: line.at(t), to: value },
                        ref e => panic!("{e:?}"),
                    }
                }
                let Some(start) = on else { continue };
                if t == start {
                    first = line.at(t);
                }
                highest = highest.max(line.at(t));
                if off {
                    return (first, highest, t - start);
                }
            }
        }
        panic!("the note never ends");
    }

    // WEB-55, RENDER-44: the bend a note is said to start with, and the highest it is said to get, are
    // those of the events its lane sends, on their samples: points on its first sample are all there as
    // it starts, the last of them last; a line that ends on the sample of its Off is there at its top,
    // and a step there never comes; points outside it count only as far as the line to them.
    #[test]
    fn a_bends_highest_is_the_most_it_gets_in_its_note() {
        let at_120 = TempoMap::constant(120.0);
        let changes = r#"{"tempo": [{"beat": 0, "bpm": 120}, {"beat": 0.000015, "bpm": 20}]}"#;
        let slows = m2_song::Arrangement::read(changes).unwrap().tempo_map();
        let drop = json!([[0.5, 1], [1, 3], [1, -2]]);
        // A note from `start`, of `length` beats, in a clip from beat 0: with what bend, and how high.
        for (start, length, bend, tempo, first, highest) in [
            (0.0, 2.0, json!([]), &at_120, 0.0, 0.0),
            (0.0, 2.0, json!([[0, -3]]), &at_120, -3.0, -3.0),
            (0.0, 2.0, json!([[0.5, 0], [1, 7], [1.5, 0]]), &at_120, 0.0, 7.0),
            (0.0, 2.0, json!([[0, 0], [4, 12]]), &at_120, 0.0, 6.0),
            (0.0, 2.0, json!([[2, 0], [2, 5]]), &at_120, 0.0, 0.0),
            (0.0, 2.0, json!([[2.5, 0], [3, 12]]), &at_120, 0.0, 0.0),
            // Down from 3, with a dip under 0 it comes back from.
            (0.0, 2.0, json!([[0, 3], [1, -2], [1.5, 1]]), &at_120, 3.0, 3.0),
            // Its start hidden by its clip's edge, further along the bend each time (FMT-26, NOTE-10).
            (0.0, 4.0, drop.clone(), &at_120, 1.0, 3.0),
            (-0.5, 4.0, drop.clone(), &at_120, 1.0, 3.0),
            (-0.75, 4.0, drop.clone(), &at_120, 2.0, 3.0),
            (-1.0, 4.0, drop.clone(), &at_120, -2.0, -2.0),
            (-2.0, 4.0, drop, &at_120, -2.0, -2.0),
            // A quarter of a sample after its start; three points on that sample; a whole one after.
            (0.0, 1.0, json!([[0, 0], [0.00001, 1]]), &at_120, 1.0, 1.0),
            (0.0, 1.0, json!([[0, 0], [0.000005, 5], [0.00001, 1]]), &at_120, 1.0, 1.0),
            (0.0, 1.0, json!([[0, 0], [1.0 / 24_000.0, 1]]), &at_120, 0.0, 1.0),
            // A quarter of a sample past its end, and a whole one.
            (0.0, 0.25, json!([[0, 0], [0.2499, 0], [0.25001, 12]]), &at_120, 0.0, 12.0),
            (0.0, 0.25, json!([[0, 0], [0.25, 0], [6_001.0 / 24_000.0, 12]]), &at_120, 0.0, 0.0),
            // The tempo changes a third of a sample into the line, three eighths of the way up it.
            (0.0, 1.0, json!([[0, 0], [0.00004, 2]]), &slows, 0.75, 2.0),
        ] {
            let d = data_in(json!([note(60, start, length, bend.clone())]), tempo);
            let said: Vec<PlayedNote> = d.played().collect();
            let [n] = said[..] else { panic!("{said:?}") };
            assert_eq!((n.pitch, n.bend, n.highest), (60.0, first, highest), "a note at {start} for {length}, bent {bend}");
            assert_eq!(heard(d), (n.bend, n.highest, n.held), "a note at {start} for {length}, bent {bend}");
        }
    }

    // RENDER-44, NOTE-10: a note whose clip hides its start plays its bend from part-way along, at the
    // value it has there; what is before isn't heard.
    #[test]
    fn a_note_its_clip_cuts_starts_part_way_along() {
        let cut = |start: f64, bend: Value| {
            let v = json!({"clips": [{"id": "c", "start": 1, "length": 4, "notes": [note(60, start, 1, bend)]}]});
            let LaneData::Notes(c) = LaneData::read(&v.to_string(), &LaneKind::Notes).unwrap() else { unreachable!() };
            Play::new(Arc::new(NotesData::build(&c, &TempoMap::constant(120.0), RATE))).run(400)
        };
        assert_eq!(
            cut(-0.25, json!([[0, 0], [0.5, 2]])),
            ["24000: on 1", "24000: bend 1 to 1", "24000: bend 1 to 2 in 6000", "42000: off 1"]
        );
        assert_eq!(cut(-0.5, json!([[0, 0], [0.25, 2]])), ["24000: on 1", "24000: bend 1 to 2", "36000: off 1"]);
        assert_eq!(cut(-0.5, json!([[0, 1], [0.25, 0]])), ["24000: on 1", "36000: off 1"], "it is back at 0 by then");
    }

    // RENDER-44, FEED-2, GAME-14: a feed's notes bend as a clip's do, and so do a stinger's, from the
    // frame the stinger starts.
    #[test]
    fn a_feeds_and_a_stingers_notes_bend_too() {
        let bend = vec![(0.0, -1.0), (0.25, 0.0)];
        let mut p = Play::new(Arc::new(NotesData::empty()));
        let feed = |bend: &[(f64, f64)]| {
            let n = Note { pitch: 60.0, start: 0.25, length: 0.5, velocity: 0.8, bend: bend.to_vec() };
            Arc::new(NotesData::feed(&[n], &TempoMap::constant(120.0), RATE))
        };
        p.s.swap_feed(feed(&bend)).unwrap();
        assert_eq!(p.run(60), ["6000: on 1", "6000: bend 1 to -1", "6000: bend 1 to 0 in 6000"]);
        p.s.swap_feed(feed(&bend)).unwrap();
        assert!(p.run(1).is_empty(), "the same feed");
        p.s.swap(data(json!([]))).unwrap();
        assert!(p.run(1).is_empty(), "the clips' swap isn't its");
        p.s.swap_feed(feed(&[])).unwrap();
        assert_eq!(p.run(100), ["7936: bend 1 to 0", "18000: off 1"]);
        // A stinger, 100 frames after the third block's line, with two notes; the transport plays none.
        let notes = |top: Value| json!([note(60, 0, 0.5, json!([[0, -1], [0.25, 0]])), note(64, 0.25, 0.5, top)]);
        let mut p = Play::new(data(notes(json!([[0, 0], [1, 4]]))));
        p.s.set_stinger(true);
        assert!(p.run(3).is_empty());
        p.s.stinger(100, 0);
        assert_eq!(p.run(60), ["484: on 1", "484: bend 1 to -1", "484: bend 1 to 0 in 6000", "6484: on 2", "6484: bend 2 to 4 in 24000"]);
        // Its data swapped for the same: nothing. For another bend: it goes there, and on.
        p.s.swap(data(notes(json!([[0, 0], [1, 4]])))).unwrap();
        assert!(p.run(1).is_empty(), "the same data");
        p.s.swap(data(notes(json!([[0, 1], [0.5, 1], [0.5, 2]])))).unwrap();
        assert_eq!(p.run(200), ["8192: bend 2 to 1", "12484: off 1", "18484: off 2"], "the step falls where it ends");
        // Another take replaces it: its notes end, and the new ones start bent.
        p.s.stinger(100, 0);
        p.run(60);
        p.s.stinger(100, 0);
        let at = p.block * 128 + 100;
        assert_eq!(
            p.run(1),
            [
                format!("{at}: off 3"),
                format!("{at}: off 4"),
                format!("{at}: on 5"),
                format!("{at}: bend 5 to -1"),
                format!("{at}: bend 5 to 0 in 6000")
            ]
        );
    }

    // RENDER-44, ABI-8: a lane's room counts its bends: two for each bent note of the most sounding at
    // once, and the most events in any 128 frames. A swap that needs more is refused, as one with more
    // notes is.
    #[test]
    fn a_lanes_room_counts_its_bends() {
        assert_eq!(data(json!([note(60, 0, 1, json!([]))])).needs(), Caps { sounding: 1, ons: 1, bends: 0 });
        // A jump and a line at its start.
        assert_eq!(data(json!([note(60, 0, 1, json!([[0, 1], [1, 0]]))])).needs(), Caps { sounding: 1, ons: 1, bends: 4 });
        // Three notes, two bent and one of those after the other: one bent at once, and two events.
        let ns = json!([note(60, 0, 1, json!([[0, 1], [1, 0]])), note(60, 1, 1, json!([[0, 1]])), note(64, 0, 2, json!([]))]);
        assert_eq!(data(ns).needs(), Caps { sounding: 2, ons: 2, bends: 4 });
        // A shake of a point every 12 frames, its line's start at 0: 11 lines start in 128 frames.
        let shake: Vec<(f64, f64)> = (0..100).map(|i| (i as f64 / 2000.0, (i % 2) as f64)).collect();
        assert_eq!(data(json!([note(60, 0, 1, json!(shake))])).needs(), Caps { sounding: 1, ons: 1, bends: 2 + 11 });
        let mut s = NoteScheduler::new(data(json!([])));
        let chord = |n: usize| data(Value::Array((0..n).map(|k| note(k as u8, 0.0, 1.0, json!([[0, 1]]))).collect()));
        assert_eq!(chord(21).needs().bends, 63);
        assert!(s.swap(chord(21)).is_ok());
        assert!(s.swap(chord(22)).is_err(), "66 bends, past the 64 every lane has room for");
        assert_eq!(NoteScheduler::new(chord(22)).caps(), Caps { bends: 66, ..Caps::FLOOR });
        assert_eq!(Caps::FLOOR.with_feed().bends, 96);
    }

    /// A little generator of numbers, the same every run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % n
        }

        /// A lane of notes close together, most of them bent, their points often on one frame.
        fn notes(&mut self, most: u64) -> Value {
            let n = self.roll(most);
            let one = |d: &mut Dice| {
                let points: Vec<(f64, f64)> = (0..d.roll(6)).map(|_| (d.roll(40) as f64 / 100.0 - 0.05, d.roll(9) as f64 - 4.0)).collect();
                note(60 + d.roll(3) as u8, d.roll(20) as f64 / 40.0, (1 + d.roll(12)) as f64 / 40.0, json!(points))
            };
            Value::Array((0..n).map(|_| one(self)).collect())
        }
    }

    // RENDER-14, RENDER-44: whatever is swapped, looped, jumped to or fed while it plays, a lane's
    // events are in the order of one frame, no bend comes before its note's On or at its Off or later,
    // each voice is where its note's data says at every block's start, and no buffer grows.
    #[test]
    fn bends_keep_their_order_and_their_place_whatever_happens() {
        let mut d = Dice(7);
        let mut bends = 0;
        for round in 0..200 {
            let first = d.notes(16);
            let mut p = Play::new(data(first));
            let room = p.s.events().capacity();
            // Each sounding note's line, as a voice keeps it.
            let mut on: std::collections::HashMap<u32, Bend> = Default::default();
            for block in 0..220u64 {
                match d.roll(14) {
                    // One that needs more room is refused, and the lane goes on as it was.
                    0 => drop(p.s.swap(data(d.notes(16)))),
                    1 => {
                        let notes: Vec<Note> = serde_json::from_value(d.notes(8)).unwrap();
                        let mut feed = Arc::new(NotesData::feed(&notes, &TempoMap::constant(120.0), RATE));
                        if !FEED.fits(feed.needs()) {
                            feed = Arc::new(NotesData::empty());
                        }
                        p.s.swap_feed(feed).unwrap();
                    }
                    2 => p.cmd(Cmd::Seek(d.roll(20) as f64 / 40.0)),
                    3 if d.roll(3) == 0 => p.cmd(Cmd::Stop),
                    3 | 4 => p.cmd(Cmd::Play),
                    5 => p.cmd(Cmd::Loop(Some((0.0, (1 + d.roll(20)) as f64 / 40.0)))),
                    6 => p.cmd(Cmd::Loop(None)),
                    _ => {}
                }
                let runs = p.t.advance();
                p.s.run(&runs, &mut p.next);
                let ev = p.s.events().as_slice();
                let rank = |e: &Event| match e {
                    Event::Midi { .. } => 0,
                    Event::Off { .. } => 1,
                    Event::On { .. } => 2,
                    _ => 3,
                };
                assert!(ev.windows(2).all(|w| (w[0].frame(), rank(&w[0])) <= (w[1].frame(), rank(&w[1]))), "round {round}: {ev:?}");
                for e in ev {
                    let at = block * 128 + e.frame() as u64;
                    match *e {
                        Event::On { id, .. } => assert!(on.insert(id, Bend::default()).is_none()),
                        Event::Off { id, .. } => assert!(on.remove(&id).is_some(), "round {round}: an Off alone"),
                        Event::NoteExpression { id, value, length, .. } => {
                            bends += 1;
                            let b = on.get_mut(&id).unwrap_or_else(|| panic!("round {round}: a bend for {id}, which doesn't sound"));
                            *b = Bend { start: at, len: length, from: b.at(at), to: value };
                        }
                        _ => {}
                    }
                }
                assert_eq!(on.len(), p.s.held());
                // Where the block ends, each note is where its data has it.
                let clock = (block + 1) * 128;
                let now = p.t.pos();
                for s in &p.s.sounding {
                    let d = if s.key.clip == ClipKey::Feed { &p.s.feed } else { &p.s.data };
                    let n = d.notes[d.group(&s.key)[s.ord as usize] as usize];
                    let mine = &d.bends[n.bends.0 as usize..n.bends.1 as usize];
                    let last = mine.iter().rev().find(|b| b.start < now).copied().unwrap_or_default();
                    let (is, want) = (on[&s.id].at(clock), last.at(now));
                    assert!((is - want).abs() < 1e-4, "round {round}, block {block}: note {} is at {is}, not {want}", s.id);
                }
                assert_eq!((p.s.events().capacity(), p.s.events().dropped_ons()), (room, 0));
            }
        }
        assert!(bends > 5_000, "{bends} bends");
    }
}
