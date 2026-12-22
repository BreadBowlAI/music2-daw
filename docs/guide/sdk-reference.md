<!-- Made by ci/reference.mjs from core/script/sdk/core.ts and std/src/*.ts: change their doc comments there, then run ci/guide.sh gen. -->
# Song code reference

**In short**
- Every function and type a song's code imports: `@m2/core`, the SDK (`track`, `poly`, `component`…), and std's blocks (`std/dsp`, `std/filter`…), each with its arguments.
- Each is its TypeScript, then what it does; a block of std also lists its knobs and settings, each with its unit, default and range. How a song is written, with examples: [How a song is written](code.md).
- This page is made from `core/script/sdk/core.ts` and `std/src/*.ts`, their TypeScript and doc comments, by `ci/guide.sh gen`: it says what this version of music2 takes.

A song's code imports these, as `import { track } from "@m2/core"` and `import { lowpass } from "std/filter"`, and its `music2.toml` lists the packages it uses ([How a song is written](code.md)). A number written with a unit is a quantity (`hz(440)`); a plain number fits any unit. A block of std is a component: its call is the first line, and its knobs (controls) and settings are in its table, each declared as its code declares it, its default first and its range after (`control.hz(1000).range(20, 20000)` is 1000 Hz unless given, a knob from 20 Hz to 20 kHz). The instruments and effects of music2's packs, and their sounds, are on [Sounds and effects](sounds.md).

## Contents

- [Tracks, lanes and time (@m2/core)](#tracks-lanes-and-time-m2core): [`track()`](#track), [`bus()`](#bus), [`stinger()`](#stinger), [`song()`](#song), [`TrackOptions`](#trackoptions), [`Ctx`](#ctx), [`BusCtx`](#busctx), [`LaneOptions`](#laneoptions), [`time`](#time), [`Time`](#time-1), [`feed()`](#feed), [`key()`](#key)
- [Game values (@m2/core)](#game-values-m2core): [`value()`](#value), [`ValueOptions`](#valueoptions)
- [Signals and units (@m2/core)](#signals-and-units-m2core): [`Signal`](#signal), [`Audio`](#audio), [`Control`](#control), [`Events`](#events), [`Mask`](#mask), [`Value`](#value-1), [`Unit`](#unit), [`AudioKind`](#audiokind), [`ControlKind`](#controlkind), [`EventsKind`](#eventskind), [`Quantity`](#quantity), [`Spelling`](#spelling), [`hz()`](#hz), [`khz()`](#khz), [`db()`](#db), [`linear()`](#linear), [`semis()`](#semis), [`secs()`](#secs), [`ms()`](#ms), [`beats()`](#beats), [`frac()`](#frac), [`bipolar()`](#bipolar), [`scalar()`](#scalar), [`bpm()`](#bpm), [`Choice`](#choice), [`ChoiceKind`](#choicekind), [`Switch`](#switch), [`SwitchKind`](#switchkind), [`Keyset`](#keyset), [`KeysetKind`](#keysetkind)
- [Voices, kernels and plugins (@m2/core)](#voices-kernels-and-plugins-m2core): [`poly()`](#poly), [`PolyOptions`](#polyoptions), [`Note`](#note), [`kernel()`](#kernel), [`KernelNode`](#kernelnode), [`KernelSettings`](#kernelsettings), [`file()`](#file), [`Region`](#region), [`plugin()`](#plugin), [`feedback()`](#feedback), [`Feedback`](#feedback-1)
- [Components (@m2/core)](#components-m2core): [`component()`](#component), [`Descriptor`](#descriptor), [`control`](#control-1), [`ControlDecl`](#controldecl), [`port`](#port), [`PortDecl`](#portdecl), [`setting`](#setting), [`SettingDecl`](#settingdecl), [`each()`](#each), [`EachDecl`](#eachdecl), [`signature()`](#signature), [`Signature`](#signature-1), [`Params`](#params), [`BodyParams`](#bodyparams), [`CallOptions`](#calloptions), [`Call`](#call), [`Kit`](#kit), [`KitTrack`](#kittrack), [`withUnit()`](#withunit), [`unitOf()`](#unitof), [`busOf()`](#busof)
- [Views and pictures (@m2/core)](#views-and-pictures-m2core): [`view`](#view), [`ViewDecl`](#viewdecl), [`axis`](#axis), [`Axis`](#axis-1), [`AxisOptions`](#axisoptions), [`live`](#live), [`Live`](#live-1), [`Tone`](#tone), [`Shape`](#shape), [`knob()`](#knob), [`KnobMove`](#knobmove), [`Moves`](#moves), [`Painter`](#painter), [`Heard`](#heard), [`Played`](#played), [`PictureCode`](#picturecode), [`Pictures`](#pictures), [`PictureDecl`](#picturedecl)
- [std/control](#stdcontrol): [`lfo()`](#lfo), [`when()`](#when), [`choose()`](#choose)
- [std/dsp](#stddsp): [`osc`](#osc), [`noise()`](#noise), [`adsr()`](#adsr), [`follow()`](#follow), [`svf`](#svf), [`vca()`](#vca), [`gain()`](#gain), [`pan()`](#pan), [`Voice`](#voice), [`mono()`](#mono)
- [std/filter](#stdfilter): [`lowpass()`](#lowpass), [`highpass()`](#highpass), [`bandpass()`](#bandpass), [`notch()`](#notch)
- [std/fx](#stdfx): [`duck()`](#duck), [`limit()`](#limit), [`compress()`](#compress), [`eq3()`](#eq3)
- [std/math](#stdmath): [`add()`](#add), [`scale()`](#scale), [`blend()`](#blend), [`sum()`](#sum), [`mtof()`](#mtof), [`range()`](#range), [`xrange()`](#xrange)
- [std/mix](#stdmix): [`Send`](#send), [`Channel`](#channel), [`mixer()`](#mixer), [`master()`](#master)
- [std/pictures](#stdpictures): [`Num`](#num), [`Across`](#across), [`In`](#in), [`Read`](#read), [`Values`](#values), [`figures()`](#figures), [`hzWords()`](#hzwords), [`dbWords()`](#dbwords), [`secondsWords()`](#secondswords), [`known()`](#known), [`curvePicture()`](#curvepicture), [`KNEE`](#knee), [`turnedDown()`](#turneddown), [`transferPicture()`](#transferpicture), [`transfer()`](#transfer), [`ratioAt()`](#ratioat), [`transferWords()`](#transferwords), [`reductionPicture()`](#reductionpicture), [`reduction()`](#reduction), [`historyPicture()`](#historypicture), [`envelopePicture()`](#envelopepicture), [`holdOf()`](#holdof), [`envelope()`](#envelope), [`envelopeWords()`](#envelopewords), [`LFO_BEATS`](#lfo_beats), [`lfoPicture()`](#lfopicture), [`lfoAt()`](#lfoat), [`lfoSpan()`](#lfospan), [`lfo()`](#lfo-1), [`lfoWords()`](#lfowords), [`ceilingPicture()`](#ceilingpicture), [`ceiling()`](#ceiling)
- [std/sampler](#stdsampler): [`sampler()`](#sampler)

## @m2/core

The TypeScript half of the music2 core, the SDK a song's code and a pack's import.

Running a song builds a graph; nothing here makes sound. Each function records nodes into the module being built, and `__build` returns the IR as JSON for the Rust checker, which is what actually enforces kinds and units. The types below exist so editors can help.

## Tracks, lanes and time (@m2/core)

### track()

```ts
function track<E extends Exports>(key: string, fn: TrackFn<E>): Handle<E>;
function track<E extends Exports>(key: string, opts: TrackOptions, fn: TrackFn<E>): Handle<E>;
```

A track: a module with lanes on the timeline, named by its key (ID-4): `track("lead-vox", { name: "Lead Vox" }, fn)`, or `track("kick", fn)` to show the key. The key files the track's data and must be unique in the project (ID-5). `fn` gets the track's [`Ctx`](#ctx), `({ lane, time }) => …`, and returns a signal (its `out`) or an object of named exports (`{ out, env }`). A track's file default-exports the call, and other modules read its exports as `track.exportName`: `song.ts`'s mixer reads `kick.out`.

### bus()

```ts
function bus<E extends Exports>(key: string, fn: (ctx: BusCtx) => E): Handle<E>;
function bus<E extends Exports>(key: string, opts: TrackOptions, fn: (ctx: BusCtx) => E): Handle<E>;
```

A bus (RENDER-34): a track that plays what the song feeds it, such as a shared reverb or a group of drums: `bus("verb", { name: "Reverb" }, ({ input }) => reverb(input, { mix: 1 }))`. The song feeds it once, with `feed(verb, x)`; std's mixer does it for every bus channel (`verb: verb.out`). It has no notes or audio lanes; a control lane, to automate it, is fine. Read it as a track, `verb.out`.

### stinger()

```ts
function stinger<E extends Exports>(key: string, fn: TrackFn<E>): Handle<E>;
function stinger<E extends Exports>(key: string, opts: TrackOptions, fn: TrackFn<E>): Handle<E>;
```

A stinger track (GAME-13): a track whose clips no render plays where they sit, in the app, `m2 render` or a web page. A game plays its notes over the music, from the next beat or bar, with `song.stinger("win")` (GAME-14): `stinger("win", { name: "Win" }, ({ lane }) => …)`. It is a track in every other way, but plays notes only: it has no audio lane.

### song()

```ts
function song(fn: (ctx: Ctx) => Audio): { [TRACK]: "song"; fn: (ctx: Ctx) => Audio; src?: string };
```

The root module, the key `song`: `song.ts`'s default export, `export default song(() => master(mixer({ … })))`. `fn` gets its [`Ctx`](#ctx), as a track's does; whatever it returns is the song's output, what you hear.

### TrackOptions

```ts
type TrackOptions = { … };
```

A track's options.

#### TrackOptions.name

```ts
name?: string;
```

Display text, such as "Lead Vox": what the app shows. Never an address, and code can't read it (ID-10).

#### TrackOptions.muted

```ts
muted?: boolean;
```

Mute in song (MON-5): silent in every render, export included. Its sidechain uses still hear it (MON-2).

### Ctx

```ts
type Ctx = { … };
```

What a track or song function receives.

#### Ctx.key

```ts
key: string;
```

The module's key: `song`, or the track's key. Code never sees a label (ID-10).

#### Ctx.lane

```ts
lane: { … };
```

Its lanes on the timeline, each declared by its key: a lane's data is `data/<track>/<lane>.json`.

##### Ctx.lane.notes()

```ts
notes(key: string, opts?: LaneOptions): Events;
```

Notes from the timeline.

##### Ctx.lane.control()

```ts
control<U extends Unit>(key: string, unit: U, fallback?: number | Quantity<U>, opts?: LaneOptions): Control<U>;
```

An automation lane; `fallback` applies where no clip is.

```ts
control(key: string, unit: "choice", fallback?: string, opts?: LaneOptions): Choice<any>;
```

A lane of names, for a choice (CARD-14): its points hold the choice's names, and it takes its options from the choice it feeds. `fallback` is one of them; left out, the first.

```ts
control(key: string, unit: "switch", fallback?: boolean, opts?: LaneOptions): Switch;
```

A lane of true and false, for a switch (CARD-14). `fallback` left out is `false`.

##### Ctx.lane.mask()

```ts
mask(key: string, opts?: LaneOptions): Mask;
```

A 0..1 lane that is 0 where no clip is. Use it to switch behaviour on and off over time.

##### Ctx.lane.audio()

```ts
audio(key: string, channels?: 1 | 2, opts?: LaneOptions): Audio;
```

Audio clips from the timeline (stereo unless `channels` is 1).

#### Ctx.time

```ts
time: Time;
```

Song time: the same as `time` from `@m2/core`.

### BusCtx

```ts
type BusCtx = Ctx & { … };
```

What a bus's function receives: a track's, and `input`, what the song feeds it (RENDER-34).

#### BusCtx.input

```ts
readonly input: Audio;
```

What the song feeds the bus: `feed(bus, x)` in song code, or std's mixer's sends and outputs.

### LaneOptions

```ts
type LaneOptions = { … };
```

A lane's options.

#### LaneOptions.name

```ts
name?: string;
```

Display text, such as "Hook". The key is the lane's identity; this is never an address.

#### LaneOptions.shared

```ts
shared?: boolean;
```

Allow declaring the lane from several `key()` frames, which then all read it (ID-6).

### time

```ts
const time: Time;
```

Song time, for a component's body as for a track's: `time.beats`, `time.seconds`, `time.playing`, `time.key` and `time.tempo`. The same as `ctx.time`.

Its members are [`Time`](#time-1)'s.

### Time

```ts
type Time = { … };
```

Song time: where the song is, whether it plays, its key and its tempo. Never the engine's own clock (RENDER-7).

#### Time.beats

```ts
readonly beats: Control<"beats">;
```

The song's position in beats.

#### Time.seconds

```ts
readonly seconds: Control<"seconds">;
```

The song's position in seconds.

#### Time.playing

```ts
readonly playing: Control<"unit01">;
```

1 while the song plays, 0 while it is stopped. An LFO that steps only while it is 1 waits while stopped.

#### Time.key

```ts
readonly key: Keyset;
```

The song's key, as a set of notes (VOX-12): for a kernel that follows the key, as Tune does. Every note with no key set.

#### Time.tempo

```ts
readonly tempo: Control<"bpm">;
```

The song's tempo where it is, in beats per minute (2.5.0): for a sound that keeps time while the song is stopped.

### feed()

```ts
function feed(b: object, x: Audio): void;
```

Feed bus `b` with `x` (RENDER-34): what the bus's function reads as `input`. Song code only, and once per bus: sum what goes into it first. std's mixer feeds its bus channels for you.

### key()

```ts
function key<T>(k: string, fn: () => T): T;
```

A keyed frame (ID-7): `key("chain-l", () => vocalChain(x))` runs `fn` and returns what it returns. A key is unique within its parent frame (ID-5). Plugins built inside file their state under the frame's key (ID-8); lanes don't move, since they are filed by track and lane key only (ID-6).

## Game values (@m2/core)

### value()

```ts
function value<U extends Unit>(name: string, d: Quantity<U>, options?: ValueOptions<NoInfer<U>>): Control<U>;
function value<U extends Unit>(name: string, d: number, options: ValueOptions<U> & { readonly unit: U }): Control<U>;
function value(name: string, d: number, options?: ValueOptions<never>): Control;
```

A game value (GAME-1): a named number a game sets while the song plays, which the whole song reads, as `value("danger", 0, { range: [0, 1] })`. It is a control signal: give it to any input that takes a number, a channel's `db`, a filter's cutoff, std's `range` and `scale`. Its name is a key, what the game sets it by. Called with one name in two places, in one file or in two, it is one value, and every call says the same default, unit and range (GAME-2).

### ValueOptions

```ts
type ValueOptions<U extends Unit = Unit> = { … };
```

A game value's options (GAME-1): its unit, the span a knob shows, and whether it moves logarithmically.

#### ValueOptions.unit

```ts
readonly unit?: U;
```

What it is in, one of the units (`"hz"`, `"db"`, …). A quantity's default has one already. Left out, a plain number that fits any input.

#### ValueOptions.range

```ts
readonly range?: readonly [number, number];
```

`[lo, hi]` in its unit: the span a knob shows. A hint, never a clamp (PKG-8).

#### ValueOptions.log

```ts
readonly log?: boolean;
```

A knob that moves logarithmically; needs a range above 0.

## Signals and units (@m2/core)

### Signal

```ts
class Signal<K = unknown>
```

A signal: one output of a node in the graph being built. It isn't a JavaScript number: `x * 2` throws, saying to use the graph's own sums, `scale(x, 2)` and `add(x, y)` from std/math.

#### Signal.unit

```ts
readonly unit?: Unit;
```

The unit, when known here (lanes, constants, note fields).

### Audio

```ts
type Audio = Signal<AudioKind>;
```

Sound: an oscillator's, an instrument's, a track's `out`. Mono or stereo.

### Control

```ts
type Control<U extends Unit = Unit> = Signal<ControlKind<U>>;
```

A number that changes while the song plays, in unit `U`: a knob, a lane, an envelope (`Control<"hz">`).

### Events

```ts
type Events = Signal<EventsKind>;
```

Notes: a notes lane's (`lane.notes("hits")`), which an instrument or `poly` plays.

### Mask

```ts
type Mask = Control<"unit01">;
```

A control from 0 to 1, as `lane.mask()` gives: 1 where something is on, 0 where it is off.

### Value

```ts
type Value<K = unknown> = (Signal<K> & { readonly [STEPS]?: never }) | number | Quantity;
```

Anything that can feed a number's input: a signal, a plain number (fits any unit), or a quantity. Not a choice's or a switch's signal: a place isn't a number (CARD-13).

### Unit

```ts
type Unit = "hz" | "db" | "gain" | "semitones" | "seconds" | "beats" | "unit01" | "bipolar" | "scalar" | "bpm";
```

The units a number of the graph can be in (PKG-10): `hz`, `db`, `gain` (a plain multiplier), `semitones`, `seconds`, `beats` (quarter notes), `unit01` (0 to 1), `bipolar` (-1 to 1), `scalar` (no unit, such as a filter's q) and `bpm`. A unit's functions write a number in it (`hz(440)`, `ms(30)`): [`Spelling`](#spelling) names them.

### AudioKind

```ts
type AudioKind = { … };
```

What an audio signal carries, for types only.

#### AudioKind.audio

```ts
readonly audio: true;
```

Marks it audio.

### ControlKind

```ts
type ControlKind<U extends Unit = Unit> = { … };
```

What a control signal carries, for types only: its unit.

#### ControlKind.control

```ts
readonly control: U;
```

Its unit.

### EventsKind

```ts
type EventsKind = { … };
```

What a signal of notes carries, for types only.

#### EventsKind.events

```ts
readonly events: "note";
```

Marks it notes.

### Quantity

```ts
class Quantity<U extends Unit = Unit>
```

A number with a unit, from `hz(440)`, `db(-6)`, … It is opaque: its number goes into the graph, never into JavaScript, so every use of it stays editable.

#### Quantity.unit

```ts
readonly unit: U;
```

Its unit, as the IR names it: `ms(30)`'s is `seconds`.

### Spelling

```ts
type Spelling = keyof typeof UNITS;
```

A unit constructor's name, such as `hz` or `ms`.

### hz()

```ts
hz(v: number): Quantity<"hz">;
```

A frequency, in hertz: `hz(440)`, the A above middle C.

### khz()

```ts
khz(v: number): Quantity<"hz">;
```

A frequency, in kilohertz: `khz(2.5)` is 2500 Hz.

### db()

```ts
db(v: number): Quantity<"db">;
```

A level, in decibels: `db(-6)`. 0 dB leaves a sound as it is; -96 dB or lower is silence.

### linear()

```ts
linear(v: number): Quantity<"gain">;
```

A gain, as a plain multiplier: `linear(0.5)` is half the amplitude, about -6 dB.

### semis()

```ts
semis(v: number): Quantity<"semitones">;
```

Semitones: `semis(12)` is an octave up. A pitch in semitones is a MIDI note: `semis(60)` is middle C.

### secs()

```ts
secs(v: number): Quantity<"seconds">;
```

A time, in seconds: `secs(0.3)`.

### ms()

```ts
ms(v: number): Quantity<"seconds">;
```

A time, in milliseconds: `ms(30)` is 0.03 seconds.

### beats()

```ts
beats(v: number): Quantity<"beats">;
```

A length in beats, quarter notes: `beats(0.5)` is an eighth note.

### frac()

```ts
frac(v: number): Quantity<"unit01">;
```

A fraction from 0 to 1: `frac(0.5)`, a mix halfway.

### bipolar()

```ts
bipolar(v: number): Quantity<"bipolar">;
```

A value from -1 to 1, as a pan: `bipolar(-0.3)` is a little to the left.

### scalar()

```ts
scalar(v: number): Quantity<"scalar">;
```

A number with no unit, such as a filter's q: `scalar(2)`.

### bpm()

```ts
bpm(v: number): Quantity<"bpm">;
```

A tempo, in beats per minute: `bpm(120)`.

### Choice

```ts
type Choice<O extends readonly string[] = readonly string[]> = Signal<ChoiceKind<O>> & { … };
```

A choice's signal (CARD-10): the place of one of the options `O`, which only a choice of exactly these options, in this order, takes. No number's slot takes it: a place isn't a number (CARD-13).

### ChoiceKind

```ts
type ChoiceKind<O extends readonly string[] = readonly string[]> = { … };
```

What a choice's signal carries, for types only: its options, in place order (CARD-13).

#### ChoiceKind.choice

```ts
readonly choice: Readonly<O>;
```

Its options, in place order.

### Switch

```ts
type Switch = Signal<SwitchKind> & { … };
```

A switch's signal (CARD-11): 1 for on, 0 for off. Only a switch takes it.

### SwitchKind

```ts
type SwitchKind = { … };
```

What a switch's signal carries, for types only.

#### SwitchKind.switch

```ts
readonly switch: true;
```

Marks it a switch.

### Keyset

```ts
type Keyset = Signal<KeysetKind> & { … };
```

The song's key as a signal, `time.key` (VOX-12): a set of notes, a whole number whose bit n is on when pitch class n (0 is C, 1 is C♯, … 11 is B) is in the key; 4095, every note, with no key. It isn't a number: only a kernel's port of the unit `keyset` takes it.

### KeysetKind

```ts
type KeysetKind = { … };
```

What the song's key's signal carries, for types only (VOX-12).

#### KeysetKind.keyset

```ts
readonly keyset: true;
```

Marks it the song's key.

## Voices, kernels and plugins (@m2/core)

### poly()

```ts
function poly(notes: Events, voice: (note: Note) => Audio, opts?: PolyOptions): Audio;
```

Run `voice` once per sounding note and sum the results. Inside the voice, `note` holds that note's pitch, gate and velocity, and every signal from outside is still readable. `opts` says how notes are given voices: see [`PolyOptions`](#polyoptions).

### PolyOptions

```ts
type PolyOptions = { … };
```

How `poly` gives notes voices (RENDER-16). Each is today's way when left out. A mistake (an option it hasn't, `voices` with `"mono"`, a `glide` that isn't a time) fails the build, in words.

#### PolyOptions.voices

```ts
voices?: number;
```

How many notes sound at once: 16 unless given, 1 to 128. Not with `"mono"` or `"legato"`, which have one.

#### PolyOptions.mode

```ts
mode?: "poly" | "mono" | "legato";
```

`"poly"` (unless given), a voice for each note; `"mono"`, one note at a time, each starting again, sliding from the last over `glide`; `"legato"`, one note at a time, where a note played while another is held slides to it over `glide` without starting again. In both, when the note sounding ends while older ones are held, the newest of them sounds again.

#### PolyOptions.retrigger

```ts
retrigger?: boolean;
```

A voice given a new note starts fresh (`true`, unless given), or carries on with its gate falling for one sample, so envelopes start again from where they are (`false`).

#### PolyOptions.steal

```ts
steal?: "oldest" | "quietest" | "none";
```

When every voice is busy, the note stops the `"oldest"` (unless given), the `"quietest"`, or `"none"` (the new note isn't played).

#### PolyOptions.glide

```ts
glide?: Value;
```

The slide's time, in seconds (`ms(70)`), read where a slide starts: a knob turns it without a rebuild. Nothing in `"poly"` mode.

### Note

```ts
type Note = { … };
```

One sounding note, as seen by a voice inside `poly`. `pitch` has the note's bend in it (`bend` in its lane's file) and the lane's pitch wheel (2 semitones at either end); `modWheel` is the lane's mod wheel, 0 to 1, the same for every voice. Both wheels come from a MIDI keyboard played live; songs never record them yet. `keyCount` is how many notes have started on the note's key in its lane, this one included (1 for the key's first): what a round robin for each key turns on (1.9.0). `bend` is what the note's own bend and the wheel add to `pitch` now, 0 for a note that isn't bent with the wheel at rest: what a sampler takes off again to find the note's own recording (2.7.0).

#### Note.pitch

```ts
pitch: Control<"semitones">;
```

Its pitch, in semitones (60 is middle C), its bend and the lane's pitch wheel in it: give it to an oscillator, which makes it a frequency.

#### Note.gate

```ts
gate: Control<"unit01">;
```

1 while the note is held, 0 once it is let go: what an envelope (`adsr`) follows.

#### Note.velocity

```ts
velocity: Control<"unit01">;
```

How hard it was played, 0 to 1.

#### Note.pressure

```ts
pressure: Control<"unit01">;
```

Kept for MPE's pressure, a key pressed harder while held: 0 today.

#### Note.timbre

```ts
timbre: Control<"unit01">;
```

Kept for MPE's timbre, a finger moved along the key: 0 today.

#### Note.modWheel

```ts
modWheel: Control<"unit01">;
```

The lane's mod wheel, 0 to 1, the same for every voice: from a MIDI keyboard played live.

#### Note.keyCount

```ts
keyCount: Audio;
```

How many notes have started on its key in its lane, this one included (1 for the key's first): what a round robin for each key turns on.

#### Note.bend

```ts
bend: Audio;
```

How many semitones are added to its written pitch now, in `pitch` already: the note's own bend, and the lane's pitch wheel from a MIDI keyboard played live (0 in an export). Give it to a kernel that picks a recording or a drum by the note (`std:sampler`, `std:regions`, `std:drumhit`), which then picks by the pitch as written and plays it bent. A slide of `"mono"` or `"legato"` is not in it.

### kernel()

```ts
function kernel<K = unknown>(id: string, inputs?: Record<string, Value | Choice | Switch | Keyset | undefined>, settings?: KernelSettings): KernelNode<K>;
```

An instance of a package kernel, e.g. `kernel("std:svf", { in: x, cutoff: hz(800) })`. Unset inputs use the kernel's defaults. `settings` gives it the files it reads and numbers fixed at build: `kernel("std:sampler", { pitch }, { assets: ["kick.wav"], values: [60] })`.

### KernelNode

```ts
class KernelNode<K = unknown> extends Signal<K>
```

A kernel instance. As a signal it is its `out` port; `.port(name)` gives the others.

#### KernelNode.port()

```ts
port<P = unknown>(name: string): Signal<P>;
```

Its output port `name`, as a signal: `kernel("std:svf", { in: x }).port("lp")`.

### KernelSettings

```ts
type KernelSettings = { … };
```

A kernel's settings (kernel ABI v1, `docs/kernel-abi.md`), fixed when the song is built: `assets`, the files in the project's `assets/` it reads, by name, and `values`, numbers. Changing either makes the kernel new, as a new sample does.

#### KernelSettings.assets

```ts
assets?: readonly string[];
```

The files it reads, by name: in the song's `assets/` (`"kick.wav"`), or a pack's own, from `file()`.

#### KernelSettings.values

```ts
values?: readonly number[];
```

Numbers, each finite: what they mean is the kernel's.

### file()

```ts
function file(meta: ImportMeta, path: string): string;
```

A file of the module's own package, as an asset reference (PACK-5): in a pack's `src/index.ts`, `file(import.meta, "samples/C4.wav")` is `"@alice/felt-piano:samples/C4.wav"`, so pack code needn't spell its own name. In a song's own code it is the song's asset, `file(import.meta, "kick.wav")` is `"kick.wav"`.

### Region

```ts
type Region = { … };
```

One region of a sampler's `regions` (PKG-15): which recording plays for which notes, how hard, in which turn and when. Only `file` must be given. A pair is two numbers: typed as a list, so a region made by a helper or kept in a `const` type-checks, and the build refuses any other length.

#### Region.file

```ts
file: string;
```

The recording, a file in `assets/`.

#### Region.root

```ts
root?: number;
```

The MIDI note it was recorded at, 0 to 127. Left out, 60.

#### Region.keys

```ts
keys?: readonly number[];
```

`[lowest, highest]`: the notes it plays. Left out, its root alone when `root` is given, else every note.

#### Region.velocity

```ts
velocity?: readonly number[];
```

`[lowest, highest]`: how hard, 1 to 127. Left out, every velocity.

#### Region.round_robin

```ts
round_robin?: readonly number[];
```

`[position, of]`: it is take `position` of `of`, played in turn; takes 1 to `of` must all be there. Left out, `[1, 1]`.

#### Region.trigger

```ts
trigger?: "attack" | "release";
```

`"attack"` plays when the note starts (the default), `"release"` when it ends.

#### Region.loop

```ts
loop?: readonly number[];
```

`[start, end]`: frames of the file it loops while the note is held, both played.

#### Region.tune

```ts
tune?: number;
```

Cents, -2400 to 2400.

#### Region.volume

```ts
volume?: number;
```

dB, -120 to 24.

#### Region.pan

```ts
pan?: number;
```

-1 (left) to 1 (right).

#### Region.offset

```ts
offset?: number;
```

Frames into the file it starts from.

#### Region.group

```ts
group?: number;
```

The choke group its start marks (SFZ's `group`), a whole number (PKG-16, rule 8).

#### Region.off_by

```ts
off_by?: number;
```

The group whose start cuts it (SFZ's `off_by`): an open hat's is the closed hat's group.

### plugin()

```ts
function plugin(id: string, inputs?: { key?: string; [port: string]: Value | string | undefined }): KernelNode<AudioKind>;
```

A hosted plugin (CLAP), e.g. `plugin("clap:org.surge-synth-team.surge-xt", { key: "lead", notes })`. Inputs are `in` (audio), `notes` (a notes lane) and any parameter by its port name (`m2 plugins <id>` lists them). `key` names the plugin's saved state: it is filed under the track, the `key()` frames around the call, then this key (ID-8). A plugin without a key inside a `key()` frame takes the frame's key; one with neither has no saved state.

### feedback()

```ts
function feedback<K = unknown>(kind: "audio<1>" | "audio<2>" | `control<${Unit}>`): Feedback<K>;
```

A loop: a signal read one block late ([`Feedback`](#feedback-1)), the only way a sound reads its own output. `kind` is what it carries, `"audio<1>"`, `"audio<2>"` or a control's `"control<hz>"`; give it its input with `.set(x)` once `x` is made. One never given its input fails the build.

### Feedback

```ts
class Feedback<K = unknown> extends Signal<K>
```

A signal read one block late, which is the only way to close a loop. Call `.set()` with its input.

#### Feedback.set()

```ts
set(input: Signal<K>): void;
```

Give the loop its input, once: what it reads one block late. A second `set` fails the build.

## Components (@m2/core)

### component()

```ts
function component<const D extends Descriptor | PathsDesc, F extends (...args: any[]) => any>(
  desc: Old<D> extends true ? D : D & SignatureFits<D> & ViewsFit<D> & GroupsFit<D> & FaceFit<D> & KitsFit<D>,
  body: Old<D> extends true ? F : Body<D>,
  ...pictures: Old<D> extends true ? [] : [keyof Pictures<D>] extends [never] ? [] : [pictures: Pictures<D>]
): Old<D> extends true ? F : Call<D>;
```

Declare a component (PKG-1): a function of the graph with knobs, as every block of std is. `desc`, its [`Descriptor`](#descriptor), says its id, inputs, controls, settings, output, `positional` slots and what the editor offers; `body` builds it, given the call's inputs in order and then its [`Params`](#params), a signal for each control and a value for each setting; `pictures`, each picture's code by its name, when `editor.views` declares one (CARD-60). It gives the call, typed from the descriptor so the editor checks each one: its inputs, then its `positional` slots, then, when it takes one, an options object naming any control or setting (`lowpass(x, 1000)`, `lowpass(x, { q: 2 })`). The old form, `component({ controls: ["1.cutoff"] }, fn)`, still works: it names the argument paths whose numbers are knobs, and gives editors less. One signature, not two overloads: so a mistake in a descriptor's views or groups is marked where it is written, by every TypeScript the editor may run (CARD-13).

### Descriptor

```ts
type Descriptor = { … };
```

A component's descriptor.

#### Descriptor.id

```ts
id: string;
```

Unique in its package, following the key rule (`delay`). The ComponentId is `<package>:<id>` (PKG-9).

#### Descriptor.label

```ts
label?: string;
```

Display text; the id is the default.

#### Descriptor.signature

```ts
signature?: Signature<any>;
```

For editors only (see `signature`).

#### Descriptor.inputs

```ts
inputs?: Record<string, PortDecl<any, boolean, boolean>>;
```

The signals a call reads, in call order. Never knobs.

#### Descriptor.controls

```ts
controls?: Record<string, ControlDecl<boolean> | EachDecl<any>>;
```

Values that may change while the song plays: knobs, or signals connected to them.

#### Descriptor.settings

```ts
settings?: Record<string, SettingDecl<any, boolean>>;
```

Build-time values: changing one rebuilds.

#### Descriptor.output

```ts
output?: PortDecl<any, false, false>;
```

What a call gives: `port.audio()`, `port.control("unit01")`, `port.notes()` or `port.any()`.

#### Descriptor.positional

```ts
positional?: readonly string[];
```

Slots written in order after the inputs it doesn't name: `["cutoff", "q"]` makes `lowpass(x, 1000)`.

#### Descriptor.editor

```ts
editor?: {
  category?: string;
  description?: string;
  insert?: Record<string, number>;
  notes?: Record<number, string>;
  views?: Record<string, ViewDecl<any>>;
  groups?: Record<string, readonly string[]>;
  face?: readonly string[];
  unlisted?: true;
  kits?: Record<string, Kit>;
};
```

What an editor offers: `category`, a free string the UI groups (PKG-7), lists it as an effect when it takes audio first, as a note effect when it takes notes first and gives notes (PKG-21), or as an instrument a new track can play when it takes notes first and gives audio; `insert` is written when an effect or a note effect is added, each value in its control's spelling; `notes` names what an instrument's notes play, by MIDI note (`{ 36: "Kick" }`), for the piano roll's rows: whole numbers 0 to 127, each name one line of 1 to 24 characters. `views` are pictures over this sound's controls, each by a name of its own (CARD-16), and `groups` put its card in order: `{ Filter: ["filter", "cutoff", "q"] }`, each entry one of its values or views, each named once (CARD-17). `face` names the few values and views its card draws big, above its tabs: each once, two views and six values at most (CARD-40), as `["amp", "cutoff", "attack", "release"]`. `unlisted: true` says on purpose that code plays it and no list offers it: such a component has no category (PKG-7, PACK-12). A drum's (category "Drums") `kits` are what + Track's Drum kit makes (KIT-3): each by its name, the tracks a new one makes, each a `name` and values of this instrument's own controls, taken as a call takes them, and its bus's fader, `db`: `{ "Basic kit": { db: -2, tracks: [{ name: "Kick", drum: "kick" }, { name: "Hats", drum: "hats", tune: semis(2) }] } }`.

### control

```ts
const control: { any, choice, bool, beats, bipolar, bpm, db, frac, hz, khz, linear, ms, scalar, secs, semis }
```

Declare a control: `control.hz(1000)`, `control.ms(45)`, `control.frac(0.3)`, `control.any()`, `control.choice(["saw", "square"], "saw")`, `control.bool(false)`.

#### control.any()

```ts
any(): ControlDecl<true, Unit>;
```

A control with no unit and no default, typed by what flows in (math helpers).

#### control.choice()

```ts
choice<const O extends readonly string[]>(options: O): ControlDecl<true, ChoiceKind<O>>;
choice<const O extends readonly string[]>(options: O, d: NoInfer<O[number]>): ControlDecl<false, ChoiceKind<O>>;
```

A choice (CARD-10): one of `options`, named in a call (`shape: "square"`), with `d` the one a call that leaves it out gets. Its kernel reads the option's place, 0 to n − 1. Each name is 1 to 24 characters, without `|`, `<` or `>`.

#### control.bool()

```ts
bool(): ControlDecl<true, SwitchKind>;
bool(d: boolean): ControlDecl<false, SwitchKind>;
```

A switch (CARD-11): `true` or `false` in a call; its kernel reads 1 or 0.

#### control.beats()

```ts
beats(): ControlDecl<true, "beats">;
beats(v: number): ControlDecl<false, "beats">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.bipolar()

```ts
bipolar(): ControlDecl<true, "bipolar">;
bipolar(v: number): ControlDecl<false, "bipolar">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.bpm()

```ts
bpm(): ControlDecl<true, "bpm">;
bpm(v: number): ControlDecl<false, "bpm">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.db()

```ts
db(): ControlDecl<true, "db">;
db(v: number): ControlDecl<false, "db">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.frac()

```ts
frac(): ControlDecl<true, "unit01">;
frac(v: number): ControlDecl<false, "unit01">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.hz()

```ts
hz(): ControlDecl<true, "hz">;
hz(v: number): ControlDecl<false, "hz">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.khz()

```ts
khz(): ControlDecl<true, "hz">;
khz(v: number): ControlDecl<false, "hz">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.linear()

```ts
linear(): ControlDecl<true, "gain">;
linear(v: number): ControlDecl<false, "gain">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.ms()

```ts
ms(): ControlDecl<true, "seconds">;
ms(v: number): ControlDecl<false, "seconds">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.scalar()

```ts
scalar(): ControlDecl<true, "scalar">;
scalar(v: number): ControlDecl<false, "scalar">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.secs()

```ts
secs(): ControlDecl<true, "seconds">;
secs(v: number): ControlDecl<false, "seconds">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

#### control.semis()

```ts
semis(): ControlDecl<true, "semitones">;
semis(v: number): ControlDecl<false, "semitones">;
```

A control in this spelling's unit, with a default in this spelling, or none (required).

### ControlDecl

```ts
class ControlDecl<R extends boolean = boolean, K = unknown> extends Labelled
```

A control: a value that may be written as a number (a knob), connected to a signal, or left out (its default: "inherited"). Every number given to its builder is in its spelling: `control.ms(45).range(5, 1000)` is 45 ms within 5 ms…1 s. `R` is whether a call must give it; `K` what it is, for types only: a number's unit, a [`ChoiceKind`](#choicekind) or the [`SwitchKind`](#switchkind), with `undefined` when it is optional.

#### ControlDecl.range()

```ts
range(lo: number, hi: number): ControlDecl<R, K>;
```

The range a knob shows, in the control's spelling. A hint, never a clamp (PKG-8). A number's only.

#### ControlDecl.strict()

```ts
strict(): ControlDecl<R, K>;
```

Make the range a validation constraint too: a value outside it is a build error (PKG-8).

#### ControlDecl.log()

```ts
log(): ControlDecl<R, K>;
```

A knob that moves logarithmically; needs a range above 0.

#### ControlDecl.accepts()

```ts
accepts(unit: Unit, lo?: number, hi?: number, log?: boolean): ControlDecl<R, K>;
```

Another unit a value may have (`semitones` for a frequency), and the range, in that unit, a knob shows for it.

#### ControlDecl.smooth()

```ts
smooth(): ControlDecl<R, K>;
```

Its value ramps over one block when it changes while playing, for controls that click when stepped (PKG-14).

#### ControlDecl.optional()

```ts
optional(): ControlDecl<false, K | undefined>;
```

Left out, it makes no node at all: its presence changes the graph (PKG-5).

#### ControlDecl.label()

```ts
label(text: string): this;
```

Display text for its knob or its row; its name is the default.

### port

```ts
const port: { audio, control, notes, any }
```

Declare an input or the output: `port.audio()`, `port.control("unit01")`, `port.notes()`, `port.any()`.

#### port.audio()

```ts
audio(o?: PortOptions): PortDecl<Audio, false, false>;
```

Audio: `port.audio()`; `port.audio({ sidechain: true })` for an input that only listens, a compressor's key.

#### port.control()

```ts
control<U extends Unit = Unit>(unit?: U | undefined, o?: PortOptions): PortDecl<Control<U>, false, false>;
```

A control, in `unit` when given: `port.control("unit01")`, an envelope's gate.

#### port.notes()

```ts
notes(o?: PortOptions): PortDecl<Events, false, false>;
```

Notes, what an instrument plays: `port.notes()`. Another track's, listened to (`{ sidechain: true }`): the hits that cut a Drum (KIT-27).

#### port.any()

```ts
any(o?: PortOptions): PortDecl<Signal<unknown>, false, false>;
```

Any kind, which the signal a call gives decides: std's math helpers take audio or a control so.

### PortDecl

```ts
class PortDecl<S = unknown, M extends boolean = false, O extends boolean = false>
```

An input or the output: `S` is the signal it carries, `M` whether it takes any number of signals, `O` whether a call may leave it out.

#### PortDecl.many()

```ts
many(): PortDecl<S, true, O>;
```

Any number of signals (`sum(a, b, c)`): the last input of a call only. The body gets them as an array.

#### PortDecl.optional()

```ts
optional(): PortDecl<S, M, true>;
```

A call may leave it out, and the body then gets `undefined` (PKG-18): a key a sound listens to, `port.audio({ sidechain: true }).optional()`. An input only; none a call must give may come after it.

### setting

```ts
const setting: { asset, keymap, regions, key, number, int, bool, choice }
```

Declare a setting: `setting.int(12)`, `setting.choice(["sine", "tri"], "sine")`. `setting.asset()` names a file in the project's `assets/` (`"kick.wav"`), and `setting.keymap()` maps MIDI notes to such files (`{ 36: "kick.wav", 38: "snare.wav" }`; empty unless given): what a kernel reads. `setting.regions()` is a list of regions, a recording each with the notes, velocities and turn it plays on ([`Region`], PKG-15; empty unless given). `setting.key()` is a string that follows the key rule (ID-1), such as the channel a mixer channel goes to (`to: "drums"`). Any of them takes a label, as a control does: `setting.int(-1).label("sub octave")` (CARD-34).

#### setting.asset()

```ts
asset(): SettingDecl<string, true>;
asset(d: string): SettingDecl<string, false>;
```

A file's name in the song's `assets/` (`"kick.wav"`), or a pack's own file, from `file()`; with `d`, the one a call that leaves it out gets.

#### setting.keymap()

```ts
keymap(d?: Readonly<Record<number, string>>): SettingDecl<Readonly<Record<number, string>>, false>;
```

MIDI notes to files in `assets/`, `{ 36: "kick.wav", 38: "snare.wav" }`: `d`, or empty, unless given.

#### setting.regions()

```ts
regions(): SettingDecl<readonly Region[], false>;
```

A list of regions ([`Region`](#region)), each a recording with the notes, velocities and turn it plays on (PKG-15): empty unless given.

#### setting.key()

```ts
key(): SettingDecl<string, true>;
key(d: string): SettingDecl<string, false>;
```

A string that follows the key rule (ID-1), such as the bus channel a mixer channel goes to (`to: "drums"`).

#### setting.number()

```ts
number(): SettingDecl<number, true>;
number(d: number): SettingDecl<number, false>;
```

A number: `setting.number(1)`, a noise's seed.

#### setting.int()

```ts
int(): SettingDecl<number, true>;
int(d: number): SettingDecl<number, false>;
```

A whole number: `setting.int(8)`, a sampler's voices.

#### setting.bool()

```ts
bool(): SettingDecl<boolean, true>;
bool(d: boolean): SettingDecl<boolean, false>;
```

`true` or `false`: `setting.bool(false)`.

#### setting.choice()

```ts
choice<const T extends string>(options: readonly T[]): SettingDecl<T, true>;
choice<const T extends string>(options: readonly T[], d: T): SettingDecl<T, false>;
```

One of `options`, by its name: `setting.choice(["oneshot", "gate"], "oneshot")`.

### SettingDecl

```ts
class SettingDecl<T = unknown, R extends boolean = boolean> extends Labelled
```

A build-time value: changing one rebuilds the graph. Never a knob or a cell. `R` is whether a call must give it. `.label("sub octave")` names its row, as a control's names its knob (CARD-34).

#### SettingDecl.optional()

```ts
optional(): SettingDecl<T | undefined, false>;
```

Left out, it is `undefined`, with no default: `setting.asset().optional()`, a sampler with no file yet.

#### SettingDecl.label()

```ts
label(text: string): this;
```

Display text for its knob or its row; its name is the default.

### each()

```ts
function each<const E extends EntryDecl>(entry: E): EachDecl<E>;
```

A dictionary slot, such as the mixer's channels: `each({ in: port.audio(), db: control.db(0).optional() })`. The caller's keys are identity on purpose (ID-18) and follow the key rule (ID-1), since they name slots such as `channels.hats.db`. An entry may hold a dictionary of its own (`sends: each({ db: control.db(-12) })`, whose controls are `channels.vox.sends.verb.db`), left out when empty, and settings (`to: setting.key().optional()`). An entry may be a bare signal when it declares exactly one input (`kick: kick.out` is `{ in: kick.out }`), or a bare value when it declares no input and one control (`verb: db(-12)` is `{ db: db(-12) }`).

### EachDecl

```ts
class EachDecl<E extends EntryDecl = EntryDecl>
```

A dictionary slot: one entry per key the caller writes, each with these inputs, controls, dictionaries of its own and settings (PKG-6).

### signature()

```ts
function signature<F extends (...args: any[]) => any>(): Signature<F>;
```

The call signature editors show for a component, for typing only: its parameter names are what signature help shows. It lists the inputs `positional` doesn't name, then the `positional` slots, and leaves out the options object, which is added for you: `signature<(x: Audio, cutoff?: Value, q?: Value) => Audio>()`.

### Signature

```ts
class Signature<F>
```

For typing only: a call signature an editor shows, with its parameter names.

### Params

```ts
type Params = { readonly [name: string]: any };
```

What a component's body receives after its inputs: a signal per control, a value per setting.

### BodyParams

```ts
type BodyParams<D> = { readonly [K in keyof Ctls<D>]: BodyCtl<Ctls<D>[K]> } & { readonly [K in keyof Sets<D>]: SetArg<Sets<D>[K]> };
```

What a component's body receives after its inputs, typed from its descriptor.

### CallOptions

```ts
type CallOptions<D> = { [K in keyof Ctls<D>]?: ArgOf<D, K> } & { [K in keyof Sets<D>]?: ArgOf<D, K> } & (Bypassable<D> extends true
? { bypass?: boolean }
: {}) extends infer O
? { -readonly [K in keyof O]: O[K] }
: never;
```

The options object of a call: any control or setting by name. Resolved through `infer`, so an editor's signature help and hover list the options in the order declared (`{ time?: Value; mix?: Value }`) instead of naming this type with the whole descriptor as its argument.

### Call

```ts
type Call<D> = D extends { signature: Signature<infer F extends (...args: any[]) => any> }
? NeedsOptions<D> extends true
  ? (...args: Forms<Parameters<F>, CallOptions<D>>) => ReturnType<F>
  : F
: true extends IsUnion<Lead<D>>
  ? (...args: any[]) => Out<D>
  : NeedsOptions<D> extends true
    ? (...args: Forms<Derived<D>, CallOptions<D>>) => Out<D>
    : (...args: Derived<D>) => Out<D>;
```

The type of a component's calls: its signature at each length the required slots allow, each optionally followed by the options object; or the signature itself when no call needs one. Without a signature it is derived from the descriptor, unless several inputs lead the call, whose order the types can't tell: then any arguments are accepted.

### Kit

```ts
type Kit = { … };
```

A kit a drum names (KIT-3): its tracks, and its bus's fader in dB (0 when left out).

#### Kit.db

```ts
readonly db?: number | Quantity<"db">;
```

Its bus's fader, in dB: 0 when left out.

#### Kit.tracks

```ts
readonly tracks: readonly KitTrack[];
```

The tracks a new kit makes, in order.

### KitTrack

```ts
type KitTrack = { … };
```

One track of a kit (KIT-3): its name, and values of the instrument's controls, as a call takes them.

#### KitTrack.name

```ts
readonly name: string;
```

The new track's name.

### withUnit()

```ts
function withUnit<S extends Signal>(s: S, unit: Unit | undefined): S;
```

The same signal, marked with a unit so helpers like `osc.saw` know what it is.

### unitOf()

```ts
function unitOf(v: unknown): Unit | undefined;
```

The unit of a value, if known here.

### busOf()

```ts
function busOf(x: unknown): object | undefined;
```

The bus `x` reads, when `x` is a bus's export read as it is (`verb.out`): its handle, to `feed`. Otherwise undefined. std's mixer asks it of each channel's input (RENDER-34).

## Views and pictures (@m2/core)

### view

```ts
const view: { keys, scope, picture }
```

Declare a view in `editor.views` (CARD-16): `view.keys("regions")` (a `regions` or `keymap` setting), `view.scope()`, or `view.picture(…)`, a picture the sound draws (CARD-60). An envelope and a filter are std's pictures: `envelopePicture()` and `curvePicture()` in std/pictures (CARD-96, CARD-91).

#### view.keys()

```ts
keys<const K extends string>(regions: K): ViewDecl<{ regions: [K, "regions"]; }>;
```

A keyboard of which notes play which file, of the setting `regions` names: a `regions` or `keymap` setting of this sound.

#### view.scope()

```ts
scope(): ViewDecl<{}>;
```

The sound's wave as it plays, as a scope draws it.

#### view.picture()

```ts
picture<X extends Unit, Y extends Unit>(spec: { x: Axis<X>; y: Axis<Y>; live?: readonly Live[] | undefined; }): PictureDecl<X, Y>;
```

A picture this sound draws (CARD-60): its axes and its live layers. Its code, `draw` and `words`, is `component()`'s third argument, by the picture's name, typed by the descriptor (CARD-62): `component(desc, body, { curve: { draw: (v, p) => [...], words: (v) => "..." } })`.

### ViewDecl

```ts
class ViewDecl<V extends ViewNeeds = ViewNeeds>
```

A view (CARD-16): a picture over values the sound declares, which holds none of its own. `V` says, for types only, which names it draws and the kind each must be.

### axis

```ts
const axis: { lin, log, time }
```

A picture's axes (CARD-60): music2 draws each one's grid and labels. `axis.lin("db", -24, 24)`, `axis.log("hz", 20, 20000)` (it starts above 0), `axis.time(2)` (0 to 2 seconds). Each may end with `{ bare: true }` (2.5): drawn bare, with no grid and no numbers.

#### axis.lin()

```ts
lin<const U extends Unit>(unit: U, lo: number, hi: number, options?: AxisOptions | undefined): Axis<U>;
```

A straight axis in `unit`, from `lo` to `hi`: `axis.lin("db", -24, 24)`.

#### axis.log()

```ts
log<const U extends Unit>(unit: U, lo: number, hi: number, options?: AxisOptions | undefined): Axis<U>;
```

A log axis in `unit`, from `lo` (above 0) to `hi`: `axis.log("hz", 20, 20000)`.

#### axis.time()

```ts
time(seconds: number, options?: AxisOptions | undefined): Axis<"seconds">;
```

Time, from 0 to `seconds`: `axis.time(2)`.

### Axis

```ts
class Axis<U extends Unit = Unit>
```

A picture's axis (CARD-60). `U` is its unit, for types only.

### AxisOptions

```ts
type AxisOptions = { … };
```

An axis's options (CARD-60, from 2.5): `bare`, drawn with no grid and no numbers, for a picture whose shapes say their own words (a keyboard's keys, a pattern's notes).

#### AxisOptions.bare

```ts
readonly bare?: boolean;
```

Drawn with no grid and no numbers: the picture's shapes say their own words.

### live

```ts
const live: { spectrum, level, meter, history, playhead, scope }
```

A picture's live layers (CARD-73), at the call's input (`"in"`) or output (`"out"`): `live.spectrum("in", { tone: "faint" })`, `live.level("in", { on: "curve" })` (a dot riding the line named `curve`), `live.meter("reduction")`, `live.history(live.meter("reduction"))` (a `tone` of its own, as a spectrum's), `live.playhead("beat")`, `live.scope("out")`.

#### live.spectrum()

```ts
spectrum(at: "in" | "out", o?: { tone?: Tone | undefined; } | undefined): Live;
```

The sound's frequencies at the call's input (`"in"`) or output (`"out"`), as it plays.

#### live.level()

```ts
level(at: "in" | "out", o?: { on?: string | undefined; } | undefined): Live;
```

A dot at the sound's level at its input or output, riding the line `on` names (`p.line(…, { name })`).

#### live.meter()

```ts
meter(name: string): Live;
```

A bar of the meter `name` the sound's kernel sends: std's compress, limit and duck send `reduction`.

#### live.history()

```ts
history(of: Live, o?: { tone?: Tone | undefined; } | undefined): Live;
```

A level's or a meter's last seconds, across a time axis: `live.history(live.meter("reduction"))`.

#### live.playhead()

```ts
playhead(from: string): Live;
```

A line at the song's beat in the bar (`"beat"`), or at a meter's value, by its name.

#### live.scope()

```ts
scope(at: "in" | "out"): Live;
```

The sound's wave at its input or output, as a scope draws it.

### Live

```ts
class Live
```

A live layer (CARD-73): what moves with the sound, which music2 draws under the shapes.

### Tone

```ts
type Tone = "main" | "soft" | "faint";
```

How strongly a shape is drawn, in music2's greys: never a colour (CARD-61).

### Shape

```ts
type Shape = { … };
```

A shape `p` made (CARD-61).

#### Shape.kind

```ts
readonly kind: string;
```

What it is, as music2 draws it: a draw only gives back what `p` made.

### knob()

```ts
function knob<const N extends string>(name: N): KnobMove<N>;
```

For a dot's `moves`: `{ y: knob("ratio") }` moves the ratio as its knob's drag does (CARD-61).

### KnobMove

```ts
class KnobMove<N extends string = string>
```

A `moves` entry that moves its value as its knob's drag does, not on the axis (CARD-61).

#### KnobMove.name

```ts
readonly name: N;
```

The control it moves, by its name.

### Moves

```ts
type Moves<D = any, X extends Unit = Unit, Y extends Unit = Unit> = { … };
```

What a dot of `D`'s picture over axes in `X` and `Y` may move (CARD-61, CARD-62).

#### Moves.x

```ts
readonly x?: NamesOf<D, X> | KnobMove<NamesOf<D, Unit>>;
```

Dragged across: a control in the x axis's unit, or one moved as its knob is.

#### Moves.y

```ts
readonly y?: NamesOf<D, Y> | KnobMove<NamesOf<D, Unit>>;
```

Dragged up and down: a control in the y axis's unit, or one moved as its knob is.

#### Moves.wheel

```ts
readonly wheel?: NamesOf<D, Unit>;
```

Stepped by the wheel, ⌥↑ and ⌥↓: a number control.

#### Moves.toggles

```ts
readonly toggles?: NamesOf<D, SwitchKind>;
```

Flipped by a double-click, Enter or Space: a switch.

#### Moves.opens

```ts
readonly opens?: keyof GroupsOf<D> & string;
```

The tab it shows when picked: a group of the card.

#### Moves.mark

```ts
readonly mark?: string;
```

1 to 3 characters drawn on it.

#### Moves.off

```ts
readonly off?: boolean;
```

Drawn hollow.

### Painter

```ts
interface Painter<D = any, X extends Unit = Unit, Y extends Unit = Unit>
```

What `draw` draws with (CARD-61), typed by the descriptor and the picture's axes (CARD-62): every point in the axes' units, as one flat list `[x0, y0, x1, y1, …]`.

#### Painter.line()

```ts
line(points: readonly number[], o?: { tone?: Tone; name?: string }): Shape;
```

A line through the points; `name` lets a live layer ride it.

#### Painter.fill()

```ts
fill(points: readonly number[], o?: { base?: number; tone?: Tone }): Shape;
```

The shape the points close, or down to `base` on y.

#### Painter.bars()

```ts
bars(points: readonly number[], o?: { base?: number; tone?: Tone }): Shape;
```

A bar at each point, from `base` (0) to its y.

#### Painter.handle()

```ts
handle(x: number | null, y: number | null, moves: Moves<D, X, Y>): Shape;
```

A dot the musician drags: `moves` names the values it moves (CARD-70).

#### Painter.mark()

```ts
mark(axis: "x" | "y", at: number, words?: string): Shape;
```

A thin guide line across the picture at `at` on one axis.

#### Painter.label()

```ts
label(x: number, y: number, words: string): Shape;
```

A few words at a point.

#### Painter.play()

```ts
play(box: readonly [number, number, number, number], o: { note: number }): Shape;
```

A place, `[x0, y0, x1, y1]`, that plays `note` through audition when clicked (CARD-72).

#### Painter.part()

```ts
part(name: string, make: () => readonly Shape[]): Shape;
```

The shapes `make` draws, made again only when a value it read changed (CARD-64).

#### Painter.response

```ts
response: [X, Y] extends ["hz", "db"] ? (o?: { tone?: Tone; name?: string; level?: number }) => Shape : never;
```

The curve music2 measures from this sound itself (CARD-80): a click played through a copy of the call at these values, its gain at each frequency. Only on an `hz` x axis and a `db` y axis. `level` is the click's, in dB from −80 to −20 (−20 when left out): a quieter click stays under a sound's thresholds, so its compressors rest (2.5).

#### Painter.hit

```ts
hit: [X, Y] extends ["seconds", "bipolar"] ? (o?: { note?: number; seconds?: number; tone?: Tone }) => Shape : never;
```

One note's sound, as a copy of the call plays it at these values (CARD-80): `note` (60) held `seconds` (the x axis's end, 1 at most). Only on an x axis in `seconds` and a `bipolar` y axis.

#### Painter.rate

```ts
readonly rate: number;
```

The song's sample rate, in Hz (CARD-87): a kernel works its sums out at it, so a picture drawn from them does too (2.5). 48000 where no song plays (`m2 pack check`). Its words get it too.

### Heard

```ts
type Heard = { … };
```

What a picture's words read besides its values (CARD-87): the song's sample rate, as the draw's `p.rate`.

#### Heard.rate

```ts
readonly rate: number;
```

The song's sample rate, in Hz: 48000 where no song plays (`m2 pack check`).

### Played

```ts
type Played<D = any> = {
  readonly [N in keyof Ctls<D> as [KindOf<Ctls<D>[N]>] extends [never] ? never : N]: PlayedOf<KindOf<Ctls<D>[N]>> | null;
} & { readonly [N in keyof Sets<D>]: Extract<SetArg<Sets<D>[N]>, number | string | boolean> | null };
```

What plays, by the name of each of the card's values (CARD-63): a control's number in its base unit, a choice's name or a switch's true or false, a setting's value; each null under a cable, where the code works it out, or for a setting no picture reads (regions). Read only.

### PictureCode

```ts
type PictureCode<D = any, X extends Unit = Unit, Y extends Unit = Unit> = { … };
```

A picture's code (CARD-60): its draw and its words, typed by the descriptor (CARD-62).

#### PictureCode.draw

```ts
draw: (v: Played<D>, p: Painter<D, X, Y>) => readonly Shape[];
```

The picture's shapes at the values that play (`v`), each made with `p`.

#### PictureCode.words

```ts
words: (v: Played<D>, p: Heard) => string;
```

The picture in one sentence, 1 to 400 characters on one line, at the same values.

### Pictures

```ts
type Pictures<D> = { [K in keyof PicturesIn<D>]: PicturesIn<D>[K] extends PictureDecl<infer X, infer Y> ? PictureCode<D, X, Y> : never };
```

`component()`'s third argument: each picture's code, by its name (CARD-60).

### PictureDecl

```ts
class PictureDecl<X extends Unit = Unit, Y extends Unit = Unit> extends ViewDecl<{}>
```

A picture (CARD-60), over axes in `X` and `Y`, for types only. Its code is `component()`'s third argument.

## std/control

Modulation and masks.

### lfo()

```ts
lfo(beats: Control<"beats">): Control<"unit01">
```

A beat-synced LFO, 0..1. `beats` is song time (`time.beats` from the track context); `period` is how many beats one cycle lasts.

Its id is `std:lfo`.

A call may end with an options object of any of `period`, `phase` and `shape`.

| Name | Is | Declared as |
|---|---|---|
| `beats` | input | `port.control("beats")` |
| `period` | control | `control.beats(1).range(1 / 16, 16).log()` |
| `phase` | control | `control.frac(0).range(0, 1).smooth()` |
| `shape` | setting | `setting.choice(["sine", "tri", "saw", "square"], "sine")` |

### when()

```ts
when<S extends Signal>(mask: Value, x: S): S
```

`x` where `mask` is 1, silence (or zero) where it is 0.

Its id is `std:when`.

| Name | Is | Declared as |
|---|---|---|
| `x` | input | `port.any()` |
| `mask` | control | `control.frac().range(0, 1).smooth()` |

### choose()

```ts
choose<S extends Signal>(mask: Value, a: S, b: S): S
```

`a` normally, `b` where `mask` is 1. Same as `blend(a, b, mask)`.

Its id is `std:choose`.

| Name | Is | Declared as |
|---|---|---|
| `a` | input | `port.any()` |
| `b` | input | `port.any()` |
| `mask` | control | `control.frac().range(0, 1).smooth()` |

It exports [`blend`](#blend), [`range`](#range) and [`xrange`](#xrange) of `std/math` too.

## std/dsp

Oscillators, envelopes, filters and amplifiers, and `mono` to play one note at a time: the blocks a voice of your own is made of.

### osc

```ts
const osc: { sine, saw, square, tri }
```

The oscillators: a wave at `freq`, a frequency (`hz(220)`) or a pitch in semitones, such as a note's `pitch`, which they make a frequency. 440 Hz unless given.

#### osc.sine()

```ts
osc.sine(freq?: Value): Audio
```

A sine wave: the purest tone, with no overtones.

Its id is `std:sine`.

| Name | Is | Declared as |
|---|---|---|
| `freq` | control | `control.hz(440).range(20, 20000).log().accepts("semitones", 0, 127)` |

#### osc.saw()

```ts
osc.saw(freq?: Value): Audio
```

A sawtooth wave: bright and buzzy, every overtone in it, the synth's classic to filter.

Its id is `std:saw`.

| Name | Is | Declared as |
|---|---|---|
| `freq` | control | `control.hz(440).range(20, 20000).log().accepts("semitones", 0, 127)` |

#### osc.square()

```ts
osc.square(freq?: Value, width?: Value): Audio
```

A square wave, hollow, its odd overtones in it; a `width` away from 0.5 makes a thinner pulse.

Its id is `std:square`.

A call may end with an options object of any of `freq` and `width`.

| Name | Is | Declared as |
|---|---|---|
| `freq` | control | `control.hz(440).range(20, 20000).log().accepts("semitones", 0, 127)` |
| `width` | control | `control.frac(0.5).range(0.05, 0.95).smooth()` |

#### osc.tri()

```ts
osc.tri(freq?: Value): Audio
```

A triangle wave: soft, between a sine and a square.

Its id is `std:tri`.

| Name | Is | Declared as |
|---|---|---|
| `freq` | control | `control.hz(440).range(20, 20000).log().accepts("semitones", 0, 127)` |

### noise()

```ts
noise(seed?: number): Audio
```

White noise. The same seed always gives the same noise.

Its id is `std:noise`.

| Name | Is | Declared as |
|---|---|---|
| `seed` | setting | `setting.number(1)` |

### adsr()

```ts
adsr(gate: Value): Control<"unit01">
```

Attack/decay/sustain/release envelope, 0..1, driven by a gate such as `note.gate`.

Its id is `std:adsr`.

A call may end with an options object of any of `attack`, `decay`, `sustain` and `release`.

| Name | Is | Declared as |
|---|---|---|
| `gate` | input | `port.control("unit01")` |
| `attack` | control | `control.secs(0.005).range(0.001, 10).log()` |
| `decay` | control | `control.secs(0.2).range(0.001, 10).log()` |
| `sustain` | control | `control.frac(0.7).range(0, 1)` |
| `release` | control | `control.secs(0.2).range(0.001, 10).log()` |

### follow()

```ts
follow(x: Audio): Control<"unit01">
```

Envelope follower: how loud `x` is right now, 0..1.

Its id is `std:follow`.

A call may end with an options object of any of `attack` and `release`.

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio({ sidechain: true })` |
| `attack` | control | `control.secs(0.002).range(0.0001, 1).log()` |
| `release` | control | `control.secs(0.12).range(0.001, 5).log()` |

### svf

```ts
const svf: { lowpass, bandpass, highpass }
```

The state-variable filter, by its outputs: the same filters as std/filter's, for a voice of your own, without a card's picture. `q` is its resonance: 0.707 is flat, higher rings at the cutoff.

#### svf.lowpass()

```ts
svf.lowpass(x: Audio, cutoff?: Value, q?: Value): Audio
```

Darker: removes the highs above `cutoff`.

Its id is `std:svf-lowpass`.

A call may end with an options object of any of `cutoff`, `q` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `cutoff` | control | `control.hz(1000).range(20, 20000).log().smooth()` |
| `q` | control | `control.scalar(0.707).range(0.3, 20).log().smooth()` |

#### svf.bandpass()

```ts
svf.bandpass(x: Audio, cutoff?: Value, q?: Value): Audio
```

Keeps only a band around `cutoff`; a higher `q` makes it narrower.

Its id is `std:svf-bandpass`.

A call may end with an options object of any of `cutoff`, `q` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `cutoff` | control | `control.hz(1000).range(20, 20000).log().smooth()` |
| `q` | control | `control.scalar(0.707).range(0.3, 20).log().smooth()` |

#### svf.highpass()

```ts
svf.highpass(x: Audio, cutoff?: Value, q?: Value): Audio
```

Thinner: removes the lows below `cutoff`.

Its id is `std:svf-highpass`.

A call may end with an options object of any of `cutoff`, `q` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `cutoff` | control | `control.hz(1000).range(20, 20000).log().smooth()` |
| `q` | control | `control.scalar(0.707).range(0.3, 20).log().smooth()` |

### vca()

```ts
vca(x: Audio, gain?: Value): Audio
```

Multiply audio by a gain (an envelope, a mask, a number).

Its id is `std:vca`.

A call may end with an options object of any of `gain` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `gain` | control | `control.linear(1).range(0, 2).smooth()` |

### gain()

```ts
gain(x: Audio, db?: Value): Audio
```

Gain in dB.

Its id is `std:gain`. The editor lists it as an effect, under Utility: "Volume: louder or quieter, in dB".

A call may end with an options object of any of `db` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `db` | control | `control.db(0).range(-60, 12)` |

### pan()

```ts
pan(x: Audio, position?: Value): Audio
```

Place it from -1 (left) to 1 (right): a mono sound is panned into stereo, a stereo one balanced.

Its id is `std:pan`. The editor lists it as an effect, under Utility: "Places a mono sound left or right".

A call may end with an options object of any of `position` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `position` | control | `control.bipolar(0).range(-1, 1).smooth()` |

### Voice

```ts
type Voice = { … };
```

What a voice plays: the note's pitch (in semitones, the pitch wheel in it), gate and velocity, and the mod wheel, as `poly` gives them.

#### Voice.pitch

```ts
pitch: Control<"semitones">;
```

The note's pitch, in semitones (60 is middle C), sliding as `glide` says.

#### Voice.gate

```ts
gate: Control<"unit01">;
```

1 while a note is held, 0 once all are let go: what an envelope follows.

#### Voice.velocity

```ts
velocity: Control<"unit01">;
```

How hard the note was played, 0 to 1.

#### Voice.modWheel

```ts
modWheel: Control<"unit01">;
```

The lane's mod wheel, 0 to 1.

### mono()

```ts
function mono(notes: Events, voice: (note: Voice) => Audio, opts?: { glide?: Value }): Audio;
```

Play `voice` one note at a time: `poly` in `"legato"` mode, without retriggering. The latest note wins. One that starts while another is still held slides to its pitch over `glide` (seconds) and keeps the envelopes going (legato); notes that only touch start again, their envelopes from where they are. When the note sounding ends while older ones are still held, the newest of those sounds again, sliding back to it (an 808's slide up and back). Notes that start together count as one, the last of them.

## std/filter

Filters to put after any sound, built on the state-variable filter.

Each takes the audio first, then the cutoff in Hz and an optional resonance `q` (0.707 is flat; higher rings at the cutoff): `lowpass(x, 1000)`, `lowpass(x, 1000, 2)` or `lowpass(x, { q: 2 })`. Both are knobs, written or left out.

Each card's face is its curve, measured from the filter's own sound (CARD-91): one dot moves the cutoff across and the q up and down (and by the wheel), over the sound's spectrum as it plays.

### lowpass()

```ts
lowpass(x: Audio, cutoff?: Value, q?: Value): Audio
```

Darker: removes the highs above `cutoff`.

Its id is `std:lowpass`. The editor lists it as an effect, under Filter: "Darker: removes the highs above the cutoff".

A call may end with an options object of any of `cutoff`, `q` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `cutoff` | control | `control.hz(1000).range(20, 20000).log().smooth()` |
| `q` | control | `control.scalar(0.707).range(0.3, 20).log().smooth()` |

### highpass()

```ts
highpass(x: Audio, cutoff?: Value, q?: Value): Audio
```

Thinner: removes the lows below `cutoff`.

Its id is `std:highpass`. The editor lists it as an effect, under Filter: "Thinner: removes the lows below the cutoff".

A call may end with an options object of any of `cutoff`, `q` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `cutoff` | control | `control.hz(1000).range(20, 20000).log().smooth()` |
| `q` | control | `control.scalar(0.707).range(0.3, 20).log().smooth()` |

### bandpass()

```ts
bandpass(x: Audio, cutoff?: Value, q?: Value): Audio
```

Keeps only a band around `cutoff`; a higher `q` makes it narrower.

Its id is `std:bandpass`. The editor lists it as an effect, under Filter: "Keeps only a band around the cutoff, like a telephone".

A call may end with an options object of any of `cutoff`, `q` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `cutoff` | control | `control.hz(1000).range(20, 20000).log().smooth()` |
| `q` | control | `control.scalar(0.707).range(0.3, 20).log().smooth()` |

### notch()

```ts
notch(x: Audio, cutoff?: Value, q?: Value): Audio
```

Cuts a narrow band out around `cutoff`: the lowpass and highpass of one filter, summed.

Its id is `std:notch`. The editor lists it as an effect, under Filter: "Cuts a narrow band out around the cutoff".

A call may end with an options object of any of `cutoff`, `q` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `cutoff` | control | `control.hz(1000).range(20, 20000).log().smooth()` |
| `q` | control | `control.scalar(0.707).range(0.3, 20).log().smooth()` |

## std/fx

The effects mixing needs (PKG-17): EQ, compression, a limiter and ducking. The effects that colour a sound (delay, reverb, chorus, drive …) are the pack @m2/effects.

Each listed effect declares an `editor.category`, so the editor offers it after any audio and writes its `insert` when it is added. A control is `.smooth()` when its kernel reads it every sample without smoothing it, so a step would click (PKG-14); the others' kernels smooth their controls themselves, or read them once per block.

Their cards' faces (CARD-92 to CARD-94): eq3's curve, measured from its own sound, with a dot for each band; the compressor's transfer curve, drawn from its own sum since a compressor's sound changes with its level (D13), with the live level riding it and how far it turns down, from its own meter (D8), and its last seconds in and out beside it; the duck's how far; the limiter's ceiling over its last seconds, to drag (CARD-143).

### duck()

```ts
duck(x: Audio, side?: Value): Audio
```

Turn `x` down by `depth` dB while `side` is high: `duck(bass.out, kick.env)`, or `follow(kick.out)` for a track with no `env`. With no `side` (as + Effect adds it, until its card picks what it listens to) it plays `x` as it is, bit for bit (PKG-19).

Its id is `std:duck`. The editor lists it as an effect, under Dynamics: "Turns the sound down while another track plays: pick it in Listens to".

A call may end with an options object of any of `depth` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `side` | input | `port.control("unit01", { sidechain: true }).optional()` |
| `depth` | control | `control.db(-8).range(-60, 0)` |

### limit()

```ts
limit(x: Audio, ceiling?: Value): Audio
```

Peak limiter with a hard ceiling in dB.

Its id is `std:limit`. The editor lists it as an effect, under Dynamics: "Stops peaks from clipping".

A call may end with an options object of any of `ceiling` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `ceiling` | control | `control.db(-1).range(-24, 0)` |

### compress()

```ts
compress(x: Audio, key?: Audio): Audio
```

Compressor: above `threshold` (dB) the level rises only 1/`ratio` as fast, so loud and quiet moments even out. `attack` and `release` (seconds) are how fast it grabs and lets go; `makeup` (dB) brings the level back up. It hears its own sound, or a key given after it: `compress(bass.out, kick.out)` turns the bass down only while the kick plays (PKG-19).

Its id is `std:compress`. The editor lists it as an effect, under Dynamics: "Evens out loud and quiet moments so the sound sits steady".

A call may end with an options object of any of `threshold`, `ratio`, `attack`, `release`, `makeup` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `key` | input | `port.audio({ sidechain: true }).optional()` |
| `threshold` | control | `control.db(-18).range(-60, 0)` |
| `ratio` | control | `control.scalar(3).range(1, 20).log()` |
| `attack` | control | `control.secs(0.01).range(0.0001, 1).log()` |
| `release` | control | `control.secs(0.15).range(0.001, 5).log()` |
| `makeup` | control | `control.db(0).range(0, 24)` |

### eq3()

```ts
eq3(x: Audio): Audio
```

Three-band EQ: `low`, `mid` and `high` in dB (0 leaves the sound alone), around `lowFreq`, `midFreq` and `highFreq` in Hz.

Its id is `std:eq3`. The editor lists it as an effect, under EQ: "Bass, middle and treble, each up or down in dB".

A call may end with an options object of any of `low`, `mid`, `high`, `lowFreq`, `midFreq`, `highFreq` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `low` | control | `control.db(0).range(-60, 24)` |
| `mid` | control | `control.db(0).range(-60, 24)` |
| `high` | control | `control.db(0).range(-60, 24)` |
| `lowFreq` | control | `control.hz(200).range(20, 20000).log().label("low frequency")` |
| `midFreq` | control | `control.hz(1000).range(20, 20000).log().label("mid frequency")` |
| `highFreq` | control | `control.hz(4000).range(20, 20000).log().label("high frequency")` |

## std/math

Arithmetic on signals and unit conversions.

Results keep the unit of their inputs where it is known, so `add(note.pitch, 12)` is still a pitch and `osc.saw` converts it to a frequency.

The generic helpers declare every slot positional, so their calls keep their type parameters: `scale(x, 0.5)` is audio when `x` is.

### add()

```ts
add<S extends Signal>(a: S | Value, b: S | Value): S
```

`a + b`: two audio signals, or two controls of the same unit.

Its id is `std:add`.

| Name | Is | Declared as |
|---|---|---|
| `a` | control | `control.any().smooth()` |
| `b` | control | `control.any().smooth()` |

### scale()

```ts
scale<S extends Signal>(x: S | Value, by?: Value): S
```

`x × by` (a gain). Works on audio and on controls.

Its id is `std:scale`.

| Name | Is | Declared as |
|---|---|---|
| `x` | input | `port.any()` |
| `by` | control | `control.linear(1).range(0, 2).smooth()` |

### blend()

```ts
blend<S extends Signal>(a: S | Value, b: S | Value, m: Value): S
```

Crossfade: `a` where `m` is 0, `b` where it is 1.

Its id is `std:blend`.

| Name | Is | Declared as |
|---|---|---|
| `a` | control | `control.any().smooth()` |
| `b` | control | `control.any().smooth()` |
| `m` | control | `control.frac().range(0, 1).smooth()` |

### sum()

```ts
sum<S extends Signal>(...xs: S[]): S
```

Sum any number of signals of the same kind.

Its id is `std:sum`.

| Name | Is | Declared as |
|---|---|---|
| `xs` | input | `port.any().many()` |

### mtof()

```ts
mtof(pitch: Value): Control<"hz">
```

Pitch in semitones (60 = middle C) to frequency. A node, so a written pitch stays editable.

Its id is `std:mtof`.

| Name | Is | Declared as |
|---|---|---|
| `pitch` | control | `control.semis().range(0, 127)` |

### range()

```ts
range(x: Value, lo: Value, hi: Value): Control
```

Map a 0..1 control onto lo..hi.

Its id is `std:range`.

| Name | Is | Declared as |
|---|---|---|
| `x` | input | `port.control("unit01")` |
| `lo` | control | `control.any().smooth()` |
| `hi` | control | `control.any().smooth()` |

### xrange()

```ts
xrange(x: Value, lo: Value, hi: Value): Control
```

Map a 0..1 control onto lo..hi exponentially, which sounds even for frequencies.

Its id is `std:xrange`.

| Name | Is | Declared as |
|---|---|---|
| `x` | input | `port.control("unit01")` |
| `lo` | control | `control.any().smooth()` |
| `hi` | control | `control.any().smooth()` |

## std/mix

Summing tracks into the master.

### Send

```ts
type Send = Value | { db?: Value; pre?: boolean };
```

A send to a bus channel: its level (dB), after the channel's pan and fader, or before them with `pre: true`.

### Channel

```ts
type Channel = Audio | { in: Audio; db?: Value; pan?: Value; sends?: Record<string, Send>; to?: string };
```

A mixer channel: its audio, or its audio with a gain (dB), a pan, sends to bus channels, and `to`, the bus channel it goes to instead of the master.

### mixer()

```ts
mixer(channels: Record<string, Channel>): Audio
```

Sum channels, each with a gain (dB, 0 when left out) and an optional pan (a stereo channel is balanced). −96 dB or lower is silence. No channels is silence. Each channel's key names it, so `hats.db` is the hats fader (PKG-6).

A channel that reads a bus (`verb: verb.out`) is that bus's channel: the mixer feeds the bus what the other channels send it (`sends: { verb: db(-12) }`, after the fader unless `pre: true`) and the channels that go to it (`to: "drums"`, instead of the master), summed in key order, or silence (RENDER-34). A bus that would feed itself is refused, naming the loop.

Its id is `std:mixer`.

| Name | Is | Declared as |
|---|---|---|
| `channels` | each | one entry for each key: `channels.<key>` |
| `channels.<key>.in` | input | `port.audio()` |
| `channels.<key>.db` | control | `control.db(0).range(-60, 12)` |
| `channels.<key>.pan` | control | `control.bipolar(0).range(-1, 1).optional().smooth()` |
| `channels.<key>.sends` | each | one entry for each key: `channels.<key>.sends.<key>` |
| `channels.<key>.sends.<key>.db` | control | `control.db(-12).range(-60, 6)` |
| `channels.<key>.sends.<key>.pre` | setting | `setting.bool(false)` |
| `channels.<key>.to` | setting | `setting.key().optional()` |

### master()

```ts
master(x: Audio): Audio
```

The end of the chain: a gain (dB), then a limiter so the song never clips. −96 dB or lower is silence.

Its id is `std:master`.

A call may end with an options object of any of `db`, `ceiling` and `bypass` (`true` turns it off).

| Name | Is | Declared as |
|---|---|---|
| `in` | input | `port.audio()` |
| `db` | control | `control.db(0).range(-60, 12)` |
| `ceiling` | control | `control.db(-1).range(-24, 0)` |

## std/pictures

The pictures sounds share (CARD-90): their axes, and the shapes drawn from a sound's own maths where music2 can't measure it. TypeScript only: no kernel, nothing the song plays. Packs and songs import it as any std module: `import { envelope } from "std/pictures"`.

A picture is two parts (CARD-60): its declaration in `editor.views`, made here by a `…Picture()` function (its axes and its live layers), and its code in `component()`'s third argument, whose `draw` calls the shape functions here. Every shape function takes the card's `p`, so TypeScript checks the names of the values each dot moves against the sound's own descriptor (CARD-62).

| Picture | Declared by | Drawn by |
|---|---|---|
| a curve across frequency, measured from the sound (an EQ, a filter) | `curvePicture()` | `p.response()` and dots |
| how a compressor turns loud sounds down: level in across, level out up | `transferPicture()` | `transfer(p, v, names)` |
| how far a sound is turned down, as it plays, over the last 3 s | `reductionPicture()` | `reduction(p, …)` |
| an envelope: how loud a note is over time | `envelopePicture()` | `envelope(p, v, names)` |
| an LFO's shape over one bar, with the song's playhead | `lfoPicture()` | `lfo(p, v, names)` |

### Num

```ts
type Num<D> = NonNullable<Moves<D>["wheel"]>;
```

The name of one of the sound's number controls: what a dot moves by the wheel, or as its knob (CARD-62).

### Across

```ts
type Across<D, U extends Unit> = NonNullable<Moves<D, U, U>["x"]>;
```

What a dot may move along an axis in `U`: a control in that unit, or `knob(name)` (CARD-62).

### In

```ts
type In<D, U extends Unit> = Extract<Across<D, U>, string>;
```

The name of one of the sound's controls in `U` (CARD-62): a time in seconds, a q, a level from 0 to 1.

### Read

```ts
type Read<D> = Extract<keyof Played<D>, string>;
```

The name of one of the sound's values a picture only reads (CARD-63): a control's or a setting's.

### Values

```ts
type Values = { readonly [k: string]: unknown };
```

What plays, by the name of each of the card's values (CARD-63), as a shape function reads it.

### figures()

```ts
function figures(v: number): string;
```

A number in plain words: at most three figures, a minus sign as taste.md writes it.

### hzWords()

```ts
hzWords(hz: number): string;
```

A frequency in words: "800 Hz", "2.4 kHz".

### dbWords()

```ts
dbWords(db: number): string;
```

A level in words: "−3.5 dB".

### secondsWords()

```ts
secondsWords(s: number): string;
```

A time in words: "5 ms", "1.2 s".

### known()

```ts
function known(v: Values, name: string, what: string): number;
```

The number `v` holds by `name` (CARD-63), shared by every pack's pictures: one a cable sets or the code works out (null) greys the picture, saying which; a name the sound hasn't got says so.

### curvePicture()

```ts
function curvePicture(o?: { range?: number; live?: boolean }): PictureDecl<"hz", "db">;
```

A curve across frequency (CARD-91): 20 Hz to 20 kHz on a log scale, ±`range` dB (24), and, unless `live` is false, the sound's spectrum under it as it plays, faint before the sound and full after.

### KNEE

```ts
const KNEE = 6;
```

The compressor's soft knee, in dB around its threshold: std:compress's own (KNEE, fx.rs).

### turnedDown()

```ts
function turnedDown(over: number, ratio: number, knee?: number): number;
```

How many dB a compressor turns a steady level `over` dB above its threshold down, at `ratio`, with a soft knee `knee` dB wide: the kernel's own sum (std:compress), so the picture is the sound.

### transferPicture()

```ts
function transferPicture(o?: { meter?: string }): PictureDecl<"db", "db">;
```

How a compressor treats a steady sound (CARD-93): the level going in across, from −60 to 0 dB, and the level coming out up, from −60 to +12 dB. Its live dot rides the curve at the level going in, as it plays, and `meter` (`reduction`), how far it turns down, is a bar at its right, from 0 dB up.

### transfer()

```ts
function transfer<D>(
  p: Painter<D, "db", "db">,
  v: { readonly [k: string]: unknown },
  names: { threshold: Across<D, "db">; ratio: In<D, "scalar">; makeup: string },
): Shape[];
```

A compressor's transfer curve (CARD-93), from its own sum (`turnedDown`): the line `transfer`, a faint line where in is out, a dot at the threshold's knee that moves the threshold across, and a dot on the line above the knee, halfway to 0 dB in, that moves the ratio across, as its knob's drag does (to the right, more), and by the wheel. The makeup is its knob's.

### ratioAt()

```ts
ratioAt(threshold: number): number;
```

Where the ratio's dot sits on the line, in dB going in: halfway from the threshold's knee to 0 dB, past the knee.

### transferWords()

```ts
function transferWords(v: { readonly [k: string]: unknown }, names: { threshold: string; ratio: string; makeup: string }): string;
```

What `transfer` draws, in words.

### reductionPicture()

```ts
function reductionPicture(o?: { most?: number; meter?: string }): PictureDecl<"seconds", "db">;
```

How far a sound is turned down, as it plays (CARD-94): a meter's bar at its right, and its last 3 seconds as a line, from 0 dB at the foot to `most` dB (24) at the top. `meter` names the meter the sound's kernel sends (std's compress, limit and duck send `reduction`, ABI-14).

### reduction()

```ts
function reduction<D>(p: Painter<D, "seconds", "db">, o?: { most?: number | null; top?: number }): Shape[];
```

A reduction picture's shapes (CARD-94): a guide line at `most`, the most it may turn down, when the sound has one (a duck's depth), with its words.

### historyPicture()

```ts
function historyPicture(o?: { most?: number; meter?: string }): PictureDecl<"seconds", "db">;
```

The last 3 seconds of a dynamics effect (CARD-93): the level going in (faint) and coming out, in dB below 0, and how far it turned the sound down (its `meter`), above 0 dB, up to `most` (24). Every layer is on the picture's own axis (CARD-103).

### envelopePicture()

```ts
function envelopePicture(): PictureDecl<"seconds", "unit01">;
```

An envelope (CARD-96): how loud a note is over time, in seconds across, from its start to the end of its release, and its level from 0 to 1 up. Its x axis is one of time, so the window draws it from 0 to the end of the release, whatever its length, and holds that while a corner is dragged (CARD-102).

### holdOf()

```ts
holdOf(attack: number, decay: number): number;
```

How long an envelope's picture holds its sustain: a quarter of the attack and decay, 50 ms at least (CARD-96).

### envelope()

```ts
function envelope<D>(
  p: Painter<D, "seconds", "unit01">,
  v: { readonly [k: string]: unknown },
  names: { attack: In<D, "seconds">; decay: In<D, "seconds">; sustain: In<D, "unit01">; release: In<D, "seconds"> },
): Shape[];
```

An envelope's shape (CARD-96), in seconds, as std:adsr plays it: a straight rise over the attack, then a fall toward the sustain that has come 60 dB of the way in the decay, held a while (`holdOf`), then a fall to silence that has come 60 dB in the release. Its three dots, each moving its time across in seconds, from where it was: the peak the attack, the decay's corner the decay (and the sustain up and down), the end the release. Its times are controls in seconds, its sustain a level from 0 to 1 (checked by type, CARD-62, and as it draws, CARD-65).

### envelopeWords()

```ts
function envelopeWords(v: { readonly [k: string]: unknown }, names: { attack: string; decay: string; sustain: string; release: string }): string;
```

What `envelope` draws, in words.

### LFO_BEATS

```ts
const LFO_BEATS = 4;
```

The least an LFO's picture shows, in beats: whole cycles of it, at least a bar of 4/4.

### lfoPicture()

```ts
function lfoPicture(): PictureDecl<"beats", "unit01">;
```

An LFO's shape (CARD-98): whole cycles of it across, in beats from the song's first, 0 to 1 up, and the song's playhead on it as it plays. Its x axis is one of beats, so the window draws it to the end of its last cycle and its playhead goes round with the song's beat (CARD-102, CARD-104).

### lfoAt()

```ts
function lfoAt(shape: string, p: number): number;
```

Where an LFO of `shape` is at phase `p` (0 to 1), from 0 to 1: std:lfo's own sum.

### lfoSpan()

```ts
lfoSpan(period: number): number;
```

How many beats an LFO of `period` is drawn over: the fewest whole cycles that reach a bar of 4/4.

### lfo()

```ts
function lfo<D>(
  p: Painter<D, "beats", "unit01">,
  v: { readonly [k: string]: unknown },
  names: { period: Across<D, "beats">; shape: string; phase: string },
): Shape[];
```

An LFO's shape (CARD-98), from the song's first beat: the kernel's own sum at each beat (its phase the beat over the period, plus its phase), over whole cycles (`lfoSpan`), so the song's beat, gone round the picture, is where the LFO is, whatever its period; and a dot at the end of its first cycle that moves the period across.

### lfoWords()

```ts
function lfoWords(v: { readonly [k: string]: unknown }, names: { period: string; shape: string }): string;
```

What `lfo` draws, in words.

### ceilingPicture()

```ts
function ceilingPicture(): PictureDecl<"seconds", "db">;
```

A limiter's last 3 seconds (CARD-143): the level going in (faint) and coming out, from −36 dB at the foot to +6 dB at the top, on the picture's own axis in dB (CARD-103). How far it turned down is the gap between the two where the sound going in rises past the ceiling: drawn above 0 dB on the same axis, it put the ceiling's line on the 0 dB one (review U11).

### ceiling()

```ts
function ceiling<D>(p: Painter<D, "seconds", "db">, v: { readonly [k: string]: unknown }, names: { ceiling: In<D, "db"> }): Shape[];
```

A ceiling's shapes (CARD-143): a guide line at the right edge (now), the ceiling's line, and a dot on it, in the middle, that moves the ceiling up and down, under the pointer. Its ceiling is a control in dB (checked by type, CARD-62).

## std/sampler

Plays audio files by note.

One engine, in up to `voices` voices. Give it one file, `sample`, in the song's `assets/` folder: every note plays it, sped up or slowed down by how far the note is from `root` (an octave up plays it twice as fast). Or give it `zones`, a file for each root note: each covers from its root up to the next zone's root (the lowest down to note 0 too), and a note plays the zone it falls in. `zones` wins when both are written. Those two play through the `std:sampler` kernel.

Or give it `regions` (PKG-15), the way recorded instruments are mapped: a file each, with the notes (`keys`), how hard (`velocity`) and in which turn (`round_robin`) it plays, whether it plays when the note starts or when it ends (`trigger`), a `loop` held while the note is, and its own `tune`, `volume`, `pan` and `offset`. Every region that matches a note plays (PKG-16), through the `std:regions` kernel. Give one of `sample`, `zones` and `regions`.

A region in a choke group (`group`) cuts, when it starts, every region whose `off_by` is that group, in any voice, in 4 ms (PKG-16, rule 8): a closed hat cutting an open one, as SFZ's `group` and `off_by` do. A voice hears the others' starts through marks made outside the voices.

A note picks its file by its pitch as written: a key struck while the pitch wheel is up plays its own recording, bent, never its neighbour's (PKG-16, rule 1). Each voice tells its kernel what is added to its note's pitch, `bend`.

A region's turn (`round_robin`) counts the notes the lane has started (`turns: "lane"`, the default), or each key's own (`turns: "key"`, as SFZ does): a kick and a snare that alternate on one lane then each take their own turns.

`mode: "oneshot"` (the default) plays the whole file however short the note, as drum hits and chops want; `"gate"` stops with the note, fading out over `release`. `velocity` is how much a note's velocity changes its level: 1 (the default) follows it all the way, 0 not at all. With no file it plays silence: drop a WAV on its card in the app to give it one.

### sampler()

```ts
sampler(notes: Events): Audio
```

A sampler: one WAV file on every note, pitched by the note, a file for each range of notes, or regions.

Its id is `std:sampler`. The editor lists it as an instrument, under Sampler: "Plays a WAV file on every note, pitched by the note: drop a WAV on its card".

A call may end with an options object of any of `tune`, `level`, `attack`, `release`, `velocity`, `sample`, `root`, `zones`, `regions`, `mode`, `voices` and `turns`.

| Name | Is | Declared as |
|---|---|---|
| `notes` | input | `port.notes()` |
| `tune` | control | `control.semis(0).range(-24, 24)` |
| `level` | control | `control.db(0).range(-24, 12)` |
| `attack` | control | `control.secs(0).range(0, 2)` |
| `release` | control | `control.secs(0.05).range(0, 5)` |
| `velocity` | control | `control.frac(1).range(0, 1)` |
| `sample` | setting | `setting.asset().optional()` |
| `root` | setting | `setting.int(60).label("root note")` |
| `zones` | setting | `setting.keymap()` |
| `regions` | setting | `setting.regions()` |
| `mode` | setting | `setting.choice(["oneshot", "gate"], "oneshot")` |
| `voices` | setting | `setting.int(8)` |
| `turns` | setting | `setting.choice(["lane", "key"], "lane")` |
