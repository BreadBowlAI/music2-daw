//! PACK-37: the rotary speaker: its rotors' speeds and ramps, the mod wheel, its cabinet (the horn's
//! paths off its walls, its beam, the drum), its mics and their distance, the room, the brake, its
//! amp's sag, its crossover and balance, its clock, and what every kernel guarantees.

use m2_kernel::Cfg;

use super::*;
use crate::Rotary;
use crate::rotary::{Rotor, direct_delay};

const NAMES: [&str; 11] = ["in", "speed", "wheel", "balance", "ramp", "drive", "spread", "distance", "room", "brake", "playing"];
const IN: usize = 0;
const SPEED: usize = 1;
const WHEEL: usize = 2;
const BALANCE: usize = 3;
const RAMP: usize = 4;
const DRIVE: usize = 5;
const SPREAD: usize = 6;
const DISTANCE: usize = 7;
const ROOM: usize = 8;
const BRAKE: usize = 9;
const PLAYING: usize = 10;

fn rotary_patch(changes: &[(usize, f32)]) -> Vec<f32> {
    patch("rotary", &NAMES, changes)
}

/// A sine at `hz` (0.3 high) through the rotary, from the first sample, `frames` long.
fn through(p: &[f32], hz: f32, frames: usize, split: usize) -> Played {
    let p = p.to_vec();
    play_at::<Rotary>(SR, 1, frames, split, &move |port, _, t| {
        if port == IN { 0.3 * (std::f32::consts::TAU * hz * t as f32 / SR).sin() } else { p[port] }
    })
}

fn side(x: &Played, c: usize) -> Vec<f32> {
    x.main().iter().map(|f| f[c]).collect()
}

// PACK-37: once at speed, the horn turns at 0.8 Hz slow and 6.6 fast, the drum at 0.67 and 5.95:
// each mic hears its level rise and fall that often. Measured: the horn's 6.6 fast on two recordings
// of a Hammond through a Leslie (Wikimedia Commons, public domain: LeslieCabinetSlowFastSlow.ogg 6.59
// Hz, LezlieCabinetSequence.ogg 6.60 and 6.61 Hz; 6.75 before, which they contradict); the drum's 5.95
// fast as Herrera, Hanson and Abel measured a Leslie 122 ("Discrete Time Emulation of the Leslie
// Speaker", AES 127th Convention, 2009: 5.955 Hz); the drum's 0.67 slow as John Fisher measured a
// Leslie 147 (HammondWiki, LeslieRotationSpeed: 40 RPM). The horn's slow speed was 0.67 (Herrera et
// al.'s 0.672); every owner who measured a 122 or a 147 found the horn faster than the drum at both
// speeds, 46 to 48 RPM slow (Fisher's 147 48, Sampson's 122XB 46, Leslie's own 2101mk2 "122" 46), so it
// is 0.8 (organ3 research, leslie.md facts 2, 3, 5 and 7). Read at mics 90° apart, 1.2 m back
// (beside the cabinet, as by default, a 4 kHz sine's level rises and falls four times a turn).
#[test]
fn the_rotors_turn_at_their_speeds() {
    for (hz, slow, fast) in [(4000.0, 0.8, 6.6), (150.0, 0.67, 5.95)] {
        for (speed, want) in [(0.0, slow), (1.0, fast)] {
            // Past the drum's slowest ramp, then 20 s to measure.
            let p = rotary_patch(&[(SPEED, speed), (RAMP, 0.25), (SPREAD, 0.5), (DISTANCE, 1.2), (ROOM, 0.6)]);
            let x = side(&through(&p, hz, s(25.0), BLOCK), 0);
            let got = wobble_hz(&x[s(5.0)..], SR, 0.4, 9.0);
            assert!((got / want - 1.0).abs() < 0.02, "{hz} Hz at speed {speed}: turns at {got} Hz, not {want}");
        }
    }
}

// PACK-37: the horn heads for a new speed in about a second, the drum over seconds, as on the
// recording LeslieCabinetSlowFastSlow.ogg (Wikimedia Commons, public domain): its rotors' rates over
// time, fitted, put the horn 90% of the way from slow to fast in 1.25 s and back in 1.48 s, and the
// drum in about 7.3 s up (its median rate turn by turn) and 6.6 s down (both from noisier data).
// Before, the horn did it in 0.37 and 0.74 s and the drum came down in 3.2 s (Herrera et al.'s time
// constants), which that recording contradicts. Times `ramp`; each within 2%, as before.
#[test]
fn the_horn_ramps_faster_than_the_drum() {
    let ninety = |mut r: Rotor, fast: bool, ramp: f32| {
        let (from, to) = if fast { (r.slow, r.fast) } else { (r.fast, r.slow) };
        let speed = fast as u8 as f32;
        r.hz = from;
        let mut t = 0.0;
        while (r.hz - from).abs() < 0.9 * (to - from).abs() {
            r.step(speed, ramp, 0.001);
            t += 0.001;
        }
        t
    };
    for (rotor, up, down) in [(Rotor::horn(), 1.25, 1.48), (Rotor::drum(), 7.3, 6.6)] {
        for ramp in [1.0, 2.0] {
            let (u, d) = (ninety(rotor, true, ramp), ninety(rotor, false, ramp));
            assert!((u / (up * ramp) - 1.0).abs() < 0.02, "up in {u} s, not {}", up * ramp);
            assert!((d / (down * ramp) - 1.0).abs() < 0.02, "down in {d} s, not {}", down * ramp);
        }
    }
    assert!(Rotor::horn().fast > 6.5 && Rotor::drum().slow < 0.7);
}

// PACK-37: the two rotors never turn together: at every setting of `speed` the horn turns at least
// 5% faster than the drum, as on every cabinet whose speeds were measured (fast 400 against 342 RPM,
// 405 against 395, 409 against 396; slow 48 against 40, 46 against 38: organ3 research, leslie.md
// fact 7), so their patterns drift through each other and never repeat turn by turn. Before, both
// turned at 0.67 Hz slow.
#[test]
fn the_horn_and_the_drum_never_lock() {
    for i in 0..=20 {
        let speed = i as f32 / 20.0;
        let (mut horn, mut drum) = (Rotor::horn(), Rotor::drum());
        for _ in 0..60_000 {
            horn.step(speed, 1.0, 0.001);
            drum.step(speed, 1.0, 0.001);
        }
        assert!(horn.hz >= 1.05 * drum.hz, "speed {speed}: the horn {:.3} Hz, the drum {:.3}", horn.hz, drum.hz);
    }
}

