//! `organ`, the tonewheel organ (PACK-37): one tone generator all its keys share, built as a Hammond
//! B3's is (design `docs/designs/instruments/organ.md` §3). It takes the lane's notes itself (ABI-8),
//! at the module's top level. Port order must match the pack's `m2pkg.toml`. The numbers are cited by
//! the facts of the round's research on the B3 (`hammond.md`, H1 to H82: Hammond's service manual,
//! its patents, Kon Zissis's measurements of 100+ organs, and papers), or by the recording they were
//! measured on.
//!
//! - **Wheels.** 91 tonewheels, each a sine that never stops turning, from a phase of its own, with a
//!   little of its octave. Wheel n is note (n − 1) mod 12 of octave (n − 1) div 12, at 20 × R ×
//!   2^(octave+1) Hz: R is the B3's gear ratio for that note, 20 its motor's turns a second, 2^(octave+1)
//!   the wheel's teeth; wheels 85 to 91 have 192 teeth on the shafts of F to B, a just fifth over 78 to 84
//!   (H3). Each wheel has its generator's level (H11) and a fixed scatter of its own (H12), and wobbles a
//!   little on its shaft, once a turn (H8).
//! - **Keys and drawbars.** Key m plays nine wheels, one a drawbar (its footage): m − 23 plus −12, 7, 0,
//!   12, 19, 24, 28, 31, 36, folded at the top an octave at a time into 91, and the 16′ of the bottom
//!   octave on its 8′'s wheel (H25). Each contact goes through its key's resistance wire (H16), and
//!   each drawbar's position is the measured step (H30). The busbars add every key's contacts, so two
//!   keys on one wheel play it once, louder, in phase, each robbing the other a little (H32).
//! - **Leakage** (H20 to H24): a sounding wheel leaks the wheels that share its compartment, and every
//!   wheel from C6 up leaks into everything while a key is held.
//! - **Contacts and the click.** A key's nine contacts close in order, the 1′ first and the 16′ last,
//!   over 1.5 mm of its travel at the speed its velocity gives (H34, H35), each bouncing as it first
//!   touches and, struck hard, again as the key hits bottom: the busbar's sines switched hard in and out
//!   are the key click (no noise is added). `click` sets how hard. While a key's contacts move it is
//!   played sample by sample; once they rest it joins the wheels' sum. Let go, each contact fades over
//!   10 ms, with no click.
//! - **Percussion** (H39 to H49): the 4′ or 2⅔′ wire of each held key through one envelope all keys
//!   share, armed only when every key is up, joined after the scanner.
//! - **Scanner** (H50 to H58): the sound through an 18-section delay line, scanned by a rotor that
//!   crossfades nine of its taps in 16 steps a turn; chorus adds the line's input resistor's voltage.
//! - **Out**: the swell pedal (H62), the preamp's de-emphasis (H19), then a soft clip (`drive`, played
//!   dry) and m2-dsp's `knee`, so a full chord never clips.
//!
//! It keeps a control clock of its own, a tick every 8 samples, and its wheels' clock; both move only
//! while the song plays or it sounds (RENDER-33).

use m2_dsp::fx::{Filter, flush};

use m2_dsp::voice::{Clip, END, T60, clampf, hash, knee, pitch_of};
use m2_kernel::{Cfg, Event, Io, Kernel, db_to_gain, export};

// Inputs, in manifest order.
const NOTES: usize = 0;
/// The nine drawbars, 16′ to 1′, are inputs 1 to 9.
const BARS: usize = 1;
const PERCUSSION: usize = 10;
const HARMONIC: usize = 11;
const DECAY: usize = 12;
const VIBRATO: usize = 13;
const CLICK: usize = 14;
const LEAK: usize = 15;
const DRIVE: usize = 16;
const SWELL: usize = 17;
const LEVEL: usize = 18;
const PLAYING: usize = 19;
const INPUTS: usize = 20;

/// The tonewheels.
const WHEELS: usize = 91;
/// The B3's gear ratios, C to B: each pair of gears that drives a note's wheels.
const RATIO: [f64; 12] = [
    85.0 / 104.0,
    71.0 / 82.0,
    67.0 / 73.0,
    105.0 / 108.0,
    103.0 / 100.0,
    84.0 / 77.0,
    74.0 / 64.0,
    98.0 / 80.0,
    96.0 / 74.0,
    88.0 / 64.0,
    67.0 / 46.0,
    108.0 / 70.0,
];
/// Each drawbar's wheel, in semitones above the key's 8′: 16′, 5⅓′, 8′, 4′, 2⅔′, 2′, 1⅗′, 1⅓′, 1′.
const FOOTAGE: [i32; 9] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
/// The drawbar whose contact the percussion takes (the 1′), and the 4′'s and 2⅔′'s places.
const ONE_FOOT: usize = 8;
const SECOND: usize = 3;
const THIRD: usize = 4;

/// The keys the organ has: a note past them plays as the key an octave at a time into them.
const LOWEST: i32 = 24;
const HIGHEST: i32 = 108;
/// The B3's manual: its 61 keys, C2 (MIDI 36) to C7. A key past them takes its end key's wires.
const KEY_ONE: i32 = 35;
/// Notes it keeps track of at once (by their ids): far more than hands play.
const HELD: usize = 128;

