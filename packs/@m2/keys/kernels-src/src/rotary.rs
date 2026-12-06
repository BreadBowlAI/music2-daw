//! `rotary`, the rotating speaker (PACK-37), as a Leslie 122 cabinet heard by mics in a room: its
//! input summed to one, its tube amp (where an organ's grit comes from: driven, it overloads in the
//! bass first and sags, and its products go on through the crossover and turn with the rotors), split
//! at 800 Hz, the highs into a horn and the lows into a drum, each turning in its own part of a wooden
//! box. Port order must match the pack's `m2pkg.toml`.
//!
//! The horn plays into a closed box, so a mic hears it many ways at once (Smith, Serafin, Abel and
//! Berners, "Doppler Simulation and the Leslie", DAFx-02: "the superposition of a set of differently
//! Doppler shifted propagation paths"): straight, and off the compartment's walls, top and floor, once
//! and twice, each path its own length (so its own Doppler shift, its own level by distance) and its
//! walls' loss, and the horn's beam toward it, which changes with frequency as Smith et al. measured a
//! Leslie horn; then the box's own dense tail, and a weak part that doesn't turn (the horn's base).
//! So each partial of a chord rises, falls and wavers its own way, as on recordings, not as one block.
//! The drum throbs in level and tone and hardly shifts in pitch; its deepest bass only breathes. Two
//! mics hear the horn, `spread` apart round it and `distance` back from its axis, and one between them
//! the drum; the room (`room`) answers each side its own way and rings on. The numbers, and where
//! each comes from, are the organ3 round's research (`leslie.md`, its facts cited as L19 and so on)
//! and the recordings PACK-37 names.
//!
//! `speed` is a knob from slow (0, chorale) to fast (1, tremolo), so a preset can set it and a lane
//! can move it; a real cabinet's switch is its two ends. Each rotor heads for its new speed as on
//! the recording: the light horn in about a second, the heavy drum over seconds, never slowing
//! faster than its brake lets it; `brake` stops both wherever they are. Its rotors and its control
//! clock (a tick every 16 samples, where every path is aimed, then moved to sample by sample) move
//! only while the song plays or sound is in it (RENDER-33).

use m2_dsp::fx::{flush, sane};

use m2_dsp::fx::Filter;
use m2_dsp::voice::{DcBlock, HALFBAND, Halfband, Noise, Svf, TICK, clampf, one_pole, sin2pi};
use m2_kernel::{Cfg, Io, Kernel, export};

// Inputs, in manifest order.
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
const INPUTS: usize = 11;

/// Where the horn and the drum split: an 800 Hz crossover, 12 dB an octave (L14).
const CROSSOVER: f32 = 800.0;

// ---------------------------------------------------------------- the horn's box

/// The speed of sound, m/s.
const SOUND: f32 = 343.0;
/// The horn's mouth turns on this radius: its sound arrives 0.93 to 2.04 ms after an impulse as it
/// faces the mic and turns away (Smith et al., DAFx-02, fig. 6), twice the radius over the speed of
/// sound (L19). Its straight path so swings 78 cents end to end at 6.6 turns a second (L34).
const RADIUS: f32 = 0.185;
/// The horn's compartment inside, from the horn's axis: half its width (x) and half its depth (y), of
/// 0.70 × 0.49 m (a 122's and a 147's cabinet is 74.3 × 52.4 cm outside, its walls about 2 cm: L26);
/// its top and its floor above and below the mouth (no source gives its height: an estimate).
const HALF: [f32; 2] = [0.35, 0.245];
const TOP: f32 = 0.20;
const FLOOR: f32 = 0.12;
/// What a wall gives back of the sound that meets it: the back, top and floor are wood; the sides
/// and the front are louvred, letting sound out (L28). Started from the research's guesses (0.7 to
/// 0.8 and 0.5, L §7 rank 1) and fitted until the mix swings the recordings' 42 cents, with the box's
/// tail 5 times the straight sound (L46).
const WOOD: f32 = 0.85;
const LOUVRE: f32 = 0.55;
/// The walls: across which axis, where, and what each gives back. Left, right, front, back, floor,
/// top.
const WALLS: [(usize, f32, f32); 6] =
    [(0, -HALF[0], LOUVRE), (0, HALF[0], LOUVRE), (1, -HALF[1], LOUVRE), (1, HALF[1], WOOD), (2, -FLOOR, WOOD), (2, TOP, WOOD)];
/// The paths a mic hears the horn by: straight, then its images in the walls, each by the walls the
/// sound meets in turn (left 0, right 1, front 2, back 3, floor 4, top 5), and the walls a mic must
/// be inside of for its sound to reach it: a mic out past a wall hears nothing that wall sent back
/// into the box, only what leaves by its louvres. (A mic outside a louvred box isn't an image
/// method's exact case: holding each reflection to its wall's extent left a mic a metre out 4 to 6
/// paths, and its sound moved as a block, its level 2 to 4 dB deeper than the recordings'; the louvres'
/// slats scatter what leaves by them. This looser rule matched the recordings.)
const IMAGES: [(&[usize], &[usize]); 18] = [
    (&[], &[]),
    (&[3], &[3]),
    (&[2], &[2]),
    (&[0], &[0]),
    (&[1], &[1]),
    (&[5], &[]),
    (&[4], &[]),
    (&[3, 0], &[3, 0]),
    (&[3, 1], &[3, 1]),
    (&[2, 0], &[2, 0]),
    (&[2, 1], &[2, 1]),
    (&[2, 3], &[3]),
    (&[3, 2], &[2]),
    (&[1, 0], &[0]),
    (&[0, 1], &[1]),
    (&[3, 5], &[3]),
    (&[3, 4], &[3]),
    (&[5, 4], &[]),
];
/// How far a mic may be past a wall's plane (m) before it hears none of what that wall sends back:
/// the step is a ramp, so a mic moving past a wall fades a path in or out.
const EDGE: f32 = 0.1;
/// The horn's beam, measured: Smith et al.'s horn, in dB against facing the mic, at these angles; in
/// four bands, split at these frequencies: under 1.3 kHz, to 1.8 kHz, to 2.6 kHz and over. Smoothed
/// over the ear's bands and with its base's leakage taken out (DAFx-02, fig. 13, as the research
/// decoded it: L39), it is shallow under 1 kHz and lobed over 2.6 kHz, a lobe behind only 3 dB down
/// (L39 to 41): those two bands are that figure's (its 0.77 and 1.1 kHz averaged; its 2.7, 3.7 and 5.3).
/// Their raw spectra are deeper in the middle (fig. 7: 13 dB down at 90° at 1.5 kHz, 15 to 18 at 60 to
/// 90° at 2 kHz, the beam ±30° wide to −6 dB: L40): the two middle bands are halfway between the two
/// (fitted: so the recordings' A6 swings its 42 cents at every mic's place, not 35 to 135).
const ANGLES: [f32; 8] = [0.0, 30.0, 45.0, 60.0, 90.0, 120.0, 150.0, 180.0];
const BEAM_DB: [[f32; 8]; 4] = [
    [0.0, -1.2, -2.5, -3.55, -4.25, -4.6, -5.35, -4.6],
    [0.0, -2.4, -4.9, -7.25, -10.1, -8.3, -7.35, -6.25],
    [0.0, -4.95, -9.1, -11.25, -10.25, -7.4, -5.75, -4.8],
    [0.0, -3.2, -2.6, -3.5, -3.7, -4.6, -2.8, -3.2],
];
const SPLITS: [f32; 3] = [1300.0, 1800.0, 2600.0];
/// The beam as a table by the cosine of the angle, so a path finds its gains with no arc cosine.
const BEAM_STEPS: usize = 64;
/// The part of the horn that doesn't turn: its base's leakage and the box's own sound, "a straight,
/// unmodulated sound which is always present to some degree" (L37, L71), 15 dB under the straight
/// path (the research's 12 to 18, fitted), from the horn's base this far under the mouth, arriving
/// first: the horn's own sound goes this much farther, up its throat and out along its bell (Smith et
/// al. measured the base's leakage "arriving first", L37; their horn's sound came 0.93 ms after an
/// impulse at its nearest, fig. 6).
const STRAIGHT: f32 = 0.45;
const BASE: f32 = 0.15;
const THROAT: f32 = 0.2;
/// The box's dense tail (L46, L47): six short lines feeding back through each other (a Householder
/// mix), the box's own size (0.7 to 3.3 ms), dying 60 dB in 40 ms (a 0.1 m³ wooden box with louvres:
/// Sabine's 0.161 V / A, about 30 to 40 ms), fed with what each mic hears of the horn's paths. Its
/// level is fitted so that, the rotor stopped, what comes in the 6 ms after the straight path carries
/// about 5 times its energy (L46).
const BOX_LINES: [f32; 6] = [0.000_71, 0.001_07, 0.001_49, 0.001_93, 0.002_53, 0.003_31];
const BOX_T60: f32 = 0.04;
const BOX_SEND: f32 = 0.7;
/// The box's tail loses its highs: a one-pole lowpass into it.
const BOX_DULL: f32 = 4000.0;

