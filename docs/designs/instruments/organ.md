# The organ, rebuilt: a B3's generator through a Leslie's cabinet

**In short**
- After two rounds of tuning, the owner heard the organ and said it "still sounds fake". This note says why, and what is rebuilt.
- Three causes, found by comparing it with real recordings and by research:
  - the rotary speaker moves the sound as one block, where a real Leslie moves each partial its own way;
  - the organ is too clean and too even: no B3 tone balance, no leakage haze, a smooth vibrato;
  - there is no cabinet or room around it.
- The rotary becomes a cabinet: many sound paths off its walls, a measured horn beam, a drum that only throbs, two mics at a distance, and a room. The organ gets the B3's tone balance, foldback, uneven and leaky wheels, the real scanner, the swell pedal, and the percussion's and click's details.
- It is checked by tests taken from the sources, by new measures against real recordings, and then by the owner's ears, side by side with recordings.
- The research is in `~/m2-runs/instruments/organ3/research/` on the project's server. `leslie.md` holds 109 facts and `hammond.md` 82, each with its source. The numbers below are cited by those facts' numbers, e.g. (L46) and (H19).

## 1. What we found

**Pictures.** The last round's A/B renders and their recordings, drawn as spectrograms:
- **The swirl moves as a block.** At fast speed each real partial wiggles in pitch its own way. Ours swells all partials together, as vertical stripes. At slow speed ours draws big smooth arcs: one reflection's comb sweeping, which is a flanger's sound.
- **Too clean.** Between the real partials lies a haze of faint lines and noise; ours is black there.
- **No room.** The real recording rings about 1 s after the chord stops; ours stops dead.

**A measure.** For each partial of a held chord, `swirl.py` measures:
- its level swing;
- its pitch swing;
- how much its level's movement follows the other partials' (1: all as one block; 0: each its own way).

Fast rotor, the rotary A/B row:

| | follows, horn band | follows, drum band | level swing, horn |
|---|---|---|---|
| real Leslie | 0.06 | 0.18 | 18.3 dB |
| ours (second round) | 0.24 | 0.19 | 16.1 dB |
| a prototype: the direct path only | 0.48 | 0.49 | 26.4 dB |
| + the cabinet's walls, two reflections (37 paths) | 0.23 | 0.11 | 18.2 dB |
| + a horn beam that changes with frequency | 0.11 | 0.00 | 17–19 dB |

So the cabinet's paths and a frequency-dependent beam do most of it. A room fills the haze.