/// Samples between control ticks, counted on its own clock.
const TICK: u32 = 8;
/// One wheel through a 24 Ω wire at drawbar 8, at A4, before the preamp: the last round's A/B songs and
/// presets (through the rotary) as loud as before the tone balance, each within 2 dB.
const UNIT: f32 = 0.081;
/// A wheel's octave, against the wheel: R1's E7 had its E8 43.9 dB under it at its line out (a
/// Hammond's wheels, freesound 244711), after the preamp's de-emphasis, which takes 3.9 dB more from the
/// E8 than from the E7.
const OCTAVE: f32 = 0.0101;
/// Each wheel's level scatter (H12: against its neighbours, a B3's wheels 13 to 48 scatter 0.4 dB RMS,
/// its filtered wheels 49 to 91 0.8 to 2.5), in dB, fixed for each wheel; none more than 2.3 dB off, as
/// Hammond's service rule keeps a wheel within 30% (H12).
const SCATTER_DB: [f32; 2] = [0.4, 1.5];
const SCATTER_MAX_DB: f32 = 2.3;
/// How deep a wheel's level rises and falls once a shaft's turn (H8) at `leak` 0.3, a real organ's: its
/// sidebands 38 dB under it, the median of the M100s' (R1's G6: 32 and 36 dB; the drones' strongest
/// wheels 36 to 43). Like the leaks it is the generator's wear: none at `leak` 0, a perfect one.
const WOBBLE: f32 = 0.025;
/// A wheel's source against a 24 Ω key wire (H17, H32): each wire under 24 Ω, or each wire more on a
/// shared wheel, draws its level down: two 24 Ω wires on one wheel play 1.3 dB under twice one.
const SOURCE: f32 = 0.2;
/// Compartment leakage (H4, H20, H21): a sounding wheel leaks each wheel in its compartment this much
/// under it at the same pitch, 9 dB more for each octave the other is above it (to half an octave) and
/// 9 dB less for each octave under: fitted to R1 at `leak` 0.3, its C6 34 dB under its C5 and its G5 52
/// dB under its G6.
const COMPARTMENT_DB: f32 = -43.0;
const COMPARTMENT_SLOPE: f32 = 9.0;
/// Leakage into everything (H21, H22, H24): every wheel leaks into every held key's contacts, from C6
/// (wheel 61) up this much under a wheel at drawbar 8 for each drawbar out on each held key, and under
/// C6 6 dB less and 10 dB less again for each octave down (the wires' coupling, greatest for the highs,
/// H21), each wheel with a scatter of its own: fitted to R1 at `leak` 0.3, its high wheels a median
/// 59.3 dB under its G6 (50 to 80 dB) and its wheels under C6 that no drawbar plays and no compartment
/// shares a median 76.7 dB under it (64 to 89).
const HIGH_DB: f32 = -65.0;
const HIGH_FROM: usize = 60;
const LOW_STEP_DB: f32 = 6.0;
const LOW_SLOPE_DB: f32 = 10.0;
const HIGH_SCATTER_DB: f32 = 4.0;
/// `leak` where the organ leaks as R1 does.
const LEAK_REAL: f32 = 0.3;
/// A drawbar's level at positions 0 to 8 (H30: a matching transformer measured), in dB; at 0 it is
/// silent.
const STEPS_DB: [f32; 9] = [-32.1, -32.1, -26.1, -20.0, -15.2, -10.5, -6.0, -3.0, 0.0];
/// The click: a key's speed is 0.19 m/s at velocity 0 to 1.4 at 1 (H34: pressed keys 0.17 to 0.67 m/s,
/// struck to 1.4), as velocity squared up the log of the speed, so the default 0.8 is a firm press (0.68
/// m/s); its contacts close over its first 1.5 mm. R1's key was pressed slowly: its 1⅗′ to its 8′ (4 of
/// the 8.5 steps) closed over 4 ms, the whole travel in 8.5 ms, velocity 0.
const SPEED: [f32; 2] = [0.19, 1.4];
const TRAVEL: f32 = 0.0015;
/// How long a contact takes to close at `click` 0 (no click); from 0.5 on, at once.
const SOFT_CLOSE: f32 = 0.004;
/// As it first touches, a contact chatters, shut and open at random every 21 µs (a sample at 48
/// kHz), for 0.4 to 1.2 ms at `click` 0.5, a real organ's, before it stays shut: on R1 each contact
/// made a cluster of spikes 0.3 to 0.8 ms long. At `click` 1 it chatters twice as long.
const CHATTER: f32 = 0.0012;
const CHATTER_STEP: f32 = 1.0 / 48_000.0;
/// A struck key bounces off its bottom (H34: "late bounces", 3 ms or more after, more likely on the
/// outer contacts and at speed): an outer contact (16′, 5⅓′, 1⅓′, 1′) of a key faster than 0.4 m/s
/// may open again 3 to 5 ms after it first closed, for up to 0.4 ms; certainly at 1.4 m/s.
const LATE: f32 = 0.003;
const LATE_SPAN: f32 = 0.002;
const LATE_LONG: f32 = 0.0004;
/// Each step of a contact rings past where it lands, as a contact and its busbar's wiring do: the
/// gate plus `RING` times how far it is from itself 0.2 ms smoothed (R1's spikes rose past its sines).
const RING: f32 = 2.6;
const RING_TIME: f32 = 0.0002;
/// How long a contact takes to open.
const OPEN: f32 = 0.010;
/// The percussion's time to −60 dB, fast and slow (H45: "about one second", "about four seconds").
const PERC_TIME: [f32; 2] = [1.0, 4.0];
/// Fast percussion starts 3.5 dB louder (H44: its resistor out raises it "about 50%").
const PERC_FAST: f32 = 1.5;
/// The percussion re-arms as its capacitor recharges with every key up (H43: 0.33 µF through 104 kΩ).
const REARM: f32 = 0.034;
/// The percussion's output passes a highpass (H47: "a high pass filter"; its corner isn't given, so
/// set where it tapers the bottom octave as players hear it, a first-order 200 Hz).
const PERC_HIGHPASS: f32 = 200.0;
/// Normal percussion drops the drawbars 3 dB (H46; the New B-3's), soft not at all.
const PERC_DROP_DB: f32 = 3.0;
/// The scanner (H51): its rotor's turns a second (412 rpm), and its plates as a turn passes them, the
/// stator wired 0-1-…-8-…-1.
const SCANNER_HZ: f32 = 6.87;
const PLATES: [usize; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1];
/// The taps each setting's nine plates read (H53, WDG16 table 2), 0 the line's input, 18 its end.
const TAPS: [[usize; 9]; 3] = [[0, 1, 2, 3, 4, 5, 6, 7, 8], [0, 1, 2, 4, 6, 8, 10, 11, 12], [0, 1, 3, 6, 9, 12, 15, 17, 18]];
/// The dividers on its first seven taps (H54), in dB.
const DIVIDERS_DB: [f32; 7] = [-2.9, -2.8, -2.0, -1.5, -0.83, -0.56, 0.0];
/// The line (H52): 18 sections of a 500 mH coil and a 4 nF capacitor (the last 1 nF, a capacitor at its
/// input too), ended in 15 kΩ; its coils' loss isn't given: 100 Ω each, which damps its modes near its
/// 7 kHz edge (a tenth of a coil's reactance at 30 Hz). Chorus puts 22 kΩ before it.
const LINE_L: f32 = 0.5;
const LINE_C: f32 = 4e-9;
const LINE_END: f32 = 15_000.0;
const LINE_LOSS: f32 = 100.0;
const CHORUS_R: f32 = 22_000.0;
/// The line is solved in steps of at most this long, so its highest mode stays stable.
const LINE_STEP: f32 = 1.0 / 35_000.0;
/// The preamp's de-emphasis (H19), fitted to Hammond's chart and two measured C3s once each key's wire
/// and the generator's curve are taken out: a low shelf and a high shelf, so one sine through the organ
/// is +5.5 dB under 150 Hz, 0 at 440 Hz, −4 at 1 kHz, −6.5 at 2.2 kHz and −12.5 from 5 kHz up.
const DEEMPH_LOW: (f32, f32, f32) = (406.3, std::f32::consts::FRAC_1_SQRT_2, 9.72);
const DEEMPH_HIGH: (f32, f32, f32) = (2672.1, 0.815, -8.14);
/// The swell pedal closed (H62, its patent): the mids 30 dB down, the low bass 6 and the high treble
/// 10, as a shelf up 24 dB in the bass and one up 20 dB in the treble around the cut.
const SWELL_DB: f32 = -30.0;
const SWELL_LOW: (f32, f32, f32) = (120.0, std::f32::consts::FRAC_1_SQRT_2, 24.0);
const SWELL_HIGH: (f32, f32, f32) = (3500.0, std::f32::consts::FRAC_1_SQRT_2, 20.0);
/// The preamp: its gain into the clip at `drive` 0, and how many dB `drive` 1 adds.
const DRIVE_IN: f32 = 0.35;
const DRIVE_DB: f32 = 20.0;
/// How long a setting takes to glide to a new value.
const GLIDE: f32 = 0.01;
/// After its sound stops it runs on this long, so its line and filters empty, fading out over the last
/// millisecond.
const TAIL: f32 = 0.012;
const TAIL_FADE: f32 = 0.001;