// ---------------------------------------------------------------- the cabinet

/// A partial at `f0` in `x`, every millisecond: its level (dB), and how far its frequency is from
/// `f0` (Hz): `x` turned down by `f0` and lowpassed at `band` Hz (a 4th-order Butterworth), its
/// phase's step from millisecond to millisecond.
fn partial(x: &[f32], f0: f64, band: f64) -> (Vec<f64>, Vec<f64>) {
    let (mut re, mut im) = (vec![0.0; x.len()], vec![0.0; x.len()]);
    for (i, &v) in x.iter().enumerate() {
        let a = std::f64::consts::TAU * f0 * i as f64 / SR as f64;
        re[i] = (v as f64 * a.cos()) as f32;
        im[i] = (-(v as f64) * a.sin()) as f32;
    }
    let (re, im) = (butter4(&re, SR, band, false), butter4(&im, SR, band, false));
    let ms = (SR / 1000.0) as usize;
    let (mut level, mut freq) = (vec![], vec![]);
    let mut last: Option<f64> = None;
    for i in (0..x.len()).step_by(ms) {
        let (a, b) = (re[i] as f64, im[i] as f64);
        level.push(10.0 * (a * a + b * b).max(1e-30).log10());
        let ph = b.atan2(a);
        if let Some(l) = last {
            let mut d = ph - l;
            while d > std::f64::consts::PI {
                d -= std::f64::consts::TAU;
            }
            while d < -std::f64::consts::PI {
                d += std::f64::consts::TAU;
            }
            freq.push(d / std::f64::consts::TAU * 1000.0);
        }
        last = Some(ph);
    }
    level.remove(0);
    (level, freq)
}

/// The sizes of the 1st to 5th harmonics of `v` (sampled every millisecond) at `rate` Hz, over the
/// whole turns it holds.
fn harmonics(v: &[f64], rate: f64) -> [f64; 5] {
    let n = ((v.len() as f64 / 1000.0 * rate).floor() / rate * 1000.0) as usize;
    let mut out = [0.0; 5];
    for (k, o) in out.iter_mut().enumerate() {
        let w = std::f64::consts::TAU * rate * (k + 1) as f64 / 1000.0;
        let (mut c, mut s) = (0.0, 0.0);
        for (i, &x) in v[..n].iter().enumerate() {
            c += x * (w * i as f64).cos();
            s += x * (w * i as f64).sin();
        }
        *o = 2.0 * (c * c + s * s).sqrt() / n as f64;
    }
    out
}

// PACK-37: a steady sine through the horn turning fast comes out as Kronland-Martinet and Voinier
// found an 800 Hz sine through a Leslie 122A (EURASIP JASMP 2008, as Friesen 2022 reproduces their
// figures: organ3 research, leslie.md fact 48), not as the plain sine-shaped vibrato and tremolo a
// horn alone would give: its pitch moves with strong 2nd to 5th harmonics of the horn's turn (together
// at least half its 1st), its level dips 10 dB or more under its median at some angles, and its pitch
// jumps most where its level dips (its swing there at least twice its mean). The cabinet's walls make
// it: the horn heard straight and off each wall, each path its own Doppler shift. A 1 kHz sine, the
// horn alone, the room off; at the near, middle and far mic, 45° off the front (beside the cabinet
// 1.5 m off, as by default, it hears a plainer vibrato: a gap).
#[test]
fn a_sine_through_the_cabinet_is_no_plain_vibrato() {
    let rate = Rotor::horn().fast as f64;
    for distance in [0.4, 0.8, 1.5] {
        let p = rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (BALANCE, 1.0), (ROOM, 0.0), (DISTANCE, distance), (SPREAD, 0.5)]);
        let x = side(&through(&p, 1000.0, s(5.0), BLOCK), 0);
        let (level, freq) = partial(&x[s(2.0)..], 1000.0, 60.0);
        let h = harmonics(&freq, rate);
        let upper = (h[1] * h[1] + h[2] * h[2] + h[3] * h[3] + h[4] * h[4]).sqrt();
        assert!(upper >= 0.5 * h[0], "at {distance} m its pitch is a plain sine: harmonics {h:.2?} Hz");
        let mid = median(&level);
        let low = level.iter().copied().fold(f64::MAX, f64::min);
        assert!(mid - low >= 10.0, "at {distance} m its level dips only {:.1} dB", mid - low);
        let quiet = percentile(&level, 10.0);
        let swing = |keep: &dyn Fn(f64) -> bool| {
            let v: Vec<f64> = level.iter().zip(&freq).filter(|(l, _)| keep(**l)).map(|(_, f)| f.abs()).collect();
            v.iter().sum::<f64>() / v.len().max(1) as f64
        };
        let (at_dips, all) = (swing(&|l| l <= quiet), swing(&|_| true));
        assert!(at_dips >= 2.0 * all, "at {distance} m its pitch swings {at_dips:.1} Hz where its level dips, {all:.1} on average");
    }
}

// PACK-37: the horn's mouth turns on a radius of 0.185 m (Smith, Serafin, Abel and Berners, DAFx-02:
// the horn's sound arrives 0.93 to 2.04 ms after an impulse as it faces the mic and as it turns away,
// fig. 6; organ3 research, leslie.md fact 19), so at 6.6 turns a second the straight path from it to
// a mic swings 76 to 80 cents from end to end (fact 34) at any distance (fact 35). The cabinet's other
// paths average the mix down to the recordings' 42 (the test after this one). Before, the one path
// swung 43.
#[test]
fn the_straight_path_swings_as_the_horns_radius_gives() {
    let rate = Rotor::horn().fast;
    for distance in [0.3, 0.8, 2.0] {
        for mic in [-0.125, 0.0, 0.2] {
            let n = 2000;
            let dt = 1.0 / (rate * n as f32);
            let pitch: Vec<f64> = (0..n)
                .map(|i| {
                    let at = |k: usize| direct_delay(k as f32 / n as f32, distance, mic) as f64;
                    let slope = (at(i + 1) - at(i)) / dt as f64;
                    1200.0 * (1.0 - slope).log2()
                })
                .collect();
            let swing = pitch.iter().copied().fold(f64::MIN, f64::max) - pitch.iter().copied().fold(f64::MAX, f64::min);
            assert!((76.0..=80.0).contains(&swing), "at {distance} m, mic at {mic} turns: the straight path swings {swing:.1} cents");
        }
    }
}