// ---------------------------------------------------------------- the mics and the room

/// The mics' distance from the horn's axis at which levels are as set: the paths' levels are taken
/// against the straight path's from here, so moving the mics changes how much each path swings and
/// how much room they hear, not how loud the organ is.
const NEAR: f32 = 1.0;
/// The room the cabinet stands in, about 5.6 × 5.5 × 2.9 m, from the horn's axis at the mouth's
/// height: its floor and ceiling, the wall behind the cabinet, the side walls and the wall in front.
/// (Side walls at different distances made one side's pitch swing twice the recordings', where their
/// sides agree; each side still hears the room its own way, from its own place.) Each wall gives back `ROOM_WALL` of
/// what meets it at `room` 1. Its first reflections reach the mics 4 to 25 ms after the straight
/// sound (the research's 5 to 25 ms, L §7 rank 2), each from the horn turned its own way.
const ROOM_WALLS: [(usize, f32); 6] = [(2, -1.0), (2, 1.9), (1, 0.9), (0, -2.8), (0, 2.8), (1, -4.6)];
const ROOM_WALL: f32 = 0.6;
/// The room's reverberation: eight lines through a Hadamard mix, fed by both sides and heard by each
/// its own way. At `room` 1 it dies 60 dB in 2.2 s, as the recordings' room (their chords, stopped, fall
/// about 25 dB a second), at 0.35 in a second; its highs die sooner (a lowpass in each line). Its
/// level is fitted so that, at `room` 1 and the mics 1.5 m back, a chord stopped rings on 12 to 16 dB
/// under it, as on those recordings.
const ROOM_LINES: [f32; 8] = [0.0233, 0.0271, 0.0317, 0.0361, 0.0413, 0.0469, 0.0527, 0.0593];
const REVERB: f32 = 0.5;
const ROOM_DULL: f32 = 4500.0;

/// The room's reverberation time at `room` (0 to 1).
fn reverb_time(room: f32) -> f32 {
    0.4 + 1.8 * room
}

// ---------------------------------------------------------------- the drum

/// The drum's sound split three ways: under 125 Hz its scoop is small against the sound's wavelength
/// and doesn't steer it (Leslie's own 2101mk2 leaves the bass under 125 Hz unturned, L74; Henricksen
/// 1981: below 200 Hz "probably unaffected", L23), to 400 Hz it steers a little, and to 800 Hz more:
/// "the bass rotor works just as an AM device ... 200 to 800 Hz" (L23).
const DRUM_SPLITS: [f32; 2] = [125.0, 400.0];
/// How the drum's level falls as its scoop turns away from a path, in each band over 150 Hz (fitted:
/// the recordings' drum band swings 4.7 dB fast and 3.9 slow, their 440 and 587 Hz partials 4.7 to 8.1
/// dB), and how the deepest bass breathes as the scoop faces the louvred front or the closed back: the
/// recordings' 73 Hz swings 3.7 to 4.9 dB, alike in both mics.
const DRUM_MID: f32 = 0.35;
const DRUM_HIGH: f32 = 0.45;
const BREATH: f32 = 0.4;
/// How far the drum's scoop moves its sound to and from a path: ±0.05 ms (0.1 ms end to end, the
/// research's most: L §7 rank 4), so its pitch hardly moves: the recordings' drum partials swing 12 to
/// 13 cents on their right side, the horn's 42.
const DRUM_SWING: f32 = 0.000_05;
/// The drum's paths in its compartment (as wide and deep as the horn's): straight, off the back wall,
/// off each side, each heard as the scoop faces it: where the scoop faces for each, and what each
/// wall gives back (weaker than the horn's: the drum is wrapped in cloth, L22; fitted so a 500 Hz
/// sine's pitch moves at most 15 cents, the recordings' 12 to 13, with no vibrato).
const DRUM_FACES: [f32; 4] = [0.0, 0.5, -0.25, 0.25];
const DRUM_WALLS: [f32; 4] = [1.0, 0.3, 0.2, 0.2];

// ---------------------------------------------------------------- colour and the amp