/// Wheel `n`'s frequency (0-based: wheel 1 is 0).
fn wheel_hz(n: usize) -> f64 {
    if n >= 84 {
        // 192 teeth on the shafts of F to B (H3).
        return 20.0 * RATIO[n - 84 + 5] * 192.0;
    }
    20.0 * RATIO[n % 12] * 2f64.powi(n as i32 / 12 + 1)
}

/// The shaft wheel `n` (0-based) turns on, 0 to 47: wheels n and n + 48 share one, and the 192-tooth
/// wheels share F to B's 16-tooth ones (H3).
fn shaft_of(n: usize) -> usize {
    if n < 48 {
        n
    } else if n < 84 {
        n - 48
    } else {
        n - 84 + 41
    }
}

/// The wheel (0-based) that drawbar `bar` of key `key` plays: past the top folded back an octave at a
/// time into the 91, and the 16′ of the bottom octave on its 8′'s wheel (H25: the B3's manuals leave
/// wheels 1 to 12 to the pedals; below C2, the key's own 8′).
fn wheel_of(key: usize, bar: usize) -> usize {
    let mut w = key as i32 - 23 + FOOTAGE[bar];
    if w < 13 {
        w = key as i32 - 23;
    }
    while w < 1 {
        w += 12;
    }
    while w > WHEELS as i32 {
        w -= 12;
    }
    w as usize - 1
}

/// The resistance wire between key `key` (MIDI) and drawbar `bar`'s busbar, in ohms: an upper manual of
/// a 1965 C3, wired as a B3 (H16, Kon's taper chart), each row the keys (1 to 61) to which its value
/// reaches.
fn wire(key: usize, bar: usize) -> f32 {
    const ROWS: [&[(i32, f32)]; 9] = [
        &[(10, 104.0), (11, 124.0), (12, 145.0), (16, 53.0), (24, 36.0), (36, 24.0), (48, 16.0), (61, 11.0)],
        &[(14, 36.0), (38, 24.0), (50, 16.0), (61, 11.0)],
        &[(15, 52.0), (17, 39.0), (19, 37.0), (21, 35.0), (23, 34.0), (37, 24.0), (49, 16.0), (61, 11.0)],
        &[(13, 37.0), (39, 24.0), (61, 36.0)],
        &[(12, 11.0), (20, 16.0), (40, 24.0), (52, 35.0), (61, 51.0)],
        &[(11, 11.0), (19, 16.0), (41, 24.0), (55, 37.0), (61, 52.0)],
        &[(18, 16.0), (42, 24.0), (51, 37.0), (61, 54.5)],
        &[(42, 24.0), (48, 37.0), (61, 51.0)],
        &[(43, 24.0), (61, 52.0)],
    ];
    let k = (key as i32 - KEY_ONE).clamp(1, 61);
    ROWS[bar].iter().find(|r| k <= r.0).map_or(24.0, |r| r.1)
}

