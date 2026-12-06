//! PACK-37: the organ, one tone generator all its keys share, built as a B3's (design
//! `docs/designs/instruments/organ.md` §3): its wheels' pitches by the B3's gear ratios (the top seven
//! on 192 teeth), the tone balance (each key's wires, the generator's curve, the preamp's de-emphasis),
//! foldback at both ends, drawbars by the measured law, shared wheels that rob each other, wheels as
//! built (a level of their own, a wobble a shaft), leakage where a B3 leaks, the scanner's taps and
//! steps, the swell pedal, the percussion's circuit, the click by key speed, the mod wheel, its clock,
//! and what every kernel guarantees. The numbers come from the facts in the round's research
//! (`hammond.md`, cited H1 to H82) and from recordings of real organs (R1, below).

use m2_kernel::{Cfg, Event, Host, Kernel};

use super::*;
use crate::Organ;

const NAMES: [&str; 20] = [
    "notes",
    "d16",
    "d5",
    "d8",
    "d4",
    "d3",
    "d2",
    "d1_6",
    "d1_3",
    "d1",
    "percussion",
    "harmonic",
    "decay",
    "vibrato",
    "click",
    "leak",
    "drive",
    "swell",
    "level",
    "playing",
];
const D16: usize = 1;
const D5: usize = 2;
const D8: usize = 3;
const D4: usize = 4;
const D3: usize = 5;
const D2: usize = 6;
const D1_6: usize = 7;
const D1: usize = 9;
const PERCUSSION: usize = 10;
const HARMONIC: usize = 11;
const DECAY: usize = 12;
const VIBRATO: usize = 13;
const CLICK: usize = 14;
const LEAK: usize = 15;
const DRIVE: usize = 16;
const SWELL: usize = 17;
const PLAYING: usize = 19;

/// The vibrato menu's places: off, V1, V2, V3, C1, C2, C3.
const V1: f32 = 1.0;
const V3: f32 = 3.0;
const C3: f32 = 6.0;

/// The B3's gear ratios, C to B: a wheel's frequency is its note's ratio × 20 turns a second × its teeth.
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

/// Wheel `n`'s frequency (1 to 91), worked out here from the B3's gears, not from the kernel: 2 to 128
/// teeth, and wheels 85 to 91 192 teeth on the shafts of F to B (H3), so a just fifth over wheels 78 to
/// 84 (4189.09 Hz to 5924.57: R1's C8 measured 4188.6, its D8 4703.4).
fn wheel_hz(n: i32) -> f64 {
    if n >= 85 {
        return 20.0 * RATIO[(n - 85 + 5) as usize] * 192.0;
    }
    let (c, o) = ((n - 1) % 12, (n - 1) / 12);
    20.0 * RATIO[c as usize] * 2f64.powi(o + 1)
}

/// The organ's patch: the manifest's defaults with `changes`.
fn organ_patch(changes: &[(usize, f32)]) -> Vec<f32> {
    patch("organ", &NAMES, changes)
}

/// A plain patch: only the drawbars given, no percussion, vibrato, click, leak or drive.
fn plain(bars: &[(usize, f32)]) -> Vec<f32> {
    let mut c = vec![(D16, 0.0), (D5, 0.0), (D8, 0.0), (PERCUSSION, 0.0), (VIBRATO, 0.0), (CLICK, 0.0), (LEAK, 0.0), (DRIVE, 0.0)];
    c.extend_from_slice(bars);
    organ_patch(&c)
}

/// A key: its pitch, the frame it goes down and the frame it comes up (velocity 0.8).
#[derive(Clone, Copy)]
struct Key(f32, usize, usize);

/// A key pressed at a velocity: its pitch, down, up, velocity.
#[derive(Clone, Copy)]
struct Press(f32, usize, usize, f32);

impl From<Key> for Press {
    fn from(k: Key) -> Self {
        Press(k.0, k.1, k.2, 0.8)
    }
}

/// What the organ played: its sound, its wheel output, and whether it was active after each block.
struct Out {
    sound: Vec<f32>,
    wheel: Vec<f32>,
    active: Vec<bool>,
}

/// The organ at `sr`, in blocks of `block`, playing `keys` and the MIDI `midi`, `inputs` held.
fn play_organ(sr: f32, block: usize, inputs: &[f32], keys: &[Key], midi: &[(usize, [u8; 3])], frames: usize) -> Out {
    let presses: Vec<Press> = keys.iter().map(|&k| k.into()).collect();
    play_with(Host::<Organ>::of(Cfg::new(sr, block, 1)), block, inputs, &presses, midi, frames).0
}

/// The same, each key at its own velocity, at 48 kHz.
fn play_presses(inputs: &[f32], presses: &[Press], frames: usize) -> Vec<f32> {
    play_with(Host::<Organ>::of(Cfg::new(SR, BLOCK, 1)), BLOCK, inputs, presses, &[], frames).0.sound
}

fn play_with(
    mut host: Host<Organ>,
    block: usize,
    inputs: &[f32],
    keys: &[Press],
    midi: &[(usize, [u8; 3])],
    frames: usize,
) -> (Out, Host<Organ>) {
    let mut out = Out { sound: vec![], wheel: vec![], active: vec![] };
    let mut t = 0;
    let mut allocs = 0;
    while t < frames {
        let n = block.min(frames - t);
        let mut evs = vec![];
        for &(at, bytes) in midi {
            if (t..t + n).contains(&at) {
                evs.push((at, 0, Event::Midi { frame: at - t, bytes }));
            }
        }
        for (id, k) in keys.iter().enumerate() {
            if (t..t + n).contains(&k.2) {
                evs.push((k.2, 1, Event::Off { frame: k.2 - t, id: id as u32, velocity: 0.5 }));
            }
            if (t..t + n).contains(&k.1) {
                evs.push((k.1, 2, Event::On { frame: k.1 - t, id: id as u32, pitch: k.0, velocity: k.3, from_pitch: None }));
            }
        }
        // At one frame: controllers, then Offs, then Ons (RENDER-14).
        evs.sort_by_key(|e| (e.0, e.1));
        host.events(0, &evs.iter().map(|e| e.2).collect::<Vec<_>>());
        for (p, &v) in inputs.iter().enumerate().skip(1) {
            host.port_mut(p).fill(v);
        }
        let before = counting::here();
        host.process(n as u32);
        allocs += counting::here() - before;
        out.sound.extend_from_slice(&host.port_mut(Organ::INPUTS)[..n]);
        out.wheel.extend_from_slice(&host.port_mut(Organ::INPUTS + 1)[..n]);
        out.active.extend((0..n).map(|_| host.active()));
        t += n;
    }
    assert_eq!(allocs, 0, "it allocated or freed while it played");
    (out, host)
}

/// One key held for `secs`, at 48 kHz.
fn held(inputs: &[f32], pitch: f32, secs: f32) -> Vec<f32> {
    play_organ(SR, BLOCK, inputs, &[Key(pitch, 0, s(secs) + 1)], &[], s(secs)).sound
}

/// The frequency of a sine, from the times it crosses zero going up, over all of `x`.
fn measured_hz(x: &[f32], sr: f32) -> f64 {
    let ups = ups(x);
    assert!(ups.len() > 10, "too few cycles to measure");
    sr as f64 * (ups.len() - 1) as f64 / (ups[ups.len() - 1] - ups[0])
}

/// Where `x` crosses zero going up, between samples.
fn ups(x: &[f32]) -> Vec<f64> {
    (1..x.len()).filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0).map(|i| (i - 1) as f64 + x[i - 1] as f64 / (x[i - 1] - x[i]) as f64).collect()
}