**A real tonewheel organ held dry** (Chris Beckstrom's Hammond M100 chords, CC BY 4.0, close mic). Between a chord's dozen strong partials lie about 340 faint lines:

| what they are | count | median level |
|---|---|---|
| on another wheel's frequency (leakage) | 40–55 | −71 dB |
| harmonics of the strong partials | 11–16 | −67 to −72 dB |
| neither: mostly sums and differences | about 270 | −83 dB |

Ours has a handful of leaks and nothing else.

**Research.** Both reports rank their causes the same way the pictures do:
- the cabinet's reflections first (L44–50: Smith et al. 2002, Kronland-Martinet & Voinier 2008, Herrera et al. 2009, Friesen 2022);
- owners' most common complaint: no box or room (L87);
- for the organ, the missing B3 tone balance (H11, H16, H19), the scanner (H50–58) and the leakage (H20–24).

## 2. The rotary: a cabinet, not a beam (`rotary.rs`)

In order of how much each matters.

1. **The horn as many paths** (L44–51).
   - The direct path, plus its images off the horn compartment's walls:
     - four walls;
     - the top and the floor;
     - 4–8 second-order corners.
     That makes 10–14 paths per mic.
   - Each path has its own delay (its own Doppler), its own 1/distance and its own wall loss, and the horn's beam is taken toward it.
   - Geometry: a box about 0.70 × 0.49 m inside (L26); the horn's mouth turns on 0.185 m (L19); each image turns on its mirrored circle.
   - A small box reverb (4–8 short lines) for the dense tail: with the rotor stopped and an impulse in, the energy within 6 ms after the direct arrival is about 5 times the direct (L46).
   - The real radius swings the direct path ±39 cents. The reflections average the mix down to the recordings' 42 cents end to end: fit the wall losses until the mix measures that (L34, L96).
2. **Mic distance and a room** (L42, L60, L72, L87).
   - A mic distance of 0.3–2 m, by default where records were made (0.5–1 m). It sets each path's 1/r level swing.
   - A room fed by the louvres: early reflections (4–8 taps at 5–25 ms) and a short reverb, different for each side, mixed in as the mics move back.
3. **The measured horn beam** (L39–41).
   - The horn's signal is split into 3–5 fixed bands. Each path takes a gain per band, read from Smith et al.'s measured pattern at its angle.
   - The pattern is shallow below 1 kHz, narrowest at 1.5–2.5 kHz, and lobed above 3 kHz with a rear lobe only 3–5 dB down.
   - Plus a weak "straight" part that doesn't turn, 12–18 dB under the direct path (L37, L71).
4. **The drum throbs; the deep bass doesn't turn** (L23–25, L74–75, L89–90).
   - Below about 150 Hz, no rotation.
   - From 200 to 800 Hz, a level and tone swing that deepens with frequency (4–5 dB at 400–800 Hz), 2–3 short reflections, and a delay swing of 0.1 ms at most.
   - The horn and drum balance is fitted again: owners hear real ones as "woodier".
5. **Stereo as engineers mic it** (L60, L63, L91). Two horn mics about 90° apart, the drum on one mic in the middle.
   - *As built:* at 90° the slow horn's level swung 10 dB, where the recordings swing about 7, and the two sides were more alike than theirs. So by default the horn mics sit as the recordings measure: 162° apart, 1.5 m back, with the room at 0.65. 90° is a turn of `spread`.
6. **An amp that compresses as it breaks up** (L88). The drive stays before the crossover, and gains a slow sag: attack 10–30 ms, release 100–300 ms, up to 3–6 dB at full drive.
7. **Two rotors that never lock** (L7). Horn 0.77–0.8 Hz slow and 6.7 fast; drum 0.6–0.67 slow and 5.7–5.95 fast; never the same speed. The ramps stay as measured.
8. **Small things** (L98–99). Low rotor noise at fast speed, and a stop wherever the rotor happens to be.

**Cost.** 60–140 interpolated delay reads a sample: under 3% of one core (today's rotary takes 0.5%). Each path's delays and gains are set every control tick and ramped between ticks, with 4-point interpolation, so the Doppler stays smooth.

## 3. The organ: a B3's generator, not nine sines (`organ.rs`)

1. **The B3's tone balance** (H11, H16, H19).
   - A gain per key per drawbar from the manual's resistance wires: −16 to +7 dB. The 16′ and 8′ are quiet in the bass, the 2⅔′ to 1′ in the treble.
   - The generator's curve.
   - A fixed de-emphasis before the rotary, so one sine through the organ comes out +4 to +8 dB at 130 Hz and −10 to −13 dB at 6 kHz against 440 Hz.
2. **The scanner as the real one is** (H50–58).
   - A delay line of 18 sections (0.85 ms, a ~7 kHz lowpass with moving ripples).
   - A rotor at 6.87 Hz that crossfades 9 taps in 16 steps a turn: V1 nearly square at ±9 cents, V3 about ±27 cents.
   - Chorus: the dry sound at about twice the wet, keeping its highs.
3. **Leakage where a B3 leaks** (H20–24, and the M100's lines above).
   - From the wheels sharing a compartment, which are octave-related, and from the high wheels into everything, at about −40 dB.
   - Always there while a key is held.
   - The amp's sums and differences come from the drive stage (item 6 of §2), not from extra lines.
4. **Wheels as built, not ideal** (H8, H12, H13).
   - A fixed level scatter per wheel: about 0.4 dB RMS on wheels 13–48, 0.8–2.5 dB on 49–91.
   - A little amplitude wobble a shaft (16–31 Hz).
5. **Foldback at the bottom** (H25–27). On the lowest octave, the 16′ plays wheels 13–24 (8′ pitch, about 13–16 dB down). Wheels 1–12 are the pedals'.
6. **The swell pedal** (H62). A `swell` control: loudness-compensated as the real pedal is (fully closed: mids −30 dB, bass −6, treble −10). It sits after the percussion and before the rotary's amp, so closing it also tames the grit.
7. **Percussion as the circuit does it** (H39–49).
   - It skips the scanner and mutes the 1′.
   - Normal drops the drawbars 3 dB; soft is 6 dB lower with no drop; fast starts 3.5 dB louder.
   - Fast dies in about 1 s, slow in 4 s.
   - One envelope on the summed busbar, re-armed only when every key is up.
8. **The click by key speed** (H34–38).
   - The contacts close in a fixed order: on the upper manual the 1′ first, the 16′ last.
   - Spread over 1.5 mm of travel ÷ the key's speed (1–8 ms), with early and late bounces.
   - Velocity sets the key's speed: an organ's touch changes its click, never its level.
   - The click is darkened by the de-emphasis like everything else.
9. **Drawbar steps as measured** (H31): 0, −3, −6, −10.5, −15.2, −20, −26.1, −32.1 dB. Shared wheels lose 1–2 dB per extra load, so a full chord doesn't grow without end (H30, H32).

## 4. The controls
The calls and their faces stay: `organ.vintage`, `organ.custom`, `rotary`. Changes:
- `rotary` and `organ.custom` gain `distance` (the mics, 0.3–2 m) and `room` (how much of the room they hear). `spread` becomes the horn mics' angle: 162° by default, as the recordings measure (§2, item 5).
- `organ.custom` gains `swell`, the pedal, open by default. A lane can draw it.
- Velocity reaches the click (§3, item 8).
- The presets are fitted again by ear and against the recordings.

## 5. How it is checked
**Tests, from the sources (before ears):**
- A steady sine through the rotary at a fixed speed: its pitch isn't a plain sine at the rotor's rate. It has 2nd–5th harmonics, and dips of 10 dB or more at some angles (L, test 1).
- Rotor stopped, impulse in: the energy within 6 ms after the direct arrival is about 5 times the direct.
- The direct path alone swings 76–80 cents end to end. The mix swings the recordings' 42.
- Below 150 Hz, no swing; at 400–600 Hz, a few dB of level and no vibrato.
- Chorale: horn and drum never lock.
- The scanner's taps and steps, V1's and V3's depths, chorus's mix.
- Foldback, percussion's rules, the tone-balance curve, the leakage's partners.

**Against recordings:**
- the swirl measure (horn band follows ≤ 0.12, drum band near 0.18);
- the level and pitch swings and the cabinet's colour as before;
- the dry organ's long-term spectrum and faint lines against the M100's chords;
- the scanner against the M100's vibrato take.

**The owner's ears:** the listening page again, with Real, the second round and now.

## 6. What stays out
- No free recording of a B3 states its drawbars, records it from the line out, or drives it hard. The top of `drive` still follows the tube's curve.
- No measured Leslie impulse responses are free to use, so the cabinet is built from geometry and fitted.
- No source measures a real B3's leakage level, the click against the note, or percussion against a drawbar. These are fitted by ear and to the M100.

## 7. How it is built
Two tracks on branch `organ3`, each with its own worktree:
- the rotary (`rotary.rs`, §2);
- the generator (`organ.rs`, §3).

Each writes its tests first, then fits to the recordings. The lead merges them and fits the whole against the recordings and the presets. Then one check and one pull request. The contract's PACK-37 changes in a commit ahead of the code.