/// The generator's level at wheel `n` (0-based), in dB against wheel 46 (H11: the median of 30 B3s and
/// C3s at their terminal strips), between the measured wheels; wheels 1 to 12 as wheel 13 (a B3's are
/// the pedals' complex wheels).
fn generator_db(n: usize) -> f32 {
    const AT: [(f32, f32); 13] = [
        (13.0, 0.9),
        (19.0, -0.3),
        (25.0, -1.2),
        (31.0, -1.5),
        (36.0, -1.6),
        (37.0, -0.6),
        (46.0, 0.0),
        (49.0, -0.9),
        (61.0, 1.4),
        (67.0, 2.1),
        (73.0, 0.4),
        (85.0, 2.2),
        (91.0, 0.2),
    ];
    let w = (n + 1).max(13) as f32;
    let i = AT.iter().position(|a| a.0 >= w).unwrap_or(AT.len() - 1).max(1);
    let (a, b) = (AT[i - 1], AT[i]);
    a.1 + (b.1 - a.1) * ((w - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// A number about 0 with a spread about 1, fixed for `a` and `b`: four of `hash`'s units summed.
fn scatter(a: u32, b: u32) -> f32 {
    let u = |j: u32| (hash(a, b.wrapping_add(j)) >> 8) as f32 / (1u32 << 24) as f32;
    (u(0) + u(1) + u(2) + u(3) - 2.0) * 3f32.sqrt()
}

/// A drawbar's gain, 0 to 8: the measured steps (H30), the dB between two of them, and straight down
/// to silence below 1.
fn bar_gain(n: f32) -> f32 {
    let n = clampf(n, 0.0, 8.0);
    if n < 1.0 {
        return n * db_to_gain(STEPS_DB[1]);
    }
    let i = (n as usize).min(7);
    let t = n - i as f32;
    db_to_gain(STEPS_DB[i] + (STEPS_DB[i + 1] - STEPS_DB[i]) * t)
}

/// A choice's place: the nearest whole number from 0 to `last`.
fn choice(x: f32, last: usize) -> usize {
    clampf(x + 0.5, 0.0, last as f32 + 0.5) as usize
}

/// Smoothstep: how a contact's gain moves, with no corner at either end.
fn smooth(g: f32) -> f32 {
    g * g * (3.0 - 2.0 * g)
}

/// The magnitude of m2-dsp's shelf `Filter` at `f`, at `sr`: its trapezoidal state-variable filter's
/// transfer function (Simper's), worked out in complex numbers.
fn shelf_gain(sr: f32, (f0, q, gain_db): (f32, f32, f32), low: bool, f: f32) -> f32 {
    let a = 10f32.powf(gain_db / 40.0);
    let k = 1.0 / q;
    let w = (std::f32::consts::PI * clampf(f0, 10.0, 0.45 * sr) / sr).tan();
    let (g, m) =
        if low { (w / a.sqrt(), [1.0, k * (a - 1.0), a * a - 1.0]) } else { (w * a.sqrt(), [a * a, k * (1.0 - a) * a, 1.0 - a * a]) };
    // z⁻¹ and z⁻² at f; then the band and low outputs, g(1 − z⁻²)/D and g²(1 + z⁻¹)²/D.
    let th = std::f32::consts::TAU * f / sr;
    let (c1, s1, c2, s2) = (th.cos(), -th.sin(), (2.0 * th).cos(), -(2.0 * th).sin());
    let d = (
        1.0 + g * k + g * g + (2.0 * g * g - 2.0) * c1 + (1.0 - g * k + g * g) * c2,
        (2.0 * g * g - 2.0) * s1 + (1.0 - g * k + g * g) * s2,
    );
    let band = (g * (1.0 - c2), -g * s2);
    let low_ = (g * g * (1.0 + 2.0 * c1 + c2), g * g * (2.0 * s1 + s2));
    let num = (m[0] * d.0 + m[1] * band.0 + m[2] * low_.0, m[0] * d.1 + m[1] * band.1 + m[2] * low_.1);
    ((num.0 * num.0 + num.1 * num.1) / (d.0 * d.0 + d.1 * d.1)).sqrt()
}

/// The wheels that sound this tick, side by side: each one's levels and their steps a sample, its
/// step and its phase at the clock's 0.
struct Sounding {
    amp: [f32; WHEELS],
    amp_step: [f32; WHEELS],
    perc: [f32; WHEELS],
    perc_step: [f32; WHEELS],
    dt: [u32; WHEELS],
    phase: [u32; WHEELS],
}

/// `sin(2π turn)` for a turn in 32-bit fractions: m2-dsp's `sin2pi`'s polynomial, folded with no
/// branch, so a sum of many runs straight.
#[allow(clippy::approx_constant)]
fn sine(turn: u32) -> f32 {
    let y = (turn as i32 >> 8) as f32 * (1.0 / 16_777_216.0);
    let q = y.abs();
    let z = q.min(0.5 - q);
    let z2 = z * z;
    (z * (6.283_185 + z2 * (-41.341_656 + z2 * (81.601_006 + z2 * (-76.549_78 + z2 * 39.536_705))))).copysign(y)
}

/// A wheel's sound at a turn: its sine and a little of its octave (cos 2φ = 1 − 2 sin²φ).
fn wheel(turn: u32) -> f32 {
    let s = sine(turn);
    s + OCTAVE * (1.0 - 2.0 * s * s)
}

/// A number from 0 to 1, fixed for contact `c` of key `k` and its `j`th time: when it first closes
/// (j 0), how long each bounce is shut and open (1), whether, when and how long it bounces late (2 to
/// 4).
fn unit(k: usize, c: usize, j: u32) -> f32 {
    (hash(k as u32 * 16 + c as u32, j + 0x0B3) >> 8) as f32 / (1u32 << 24) as f32
}

/// One key: how many notes hold it, how long since it went down, and its nine contacts.
#[derive(Clone, Copy)]
struct Key {
    held: u8,
    /// Samples (on its clock) since it went down.
    age: u32,
    /// Each contact's way from open (0) to closed (1), and where it was when the key last went down
    /// (still fading out from before, or 0).
    contact: [f32; 9],
    from: [f32; 9],
    /// Each contact smoothed, against which it rings.
    slow: [f32; 9],
    /// When each contact first touches and when it bounces off the bottom (never: −1), in samples
    /// after the key went down, set by the key's speed; and when every contact rests.
    first: [f32; 9],
    late: [f32; 9],
    settle: u32,
    /// Its contacts move (it is played sample by sample), it has just come to rest (so the next tick
    /// sums it with the wheels at once, not from silence), and it sounds at all.
    moving: bool,
    joined: bool,
    sounding: bool,
}

/// The scanner's delay line (H52, WDG16): 18 coils in series and a capacitor at each node to ground,
/// ended in 15 kΩ, solved by leapfrog (each coil's current from the voltages either side, then each
/// node's voltage from the currents), in steps short enough to stay stable. Currents are kept times the
/// line's impedance √(L/C), so all its numbers are volts.
struct Line {
    u: [f32; 18],
    v: [f32; 19],
    /// Its sections' frequency (1/√(LC)) times a step, its steps a sample, its coils' loss and its
    /// end's conductance (against √(L/C)).
    a: f32,
    steps: u32,
    loss: f32,
    end: f32,
}

impl Line {
    fn new(sr: f32) -> Self {
        let steps = (1.0 / (LINE_STEP * sr)).ceil().max(1.0);
        let z0 = (LINE_L / LINE_C).sqrt();
        Line {
            u: [0.0; 18],
            v: [0.0; 19],
            a: 1.0 / ((LINE_L * LINE_C).sqrt() * sr * steps),
            steps: steps as u32,
            loss: LINE_LOSS / z0,
            end: z0 / LINE_END,
        }
    }

    fn clear(&mut self) {
        self.u = [0.0; 18];
        self.v = [0.0; 19];
    }

    /// A sample of `x` in, through a source of `source` (its conductance against √(L/C); infinite: the
    /// input node is `x`).
    fn tick(&mut self, x: f32, source: f32) {
        let a = self.a;
        let (damp, end) = (1.0 / (1.0 + a * self.loss), 1.0 / (1.0 + 4.0 * a * self.end));
        for _ in 0..self.steps {
            for k in 0..18 {
                self.u[k] = (self.u[k] + a * (self.v[k] - self.v[k + 1])) * damp;
            }
            self.v[0] = if source.is_finite() { (self.v[0] + a * (source * x - self.u[0])) / (1.0 + a * source) } else { x };
            for k in 1..18 {
                self.v[k] += a * (self.u[k - 1] - self.u[k]);
            }
            // The last capacitor is a quarter of the others (1 nF).
            self.v[18] = (self.v[18] + 4.0 * a * self.u[17]) * end;
        }
    }

    fn flush(&mut self) {
        self.u = self.u.map(flush);
        self.v = self.v.map(flush);
    }
}

pub struct Organ {
    sr: f32,
    /// Its clock: samples it has run, which sets every wheel's phase.
    clock: u32,
    /// Where its clock is in a tick.
    sub: u32,
    /// Its keys, and each key's wheel and wire (24 Ω over its resistance) for each drawbar: kept apart
    /// from the rest (on the heap), so a kernel's small stack never holds them.
    keys: Box<[Key]>,
    wheel_of: Box<[[u8; 9]]>,
    taper: Box<[[f32; 9]]>,
    /// The contacts' times in samples: the longest a bounce's shut or open lasts, and its step.
    chatter: f32,
    chatter_step: f32,
    /// A contact's smoothing a sample, for its ring.
    ring: f32,
    /// The notes held, by id: their key, so an Off finds it.
    notes: [(u32, u8); HELD],
    held: usize,
    /// Each wheel's step a sample and phase at its clock's 0, in 32-bit fractions of a turn, and its
    /// fixed gain: the generator's level, its scatter, the unit, and its fade near Nyquist.
    dt: [u32; WHEELS],
    phase: [u32; WHEELS],
    fixed: [f32; WHEELS],
    /// Each shaft's turn a tick and its phase, for its wobble, and how deep it is (by `leak`).
    shaft_dt: [u32; 48],
    shaft_phase: [u32; 48],
    wobble: f32,
    /// Each wheel's compartment mates (none: 255) and how much it leaks into each; each high wheel's
    /// leak into everything.
    mates: [[u8; 3]; WHEELS],
    mate_gain: [[f32; 3]; WHEELS],
    high: [f32; WHEELS],
    /// Each wheel's gain at the last tick (where this one starts) and at this one (where it heads).
    g_from: [f32; WHEELS],
    g_to: [f32; WHEELS],
    /// Each wheel's level from the resting keys' drawbars and from the percussion at the last tick,
    /// and where it heads by the next; and its load and busbar this tick.
    amp: [f32; WHEELS],
    amp_to: [f32; WHEELS],
    perc: [f32; WHEELS],
    perc_to: [f32; WHEELS],
    load: [f32; WHEELS],
    busbar: [f32; WHEELS],
    /// The wheels sounding this tick, `sounding` of them, and the keys.
    on: Sounding,
    sounding: usize,
    keys_sounding: usize,
    /// The keys whose contacts move, `moving` of them.
    moving_keys: [u8; 128],
    moving: usize,
    /// This tick's drawbar gains (the 1′'s 0 while the percussion is on), the percussion's level and
    /// drawbar, and each contact's moves a sample: closing (or bouncing) and opening; and the bounces.
    bars: [f32; 9],
    perc_level: f32,
    harmonic: usize,
    close: f32,
    open: f32,
    chatters: f32,
    /// The percussion's envelope, its fall a sample while a key is held and its recharge while none is,
    /// and its highpass.
    perc_env: f32,
    perc_fall: f32,
    rearm: f32,
    perc_hp: (f32, f32),
    perc_pole: f32,
    /// The scanner: its line, its rotor's turn, its tap setting and the one it leaves, how far it has
    /// crossfaded from that one, how much it is on and how much chorus, gliding.
    line: Line,
    scan: f32,
    taps: usize,
    taps_from: usize,
    taps_fade: f32,
    fade_step: f32,
    scan_on: f32,
    chorus: f32,
    dividers: [f32; 19],
    /// The swell pedal, gliding, and its closed sound's shelves; the de-emphasis and its gain at 440 Hz.
    swell: f32,
    swell_shelves: [Filter; 2],
    swell_s: [[f32; 2]; 2],
    deemph: [Filter; 2],
    deemph_s: [[f32; 2]; 2],
    deemph_gain: f32,
    /// The preamp: its clip, and its gains into it and out, gliding.
    clip: Clip,
    drive_in: f32,
    drive_out: f32,
    gain: f32,
    /// A setting's glide a tick, and whether no tick has run yet (the settings start where they are).
    glide: f32,
    first: bool,
    /// Samples to run after its sound stops, so its line and filters empty, and the last ones' fade.
    tail: u32,
    tail_len: u32,
    tail_fade: u32,
    /// The mod wheel, 0 to 1.
    wheel: f32,
    /// This call's events, as they come.
    events: Vec<Event>,
}

/// A key at rest.
const KEY: Key = Key {
    held: 0,
    age: 0,
    contact: [0.0; 9],
    from: [0.0; 9],
    slow: [0.0; 9],
    first: [0.0; 9],
    late: [-1.0; 9],
    settle: 0,
    moving: false,
    joined: false,
    sounding: false,
};

/// What an organ holds on the heap: its keys, their wheels and wires, and its events.
type Held = (Box<[Key]>, Box<[[u8; 9]]>, Box<[[f32; 9]]>, Vec<Event>);

impl Organ {
    /// Its heap, made once at its birth.
    fn heap() -> Held {
        (
            vec![KEY; 128].into_boxed_slice(),
            (0..128).map(|k| std::array::from_fn(|b| wheel_of(k.clamp(LOWEST as usize, HIGHEST as usize), b) as u8)).collect(),
            (0..128).map(|k| std::array::from_fn(|b| 24.0 / wire(k, b))).collect(),
            Vec::with_capacity(4096),
        )
    }

    fn with(sr: f32, (mut keys, wheel_of, taper, mut events): Held) -> Self {
        events.clear();
        keys.fill(KEY);
        let to_u32 = |turns: f64| (turns.rem_euclid(1.0) * 4_294_967_296.0) as u64 as u32;
        // The wheels' compartments (H4): {n, n+12, n+48, n+60} and {n+24, n+36, n+72, and n+79 for F to B}.
        let mut mates = [[255u8; 3]; WHEELS];
        let mut mate_gain = [[0.0; 3]; WHEELS];
        for c in 0..12 {
            let a = [c, c + 12, c + 48, c + 60];
            let b = [c + 24, c + 36, c + 72, if c >= 5 { c + 79 } else { usize::MAX }];
            for comp in [a, b] {
                for &w in comp.iter().filter(|&&w| w < WHEELS) {
                    for (j, &m) in comp.iter().filter(|&&m| m < WHEELS && m != w).enumerate() {
                        let octaves = (wheel_hz(m) / wheel_hz(w)).log2() as f32;
                        mates[w][j] = m as u8;
                        mate_gain[w][j] = db_to_gain(COMPARTMENT_DB + COMPARTMENT_SLOPE * octaves.clamp(-4.0, 0.5));
                    }
                }
            }
        }
        let deemph = [
            Filter::low_shelf(sr, DEEMPH_LOW.0, DEEMPH_LOW.1, DEEMPH_LOW.2),
            Filter::high_shelf(sr, DEEMPH_HIGH.0, DEEMPH_HIGH.1, DEEMPH_HIGH.2),
        ];
        let at_440 = shelf_gain(sr, DEEMPH_LOW, true, 440.0) * shelf_gain(sr, DEEMPH_HIGH, false, 440.0);
        let fixed: [f32; WHEELS] = std::array::from_fn(|w| {
            let f = wheel_hz(w);
            let fade = ((0.45 * sr as f64 - f) / (0.05 * sr as f64)).clamp(0.0, 1.0) as f32;
            let sd = clampf(SCATTER_DB[(w >= 48) as usize] * scatter(w as u32, 0x5CA7_7E40), -SCATTER_MAX_DB, SCATTER_MAX_DB);
            UNIT * fade * db_to_gain(generator_db(w) + sd)
        });
        let shaft_dt: [u32; 48] = std::array::from_fn(|s| to_u32(20.0 * RATIO[s % 12] * TICK as f64 / sr as f64));
        let mut o = Organ {
            sr,
            clock: 0,
            sub: 0,
            keys,
            wheel_of,
            taper,
            chatter: CHATTER * sr,
            chatter_step: (CHATTER_STEP * sr).max(1.0),
            ring: 1.0 - (-1.0 / (RING_TIME * sr)).exp(),
            notes: [(0, 0); HELD],
            held: 0,
            dt: std::array::from_fn(|w| to_u32(wheel_hz(w) / sr as f64)),
            phase: std::array::from_fn(|w| hash(w as u32, 0x4F52_4741)),
            fixed,
            shaft_dt,
            shaft_phase: std::array::from_fn(|s| hash(s as u32, 0x5348_4654)),
            wobble: 0.0,
            mates,
            mate_gain,
            high: std::array::from_fn(|w| {
                let under =
                    if w < HIGH_FROM { LOW_STEP_DB + LOW_SLOPE_DB * (wheel_hz(HIGH_FROM) / wheel_hz(w)).log2() as f32 } else { 0.0 };
                db_to_gain(HIGH_DB - under + HIGH_SCATTER_DB * scatter(w as u32, 0x4C45_414B))
            }),
            g_from: [0.0; WHEELS],
            g_to: [0.0; WHEELS],
            amp: [0.0; WHEELS],
            amp_to: [0.0; WHEELS],
            perc: [0.0; WHEELS],
            perc_to: [0.0; WHEELS],
            load: [0.0; WHEELS],
            busbar: [0.0; WHEELS],
            on: Sounding {
                amp: [0.0; WHEELS],
                amp_step: [0.0; WHEELS],
                perc: [0.0; WHEELS],
                perc_step: [0.0; WHEELS],
                dt: [0; WHEELS],
                phase: [0; WHEELS],
            },
            sounding: 0,
            keys_sounding: 0,
            moving_keys: [0; 128],
            moving: 0,
            bars: [0.0; 9],
            perc_level: 0.0,
            harmonic: THIRD,
            close: 1.0,
            open: 1.0,
            chatters: 0.0,
            perc_env: 1.0,
            perc_fall: 1.0,
            rearm: (-1.0 / (REARM * sr)).exp(),
            perc_hp: (0.0, 0.0),
            perc_pole: (-std::f32::consts::TAU * PERC_HIGHPASS / sr).exp(),
            line: Line::new(sr),
            scan: 0.0,
            taps: 2,
            taps_from: 2,
            taps_fade: 0.0,
            fade_step: 1.0 / (GLIDE * sr),
            scan_on: 0.0,
            chorus: 0.0,
            dividers: std::array::from_fn(|t| db_to_gain(if t < 7 { DIVIDERS_DB[t] } else { 0.0 })),
            swell: 1.0,
            swell_shelves: [
                Filter::low_shelf(sr, SWELL_LOW.0, SWELL_LOW.1, SWELL_LOW.2),
                Filter::high_shelf(sr, SWELL_HIGH.0, SWELL_HIGH.1, SWELL_HIGH.2),
            ],
            swell_s: [[0.0; 2]; 2],
            deemph,
            deemph_s: [[0.0; 2]; 2],
            deemph_gain: 1.0 / at_440,
            clip: Clip::default(),
            drive_in: 0.0,
            drive_out: 0.0,
            gain: 0.0,
            glide: (-(TICK as f32) / (GLIDE * sr)).exp(),
            first: true,
            tail: 0,
            tail_len: (TAIL * sr) as u32 + 64,
            tail_fade: ((TAIL_FADE * sr) as u32).max(1),
            wheel: 0.0,
            events,
        };
        o.g_to = std::array::from_fn(|w| o.fixed[w] * o.wobble(w, 0));
        o.g_from = o.g_to;
        o
    }

    /// Wheel `w`'s wobble on its shaft at clock `t`.
    fn wobble(&self, w: usize, t: u32) -> f32 {
        let s = shaft_of(w);
        1.0 + self.wobble * sine(self.shaft_phase[s].wrapping_add(self.shaft_dt[s].wrapping_mul(t / TICK)))
    }

    /// Key `k` moves from now: it is played sample by sample until its contacts rest.
    fn set_moving(&mut self, k: usize) {
        if !self.keys[k].moving {
            self.keys[k].moving = true;
            self.moving_keys[self.moving] = k as u8;
            self.moving += 1;
        }
    }

    /// A note goes down: its key, folded into the organ's, held once more, its contacts set to close
    /// at its speed.
    fn down(&mut self, id: u32, pitch: f32, velocity: f32) {
        if self.held >= HELD {
            return;
        }
        let mut k = pitch_of(pitch).round() as i32;
        while k < LOWEST {
            k += 12;
        }
        while k > HIGHEST {
            k -= 12;
        }
        let k = k as usize;
        let sr = self.sr;
        let (chatter, chatters) = (self.chatter, self.chatters);
        let key = &mut self.keys[k];
        // Let go but still resting (its fade starts at the next tick), it stays closed; let go and
        // fading out, or silent, its contacts start over from where they are.
        let start = key.held == 0 && (key.moving || !key.sounding);
        if start {
            key.age = 0;
            key.from = key.contact;
            // Its speed (H34) from its velocity, so its contacts' spread over 1.5 mm: in order, the 1′
            // first and the 16′ last, each a little earlier or later within its place.
            let v = clampf(velocity, 0.0, 1.0);
            let speed = SPEED[0] * (SPEED[1] / SPEED[0]).powf(v * v);
            let spread = TRAVEL / speed * sr;
            let late = ((speed - 0.4) / (SPEED[1] - 0.4)).clamp(0.0, 1.0);
            let mut settle = 0.0f32;
            for c in 0..9 {
                key.first[c] = spread * ((8 - c) as f32 + 0.5 * unit(k, c, 0)) / 8.5;
                let outer = matches!(c, 0 | 1 | 7 | 8);
                key.late[c] = if outer && unit(k, c, 2) < late { key.first[c] + (LATE + LATE_SPAN * unit(k, c, 3)) * sr } else { -1.0 };
                settle = settle.max(key.first[c] + 2.0 * chatter).max(key.late[c] + LATE_LONG * sr * chatters.max(1.0));
            }
            key.settle = settle as u32 + 2;
        }
        key.held = key.held.saturating_add(1);
        if !key.sounding {
            key.sounding = true;
            self.keys_sounding += 1;
        }
        if start {
            self.set_moving(k);
        }
        self.notes[self.held] = (id, k as u8);
        self.held += 1;
    }

    /// A note comes up: its key held once less; let go, its contacts open.
    fn up(&mut self, id: u32) {
        if let Some(i) = self.notes[..self.held].iter().position(|n| n.0 == id) {
            let k = self.notes[i].1 as usize;
            self.keys[k].held = self.keys[k].held.saturating_sub(1);
            self.held -= 1;
            self.notes[i] = self.notes[self.held];
        }
    }

    /// Where contact `c` of key `k` heads, `age` samples after the key went down: before it first
    /// touches, what it held then, fading out; then chattering, shut or open at random; then shut, but
    /// for a late bounce off the key's bottom.
    fn target(&self, k: usize, c: usize, age: u32, from: f32) -> f32 {
        let key = &self.keys[k];
        let age = age as f32;
        let first = key.first[c];
        if age < first {
            return from * (1.0 - age * self.open).max(0.0);
        }
        let chatter = (1.0 + 2.0 * unit(k, c, 1)) / 3.0 * self.chatter * self.chatters;
        if age < first + chatter {
            let n = ((age - first) / self.chatter_step) as u32;
            return (hash(k as u32 * 16 + c as u32, n ^ 0x5EED_0000) & 1) as f32;
        }
        let late = key.late[c];
        if late >= 0.0 && age >= late && age < late + (0.25 + 0.75 * unit(k, c, 4)) * LATE_LONG * self.sr * self.chatters {
            let n = ((age - late) / self.chatter_step) as u32;
            return (hash(k as u32 * 16 + c as u32, n ^ 0x1A7E_0000) & 1) as f32;
        }
        1.0
    }

    /// The moving keys' contacts take a sample's step, and their sound at clock `t`: the drawbars', and
    /// the percussion's.
    fn moving_sound(&mut self, t: u32) -> (f32, f32) {
        let (mut x, mut xp) = (0.0, 0.0);
        let mut i = 0;
        while i < self.moving {
            let k = self.moving_keys[i] as usize;
            let key = self.keys[k];
            let mut contact = key.contact;
            let mut slow = key.slow;
            let mut rest = true;
            for c in 0..9 {
                let (to, rate) = if key.held > 0 { (self.target(k, c, key.age, key.from[c]), self.close) } else { (0.0, self.open) };
                let g = contact[c] + (to - contact[c]).clamp(-rate, rate);
                contact[c] = g;
                let s = smooth(g);
                // It rings past each step, then settles where it landed.
                slow[c] += self.ring * (s - slow[c]);
                if (slow[c] - s).abs() < 1e-6 {
                    slow[c] = s;
                }
                let s = s + RING * (s - slow[c]);
                rest &= g == if key.held > 0 { 1.0 } else { 0.0 } && slow[c] == g;
                if s != 0.0 {
                    let w = self.wheel_of[k][c] as usize;
                    let at = |w: usize| self.phase[w].wrapping_add(self.dt[w].wrapping_mul(t));
                    x += self.bars[c] * self.taper[k][c] * self.g_from[w] * s * wheel(at(w));
                    if c == ONE_FOOT && self.perc_level > 0.0 {
                        let h = self.wheel_of[k][self.harmonic] as usize;
                        xp += self.perc_env * self.perc_level * self.taper[k][self.harmonic] * self.g_from[h] * s * wheel(at(h));
                    }
                }
            }
            let key = &mut self.keys[k];
            key.contact = contact;
            key.slow = slow;
            key.age = key.age.saturating_add(1);
            // Held, it rests once past its last bounce, every contact shut; let go, once all are open.
            rest &= key.held == 0 || key.age > key.settle;
            i += 1;
            if rest && self.sub == 0 {
                // It rests: the tick that starts now sums it with the wheels, or it is silent.
                key.moving = false;
                if key.held == 0 {
                    key.sounding = false;
                    self.keys_sounding -= 1;
                } else {
                    key.joined = true;
                }
                i -= 1;
                self.moving -= 1;
                self.moving_keys[i] = self.moving_keys[self.moving];
            }
        }
        (x, xp)
    }

    /// A control tick: the settings move; each key's contacts load their wheels and feed the leaks;
    /// each resting key's drawbars are summed onto its wheels; a resting key let go starts to move.
    fn tick(&mut self, at: &dyn Fn(usize) -> f32) {
        let sr = self.sr;
        let click = clampf(at(CLICK), 0.0, 1.0);
        let edge = SOFT_CLOSE * (1.0 - (2.0 * click).min(1.0)).powi(2) * sr;
        self.close = 1.0 / edge.max(1.0);
        self.open = 1.0 / (OPEN * sr);
        self.chatters = 2.0 * click;
        // The percussion's level: 0 off, 0.5 a B3's soft (6 dB down), 1 its normal; fast starts louder.
        // While it is on the 1′ is silent, and from soft to normal the drawbars drop up to 3 dB.
        let perc_level = clampf(at(PERCUSSION), 0.0, 1.0);
        let perc_on = perc_level > 0.0;
        let fast = choice(at(DECAY), 1) == 0;
        self.perc_level = perc_level * if fast { PERC_FAST } else { 1.0 };
        self.harmonic = if choice(at(HARMONIC), 1) == 0 { SECOND } else { THIRD };
        self.perc_fall = (-T60 / (PERC_TIME[(!fast) as usize] * sr)).exp();
        let leak = clampf(at(LEAK), 0.0, 1.0) / LEAK_REAL;
        self.wobble = WOBBLE * leak;
        let mut bars: [f32; 9] = std::array::from_fn(|b| bar_gain(at(BARS + b)));
        if perc_on {
            bars[ONE_FOOT] = 0.0;
            let down = db_to_gain(-PERC_DROP_DB * ((perc_level - 0.5) * 2.0).clamp(0.0, 1.0));
            bars.iter_mut().for_each(|g| *g *= down);
        }
        self.bars = bars;
        // Each wheel lands where it was heading, and heads anew.
        self.amp = self.amp_to;
        self.perc = self.perc_to;
        self.g_from = self.g_to;
        self.amp_to = [0.0; WHEELS];
        self.perc_to = [0.0; WHEELS];
        self.load = [0.0; WHEELS];
        self.busbar = [0.0; WHEELS];
        // Every drawbar out on every held key, for the high wheels' leak.
        let mut contacts = 0.0;
        for k in 0..128 {
            let key = self.keys[k];
            if !key.sounding {
                continue;
            }
            for (c, &bar) in bars.iter().enumerate() {
                if bar == 0.0 {
                    continue;
                }
                let state = if key.moving { smooth(key.contact[c]) } else { 1.0 };
                let w = self.wheel_of[k][c] as usize;
                self.load[w] += self.taper[k][c] * state;
                self.busbar[w] += bar * self.taper[k][c] * state;
                contacts += bar * state;
            }
            if key.moving {
                continue;
            }
            if key.held == 0 {
                // A resting key let go: from now it fades sample by sample, and the wheels' sum
                // drops it at once.
                self.set_moving(k);
                for (c, &bar) in bars.iter().enumerate() {
                    let w = self.wheel_of[k][c] as usize;
                    self.amp[w] -= bar * self.taper[k][c] * self.g_from[w];
                    if c == ONE_FOOT && self.perc_level > 0.0 {
                        let h = self.wheel_of[k][self.harmonic] as usize;
                        self.perc[h] -= self.perc_level * self.taper[k][self.harmonic] * self.g_from[h];
                    }
                }
                continue;
            }
            let joined = key.joined;
            self.keys[k].joined = false;
            for (c, &bar) in bars.iter().enumerate() {
                if bar == 0.0 {
                    continue;
                }
                let w = self.wheel_of[k][c] as usize;
                self.amp_to[w] += bar * self.taper[k][c];
                if joined {
                    // Played sample by sample until now: the sum takes it over at its whole level.
                    self.amp[w] += bar * self.taper[k][c] * self.g_from[w];
                }
            }
            if perc_on {
                let h = self.wheel_of[k][self.harmonic] as usize;
                self.perc_to[h] += self.perc_level * self.taper[k][self.harmonic];
                if joined {
                    self.perc[h] += self.perc_level * self.taper[k][self.harmonic] * self.g_from[h];
                }
            }
        }
        // Each wheel's gain by the next tick: its fixed gain, what its loads rob from it, its wobble.
        let next = self.clock.wrapping_add(TICK);
        for w in 0..WHEELS {
            let rob = (1.0 + SOURCE) / (1.0 + SOURCE * self.load[w].max(1.0));
            self.g_to[w] = self.fixed[w] * rob * self.wobble(w, next);
        }
        // The leaks (H20 to H24): each sounding wheel's compartment mates, and the high wheels into
        // every held contact.
        if leak > 0.0 {
            for w in 0..WHEELS {
                if self.busbar[w] > 0.0 {
                    for j in 0..3 {
                        let m = self.mates[w][j];
                        if m != 255 {
                            self.amp_to[m as usize] += leak * self.mate_gain[w][j] * self.busbar[w];
                        }
                    }
                }
            }
            if contacts > 0.0 {
                for w in 0..WHEELS {
                    // Leaks far under a whole wheel (−150 dB) aren't worth a sine.
                    let l = leak * self.high[w] * contacts;
                    if l > 3e-8 {
                        self.amp_to[w] += l;
                    }
                }
            }
        }
        // The wheels that sound this tick, side by side, so each sample's sum runs straight through them.
        let mut n = 0;
        let step = 1.0 / TICK as f32;
        for w in 0..WHEELS {
            let g = self.g_to[w];
            self.amp_to[w] *= g;
            self.perc_to[w] *= g;
            if self.amp[w].abs() < 1e-9 {
                self.amp[w] = 0.0;
            }
            if self.perc[w].abs() < 1e-9 {
                self.perc[w] = 0.0;
            }
            if self.amp[w] != 0.0 || self.amp_to[w] != 0.0 || self.perc[w] != 0.0 || self.perc_to[w] != 0.0 {
                let o = &mut self.on;
                o.amp[n] = self.amp[w];
                o.amp_step[n] = (self.amp_to[w] - self.amp[w]) * step;
                o.perc[n] = self.perc[w];
                o.perc_step[n] = (self.perc_to[w] - self.perc[w]) * step;
                o.dt[n] = self.dt[w];
                o.phase[n] = self.phase[w];
                n += 1;
            }
        }
        self.sounding = n;
        // The scanner's setting: off, V1 to V3, C1 to C3. A new tap setting crossfades from the old.
        let mode = choice(at(VIBRATO), 6);
        let (on, chorus) = if mode == 0 { (0.0, self.chorus) } else { (1.0, if mode >= 4 { 1.0 } else { 0.0 }) };
        let taps = if mode == 0 { self.taps } else { (mode - 1) % 3 };
        if self.first {
            self.taps = taps;
            self.taps_from = taps;
        } else if taps != self.taps {
            self.taps_from = self.taps;
            self.taps = taps;
            self.taps_fade = 1.0;
        }
        // The scanner's mix, the pedal, the preamp and the level glide to their settings.
        let g = (clampf(at(DRIVE), 0.0, 1.0) * DRIVE_DB / 20.0 * std::f32::consts::LN_10).exp();
        let targets = [
            on,
            chorus,
            clampf(at(SWELL), 0.0, 1.0),
            DRIVE_IN * g,
            1.0 / (1.5 * DRIVE_IN * g.powf(0.7)),
            db_to_gain(clampf(at(LEVEL), -60.0, 12.0)),
        ];
        let first = self.first;
        let glide = self.glide;
        for (x, to) in [&mut self.scan_on, &mut self.chorus, &mut self.swell, &mut self.drive_in, &mut self.drive_out, &mut self.gain]
            .into_iter()
            .zip(targets)
        {
            *x = if first { to } else { to + (*x - to) * glide };
            if (*x - to).abs() <= 1e-6 * (1.0 + to.abs()) {
                *x = to;
            }
        }
        self.first = false;
        self.line.flush();
        self.perc_hp = (flush(self.perc_hp.0), flush(self.perc_hp.1));
    }

    /// Whether any key or its sound is still there.
    fn sounds(&self) -> bool {
        self.sounding > 0 || self.keys_sounding > 0
    }

    /// The scanner's taps for setting `set` at its rotor's place `p` (0 to 16): two plates' taps
    /// crossfaded (H51).
    fn scanned(&self, set: usize, p: f32) -> f32 {
        let i = (p as usize).min(15);
        let a = p - i as f32;
        let (ta, tb) = (TAPS[set][PLATES[i]], TAPS[set][PLATES[(i + 1) % 16]]);
        (1.0 - a) * self.dividers[ta] * self.line.v[ta] + a * self.dividers[tb] * self.line.v[tb]
    }

    /// After its tail, its line and filters empty, as they were born.
    fn quiet(&mut self) {
        self.line.clear();
        self.perc_hp = (0.0, 0.0);
        self.swell_s = [[0.0; 2]; 2];
        self.deemph_s = [[0.0; 2]; 2];
        self.clip = Clip::default();
    }
}

impl Kernel for Organ {
    const INPUTS: usize = INPUTS;
    const OUTPUTS: usize = 2;
    const NOTES: &'static [usize] = &[NOTES];

    fn new(cfg: &Cfg) -> Self {
        Organ::with(cfg.sample_rate.max(1.0), Organ::heap())
    }

    fn reset(&mut self, cfg: &Cfg) {
        let held = (
            std::mem::take(&mut self.keys),
            std::mem::take(&mut self.wheel_of),
            std::mem::take(&mut self.taper),
            std::mem::take(&mut self.events),
        );
        *self = Organ::with(cfg.sample_rate.max(1.0), held);
    }

    fn process(&mut self, io: &mut Io) {
        self.events.clear();
        for e in io.events(NOTES) {
            if self.events.len() < self.events.capacity() {
                self.events.push(e);
            }
        }
        let (ins, [out, wheel_out]) = io.ports(std::array::from_fn::<_, { INPUTS - 1 }, _>(|p| (p + 1, 0)), [(0, 0), (1, 0)]);
        let mut next = 0;
        for i in 0..out.len() {
            let at = |p: usize| ins[p - 1][i];
            while next < self.events.len() && self.events[next].frame() <= i {
                match self.events[next] {
                    Event::On { id, pitch, velocity, .. } => self.down(id, pitch, velocity),
                    Event::Off { id, .. } => self.up(id),
                    // The mod wheel, on any channel.
                    Event::Midi { bytes: [status, 1, value], .. } if status & 0xF0 == 0xB0 => self.wheel = value.min(127) as f32 / 127.0,
                    _ => {}
                }
                next += 1;
            }
            wheel_out[i] = self.wheel;
            let sounds = self.sounds();
            if sounds {
                self.tail = self.tail_len;
            }
            if !(at(PLAYING) > 0.5 || sounds || self.tail > 0) {
                out[i] = 0.0;
                continue;
            }
            if self.sub == 0 {
                self.tick(&at);
            }
            // The wheels, each at its phase on the organ's clock: the resting keys' sum, then the
            // moving keys' contacts, sample by sample; the percussion apart.
            let t = self.clock;
            let (mut x, mut xp) = (0.0, 0.0);
            let o = &mut self.on;
            for j in 0..self.sounding {
                o.amp[j] += o.amp_step[j];
                o.perc[j] += o.perc_step[j];
                let s = wheel(o.phase[j].wrapping_add(o.dt[j].wrapping_mul(t)));
                x += o.amp[j] * s;
                xp += o.perc[j] * s;
            }
            let env = self.perc_env;
            xp *= env;
            self.sub = (self.sub + 1) % TICK;
            if self.moving > 0 {
                let (m, mp) = self.moving_sound(t);
                x += m;
                xp += mp;
            }
            self.clock = self.clock.wrapping_add(1);
            // The percussion's envelope falls while a key is held, and recharges while none is (H41).
            self.perc_env = if self.held > 0 {
                if env * self.perc_fall < END { 0.0 } else { env * self.perc_fall }
            } else {
                1.0 - (1.0 - env) * self.rearm
            };
            // The scanner: the line, its rotor, its taps; chorus adds the voltage across the resistor
            // before the line (H57).
            let mut y = x;
            if self.scan_on > 0.0 || self.taps_fade > 0.0 {
                let source = if self.chorus > 0.0 { (LINE_L / LINE_C).sqrt() / (self.chorus * CHORUS_R) } else { f32::INFINITY };
                self.line.tick(x, source);
                let p = 16.0 * self.scan;
                let mut wet = self.scanned(self.taps, p);
                if self.taps_fade > 0.0 {
                    wet += self.taps_fade * (self.scanned(self.taps_from, p) - wet);
                    self.taps_fade = (self.taps_fade - self.fade_step).max(0.0);
                }
                y = x + self.scan_on * (wet - self.line.v[0]);
            } else if self.line.v[0] != 0.0 {
                self.line.clear();
            }
            self.scan += SCANNER_HZ / self.sr;
            if self.scan >= 1.0 {
                self.scan -= 1.0;
            }
            // The percussion joins after the scanner, through its highpass (H39, H47).
            let (hx, hy) = self.perc_hp;
            let hp = self.perc_pole * (hy + xp - hx);
            self.perc_hp = (xp, hp);
            y += hp;
            // The swell pedal: its loud stator, and its soft one through the mesh, crossfaded (H62).
            if self.swell < 1.0 {
                let ([a, b], [sa, sb]) = (&self.swell_shelves, &mut self.swell_s);
                let soft = db_to_gain(SWELL_DB) * b.tick(sb, a.tick(sa, y));
                y = soft + self.swell * (y - soft);
            }
            // The preamp's de-emphasis (H19), its drive, and the level.
            let ([a, b], [sa, sb]) = (&self.deemph, &mut self.deemph_s);
            y = self.deemph_gain * b.tick(sb, a.tick(sa, y));
            let mut v = knee(self.clip.tick(self.drive_in * y) * self.drive_out) * self.gain;
            if !sounds && self.tail > 0 {
                self.tail -= 1;
                if self.tail < self.tail_fade {
                    v *= self.tail as f32 / self.tail_fade as f32;
                }
                if self.tail == 0 {
                    self.quiet();
                }
            }
            out[i] = v;
        }
    }

    fn active(&self) -> bool {
        self.sounds() || self.tail > 0
    }
}

export!(organ, Organ);
