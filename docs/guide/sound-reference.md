<!-- Made by `m2 docs sound-reference` from std's and music2's own packs' code: change it there, then run ci/guide.sh gen. -->
# Sound reference

**In short**
- Every instrument, effect and note effect that comes with music2, std's and the packs `@m2/…`: what each is, the id that adds it, every knob and setting, and every sound (preset) with the values it sets.
- Find the knob for softer drums, a darker pad or a longer reverb here, with its unit and range, without adding anything to a song first.
- This page is made from the code, as music2's build reads it. `m2 docs sound-reference` prints it from the `m2` you have; in music2's repo, `ci/guide.sh gen` writes it again.

## How to use it

| To | Do |
|---|---|
| add an instrument, on a track of its own | `m2 add-track <song> <id>`, such as `m2 add-track . @m2/keys:epiano` |
| add one with a sound's values | `m2 add-track <song> <sound's id>`, such as `m2 add-track . sound:std/@m2/keys:epiano/Soft` |
| add an effect after a call, or a note effect before it | `m2 add-effect <song> <call> <id>`, or a sound's id, such as `m2 add-effect . tracks/keys.ts#1 'sound:std/@m2/effects:reverb/Big hall'` (in quotes for its space). `m2 controls <song>` names the calls |
| turn a knob | `m2 set <song> <knob's id> <value>`, the value in the knob's unit. `m2 controls <song>` lists each knob's id: `tracks/keys.ts#1/1.bark` for one the call writes, `tracks/keys.ts#1/@bark` for one it leaves out, which plays its default |
| turn a choice or a switch | `m2 set` takes an option's name (`reed`), or `true` or `false` |
| change a setting | as a knob: `m2 set <song> tracks/keys.ts#1/@voices 8` |

A knob's row says its name (what the call's options and the `@<name>` of its id say), its label (what its card calls it), its unit, its default (what it plays when the call leaves it out), its range, and what it does, where the code says so. The range is what the knob shows: a value outside it still plays, unless the range says `strict`. `log` means the knob turns in ratios, as ears hear pitch and loudness. A setting is fixed while the song plays, such as how many notes can sound at once (`voices`). A sound sets only the knobs it names; the others keep their values.

## Units

| Unit | A value is |
|---|---|
| `db` | decibels: 0 leaves the level as it is, -6 is about half, -60 near silence, +6 about twice |
| `hz` | hertz, times a second: a frequency (a filter's cutoff) or a rate (a wobble's speed) |
| `seconds` | seconds: 0.01 is 10 ms |
| `semitones` | half steps: 12 is an octave |
| `unit01` | 0 to 1: none to all |
| `bipolar` | -1 to 1: left to right for a pan, less to more around 0 for the rest |
| `scalar` | a plain number: a ratio or a multiple |
| `choice` | one of its options, by name |
| `switch` | on or off: `true` or `false` |

## Instruments