/// The horn's driver: a 4th-order lowpass here (a real one passes little above 4 kHz: through it the
/// key click comes out as quiet as R2's; Smith et al.'s on-axis response falls 14 dB by 4 kHz, L20).
const HORN_TOP: f32 = 3800.0;
/// The cabinet's colour, as R2's twelve notes heard it (each drawbar's partials against the note's
/// mean, by frequency): the drum's woofer and box louder about 230 Hz and quieter about 430, the horn
/// louder about 1.7 kHz. Each a peak: its frequency, its gain and its Q.
const DRUM_BUMP: (f32, f32, f32) = (230.0, 6.0, 1.0);
const DRUM_DIP: (f32, f32, f32) = (430.0, -6.0, 1.4);
const HORN_PEAK: (f32, f32, f32) = (1700.0, 6.0, 1.0);
/// The horn against the drum: 3 dB louder through the cabinet's walls than the drum, as R2's notes
/// heard the cabinet (the walls' paths, the box's tail and the base's sound add 6 dB to the straight
/// path's, so it is taken 5 dB down here).
const HORN_GAIN: f32 = 0.8;
/// The box's own colour, taken out so the cabinet keeps R2's: its paths, nearly together under 1.3 kHz,
/// and its tail's lowest modes lift the horn about 1 kHz and under 600 Hz (fitted on noise against the
/// one-path cabinet that R2's notes fitted): a cut here (Hz, dB, Q), and a shelf under here (Hz, dB).
const BOX_HUMP: (f32, f32, f32) = (1000.0, -10.0, 1.9);
const BOX_LOWS: (f32, f32) = (600.0, -9.0);
/// The drum's woofer: a 2-pole lowpass here past the crossover's (a 15-inch woofer passes little
/// above 1 kHz, so the tube amp's harmonics of the highs don't come out of the drum).
const DRUM_TOP: f32 = 1200.0;
/// Its tube amp, the 122's (a push-pull pair of 6550s, driven by a 12AU7: L30), fitted to all the
/// recordings at once (R2's notes, R3's, R4's and R5's chords, as the tests measure them): the gain
/// into it at `drive` 0, where an organ played at its usual level gets what a real Leslie gives it,
/// and how many dB `drive` 1 adds; and the bass lifted into it (`BASS_DB` under `BASS_HZ`, a one-pole
/// shelf, and let down just as much after it), as its output transformer and supply give out in the
/// bass first: on R4 a chord with the lowest bass got 12.5 dB more products than one without, and
/// its highs gargled (G6 less A2 its strongest). R5's chord still gets 6 dB less than its recording
/// (`gaps.md`): no amp that meets the others gives it more.
const DRIVE_IN: f32 = 0.49;
const DRIVE_DB: f32 = 24.0;
const BASS_HZ: f32 = 380.0;
const BASS_DB: f32 = 12.0;
/// Its crossover: a push-pull pair in class AB hands the wave from one tube to the other as it
/// crosses zero, where the gain dips, so a quiet sound gets a little grit of its own (high, odd
/// products) that a louder one outgrows: `x − XO · XO_W · tanh(x / XO_W)`, its gain at zero 1 − XO
/// (then taken back up by 1 / (1 − XO)). Without it no amp the organ3 amp track tried (about 4,000)
/// met R2's single notes and R3's and R4's chords at once; with it R5's chord, the quietest into the
/// amp, came 9 dB nearer its recording.
const XO: f64 = 0.38;
const XO_W: f64 = 0.057;
/// The pair's clip: the cubic `1.5x − 0.5x³`, with `HARD` of it the harder `1.25x − 0.25x⁵` (it stays
/// cleaner longer, then breaks up faster, as a tube near breakup does), ±1 from |x| = 1 on; and where
/// it sits on that curve with no signal, a little to one side (push-pull is nearly even, so its
/// products are mostly odd). Crossover and clip run at twice the song's rate (m2-dsp's halfband in and
/// out), each anti-aliased by its antiderivative, so the harder knee folds nothing back.
const HARD: f64 = 0.25;
const BIAS: f64 = 0.04;
/// As `drive` raises the amp's gain in, its gain out falls by that gain to this power, so a driven
/// organ stays about as loud.
const OUT_LAW: f32 = 0.33;
/// The amp sags as it is driven: its supply droops with what it is asked for, so a hard chord comes in
/// at full level and settles lower, and recovers as it eases (owners' second complaint about
/// simulations, L88: "the tubes ... distort and compress in a nice way"). How fast it follows what it
/// is asked for, up and down (the research's 10 to 30 and 100 to 300 ms, L §7 rank 6); over what level
/// into the clip it sags, and how much, times `drive` (so at 0 an organ gets just what the recordings
/// measured, R2 to R5): about 4 dB at `drive` 1 (the research's 3 to 6). Its steady sag for an organ's
/// usual chord is made up after it, so only its movement is heard. (`SAG_FROM` and `SAG` scale with
/// `DRIVE_IN`: 1.0 and 0.1 at the second round's 1.2, so the same sound sags as much.)
const SAG_UP: f32 = 0.025;
const SAG_DOWN: f32 = 0.2;
const SAG_FROM: f32 = 1.0 * DRIVE_IN / 1.2;
const SAG: f32 = 0.1 * 1.2 / DRIVE_IN;
/// An organ's usual chord, how hard it pushes the clip at `drive` 0 (its mean level into it).
const USUAL: f32 = 0.4;
/// What comes out against what goes in: the A/B songs within 1 dB of the organ3 rotary track's levels
/// (K-weighted), so the organ's levels hold: the crossover passes a quiet sound at less gain, so
/// Ballad's single notes are 1.0 dB quieter and Gospel's driven chord 1.0 louder, the rest within 0.7.
const OUT: f32 = 0.95;
/// How long a setting glides to a new value.
const GLIDE: f32 = 0.02;

/// The rotors' wind and motors, heard faintly at fast (owners miss them: L98): a noise about this
/// frequency, its level rising with the horn's speed to the 4th power (so slow it is gone), louder as
/// the horn sweeps past each mic.
const WIND: f32 = 0.004;
const WIND_HZ: f32 = 1800.0;

/// A rotor: its speed now, in turns a second, its two speeds, and how it heads for a new one: a time
/// constant speeding up and one slowing down, the most it slows each second (its brake), and how much
/// more it slows each second when braked to a stop.
#[derive(Clone, Copy)]
pub(crate) struct Rotor {
    pub hz: f32,
    pub slow: f32,
    pub fast: f32,
    up: f32,
    down: f32,
    brake: f32,
    stop: f32,
}

impl Rotor {
    /// The treble horn: 0.8 turns a second slow (chorale: 46 to 48 RPM on every 122 and 147 measured,
    /// L2, L3, L5), 6.6 fast (tremolo, the recordings'); 90% of the way in 1.25 s up and 1.48 s down.
    pub(crate) fn horn() -> Self {
        Rotor { hz: 0.8, slow: 0.8, fast: 6.6, up: 0.543, down: 0.642, brake: f32::MAX, stop: 1.0 }
    }

    /// The bass drum: 0.67 slow (40 RPM, Fisher's 147: L2), 5.95 fast (Herrera et al.), and heavy: 90%
    /// of the way up in 7.3 s, and down (never slowing more than 0.75 turns a second each second) in
    /// 6.6 s. Slower than the horn at both speeds, as on every cabinet measured (L7).
    pub(crate) fn drum() -> Self {
        Rotor { hz: 0.67, slow: 0.67, fast: 5.95, up: 3.17, down: 1.4, brake: 0.75, stop: 0.3 }
    }

    /// `seconds` on, heading for its speed at `speed` (0 slow, 1 fast, or between), its times times
    /// `ramp`.
    pub(crate) fn step(&mut self, speed: f32, ramp: f32, seconds: f32) {
        let to = self.slow + (self.fast - self.slow) * clampf(speed, 0.0, 1.0);
        let tau = if to > self.hz { self.up } else { self.down } * ramp;
        let next = to + (self.hz - to) * (-seconds / tau).exp();
        self.hz = next.max(self.hz - self.brake / ramp * seconds);
    }

    /// `seconds` on, braked: slowing as it would to slow, and a little more each second, to a stop
    /// wherever it is.
    fn halt(&mut self, ramp: f32, seconds: f32) {
        let next = self.hz * (-seconds / (self.down * ramp)).exp() - self.stop / ramp * seconds;
        self.hz = next.max(self.hz - self.brake / ramp * seconds).max(0.0);
    }
}

/// The delay (s) of the straight path from the horn's mouth, turned `turn` (turns, 0 facing the
/// front), to a mic `distance` m from its axis, `angle` turns round from the front.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn direct_delay(turn: f32, distance: f32, angle: f32) -> f32 {
    let mouth = [RADIUS * sin2pi(turn), -RADIUS * sin2pi(turn + 0.25)];
    let mic = [distance * sin2pi(angle), -distance * sin2pi(angle + 0.25)];
    ((mic[0] - mouth[0]).powi(2) + (mic[1] - mouth[1]).powi(2)).sqrt() / SOUND
}

/// Four bands of a sound, a power of two long, read between samples (4-point Hermite, as m2-dsp's
/// `Line`): each read weighs the four bands and sums them.
#[derive(Default)]
struct Bands {
    buf: Vec<[f32; 4]>,
    mask: usize,
    pos: usize,
}

impl Bands {
    fn new(len: usize) -> Self {
        let n = len.max(8).next_power_of_two();
        Bands { buf: vec![[0.0; 4]; n], mask: n - 1, pos: 0 }
    }

    fn clear(&mut self) {
        self.buf.fill([0.0; 4]);
        self.pos = 0;
    }

    fn push(&mut self, x: [f32; 4]) {
        self.pos = (self.pos + 1) & self.mask;
        self.buf[self.pos] = x;
    }

    /// The bands `d` samples ago (1 to the length less 3), weighed by `g`, summed.
    fn read(&self, d: f32, g: &[f32; 4]) -> f32 {
        let d = d.clamp(1.0, (self.buf.len() - 3) as f32);
        let i = d as usize;
        let t = d - i as f32;
        let (t2, t3) = (t * t, t * t * t);
        let h = [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1.0, -1.5 * t3 + 2.0 * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2];
        let mut acc = [0.0f32; 4];
        for (k, hk) in h.iter().enumerate() {
            let y = &self.buf[self.pos.wrapping_sub(i - 1 + k) & self.mask];
            for b in 0..4 {
                acc[b] += hk * y[b];
            }
        }
        acc[0] * g[0] + acc[1] * g[1] + acc[2] * g[2] + acc[3] * g[3]
    }
}