/// A lone sine's pitch, cycle by cycle, each averaged over `n` cycles, in cents from its mean.
fn cents_track(x: &[f32], n: usize) -> Vec<f64> {
    let u = ups(x);
    let f: Vec<f64> = u.windows(n + 1).map(|w| n as f64 / (w[n] - w[0])).collect();
    let c: Vec<f64> = f.iter().map(|&v| 1200.0 * v.log2()).collect();
    let mean = c.iter().sum::<f64>() / c.len() as f64;
    c.iter().map(|&v| v - mean).collect()
}

/// The share of `c` whose size is in `lo..hi`.
fn share(c: &[f64], lo: f64, hi: f64) -> f64 {
    c.iter().filter(|&&v| (lo..hi).contains(&v.abs())).count() as f64 / c.len() as f64
}

/// The power at wheel `w` of `x` from `from` seconds on, in dB.
fn at_wheel(x: &[f32], from: f32, w: i32) -> f64 {
    power_at(&spectrum(&x[s(from)..], SR), wheel_hz(w))
}

// ---------------------------------------------------------------- the wheels

// PACK-37: each wheel plays at its gear ratio's frequency, within 0.05 cents, measured, across the
// keyboard and at 44.1, 48 and 96 kHz; A4 is 440 Hz, and none of the wheels a key's 8′ plays is more
// than 0.71 cents from equal temperament.
#[test]
fn each_wheel_plays_its_gear_ratio() {
    for sr in [44_100.0, SR, 96_000.0] {
        for key in [24, 31, 36, 45, 57, 64, 69, 80, 90, 96] {
            let x = play_organ(sr, BLOCK, &plain(&[(D8, 8.0)]), &[Key(key as f32, 0, usize::MAX)], &[], (1.2 * sr) as usize).sound;
            let wheel = key - 23;
            let f = measured_hz(&x[(0.2 * sr) as usize..], sr);
            let c = cents(f, wheel_hz(wheel));
            assert!(c.abs() < 0.05, "key {key} at {sr}: {f} Hz, {c} cents from wheel {wheel}'s {}", wheel_hz(wheel));
            let et = 440.0 * 2f64.powf((key as f64 - 69.0) / 12.0);
            assert!(cents(f, et).abs() < 0.72, "key {key}: {} cents from equal temperament", cents(f, et));
        }
    }
    assert!((wheel_hz(46) - 440.0).abs() < 1e-9);
}

// PACK-37, H25 to H27: a drawbar past the top wheel folds back an octave at a time (the 1′ of the top C
// lands on wheel 85, a 192-tooth wheel, H3: before, the kernel played it at 4184.6 Hz, 2 octaves over
// C6, where R1 and the B3's gears put it at 4189.1); on the B3's bottom octave (keys C2 to B2) the 16′
// plays wheels 13 to 24, the 8′'s pitch, not the pedals' wheels 1 to 12 (before, it played an octave
// under); a key below C2 plays its 8′'s wheel at 16′ too; and a key past 24 to 108 plays as the key an
// octave at a time into them.
#[test]
fn drawbars_fold_back_at_the_ends() {
    let top = held(&plain(&[(D1, 8.0)]), 96.0, 1.0);
    // 96 − 23 + 36 = 109, folded to 97, then 85.
    assert!(cents(measured_hz(&top[s(0.2)..], SR), wheel_hz(85)).abs() < 0.05, "the top C's 1′: {} Hz", measured_hz(&top[s(0.2)..], SR));
    for key in [36, 41, 47] {
        let x = held(&plain(&[(D16, 8.0)]), key as f32, 1.0);
        let f = measured_hz(&x[s(0.2)..], SR);
        assert!(cents(f, wheel_hz(key - 23)).abs() < 0.05, "key {key}'s 16′ plays {f} Hz, not wheel {}", key - 23);
    }
    let bottom = held(&plain(&[(D16, 8.0)]), 24.0, 1.5);
    assert!(cents(measured_hz(&bottom[s(0.2)..], SR), wheel_hz(1)).abs() < 0.05);
    let low = held(&plain(&[(D8, 8.0)]), 10.0, 1.0);
    assert!(cents(measured_hz(&low[s(0.2)..], SR), wheel_hz(34 - 23)).abs() < 0.05, "key 10 plays as key 34");
    let high = held(&plain(&[(D8, 8.0)]), 120.0, 1.0);
    assert!(cents(measured_hz(&high[s(0.2)..], SR), wheel_hz(108 - 23)).abs() < 0.05, "key 120 plays as key 108");
}

/// Each drawbar's level at its positions 8 down to 1, as measured on a matching transformer (H30).
const STEPS_DB: [f64; 8] = [0.0, -3.0, -6.0, -10.5, -15.2, -20.0, -26.1, -32.1];

// PACK-37, H30: each drawbar plays its own footage; its positions 8 to 1 are 0, −3, −6, −10.5, −15.2, −20,
// −26.1 and −32.1 dB (a matching transformer measured, Hamre 2017); 0 is silent. Before, every step was
// 3 dB (the common lore, which the measurement contradicts below position 6).
#[test]
fn each_drawbar_plays_its_footage_by_the_measured_steps() {
    let offsets = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
    for (b, o) in offsets.iter().enumerate() {
        let x = held(&plain(&[(1 + b, 8.0)]), 60.0, 1.0);
        let f = measured_hz(&x[s(0.2)..], SR);
        assert!(cents(f, wheel_hz(60 - 23 + o)).abs() < 0.05, "drawbar {} plays wheel {}: {f} Hz", NAMES[1 + b], 60 - 23 + o);
    }
    let full = rms(&held(&plain(&[(D8, 8.0)]), 60.0, 0.5)[s(0.1)..]);
    for n in 1..8 {
        let x = rms(&held(&plain(&[(D8, n as f32)]), 60.0, 0.5)[s(0.1)..]);
        let want = STEPS_DB[8 - n];
        assert!((db(x / full) as f64 - want).abs() < 0.05, "drawbar at {n}: {} dB, not {want}", db(x / full));
    }
    // Between two positions, the dB between theirs (a B3's drawbar bridges two busbars).
    let half = rms(&held(&plain(&[(D8, 4.5)]), 60.0, 0.5)[s(0.1)..]);
    assert!((db(half / full) as f64 + 12.85).abs() < 0.1, "drawbar at 4.5: {} dB", db(half / full));
    assert!(held(&plain(&[(D8, 0.0)]), 60.0, 0.5).iter().all(|&v| v == 0.0), "all drawbars in is silence");
}

// PACK-37, H16, H17, H32: one wheel (37, middle C) played through four keys' wires: the 8′ of C4 and the
// 5⅓′ of F3 (24 Ω each), the 4′ of C3 (37 Ω), the 2⅔′ of F2 and the 2′ of C2 (11 Ω), the 16′ of C5
// (16 Ω). A wire's level is 24 Ω over its resistance, less what a wire under 24 Ω draws from the
// wheel's own source (a fifth of 24 Ω): so −3.8, +5.2, +5.2 and +2.8 dB against the 24 Ω wire. And the
// wheel of the B3's lowest C at 16′ through key 1's 104 Ω and key 13's 53 Ω: 6.0 dB apart, as measured
// (H17), within 0.6.
#[test]
fn a_wheel_through_each_keys_wire() {
    let level = |key: f32, bar: usize| at_wheel(&held(&plain(&[(bar, 8.0)]), key, 0.6), 0.1, 37);
    let base = level(60.0, D8);
    assert!((level(53.0, D5) - base).abs() < 0.1, "the 5⅓′ of F3, 24 Ω too: {} dB", level(53.0, D5) - base);
    for (key, bar, ohms) in [(48.0, D4, 37.0), (41.0, D3, 11.0), (36.0, D2, 11.0), (72.0, D16, 16.0)] {
        let g = |r: f64| (24.0 / r) * 1.2 / (1.0 + 0.2 * (24.0 / r).max(1.0));
        let want = 20.0 * (g(ohms) / g(24.0)).log10();
        let got = level(key, bar) - base;
        assert!((got - want).abs() < 0.3, "key {key}'s {} through {ohms} Ω: {got:.2} dB, not {want:.2}", NAMES[bar]);
    }
    let low = |key: f32| at_wheel(&held(&plain(&[(D16, 8.0)]), key, 1.2), 0.2, 13);
    let apart = low(48.0) - low(36.0);
    assert!((apart - 6.0).abs() < 0.6, "the 16′ of key 1 and key 13 on wheel 13: {apart:.2} dB apart, measured 6.0");
}