// PACK-37: fast, the mix of the horn's paths swings a partial's pitch as on the recordings: their A6
// (1761.5 Hz), alone in a band about it, 39.8 to 44.6 cents from its 5th to its 95th percentile
// (mean 42.4, six sides); within 8 cents, on both sides, with the mics as they were recorded and at
// the defaults. Its straight path swings 78 (the test before this one); the walls' paths, swinging
// other ways, and the horn's base, which doesn't turn, pull the mix down. Before, 68 cents, then 42
// from one path with half the radius.
#[test]
fn the_horn_shifts_the_pitch_as_a_real_one_does() {
    for p in [as_recorded(&[(SPEED, 1.0), (RAMP, 0.25), (BALANCE, 1.0)]), rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (BALANCE, 1.0)])] {
        let x = through(&p, 1761.5, s(5.0), BLOCK);
        for c in [0, 1] {
            let swing = pitch_swing(&side(&x, c)[s(2.0)..], SR);
            assert!((swing - 42.4).abs() < 8.0, "it swings {swing:.1} cents, the recordings 42.4");
        }
    }
}

/// The cabinet stopped with its horn turned `turn` (the horn alone, the room off), an impulse in: the
/// energy the left mic hears in the 6 ms after the straight path arrives, against the straight path's
/// own (heard alone); the mic 45° off the front, 1.2 m back.
fn after_the_straight_path(turn: f32) -> f64 {
    let p = rotary_patch(&[(BALANCE, 1.0), (ROOM, 0.0), (BRAKE, 1.0), (SPREAD, 0.5), (DISTANCE, 1.2)]);
    let all = Rotary::stopped(SR, turn, &p, false, s(0.03));
    let alone = Rotary::stopped(SR, turn, &p, true, s(0.03));
    let top = alone.iter().fold(0.0f32, |m, f| m.max(f[0].abs()));
    let arrival = alone.iter().position(|f| f[0].abs() > 0.05 * top).unwrap();
    let straight: f64 = alone.iter().map(|f| (f[0] as f64).powi(2)).sum();
    let after: f64 = (arrival..arrival + s(0.006)).map(|i| ((all[i][0] - alone[i][0]) as f64).powi(2)).sum();
    after / straight
}

// PACK-37: the horn plays into a closed wooden box: with its rotor stopped and an impulse in, what
// comes in the 6 ms after the straight path carries about 5 times its energy (Smith et al.'s cabinet
// measurement, DAFx-02 slides: a median of about +7 dB over 32 angles, read from the figure as an
// order of magnitude; organ3 research, leslie.md fact 46): the paths off its walls and the box's own
// dense tail. The median over eight angles within 3.5 to 7 times. Before, one reflection 10 dB down.
#[test]
fn stopped_the_box_answers_about_five_times_the_straight_sound() {
    let mut r: Vec<f64> = (0..8).map(|k| after_the_straight_path(k as f32 / 8.0)).collect();
    r.sort_by(f64::total_cmp);
    let mid = 0.5 * (r[3] + r[4]);
    assert!((3.5..=7.0).contains(&mid), "after the straight path, {mid:.1} times its energy ({r:.1?})");
}

// PACK-37: the brake stops the rotors wherever they are (a real one may stop with the horn facing
// away, muffled: organ3 research, leslie.md fact 99), and stopped they stay: the horn's highs hold
// still within half a dB. Braked at three moments it stops at more than one place: their highs differ
// by a dB or more. Before, it had no brake.
#[test]
fn the_brake_stops_the_rotors_where_they_are() {
    let levels: Vec<f64> = [1.0, 1.21, 1.37]
        .iter()
        .map(|&at| {
            let p = rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (ROOM, 0.0)]);
            let x = side(
                &play_at::<Rotary>(SR, 1, s(8.0), BLOCK, &move |port, _, t| match port {
                    IN => 0.3 * (std::f32::consts::TAU * 2000.0 * t as f32 / SR).sin(),
                    BRAKE => (t as f32 >= at * SR) as u8 as f32,
                    _ => p[port],
                }),
                0,
            );
            let still = &x[s(6.0)..];
            let swing = band_swing(still, SR, 1200.0, 6000.0);
            assert!(swing < 0.5, "braked at {at} s, the highs still swing {swing:.2} dB");
            let l = band_level(still, SR, 1200.0, 6000.0);
            l.iter().sum::<f64>() / l.len() as f64
        })
        .collect();
    let spread = levels.iter().copied().fold(f64::MIN, f64::max) - levels.iter().copied().fold(f64::MAX, f64::min);
    assert!(spread >= 1.0, "it stops at one place: {levels:.1?} dB");
}

