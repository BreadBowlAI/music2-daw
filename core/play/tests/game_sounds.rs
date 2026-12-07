//! The game sounds template (GAME-30, GAME-31): `templates/game-sounds`, a sound bank of twelve
//! sound effects that `m2 new --template game-sounds` makes, for an agent to copy from. Its tracks
//! and takes; and each take baked as a page bakes it (GAME-22): a sound, never silence, done before
//! the 10 s limit, never over the master's ceiling; the bank balanced in its own mixer, the
//! explosion the loudest and the hover the quietest, 12 to 20 dB under it.

mod common;

use common::*;
use m2_runtime::take::{self, Take};
use m2_song::Project;

const TEMPLATE: &str = "templates/game-sounds";

/// The twelve sound effects, by key, and how many takes each has: one, but where a game plays a
/// sound again and again.
const SOUNDS: [(&str, usize); 12] = [
    ("click", 1),
    ("coin", 2),
    ("door", 1),
    ("explosion", 1),
    ("footstep", 4),
    ("hit", 3),
    ("hover", 1),
    ("jump", 1),
    ("laser", 1),
    ("lose", 1),
    ("pickup", 1),
    ("powerup", 1),
];

/// The template, copied (a build may write `.music2/` in it) and compiled: each take, baked.
fn baked() -> Vec<(Take, Vec<[f32; 2]>)> {
    let dir = temp("game-sounds");
    copy(&repo().join(TEMPLATE), &dir);
    let project = Project::open(&dir).unwrap_or_else(|d| panic!("{d:?}"));
    let mut packages = std_packages();
    let c = m2_session::compile(&project, &mut packages).unwrap_or_else(|d| panic!("{d:?}"));
    let view = packages.viewing(&c.view);
    let flat = m2_ir::check(&c.ir, &*view).unwrap_or_else(|e| panic!("{e:?}"));
    let out = take::takes(&c.ir, &c.data)
        .into_iter()
        .map(|t| {
            let frames = take::bake(&flat, &c.data, &view, SR, &t).unwrap_or_else(|e| panic!("{}: {e:?}", t.track));
            (t, frames)
        })
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

// GAME-30: twelve sound effects, a track each, keyed plainly; the footstep with 4 takes, the hit
// with 3 and the coin with 2, the others with one.
#[test]
fn the_template_is_a_bank_of_twelve_sounds_with_takes_where_a_game_repeats_them() {
    let dir = repo().join(TEMPLATE);
    let project = Project::open(&dir).unwrap_or_else(|d| panic!("{} doesn't open: {d:?}", dir.display()));
    let mut packages = std_packages();
    let c = m2_session::compile(&project, &mut packages).unwrap_or_else(|d| panic!("{d:?}"));
    let takes = take::takes(&c.ir, &c.data);
    let mut got: Vec<(String, usize)> = vec![];
    for t in &takes {
        match got.last_mut() {
            Some((track, n)) if *track == t.track => *n += 1,
            _ => got.push((t.track.clone(), 1)),
        }
    }
    let want: Vec<(String, usize)> = SOUNDS.iter().map(|&(k, n)| (k.to_string(), n)).collect();
    assert_eq!(got, want, "the sound effects and their takes");
}

/// BS.1770's K-weighting at `rate`: a high shelf of about +4 dB from 1.7 kHz, then a high-pass at
/// 38 Hz, each a biquad by the standard's own formulas.
fn k_weighted(x: impl Iterator<Item = f32>, rate: f64) -> Vec<f64> {
    use std::f64::consts::PI;
    let biquad = |b: [f64; 3], a: [f64; 2]| {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        move |v: f64| {
            let y = b[0] * v + b[1] * x1 + b[2] * x2 - a[0] * y1 - a[1] * y2;
            (x2, x1, y2, y1) = (x1, v, y1, y);
            y
        }
    };
    let (f0, g, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (PI * f0 / rate).tan();
    let (vh, vb) = (10f64.powf(g / 20.0), 10f64.powf(g / 20.0).powf(0.4996667741545416));
    let a0 = 1.0 + k / q + k * k;
    let mut shelf = biquad(
        [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
        [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    );
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (PI * f0 / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let mut high = biquad([1.0, -2.0, 1.0], [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]);
    x.map(|v| high(shelf(v as f64))).collect()
}

/// The loudness of the loudest 400 ms of `frames`, every 10 ms, in LUFS: BS.1770's momentary
/// loudness, both sides. The take is read between 400 ms of silence on each side, so one shorter
/// than a window is read whole.
fn loudest_400ms(frames: &[[f32; 2]]) -> f64 {
    let rate = SR as f64;
    let (window, step) = ((0.4 * rate) as usize, (0.01 * rate) as usize);
    let padded =
        |side: usize| std::iter::repeat_n(0.0, window).chain(frames.iter().map(move |f| f[side])).chain(std::iter::repeat_n(0.0, window));
    let (l, r) = (k_weighted(padded(0), rate), k_weighted(padded(1), rate));
    let mut sums = vec![0.0];
    for (a, b) in l.iter().zip(&r) {
        sums.push(sums.last().unwrap() + a * a + b * b);
    }
    let loudest = (0..=l.len() - window).step_by(step).map(|i| sums[i + window] - sums[i]).fold(0.0, f64::max);
    -0.691 + 10.0 * (loudest / window as f64).max(1e-20).log10()
}

// GAME-31: each take bakes to a sound that falls silent before the 10 s limit, never over the
// master's ceiling of -1 dBFS; and the bank is balanced in its mixer: by the loudness of its loudest
// 400 ms, the explosion is the loudest sound effect and the hover the quietest, 12 to 20 dB under it.
#[test]
fn every_take_sounds_ends_in_time_never_clips_and_the_bank_is_balanced() {
    let takes = baked();
    assert!(!takes.is_empty(), "the template has takes");
    let ceiling = 10f32.powf(-1.0 / 20.0);
    let mut loudness: Vec<(String, f64)> = vec![];
    let mut wrong = vec![];
    for (t, frames) in &takes {
        let what = format!("{}:{}", t.track, t.clip);
        let (seconds, top, lufs) = (frames.len() as f64 / SR as f64, peak(frames), loudest_400ms(frames));
        println!("{what:24} {seconds:6.3} s  peak {:6.1} dBFS  loudest 400 ms {lufs:6.1} LUFS", db(top));
        if top < 1e-3 {
            wrong.push(format!("{what} is silent, or nearly: its peak is {:.1} dBFS", db(top)));
        }
        // A take still sounding at 10 s is cut there, 480,000 frames: one that falls silent is shorter.
        if frames.len() >= 10 * SR as usize {
            wrong.push(format!("{what} still sounds at the 10 s limit"));
        }
        if top > ceiling {
            wrong.push(format!("{what} peaks at {:.2} dBFS, over the master's ceiling of -1 dBFS", db(top)));
        }
        match loudness.iter_mut().find(|(k, _)| *k == t.track) {
            Some((_, l)) => *l = l.max(lufs),
            None => loudness.push((t.track.clone(), lufs)),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    loudness.sort_by(|a, b| b.1.total_cmp(&a.1));
    let order: Vec<String> = loudness.iter().map(|(k, l)| format!("{k} {l:.1}")).collect();
    let (loudest, quietest) = (&loudness[0], &loudness[loudness.len() - 1]);
    assert_eq!((loudest.0.as_str(), quietest.0.as_str()), ("explosion", "hover"), "loudest first: {}", order.join(", "));
    let apart = loudest.1 - quietest.1;
    assert!((12.0..=20.0).contains(&apart), "the hover is {apart:.1} dB under the explosion, not 12 to 20: {}", order.join(", "));
}
