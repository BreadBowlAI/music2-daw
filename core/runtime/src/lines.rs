//! The music's lines (GAME-11): a beat line at each beat of the meter's unit (each quarter in 4/4,
//! each eighth in 6/8), a bar line at each bar's first, each at its beat's frame by the notes'
//! formula ([`frame_of`]). The metronome clicks on them (gaps #19), a move to a part and a stinger
//! wait for the next one (GAME-12, GAME-14), and a page is told each as it plays (GAME-15): one
//! grid, so what a game is told and what it hears agree. Plain arithmetic: no allocation, no lock
//! (RENDER-28).

use m2_song::{Arrangement, TempoMap};

use crate::transport::frame_of;

/// How far a grid point may sit outside the beats looked at and still be looked at: its frame
/// decides.
const SLACK: f64 = 1e-6;

/// Each line whose frame is in `[a, b)`, in order: its frame, its beat, and whether it starts a
/// bar. A meter's grid is every `4 / unit` quarter notes from its start, and a meter change falls
/// on a bar line of the meter before it, which is one of its grid points, so walking from point to
/// point by the step of the meter at each meets every meter's grid.
pub fn grid(tempo: &TempoMap, arr: &Arrangement, rate: f64, a: u64, b: u64, hit: &mut dyn FnMut(u64, f64, bool)) {
    let lo = tempo.beat_at(a as f64 / rate) - SLACK;
    let hi = tempo.beat_at(b as f64 / rate) + SLACK;
    let m = arr.meter_at(lo.max(0.0));
    let step = 4.0 / m.unit as f64;
    let mut g = m.beat + ((lo - m.beat) / step).ceil() * step;
    while g <= hi {
        let frame = frame_of(tempo, g, rate);
        if (a..b).contains(&frame) {
            hit(frame, g, starts_bar(arr, g));
        }
        g += 4.0 / arr.meter_at(g).unit as f64;
    }
}

/// Whether the grid point at `beat` starts a bar.
fn starts_bar(arr: &Arrangement, beat: f64) -> bool {
    arr.bar_at(beat).1.abs() < 1e-9
}

/// The first line at frame `from` or after: a bar line when `bar`, else a beat line. Its frame and
/// its beat.
pub fn next(tempo: &TempoMap, arr: &Arrangement, rate: f64, from: u64, bar: bool) -> (u64, f64) {
    let lo = (tempo.beat_at(from as f64 / rate) - SLACK).max(0.0);
    let m = arr.meter_at(lo);
    let step = if bar { m.bar() } else { 4.0 / m.unit as f64 };
    let mut g = m.beat + ((lo - m.beat) / step).ceil() * step;
    loop {
        let frame = frame_of(tempo, g, rate);
        if frame >= from {
            return (frame, g);
        }
        let m = arr.meter_at(g);
        g += if bar { m.bar() } else { 4.0 / m.unit as f64 };
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const RATE: f64 = 48_000.0;

    fn arr(v: serde_json::Value) -> Arrangement {
        Arrangement::read(&v.to_string()).unwrap()
    }

    /// Every line in `[a, b)` by the grid, as (frame, beat, bar).
    fn all(tempo: &TempoMap, a: &Arrangement, from: u64, to: u64) -> Vec<(u64, f64, bool)> {
        let mut out = vec![];
        grid(tempo, a, RATE, from, to, &mut |f, b, bar| out.push((f, b, bar)));
        out
    }

    // GAME-11: the next line is the grid's first at or after the frame, of either kind, in 4/4, in
    // 6/8 and across a meter change; a line on the frame itself is next.
    #[test]
    fn the_next_line_is_the_grids_first() {
        let a = arr(
            json!({"tempo": [{"beat": 0, "bpm": 70}], "meter": [{"beat": 0, "beats": 4, "unit": 4}, {"beat": 8, "beats": 6, "unit": 8}]}),
        );
        let tempo = a.tempo_map();
        let lines = all(&tempo, &a, 0, frame_of(&tempo, 26.0, RATE));
        let beats: Vec<f64> = lines.iter().map(|l| l.1).collect();
        assert_eq!(&beats[..10], [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 8.5], "quarters in 4/4, then eighths in 6/8");
        let bars: Vec<f64> = lines.iter().filter(|l| l.2).map(|l| l.1).collect();
        assert_eq!(bars, [0.0, 4.0, 8.0, 11.0, 14.0, 17.0, 20.0, 23.0], "a bar of 6/8 is three quarters");
        for from in (0..frame_of(&tempo, 19.0, RATE)).step_by(9_973) {
            let first = |bar: bool| lines.iter().find(|l| l.0 >= from && (!bar || l.2)).map(|l| (l.0, l.1)).unwrap();
            assert_eq!(next(&tempo, &a, RATE, from, false), first(false), "the next beat line from frame {from}");
            assert_eq!(next(&tempo, &a, RATE, from, true), first(true), "the next bar line from frame {from}");
        }
        let four = frame_of(&tempo, 4.0, RATE);
        assert_eq!(next(&tempo, &a, RATE, four, true), (four, 4.0), "a line on the frame is the next");
        assert_eq!(next(&tempo, &a, RATE, four + 1, true).1, 8.0);
        assert_eq!(next(&tempo, &a, RATE, four + 1, false).1, 5.0);
    }
}