// PACK-37: the deep bass does not turn in pitch: a 100 Hz sine's pitch swings under 3 cents fast (the
// drum's scoop is small against its wavelength: Henricksen 1981, organ3 research, leslie.md fact 23),
// and its level breathes alike in both mics, 1.5 to 5.5 dB, as the recordings' deepest partials do
// (LeslieCabinetSlowFastSlow.ogg's 73 Hz swings 3.7 to 4.9 dB, both sides together, correlated 0.89 to
// 0.95, at the drum's rate: the drum throbs it but does not move it). At 500 Hz the drum throbs: its
// level swings 3 to 9 dB (that recording's 440 and 587 Hz partials, 4.7 to 8.1) and its pitch at most
// 15 cents (its 440 and 587 Hz on its right 12 and 13; the horn's 42), not the horn's vibrato. Fast,
// the drum alone, the room off. Before, the drum swung ±0.35 ms, more than the horn.
#[test]
fn the_deep_bass_throbs_but_does_not_turn() {
    let p = rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (BALANCE, -1.0), (ROOM, 0.0)]);
    let x = through(&p, 100.0, s(10.0), BLOCK);
    let (l, r) = (side(&x, 0), side(&x, 1));
    let (l, r) = (&l[s(6.0)..], &r[s(6.0)..]);
    let pitch = pitch_swing(l, SR);
    assert!(pitch < 3.0, "a 100 Hz sine's pitch swings {pitch:.1} cents");
    let swing = band_swing(l, SR, 60.0, 140.0);
    assert!((1.5..=5.5).contains(&swing), "a 100 Hz sine's level swings {swing:.1} dB");
    let (a, b) = (band_level(l, SR, 60.0, 140.0), band_level(r, SR, 60.0, 140.0));
    let (ma, mb) = (a.iter().sum::<f64>() / a.len() as f64, b.iter().sum::<f64>() / b.len() as f64);
    let cov: f64 = a.iter().zip(&b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let var = |v: &[f64], m: f64| v.iter().map(|x| (x - m).powi(2)).sum::<f64>();
    let together = cov / (var(&a, ma) * var(&b, mb)).sqrt();
    assert!(together > 0.9, "the two mics' 100 Hz levels move together only {together:.2}");
    let x = side(&through(&p, 500.0, s(10.0), BLOCK), 0);
    let (swing, pitch) = (band_swing(&x[s(6.0)..], SR, 400.0, 600.0), pitch_swing(&x[s(6.0)..], SR));
    assert!((3.0..=9.0).contains(&swing), "500 Hz: its level swings {swing:.1} dB");
    assert!(pitch <= 15.0, "500 Hz: its pitch swings {pitch:.1} cents");
}

// ---------------------------------------------------------------- against the recordings
// Two recordings of a Hammond through a Leslie, public domain on Wikimedia Commons:
// LeslieCabinetSlowFastSlow.ogg (a chord held, the rotors slow, fast from 3.8 s, slow from 13.6 s)
// and LezlieCabinetSequence.ogg (a chord, fast three times). Measured on both sides of each by the
// organ track's analysis, as these tests measure (`band_swing`, `pitch_swing`). The chord the tests
// play in is that recording's: its partials, at their levels (dB under its strongest).

/// LeslieCabinetSlowFastSlow.ogg's chord, its first 3.4 s (slow): Hz and dB under the strongest.
const CHORD: [(f32, f32); 14] = [
    (73.37, 0.0),
    (146.74, -7.5),
    (220.11, -12.7),
    (293.52, -23.7),
    (440.09, -20.0),
    (587.32, -11.3),
    (660.72, -30.4),
    (879.82, -15.3),
    (1174.36, -22.2),
    (1317.61, -21.6),
    (1761.52, -19.7),
    (2348.73, -30.4),
    (2639.58, -34.7),
    (3519.38, -36.4),
];

/// That chord (peaking near 0.35) through the rotary set `p`, for `held` s, then silence until
/// `secs`: both sides.
fn chord_for(p: &[f32], held: f32, secs: f32) -> (Vec<f32>, Vec<f32>) {
    let p = p.to_vec();
    let x = play_at::<Rotary>(SR, 1, s(secs), BLOCK, &move |port, _, t| {
        if port != IN {
            return p[port];
        }
        let t = t as f32 / SR;
        if t >= held {
            return 0.0;
        }
        CHORD.iter().enumerate().map(|(i, &(f, l))| 0.12 * 10f32.powf(l / 20.0) * (std::f32::consts::TAU * f * t + i as f32).sin()).sum()
    });
    (side(&x, 0), side(&x, 1))
}

/// The chord held all along.
fn chord_through(p: &[f32], secs: f32) -> (Vec<f32>, Vec<f32>) {
    chord_for(p, secs, secs)
}

/// The mics as those two recordings had them, as near as their sound tells (the defaults): about 160°
/// apart (their two sides hear the horn 0.35 to 0.5 of a turn apart), about a metre and a half back,
/// in a live room (each rings on after its chord, 12 to 16 dB under it, falling about 25 dB a second).
const AS_RECORDED: [(usize, f32); 3] = [(SPREAD, 0.9), (DISTANCE, 1.5), (ROOM, ROOM_AS_RECORDED)];
const ROOM_AS_RECORDED: f32 = 0.65;

fn as_recorded(more: &[(usize, f32)]) -> Vec<f32> {
    let mut c = AS_RECORDED.to_vec();
    c.extend_from_slice(more);
    rotary_patch(&c)
}

// PACK-37: the horn's level swings as the recordings' does as it turns: above 1.2 kHz, from its 5th
// to its 95th percentile, 5.1 to 6.1 dB fast (mean 5.9, six sides) and 6.0 to 7.1 dB slow (mean 6.7,
// four); the drum's, from 80 to 500 Hz, 3.8 to 5.1 dB fast (mean 4.7) and 3.6 to 4.2 dB slow (mean
// 3.9). Each within 1.5 dB of the mean, with the mics as the recordings had them (before, at the
// defaults, which were those mics; now the defaults put them 90° apart, nearer, at the cabinet's
// front corners). Before, the horn swung 10.4 dB fast and 12.3 slow.
#[test]
fn the_rotors_swing_the_level_as_a_real_ones_do() {
    for (speed, horn, drum) in [(1.0, 5.9, 4.7), (0.0, 6.7, 3.9)] {
        // Past the drum's ramp, then a few turns at slow.
        let (l, r) = chord_through(&as_recorded(&[(SPEED, speed), (RAMP, 0.25)]), 9.0);
        for x in [&l, &r] {
            let tail = &x[s(4.0)..];
            let (h, d) = (band_swing(tail, SR, 1200.0, 6000.0), band_swing(tail, SR, 80.0, 500.0));
            assert!((h - horn).abs() < 1.5, "speed {speed}: the horn swings {h:.1} dB, the recordings {horn}");
            assert!((d - drum).abs() < 1.5, "speed {speed}: the drum swings {d:.1} dB, the recordings {drum}");
        }
    }
}