// PACK-37, H19: one sine through the organ against the 5⅓′ on wheel 46 (A4, 440 Hz), each path within
// the range Hammond's chart and two measured 1965 C3s give (Kon's and Phil's) and 1.5 dB either side:
// the bass up (the 16′ on C3, 131 Hz: +2.4 to +8.4), the treble down (the 1′ on wheel 91, 5.9 kHz:
// −10.4 to −13.3), the folded 16′ of the bottom C far down. Each path is the median of its wheel and the
// two its neighbouring keys play through the same wires, so one wheel's own scatter (H12) doesn't
// decide it. Before, every one of them was within 1 dB of 0 (no wires, no generator curve, no preamp).
#[test]
fn one_sine_through_the_organ_is_a_b3s() {
    let one = |key: f32, bar: usize, w: i32| at_wheel(&held(&plain(&[(bar, 8.0)]), key, 0.6), 0.1, w);
    // The 16′ of the bottom keys and the 1′ of the top ones go down from theirs; the rest up.
    let level = |key: f32, bar: usize, w: i32| {
        let d = if key >= 72.0 { -1 } else { 1 };
        median(&(0..3).map(|i| one(key + (d * i) as f32, bar, w + d * i)).collect::<Vec<_>>())
    };
    let base = level(62.0, D5, 46);
    for (key, bar, w, lo, hi) in [
        (36.0, D16, 13, -9.4, -1.3),
        (48.0, D16, 13, -3.2, 1.5),
        (60.0, D16, 25, 2.4, 8.4),
        (69.0, D16, 34, 1.5, 4.4),
        (36.0, D1, 49, -1.7, 0.2),
        (48.0, D1, 61, -3.5, -2.5),
        (60.0, D1, 73, -6.0, -5.1),
        (72.0, D1, 85, -10.0, -9.1),
        (78.0, D1, 91, -13.3, -10.4),
    ] {
        let got = level(key, bar, w) - base;
        assert!(got > lo - 1.5 && got < hi + 1.5, "key {key}'s {} on wheel {w}: {got:.1} dB, measured {lo} to {hi}", NAMES[bar]);
    }
}

// PACK-37, H12: every wheel has a level of its own, fixed: against the median of its six nearest, wheels
// 13 to 48 scatter 0.2 to 0.8 dB RMS (the B3s' median 0.4) and the filtered wheels 49 to 91 0.8 to 2.5
// (each played through a stretch of wires all one size).
#[test]
fn each_wheel_has_a_level_of_its_own() {
    // (wheel, key, drawbar): wires all one size along each stretch.
    let stretches: [Vec<(i32, f32, usize)>; 4] = [
        (13..25).map(|w| (w, (w + 23) as f32, D8)).collect(),
        (25..37).map(|w| (w, (w + 35) as f32, D16)).collect(),
        (37..49).map(|w| (w, (w + 16) as f32, D5)).collect(),
        (49..92).map(|w| (w, (w - 13) as f32, D1)).collect(),
    ];
    // Each wheel against the median of its six nearest in its stretch.
    let off: Vec<Vec<f64>> = stretches
        .iter()
        .map(|paths| {
            let l: Vec<f64> = paths.iter().map(|&(w, key, bar)| at_wheel(&held(&plain(&[(bar, 8.0)]), key, 0.4), 0.1, w)).collect();
            (0..l.len())
                .map(|i| {
                    let (a, b) = (i.saturating_sub(3).min(l.len() - 7), (i.saturating_sub(3).min(l.len() - 7) + 7));
                    let near: Vec<f64> = (a..b).filter(|&j| j != i).map(|j| l[j]).collect();
                    l[i] - median(&near)
                })
                .collect()
        })
        .collect();
    let rms_of = |d: Vec<f64>| (d.iter().map(|v| v * v).sum::<f64>() / d.len() as f64).sqrt();
    let low = rms_of(off[..3].concat());
    let high = rms_of(off[3].clone());
    assert!((0.2..0.8).contains(&low), "wheels 13 to 48 scatter {low:.2} dB RMS");
    assert!((0.8..2.5).contains(&high), "wheels 49 to 91 scatter {high:.2} dB RMS");
}

// PACK-37, H8: a wheel wobbles a little on its shaft, so its level rises and falls once a turn: at `leak`
// 0.3 its sidebands at the shaft's turning rate (20 × its note's gear ratio: 16.3 to 30.9 Hz) are 32 to
// 45 dB under it, as on the M100s (R1's G6: 32 and 36; the drones' strongest wheels 36 to 43); at 0, a
// perfect generator, none.
#[test]
fn each_wheel_wobbles_on_its_shaft() {
    let ideal = held(&plain(&[(D8, 8.0)]), 60.0, 2.2);
    let spec = spectrum(&ideal[s(0.2)..], SR);
    assert!(power_at(&spec, wheel_hz(37) + 16.35) - power_at(&spec, wheel_hz(37)) < -110.0, "a perfect generator wobbles");
    for (key, w) in [(60.0, 37), (69.0, 46), (55.0, 32)] {
        let x = held(&plain(&[(D8, 8.0), (LEAK, 0.3)]), key, 2.2);
        let spec = spectrum(&x[s(0.2)..], SR);
        let f = wheel_hz(w);
        let shaft = 20.0 * RATIO[((w - 1) % 12) as usize];
        let (lo, hi) = (power_at(&spec, f - shaft) - power_at(&spec, f), power_at(&spec, f + shaft) - power_at(&spec, f));
        for side in [lo, hi] {
            assert!((-45.0..-32.0).contains(&side), "wheel {w}: its sidebands at ±{shaft:.2} Hz are {lo:.1} and {hi:.1} dB");
        }
    }
}

// PACK-37, H30, H32: two keys that reach one wheel play it once, louder, in phase, but not twice as
// loud: the second load costs the wheel what it draws (a source a fifth of a 24 Ω wire): the 5⅓′ of F3
// and the 8′ of C4 (24 Ω each) on wheel 37 are 4.7 dB over the 8′ alone, not 6.0 (1.3 dB robbed).
#[test]
fn two_keys_on_one_wheel_add_in_phase_and_rob_each_other() {
    let p = plain(&[(D5, 8.0), (D8, 8.0)]);
    let one = play_organ(SR, BLOCK, &p, &[Key(60.0, 0, usize::MAX)], &[], s(0.6)).sound;
    let both = play_organ(SR, BLOCK, &p, &[Key(53.0, 0, usize::MAX), Key(60.0, 0, usize::MAX)], &[], s(0.6)).sound;
    let up = at_wheel(&both, 0.1, 37) - at_wheel(&one, 0.1, 37);
    let want = 20.0 * (2.0 * 1.2 / 1.4f64).log10();
    assert!((up - want).abs() < 0.15, "{up:.2} dB louder, not {want:.2}");
}