/// A fixed delay of whole samples.
#[derive(Default)]
struct Delay {
    buf: Vec<f32>,
    at: usize,
}

impl Delay {
    fn new(len: usize) -> Self {
        Delay { buf: vec![0.0; len.max(1)], at: 0 }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.at = 0;
    }

    /// The sample its length ago.
    fn out(&self) -> f32 {
        self.buf[self.at]
    }

    /// `x` in, a sample on.
    fn put(&mut self, x: f32) {
        self.buf[self.at] = flush(x);
        self.at += 1;
        if self.at == self.buf.len() {
            self.at = 0;
        }
    }
}

/// A 2nd-order Linkwitz-Riley split (a TPT state-variable filter at Q 0.5): its lowpass and its
/// highpass turned over, in phase with each other at every frequency, so a sound split, each part
/// set to its own level, and summed, crossfades between the levels, never notching; summed at the
/// same level they make an allpass (flat). Each split's allpass (`pass`) keeps the bands below it in
/// step.
#[derive(Clone, Copy)]
struct Split {
    a1: f32,
    a2: f32,
    a3: f32,
    s: [f32; 2],
}

impl Split {
    fn new(sr: f32, f: f32) -> Self {
        let g = m2_dsp::fx::prewarp(f.min(0.4 * sr), sr);
        let a1 = 1.0 / (1.0 + g * (g + 2.0));
        let a2 = g * a1;
        Split { a1, a2, a3: g * a2, s: [0.0; 2] }
    }

    /// The low part and the high part of `x`.
    fn tick(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.s[1];
        let v1 = self.a1 * self.s[0] + self.a2 * v3;
        let v2 = self.s[1] + self.a2 * self.s[0] + self.a3 * v3;
        self.s[0] = flush(2.0 * v1 - self.s[0]);
        self.s[1] = flush(2.0 * v2 - self.s[1]);
        (v2, v2 + 2.0 * v1 - x)
    }

    /// `x` through the split's allpass: its two parts summed.
    fn pass(&mut self, x: f32) -> f32 {
        let (lo, hi) = self.tick(x);
        lo + hi
    }
}

/// A path a mic hears: where it reads (samples back) and its gain in each band, each heading for its
/// value at the next tick, a step a sample; `live` while it sounds or will.
#[derive(Clone, Copy, Default)]
struct Tap {
    delay: f32,
    d_step: f32,
    gain: [f32; 4],
    g_step: [f32; 4],
    live: bool,
}

impl Tap {
    /// Head for `delay` and `gain` over the next tick, or be there at once. A path fading out stays
    /// where it is and goes off once silent; one coming in starts where it aims, from silence.
    fn to(&mut self, delay: f32, gain: [f32; 4], jump: bool) {
        let silent = gain == [0.0; 4];
        if silent && (jump || self.gain.iter().all(|g| g.abs() < 1e-7)) {
            *self = Tap { delay: self.delay, ..Tap::default() };
            return;
        }
        if jump {
            *self = Tap { delay, d_step: 0.0, gain, g_step: [0.0; 4], live: true };
            return;
        }
        if !self.live {
            self.delay = delay;
        }
        let k = 1.0 / TICK as f32;
        self.d_step = if silent { 0.0 } else { (delay - self.delay) * k };
        for b in 0..4 {
            self.g_step[b] = (gain[b] - self.gain[b]) * k;
        }
        self.live = true;
    }

    /// Its read now, then a step on.
    fn take(&mut self, bands: &Bands) -> f32 {
        let v = bands.read(self.delay, &self.gain);
        self.delay += self.d_step;
        for b in 0..4 {
            self.gain[b] += self.g_step[b];
        }
        v
    }
}

/// An image of the horn's mouth in the walls: each axis flipped or not, then moved; what its walls
/// give back; the walls a mic must be inside of (a bit each: left, right, front, back).
#[derive(Clone, Copy)]
struct Image {
    sign: [f32; 3],
    shift: [f32; 3],
    gain: f32,
    check: u8,
}

/// The box's paths, the straight part and the room's paths, for each mic.
const BOXED: usize = 18;
const PATHS: usize = BOXED + 1 + 6;

/// Feedback lines' state: lines, their gains and their lowpasses.
struct Fdn<const N: usize> {
    lines: [Delay; N],
    gain: [f32; N],
    dull: [f32; N],
    dull_g: f32,
}

impl<const N: usize> Fdn<N> {
    fn clear(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.dull = [0.0; N];
    }

    /// Set to die 60 dB in `t60` s.
    fn tune(&mut self, t60: f32, sr: f32) {
        for (g, l) in self.gain.iter_mut().zip(&self.lines) {
            *g = 10f32.powf(-3.0 * l.buf.len() as f32 / (t60 * sr));
        }
    }

    /// The lines' outputs, lowpassed and scaled by their gains.
    fn outs(&mut self) -> [f32; N] {
        let mut v = [0.0; N];
        for k in 0..N {
            self.dull[k] = flush(self.dull[k] + self.dull_g * (self.lines[k].out() - self.dull[k]));
            v[k] = self.dull[k] * self.gain[k];
        }
        v
    }
}

pub struct Rotary {
    sr: f32,
    horn: Rotor,
    drum: Rotor,
    /// Where each rotor is, in turns (0 facing the front).
    horn_at: f32,
    drum_at: f32,
    low: Svf,
    high: Svf,
    /// The horn's driver: two lowpass stages; the cabinet's colour: the drum's two peaks, the horn's
    /// one; the woofer.
    top: [Svf; 2],
    colour: [Svf; 3],
    /// The box's colour taken out: its filters and their states.
    flat: [Filter; 2],
    flat_s: [[f32; 2]; 2],
    woofer: Svf,
    /// The horn's band splits and the allpasses that keep its lower bands in step, and the drum's; and
    /// each rotor's sound through the other's splits' allpasses, so the two still sum flat through the
    /// crossover.
    split: [Split; 3],
    pass: [Split; 3],
    drum_split: [Split; 2],
    drum_pass: Split,
    horn_even: [Split; 2],
    drum_even: [Split; 3],
    /// The horn's four bands and the drum's three, as they left their rotors.
    horn_line: Bands,
    drum_line: Bands,
    images: [Image; BOXED],
    /// The horn's beam by the cosine of the angle to a path, in each band, and its mean over a turn.
    beam: [[f32; 4]; BEAM_STEPS + 1],
    mean_beam: [f32; 4],
    /// Each mic's paths to the horn, and the drum's (straight, back, sides) and its deep bass.
    taps: [[Tap; PATHS]; 2],
    drum_taps: [Tap; 4],
    deep: Tap,
    /// Each mic's box tail and the room's reverberation.
    boxes: [Fdn<6>; 2],
    box_in: [f32; 2],
    box_g: f32,
    reverb: Fdn<8>,
    reverb_t60: f32,
    /// The rotors' wind: noise, its band, how present sound is (it fades as sound stops).
    noise: Noise,
    wind: Svf,
    present: f32,
    present_g: f32,
    amp: Amp,
    /// The bass lifted into the amp: a one-pole lowpass of the input, its coefficient, and how much of
    /// it is added; and the lift taken out after it (its exact inverse: what went in and came out
    /// last, and its gain).
    bass: f32,
    bass_g: f32,
    bass_k: f32,
    last: [f32; 2],
    unlift: f32,
    /// The amp's sag: what it is asked for, followed up and down.
    sag: f32,
    sag_up: f32,
    sag_down: f32,
    /// The tube amp's DC taken out after it.
    dc: DcBlock,
    dc_pole: f32,
    /// Settings gliding to where they are set: the drive's gains in and out, the horn's and the
    /// drum's levels, each mic's angle, the mics' distance and the room.
    set: [f32; 8],
    glide: f32,
    sub: u32,
    /// Samples since sound last came in, and how many more it runs after (its lines and filters
    /// emptying, the room ringing).
    quiet: u32,
    hold: u32,
    /// For the tests: only the straight path heard.
    #[cfg(test)]
    solo: bool,
}