// PACK-37: with the mics as the recordings had them, they hear the horn's beam half a turn or a
// little less apart, as on the recordings (the lag between their two sides' horn levels: 0.45 and
// 0.45 to 0.50 of a turn on the first, 0.35 and 0.42 on the second), and the two sides' highs alike
// only by chance, where the cabinet makes them differ: above 1.2 kHz they correlated 0.00 to 0.11,
// and from 500 Hz to 1.2 kHz 0.04 to 0.26 (a band's sides, through `butter4`). Below 500 Hz their
// room makes them differ (120 to 500 Hz, 0.31 to 0.85). The mics were 162° apart by default before,
// as these recordings' were; they are 90° apart by default now (the next test).
#[test]
fn the_mics_hear_it_as_on_the_recordings() {
    for (speed, rate) in [(1.0, 6.6), (0.0, 0.8)] {
        let (l, r) = chord_through(&as_recorded(&[(SPEED, speed), (RAMP, 0.25)]), 9.0);
        let (l, r) = (&l[s(4.0)..], &r[s(4.0)..]);
        let (hl, hr) = (band_level(l, SR, 1200.0, 6000.0), band_level(r, SR, 1200.0, 6000.0));
        let (ml, mr) = (hl.iter().sum::<f64>() / hl.len() as f64, hr.iter().sum::<f64>() / hr.len() as f64);
        let half = (500.0 / rate) as i64;
        let at = |k: i64| -> f64 {
            (0..hl.len() as i64)
                .filter(|&i| i + k >= 0 && i + k < hr.len() as i64)
                .map(|i| (hl[i as usize] - ml) * (hr[(i + k) as usize] - mr))
                .sum()
        };
        let lag = (-half..=half).map(|k| (k, at(k))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        let turns = (lag as f64 * rate / 1000.0).abs();
        assert!((0.33..=0.5).contains(&turns), "speed {speed}: the mics hear the horn {turns:.2} of a turn apart");
        let (high, middle, low) = (correlation(l, r, 1200.0, 6000.0), correlation(l, r, 500.0, 1200.0), correlation(l, r, 120.0, 500.0));
        assert!((-0.15..=0.25).contains(&high), "speed {speed}: above 1.2 kHz the two sides correlate {high:.2}");
        assert!((-0.1..=0.45).contains(&middle), "speed {speed}: from 500 Hz to 1.2 kHz the two sides correlate {middle:.2}");
        assert!((0.31..=0.85).contains(&low), "speed {speed}: from 120 to 500 Hz the two sides correlate {low:.2}");
    }
}

/// How much each partial of `CHORD` over 800 Hz (the horn's) moves in level with the others, as the
/// organ3 round's `swirl.py` measures it on recordings: each partial's level (dB, lowpassed at 25 Hz)
/// correlated with every other partial's, the mean of those for each, then the mean over the horn's.
/// 1: all move as one block; near 0: each its own way.
fn follows(x: &[f32]) -> f64 {
    let levels: Vec<Vec<f64>> = CHORD
        .iter()
        .map(|&(f, _)| {
            let (l, _) = partial(x, f as f64, 25.0);
            let l = &l[300..l.len() - 300];
            let m = l.iter().sum::<f64>() / l.len() as f64;
            l.iter().map(|v| v - m).collect()
        })
        .collect();
    let corr = |a: &[f64], b: &[f64]| {
        let ab: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        ab / (a.iter().map(|x| x * x).sum::<f64>() * b.iter().map(|x| x * x).sum::<f64>()).sqrt()
    };
    let n = CHORD.len();
    let each: Vec<f64> =
        (0..n).map(|i| (0..n).filter(|&j| j != i).map(|j| corr(&levels[i], &levels[j])).sum::<f64>() / (n - 1) as f64).collect();
    let horn: Vec<f64> = (0..n).filter(|&i| CHORD[i].0 >= 800.0).map(|i| each[i]).collect();
    horn.iter().sum::<f64>() / horn.len() as f64
}

// PACK-37: fast, each of a held chord's partials swirls its own way, as on the recordings, not as
// one block: over 800 Hz, how much a partial's level moves with the others' (`follows`) is 0.12 or
// less on average over the two sides (the recordings: LeslieCabinetSlowFastSlow.ogg 0.19 and 0.06,
// LezlieCabinetSequence.ogg 0.06 and 0.04; the organ3 design's bar 0.12). The cabinet's paths and its
// horn's beam, which changes with frequency, make it. Before, 0.24 (the second round's rotary A/B).
#[test]
fn each_partial_swirls_its_own_way() {
    let (l, r) = chord_through(&as_recorded(&[(SPEED, 1.0), (RAMP, 0.25)]), 9.0);
    let (a, b) = (follows(&l[s(4.0)..]), follows(&r[s(4.0)..]));
    assert!(0.5 * (a + b) <= 0.12, "over 800 Hz the partials follow each other {a:.2} and {b:.2}");
}

/// How alike a band of the two sides is: their correlation, each through `butter4`.
fn correlation(l: &[f32], r: &[f32], lo: f64, hi: f64) -> f64 {
    let band = |x: &[f32]| butter4(&butter4(x, SR, lo, true), SR, hi, false);
    let (a, b) = (band(l), band(r));
    let (ma, mb) = (a.iter().map(|&v| v as f64).sum::<f64>() / a.len() as f64, b.iter().map(|&v| v as f64).sum::<f64>() / b.len() as f64);
    let cov: f64 = a.iter().zip(&b).map(|(&x, &y)| (x as f64 - ma) * (y as f64 - mb)).sum();
    let var = |x: &[f32], m: f64| x.iter().map(|&v| (v as f64 - m).powi(2)).sum::<f64>();
    cov / (var(&a, ma) * var(&b, mb)).sqrt()
}

// PACK-37: by default the mics are set as the recordings were made (`spread` 0.9, 162°; 1.5 m; their
// room): each side's highs rise and fall once a turn 0.33 to 0.5 of a turn after the other's (the
// phase of each side's level at the horn's rate; the recordings' sides 0.35 to 0.5 apart), and the drum
// is on one mic between them, alike in both (alone, with the room off, its sides correlated over
// 0.95). Before, 162° and the drum on both; the design note's 90° (engineers' practice) gave the
// slow horn 10 dB of swing against the recordings' 7, so the recordings' set-up is the default.
#[test]
fn by_default_the_mics_are_as_the_recordings_had_them() {
    let (l, r) = chord_through(&rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (ROOM, 0.0)]), 9.0);
    let (l, r) = (&l[s(4.0)..], &r[s(4.0)..]);
    let rate = Rotor::horn().fast as f64;
    let phase = |x: &[f32]| {
        let lv = band_level(x, SR, 1200.0, 6000.0);
        let n = ((lv.len() as f64 / 1000.0 * rate).floor() / rate * 1000.0) as usize;
        let (mut c, mut q) = (0.0, 0.0);
        for (i, v) in lv[..n].iter().enumerate() {
            let a = std::f64::consts::TAU * rate * i as f64 / 1000.0;
            c += v * a.cos();
            q += v * a.sin();
        }
        q.atan2(c) / std::f64::consts::TAU
    };
    let apart = (phase(l) - phase(r)).rem_euclid(1.0);
    let apart = apart.min(1.0 - apart);
    assert!((0.33..=0.5).contains(&apart), "the mics hear the horn {apart:.2} of a turn apart");
    let (l, r) = chord_through(&rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (ROOM, 0.0), (BALANCE, -1.0)]), 6.0);
    let drum = correlation(&l[s(3.0)..], &r[s(3.0)..], 120.0, 500.0);
    assert!(drum > 0.95, "the drum alone, the room off: its sides correlate {drum:.2}");
}

