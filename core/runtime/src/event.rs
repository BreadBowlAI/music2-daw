//! Events (RENDER-12, RENDER-14): what reaches instruments, per block, stamped with the frame
//! in the block. The shape is reserved whole; note on and note off are produced, a note's pitch on its
//! way for its bend (RENDER-44), and `Midi` for a lane's pitch wheel and mod wheel from live input (D8
//! of track pm).

/// The **live bit** of a note's id (RENDER-14): a key played live has it, and a note effect's guard
/// keeps it on the notes it gives from one, so a note effect tells a key from a clip's note. Ids come
/// from the engine's one counter, which wraps below it.
pub const LIVE_BIT: u32 = 1 << 31;

/// The id the engine's counter `next` holds, which it moves on, wrapping below [`LIVE_BIT`] to 1.
pub(crate) fn take_id(next: &mut u32) -> u32 {
    let id = *next;
    *next = if id + 1 >= LIVE_BIT { 1 } else { id + 1 };
    id
}

/// What a note expression changes: its pitch is its bend (RENDER-44). The other two are carried and
/// nothing sends them yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expression {
    Pitch,
    Pressure,
    Timbre,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// `from_pitch`: glide and legato (later).
    On {
        frame: u32,
        id: u32,
        pitch: f32,
        velocity: f32,
        from_pitch: Option<f32>,
    },
    /// `velocity`: release velocity.
    Off {
        frame: u32,
        id: u32,
        velocity: f32,
    },
    /// `kind` of note `id` goes to `value` in a straight line, `length` samples long, or at once when
    /// it is 0. A pitch is in semitones from the note's own.
    NoteExpression {
        frame: u32,
        id: u32,
        kind: Expression,
        value: f32,
        length: u32,
    },
    Param {
        frame: u32,
        id: u32,
        value: f32,
    },
    Midi {
        frame: u32,
        bytes: [u8; 3],
    },
}

impl Event {
    pub fn frame(&self) -> u32 {
        match *self {
            Event::On { frame, .. }
            | Event::Off { frame, .. }
            | Event::NoteExpression { frame, .. }
            | Event::Param { frame, .. }
            | Event::Midi { frame, .. } => frame,
        }
    }

    /// The event as a kernel reads it (ABI-8, `docs/kernel-abi.md`): six 4-byte words, the kind
    /// (0 On, 1 Off, 2 note expression, 3 param, 4 MIDI), the frame in the block, the note's id, and
    /// three values: an On's pitch, velocity and `from_pitch` (NaN for none); an Off's release
    /// velocity; a note expression's kind (0 pitch, 1 pressure, 2 timbre), value and length; a param's
    /// value; a MIDI message's three bytes in the low bytes of the first. Unused words are 0.
    pub(crate) fn words(&self) -> [u32; 6] {
        match *self {
            Event::On { frame, id, pitch, velocity, from_pitch } => {
                [0, frame, id, pitch.to_bits(), velocity.to_bits(), from_pitch.unwrap_or(f32::NAN).to_bits()]
            }
            Event::Off { frame, id, velocity } => [1, frame, id, velocity.to_bits(), 0, 0],
            Event::NoteExpression { frame, id, kind, value, length } => {
                let kind = match kind {
                    Expression::Pitch => 0,
                    Expression::Pressure => 1,
                    Expression::Timbre => 2,
                };
                [2, frame, id, kind, value.to_bits(), length]
            }
            Event::Param { frame, id, value } => [3, frame, id, value.to_bits(), 0, 0],
            Event::Midi { frame, bytes: [a, b, c] } => [4, frame, 0, u32::from_le_bytes([a, b, c, 0]), 0, 0],
        }
    }

    /// At one frame, the wheels come first (RENDER-14: before the notes), then offs, so a key can
    /// be struck again at the frame it was let go, then ons, then where a note's pitch goes, so one
    /// that starts bent is on to take it.
    fn rank(&self) -> u8 {
        match self {
            Event::Midi { .. } => 0,
            Event::Off { .. } => 1,
            Event::On { .. } | Event::Param { .. } => 2,
            Event::NoteExpression { .. } => 3,
        }
    }
}