/// Where the settings glide (after the drive's gains in and out and the horn's and drum's levels):
/// the mics' angle, their distance, the room (then the sag's depth).
const ANGLE_AT: usize = 4;
const DISTANCE_AT: usize = 5;
const ROOM_AT: usize = 6;

/// The buffers a reset keeps, so it never allocates.
struct Buffers {
    horn: Bands,
    drum: Bands,
    boxes: [[Delay; 6]; 2],
    reverb: [Delay; 8],
}

impl Rotary {
    fn buffers(sr: f32) -> Buffers {
        let lines = |ms: &[f32]| -> Vec<Delay> { ms.iter().map(|&t| Delay::new((t * sr).round() as usize)).collect() };
        let six = || -> [Delay; 6] { lines(&BOX_LINES).try_into().ok().unwrap() };
        Buffers {
            // The room's farthest wall, at the mics' farthest.
            horn: Bands::new((0.032 * sr) as usize + 8),
            drum: Bands::new((0.01 * sr) as usize + 8),
            boxes: [six(), six()],
            reverb: lines(&ROOM_LINES).try_into().ok().unwrap(),
        }
    }

    fn with(sr: f32, mut b: Buffers) -> Self {
        b.horn.clear();
        b.drum.clear();
        let [l, r] = b.boxes;
        let box_fdn = |mut lines: [Delay; 6]| {
            for x in &mut lines {
                x.clear();
            }
            let mut f = Fdn { lines, gain: [0.0; 6], dull: [0.0; 6], dull_g: one_pole(BOX_DULL.min(0.4 * sr), sr) };
            f.tune(BOX_T60, sr);
            f
        };
        let mut reverb = Fdn { lines: b.reverb, gain: [0.0; 8], dull: [0.0; 8], dull_g: one_pole(ROOM_DULL.min(0.4 * sr), sr) };
        reverb.clear();
        reverb.tune(reverb_time(0.0), sr);
        let hold = (0.1 * sr) as u32;
        let (bass_g, bass_k) = (one_pole(BASS_HZ.min(0.4 * sr), sr), 10f32.powf(BASS_DB / 20.0) - 1.0);
        Rotary {
            sr,
            horn: Rotor::horn(),
            drum: Rotor::drum(),
            horn_at: 0.0,
            drum_at: 0.37,
            low: Svf::lowpass(sr, CROSSOVER, 0.5),
            high: Svf::highpass(sr, CROSSOVER, 0.5),
            top: Self::top(sr),
            colour: Self::colour(sr),
            flat: Self::flat(sr),
            flat_s: [[0.0; 2]; 2],
            woofer: Svf::lowpass(sr, DRUM_TOP, std::f32::consts::FRAC_1_SQRT_2),
            split: SPLITS.map(|f| Split::new(sr, f)),
            pass: [Split::new(sr, SPLITS[1]), Split::new(sr, SPLITS[2]), Split::new(sr, SPLITS[2])],
            drum_split: DRUM_SPLITS.map(|f| Split::new(sr, f)),
            drum_pass: Split::new(sr, DRUM_SPLITS[1]),
            horn_even: DRUM_SPLITS.map(|f| Split::new(sr, f)),
            drum_even: SPLITS.map(|f| Split::new(sr, f)),
            horn_line: b.horn,
            drum_line: b.drum,
            images: Self::images(),
            beam: Self::beam(),
            mean_beam: {
                let mut m = [0.0f32; 4];
                for k in 0..180 {
                    let g = Self::beam_db(k as f32 + 0.5);
                    for b in 0..4 {
                        m[b] += g[b] * g[b] / 180.0;
                    }
                }
                m.map(f32::sqrt)
            },
            taps: [[Tap::default(); PATHS]; 2],
            drum_taps: [Tap::default(); 4],
            deep: Tap::default(),
            boxes: [box_fdn(l), box_fdn(r)],
            box_in: [0.0; 2],
            box_g: one_pole(BOX_DULL.min(0.4 * sr), sr),
            reverb,
            reverb_t60: reverb_time(0.0),
            noise: Noise::new(0x5EED_1E51),
            wind: Svf::bandpass(sr, WIND_HZ.min(0.4 * sr), 0.7),
            present: 0.0,
            present_g: 1.0 - (-1.0 / (0.05 * sr)).exp(),
            amp: Amp::default(),
            bass: 0.0,
            bass_g,
            bass_k,
            last: [0.0; 2],
            unlift: 1.0 / (1.0 + bass_k * bass_g),
            sag: 0.0,
            sag_up: 1.0 - (-1.0 / (SAG_UP * sr)).exp(),
            sag_down: 1.0 - (-1.0 / (SAG_DOWN * sr)).exp(),
            dc: DcBlock::default(),
            dc_pole: DcBlock::pole(sr),
            set: [f32::NAN; 8],
            glide: (-(TICK as f32) / (GLIDE * sr)).exp(),
            sub: 0,
            quiet: hold,
            hold,
            #[cfg(test)]
            solo: false,
        }
    }

    /// The cabinet's colour: a bandpass for each of its peaks.
    fn colour(sr: f32) -> [Svf; 3] {
        [DRUM_BUMP, DRUM_DIP, HORN_PEAK].map(|(f, _, q)| Svf::bandpass(sr, f.min(0.4 * sr), q))
    }

    /// The box's colour taken out: a cut and a low shelf.
    fn flat(sr: f32) -> [Filter; 2] {
        let (f, db, q) = BOX_HUMP;
        [Filter::bell(sr, f, q, db), Filter::low_shelf(sr, BOX_LOWS.0, std::f32::consts::FRAC_1_SQRT_2, BOX_LOWS.1)]
    }

    /// The horn's driver, a 4th-order Butterworth lowpass (as far under the song's Nyquist as it can).
    fn top(sr: f32) -> [Svf; 2] {
        let f = HORN_TOP.min(0.4 * sr);
        [Svf::lowpass(sr, f, 0.5412), Svf::lowpass(sr, f, 1.3066)]
    }

    /// Each image: the walls it meets, in turn, as flips and moves, and their gains.
    fn images() -> [Image; BOXED] {
        IMAGES.map(|(walls, check)| {
            let mut img = Image { sign: [1.0; 3], shift: [0.0; 3], gain: 1.0, check: 0 };
            for &w in walls {
                let (axis, at, back) = WALLS[w];
                img.sign[axis] = -img.sign[axis];
                img.shift[axis] = 2.0 * at - img.shift[axis];
                img.gain *= back;
            }
            for &w in check {
                img.check |= 1 << w;
            }
            img
        })
    }

    /// The beam's gain in each band at `deg` degrees off facing the mic.
    fn beam_db(deg: f32) -> [f32; 4] {
        let j = ANGLES.iter().rposition(|&a| a <= deg).unwrap_or(0).min(ANGLES.len() - 2);
        let f = ((deg - ANGLES[j]) / (ANGLES[j + 1] - ANGLES[j])).clamp(0.0, 1.0);
        [0, 1, 2, 3].map(|b| 10f32.powf((BEAM_DB[b][j] + f * (BEAM_DB[b][j + 1] - BEAM_DB[b][j])) / 20.0))
    }

    /// The beam's table: for each step of the cosine from −1 to 1, each band's gain.
    fn beam() -> [[f32; 4]; BEAM_STEPS + 1] {
        let mut t = [[0.0; 4]; BEAM_STEPS + 1];
        for (k, row) in t.iter_mut().enumerate() {
            let c = -1.0 + 2.0 * k as f32 / BEAM_STEPS as f32;
            *row = Self::beam_db(c.clamp(-1.0, 1.0).acos().to_degrees());
        }
        t
    }