// PACK-37: the mic distance (0.3 to 2 m from the horn's axis) sets how far each path's level swings
// as the horn comes near and goes away (by distance alone, 12.5 dB at 0.3 m, 3.3 at 1 m: organ3
// research, leslie.md fact 42; close mics make it "choppy", far ones smooth: facts 58, 61, 71): at 0.3
// m the horn's highs swing at least 3 dB more than at 1.5 m, and the sound stays about as loud (the
// chord's level within 3 dB at 0.3, 0.8 and 2 m). The room off.
#[test]
fn the_mics_move_back() {
    let run = |d: f32| {
        let (l, _) = chord_through(&rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (ROOM, 0.0), (DISTANCE, d)]), 6.0);
        let tail = l[s(3.0)..].to_vec();
        (band_swing(&tail, SR, 1200.0, 6000.0), db(rms(&tail)))
    };
    let ((near, near_db), (mid_db, (far, far_db))) = (run(0.3), (run(0.8).1, run(1.5)));
    assert!(near - far >= 3.0, "at 0.3 m the highs swing {near:.1} dB, at 1.5 m {far:.1}");
    let far2 = run(2.0).1;
    for (d, v) in [(0.3, near_db), (1.5, far_db), (2.0, far2)] {
        assert!((v - mid_db).abs() < 3.0, "at {d} m the chord is {:.1} dB from its level at 0.8 m", v - mid_db);
    }
}

// PACK-37: the room (`room`, how much of it the mics hear) rings on after the sound stops, as the
// recordings' did (LezlieCabinetSequence.ogg's chord, stopped: 12 to 15 dB down at once, then about 25
// dB a second; organ3 research: owners miss it most, leslie.md fact 87), more as the mics move back,
// and makes the two sides differ in the bass. Off, the cabinet alone stops within 0.1 s (60 dB down).
// All the way up, 100 to 300 ms after the chord it is 10 to 35 dB down and still falling (another 10
// dB or more by 0.8 to 1 s); at 2 m it is louder than at 0.5 m; the sides' 120 to 500 Hz correlate
// at least 0.1 less than with it off. It ends in exact silence and rests.
#[test]
fn the_room_rings_on_after_the_sound() {
    let after = |room: f32, d: f32| {
        let p = rotary_patch(&[(ROOM, room), (DISTANCE, d)]);
        let (l, r) = chord_for(&p, 2.0, 6.0);
        let held = db(rms(&l[s(1.5)..s(2.0)]));
        let at = |a: f32, b: f32| db(rms(&l[s(2.0 + a)..s(2.0 + b)])) - held;
        (at(0.1, 0.3), at(0.8, 1.0), correlation(&l[s(0.5)..s(2.0)], &r[s(0.5)..s(2.0)], 120.0, 500.0))
    };
    let (dry, _, dry_corr) = after(0.0, 0.8);
    assert!(dry < -60.0, "with the room off it rings {dry:.1} dB at 100 to 300 ms");
    let (soon, late, wet_corr) = after(1.0, 0.8);
    assert!((-35.0..=-10.0).contains(&soon), "the room: {soon:.1} dB at 100 to 300 ms");
    assert!(late <= soon - 10.0, "the room: {soon:.1} dB at 100 to 300 ms, {late:.1} at 0.8 to 1 s");
    assert!(wet_corr <= dry_corr - 0.1, "the room: the sides' bass correlates {wet_corr:.2}, without it {dry_corr:.2}");
    let (near, _, _) = after(0.5, 0.5);
    let (far, _, _) = after(0.5, 2.0);
    assert!(far > near + 3.0, "the room at 2 m {far:.1} dB, at 0.5 m {near:.1}");
    let p = rotary_patch(&[(ROOM, 1.0)]);
    let x = play_at::<Rotary>(SR, 1, s(7.0), BLOCK, &move |port, _, t| match port {
        IN if t < s(0.5) => 0.3 * (t as f32 * 0.05).sin(),
        IN => 0.0,
        _ => p[port],
    });
    let end = last_sound(&side(&x, 0)).unwrap();
    assert!(end < s(5.0), "with the room it rings until {} s", end as f32 / SR);
    assert!(!x.active[s(6.5)], "with the room it never rests");
}

// PACK-37: fast, the rotors whistle a little (the horn's wind and the motors: owners miss them,
// organ3 research, leslie.md fact 98): with a 1 kHz sine in, between its 2nd and 3rd harmonics
// (2.3 to 2.7 kHz) there is a faint noise, 40 to 80 dB under the sine, and slow it is at least 15 dB
// fainter. Before, none.
#[test]
fn fast_the_rotors_whistle_a_little() {
    let noise = |speed: f32| {
        let p = rotary_patch(&[(SPEED, speed), (RAMP, 0.25), (ROOM, 0.0), (SPREAD, 0.0)]);
        let x = side(&through(&p, 1000.0, s(5.0), BLOCK), 0);
        let spec = spectrum(&x[s(2.0)..], SR);
        power_between(&spec, 2300.0, 2700.0) - power_between(&spec, 900.0, 1100.0)
    };
    let (fast, slow) = (noise(1.0), noise(0.0));
    assert!((-80.0..=-40.0).contains(&fast), "fast, the noise is {fast:.1} dB under the sine");
    assert!(slow <= fast - 15.0, "slow, the noise is {slow:.1} dB under the sine, fast {fast:.1}");
}