// ---------------------------------------------------------------- leakage

// PACK-37, H4, H20 to H24: a held wheel leaks the wheels that share its compartment (for C4, wheel 37:
// C3 and C7, wheels 25 and 73), and every wheel from C6 up leaks into everything while a key is held;
// a wheel under C6 of another compartment only faintly, the fainter the lower (under −65 dB). None with
// `leak` 0 (and none with no key held: the release test).
#[test]
fn a_held_wheel_leaks_where_a_b3_does() {
    let spec = |leak: f32| spectrum(&held(&plain(&[(D8, 8.0), (LEAK, leak)]), 60.0, 2.2)[s(0.1)..], SR);
    let full = spec(0.3);
    let own = power_at(&full, wheel_hz(37));
    for mate in [25, 73] {
        let l = power_at(&full, wheel_hz(mate)) - own;
        assert!((-80.0..-30.0).contains(&l), "its compartment's wheel {mate}: {l:.1} dB");
    }
    let high: Vec<f64> = (62..92).filter(|&w| w != 73).map(|w| power_at(&full, wheel_hz(w)) - own).collect();
    assert!(high.iter().all(|&l| (-90.0..-35.0).contains(&l)), "the wheels from C6 up: {high:?}");
    // Away from its shaft's sidebands (±16.35 Hz, by C#4 and B3) and its octave (wheel 49's pitch).
    let others: Vec<f64> = [30, 33, 44, 50].iter().map(|&w| power_at(&full, wheel_hz(w)) - own).collect();
    assert!(others.iter().all(|&l| l < -65.0), "wheels under C6 in no compartment of 37's leak {others:?}");
    assert!(others[0] < others[3] - 5.0, "F3 leaks no less than C#5: {others:?}");
    let none = spec(0.0);
    assert!(power_at(&none, wheel_hz(73)) - power_at(&none, wheel_hz(37)) < -110.0, "no leak without it");
}

// ---------------------------------------------------------------- the scanner (H50 to H58)

/// A lone sine (key `key`'s 8′, no leak) through the scanner's `mode`, from 0.2 s.
fn scanned(key: f32, mode: f32, secs: f32) -> Vec<f32> {
    held(&plain(&[(D8, 8.0), (VIBRATO, mode)]), key, secs + 0.2)[s(0.2)..].to_vec()
}

// PACK-37, H51, H55: V1 steps through the line's first nine taps, one section a step, 16 steps a turn
// at 6.87 turns a second: a middle C's pitch is nearly square, about 9 cents either side (its mean
// size within 2.5 of 9), three quarters of the time more than 0.6 of its peak away from the middle,
// rising and falling 6.87 times a second. (The line's sections are uneven, ended in 15 kΩ where its
// impedance is 11 kΩ, so its steps are too: 8 to 10 cents.)
#[test]
fn v1_is_nearly_square() {
    let c = cents_track(&scanned(60.0, V1, 3.0), 1);
    let (size, peak) =
        (c.iter().map(|v| v.abs()).sum::<f64>() / c.len() as f64, percentile(&c.iter().map(|v| v.abs()).collect::<Vec<_>>(), 97.0));
    let square = share(&c, 0.6 * peak, f64::MAX);
    assert!((size - 9.0).abs() < 2.5, "V1 swings {size:.1} cents either side on average");
    assert!(square > 0.75, "V1 is far from its middle only {:.0}% of the time: not square", 100.0 * square);
    let up: Vec<f32> = c.iter().map(|&v| v as f32).collect();
    // One pitch a cycle: the track runs 261.5 times a second.
    let rate = peak_hz(&up, 261.54, 3.0, 12.0);
    assert!((rate - 6.87).abs() < 0.1, "the scanner turns {rate:.2} times a second");
}

// PACK-37, H53, H55: V3 steps through taps 1, 2, 4, 7, 10, 13, 16, 18, 19: 1, 2, 3, 3, 3, 3, 2, 1
// sections a step, so a middle C's pitch peaks about 27 cents either side, and a quarter of each sweep
// (its one-section steps) it is under half that. A smooth sweep, as before, is never under half its
// peak but in its turns.
#[test]
fn v3_steps_through_its_taps() {
    let c = cents_track(&scanned(60.0, V3, 3.0), 1);
    let peak = percentile(&c.iter().map(|v| v.abs()).collect::<Vec<_>>(), 97.0);
    assert!((peak - 27.0).abs() < 5.0, "V3 peaks at {peak:.1} cents");
    let low = share(&c, 0.0, 0.45 * peak);
    assert!((0.15..0.4).contains(&low), "V3's pitch is under half its peak {:.0}% of the time", 100.0 * low);
}

// PACK-37, H54, H56: halfway through each crossfade the scanner sums two taps a step apart, a comb: on
// V3 its 3-section steps notch about 3.5 kHz 110 times a second, so a 3.5 kHz sine's level falls and
// rises by 15 dB or more, where a 523 Hz one's moves under 5 dB (the taps' dividers, about 3).
#[test]
fn v3s_comb_notches_about_3_5_khz() {
    let swing = |key: f32, w: i32| {
        let x = held(&plain(&[(D8, 8.0), (VIBRATO, V3)]), key, 1.2);
        let y = butter4(&butter4(&x[s(0.2)..], SR, wheel_hz(w) * 0.8, true), SR, wheel_hz(w) * 1.25, false);
        // Its level every two of its cycles.
        let l: Vec<f64> =
            rms_every(&y, (2.0 * SR as f64 / wheel_hz(w)).round() as usize).iter().map(|&e| 20.0 * e.max(1e-12).log10()).collect();
        percentile(&l, 99.0) - percentile(&l, 1.0)
    };
    // 3.5 kHz: wheel 81, A7 (3520 Hz), the 8′ of key 104; 523 Hz: wheel 49, the 8′ of key 72.
    let (high, low) = (swing(104.0, 81), swing(72.0, 49));
    assert!(high > 15.0, "a 3.5 kHz sine through V3 swings only {high:.1} dB");
    assert!(low < 5.0, "a 523 Hz sine through V3 swings {low:.1} dB");
}

// PACK-37, H57: the chorus is the line's input resistor's voltage (dry) plus the scanned tap (wet), dry
// about twice the wet, keeping its highs: a low sine's pitch swings a quarter to a half of V3's, and a
// 1 kHz sine's level beats, 6 dB or more (the sum "between about −10 and 0 dB"), 2 dB more than V3's,
// which moves only by its taps' dividers and the line's ripples.
#[test]
fn chorus_is_dry_and_wet() {
    let pitch = |mode: f32| {
        let c = cents_track(&scanned(48.0, mode, 3.0), 2);
        percentile(&c, 97.0) - percentile(&c, 3.0)
    };
    let ratio = pitch(C3) / pitch(V3);
    assert!((0.25..0.55).contains(&ratio), "C3's pitch swings {ratio:.2} of V3's");
    let beat = |mode: f32| {
        let y = scanned(84.0, mode, 2.0);
        let l: Vec<f64> = rms_every(&y, s(0.002)).iter().map(|&e| 20.0 * e.max(1e-12).log10()).collect();
        percentile(&l, 99.0) - percentile(&l, 1.0)
    };
    let (c3, v3) = (beat(C3), beat(V3));
    assert!(c3 > 6.0 && c3 > v3 + 2.0, "a 1 kHz sine's level swings {c3:.1} dB in C3, {v3:.1} in V3");
}

// ---------------------------------------------------------------- percussion (H39 to H49)