    /// The beam's gains at the cosine `c` of the angle between the horn's mouth and a path.
    fn beam_at(&self, c: f32) -> [f32; 4] {
        let x = (clampf(c, -1.0, 1.0) + 1.0) * 0.5 * BEAM_STEPS as f32;
        let k = (x as usize).min(BEAM_STEPS - 1);
        let f = x - k as f32;
        let (a, b) = (&self.beam[k], &self.beam[k + 1]);
        [a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1]), a[2] + f * (b[2] - a[2]), a[3] + f * (b[3] - a[3])]
    }

    /// A path from the mouth at `p`, facing `a`, to `mic`, giving back `gain`: its delay (samples) and
    /// its gains, against the straight path's mean over a turn at `distance` (its level by distance,
    /// `distance` over its length, has a mean square of 1 / (1 − (r / distance)²) over a turn, r the
    /// mouth's radius: so near mics are as loud on average as far ones, and swing more).
    fn path(&self, p: [f32; 3], a: [f32; 3], mic: [f32; 3], distance: f32, gain: f32) -> (f32, [f32; 4]) {
        let v = [mic[0] - p[0], mic[1] - p[1], mic[2] - p[2]];
        let r = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(0.05);
        let beam = self.beam_at((v[0] * a[0] + v[1] * a[1] + v[2] * a[2]) / r);
        let near = (1.0 - (RADIUS / distance) * (RADIUS / distance)).sqrt();
        let g = gain * near * distance / r;
        (r / SOUND * self.sr, beam.map(|b| b * g))
    }

    fn tick(&mut self, at: &dyn Fn(usize) -> f32) {
        // The speed's knob, or fast while the mod wheel is half way up or more; the brake.
        let fast = if at(WHEEL) >= 0.5 { 1.0 } else { clampf(at(SPEED), 0.0, 1.0) };
        let ramp = clampf(at(RAMP), 0.25, 4.0);
        let dt = TICK as f32 / self.sr;
        if at(BRAKE) > 0.5 {
            self.horn.halt(ramp, dt);
            self.drum.halt(ramp, dt);
        } else {
            self.horn.step(fast, ramp, dt);
            self.drum.step(fast, ramp, dt);
        }
        let g = (clampf(at(DRIVE), 0.0, 1.0) * DRIVE_DB / 20.0 * std::f32::consts::LN_10).exp();
        let balance = clampf(at(BALANCE), -1.0, 1.0);
        // The amp's steady sag for an organ's usual chord, made up.
        let drive = clampf(at(DRIVE), 0.0, 1.0);
        let makeup = 1.0 + SAG * drive * (USUAL * DRIVE_IN * g - SAG_FROM).max(0.0);
        let targets = [
            DRIVE_IN * g,
            makeup * (1.0 - XO as f32) / (Amp::SLOPE * DRIVE_IN * g.powf(OUT_LAW)),
            (1.0 + balance).min(1.0),
            (1.0 - balance).min(1.0),
            clampf(at(SPREAD), 0.0, 1.0) * 0.25,
            clampf(at(DISTANCE), 0.3, 2.0),
            clampf(at(ROOM), 0.0, 1.0),
            SAG * drive,
        ];
        let first = self.set[0].is_nan();
        for (x, to) in self.set.iter_mut().zip(targets) {
            *x = if first { to } else { to + (*x - to) * self.glide };
            if (*x - to).abs() <= 1e-6 {
                *x = to;
            }
        }
        let t60 = reverb_time(self.set[ROOM_AT]);
        if t60 != self.reverb_t60 {
            self.reverb.tune(t60, self.sr);
            self.reverb_t60 = t60;
        }
        // Its lines and its box (to 100 dB down in 70 ms) and its room ring on this long after sound
        // stops.
        let tail = 0.1 + if self.set[ROOM_AT] > 0.0 { 1.7 * t60 } else { 0.0 };
        let hold = self.hold;
        self.hold = (tail * self.sr) as u32;
        if self.quiet >= self.hold && self.quiet < hold {
            self.empty();
        }
        self.aim(first);
        self.bass = flush(self.bass);
        self.last = self.last.map(flush);
        self.sag = flush(self.sag);
        self.present = flush(self.present);
        self.box_in = self.box_in.map(flush);
        self.dc.flush();
        self.amp.flush();
    }

    /// Aims every path at where the rotors will be at the next tick.
    fn aim(&mut self, jump: bool) {
        let ahead = TICK as f32 / self.sr;
        let turn = self.horn_at + self.horn.hz * ahead;
        let (s, c) = (sin2pi(turn), sin2pi(turn + 0.25));
        let axis = [s, -c, 0.0];
        let mouth = [RADIUS * s, -RADIUS * c, 0.0];
        let (distance, angle, room) = (self.set[DISTANCE_AT], self.set[ANGLE_AT], self.set[ROOM_AT]);
        for m in 0..2 {
            let phi = if m == 0 { -angle } else { angle };
            let mic = [distance * sin2pi(phi), -distance * sin2pi(phi + 0.25), 0.0];
            // How far inside each upright wall's plane the mic is: its paths off that wall fade out
            // as it passes the wall.
            let inside = |w: usize| {
                let (axis, at, _) = WALLS[w];
                clampf(0.5 + (at.abs() - at.signum() * mic[axis]) / EDGE, 0.0, 1.0)
            };
            let walls = [inside(0), inside(1), inside(2), inside(3)];
            for k in 0..BOXED {
                let img = self.images[k];
                let mut gain = img.gain;
                for (w, v) in walls.iter().enumerate() {
                    if img.check & (1 << w) != 0 {
                        gain *= v;
                    }
                }
                let p =
                    [img.sign[0] * mouth[0] + img.shift[0], img.sign[1] * mouth[1] + img.shift[1], img.sign[2] * mouth[2] + img.shift[2]];
                let (d, g) = if gain > 0.0 {
                    let a = [img.sign[0] * axis[0], img.sign[1] * axis[1], img.sign[2] * axis[2]];
                    self.path(p, a, mic, distance, gain)
                } else {
                    (0.0, [0.0; 4])
                };
                self.taps[m][k].to(d, g, jump);
            }
            // The horn's base, which doesn't turn.
            let r = (distance * distance + BASE * BASE).sqrt();
            let g = STRAIGHT * distance / r;
            self.taps[m][BOXED].to((r - THROAT) / SOUND * self.sr, [g; 4], jump);
            // The room's walls, each the horn heard turned its own way.
            for (k, &(axis_of, at)) in ROOM_WALLS.iter().enumerate() {
                let (d, g) = if room > 0.0 {
                    let (mut p, mut a) = (mouth, axis);
                    p[axis_of] = 2.0 * at - p[axis_of];
                    a[axis_of] = -a[axis_of];
                    self.path(p, a, mic, distance, ROOM_WALL * room)
                } else {
                    (0.0, [0.0; 4])
                };
                self.taps[m][BOXED + 1 + k].to(d, g, jump);
            }
        }
        #[cfg(test)]
        if self.solo {
            for taps in &mut self.taps {
                for t in taps[1..].iter_mut() {
                    t.to(0.0, [0.0; 4], true);
                }
            }
        }
        // The drum, its mic between the horn's: each path louder and brighter as the scoop faces it,
        // its length moving a little with it.
        let turn = self.drum_at + self.drum.hz * ahead;
        let side = (4.0 * HALF[0] * HALF[0] + distance * distance).sqrt();
        let lengths = [distance, distance + 2.0 * HALF[1], side, side];
        for k in 0..4 {
            let facing = sin2pi(turn - DRUM_FACES[k] + 0.25);
            let g = DRUM_WALLS[k] * distance / lengths[k];
            let away = 0.5 * (1.0 - facing);
            let d = (lengths[k] / SOUND - DRUM_SWING * facing) * self.sr;
            // Its walls' reflections and its delay's swing only over 400 Hz, where the scoop steers it.
            self.drum_taps[k].to(d, [0.0, 0.0, g * (1.0 - DRUM_HIGH * away), 0.0], jump);
        }
        // Under 400 Hz, straight to the mic, unswung: the deepest bass breathes, the rest throbs.
        let front = sin2pi(turn + 0.25);
        let breath = 1.0 - BREATH * 0.5 * (1.0 - front);
        self.deep.to(distance / SOUND * self.sr, [breath, 1.0 - DRUM_MID * 0.5 * (1.0 - front), 0.0, 0.0], jump);
    }

    /// A sample of `x` through it, its controls `at` (by port).
    fn sample(&mut self, x: f32, at: &dyn Fn(usize) -> f32) -> [f32; 2] {
        if self.sub == 0 {
            self.tick(at);
        }
        self.sub = (self.sub + 1) % TICK;
        let [drive_in, drive_out, horn_level, drum_level, _, distance, room, sag_by] = self.set;
        // The tube amp: the bass lifted into it, its sag, its crossover and clip from where it rests
        // (so silence is exactly 0), the lift taken out again (so a quiet sound comes out as it went
        // in), its DC taken out.
        self.bass += self.bass_g * (x - self.bass);
        let u = drive_in * (x + self.bass_k * self.bass);
        let asked = u.abs();
        self.sag += (asked - self.sag) * if asked > self.sag { self.sag_up } else { self.sag_down };
        let sag = 1.0 / (1.0 + sag_by * (self.sag - SAG_FROM).max(0.0));
        let c = self.amp.tick(u) * drive_out * sag;
        let pole = 1.0 - self.bass_g;
        let v = (c - pole * self.last[0] + pole * self.last[1]) * self.unlift;
        self.last = [c, v];
        let y = self.dc.tick(v, self.dc_pole);
        // The horn's side turned over, so horn and drum sum flat through the crossover; each
        // coloured by its part of the cabinet; the horn split into its beam's four bands.
        let peak = |(_, g, _): (f32, f32, f32)| 10f32.powf(g / 20.0) - 1.0;
        let h = -HORN_GAIN * self.high.tick(y);
        let h = h + peak(HORN_PEAK) * self.colour[2].tick(h);
        let h = self.top[0].tick(h);
        let h = self.top[1].tick(h);
        let h = self.flat[0].tick(&mut self.flat_s[0], h);
        let h = self.flat[1].tick(&mut self.flat_s[1], h);
        let h = self.horn_even[0].pass(h);
        let h = self.horn_even[1].pass(h);
        let (b0, up) = self.split[0].tick(h);
        let b0 = self.pass[0].pass(b0);
        let b0 = self.pass[1].pass(b0);
        let (b1, up) = self.split[1].tick(up);
        let b1 = self.pass[2].pass(b1);
        let (b2, b3) = self.split[2].tick(up);
        self.horn_line.push([b0, b1, b2, b3]);
        let d = self.low.tick(y);
        let d = self.woofer.tick(d);
        let d = d + peak(DRUM_BUMP) * self.colour[0].tick(d);
        let d = d + peak(DRUM_DIP) * self.colour[1].tick(d);
        let d = self.drum_even[0].pass(d);
        let d = self.drum_even[1].pass(d);
        let d = self.drum_even[2].pass(d);
        let (deep, up) = self.drum_split[0].tick(d);
        let deep = self.drum_pass.pass(deep);
        let (mid, high) = self.drum_split[1].tick(up);
        self.drum_line.push([deep, mid, high, 0.0]);
        // The rotors' wind, while sound is in it.
        self.present += self.present_g * (((x != 0.0) as u8 as f32) - self.present);
        let gust = (self.horn.hz / self.horn.fast).powi(4) * WIND * self.present;
        let wind = if gust > 0.0 { gust * self.wind.tick(self.noise.next()) } else { 0.0 };
        // Each mic: the box's paths and the horn's base, the box's tail, the room's walls.
        // Each mic: the box's paths and the horn's base, the room's walls.
        let (mut boxed, mut walls) = ([0.0; 2], [0.0; 2]);
        for m in 0..2 {
            let line = &self.horn_line;
            for t in self.taps[m][..=BOXED].iter_mut() {
                if t.live {
                    boxed[m] += t.take(line);
                }
            }
            for t in self.taps[m][BOXED + 1..].iter_mut() {
                if t.live {
                    walls[m] += t.take(line);
                }
            }
        }
        // The box's tail, as each mic hears it: its lines through a Householder mix, fed with what the
        // mic hears of the horn's paths.
        let mut heard = [0.0; 2];
        for m in 0..2 {
            let f = &mut self.boxes[m];
            let outs = f.outs();
            let mix = outs.iter().sum::<f32>() * (2.0 / 6.0);
            self.box_in[m] += self.box_g * (boxed[m] - self.box_in[m]);
            #[cfg(test)]
            let feed = if self.solo { 0.0 } else { BOX_SEND * self.box_in[m] };
            #[cfg(not(test))]
            let feed = BOX_SEND * self.box_in[m];
            let mut tail = 0.0;
            for (k, o) in outs.iter().enumerate() {
                f.lines[k].put(feed + o - mix);
                tail += if k % 2 == 0 { *o } else { -*o };
            }
            let facing = sin2pi(self.horn_at - if m == 0 { -self.set[ANGLE_AT] } else { self.set[ANGLE_AT] } + 0.25);
            heard[m] = boxed[m] + walls[m] + tail + wind * (0.6 + 0.4 * facing);
        }
        let line = &self.drum_line;
        let mut drum = self.deep.take(line);
        for t in self.drum_taps.iter_mut() {
            drum += t.take(line);
        }
        let dry = [OUT * (horn_level * heard[0] + drum_level * drum), OUT * (horn_level * heard[1] + drum_level * drum)];
        // The room's reverberation: fed by both sides, heard by each its own way (as one at
        // `spread` 0, where both mics are in one place).
        let outs = self.reverb.outs();
        let mut h = outs;
        let mut span = 1;
        while span < 8 {
            for k in 0..8 {
                if k & span == 0 {
                    let (a, b) = (h[k], h[k + span]);
                    h[k] = a + b;
                    h[k + span] = a - b;
                }
            }
            span *= 2;
        }
        // Fed by all the cabinet sends out, whose sum doesn't turn: the horn read straight (each band at
        // its beam's mean over a turn) and the drum.
        let whole = self.horn_line.read(self.taps[0][BOXED].delay, &self.mean_beam);
        let send = REVERB * room * distance / NEAR * OUT * (horn_level * whole + drum_level * drum);
        for k in 0..8 {
            self.reverb.lines[k].put(send * if k % 3 == 0 { -1.0 } else { 1.0 } + h[k] * 0.353_553_4);
        }
        let both = outs[0] + outs[1] + outs[2] + outs[3] + outs[4] + outs[5] + outs[6] + outs[7];
        let apart = outs[0] - outs[1] + outs[2] - outs[3] + outs[4] - outs[5] + outs[6] - outs[7];
        let width = (16.0 * self.set[ANGLE_AT]).min(1.0);
        let (mid, side) = (0.25 * both, 0.25 * width * apart);
        self.horn_at = (self.horn_at + self.horn.hz / self.sr).fract();
        self.drum_at = (self.drum_at + self.drum.hz / self.sr).fract();
        [dry[0] + mid + side, dry[1] + mid - side]
    }

    /// For the tests: the cabinet stopped, its horn turned `turn`, its controls `controls` (by port),
    /// an impulse in: `n` samples of both mics; with `straight`, only the straight path heard.
    #[cfg(test)]
    pub(crate) fn stopped(sr: f32, turn: f32, controls: &[f32], straight: bool, n: usize) -> Vec<[f32; 2]> {
        let mut k = Rotary::with(sr, Self::buffers(sr));
        (k.horn.hz, k.drum.hz, k.horn_at, k.solo) = (0.0, 0.0, turn, straight);
        let at = |p: usize| controls[p];
        (0..n).map(|i| k.sample(if i == 0 { 0.01 } else { 0.0 }, &at)).collect()
    }

    /// Lets go of what its lines and filters still hold (far under hearing).
    fn empty(&mut self) {
        let sr = self.sr;
        self.low = Svf::lowpass(sr, CROSSOVER, 0.5);
        self.high = Svf::highpass(sr, CROSSOVER, 0.5);
        self.top = Self::top(sr);
        self.colour = Self::colour(sr);
        self.flat_s = [[0.0; 2]; 2];
        self.woofer = Svf::lowpass(sr, DRUM_TOP, std::f32::consts::FRAC_1_SQRT_2);
        self.split = SPLITS.map(|f| Split::new(sr, f));
        self.pass = [Split::new(sr, SPLITS[1]), Split::new(sr, SPLITS[2]), Split::new(sr, SPLITS[2])];
        self.drum_split = DRUM_SPLITS.map(|f| Split::new(sr, f));
        self.drum_pass = Split::new(sr, DRUM_SPLITS[1]);
        self.horn_even = DRUM_SPLITS.map(|f| Split::new(sr, f));
        self.drum_even = SPLITS.map(|f| Split::new(sr, f));
        self.wind = Svf::bandpass(sr, WIND_HZ.min(0.4 * sr), 0.7);
        self.amp = Amp::default();
        self.bass = 0.0;
        self.last = [0.0; 2];
        self.sag = 0.0;
        self.present = 0.0;
        self.dc = DcBlock::default();
        self.horn_line.clear();
        self.drum_line.clear();
        for b in &mut self.boxes {
            b.clear();
        }
        self.box_in = [0.0; 2];
        self.reverb.clear();
    }
}