| Instrument | Its id | Category | What it is |
|---|---|---|---|
| [Drum](#drum) | `@m2/drums:drum` | Drums | One 808/909 drum on every note, from its menu: kick, snare, clap, hi-hats, tom, rim, cowbell, cymbal, shaker, ride, tambourine, claves and more. |
| [FM metal](#fm-metal) | `@m2/synths:fm-metal` | Drums | Metallic FM percussion: a clangy, inharmonic hit with a zap. |
| [808 sub](#808-sub) | `@m2/synths:synth-sub` | Instruments | An 808 bass: a deep sine with a punchy drop that rings out, sliding between notes. |
| [FM bell](#fm-bell) | `@m2/synths:fm-bell` | Instruments | A glassy bell: bright, shimmering and long. |
| [FM keys](#fm-keys) | `@m2/synths:fm-keys` | Instruments | An electric piano: a warm body and a tine that barks when played hard. |
| [Lead](#lead) | `@m2/synths:synth-lead` | Instruments | A singing mono lead that slides between overlapping notes. |
| [Strings](#strings) | `@m2/synths:synth-strings` | Instruments | A string machine: soft saws through a lush ensemble chorus. |
| [Supersaw](#supersaw) | `@m2/synths:synth-supersaw` | Instruments | Seven detuned saws, bright and wide: big chords and hooks. |
| [Synth bass](#synth-bass) | `@m2/synths:synth-bass` | Instruments | A punchy mono synth bass: saw, pulse and sine, a filter that bites, glide. |
| [Synth pad](#synth-pad) | `@m2/synths:synth-pad` | Instruments | A big, slow, wide pad that swells open. |
| [Synth pluck](#synth-pluck) | `@m2/synths:synth-pluck` | Instruments | A bright, wide pluck for arps: a filter that snaps shut. |
| [Wavetable](#wavetable) | `@m2/wavetable:wavetable` | Instruments | Two oscillators that slide through tables of waveforms: from soft to bright, vowels to digital. |
| [Clavinet](#clavinet) | `@m2/keys:clav` | Keys | A vintage clavinet: a struck string through two pickups, bright and funky; mute it for the choked sound. |
| [Electric Piano](#electric-piano) | `@m2/keys:epiano` | Keys | A vintage electric piano, a struck tine (Rhodes): round when soft, barking when hard, with tremolo. |
| [Reed Piano](#reed-piano) | `@m2/keys:epiano-reed` | Keys | A vintage electric piano, a struck reed (Wurlitzer): short and reedy, growling when hard. |
| [Organ](#organ) | `@m2/keys:organ` | Organ | A tonewheel organ through its rotary speaker: nine drawbars, percussion, vibrato and chorus. No velocity, as the real one. |
| [Sampler](#sampler) | `std:sampler` | Sampler | Plays a WAV file on every note, pitched by the note: drop a WAV on its card. |
| [Clavinet, every knob](#clavinet-every-knob) | `@m2/keys:clav-custom` | Sound design | The clavinet with every knob: its decay, the key-off thunk, velocity's reach. |
| [Electric Piano, every knob](#electric-piano-every-knob) | `@m2/keys:epiano-custom` | Sound design | The electric piano with every knob: velocity's reach, the damper and its thump, the tremolo's stereo. |
| [FM synth](#fm-synth) | `@m2/synths:fm-custom` | Sound design | The FM synth with every knob: two operator pairs, feedback, envelopes. |
| [Organ, every knob](#organ-every-knob) | `@m2/keys:organ-custom` | Sound design | The tonewheel organ and its rotary speaker with every knob: leakage, the rotors' balance, ramp, brake, mics and room. |
| [Polysynth](#polysynth) | `@m2/synths:synth-custom` | Sound design | The polysynth with every knob: saws, pulses, a sub, a ladder filter, envelopes. |

### Drum

One 808/909 drum on every note, from its menu: kick, snare, clap, hi-hats, tom, rim, cowbell, cymbal, shaker, ride, tambourine, claves and more.

- Id: `@m2/drums:drum` (`m2 add-track <song> @m2/drums:drum`)
- From `@m2/drums`, in Drums. In code: `drums.drum` from `@m2/drums`.
- Takes: `notes` (notes); `cutBy` (notes, listens only, may be left out).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `drum` | sound | choice | kick | kick, kick 2, snare, snare 2, clap, hats, open hat, tom, rim, claves, cowbell, cymbal, cymbal 2, ride, ride 2, shaker, shaker 2, tambourine |  |
| `tune` | tune | semitones | 0 | -24 … 24 |  |
| `decay` | decay × | scalar | 1 | 0.1 … 10, log |  |
| `punch` | punch ± | bipolar | 0 | -1 … 1 |  |
| `drive` | drive | db | 0 | 0 … 24 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 6 |  |

Its kits, which `m2 add-kit <song> <kit>` adds: 808 kit (Kick, Snare, Clap, Hats, Open hat, Toms, Rim, Cowbell and Cymbal); 909 kit (Kick, Snare, Clap, Hats, Open hat, Toms, Rim and Cymbal); Basic kit (Kick, Snare and Hats).

### FM metal

Metallic FM percussion: a clangy, inharmonic hit with a zap.

- Id: `@m2/synths:fm-metal` (`m2 add-track <song> @m2/synths:fm-metal`)
- From `@m2/synths`, in Drums. In code: `fm.metal` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `tone` | tone | unit01 | 0.5 | 0 … 1 |  |
| `decay` | decay | seconds | 0.5 | 0.05 … 4, log |  |
| `feedback` | feedback | unit01 | 0.35 | 0 … 1 | Modulator A on itself: from a clang to a grind. |
| `drop` | drop | semitones | 7 | 0 … 36 | How far each hit drops into its note, in semitones: a zap. |
| `velSens` | vel sens | unit01 | 0.5 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 8 |  |

### 808 sub

An 808 bass: a deep sine with a punchy drop that rings out, sliding between notes.

- Id: `@m2/synths:synth-sub` (`m2 add-track <song> @m2/synths:synth-sub`)
- From `@m2/synths`, in Instruments. In code: `synth.sub` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `drop` | drop | semitones | 7 | 0 … 24 | How far each note drops into its pitch, in semitones. |
| `drive` | drive | db | 18 | 0 … 24 | Warmth: enough third harmonic that the note carries on small speakers. |
| `glide` | glide | seconds | 0.08 | 0.005 … 1, log |  |
| `attack` | attack | seconds | 0.003 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 4 | 0.1 … 10, log | How long a held note rings, to -60 dB: short for tight hits, long for slides. |
| `sustain` | sustain | unit01 | 0 | 0 … 1 |  |
| `release` | release | seconds | 0.12 | 0.001 … 10, log |  |
| `velSens` | vel sens | unit01 | 0.3 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 1 |  |

### FM bell

A glassy bell: bright, shimmering and long.

- Id: `@m2/synths:fm-bell` (`m2 add-track <song> @m2/synths:fm-bell`)
- From `@m2/synths`, in Instruments. In code: `fm.bell` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `tone` | tone | unit01 | 0.5 | 0 … 1 |  |
| `attack` | attack | seconds | 0.002 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 4 | 0.3 … 15, log |  |
| `sustain` | sustain | unit01 | 0 | 0 … 1 |  |
| `release` | release | seconds | 0.6 | 0.001 … 10, log |  |
| `velSens` | vel sens | unit01 | 0.6 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 12 |  |

### FM keys

An electric piano: a warm body and a tine that barks when played hard.

- Id: `@m2/synths:fm-keys` (`m2 add-track <song> @m2/synths:fm-keys`)
- From `@m2/synths`, in Instruments. In code: `fm.keys` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `tone` | tone | unit01 | 0.5 | 0 … 1 |  |
| `tine` | tine | unit01 | 0.35 | 0 … 1 | How much of the tine (the bell-like attack) is heard. |
| `attack` | attack | seconds | 0.002 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 3.5 | 0.2 … 12, log |  |
| `sustain` | sustain | unit01 | 0 | 0 … 1 |  |
| `release` | release | seconds | 0.35 | 0.001 … 10, log |  |
| `velSens` | vel sens | unit01 | 0.8 | 0 … 1 | Wide by default: an electric piano lives on its dynamics. |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 12 |  |

### Lead

A singing mono lead that slides between overlapping notes.

- Id: `@m2/synths:synth-lead` (`m2 add-track <song> @m2/synths:synth-lead`)
- From `@m2/synths`, in Instruments. In code: `synth.lead` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape` | shape | choice | saw | saw, square, triangle, sine |  |
| `cutoff` | cutoff | hz | 3500 | 20 … 20000, log |  |
| `resonance` | resonance | unit01 | 0.3 | 0 … 1 |  |
| `glide` | glide | seconds | 0.06 | 0.005 … 1, log |  |
| `vibrato` | vibrato | semitones | 0.15 | 0 … 2 |  |
| `drive` | drive | db | 4 | 0 … 24 |  |
| `attack` | attack | seconds | 0.004 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 0.3 | 0.001 … 10, log |  |
| `sustain` | sustain | unit01 | 0.9 | 0 … 1 |  |
| `release` | release | seconds | 0.18 | 0.001 … 10, log |  |
| `velSens` | vel sens | unit01 | 0.4 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 1 |  |

### Strings

A string machine: soft saws through a lush ensemble chorus.

- Id: `@m2/synths:synth-strings` (`m2 add-track <song> @m2/synths:synth-strings`)
- From `@m2/synths`, in Instruments. In code: `synth.strings` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape` | shape | choice | saw | saw, square, triangle, sine |  |
| `cutoff` | cutoff | hz | 4000 | 20 … 20000, log |  |
| `resonance` | resonance | unit01 | 0.1 | 0 … 1 |  |
| `attack` | attack | seconds | 0.25 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 0.5 | 0.001 … 10, log |  |
| `sustain` | sustain | unit01 | 0.9 | 0 … 1 |  |
| `release` | release | seconds | 0.7 | 0.001 … 10, log |  |
| `ensemble` | ensemble | unit01 | 0.5 | 0 … 1 | How much of the ensemble chorus is heard. |
| `velSens` | vel sens | unit01 | 0.35 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 16 |  |

### Supersaw

Seven detuned saws, bright and wide: big chords and hooks.

- Id: `@m2/synths:synth-supersaw` (`m2 add-track <song> @m2/synths:synth-supersaw`)
- From `@m2/synths`, in Instruments. In code: `synth.supersaw` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape` | shape | choice | saw | saw, square, triangle, sine |  |
| `detune` | detune | unit01 | 0.35 | 0 … 1 |  |
| `spread` | spread | unit01 | 0.85 | 0 … 1 |  |
| `cutoff` | cutoff | hz | 20000 | 20 … 20000, log |  |
| `resonance` | resonance | unit01 | 0.05 | 0 … 1 |  |
| `attack` | attack | seconds | 0.003 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 0.4 | 0.001 … 10, log |  |
| `sustain` | sustain | unit01 | 0.85 | 0 … 1 |  |
| `release` | release | seconds | 0.35 | 0.001 … 10, log |  |
| `velSens` | vel sens | unit01 | 0.4 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 8 |  |

### Synth bass

A punchy mono synth bass: saw, pulse and sine, a filter that bites, glide.

- Id: `@m2/synths:synth-bass` (`m2 add-track <song> @m2/synths:synth-bass`)
- From `@m2/synths`, in Instruments. In code: `synth.bass` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape` | shape | choice | saw | saw, square, triangle, sine |  |
| `cutoff` | cutoff | hz | 350 | 20 … 20000, log |  |
| `resonance` | resonance | unit01 | 0.3 | 0 … 1 |  |
| `bite` | bite (oct) | scalar | 3 | 0 … 6 | How far the filter opens as each note starts, in octaves above the cutoff. |
| `biteDecay` | bite decay | seconds | 0.2 | 0.02 … 2, log | How fast it closes again. |
| `glide` | glide | seconds | 0.04 | 0.005 … 1, log |  |
| `attack` | attack | seconds | 0.002 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 0.5 | 0.001 … 10, log |  |
| `sustain` | sustain | unit01 | 0.8 | 0 … 1 |  |
| `release` | release | seconds | 0.08 | 0.001 … 10, log |  |
| `velSens` | vel sens | unit01 | 0.4 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 1 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Acid | `sound:std/@m2/synths:synth-bass/Acid` | cutoff 500, bite 4.5, glide 0.08, decay 0.15, velSens 0.6 |
| Deep | `sound:std/@m2/synths:synth-bass/Deep` | cutoff 220, bite 1.5, glide 0.06, decay 0.3, velSens 0.3 |

### Synth pad

A big, slow, wide pad that swells open.

- Id: `@m2/synths:synth-pad` (`m2 add-track <song> @m2/synths:synth-pad`)
- From `@m2/synths`, in Instruments. In code: `synth.pad` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape` | shape | choice | saw | saw, square, triangle, sine |  |
| `cutoff` | cutoff | hz | 2500 | 20 … 20000, log |  |
| `resonance` | resonance | unit01 | 0.1 | 0 … 1 |  |
| `attack` | attack | seconds | 0.6 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 0.5 | 0.001 … 10, log |  |
| `sustain` | sustain | unit01 | 0.9 | 0 … 1 |  |
| `release` | release | seconds | 1.6 | 0.001 … 10, log |  |
| `spread` | spread | unit01 | 0.9 | 0 … 1 |  |
| `velSens` | vel sens | unit01 | 0.35 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 16 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Bright | `sound:std/@m2/synths:synth-pad/Bright` | cutoff 6000, attack 0.3, release 1.2, spread 1, velSens 0.35 |
| Warm | `sound:std/@m2/synths:synth-pad/Warm` | cutoff 1200, attack 0.9, release 2.2, spread 0.8, velSens 0.3 |

### Synth pluck

A bright, wide pluck for arps: a filter that snaps shut.

- Id: `@m2/synths:synth-pluck` (`m2 add-track <song> @m2/synths:synth-pluck`)
- From `@m2/synths`, in Instruments. In code: `synth.pluck` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape` | shape | choice | saw | saw, square, triangle, sine |  |
| `brightness` | brightness | hz | 4500 | 200 … 20000, log | Where the filter starts on a hard hit; it closes to an eleventh of it. |
| `attack` | attack | seconds | 0.003 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 0.45 | 0.05 … 5, log | The filter closes in 0.6 of it. |
| `sustain` | sustain | unit01 | 0 | 0 … 1 |  |
| `release` | release | seconds | 0.25 | 0.001 … 10, log |  |
| `spread` | spread | unit01 | 0.85 | 0 … 1 |  |
| `velSens` | vel sens | unit01 | 0.5 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 12 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Glass | `sound:std/@m2/synths:synth-pluck/Glass` | brightness 9000, decay 0.3, spread 0.95, velSens 0.4 |
| Soft | `sound:std/@m2/synths:synth-pluck/Soft` | brightness 1800, decay 0.6, spread 0.6, velSens 0.6 |

### Wavetable

Two oscillators that slide through tables of waveforms: from soft to bright, vowels to digital.

- Id: `@m2/wavetable:wavetable` (`m2 add-track <song> @m2/wavetable:wavetable`)
- From `@m2/wavetable`, in Instruments. In code: `wavetable` from `@m2/wavetable`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `positionA` | position A | unit01 | 0 | 0 … 1 | Where each oscillator is in its table (0 its first frame, 1 its last), its pitch and level. |
| `pitchA` | pitch A | semitones | 0 | -24 … 24 |  |
| `levelA` | level A | unit01 | 1 | 0 … 1 |  |
| `positionB` | position B | unit01 | 0 | 0 … 1 |  |
| `pitchB` | pitch B | semitones | 0 | -24 … 24 |  |
| `levelB` | level B | unit01 | 0 | 0 … 1 |  |
| `filter` | filter | choice | lowpass | lowpass, bandpass, highpass, notch | The filter, and how far its envelope opens it, in octaves. |
| `cutoff` | cutoff | hz | 8000 | 20 … 20000, log |  |
| `q` | q | scalar | 0.7 | 0.5 … 12, log |  |
| `keytrack` | keytrack | unit01 | 0 | 0 … 1 |  |
| `filterEnv` | filter env (oct) | scalar | 0 | -4 … 8 |  |
| `filterAttack` | filter attack | seconds | 0.005 | 0.001 … 10, log |  |
| `filterDecay` | filter decay | seconds | 0.3 | 0.001 … 10, log |  |
| `filterSustain` | filter sustain | unit01 | 0 | 0 … 1 |  |
| `filterRelease` | filter release | seconds | 0.3 | 0.001 … 10, log |  |
| `attack` | attack | seconds | 0.005 | 0.001 … 10, log | The amp envelope. |
| `decay` | decay | seconds | 0.5 | 0.001 … 10, log |  |
| `sustain` | sustain | unit01 | 0.8 | 0 … 1 |  |
| `release` | release | seconds | 0.3 | 0.001 … 10, log |  |
| `lfoRate` | lfo rate | hz | 2 | 0.05 … 20, log | The LFO: how fast, how far it moves both positions (each way), and the cutoff (octaves each way). |
| `lfoPosition` | lfo to position | unit01 | 0 | 0 … 1 |  |
| `lfoCutoff` | lfo to cutoff (oct) | scalar | 0 | 0 … 4 |  |
| `detune` | detune | semitones | 0.1 | 0 … 1 | Unison: how far apart its outer voices are, and how wide they spread. |
| `spread` | spread | unit01 | 0.5 | 0 … 1 |  |
| `glide` | glide (mono) | seconds | 0.05 | 0.005 … 1, log | Logarithmic, so the useful slides (20 to 150 ms) take up the middle of the knob. |
| `velSens` | vel sens | unit01 | 0.5 | 0 … 1 |  |
| `level` | level | db | 0 | -24 … 12 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `tableA` | choice | basic | basic, pulse, vowels, harmonics, digital |
| `fileA` | asset | none (left out) |  |
| `tableB` | choice | basic | basic, pulse, vowels, harmonics, digital |
| `fileB` | asset | none (left out) |  |
| `unison` | int | 1 |  |
| `voices` | int | 8 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Round bass | `sound:std/@m2/wavetable:wavetable/Round bass` | positionA 0.67, positionB 0, pitchB -12, levelB 0.7, cutoff 600, q 1.5, keytrack 0.5, filterEnv 3, filterDecay 0.25, filterSustain 0.1, attack 0.002, decay 0.3, sustain 0.8, release 0.12 |
| Sharp lead | `sound:std/@m2/wavetable:wavetable/Sharp lead` | positionA 0.85, positionB 0.67, pitchB 0.08, levelB 0.5, cutoff 3000, q 2, keytrack 0.6, filterEnv 2, filterDecay 0.3, filterSustain 0.4, attack 0.004, release 0.2, lfoRate 5.5, lfoPosition 0.05, velSens 0.4 |
| Short pluck | `sound:std/@m2/wavetable:wavetable/Short pluck` | positionA 0.4, positionB 1, pitchB 12, levelB 0.4, cutoff 900, q 1.2, filterEnv 4, filterDecay 0.18, filterSustain 0, attack 0.001, decay 0.35, sustain 0, release 0.3, velSens 0.6 |
| Slow pad | `sound:std/@m2/wavetable:wavetable/Slow pad` | positionA 0.5, levelA 0.8, positionB 0.6, pitchB 0.12, levelB 0.6, cutoff 2500, filterEnv 1.5, filterAttack 1.2, filterSustain 0.5, filterRelease 1.8, attack 0.8, decay 1, sustain 0.9, release 1.8, lfoRate 0.2, lfoPosition 0.25, lfoCutoff 0.5, velSens 0.35 |

### Clavinet

A vintage clavinet: a struck string through two pickups, bright and funky; mute it for the choked sound.

- Id: `@m2/keys:clav` (`m2 add-track <song> @m2/keys:clav`)
- From `@m2/keys`, in Keys. In code: `clav.vintage` from `@m2/keys`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `pickup` | pickup | choice | both | neck, bridge, both, out of phase |  |
| `mute` | mute | unit01 | 0 | 0 … 1 |  |
| `brightness` | brightness | unit01 | 0.6 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 12 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Funk | `sound:std/@m2/keys:clav/Funk` | mute 0.2, brightness 0.9 |
| Muted | `sound:std/@m2/keys:clav/Muted` | mute 0.8, brightness 0.4 |

### Electric Piano

A vintage electric piano, a struck tine (Rhodes): round when soft, barking when hard, with tremolo.

- Id: `@m2/keys:epiano` (`m2 add-track <song> @m2/keys:epiano`)
- From `@m2/keys`, in Keys. In code: `epiano.vintage` from `@m2/keys`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `model` | model | choice | tine | tine, reed |  |
| `bark` | bark | unit01 | 0.5 | 0 … 1 |  |
| `bell` | bell | unit01 | 0.5 | 0 … 1 |  |
| `decay` | decay | seconds | 19 | 0.5 … 40, log | The time a note takes to die away at middle C: longer low, shorter high. |
| `tone` | tone | unit01 | 0.5 | 0 … 1 | The amp's treble. |
| `rate` | tremolo rate | hz | 4.5 | 1 … 10, log | The tremolo: how often it moves and how far (0 is none). |
| `depth` | tremolo depth | unit01 | 0 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 16 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Bark | `sound:std/@m2/keys:epiano/Bark` | bark 0.9, bell 0.6, decay 17, tone 0.6, depth 0 |
| Classic | `sound:std/@m2/keys:epiano/Classic` | bark 0.5, bell 0.5, decay 19, tone 0.5, depth 0 |
| Soft | `sound:std/@m2/keys:epiano/Soft` | bark 0.15, bell 0.25, decay 21, tone 0.35, depth 0 |
| Suitcase | `sound:std/@m2/keys:epiano/Suitcase` | bark 0.45, bell 0.5, decay 19, tone 0.45, rate 4, depth 0.6 |

### Reed Piano

A vintage electric piano, a struck reed (Wurlitzer): short and reedy, growling when hard.

- Id: `@m2/keys:epiano-reed` (`m2 add-track <song> @m2/keys:epiano-reed`)
- From `@m2/keys`, in Keys. In code: `epiano.reed` from `@m2/keys`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `model` | model | choice | reed | tine, reed |  |
| `bark` | bark | unit01 | 0.5 | 0 … 1 |  |
| `bell` | bell | unit01 | 0.5 | 0 … 1 |  |
| `decay` | decay | seconds | 19 | 0.5 … 40, log | The time a note takes to die away at middle C: longer low, shorter high. |
| `tone` | tone | unit01 | 0.5 | 0 … 1 | The amp's treble. |
| `rate` | tremolo rate | hz | 6 | 1 … 10, log | The tremolo: how often it moves and how far (0 is none). |
| `depth` | tremolo depth | unit01 | 0 | 0 … 1 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 16 |  |

### Organ

A tonewheel organ through its rotary speaker: nine drawbars, percussion, vibrato and chorus. No velocity, as the real one.

- Id: `@m2/keys:organ` (`m2 add-track <song> @m2/keys:organ`)
- From `@m2/keys`, in Organ. In code: `organ.vintage` from `@m2/keys`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `d16` | 16′ | scalar | 8 | 0 … 8 |  |
| `d5` | 5⅓′ | scalar | 8 | 0 … 8 |  |
| `d8` | 8′ | scalar | 8 | 0 … 8 |  |
| `d4` | 4′ | scalar | 0 | 0 … 8 |  |
| `d3` | 2⅔′ | scalar | 0 | 0 … 8 |  |
| `d2` | 2′ | scalar | 0 | 0 … 8 |  |
| `d1_6` | 1⅗′ | scalar | 0 | 0 … 8 |  |
| `d1_3` | 1⅓′ | scalar | 0 | 0 … 8 |  |
| `d1` | 1′ | scalar | 0 | 0 … 8 |  |
| `percussion` | percussion | unit01 | 1 | 0 … 1 | The percussion: a ping of the 2nd or 3rd harmonic as a key goes down with no other held. |
| `harmonic` | harmonic | choice | third | second, third |  |
| `decay` | decay | choice | fast | fast, slow |  |
| `vibrato` | vibrato | choice | C3 | off, V1, V2, V3, C1, C2, C3 | The scanner: vibrato V1 to V3, or chorus C1 to C3 (the vibrato mixed with the sound). |
| `click` | key click | unit01 | 0.5 | 0 … 1 |  |
| `drive` | drive | unit01 | 0 | 0 … 1 | How hard the organ drives its rotary's tube amp: 0 an organ played at its usual level (a real Leslie's own little grit), 1 driven hard. |
| `speed` | rotor speed | unit01 | 0 | 0 … 1 | The rotary speaker's speed: 0 slow (chorale), 1 fast (tremolo). |

| Sound | Its id | What it sets |
|---|---|---|
| Ballad | `sound:std/@m2/keys:organ/Ballad` | d16 0, d5 0, d8 8, d4 7, d3 4, d2 0, d1_6 0, d1_3 0, d1 0, percussion 0, click 0.2, drive 0, speed 0 |
| Gospel | `sound:std/@m2/keys:organ/Gospel` | d16 8, d5 8, d8 8, d4 8, d3 8, d2 8, d1_6 8, d1_3 8, d1 8, percussion 0, click 0.5, drive 0.3, speed 1 |
| Jazz | `sound:std/@m2/keys:organ/Jazz` | d16 8, d5 8, d8 8, d4 0, d3 0, d2 0, d1_6 0, d1_3 0, d1 0, percussion 1, click 0.6, drive 0.1, speed 0 |
| Rock | `sound:std/@m2/keys:organ/Rock` | d16 8, d5 8, d8 8, d4 8, d3 0, d2 0, d1_6 0, d1_3 0, d1 0, percussion 0, click 0.5, drive 0.65, speed 1 |

### Sampler

Plays a WAV file on every note, pitched by the note: drop a WAV on its card.

- Id: `std:sampler` (`m2 add-track <song> std:sampler`)
- From `std`, in Sampler. In code: `sampler` from `std/sampler`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `tune` | tune | semitones | 0 | -24 … 24 | How far every file is moved from its own pitch, by playing it faster or slower. |
| `level` | level | db | 0 | -24 … 12 | How loud it plays. |
| `attack` | attack | seconds | 0 | 0 … 2 | How long each note takes to fade in. |
| `release` | release | seconds | 0.05 | 0 … 5 | How long a note takes to fade out once it ends, in `gate` mode. |
| `velocity` | velocity | unit01 | 1 | 0 … 1 | How much a softly struck note plays quieter: 1 follows it all the way, 0 not at all. |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `sample` | asset | none (left out) |  |
| `root` | int | 60 |  |
| `zones` | keymap | {} |  |
| `regions` | regions | [] |  |
| `mode` | choice | oneshot | oneshot, gate |
| `voices` | int | 8 |  |
| `turns` | choice | lane | lane, key |

### Clavinet, every knob

The clavinet with every knob: its decay, the key-off thunk, velocity's reach.

- Id: `@m2/keys:clav-custom` (`m2 add-track <song> @m2/keys:clav-custom`)
- From `@m2/keys`, in Sound design. In code: `clav.custom` from `@m2/keys`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `pickup` | pickup | choice | both | neck, bridge, both, out of phase |  |
| `mute` | mute | unit01 | 0 | 0 … 1 |  |
| `brightness` | brightness | unit01 | 0.6 | 0 … 1 |  |
| `decay` | decay | seconds | 25 | 0.3 … 40, log | How long a note rings at middle C, held, unmuted: a D6's open string rings long (25 s). |
| `thunk` | thunk | unit01 | 0.5 | 0 … 1 |  |
| `velSens` | vel sens | unit01 | 0.8 | 0 … 1 |  |
| `level` | level | db | 0 | -24 … 12 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 12 |  |

### Electric Piano, every knob

The electric piano with every knob: velocity's reach, the damper and its thump, the tremolo's stereo.

- Id: `@m2/keys:epiano-custom` (`m2 add-track <song> @m2/keys:epiano-custom`)
- From `@m2/keys`, in Sound design. In code: `epiano.custom` from `@m2/keys`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `model` | model | choice | tine | tine, reed |  |
| `bark` | bark | unit01 | 0.5 | 0 … 1 |  |
| `bell` | bell | unit01 | 0.5 | 0 … 1 |  |
| `decay` | decay | seconds | 19 | 0.5 … 40, log | The time a note takes to die away at middle C: longer low, shorter high. |
| `tone` | tone | unit01 | 0.5 | 0 … 1 | The amp's treble. |
| `rate` | tremolo rate | hz | 4.5 | 1 … 10, log | The tremolo: how often it moves and how far (0 is none). |
| `depth` | tremolo depth | unit01 | 0 | 0 … 1 |  |
| `velSens` | vel sens | unit01 | 0.8 | 0 … 1 | How much velocity changes it: at 0 every note plays as a hard one. |
| `damper` | damper | seconds | 0.12 | 0.03 … 1, log | The damper: how fast a note stops when let go, and its thump. |
| `thump` | thump | unit01 | 0.5 | 0 … 1 |  |
| `stereo` | stereo | switch | true | true, false |  |
| `level` | level | db | 0 | -24 … 12 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 16 |  |

### FM synth

The FM synth with every knob: two operator pairs, feedback, envelopes.

- Id: `@m2/synths:fm-custom` (`m2 add-track <song> @m2/synths:fm-custom`)
- From `@m2/synths`, in Sound design. In code: `fm.custom` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `carrierA` | carrier A | scalar | 1 | 0.5 … 16, log | Pair A: the carrier's and the modulator's frequency ratios to the note, how far the modulator bends the carrier as the note starts (the FM index), and how long that brightness takes to mellow. |
| `modulatorA` | modulator A | scalar | 1 | 0.5 … 16, log |  |
| `amountA` | amount A | scalar | 1.5 | 0 … 8 |  |
| `brightDecayA` | bright decay A | seconds | 1 | 0.001 … 10, log |  |
| `carrierB` | carrier B | scalar | 1 | 0.5 … 16, log | Pair B, the same, and how much of it is heard. |
| `modulatorB` | modulator B | scalar | 14 | 0.5 … 32, log |  |
| `amountB` | amount B | scalar | 0.8 | 0 … 8 |  |
| `brightDecayB` | bright decay B | seconds | 0.1 | 0.001 … 10, log |  |
| `mixB` | mix B | unit01 | 0.35 | 0 … 1 |  |
| `feedback` | feedback | unit01 | 0 | 0 … 1 | Modulator A's feedback (toward a saw), pair B's detune and the brightness. |
| `detune` | detune (cents) | scalar | 0 | 0 … 20 |  |
| `tone` | tone | unit01 | 0.5 | 0 … 1 |  |
| `attack` | attack | seconds | 0.002 | 0.001 … 10, log |  |
| `decay` | decay | seconds | 3 | 0.01 … 30, log |  |
| `sustain` | sustain | unit01 | 0 | 0 … 1 |  |
| `release` | release | seconds | 0.4 | 0.001 … 10, log |  |
| `drop` | drop | semitones | 0 | 0 … 48 | A drop into each note, for zaps and metal hits. |
| `dropTime` | drop time | seconds | 0.04 | 0.005 … 1, log |  |
| `velSens` | vel sens | unit01 | 0.7 | 0 … 1 | How much velocity changes the level and the brightness. |
| `level` | level | db | 0 | -24 … 12 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 12 |  |

### Organ, every knob

The tonewheel organ and its rotary speaker with every knob: leakage, the rotors' balance, ramp, brake, mics and room.

- Id: `@m2/keys:organ-custom` (`m2 add-track <song> @m2/keys:organ-custom`)
- From `@m2/keys`, in Sound design. In code: `organ.custom` from `@m2/keys`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `d16` | 16′ | scalar | 8 | 0 … 8 |  |
| `d5` | 5⅓′ | scalar | 8 | 0 … 8 |  |
| `d8` | 8′ | scalar | 8 | 0 … 8 |  |
| `d4` | 4′ | scalar | 0 | 0 … 8 |  |
| `d3` | 2⅔′ | scalar | 0 | 0 … 8 |  |
| `d2` | 2′ | scalar | 0 | 0 … 8 |  |
| `d1_6` | 1⅗′ | scalar | 0 | 0 … 8 |  |
| `d1_3` | 1⅓′ | scalar | 0 | 0 … 8 |  |
| `d1` | 1′ | scalar | 0 | 0 … 8 |  |
| `percussion` | percussion | unit01 | 1 | 0 … 1 | The percussion: a ping of the 2nd or 3rd harmonic as a key goes down with no other held. |
| `harmonic` | harmonic | choice | third | second, third |  |
| `decay` | decay | choice | fast | fast, slow |  |
| `vibrato` | vibrato | choice | C3 | off, V1, V2, V3, C1, C2, C3 | The scanner: vibrato V1 to V3, or chorus C1 to C3 (the vibrato mixed with the sound). |
| `click` | key click | unit01 | 0.5 | 0 … 1 |  |
| `drive` | drive | unit01 | 0 | 0 … 1 | How hard the organ drives its rotary's tube amp: 0 an organ played at its usual level (a real Leslie's own little grit), 1 driven hard. |
| `speed` | rotor speed | unit01 | 0 | 0 … 1 | The rotary speaker's speed: 0 slow (chorale), 1 fast (tremolo). |
| `leak` | leak | unit01 | 0.3 | 0 … 1 | A real tone generator's leakage: the wheels that share a compartment and the high wheels, 0.3 a real B3's. |
| `swell` | swell pedal | unit01 | 1 | 0 … 1 | The swell (expression) pedal: 1 open, 0 closed. |
| `balance` | balance | bipolar | 0 | -1 … 1 | The rotary: horn (1) or drum (−1) alone, or both (0); how slowly the rotors change speed (1 is a real one's); how far apart its two horn mics are, how far back (m), how much of the room they hear (by default as recordings of a real one were made: 162°, 1.5 m, 0.65); the brake stops the rotors where they are. |
| `ramp` | ramp | scalar | 1 | 0.25 … 4, log |  |
| `spread` | mic spread | unit01 | 0.9 | 0 … 1 |  |
| `distance` | mic distance | scalar | 1.5 | 0.3 … 2 |  |
| `room` | room | unit01 | 0.65 | 0 … 1 |  |
| `brake` | brake | switch | false | true, false |  |
| `level` | level | db | 0 | -24 … 12 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `rotor` | bool | true |  |

### Polysynth

The polysynth with every knob: saws, pulses, a sub, a ladder filter, envelopes.

- Id: `@m2/synths:synth-custom` (`m2 add-track <song> @m2/synths:synth-custom`)
- From `@m2/synths`, in Sound design. In code: `synth.custom` from `@m2/synths`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape` | shape | choice | saw | saw, square, triangle, sine | Oscillators: the stack's wave and how much of it, pulse (and its width), sub sine and noise. |
| `saw` | saw level | unit01 | 1 | 0 … 1 |  |
| `square` | pulse level | unit01 | 0 | 0 … 1 |  |
| `width` | pulse width | unit01 | 0.5 | 0.05 … 0.95 |  |
| `sub` | sub | unit01 | 0 | 0 … 1 |  |
| `noise` | noise | unit01 | 0 | 0 … 1 |  |
| `detune` | detune | unit01 | 0.2 | 0 … 1 | The unison stack: how far apart its voices are, and how wide they spread. |
| `spread` | spread | unit01 | 0.5 | 0 … 1 |  |
| `cutoff` | cutoff | hz | 8000 | 20 … 20000, log | The filter, and how far its envelope opens it, in octaves. |
| `resonance` | resonance | unit01 | 0.1 | 0 … 1 |  |
| `keytrack` | keytrack | unit01 | 0.5 | 0 … 1 |  |
| `filterEnv` | filter env (oct) | scalar | 0 | -4 … 8 |  |
| `filterAttack` | filter attack | seconds | 0.002 | 0.001 … 10, log |  |
| `filterDecay` | filter decay | seconds | 0.3 | 0.001 … 10, log |  |
| `filterSustain` | filter sustain | unit01 | 0 | 0 … 1 |  |
| `attack` | attack | seconds | 0.003 | 0.001 … 10, log | The amp envelope. |
| `decay` | decay | seconds | 0.5 | 0.001 … 10, log |  |
| `sustain` | sustain | unit01 | 0.8 | 0 … 1 |  |
| `release` | release | seconds | 0.3 | 0.001 … 10, log |  |
| `drive` | drive | db | 0 | 0 … 24 |  |
| `vibrato` | vibrato | semitones | 0 | 0 … 2 | Pitch: a vibrato that fades in, a drop into each note, and with `voices: 1` a slide between overlapping notes. |
| `drop` | drop | semitones | 0 | 0 … 48 |  |
| `dropTime` | drop time | seconds | 0.04 | 0.005 … 1, log |  |
| `glide` | glide (mono) | seconds | 0.05 | 0.005 … 1, log |  |
| `velSens` | vel sens | unit01 | 0.5 | 0 … 1 | How much velocity changes the level and the filter envelope. |
| `level` | level | db | 0 | -24 … 12 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `voices` | int | 8 |  |
| `unison` | int | 1 |  |
| `subOctave` | int | -1 |  |
| `seed` | number | 1 |  |

## Effects

| Effect | Its id | Category | What it is |
|---|---|---|---|
| [Delay](#delay) | `@m2/effects:delay` | Delay & Reverb | Echoes that repeat and fade away. |
| [Grains](#grains) | `@m2/effects:grains` | Delay & Reverb | Breaks the sound into tiny pieces, to smear or stretch it. |
| [Reverb](#reverb) | `@m2/effects:reverb` | Delay & Reverb | Space: the sound of a room or a hall around it. |
| [Bitcrush](#bitcrush) | `@m2/effects:bitcrush` | Distortion | Lo-fi digital crunch, like an old sampler. |
| [Drive](#drive) | `@m2/effects:drive` | Distortion | Warm saturation, from gentle grit to crunch. |
| [Clipper](#clipper) | `@m2/effects:clip` | Dynamics | Louder without going over: push the gain, and every peak is cut flat at the ceiling. |
| [Compress](#compress) | `std:compress` | Dynamics | Evens out loud and quiet moments so the sound sits steady. |
| [De-esser](#de-esser) | `@m2/mixing:deesser` | Dynamics | Tames harsh S sounds in a voice: turns down only the band they sit in. |
| [Duck](#duck) | `std:duck` | Dynamics | Turns the sound down while another track plays: pick it in Listens to. |
| [Gate](#gate) | `@m2/mixing:gate` | Dynamics | Silences a track between its sounds. |
| [Limit](#limit) | `std:limit` | Dynamics | Stops peaks from clipping. |
| [Multiband compressor](#multiband-compressor) | `@m2/mixing:multiband` | Dynamics | Compresses the lows, mids and highs each on its own. |
| [Pump](#pump) | `@m2/mixing:pump` | Dynamics | Makes the sound dip on every beat and swell back, in time with the song. |
| [Transient shaper](#transient-shaper) | `@m2/mixing:transient` | Dynamics | Makes each hit punchier or softer, and its tail longer or shorter. |
| [EQ3](#eq3) | `std:eq3` | EQ | Bass, middle and treble, each up or down in dB. |
| [Parametric EQ](#parametric-eq) | `@m2/mixing:eq` | EQ | Eight bands to shape the tone: cut the lows or highs, or turn any part up or down. |
| [Bandpass](#bandpass) | `std:bandpass` | Filter | Keeps only a band around the cutoff, like a telephone. |
| [Highpass](#highpass) | `std:highpass` | Filter | Thinner: removes the lows below the cutoff. |
| [Lowpass](#lowpass) | `std:lowpass` | Filter | Darker: removes the highs above the cutoff. |
| [Notch](#notch) | `std:notch` | Filter | Cuts a narrow band out around the cutoff. |
| [Chorus](#chorus) | `@m2/effects:chorus` | Modulation | Thicker and wider, with a gentle shimmer. |
| [Flanger](#flanger) | `@m2/effects:flanger` | Modulation | A jet-plane whoosh: a copy of the sound sweeps against it. |
| [Phaser](#phaser) | `@m2/effects:phaser` | Modulation | A swirling, sweeping whoosh. |
| [Rotary](#rotary) | `@m2/keys:rotary` | Modulation | A rotating speaker: a horn and a drum spinning slow or fast, the organ's swirl. |
| [Tremolo](#tremolo) | `@m2/effects:tremolo` | Modulation | Pulses the volume up and down. |
| [Gain](#gain) | `std:gain` | Utility | Volume: louder or quieter, in dB. |
| [Pan](#pan) | `std:pan` | Utility | Places a mono sound left or right. |
| [Widen](#widen) | `@m2/effects:widen` | Utility | Makes the stereo image wider, or narrower toward mono. |
| [Tune](#tune) | `@m2/vocals:tune` | Voice | Moves each sung note onto the song's key: Glide 0 steps like a robot, more slides naturally. |
| [Vocoder](#vocoder) | `@m2/vocals:vocoder` | Voice | Makes this sound talk: it takes the shape of the voice you pick in Talks with. |
| [Voice changer](#voice-changer) | `@m2/vocals:voice-changer` | Voice | Pitch moves the notes, Formant the colour: both down for a deep voice, both up for a chipmunk. |

### Delay

Echoes that repeat and fade away.

- Id: `@m2/effects:delay` (`m2 add-effect <song> <call> @m2/effects:delay`)
- From `@m2/effects`, in Delay & Reverb. In code: `delay` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `time` | time | seconds | 0.25 | 0.001 … 2, log |  |
| `feedback` | feedback | unit01 | 0.3 | 0 … 0.95 |  |
| `mix` | mix | unit01 | 0.3 | 0 … 1 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Long echoes | `sound:std/@m2/effects:delay/Long echoes` | time 0.5, feedback 0.55, mix 0.3 |
| Slapback | `sound:std/@m2/effects:delay/Slapback` | time 0.09, feedback 0.1, mix 0.25 |

### Grains

Breaks the sound into tiny pieces, to smear or stretch it.

- Id: `@m2/effects:grains` (`m2 add-effect <song> <call> @m2/effects:grains`)
- From `@m2/effects`, in Delay & Reverb. In code: `grains` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `size` | size | seconds | 0.1 | 0.01 … 0.5, log |  |
| `density` | density | hz | 20 | 1 … 50, log |  |
| `spread` | spread | seconds | 0.3 | 0 … 2 |  |
| `pitch` | pitch | semitones | 0 | -12 … 12 |  |
| `mix` | mix | unit01 | 0.5 | 0 … 1 |  |

### Reverb

Space: the sound of a room or a hall around it.

- Id: `@m2/effects:reverb` (`m2 add-effect <song> <call> @m2/effects:reverb`)
- From `@m2/effects`, in Delay & Reverb. In code: `reverb` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `size` | size | unit01 | 0.6 | 0 … 1 |  |
| `damping` | damping | unit01 | 0.5 | 0 … 1 |  |
| `mix` | mix | unit01 | 0.25 | 0 … 1 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Big hall | `sound:std/@m2/effects:reverb/Big hall` | size 0.9, damping 0.35, mix 0.35 |
| Small room | `sound:std/@m2/effects:reverb/Small room` | size 0.3, damping 0.6, mix 0.2 |

### Bitcrush

Lo-fi digital crunch, like an old sampler.

- Id: `@m2/effects:bitcrush` (`m2 add-effect <song> <call> @m2/effects:bitcrush`)
- From `@m2/effects`, in Distortion. In code: `bitcrush` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `bits` | bits | scalar | 8 | 1 … 16 |  |
| `rate` | rate | hz | 12000 | 100 … 48000, log |  |
| `mix` | mix | unit01 | 1 | 0 … 1 |  |

### Drive

Warm saturation, from gentle grit to crunch.

- Id: `@m2/effects:drive` (`m2 add-effect <song> <call> @m2/effects:drive`)
- From `@m2/effects`, in Distortion. In code: `drive` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `amount` | amount | db | 6 | 0 … 36 |  |

### Clipper

Louder without going over: push the gain, and every peak is cut flat at the ceiling.

- Id: `@m2/effects:clip` (`m2 add-effect <song> <call> @m2/effects:clip`)
- From `@m2/effects`, in Dynamics. In code: `clip` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `gain` | gain | db | 0 | 0 … 24 |  |
| `ceiling` | ceiling | db | -0.3 | -24 … 0 |  |

### Compress

Evens out loud and quiet moments so the sound sits steady.

- Id: `std:compress` (`m2 add-effect <song> <call> std:compress`)
- From `std`, in Dynamics. In code: `compress` from `std/fx`.
- Takes: `in` (audio); `key` (audio, listens only, may be left out).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `threshold` | threshold | db | -18 | -60 … 0 |  |
| `ratio` | ratio | scalar | 3 | 1 … 20, log |  |
| `attack` | attack | seconds | 0.01 | 0.0001 … 1, log |  |
| `release` | release | seconds | 0.15 | 0.001 … 5, log |  |
| `makeup` | makeup | db | 0 | 0 … 24 |  |

### De-esser

Tames harsh S sounds in a voice: turns down only the band they sit in.

- Id: `@m2/mixing:deesser` (`m2 add-effect <song> <call> @m2/mixing:deesser`)
- From `@m2/mixing`, in Dynamics. In code: `deesser` from `@m2/mixing`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `freq` | Frequency | hz | 6000 | 2000 … 16000, log |  |
| `threshold` | threshold | db | -30 | -60 … 0 |  |
| `amount` | amount | db | 6 | 0 … 24 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Bright voice | `sound:std/@m2/mixing:deesser/Bright voice` | freq 7500, threshold -32, amount 8 |
| Deep voice | `sound:std/@m2/mixing:deesser/Deep voice` | freq 5000, threshold -30, amount 6 |

### Duck

Turns the sound down while another track plays: pick it in Listens to.

- Id: `std:duck` (`m2 add-effect <song> <call> std:duck`)
- From `std`, in Dynamics. In code: `duck` from `std/fx`.
- Takes: `in` (audio); `side` (a control, listens only, may be left out).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `depth` | depth | db | -8 | -60 … 0 |  |

### Gate

Silences a track between its sounds.

- Id: `@m2/mixing:gate` (`m2 add-effect <song> <call> @m2/mixing:gate`)
- From `@m2/mixing`, in Dynamics. In code: `gate` from `@m2/mixing`.
- Takes: `in` (audio); `key` (audio, listens only, may be left out).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `threshold` | threshold | db | -40 | -80 … 0 |  |
| `attack` | attack | seconds | 0.001 | 0.0001 … 0.1, log |  |
| `hold` | hold | seconds | 0.05 | 0 … 0.5 |  |
| `release` | release | seconds | 0.1 | 0.005 … 2, log |  |
| `range` | range | db | -80 | -80 … 0 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Gentle | `sound:std/@m2/mixing:gate/Gentle` | threshold -45, attack 0.005, hold 0.1, release 0.3, range -20 |
| Tight drums | `sound:std/@m2/mixing:gate/Tight drums` | threshold -30, attack 0.0005, hold 0.03, release 0.06, range -80 |

### Limit

Stops peaks from clipping.

- Id: `std:limit` (`m2 add-effect <song> <call> std:limit`)
- From `std`, in Dynamics. In code: `limit` from `std/fx`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `ceiling` | ceiling | db | -1 | -24 … 0 |  |

### Multiband compressor

Compresses the lows, mids and highs each on its own.

- Id: `@m2/mixing:multiband` (`m2 add-effect <song> <call> @m2/mixing:multiband`)
- From `@m2/mixing`, in Dynamics. In code: `multiband` from `@m2/mixing`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `lowMid` | Low to mid | hz | 200 | 40 … 2000, log |  |
| `midHigh` | Mid to high | hz | 2500 | 500 … 16000, log |  |
| `lowThreshold` | Low threshold | db | -18 | -60 … 0 |  |
| `lowRatio` | Low ratio | scalar | 2 | 1 … 20, log |  |
| `lowAttack` | Low attack | seconds | 0.02 | 0.0001 … 1, log |  |
| `lowRelease` | Low release | seconds | 0.2 | 0.005 … 5, log |  |
| `lowGain` | Low gain | db | 0 | -24 … 24 |  |
| `midThreshold` | Mid threshold | db | -18 | -60 … 0 |  |
| `midRatio` | Mid ratio | scalar | 2 | 1 … 20, log |  |
| `midAttack` | Mid attack | seconds | 0.01 | 0.0001 … 1, log |  |
| `midRelease` | Mid release | seconds | 0.15 | 0.005 … 5, log |  |
| `midGain` | Mid gain | db | 0 | -24 … 24 |  |
| `highThreshold` | High threshold | db | -18 | -60 … 0 |  |
| `highRatio` | High ratio | scalar | 2 | 1 … 20, log |  |
| `highAttack` | High attack | seconds | 0.005 | 0.0001 … 1, log |  |
| `highRelease` | High release | seconds | 0.1 | 0.005 … 5, log |  |
| `highGain` | High gain | db | 0 | -24 … 24 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Gentle glue | `sound:std/@m2/mixing:multiband/Gentle glue` | lowThreshold -24, lowRatio 1.5, midThreshold -24, midRatio 1.5, highThreshold -24, highRatio 1.5 |
| Tame the lows | `sound:std/@m2/mixing:multiband/Tame the lows` | lowMid 150, lowThreshold -30, lowRatio 4, midRatio 1, highRatio 1 |

### Pump

Makes the sound dip on every beat and swell back, in time with the song.

- Id: `@m2/mixing:pump` (`m2 add-effect <song> <call> @m2/mixing:pump`)
- From `@m2/mixing`, in Dynamics. In code: `pump` from `@m2/mixing`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `depth` | depth | db | -8 | -24 … 0 |  |
| `shape` | shape | unit01 | 0.5 | 0 … 1 | Read every sample (a blend), so a step would click. |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `rate` | choice | 1/4 | 1/2, 1/4, 1/8, 1/16 |

### Transient shaper

Makes each hit punchier or softer, and its tail longer or shorter.

- Id: `@m2/mixing:transient` (`m2 add-effect <song> <call> @m2/mixing:transient`)
- From `@m2/mixing`, in Dynamics. In code: `transient` from `@m2/mixing`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `attack` | attack | db | 0 | -24 … 24 |  |
| `sustain` | sustain | db | 0 | -24 … 24 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Punchy drums | `sound:std/@m2/mixing:transient/Punchy drums` | attack 9, sustain -3 |
| Softer hits | `sound:std/@m2/mixing:transient/Softer hits` | attack -9, sustain 3 |

### EQ3

Bass, middle and treble, each up or down in dB.

- Id: `std:eq3` (`m2 add-effect <song> <call> std:eq3`)
- From `std`, in EQ. In code: `eq3` from `std/fx`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `low` | low | db | 0 | -60 … 24 |  |
| `mid` | mid | db | 0 | -60 … 24 |  |
| `high` | high | db | 0 | -60 … 24 |  |
| `lowFreq` | low frequency | hz | 200 | 20 … 20000, log |  |
| `midFreq` | mid frequency | hz | 1000 | 20 … 20000, log |  |
| `highFreq` | high frequency | hz | 4000 | 20 … 20000, log |  |

### Parametric EQ

Eight bands to shape the tone: cut the lows or highs, or turn any part up or down.

- Id: `@m2/mixing:eq` (`m2 add-effect <song> <call> @m2/mixing:eq`)
- From `@m2/mixing`, in EQ. In code: `eq` from `@m2/mixing`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape1` | Shape 1 | choice | low cut | low cut, low shelf, bell, high shelf, high cut |  |
| `freq1` | Frequency 1 | hz | 30 | 20 … 20000, log |  |
| `gain1` | Gain 1 | db | 0 | -24 … 24 |  |
| `q1` | Q 1 | scalar | 0.71 | 0.1 … 18, log |  |
| `on1` | On 1 | switch | false | true, false |  |
| `shape2` | Shape 2 | choice | low shelf | low cut, low shelf, bell, high shelf, high cut |  |
| `freq2` | Frequency 2 | hz | 100 | 20 … 20000, log |  |
| `gain2` | Gain 2 | db | 0 | -24 … 24 |  |
| `q2` | Q 2 | scalar | 0.71 | 0.1 … 18, log |  |
| `on2` | On 2 | switch | true | true, false |  |
| `shape3` | Shape 3 | choice | bell | low cut, low shelf, bell, high shelf, high cut |  |
| `freq3` | Frequency 3 | hz | 250 | 20 … 20000, log |  |
| `gain3` | Gain 3 | db | 0 | -24 … 24 |  |
| `q3` | Q 3 | scalar | 1 | 0.1 … 18, log |  |
| `on3` | On 3 | switch | true | true, false |  |
| `shape4` | Shape 4 | choice | bell | low cut, low shelf, bell, high shelf, high cut |  |
| `freq4` | Frequency 4 | hz | 1000 | 20 … 20000, log |  |
| `gain4` | Gain 4 | db | 0 | -24 … 24 |  |
| `q4` | Q 4 | scalar | 1 | 0.1 … 18, log |  |
| `on4` | On 4 | switch | true | true, false |  |
| `shape5` | Shape 5 | choice | bell | low cut, low shelf, bell, high shelf, high cut |  |
| `freq5` | Frequency 5 | hz | 2500 | 20 … 20000, log |  |
| `gain5` | Gain 5 | db | 0 | -24 … 24 |  |
| `q5` | Q 5 | scalar | 1 | 0.1 … 18, log |  |
| `on5` | On 5 | switch | true | true, false |  |
| `shape6` | Shape 6 | choice | bell | low cut, low shelf, bell, high shelf, high cut |  |
| `freq6` | Frequency 6 | hz | 6000 | 20 … 20000, log |  |
| `gain6` | Gain 6 | db | 0 | -24 … 24 |  |
| `q6` | Q 6 | scalar | 1 | 0.1 … 18, log |  |
| `on6` | On 6 | switch | true | true, false |  |
| `shape7` | Shape 7 | choice | high shelf | low cut, low shelf, bell, high shelf, high cut |  |
| `freq7` | Frequency 7 | hz | 10000 | 20 … 20000, log |  |
| `gain7` | Gain 7 | db | 0 | -24 … 24 |  |
| `q7` | Q 7 | scalar | 0.71 | 0.1 … 18, log |  |
| `on7` | On 7 | switch | true | true, false |  |
| `shape8` | Shape 8 | choice | high cut | low cut, low shelf, bell, high shelf, high cut |  |
| `freq8` | Frequency 8 | hz | 18000 | 20 … 20000, log |  |
| `gain8` | Gain 8 | db | 0 | -24 … 24 |  |
| `q8` | Q 8 | scalar | 0.71 | 0.1 … 18, log |  |
| `on8` | On 8 | switch | false | true, false |  |

| Sound | Its id | What it sets |
|---|---|---|
| Clear vocal | `sound:std/@m2/mixing:eq/Clear vocal` | freq2 150, gain2 -3, freq5 3000, gain5 3, q5 1, freq7 10000, gain7 2 |
| Warm | `sound:std/@m2/mixing:eq/Warm` | freq2 120, gain2 3, freq6 5000, gain6 -2, q6 1, freq7 9000, gain7 -3 |

### Bandpass

Keeps only a band around the cutoff, like a telephone.

- Id: `std:bandpass` (`m2 add-effect <song> <call> std:bandpass`)
- From `std`, in Filter. In code: `bandpass` from `std/filter`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `cutoff` | cutoff | hz | 1000 | 20 … 20000, log |  |
| `q` | q | scalar | 0.707 | 0.3 … 20, log |  |

### Highpass

Thinner: removes the lows below the cutoff.

- Id: `std:highpass` (`m2 add-effect <song> <call> std:highpass`)
- From `std`, in Filter. In code: `highpass` from `std/filter`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `cutoff` | cutoff | hz | 1000 | 20 … 20000, log |  |
| `q` | q | scalar | 0.707 | 0.3 … 20, log |  |

### Lowpass

Darker: removes the highs above the cutoff.

- Id: `std:lowpass` (`m2 add-effect <song> <call> std:lowpass`)
- From `std`, in Filter. In code: `lowpass` from `std/filter`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `cutoff` | cutoff | hz | 1000 | 20 … 20000, log |  |
| `q` | q | scalar | 0.707 | 0.3 … 20, log |  |

### Notch

Cuts a narrow band out around the cutoff.

- Id: `std:notch` (`m2 add-effect <song> <call> std:notch`)
- From `std`, in Filter. In code: `notch` from `std/filter`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `cutoff` | cutoff | hz | 1000 | 20 … 20000, log |  |
| `q` | q | scalar | 0.707 | 0.3 … 20, log |  |

### Chorus

Thicker and wider, with a gentle shimmer.

- Id: `@m2/effects:chorus` (`m2 add-effect <song> <call> @m2/effects:chorus`)
- From `@m2/effects`, in Modulation. In code: `chorus` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `rate` | rate | hz | 0.8 | 0.05 … 20, log |  |
| `depth` | depth | unit01 | 0.5 | 0 … 1 |  |
| `mix` | mix | unit01 | 0.5 | 0 … 1 |  |

### Flanger

A jet-plane whoosh: a copy of the sound sweeps against it.

- Id: `@m2/effects:flanger` (`m2 add-effect <song> <call> @m2/effects:flanger`)
- From `@m2/effects`, in Modulation. In code: `flanger` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `rate` | rate | hz | 0.25 | 0.05 … 10, log |  |
| `depth` | depth | unit01 | 0.7 | 0 … 1 |  |
| `feedback` | feedback | bipolar | 0.5 | -0.9 … 0.9 |  |
| `mix` | mix | unit01 | 0.5 | 0 … 1 |  |

### Phaser

A swirling, sweeping whoosh.

- Id: `@m2/effects:phaser` (`m2 add-effect <song> <call> @m2/effects:phaser`)
- From `@m2/effects`, in Modulation. In code: `phaser` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `rate` | rate | hz | 0.4 | 0.05 … 20, log |  |
| `depth` | depth | unit01 | 0.7 | 0 … 1 |  |
| `feedback` | feedback | unit01 | 0.5 | 0 … 1 |  |
| `mix` | mix | unit01 | 0.5 | 0 … 1 |  |

### Rotary

A rotating speaker: a horn and a drum spinning slow or fast, the organ's swirl.

- Id: `@m2/keys:rotary` (`m2 add-effect <song> <call> @m2/keys:rotary`)
- From `@m2/keys`, in Modulation. In code: `rotary` from `@m2/keys`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `speed` | speed | unit01 | 0 | 0 … 1 | 0 slow (chorale), 1 fast (tremolo). |
| `balance` | balance | bipolar | 0 | -1 … 1 |  |
| `drive` | drive | unit01 | 0 | 0 … 1 | How hard its tube amp is driven: 0 an organ at its usual level, 1 hard. |
| `ramp` | ramp | scalar | 1 | 0.25 … 4, log |  |
| `spread` | mic spread | unit01 | 0.9 | 0 … 1 |  |
| `distance` | mic distance | scalar | 1.5 | 0.3 … 2 |  |
| `room` | room | unit01 | 0.65 | 0 … 1 |  |
| `brake` | brake | switch | false | true, false |  |

### Tremolo

Pulses the volume up and down.

- Id: `@m2/effects:tremolo` (`m2 add-effect <song> <call> @m2/effects:tremolo`)
- From `@m2/effects`, in Modulation. In code: `tremolo` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `rate` | rate | hz | 5 | 0.05 … 20, log |  |
| `depth` | depth | unit01 | 0.5 | 0 … 1 |  |

### Gain

Volume: louder or quieter, in dB.

- Id: `std:gain` (`m2 add-effect <song> <call> std:gain`)
- From `std`, in Utility. In code: `gain` from `std/dsp`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `db` | db | db | 0 | -60 … 12 |  |

### Pan

Places a mono sound left or right.

- Id: `std:pan` (`m2 add-effect <song> <call> std:pan`)
- From `std`, in Utility. In code: `pan` from `std/dsp`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `position` | position | bipolar | 0 | -1 … 1 |  |

### Widen

Makes the stereo image wider, or narrower toward mono.

- Id: `@m2/effects:widen` (`m2 add-effect <song> <call> @m2/effects:widen`)
- From `@m2/effects`, in Utility. In code: `widen` from `@m2/effects`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `width` | width | scalar | 1.5 | 0 … 2 |  |

### Tune

Moves each sung note onto the song's key: Glide 0 steps like a robot, more slides naturally.

- Id: `@m2/vocals:tune` (`m2 add-effect <song> <call> @m2/vocals:tune`)
- From `@m2/vocals`, in Voice. In code: `tune` from `@m2/vocals`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `glide` | glide | seconds | 0.1 | 0 … 0.4 |  |
| `amount` | amount | unit01 | 1 | 0 … 1 |  |
| `formant` | formant | semitones | 0 | -12 … 12 | Its colour, not its notes: down deeper and darker, up smaller and brighter. |

| Sound | Its id | What it sets |
|---|---|---|
| Natural | `sound:std/@m2/vocals:tune/Natural` | glide 0.1, amount 1 |
| Robot | `sound:std/@m2/vocals:tune/Robot` | glide 0, amount 1 |

### Vocoder

Makes this sound talk: it takes the shape of the voice you pick in Talks with.

- Id: `@m2/vocals:vocoder` (`m2 add-effect <song> <call> @m2/vocals:vocoder`)
- From `@m2/vocals`, in Voice. In code: `vocoder` from `@m2/vocals`.
- Takes: `in` (audio); `voice` (audio, listens only, may be left out).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `clarity` | clarity | unit01 | 0.5 | 0 … 1 |  |
| `smooth` | smooth | seconds | 0.05 | 0.01 … 0.2, log |  |
| `formant` | formant | semitones | 0 | -12 … 12 |  |

### Voice changer

Pitch moves the notes, Formant the colour: both down for a deep voice, both up for a chipmunk.

- Id: `@m2/vocals:voice-changer` (`m2 add-effect <song> <call> @m2/vocals:voice-changer`)
- From `@m2/vocals`, in Voice. In code: `voiceChanger` from `@m2/vocals`.
- Takes: `in` (audio).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `pitch` | pitch | semitones | 0 | -7 … 12 | As far as shift reaches. |
| `formant` | formant | semitones | 0 | -12 … 12 |  |

| Sound | Its id | What it sets |
|---|---|---|
| Chipmunk | `sound:std/@m2/vocals:voice-changer/Chipmunk` | pitch 7, formant 7 |
| Deep | `sound:std/@m2/vocals:voice-changer/Deep` | pitch -5, formant -5 |

## Note effects

| Note effect | Its id | Category | What it is |
|---|---|---|---|
| [Arpeggiator](#arpeggiator) | `@m2/notes:arp` | Arpeggiator | Plays the notes you hold one at a time, in a pattern, in time with the song. |
| [Chord](#chord) | `@m2/notes:chord` | Chords | Plays a whole chord from each note: one finger plays the chords of the key. |
| [Note echo](#note-echo) | `@m2/notes:echo` | Echo | Plays each note again, later and quieter, a few times: a delay of notes. |
| [Lock to key](#lock-to-key) | `@m2/notes:lock-to-key` | Scales | Moves every note onto the song's key, so no note is wrong. |

### Arpeggiator

Plays the notes you hold one at a time, in a pattern, in time with the song.

- Id: `@m2/notes:arp` (`m2 add-effect <song> <call> @m2/notes:arp`)
- From `@m2/notes`, in Arpeggiator. In code: `arp` from `@m2/notes`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `style` | style | choice | up | up, down, updown, played, random |  |
| `rate` | rate | choice | 1/16 | 1/4, 1/8, 1/8T, 1/16, 1/16T, 1/32 |  |
| `octaves` | octaves | choice | 1 | 1, 2, 3, 4 |  |
| `gate` | gate | scalar | 0.8 | 0.1 … 2 |  |
| `hold` | hold | switch | false | true, false |  |
| `swing` | swing | unit01 | 0.5 | 0.5 … 0.71 |  |

| Setting | Kind | Default | Choices |
|---|---|---|---|
| `seed` | int | 1 |  |

### Chord

Plays a whole chord from each note: one finger plays the chords of the key.

- Id: `@m2/notes:chord` (`m2 add-effect <song> <call> @m2/notes:chord`)
- From `@m2/notes`, in Chords. In code: `chord` from `@m2/notes`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shape` | shape | choice | triad | octave, fifth, triad, 7th, sus2, sus4, add9 |  |
| `inKey` | In key | switch | true | true, false |  |
| `inversion` | inversion | scalar | 0 | 0 … 3 |  |

### Note echo

Plays each note again, later and quieter, a few times: a delay of notes.

- Id: `@m2/notes:echo` (`m2 add-effect <song> <call> @m2/notes:echo`)
- From `@m2/notes`, in Echo. In code: `echo` from `@m2/notes`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `time` | time | choice | 1/8 | 1/4, 1/8, 1/8T, 1/16, 1/16T, 1/32 |  |
| `repeats` | repeats | scalar | 3 | 1 … 7 |  |
| `fall` | fall | unit01 | 0.3 | 0 … 1 |  |
| `pitch` | pitch | semitones | 0 | -12 … 12 |  |

### Lock to key

Moves every note onto the song's key, so no note is wrong.

- Id: `@m2/notes:lock-to-key` (`m2 add-effect <song> <call> @m2/notes:lock-to-key`)
- From `@m2/notes`, in Scales. In code: `lockToKey` from `@m2/notes`.
- Takes: `notes` (notes).

| Knob | Label | Unit | Default | Range or choices | What it does |
|---|---|---|---|---|---|
| `shift` | shift | scalar | 0 | -7 … 7 |  |