/// The percussion alone (every drawbar in) on `keys`, `harmonic` 0 second, 1 third.
fn percussion(harmonic: f32, decay: f32, keys: &[Key], frames: usize) -> Vec<f32> {
    let p = plain(&[(PERCUSSION, 1.0), (HARMONIC, harmonic), (DECAY, decay)]);
    play_organ(SR, BLOCK, &p, keys, &[], frames).sound
}

// PACK-37: the percussion plays only its harmonic, the 4′ wheel or the 2⅔′, and falls to −60 dB in
// 1 s (fast) or 4 s (slow).
#[test]
fn percussion_plays_only_its_harmonic() {
    let (second, third) = (wheel_hz(60 - 23 + 12), wheel_hz(60 - 23 + 19));
    for (h, on, off) in [(0.0, second, third), (1.0, third, second)] {
        let x = percussion(h, 0.0, &[Key(60.0, 0, usize::MAX)], s(0.3));
        let spec = spectrum(&x[s(0.01)..], SR);
        let gap = power_at(&spec, on) - power_at(&spec, off);
        assert!(gap > 60.0, "harmonic {h}: only {gap} dB over the other");
        assert!(power_at(&spec, on) - power_at(&spec, wheel_hz(60 - 23)) > 60.0, "nothing at the note itself");
    }
    for (decay, secs) in [(0.0, 1.0), (1.0, 4.0)] {
        let x = percussion(1.0, decay, &[Key(60.0, 0, usize::MAX)], s(1.2 * secs));
        let (start, end) = (rms(&x[s(0.02)..s(0.04)]), rms(&x[s(secs - 0.01)..s(secs + 0.01)]));
        let fell = db(end / start);
        assert!((-63.0..-57.0).contains(&fell), "decay {decay}: {fell} dB in {secs} s");
    }
}

// PACK-37, H44: fast decay starts 3.5 dB louder than slow (R59 out: "about 50%"), so both sound about as
// loud: 10 to 20 ms on, fast has fallen 0.7 dB more (60 dB a second against 15), so 2.8 dB over.
#[test]
fn fast_percussion_starts_louder() {
    let start = |decay: f32| rms(&percussion(1.0, decay, &[Key(60.0, 0, usize::MAX)], s(0.05))[s(0.01)..s(0.02)]);
    let up = db(start(0.0) / start(1.0)) as f64;
    let want = 20.0 * 1.5f64.log10() - (60.0 - 15.0) * 0.015;
    assert!((up - want).abs() < 0.2, "fast starts {up:.2} dB over slow, not {want:.2}");
}

// PACK-37, H41, H43: single-trigger: a key that goes down while another is held joins the percussion
// where it is; with every key up the circuit re-arms as its capacitor recharges (34 ms), so the next
// key starts it at full again, unless it comes within a few tens of milliseconds.
#[test]
fn percussion_is_single_trigger() {
    let f = wheel_hz(67 - 23 + 19);
    let at = |x: &[f32], from: f32| power_at(&spectrum(&x[s(from)..s(from + 0.05)], SR), f);
    // G4 at 0.5 s while C4 is held: its percussion starts 30 dB down (fast falls 60 dB in 1 s).
    let legato = percussion(1.0, 0.0, &[Key(60.0, 0, usize::MAX), Key(67.0, s(0.5), usize::MAX)], s(0.6));
    // G4 at 0.5 s, C4 let go at 0.3 s: a fresh start.
    let fresh = percussion(1.0, 0.0, &[Key(60.0, 0, s(0.3)), Key(67.0, s(0.5), usize::MAX)], s(0.6));
    let gap = at(&fresh, 0.5) - at(&legato, 0.5);
    assert!((25.0..35.0).contains(&gap), "a legato key's percussion {gap} dB under a fresh one");
    // Keys down together (a chord) all get it.
    let chord = percussion(1.0, 0.0, &[Key(60.0, 0, usize::MAX), Key(67.0, 0, usize::MAX)], s(0.1));
    let alone = percussion(1.0, 0.0, &[Key(67.0, 0, usize::MAX)], s(0.1));
    assert!((at(&chord, 0.0) - at(&alone, 0.0)).abs() < 0.5);
    // C4 held 0.45 s, let go; G4 10 ms later: the capacitor has recharged from where it was (−27 dB)
    // only a quarter of the way.
    let quick = percussion(1.0, 0.0, &[Key(60.0, 0, s(0.45)), Key(67.0, s(0.46), usize::MAX)], s(0.6));
    let short = at(&fresh, 0.5) - at(&quick, 0.46);
    assert!((5.0..14.0).contains(&short), "10 ms after every key is up, the percussion starts {short:.1} dB down");
}

// PACK-37, H40, H46: while the percussion is on, the 1′ is silent; its level is the knob's (0.5, a B3's
// soft, is 6 dB under 1, its normal); at normal the drawbars play 3 dB down, at soft not at all. Before,
// they played 3 dB times the knob down (1.5 dB at soft), which the circuit contradicts: soft shorts the
// resistor that drops them.
#[test]
fn percussion_takes_the_1_foot_and_sets_the_levels() {
    let one_foot = |perc: f32| {
        let spec = spectrum(&held(&plain(&[(D1, 8.0), (PERCUSSION, perc), (HARMONIC, 1.0)]), 48.0, 0.5)[s(0.01)..], SR);
        power_at(&spec, wheel_hz(48 - 23 + 36)) - power_at(&spec, wheel_hz(48 - 23 + 19))
    };
    assert!(one_foot(0.0) > 100.0, "the 1' is silent with the percussion off");
    assert!(one_foot(0.3) < -100.0, "the 1' plays while the percussion is on: {} dB", one_foot(0.3));
    let level = |perc: f32| rms(&percussion_at(perc)[s(0.01)..s(0.03)]);
    assert!((db(level(0.5) / level(1.0)) + 6.02).abs() < 0.1, "half is {} dB", db(level(0.5) / level(1.0)));
    let bars = |perc: f32| {
        let x = held(&plain(&[(D8, 8.0), (PERCUSSION, perc), (HARMONIC, 1.0)]), 60.0, 0.5);
        power_at(&spectrum(&x[s(0.1)..], SR), wheel_hz(60 - 23))
    };
    for (perc, drop) in [(0.5, 0.0), (1.0, 3.0)] {
        assert!((bars(0.0) - bars(perc) - drop).abs() < 0.1, "percussion {perc} takes {} dB", bars(0.0) - bars(perc));
    }
}

fn percussion_at(level: f32) -> Vec<f32> {
    let p = plain(&[(PERCUSSION, level), (HARMONIC, 1.0)]);
    play_organ(SR, BLOCK, &p, &[Key(60.0, 0, usize::MAX)], &[], s(0.1)).sound
}

// PACK-37, H39: the percussion joins after the scanner: with V3 on, its partial's pitch holds still
// (under 1 cent), where a drawbar's swings.
#[test]
fn percussion_skips_the_scanner() {
    let x = play_organ(
        SR,
        BLOCK,
        &plain(&[(PERCUSSION, 1.0), (HARMONIC, 1.0), (DECAY, 1.0), (VIBRATO, V3)]),
        &[Key(65.0, 0, usize::MAX)],
        &[],
        s(1.5),
    )
    .sound;
    let c = cents_track(&x[s(0.1)..], 4);
    let swing = percentile(&c, 97.0) - percentile(&c, 3.0);
    assert!(swing < 1.0, "the percussion's pitch swings {swing:.2} cents through V3");
}

// ---------------------------------------------------------------- the swell pedal (H62)