// PACK-37: its tube amp sags as it is driven hard (owners' second complaint about simulations: "the
// tubes take care of any kind of 'too much' input and distort and compress in a nice way", organ3
// research, leslie.md fact 88): at `drive` 1 a sound comes in at its full level and settles lower
// within a few tens of ms (an attack of 10 to 30 ms, up to 3 to 6 dB at full drive: the research's §7
// rank 6, an estimate): from its first 7 ms to 0.3 s on it falls 2 to 6 dB more than at `drive` 0,
// where it settles within 1 dB. A 300 Hz sine, the drum alone, the room off.
#[test]
fn driven_hard_its_amp_sags() {
    let fall = |drive: f32| {
        let x = side(&through(&rotary_patch(&[(DRIVE, drive), (BALANCE, -1.0), (ROOM, 0.0)]), 300.0, s(0.5), BLOCK), 0);
        // Over two periods, from when it has reached the mic and its filters have rung up.
        let at = |a: f32| db(rms(&x[s(a)..s(a) + s(2.0 / 300.0)]));
        at(0.006) - at(0.3)
    };
    let (hard, usual) = (fall(1.0), fall(0.0));
    assert!((2.0..=6.0).contains(&(hard - usual)), "at drive 1 it settles {:.1} dB more than at 0", hard - usual);
    assert!(usual.abs() < 1.0, "at drive 0 it settles {usual:.1} dB down");
}

// PACK-37: the mod wheel at half or more turns it fast, as the speed menu does.
#[test]
fn the_wheel_turns_it_fast() {
    let x = side(&through(&rotary_patch(&[(WHEEL, 0.6), (RAMP, 0.25)]), 4000.0, s(6.0), BLOCK), 0);
    let got = wobble_hz(&x[s(2.0)..], SR, 0.4, 9.0);
    assert!((got - 6.75).abs() < 0.2, "the wheel: {got} Hz");
}

// PACK-37: the horn's turn moves its pitch (the Doppler shift), by its swing times how fast it turns:
// fast, much of a 4 kHz sine is more than 20 Hz from it; slow, little.
#[test]
fn the_horn_shifts_the_pitch() {
    let spread_of = |speed: f32| {
        let x = side(&through(&rotary_patch(&[(SPEED, speed), (RAMP, 0.25), (SPREAD, 0.0)]), 4000.0, s(8.0), BLOCK), 0);
        let spec = spectrum(&x[s(4.0)..], SR);
        // The share of the power more than 20 Hz from 4 kHz.
        let all = power_between(&spec, 3700.0, 4300.0);
        let out = 10f64.powf(power_between(&spec, 3700.0, 3980.0) / 10.0) + 10f64.powf(power_between(&spec, 4020.0, 4300.0) / 10.0);
        10.0 * out.log10() - all
    };
    let (fast, slow) = (spread_of(1.0), spread_of(0.0));
    assert!(fast > -3.0, "fast spreads only {fast} dB of it");
    assert!(slow < -20.0, "slow spreads {slow} dB of it");
}

// PACK-37: split at 800 Hz: balance −1 is the drum alone (a 4 kHz sine is gone), 1 the horn alone
// (a 100 Hz one is).
#[test]
fn balance_picks_the_horn_or_the_drum() {
    let level = |hz: f32, balance: f32| rms(&side(&through(&rotary_patch(&[(BALANCE, balance)]), hz, s(1.0), BLOCK), 0)[s(0.5)..]);
    assert!(db(level(4000.0, -1.0) / level(4000.0, 0.0)) < -20.0);
    assert!(db(level(100.0, 1.0) / level(100.0, 0.0)) < -20.0);
    assert!((db(level(1000.0, 0.0) / 0.212) as f64).abs() < 6.0, "a sine comes out about as loud as it went in");
}

// PACK-37: the two mics hear it differently, spread apart; at spread 0 they are one.
#[test]
fn two_mics_spread_apart() {
    let x = through(&rotary_patch(&[(SPREAD, 0.0)]), 3000.0, s(1.0), BLOCK);
    assert!(side(&x, 0) == side(&x, 1));
    let x = through(&rotary_patch(&[]), 3000.0, s(1.0), BLOCK);
    let (l, r) = (side(&x, 0), side(&x, 1));
    assert!(l.iter().zip(&r).filter(|(a, b)| a != b).count() > s(0.5));
}

// PACK-37: a silent input ends in exact silence, and then it is not active; nothing that isn't a
// number gets in. The room off (with it, the next test).
#[test]
fn silence_ends_in_exact_silence() {
    let p = rotary_patch(&[(SPEED, 1.0), (DRIVE, 1.0), (ROOM, 0.0)]);
    let x = play_at::<Rotary>(SR, 2, s(1.0), BLOCK, &|port, c, t| match port {
        IN if t < s(0.2) => [0.5, 0.3][c] * (t as f32 * 0.05).sin() + if t == 300 { f32::NAN } else { 0.0 },
        IN => 0.0,
        _ => p[port],
    });
    let l = side(&x, 0);
    assert!(peak(&l[..s(0.2)]) > 0.01 && l.iter().all(|v| v.is_finite()));
    let end = last_sound(&l).unwrap();
    assert!(end < s(0.3), "it rings until {end}");
    assert!(x.active[s(0.1)] && !x.active[s(0.9)]);
}

// PACK-37, RENDER-33: its rotors wait while the song is stopped and nothing comes in: a sound after a
// second of that plays as one at once, bit for bit; while the song plays, they turn.
#[test]
fn its_rotors_wait_while_stopped_and_silent() {
    let run = |playing: f32, from: usize| {
        let p = rotary_patch(&[(PLAYING, playing)]);
        let x = play_at::<Rotary>(SR, 1, from + s(0.5), BLOCK, &move |port, _, t| match port {
            IN if t >= from => 0.3 * ((t - from) as f32 * 0.07).sin(),
            IN => 0.0,
            _ => p[port],
        });
        side(&x, 0)[from..].to_vec()
    };
    let now = run(0.0, 0);
    assert!(run(0.0, s(1.0)) == now, "they turned while stopped and silent");
    assert!(run(1.0, s(1.0)) != now, "they stood still while the song played");
}