impl Kernel for Rotary {
    const INPUTS: usize = INPUTS;
    const OUTPUTS: usize = 1;

    fn new(cfg: &Cfg) -> Self {
        let sr = cfg.sample_rate.max(1.0);
        Rotary::with(sr, Self::buffers(sr))
    }

    fn reset(&mut self, cfg: &Cfg) {
        let b = Buffers {
            horn: std::mem::take(&mut self.horn_line),
            drum: std::mem::take(&mut self.drum_line),
            boxes: [
                std::mem::replace(&mut self.boxes[0].lines, Default::default()),
                std::mem::replace(&mut self.boxes[1].lines, Default::default()),
            ],
            reverb: std::mem::replace(&mut self.reverb.lines, Default::default()),
        };
        *self = Rotary::with(cfg.sample_rate.max(1.0), b);
    }

    fn process(&mut self, io: &mut Io) {
        let (ins, [l, r]) = io.ports(
            [
                (0, 0),
                (0, 1),
                (SPEED, 0),
                (WHEEL, 0),
                (BALANCE, 0),
                (RAMP, 0),
                (DRIVE, 0),
                (SPREAD, 0),
                (DISTANCE, 0),
                (ROOM, 0),
                (BRAKE, 0),
                (PLAYING, 0),
            ],
            [(0, 0), (0, 1)],
        );
        for i in 0..l.len() {
            // Its input as one: a mono port's second channel is its first.
            let x = 0.5 * (sane(ins[0][i]) + sane(ins[1][i]));
            if x != 0.0 {
                self.quiet = 0;
            } else if self.quiet < self.hold {
                self.quiet += 1;
                if self.quiet == self.hold {
                    self.empty();
                }
            }
            if !(ins[PLAYING + 1][i] > 0.5 || self.quiet < self.hold) {
                l[i] = 0.0;
                r[i] = 0.0;
                continue;
            }
            let at = |p: usize| ins[p + 1][i];
            [l[i], r[i]] = self.sample(x, &at);
        }
    }