// PACK-37, H62: `swell`, the expression pedal, open (1) by default: closed (0) it cuts the mids about
// 30 dB, the low bass about 6 and the high treble about 10 (an ear-compensated mesh), and it acts on
// the percussion too.
#[test]
fn the_swell_pedal_cuts_the_mids_most() {
    let level = |swell: f32, key: f32, bar: usize, w: i32| at_wheel(&held(&plain(&[(bar, 8.0), (SWELL, swell)]), key, 0.6), 0.2, w);
    let cut = |key: f32, bar: usize, w: i32| level(0.0, key, bar, w) - level(1.0, key, bar, w);
    let (bass, mid, treble) = (cut(36.0, D8, 13), cut(72.0, D4, 61), cut(78.0, D1, 91));
    assert!((-10.0..-4.0).contains(&bass), "closed, 65 Hz falls {bass:.1} dB");
    assert!((-33.0..-27.0).contains(&mid), "closed, 1 kHz falls {mid:.1} dB");
    assert!((-15.0..-8.0).contains(&treble), "closed, 5.9 kHz falls {treble:.1} dB");
    let perc = |swell: f32| {
        let p = plain(&[(PERCUSSION, 1.0), (HARMONIC, 1.0), (SWELL, swell)]);
        rms(&play_organ(SR, BLOCK, &p, &[Key(60.0, 0, usize::MAX)], &[], s(0.1)).sound[s(0.05)..s(0.07)])
    };
    assert!(db(perc(0.0) / perc(1.0)) < -20.0, "the pedal closed leaves the percussion {} dB", db(perc(0.0) / perc(1.0)));
}

// ---------------------------------------------------------------- the click (H34 to H38)

/// The time `x` reaches half its level at `f` (a narrow band about it), in ms from `from`.
fn rise_ms(x: &[f32], f: f64, from: usize) -> f64 {
    let y = butter4(&butter4(x, SR, f * 0.85, true), SR, f / 0.85, false);
    let env = rms_every(&y, 24);
    let end = env[(from + s(0.08)) / 24];
    let i = (from / 24..env.len()).find(|&i| env[i] > 0.5 * end).expect("it rises");
    (i * 24 - from) as f64 / 48.0
}

// PACK-37, H34, H35: a key's nine contacts close in a fixed order over 1.5 mm of its travel: on the upper
// manual the 1′ first, the 16′ last, so the same wheel (49, C5) comes in later as the 16′ of C6 than as
// the 1′ of C2; how much later is 1.5 mm over the key's speed, which its velocity sets: about 8 ms
// pressed softly (velocity 0.1), 1 ms struck (1.0).
#[test]
fn the_contacts_close_in_order_over_the_keys_travel() {
    let late = |vel: f32| {
        let first = play_presses(&plain(&[(D1, 8.0), (CLICK, 0.5)]), &[Press(36.0, s(0.1), s(0.5), vel)], s(0.4));
        let last = play_presses(&plain(&[(D16, 8.0), (CLICK, 0.5)]), &[Press(84.0, s(0.1), s(0.5), vel)], s(0.4));
        rise_ms(&last, wheel_hz(49), s(0.1)) - rise_ms(&first, wheel_hz(49), s(0.1))
    };
    let (soft, hard) = (late(0.1), late(1.0));
    assert!((5.5..9.0).contains(&soft), "pressed softly the 16′ closes {soft:.2} ms after the 1′");
    assert!((0.5..1.6).contains(&hard), "struck the 16′ closes {hard:.2} ms after the 1′");
}