// RENDER-2: the same bits from run to run and whatever its blocks; ABI-5: a reset starts over, and
// nothing allocates while it plays.
#[test]
fn deterministic_reset_and_no_allocation() {
    let p = rotary_patch(&[(SPEED, 1.0), (DRIVE, 0.5)]);
    let play = |split: usize| {
        let p = p.clone();
        play_at::<Rotary>(SR, 2, s(1.0), split, &move |port, c, t| match port {
            IN => [0.3, 0.2][c] * ((t as f32) * [0.03, 0.11][c]).sin(),
            SPEED => (t > s(0.5)) as u8 as f32,
            _ => p[port],
        })
        .main()
        .to_vec()
    };
    let whole = play(BLOCK);
    assert!(play(BLOCK) == whole);
    for split in [1, 7, 64] {
        assert!(play(split) == whole, "split {split} differs");
    }
    let mut on = p.clone();
    on[IN] = 0.25;
    assert_reset_starts_over::<Rotary>(&on, s(0.2));
    let mut host = m2_kernel::Host::<Rotary>::of(Cfg::new(SR, BLOCK, 2));
    let before = counting::here();
    for b in 0..400 {
        for (port, v) in on.iter().enumerate() {
            host.port_mut(port).fill(*v);
        }
        host.port_mut(SPEED).fill((b / 100 % 2) as f32);
        host.process(BLOCK as u32);
        if b == 200 {
            host.reset();
        }
    }
    assert_eq!(counting::here() - before, 0, "it allocated or freed while it played");
}

#[test]
fn extreme_controls_never_make_nan() {
    for set in torture(&rotary_patch(&[]), &[IN]) {
        for sr in [SR, 8_000.0] {
            let set2 = set.clone();
            let x = play_at::<Rotary>(sr, 2, (0.1 * sr) as usize, BLOCK, &move |port, _, t| {
                if port == IN { 0.5 * (t as f32 * 0.1).sin() } else { set2[port] }
            });
            let l: Vec<f32> = x.main().iter().flat_map(|f| *f).collect();
            assert!(l.iter().all(|v| v.is_finite()) && peak(&l) < 4.0, "{set:?}: {}", peak(&l));
        }
    }
}

// Prints what the tests against the recordings and the sources measure, for fitting the cabinet:
// `--ignored --nocapture`.
#[test]
#[ignore]
fn rotary_table() {
    let swings = |p: &[f32]| {
        let (l, r) = chord_through(p, 9.0);
        let m = |x: &[f32]| (band_swing(&x[s(4.0)..], SR, 1200.0, 6000.0), band_swing(&x[s(4.0)..], SR, 80.0, 500.0));
        let (a, b) = (m(&l), m(&r));
        (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1), follows(&l[s(4.0)..]), follows(&r[s(4.0)..]), db(rms(&l[s(4.0)..])))
    };
    for (name, base) in [("default", vec![]), ("as recorded", AS_RECORDED.to_vec())] {
        for speed in [1.0, 0.0] {
            let mut c = base.clone();
            c.extend([(SPEED, speed), (RAMP, 0.25)]);
            let (h, d, fl, fr, level) = swings(&rotary_patch(&c));
            eprintln!(
                "{name:12} speed {speed}: horn swings {h:.1} dB (rec {}), drum {d:.1} (rec {}), follows {fl:.2} {fr:.2} (rec 0.04-0.19), level {level:.1} dB",
                [6.7, 5.9][speed as usize],
                [3.9, 4.7][speed as usize]
            );
        }
    }
    for (d, room) in [(1.0, 0.45), (0.5, 0.45), (1.5, 0.45), (1.0, 0.0), (1.0, 1.0), (1.5, 1.0)] {
        let p = rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (BALANCE, 1.0), (DISTANCE, d), (ROOM, room)]);
        let x = through(&p, 1761.5, s(5.0), BLOCK);
        eprintln!(
            "A6 pitch swing at {d} m, room {room}: {:.1} {:.1} cents (rec 42.4)",
            pitch_swing(&side(&x, 0)[s(2.0)..], SR),
            pitch_swing(&side(&x, 1)[s(2.0)..], SR)
        );
    }
    let mut r: Vec<f64> = (0..8).map(|k| after_the_straight_path(k as f32 / 8.0)).collect();
    r.sort_by(f64::total_cmp);
    eprintln!("stopped impulse: after / straight {r:.2?} (about 5): median {:.2}", 0.5 * (r[3] + r[4]));
    let (l, rr) = chord_through(&as_recorded(&[(SPEED, 1.0), (RAMP, 0.25)]), 9.0);
    let (l, rr) = (&l[s(4.0)..], &rr[s(4.0)..]);
    eprintln!(
        "as recorded, fast: correlation >1.2k {:.2} (rec 0.00-0.11), 0.5-1.2k {:.2} (0.04-0.26), 120-500 {:.2} (0.31-0.85)",
        correlation(l, rr, 1200.0, 6000.0),
        correlation(l, rr, 500.0, 1200.0),
        correlation(l, rr, 120.0, 500.0)
    );
    for hz in [100.0, 500.0] {
        let p = rotary_patch(&[(SPEED, 1.0), (RAMP, 0.25), (BALANCE, -1.0), (ROOM, 0.0)]);
        let x = side(&through(&p, hz, s(10.0), BLOCK), 0);
        eprintln!(
            "{hz} Hz drum alone fast: level swing {:.1} dB, pitch swing {:.1} cents",
            band_swing(&x[s(6.0)..], SR, hz as f64 * 0.6, hz as f64 * 1.4),
            pitch_swing(&x[s(6.0)..], SR)
        );
    }
    for (room, d) in [(0.0, 0.8), (0.35, 0.8), (1.0, 0.8), (1.0, 1.5)] {
        let (l, _) = chord_for(&rotary_patch(&[(ROOM, room), (DISTANCE, d)]), 2.0, 4.0);
        let held = db(rms(&l[s(1.5)..s(2.0)]));
        let at = |a: f32, b: f32| db(rms(&l[s(2.0 + a)..s(2.0 + b)])) - held;
        eprintln!(
            "room {room} at {d} m: after the chord {:.1} dB at 0-50 ms, {:.1} at 100-300 ms, {:.1} at 0.8-1 s",
            at(0.0, 0.05),
            at(0.1, 0.3),
            at(0.8, 1.0)
        );
    }
}