/// One block's events, in time order. Its capacity is fixed when it is made: pushing never
/// allocates (RENDER-28). A full buffer refuses an On and counts it; the rest always have room,
/// because a scheduler sizes the buffer for one Off per note it can hold, its notes' bends, and one
/// event per wheel.
#[derive(Debug)]
pub struct Events {
    buf: Vec<Event>,
    /// Room to sort in.
    spare: Vec<Event>,
    dropped_ons: u32,
}

impl Events {
    pub fn with_capacity(n: usize) -> Events {
        Events { buf: Vec::with_capacity(n), spare: Vec::with_capacity(n), dropped_ons: 0 }
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    /// Whether `n` more events fit.
    pub fn room(&self, n: usize) -> bool {
        self.buf.len() + n <= self.buf.capacity()
    }

    /// Add `e`; false when there is no room (an On is then counted as dropped).
    pub fn push(&mut self, e: Event) -> bool {
        if !self.room(1) {
            debug_assert!(matches!(e, Event::On { .. }), "an Off, a bend or a wheel must always have room");
            self.drop_on();
            return false;
        }
        self.buf.push(e);
        true
    }

    /// Count an On that was dropped for want of room.
    pub fn drop_on(&mut self) {
        self.dropped_ons += 1;
    }

    /// Ons dropped since the buffer was made.
    pub fn dropped_ons(&self) -> u32 {
        self.dropped_ons
    }

    pub fn as_slice(&self) -> &[Event] {
        &self.buf
    }

    pub fn capacity(&self) -> usize {
        self.buf.capacity()
    }

    /// Put the events in time order, at each frame the wheels, offs, ons, then note expressions
    /// (RENDER-14), keeping the order they were pushed in otherwise.
    pub fn sort(&mut self) {
        sort(&mut self.buf, &mut self.spare, |e| (e.frame(), e.rank()));
    }
}

/// Sort `b` by `key`, keeping the order of equals, in `spare`'s room, which holds as many: a stable
/// library sort may allocate. Short runs by insertion, as the buffer is nearly sorted, then merged two
/// by two where they aren't in order already.
fn sort<K: PartialOrd>(b: &mut [Event], spare: &mut Vec<Event>, mut key: impl FnMut(&Event) -> K) {
    const RUN: usize = 8;
    for run in b.chunks_mut(RUN) {
        for i in 1..run.len() {
            let (mut j, k) = (i, key(&run[i]));
            while j > 0 && key(&run[j - 1]) > k {
                run.swap(j - 1, j);
                j -= 1;
            }
        }
    }
    let mut half = RUN;
    while half < b.len() {
        for two in b.chunks_mut(2 * half).filter(|two| two.len() > half) {
            if key(&two[half - 1]) <= key(&two[half]) {
                continue;
            }
            spare.clear();
            spare.extend_from_slice(&two[..half]);
            let (mut l, mut r) = (0, half);
            // Once the left run is placed, what is left of the right one is where it belongs.
            for to in 0..two.len() {
                if l == half {
                    break;
                }
                let right = r < two.len() && key(&two[r]) < key(&spare[l]);
                two[to] = if right { two[r] } else { spare[l] };
                (l, r) = if right { (l, r + 1) } else { (l + 1, r) };
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(frame: u32, id: u32) -> Event {
        Event::On { frame, id, pitch: 60.0, velocity: 1.0, from_pitch: None }
    }

    fn off(frame: u32, id: u32) -> Event {
        Event::Off { frame, id, velocity: 0.0 }
    }

    // RENDER-14: events are in time order, offs first at a frame, stable otherwise; a full
    // buffer drops Ons, counted, and never reallocates.
    #[test]
    fn sorted_stable_and_fixed() {
        let mut e = Events::with_capacity(6);
        for x in [off(9, 1), on(3, 2), on(9, 3), off(9, 4), on(3, 5), off(0, 6)] {
            assert!(e.push(x));
        }
        e.sort();
        assert_eq!(e.as_slice(), [off(0, 6), on(3, 2), on(3, 5), off(9, 1), off(9, 4), on(9, 3)]);
        assert!(!e.push(on(10, 7)));
        assert_eq!((e.dropped_ons(), e.capacity()), (1, 6));
    }

    // RENDER-28, RENDER-44: each bent note pushes its own events in order, one note after another. However
    // many notes bend at once, they are sorted as the library's stable sort sorts them, in the room there
    // is, and the work grows with the events, not with their square: 128 notes that move at every frame
    // are looked at 40 times each at most, where comparing each with each is 4 000.
    #[test]
    fn many_bends_are_sorted_in_time() {
        let bends = |notes: u32, every: usize| {
            (0..notes).flat_map(move |id| {
                let to = move |f| Event::NoteExpression { frame: f, id, kind: Expression::Pitch, value: f as f32, length: 0 };
                std::iter::once(on(id % 7, id)).chain((id % 7..128).step_by(every).map(to)).chain([off(127, id)])
            })
        };
        for (notes, every) in [(0, 1), (1, 1), (2, 1), (3, 50), (31, 9), (32, 1), (33, 7), (128, 1)] {
            let mut b: Vec<Event> = bends(notes, every).collect();
            let (mut want, mut spare, mut looks) = (b.clone(), Vec::with_capacity(b.len()), 0usize);
            want.sort_by_key(|e| (e.frame(), e.rank()));
            let room = spare.capacity();
            sort(&mut b, &mut spare, |e| {
                looks += 1;
                (e.frame(), e.rank())
            });
            assert_eq!(b, want, "{notes} notes, every {every}");
            assert_eq!(spare.capacity(), room, "nothing is allocated");
            assert!(looks <= 40 * b.len(), "{notes} notes, every {every}: {looks} looks at {} events", b.len());
        }
    }

    // ABI-8, RENDER-14, RENDER-44: a note expression of each kind is carried with its length: after the
    // Ons at its frame, in the order it was sent, as six words, and through a note delay (RENDER-18).
    #[test]
    fn a_note_expression_of_each_kind_keeps_its_place_and_its_length() {
        let to = |frame, kind, value, length| Event::NoteExpression { frame, id: 2, kind, value, length };
        let said =
            [to(5, Expression::Timbre, 0.25, 0), to(5, Expression::Pressure, 1.0, 64), to(5, Expression::Pitch, -1.5, 4_000_000_000)];
        let wheel = Event::Midi { frame: 5, bytes: [0xE0, 0, 64] };
        let mut e = Events::with_capacity(8);
        for x in said.into_iter().chain([on(5, 2), off(5, 1), wheel, on(4, 1), off(6, 2)]) {
            e.push(x);
        }
        e.sort();
        let want = [on(4, 1), wheel, off(5, 1), on(5, 2), said[0], said[1], said[2], off(6, 2)];
        assert_eq!(e.as_slice(), want);
        assert_eq!(
            said.map(|e| e.words()),
            [[2, 5, 2, 2, 0.25f32.to_bits(), 0], [2, 5, 2, 1, 1.0f32.to_bits(), 64], [2, 5, 2, 0, (-1.5f32).to_bits(), 4_000_000_000]]
        );
        let mut line = crate::delay::NoteLine::new(200, 8, 0);
        let mut out = Events::with_capacity(16);
        line.process(0, e.as_slice(), &mut out);
        assert!(out.as_slice().is_empty());
        line.process(128, &[], &mut out);
        // 200 samples late: 77 into the next block.
        assert_eq!(
            out.as_slice()[4..7],
            [to(77, Expression::Timbre, 0.25, 0), to(77, Expression::Pressure, 1.0, 64), to(77, Expression::Pitch, -1.5, 4_000_000_000)]
        );
    }
}