// PACK-37, H34, H71: velocity sets the key's speed, so its click: never its level. 50 ms on, a key
// pressed softly and one struck sound the same (within −100 dB); in their first 10 ms they differ: at
// 88 8000 000 the soft key's 8′ (its seventh contact) comes in about 5 ms after the struck key's.
#[test]
fn velocity_changes_the_click_never_the_level() {
    let p = organ_patch(&[(VIBRATO, 0.0), (PERCUSSION, 0.0)]);
    let play = |v: f32| play_presses(&p, &[Press(60.0, 0, usize::MAX, v)], s(0.3));
    let (soft, hard) = (play(0.1), play(1.0));
    let after: f32 = soft[s(0.05)..].iter().zip(&hard[s(0.05)..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(db(after / peak(&hard)) < -100.0, "50 ms on they differ by {} dB", db(after / peak(&hard)));
    assert!(soft[..s(0.01)] != hard[..s(0.01)], "the click doesn't change with velocity");
    let later = rise_ms(&soft, wheel_hz(37), 0) - rise_ms(&hard, wheel_hz(37), 0);
    assert!((3.0..8.0).contains(&later), "pressed softly, its 8′ comes in {later:.2} ms after struck");
}

// PACK-37: the key click is short: at `click` 1 its highs (above about 6 kHz) come within 35 dB of
// the note's whole power in its first 4 ms, and are gone, 90 dB under it, by 10 ms; at 0 there is
// none, the note fading in with nothing high in it 60 dB under it. Never a low thump: what it adds
// is high.
#[test]
fn the_key_click_is_short() {
    let x = |click: f32| held(&plain(&[(D8, 8.0), (CLICK, click)]), 60.0, 0.3);
    let (on, off) = (x(1.0), x(0.0));
    let note = 20.0 * (rms(&on[s(0.1)..s(0.2)]) as f64).log10();
    let click = highs_db(&on, 0, s(0.004)) - note;
    assert!(click > -35.0, "click 1: its highs {click} dB under the note");
    assert!(highs_db(&on, s(0.01), s(0.02)) - note < -90.0, "the click is still there at 10 ms");
    let none = highs_db(&off, 0, s(0.004)) - note;
    assert!(none < -60.0, "click 0: its highs only {none} dB under the note");
    // What the click adds below 120 Hz is far under what it adds above 1 kHz: no thump. On C6, so
    // what the faster start adds about the note itself (its 1 kHz, give or take 250 Hz) is not low.
    let x = |click: f32| held(&plain(&[(D8, 8.0), (CLICK, click)]), 84.0, 0.3);
    let (on, off) = (x(1.0), x(0.0));
    // The difference, in the middle of a window long enough to tell 120 Hz from 0.
    let diff: Vec<f32> = std::iter::repeat_n(0.0, 4096).chain(on.iter().zip(&off).map(|(a, b)| a - b).take(4096)).collect();
    let spec = spectrum(&diff, SR);
    let (low, high) = (power_between(&spec, 20.0, 120.0), power_between(&spec, 1000.0, 10_000.0));
    assert!(low < high - 10.0, "the click thumps: {low} dB low, {high} dB high");
}

// PACK-37: let go, a key fades over 10 ms with no click, and the organ ends in exact silence; while
// a key is held or its sound rings it is active, then not.
#[test]
fn a_release_ends_in_exact_silence_with_no_click() {
    for vibrato in [0.0, 6.0] {
        let p = plain(&[(D16, 8.0), (D8, 8.0), (4 + 1, 8.0), (CLICK, 1.0), (VIBRATO, vibrato), (LEAK, 0.3)]);
        let o = play_organ(SR, BLOCK, &p, &[Key(60.0, 0, s(0.5))], &[], s(1.0));
        let x = &o.sound;
        assert!(peak(&x[..s(0.5)]) > 0.05);
        let end = last_sound(x).expect("it sounded");
        assert!(end < s(0.5) + s(0.025), "vibrato {vibrato}: the release ends at {} ms", (end as f32 - s(0.5) as f32) / 48.0);
        assert!(highs_db(x, s(0.5), s(0.51)) < highs_db(x, s(0.48), s(0.5)) + 3.0, "the release clicks");
        assert!(o.active[s(0.45)] && !o.active[s(0.9)]);
    }
    assert!(play_organ(SR, BLOCK, &organ_patch(&[]), &[], &[], s(0.3)).sound.iter().all(|&v| v == 0.0), "no key, no sound");
}

// ---------------------------------------------------------------- against the recordings
// R1: a Hammond M-100's "flute" C (C5, MIDI 72), recorded dry from its line out (freesound 244711 by
// Olichite, CC0): a tonewheel organ's wheels and contacts with no speaker or room. Its registration,
// from its partials through the B3's tone balance: the 2⅔′ and 1⅗′ full, the 8′ at 5½. R2: twelve notes
// of a real organ through a Leslie turning slow (freesound pack 18844 by hammondman, CC0), the 8′, 4′
// and 2⅔′ about even. Measured by the organ tracks' analysis as these tests measure (`click_of`,
// `power_at`).

/// R1's registration: the 8′ at 5½, the 2⅔′ and the 1⅗′ at 8, the rest in, as the organ opens.
fn r1(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut c = vec![(D16, 0.0), (D5, 0.0), (D8, 5.5), (D4, 0.0), (D3, 8.0), (D2, 0.0), (D1_6, 8.0), (8, 0.0), (D1, 0.0)];
    c.extend_from_slice(&[(PERCUSSION, 0.0), (VIBRATO, 0.0), (DRIVE, 0.0)]);
    c.extend_from_slice(changes);
    organ_patch(&c)
}

/// R1's key speed: its three sounding contacts, the 1⅗′ to the 8′ (4 of a key's 8.5 steps), closed over
/// 4 ms, so its 1.5 mm in 8.5 ms (H35): 0.18 m/s, the slowest press, velocity 0.
const R1_VELOCITY: f32 = 0.0;

// PACK-37: the key click is as loud and as short as R1's: its level above 6 kHz peaks 7.4 dB under the
// steady note's and stays within 20 dB of that for 4.0 ms. Over five presses at R1's key speed (the
// wheels' phases differ each time), the median within 4 dB and between 2 and 7 ms. The click goes
// through the preamp's de-emphasis, as R1's (recorded from its line out) did.
#[test]
fn the_key_click_is_as_loud_and_short_as_a_real_ones() {
    let keys: Vec<Press> = (0..5).map(|i| Press(72.0, s(0.2 + 0.9 * i as f32), s(0.2 + 0.9 * i as f32 + 0.6), R1_VELOCITY)).collect();
    let x = play_presses(&r1(&[]), &keys, s(4.8));
    let (peaks, lengths): (Vec<f64>, Vec<f64>) = keys.iter().map(|k| click_of(&x, SR, k.1)).unzip();
    let (peak, length) = (median(&peaks), median(&lengths));
    assert!((peak + 7.4).abs() < 4.0, "the click peaks {peak:.1} dB against the note, R1's -7.4 ({peaks:?})");
    assert!((2.0..=7.0).contains(&length), "the click lasts {length:.1} ms, R1's 4.0 ({lengths:?})");
}

// PACK-37, H4, H20 to H24: the organ leaks as R1 does, at `leak`'s opening (0.3). R1's G5 (wheel 56,
// in the compartment of its 2⅔′'s G6) sounds 51.5 dB under the G6, here within 4 dB; the wheels from C6
// up that no drawbar plays and no compartment shares (leaking into everything) a median 59.3 dB under
// it, here within 4; and the lower wheels that are neither played nor a compartment mate a median 76.7
// dB under it, here within 6, none over R1's strongest (64 dB under) by more than a leak's own scatter
// (4 dB). Before, a pushed-in drawbar and a
// wheel's semitone neighbours leaked, which no source supports (H23: the leaks R1 shows are its
// compartments' and its wires').
#[test]
fn it_leaks_as_a_real_one() {
    let x = held(&r1(&[]), 72.0, 2.2);
    let spec = spectrum(&x[s(0.2)..], SR);
    let at = |w: i32| power_at(&spec, wheel_hz(w));
    let g6 = at(68);
    let mate = at(56) - g6;
    assert!((mate + 51.5).abs() < 4.0, "the G5 leaks {mate:.1} dB under the G6, R1's -51.5");
    // R1's high wheels that are neither played, a compartment mate nor a harmonic of a played wheel.
    let high: Vec<f64> = [63, 65, 67, 70, 72, 75, 79, 82, 84, 91].iter().map(|&w| at(w) - g6).collect();
    let m = median(&high);
    assert!((m + 59.3).abs() < 4.0, "the high wheels leak a median {m:.1} dB under the G6, R1's -59.3 ({high:?})");
    let low: Vec<f64> = [14, 24, 25, 27, 31, 32, 34, 37, 39, 43, 44, 53, 55, 60].iter().map(|&w| at(w) - g6).collect();
    let m = median(&low);
    assert!(
        (m + 76.7).abs() < 6.0 && low.iter().all(|&l| l < -60.0),
        "the low wheels leak a median {m:.1} dB under the G6, R1's -76.7 ({low:?})"
    );
}

// PACK-37: a wheel has a little of its octave, as R1's: its E7 (the 1⅗′) has 43.9 dB under it at E8
// (twice its frequency, which is no wheel's: the B3's wheel 89 turns at 5280 Hz), at R1's line out;
// within 3 dB.
#[test]
fn a_wheel_has_a_little_of_its_octave() {
    let x = held(&r1(&[(D8, 0.0), (D3, 0.0), (D1_6, 8.0), (LEAK, 0.0)]), 72.0, 1.0);
    let spec = spectrum(&x[s(0.2)..], SR);
    let e7 = wheel_hz(72 - 23 + 28);
    let octave = power_at(&spec, 2.0 * e7) - power_at(&spec, e7);
    assert!((octave + 43.9).abs() < 3.0, "its octave is {octave:.1} dB under it, R1's -43.9");
}

// PACK-37: through the rotary turning slow, the click is as R2's: its level above 6 kHz peaks a median
// 35.9 dB under the steady note over R2's twelve notes (from -25.8 to -46.0), here within 6 dB over
// the same notes. The real horn passes little above 6 kHz, so the click it plays is far quieter than
// R1's dry one.
#[test]
fn through_the_rotary_the_click_is_as_a_real_ones() {
    let notes = [43.0, 50.0, 52.0, 53.0, 55.0, 62.0, 64.0, 65.0, 67.0, 74.0, 76.0, 77.0];
    let keys: Vec<Key> = notes.iter().enumerate().map(|(i, &p)| Key(p, s(0.2 + 0.8 * i as f32), s(0.2 + 0.8 * i as f32 + 0.6))).collect();
    // R2's drawbars as fitted on this organ (00 6860 000; the drive tests' R2_BARS).
    let p = organ_patch(&[(D16, 0.0), (D5, 0.0), (D8, 6.0), (D4, 8.0), (D3, 6.0), (PERCUSSION, 0.0), (VIBRATO, 0.0)]);
    let dry = play_organ(SR, BLOCK, &p, &keys, &[], s(10.0)).sound;
    let rot = super::patch(
        "rotary",
        &["in", "speed", "wheel", "balance", "ramp", "drive", "spread", "distance", "room", "brake", "playing"],
        &[],
    );
    let x = play_at::<crate::Rotary>(SR, 1, dry.len(), BLOCK, &|port, _, t| if port == 0 { dry[t] } else { rot[port] });
    let wet: Vec<f32> = x.main().iter().map(|f| 0.5 * (f[0] + f[1])).collect();
    let peaks: Vec<f64> = keys.iter().map(|k| click_of(&wet, SR, k.1).0).collect();
    let peak = median(&peaks);
    assert!((peak + 35.9).abs() < 6.0, "through the rotary the click peaks {peak:.1} dB against the note, R2's -35.9 ({peaks:?})");
}

// ---------------------------------------------------------------- the wheel, the clock

// PACK-37: the lane's mod wheel comes out as `wheel`, 0 to 1, from its frame on.
#[test]
fn the_mod_wheel_comes_out() {
    let o = play_organ(SR, BLOCK, &organ_patch(&[]), &[], &[(1000, [0xB0, 1, 127]), (2000, [0xB3, 1, 0]), (3000, [0xB0, 7, 99])], s(0.1));
    assert!(o.wheel[..1000].iter().all(|&w| w == 0.0));
    assert!(o.wheel[1000..2000].iter().all(|&w| w == 1.0));
    assert!(o.wheel[2000..].iter().all(|&w| w == 0.0), "another controller moves nothing");
}

// PACK-37, RENDER-33: its clock waits while the song is stopped and it is silent: a key played after
// a second of that sounds as one played at once, bit for bit; while the song plays, the wheels turn.
// (Each key is let go 0.3 s after it went down, to the sample: the percussion re-arms from the sample
// every key is up.)
#[test]
fn its_clock_waits_while_stopped_and_silent() {
    let p = |playing: f32| organ_patch(&[(PLAYING, playing)]);
    let late =
        |playing: f32| play_organ(SR, BLOCK, &p(playing), &[Key(60.0, s(1.0), s(1.0) + s(0.3))], &[], s(1.5)).sound[s(1.0)..].to_vec();
    let now = play_organ(SR, BLOCK, &p(0.0), &[Key(60.0, 0, s(0.3))], &[], s(0.5)).sound;
    assert!(late(0.0) == now, "it moved while stopped and silent");
    assert!(late(1.0) != now, "its wheels stood still while the song played");
}

// ---------------------------------------------------------------- levels

// PACK-37: one key at the defaults peaks between −16 and −6 dBFS (an organ's sound is its chords: a
// key is three wheels, a chord of four plays as loud as @m2/synths' pad); four, every drawbar out
// and driven, stay under 0 dBFS.
#[test]
fn levels() {
    let one = peak(&held(&organ_patch(&[]), 60.0, 1.0));
    assert!((-16.0..-6.0).contains(&db(one)), "one key peaks at {} dBFS", db(one));
    let all: Vec<(usize, f32)> = (1..10).map(|b| (b, 8.0)).chain([(DRIVE, 1.0), (PERCUSSION, 0.0)]).collect();
    let chord = [48.0, 55.0, 60.0, 64.0].map(|k| Key(k, 0, usize::MAX));
    let x = play_organ(SR, BLOCK, &organ_patch(&all), &chord, &[], s(2.0)).sound;
    assert!(peak(&x) < 1.0, "a chord peaks at {} dBFS", db(peak(&x)));
}

// ---------------------------------------------------------------- what every kernel keeps

/// A phrase with every path: chords, legato, percussion, click, vibrato, drive, the swell, the wheel,
/// velocities.
fn phrase(sr: f32, block: usize) -> Out {
    let p = organ_patch(&[(4, 6.0), (D1, 4.0), (DRIVE, 0.6), (LEAK, 1.0), (SWELL, 0.7)]);
    let keys = [
        Press(48.0, 0, s(0.4), 0.3),
        Press(55.0, 100, s(0.6), 0.9),
        Press(64.0, s(0.3), s(0.9), 1.0),
        Press(100.0, s(0.5), s(0.7), 0.5),
        Press(30.0, s(0.65), s(1.0), 0.0),
    ];
    play_with(Host::<Organ>::of(Cfg::new(sr, block, 1)), block, &p, &keys, &[(s(0.2), [0xB0, 1, 90])], s(1.2)).0
}

// RENDER-2, ABI-8: the same bits from run to run and whatever the most frames a call has.
#[test]
fn deterministic_whatever_the_block_size() {
    let whole = phrase(SR, BLOCK).sound;
    assert!(peak(&whole) > 0.05);
    assert!(phrase(SR, BLOCK).sound == whole, "two runs differ");
    for block in [16, 64] {
        assert!(phrase(SR, block).sound == whole, "blocks of {block} differ");
    }
}

// ABI-5: no allocation while it plays (checked in every call `play_with` makes), and a reset starts
// over in place.
#[test]
fn a_reset_starts_over_and_nothing_allocates() {
    let p = organ_patch(&[(DRIVE, 0.5)]);
    let keys = [Press(60.0, 10, s(0.2), 0.8), Press(64.0, 200, s(0.25), 0.4)];
    let (first, mut host) = play_with(Host::<Organ>::of(Cfg::new(SR, BLOCK, 1)), BLOCK, &p, &keys, &[], s(0.3));
    host.reset();
    let (again, _) = play_with(host, BLOCK, &p, &keys, &[], s(0.3));
    assert!(first.sound == again.sound, "a reset doesn't start over");
}

// A control at any extreme makes no NaN and nothing absurd.
#[test]
fn extreme_controls_never_make_nan() {
    let keys = [Key(60.0, 0, s(0.05)), Key(f32::NAN, 10, s(0.06)), Key(1e9, 20, s(0.07)), Key(-5.0, 30, s(0.08))];
    for set in torture(&organ_patch(&[]), &[0]) {
        for sr in [SR, 8_000.0] {
            let x = play_organ(sr, BLOCK, &set, &keys, &[], (0.1 * sr) as usize).sound;
            assert!(x.iter().all(|v| v.is_finite()) && peak(&x) < 4.0, "{set:?} at {sr}: peak {}", peak(&x));
        }
    }
    // A velocity that isn't a number plays as the softest.
    let x = play_presses(&organ_patch(&[]), &[Press(60.0, 0, s(0.05), f32::NAN), Press(64.0, 5, s(0.06), 1e9)], s(0.1));
    assert!(x.iter().all(|v| v.is_finite()) && peak(&x) < 4.0);
}

// Prints one sine through the organ along H19's paths, against the 5⅓′ on wheel 46, beside the
// measured: `--ignored --nocapture`.
#[test]
#[ignore]
fn tone_balance_table() {
    let level = |key: f32, bar: usize, w: i32| at_wheel(&held(&plain(&[(bar, 8.0)]), key, 0.6), 0.1, w);
    let base = level(62.0, D5, 46);
    for (key, bar, w, chart, kon, phil) in [
        (36.0, D16, 13, -1.3, -8.0, -9.4),
        (48.0, D16, 13, 1.5, -2.0, -3.2),
        (60.0, D16, 25, 8.4, 4.5, 2.4),
        (69.0, D16, 34, 4.4, 3.1, 1.5),
        (36.0, D1, 49, -0.5, -1.7, 0.2),
        (48.0, D1, 61, -2.6, -3.5, -2.5),
        (60.0, D1, 73, -5.6, -6.0, -5.1),
        (72.0, D1, 85, -9.8, -10.0, -9.1),
        (78.0, D1, 91, -13.3, -12.7, -10.4),
    ] {
        eprintln!(
            "{} key {key} wheel {w} ({:.0} Hz): {:+.1} dB; chart {chart:+.1}, Kon {kon:+.1}, Phil {phil:+.1}",
            NAMES[bar],
            wheel_hz(w),
            level(key, bar, w) - base
        );
    }
}

// ABI-10: a kernel runs on a 64 KiB stack: the organ itself is far smaller than that, so building it
// (and a reset) never overflows it.
#[test]
fn it_fits_a_kernels_stack() {
    let size = std::mem::size_of::<Organ>();
    assert!(size < 16 * 1024, "the organ takes {size} bytes of the stack");
}