    fn active(&self) -> bool {
        self.quiet < self.hold
    }
}

export!(rotary, Rotary);

// ---------------------------------------------------------------- the tube amp

/// The tube amp's crossover and clip, at twice the song's rate: a sample up through the halfband's two
/// allpass chains (its two phases), each through the crossover and the clip (anti-aliased: each output
/// the curve's mean over the line from the last input), and down through m2-dsp's halfband.
#[derive(Clone, Copy)]
struct Amp {
    up_x: [f32; 7],
    up_y: [f32; 7],
    down: Halfband,
    /// The crossover's and the clip's last inputs.
    xo: f64,
    clip: f64,
}

impl Default for Amp {
    fn default() -> Self {
        Amp { up_x: [0.0; 7], up_y: [0.0; 7], down: Halfband::default(), xo: 0.0, clip: BIAS }
    }
}

impl Amp {
    /// The clip's slope where it rests: a small sound's gain through it.
    const SLOPE: f32 = ((1.0 - HARD) * 1.5 * (1.0 - BIAS * BIAS) + HARD * 1.25 * (1.0 - BIAS * BIAS * BIAS * BIAS)) as f32;

    /// The clip's curve.
    fn curve(x: f64) -> f64 {
        if x.abs() >= 1.0 {
            return x.signum();
        }
        let x2 = x * x;
        (1.0 - HARD) * x * (1.5 - 0.5 * x2) + HARD * x * (1.25 - 0.25 * x2 * x2)
    }

    /// Its antiderivative.
    fn area(x: f64) -> f64 {
        let a = x.abs();
        if a >= 1.0 {
            return a - (1.0 - HARD) * 0.375 - HARD * (1.0 - 0.625 + 1.0 / 24.0);
        }
        let x2 = x * x;
        (1.0 - HARD) * x2 * (0.75 - 0.125 * x2) + HARD * x2 * (0.625 - x2 * x2 / 24.0)
    }

    /// The clip's mean from `a` to `b`: (F(b) − F(a)) / (b − a), factored so it never divides while
    /// both are on the curve.
    fn clip(a: f64, b: f64) -> f64 {
        if a.abs() <= 1.0 && b.abs() <= 1.0 {
            let (a2, b2) = (a * a, b * b);
            (a + b) * ((1.0 - HARD) * (0.75 - 0.125 * (a2 + b2)) + HARD * (0.625 - (a2 * a2 + a2 * b2 + b2 * b2) / 24.0))
        } else if a >= 1.0 && b >= 1.0 {
            1.0
        } else if a <= -1.0 && b <= -1.0 {
            -1.0
        } else {
            let d = b - a;
            if d.abs() < 1e-9 { Self::curve(0.5 * (a + b)) } else { (Self::area(b) - Self::area(a)) / d }
        }
    }

    /// The crossover's antiderivative: x² / 2 − XO · XO_W² · ln cosh(x / XO_W).
    fn xo_area(x: f64) -> f64 {
        let y = (x / XO_W).abs();
        x * x / 2.0 - XO * XO_W * XO_W * (y + (-2.0 * y).exp().ln_1p() - std::f64::consts::LN_2)
    }

    /// One sample through the crossover and the clip, at twice the rate.
    fn stages(&mut self, u: f32) -> f32 {
        let (a, b) = (self.xo, u as f64);
        let d = b - a;
        let v = if d.abs() < 1e-7 {
            let m = 0.5 * (a + b);
            m - XO * XO_W * (m / XO_W).tanh()
        } else {
            (Self::xo_area(b) - Self::xo_area(a)) / d
        };
        self.xo = b;
        let z = v / (1.0 - XO) + BIAS;
        // Where it rests, as silence reaches it (the same sum, so silence is exactly 0).
        let y = Self::clip(self.clip, z) - Self::clip(BIAS, BIAS);
        self.clip = z;
        y as f32
    }

    /// A sample through it, from where it rests (silence in, exactly 0 out).
    fn tick(&mut self, u: f32) -> f32 {
        let mut p = [u, u];
        for (i, &c) in HALFBAND.iter().enumerate() {
            let s = &mut p[i & 1];
            let y = (*s - self.up_y[i]) * c + self.up_x[i];
            self.up_x[i] = *s;
            self.up_y[i] = y;
            *s = y;
        }
        let a = self.stages(p[0]);
        let b = self.stages(p[1]);
        self.down.tick(a, b)
    }

    /// Zero any state far below hearing.
    fn flush(&mut self) {
        self.up_x = self.up_x.map(flush);
        self.up_y = self.up_y.map(flush);
        self.down.flush();
    }
}
