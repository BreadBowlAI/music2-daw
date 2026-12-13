<!-- Made by ci/reference.mjs from core/web/js/index.d.ts, core/web/js/vite.d.ts and core/web/client.d.ts: change their doc comments there, then run ci/guide.sh gen. -->
# @music2/web reference

**In short**
- Every export of `@music2/web`, the package that plays music2 songs in a web page or a game: each function and its options, each method, property and event of what it gives, and what it throws.
- Each is its TypeScript, then what it does. How to use them, with examples: [A song in your web page](web-page.md) and [Sound and music for a web game](games.md).
- This page is made from `core/web/js/index.d.ts`, `core/web/js/vite.d.ts` and `core/web/client.d.ts`, their TypeScript and doc comments, by `ci/guide.sh gen`: it says what this version of music2 takes.

A page imports what it calls from `@music2/web` (`import { gameAudio } from "@music2/web"`), a game's `vite.config.ts` the plugin from `@music2/web/vite`, and a game's TypeScript knows a song's import (`?music2`) from `@music2/web/client`. A number is in the unit its words say: beats are quarter notes, from the song's start.

## Contents

- [@music2/web](#music2web): [`open()`](#open), [`OpenOptions`](#openoptions), [`engineFiles()`](#enginefiles), [`EngineFiles`](#enginefiles-1), [`Song`](#song), [`Track`](#track), [`Part`](#part), [`Credit`](#credit), [`Control`](#control), [`State`](#state), [`Fault`](#fault), [`Rendered`](#rendered), [`Note`](#note), [`FeedState`](#feedstate), [`PutAnswer`](#putanswer), [`Feed`](#feed), [`Relay`](#relay), [`gameAudio()`](#gameaudio), [`GameAudioOptions`](#gameaudiooptions), [`DistanceModel`](#distancemodel), [`GameAudio`](#gameaudio-1), [`Files`](#files), [`FileAddress`](#fileaddress), [`LoadItems`](#loaditems), [`LoadOptions`](#loadoptions), [`Loading`](#loading), [`LoadItem`](#loaditem), [`LoadError`](#loaderror), [`Level`](#level), [`Volume`](#volume), [`PlayOptions`](#playoptions), [`Position`](#position), [`Played`](#played)
- [@music2/web/vite](#music2webvite): [`Music2Options`](#music2options), [`music2()`](#music2)
- [@music2/web/client](#music2webclient): [`*?music2`](#music2-1)

## @music2/web

A music2 song in a web page: open a song's web bundle, play, stop, seek, loop, set a knob, render, and hear what happened; feeds, an agent playing a track live (`song.feed`, `song.feeds`); and a game's whole audio, its music and its sound effects (`gameAudio`), loaded from any address, level by level (`audio.load`). These are index.mjs's types, written by hand (WEB-9 to WEB-15, GAME-20 to GAME-25, GAME-80 to GAME-85); docs/guide/web-reference.md is made from them and their doc comments (AGENT-39).

### open()

```ts
function open(url: string, options?: OpenOptions): Promise<Song>;
```

Open the song whose web bundle (what `m2 export <song> --web <folder>` writes) is at `url`, a folder: https://, or http:// to this computer for testing. Rejects in words: a browser without WebAssembly, Worker or AudioWorklet; an address, a manifest or a file the bundle check refuses; a song whose recordings would hold more memory than `maxMemory`, before any of them is fetched (WEB-58); a stranger's pack (not std's or music2's own) on a page that isn't cross-origin isolated, which can't stop its code (WEB-4); a stranger's sound too slow to get ready (WEB-15).

### OpenOptions

```ts
interface OpenOptions
```

What `open` takes besides the address, each left out as its words say.

#### OpenOptions.integrity

```ts
integrity?: string;
```

"sha256-…" of m2web.json, as `m2 export --web` prints it.

#### OpenOptions.maxBytes

```ts
maxBytes?: number;
```

The most bytes the whole bundle may be, as decoded: 256,000,000 unless given.

#### OpenOptions.maxMemory

```ts
maxMemory?: number;
```

The most bytes of memory the song's recordings may hold as it plays, counted from the bundle's manifest before any of them is fetched (a 16-bit recording holds 2 bytes a sample, another 4): 256,000,000 unless given. Over it, open rejects: "This song needs 137 MB of memory to play; this page allows 128 MB."

#### OpenOptions.cache

```ts
cache?: boolean;
```

Keep the files in Cache Storage, by hash: true unless given.

#### OpenOptions.context

```ts
context?: AudioContext;
```

The page's own AudioContext, at any rate: the engine converts the song's rate to it with the app's own resampler. Without it, play() makes one at the device's rate.

#### OpenOptions.signal

```ts
signal?: AbortSignal;
```

Stops the downloads: open rejects with "Opening the song was stopped."

#### OpenOptions.progress

```ts
progress?: (done: number, total: number) => void;
```

The bytes fetched so far, of all the bundle's.

#### OpenOptions.hidden

```ts
hidden?: "pause" | "play";
```

While the page is hidden (another tab, a locked phone): "pause" (unless given) suspends the song's context, so it goes on from there when the page is shown; "play" plays on.

#### OpenOptions.seed

```ts
seed?: number;
```

A whole number: the stingers' takes are drawn in the same order each time (GAME-14). Without it, the browser's random numbers.

### engineFiles()

```ts
function engineFiles(where: string | URL | EngineFiles | null): void;
```

Say where @music2/web's engine is (WEB-48): its `engine.wasm`, and its Worker, `worker.mjs`, with the modules that imports. Call it before `open` or `gameAudio` when the build tool doesn't carry those files (esbuild, Rollup), or the page loads the package from another site (a CDN). `where` is the folder they are in, as `npx @music2/web copy-engine <folder>` copies them (`"/music2-web/"`), read from the page's address; or each file's own address; or null, the package's own again (beside its script, where Vite, webpack, Parcel and Next.js put them). It holds for every Worker started after it. A Worker on another site starts from a Blob of the page's own, as browsers start a Worker only from their own site; that site must allow CORS. Throws in words for anything else. A Worker that doesn't start rejects `open` and `gameAudio` with words that give the fix: "The engine's Worker didn't start: the build tool left out its file. …"

### EngineFiles

```ts
interface EngineFiles
```

Each of the engine's files by its own address, for `engineFiles`; one left out is the package's own.

#### EngineFiles.engine

```ts
engine?: string | URL;
```

The engine module, `engine.wasm`.

#### EngineFiles.worker

```ts
worker?: string | URL;
```

The engine's Worker, `worker.mjs`; the modules it imports must be beside it.

### Song

```ts
interface Song
```

A song, opened: what `open` resolves to, and a game's music (`audio.music`, a level's `music`). `set`, `seek`, `loop`, `to` and `stinger` throw a refusal at once, in words; the calls that give a promise reject. Every call after `close()` is refused: "This song is closed."

#### Song.name

```ts
readonly name: string;
```

The song's name, as its `music2.toml` says it.

#### Song.sampleRate

```ts
readonly sampleRate: number;
```

Hz: the rate the song renders at. A context at another rate plays it, converted.

#### Song.seconds

```ts
readonly seconds: number;
```

To the last clip's end, as `m2 render` counts it.

#### Song.beats

```ts
readonly beats: number;
```

Its length in beats (quarter notes), to the end of its last bar: where a loop of the whole song ends, `loop({ start: 0, end: song.beats })` (GAME-41).

#### Song.bars

```ts
readonly bars: number;
```

How many bars that is, as the app counts them.

#### Song.tracks

```ts
readonly tracks: Track[];
```

Its tracks: each one's key, label and lanes, the notes lane a feed opens on, and whether it is a stinger track.

#### Song.controls

```ts
readonly controls: Control[];
```

What `set` takes. A control's `value` is the one set last.

#### Song.parts

```ts
readonly parts: Part[];
```

The song's parts, in order: each marker in the song names one, which runs to the next marker (or the end of the last bar that plays). Empty when the song has no markers (GAME-10).

#### Song.credits

```ts
readonly credits: Credit[];
```

A line per pack whose work the page gives out: each package the bundle holds (its sounds' code, its recordings or both), then each pack a note of the song's own recordings names. Show near the player each line that says `credit`, as its licence asks (WEB-59): `m2 export` prints the same lines.

#### Song.play()

```ts
play(): Promise<void>;
```

Start playing, from where the song is (from beat 0 after it ended). Once sound runs on the page (its context runs: after a click started it, or a game's `audio.start()`), it plays at once, called from anywhere: a timer, a level's `ready()`, a `touchstart`. Before then, call it from a click, a key press or a tap's end (`touchend`): the browser starts sound only then, and it starts at once. Called anywhere else then (at load, `touchstart`, the end of a touch an iPhone doesn't count as a tap), it waits for the player's next tap, click or key press, and the console says so once; it never refuses for this. Resolves once the sound runs; a stop() or close() meanwhile ends the wait, and nothing plays. On an iPhone it sets the audio session to "playback", so the silent switch doesn't mute the song. While the song plays, a context the system interrupts (a call) is resumed at the next click, key or tap, or when the page is shown again.

#### Song.stop()

```ts
stop(): void;
```

Stop where the song is: what sounds rings out, as in the app, and a stinger that plays stops. A `play()` still waiting for the player's tap is taken back, and plays nothing.

#### Song.seek()

```ts
seek(beat: number): void;
```

Go to `beat` (quarter notes from the start), playing or not. Throws in words for a beat that isn't a number of 0 or more: "seek takes a beat: a number, 0 or more, not -1."

#### Song.loop()

```ts
loop(range: { start: number; end: number } | null): void;
```

Loop from `start` to `end`, in beats; null for none. Throws in words for a range that isn't two beats of 0 or more, `start` before `end`.

#### Song.set()

```ts
set(control: string, value: number, options?: { over?: number }): void;
```

Change a control (a number the song plays, in its unit), heard at the next block. A game value (`value("danger", 0)` in the song's code) is set by its name: with `over`, in seconds, it glides there in a straight line, a step each block, from where it is (GAME-6). Throws in words for a setting, an id the song hasn't, a value that isn't a number, `over` that isn't seconds, or `over` on a control that isn't a game value. A sampler's `tune` or `release` whose recordings the bundle holds only as far as the song's notes reach them (WEB-57) can go lower, not higher: "Piano's release is 1 s in this bundle, and its recordings are cut to fit it: it can go lower, not higher. Export with --whole piano to raise it."

#### Song.to()

```ts
to(part: string, options?: { at?: "now" | "beat" | "bar" | "end" }): void;
```

Move to `part` (its name, as its marker says it) and loop it (GAME-12). `at`: "now" (the next block, 2.7 ms), "beat" or "bar" (the next beat or bar line), or "end" (the end of the part that plays); "bar" unless given. Playing, it lands exactly on that line; stopped, the song is at the part's start at once, and play() plays from there. Another `to` replaces one that waits; a seek, a stop or a loop takes it away. The "state" events say `to` (with `waiting`) and `moved`. Throws in words for a part the song hasn't (naming its parts) or an `at` that isn't one.

#### Song.stinger()

```ts
stinger(track: string, options?: { at?: "beat" | "bar" }): void;
```

Play the stinger track `track` (declared with `stinger("win", …)` in the song's code) over the music, from the next beat or bar line (`at`, "beat" unless given): one of its takes (each clip is one), at random, never the one it played last (`open`'s `seed` makes the order the same each time), its notes timed from the clip's start, by the engine's own clock, so a move or a loop doesn't cut it; a stop does (GAME-14). Throws in words for a track that isn't one of the song's stinger tracks (naming them) or an `at` that isn't one.

#### Song.render()

```ts
render(range?: { from?: number; seconds?: number }): Promise<Rendered>;
```

The file `m2 render` writes: the whole song, or `seconds` from `from` seconds. A set doesn't reach it: it is the song as the bundle has it. Rejects in ABI-7's words when a stranger's sound takes too long (5 s), and the song plays on (WEB-15).

#### Song.on()

```ts
on(event: "state", f: (s: State) => void): () => void;
```

Each state the song tells (a [`State`](#state)): each transport command as the engine applied it, a move that landed, the song's end, and, while it plays, where it is heard, every 100 ms of song. Each `on` gives back a function that stops telling `f`, and throws in words for an event a song doesn't tell: "A song tells "state", "fault", "beat", "bar" and "part", not "beats"."

```ts
on(event: "fault", f: (f: Fault) => void): () => void;
```

Each sound that stopped while the song plays; and each sound of a stranger's pack the page stopped as it took too long (WEB-15: the song goes on from where it was, without that sound, in a new engine Worker), once, "sound.too-slow".

```ts
on(event: "beat", f: (beat: number, time: number) => void): () => void;
on(event: "bar", f: (bar: number, time: number) => void): () => void;
on(event: "part", f: (part: string, time: number) => void): () => void;
```

Each beat line (each beat of the meter's unit), bar line, or part the song plays, while it plays: `beat` the song's beat, `bar` counted from 1, `part` the part's name; and `time`, the AudioContext's time it sounds at (`context.currentTime`'s clock), told about 85 ms ahead, so a game can schedule a sound or a frame exactly on it (GAME-15). A part is told where playing starts in one, where a move lands, and where the song plays on into the next.

#### Song.feed()

```ts
feed(track: string, options?: { lowBars?: number; writer?: string }): Promise<Feed>;
```

Open a feed on `track`'s notes lane (WEB-14): notes written ahead of the playhead, played as the app plays a feed. `lowBars` is its low mark (4 unless given); `writer` the name its state gives, sent as `as` with each put. Rejects in feed/1's words, and on a track whose recordings the bundle holds only in part (its `cut`, WEB-57).

#### Song.feeds

```ts
readonly feeds: Relay;
```

feed/1 for a relay (WEB-14): the page passes its agent's messages in, and the events out.

#### Song.close()

```ts
close(): Promise<void>;
```

Stop, and let the engine go. Each call after it is refused: "This song is closed."

### Track

```ts
interface Track
```

One track of the song, as its bundle lists it.

#### Track.key

```ts
key: string;
```

Its key, as the song's code names it (`bass`): what `feed` and `stinger` take.

#### Track.label

```ts
label: string;
```

Its name as the app shows it (`Bass`): its key when the code gives it none.

#### Track.lanes

```ts
lanes: { key: string; kind: string }[];
```

Its lanes: each one's key and its kind, "notes", "control", "choice", "switch" or "audio".

#### Track.feed

```ts
feed: string | null;
```

The notes lane a feed opens on, when it isn't told one; null for none.

#### Track.stinger

```ts
stinger?: true;
```

A stinger track (`stinger("win", …)` in the song's code): its clips play only as a stinger.

#### Track.cut

```ts
cut?: true;
```

Its recordings are held only as far as the song's notes reach them (`m2 export` cut them, WEB-55): a feed doesn't open on it, and its sampler's tune and release go no higher. `m2 export --whole <track>` keeps them whole.

### Part

```ts
interface Part
```

A part of the song (GAME-10): a marker's name, and its beats.

#### Part.name

```ts
name: string;
```

Its name, as its marker says it: what `to` takes.

#### Part.start

```ts
start: number;
```

The beat it starts on: its marker's.

#### Part.end

```ts
end: number;
```

The beat it ends on: the next marker's, or the end of the last bar that plays.

### Credit

```ts
interface Credit
```

A pack whose work a page gives out, and what its licence asks (WEB-59).

#### Credit.name

```ts
name: string;
```

The pack's name: "@m2/grand-piano", or the pack a recording's note names ("RPG Audio").

#### Credit.version

```ts
version: string | null;
```

Its version; null when the note names none.

#### Credit.authors

```ts
authors: string | null;
```

Who made it, as its pack says ("Alexander Holm (recordings), music2"); null when the bundle holds none of its recordings (a pack whose code alone the page runs).

#### Credit.license

```ts
license: string | null;
```

Its licence, as an SPDX name ("CC-BY-3.0", "CC0-1.0", "MIT OR Apache-2.0"); null when none is on record.

#### Credit.credit

```ts
credit: boolean;
```

Its licence asks whoever shares the work to credit it: a Creative Commons licence with attribution (CC BY, any version or kind). Then name the pack, its authors and its licence where the song plays.

#### Credit.cut

```ts
cut: boolean;
```

The bundle holds some of its recordings only as far as the song's notes reach them (`m2 export` cut them): a changed work, so the credit says "cut by music2".

### Control

```ts
interface Control
```

A knob of the song, a number it plays, as `m2 controls` lists it: what `set` takes.

#### Control.id

```ts
id: string;
```

"tracks/bass.ts#3/0": the file, the call, the argument. A game value's is its name: "danger".

#### Control.label

```ts
label: string | null;
```

What its component calls it (`cutoff`), or a game value's name; null when no component declares it (a number written straight into a kernel's input).

#### Control.unit

```ts
unit: string | null;
```

Its unit, as `@m2/core` names it ("hz", "db", "seconds"…); null for a plain number.

#### Control.value

```ts
value: number;
```

The number it plays now: the song's, or the one `set` gave it last.

#### Control.range

```ts
range: [number, number] | null;
```

What a knob shows: a hint, not a limit.

#### Control.log

```ts
log: boolean;
```

Whether its knob turns on a log scale.

#### Control.default

```ts
default: number | null;
```

The number its component declares for it when a call leaves it out; null when it has none.

### State

```ts
interface State
```

Where the song is and what it does, as `on("state")` tells it.

#### State.why

```ts
why: "play" | "stop" | "seek" | "loop" | "to" | "moved" | "ended" | "time";
```

What it tells: a command the engine applied, the song's end, or where it is heard (every 100 ms of song while it plays).

#### State.playing

```ts
playing: boolean;
```

Whether it plays.

#### State.beat

```ts
beat: number;
```

The song's beat (quarter notes from the start), its bar (1 the first) and its seconds.

#### State.bar

```ts
bar: number;
```

The bar `beat` is in, counted from 1.

#### State.seconds

```ts
seconds: number;
```

Where it is, in seconds from the song's start.

#### State.loop

```ts
loop: { start: number; end: number } | null;
```

The loop, in beats; null for none.

#### State.part

```ts
part: string | null;
```

The part `beat` is in, by its name; null in none (GAME-10).

#### State.waiting

```ts
waiting: { part: string; at: string; beat: number } | null;
```

A move that waits for its line: its part, its `at`, and the beat it lands on (GAME-12).

#### State.underruns

```ts
underruns: number;
```

Blocks the speakers wanted and the engine hadn't made yet, since the first play().

#### State.isolated

```ts
isolated: boolean;
```

Cross-origin isolated (a SharedArrayBuffer ring), or a MessagePort.

### Fault

```ts
interface Fault
```

A sound that stopped, as `on("fault")` tells it.

#### Fault.code

```ts
code: string;
```

A code of music2's diagnostics table: "sound.stopped", "sound.too-slow", "asset.unreadable"…

#### Fault.words

```ts
words: string;
```

What happened, in words: which sound, on which track, from which pack, and what plays now.

### Rendered

```ts
interface Rendered
```

What `render` resolves to: the file `m2 render` writes, and its samples.

#### Rendered.left

```ts
left: Float32Array;
```

The left channel's samples, from -1 to 1.

#### Rendered.right

```ts
right: Float32Array;
```

The right channel's samples, from -1 to 1.

#### Rendered.wav()

```ts
wav(): Blob;
```

The file: a 24-bit stereo WAV.

### Note

```ts
interface Note
```

A note of a feed, as a lane file writes it: `start` in song beats.

#### Note.pitch

```ts
pitch: number | string;
```

0 to 127 (60 is middle C), or a name: "A1", "C#4". played() gives numbers.

#### Note.start

```ts
start: number;
```

Where it starts, in song beats: from the song's start, not a clip's.

#### Note.length

```ts
length: number;
```

In beats, above 0.

#### Note.velocity

```ts
velocity?: number;
```

0 to 1: 0.8 unless given.

### FeedState

```ts
interface FeedState
```

A feed's state, as feed/1 says it (docs/guide/feed-protocol.md): the app's fields.

#### FeedState.t

```ts
t: "feed";
```

Always "feed".

#### FeedState.feed

```ts
feed: string;
```

The feed's name: its track's key.

#### FeedState.track

```ts
track: string;
```

The track, the same as `feed`.

#### FeedState.lane

```ts
lane: string;
```

The notes lane it plays.

#### FeedState.writer

```ts
writer: string | null;
```

The name of whoever opened it or put last; null when no writer is named.

#### FeedState.why

```ts
why?: "open" | "closed" | "low" | "empty" | "jump";
```

open, closed, low, empty or jump; absent from status() and the state told every quarter second while playing.

#### FeedState.playing

```ts
playing: boolean;
```

Whether the song plays.

#### FeedState.playhead

```ts
playhead: number;
```

Where it plays, in beats.

#### FeedState.lock

```ts
lock: number;
```

The first beat a put can still change.

#### FeedState.written_to

```ts
written_to: number;
```

The end of the written stretch the playhead is in; the playhead itself when it is in none. Write the next bars from here.

#### FeedState.buffer

```ts
buffer: { beats: number; bars: number; seconds: number };
```

How much is written ahead of the playhead. Inside a loop, what is written from the loop's start counts too, up to one time round.

#### FeedState.low_bars

```ts
low_bars: number;
```

The low mark the feed was opened with, in bars.

#### FeedState.low_mark

```ts
low_mark: { beats: number; bars: number };
```

The low mark the buffer is judged by: `low_bars`, but never more than the loop's length while the loop is on.

#### FeedState.notes

```ts
notes: number;
```

How many notes the feed holds.

#### FeedState.empties

```ts
empties: number;
```

How many times the playhead reached `written_to` while playing.

#### FeedState.late

```ts
late: number;
```

How many notes, in all, came after the lock and were left out.

#### FeedState.heard

```ts
heard: boolean;
```

Whether its notes reach the sound now.

#### FeedState.silent

```ts
silent?: string;
```

Only when `heard` is false because the notes are too dense for the tempo: why, in words.

### PutAnswer

```ts
interface PutAnswer
```

A put's answer, as feed/1 says it.

#### PutAnswer.ok

```ts
ok: true;
```

Always true: a put that is refused rejects instead.

#### PutAnswer.taken

```ts
taken: number;
```

How many of its notes the feed took.

#### PutAnswer.late

```ts
late: number;
```

How many it left out, as they start before the lock (or would replace a note that sounds).

#### PutAnswer.lock

```ts
lock: number;
```

The lock when the put landed.

#### PutAnswer.written_to

```ts
written_to: number;
```

Written to, after the put: write the next bars from here.

#### PutAnswer.playhead

```ts
playhead: number;
```

The playhead when the put landed.

#### PutAnswer.heard

```ts
heard: boolean;
```

Whether the feed's notes reach the sound now.

### Feed

```ts
interface Feed
```

One feed, opened by the page (WEB-14). Each call refuses as the relay does, rejecting with feed/1's words.

#### Feed.track

```ts
readonly track: string;
```

The track it plays, by its key.

#### Feed.put()

```ts
put(from: number, to: number, notes?: Note[]): Promise<PutAnswer>;
```

The notes from beat `from` to before `to` are these (FEED-4): an empty list, or none, is a rest there.

#### Feed.status()

```ts
status(): FeedState;
```

Its state now; once closed, the state it closed with.

#### Feed.on()

```ts
on(why: "low" | "empty" | "jump" | "closed" | "state", f: (s: FeedState) => void): () => void;
```

`f` hears each state told with that `why`, or every state told ("state"). Gives back a function that stops telling `f`. Throws in words for another `why`: "A feed tells "low", "empty", "jump", "closed" and "state", not "high"."

#### Feed.played()

```ts
played(): Note[];
```

What played on it, as Keep would keep it in the app (FEED-7), for the page to keep.

#### Feed.close()

```ts
close(): Promise<FeedState>;
```

Close it: its notes end at once. Resolves with the state it closed with.

### Relay

```ts
interface Relay
```

feed/1 for a relay (WEB-14): a message in, the answer the app would give out.

#### Relay.handle()

```ts
handle(act: "open" | "put" | "status" | "close", body: object): Promise<object>;
```

`act` with feed/1's body, without the app's `session`: feed/1's answer, a refusal as `{ error }` in feed/1's words. Never rejects.

#### Relay.on()

```ts
on(f: (event: FeedState) => void): () => void;
```

`f` hears each feed's state as it is told, `{ "t": "feed", … }`.

### gameAudio()

```ts
function gameAudio(options?: GameAudioOptions): Promise<GameAudio>;
```

A game's whole audio, one object (GAME-20): one AudioContext, the music, and the sound effects of a sound bank, a song whose tracks are sound effects (named by their keys) and whose clips are their takes, and of plain audio files. Both bundles open at once, each in a Worker of its own; each take is baked as the game loads, into an AudioBuffer the browser plays itself, and kept in Cache Storage, so the next visit bakes nothing (GAME-22, GAME-23). What it is given is the game's own level, ready when it resolves, which only `close()` frees (GAME-85): give it what every level uses (the menu's clicks). Given nothing, `gameAudio()`, it resolves at once with nothing loaded, everything else working: a game whose first level is all its audio starts so, and loads every level, the first too, with `audio.load()`, so it can free each (GAME-20). Rejects in words: an option it doesn't take, a seed that isn't a whole number, a file named music beside music, and an item that failed (what `open` refuses, saying which bundle; a file, in its words, GAME-81), closing what it opened.

### GameAudioOptions

```ts
interface GameAudioOptions
```

What `gameAudio` takes, each left out as its words say: the game's own level, and how everything plays.

#### GameAudioOptions.music

```ts
music?: string;
```

The address of the music's web bundle (`m2 export --web`).

#### GameAudioOptions.sounds

```ts
sounds?: string;
```

The address of the sound bank's web bundle.

#### GameAudioOptions.files

```ts
files?: Files;
```

Plain audio files (MP3, M4A, WAV), each a sound by its name: `{ roar: "/audio/roar.mp3" }`. A list is the sound's takes. They play with every play() option, as a bank's sounds do.

#### GameAudioOptions.progress

```ts
progress?: (p: Loading) => void;
```

Told how far the loading is, by bytes, for a loading bar (GAME-83).

#### GameAudioOptions.signal

```ts
signal?: AbortSignal;
```

Stops the loading: what isn't ready fails, "Loading roar was stopped."

#### GameAudioOptions.maxSeconds

```ts
maxSeconds?: number;
```

The longest a plain file may be, in seconds: 120 unless given (GAME-81).

#### GameAudioOptions.context

```ts
context?: AudioContext;
```

The page's own AudioContext; without it, one at the device's own rate.

#### GameAudioOptions.hidden

```ts
hidden?: "pause" | "play";
```

While the page is hidden: "pause" (unless given) suspends the context; "play" plays on.

#### GameAudioOptions.seed

```ts
seed?: number;
```

A whole number: the same random takes and spreads each run (mulberry32), the music's stingers too.

#### GameAudioOptions.cache

```ts
cache?: boolean;
```

Keep the bundles' files and the baked takes in Cache Storage: true unless given.

#### GameAudioOptions.loop

```ts
loop?: boolean;
```

The music loops: true unless given. A song with parts waits at its first part's start and loops it, as `to(first, { at: "now" })` does; one without loops whole, from 0 to the end of its last bar. false: it plays once and ends, as `open`'s song does (GAME-40).

#### GameAudioOptions.distanceModel

```ts
distanceModel?: DistanceModel;
```

How every sound played `at` a position gets quieter with distance (GAME-42); play() can say another for one sound. Unless given: "inverse", 10, 1 and 10000.

#### GameAudioOptions.refDistance

```ts
refDistance?: number;
```

The distance, in your scene's units, at and within which a sound plays at its own level: set it to your camera's distance from the action. 10 unless given (Web Audio's own is 1).

#### GameAudioOptions.rolloffFactor

```ts
rolloffFactor?: number;
```

How fast a sound gets quieter beyond refDistance: 1 unless given. 0 to 1 with "linear".

#### GameAudioOptions.maxDistance

```ts
maxDistance?: number;
```

Beyond it a sound gets no quieter: 10000 unless given.

### DistanceModel

```ts
type DistanceModel = "inverse" | "linear" | "exponential";
```

Web Audio's distance models: with "inverse", a sound at twice refDistance is half as loud.

### GameAudio

```ts
interface GameAudio
```

A game's whole audio, as `gameAudio` resolves it. Every call after `close()` is refused: "This game's audio is closed."

#### GameAudio.load()

```ts
load(items: LoadItems, options?: LoadOptions): Level;
```

Load more, in the background: a **level**, its items loaded together and freed together (GAME-84). Returns at once; `await level.ready()` before playing its sounds. It needs no gesture: call it at the page's load, before `start()`, which your Start button's click calls. Its music, its sound bank and its files may be on any site whose server lets this page read them (CORS: `npx @music2/web check-address <url> --from <your game's address>` says). Throws in words, fetching nothing: a key or an option it doesn't take, nothing to load, a file that isn't an address, an address music2 doesn't fetch (https, or http on this computer), a sound's name already loaded, and a file named music in a level with music (GAME-85).

#### GameAudio.context

```ts
readonly context: AudioContext;
```

Everything plays through it. A game that also uses three.js's own audio calls `THREE.AudioContext.setContext(audio.context)` first, so all of it shares this one.

#### GameAudio.music

```ts
readonly music: Song | null;
```

The music, a Song on `context`, set to loop unless `loop: false` (its first part, else the whole song); null when no `music` was given.

#### GameAudio.sounds

```ts
readonly sounds: string[];
```

The sound effects the game can play now, by name, sorted: its sound bank's, its files', and those of every level that are ready.

#### GameAudio.start()

```ts
start(): Promise<void>;
```

Start sound. Call it from a click, a key press or a tap's end (`touchend`): the browser starts sound only then, and it starts at once. Called anywhere else (at load, `touchstart`), it waits for the player's next tap, click or key press, and the console says so once; it never refuses for this. Resolves once the sound runs. On an iPhone it sets the audio session to "playback". From then, a hidden page pauses the sound, and an interrupted one comes back at the next click, key or tap. It plays no music: `music.play()` does. Once it has run (the context runs), `play()`, `music.play()` and a level's `music.play()` sound at once, from any event or none. Loading needs no gesture: `load()` before it, at the page's load.

#### GameAudio.play()

```ts
play(name: string, options?: PlayOptions): Played;
```

Play one take of sound effect `name` now: the browser plays it from its next block. A sound with several takes plays another than the last each time. Throws in words: before start(), a name no sound has, and options that aren't these. While the page is hidden, and while start() waits for the player's gesture, it plays nothing: a sound effect is now or never. A sound still loading, one that failed or was freed, and any name while a sound bank of a level loads or has failed (its names aren't known: the console names the bank that failed, and why), plays nothing, and the console says why, once for each name (GAME-82). Once every sound bank has opened, or its level is freed, a name no sound has throws: a typo.

#### GameAudio.ears()

```ts
ears(object: { matrixWorld: { elements: ArrayLike<number> } } | null): void;
```

Hear from `object` (a three.js camera, or anything with a `matrixWorld`), followed each animation frame; null stops.

#### GameAudio.volume

```ts
readonly volume: Readonly<Volume>;
```

The game's volume, as setVolume last set it: { master: 1, music: 1, sounds: 1, muted: false } until then. A frozen copy: keep it (localStorage) and give it to setVolume at the next visit.

#### GameAudio.setVolume()

```ts
setVolume(volume: Partial<Volume>): void;
```

Set the game's volume, at any time, before start() too: any of master (everything), music and sounds (the sound effects), each a gain from 0 to 1 (0.5 is 6 dB down), and muted. Each moves smoothly, over about 60 ms, so a slider dragged or a mute clicked never clicks. Throws in words, changing nothing: a key it doesn't take, a volume outside 0 to 1, muted not a boolean. three.js's own Audio goes past it: set its volume with three.js (GAME-50).

#### GameAudio.close()

```ts
close(): Promise<void>;
```

Stop every sound and the music, free every level, take every listener away, and close the context when gameAudio made it. Each call after it is refused: "This game's audio is closed."

### Files

```ts
type Files = Record<string, FileAddress | FileAddress[]>;
```

Plain audio files, each a sound by its name (GAME-80): an address, `{ url, integrity }`, or a list of them, the sound's takes.

### FileAddress

```ts
type FileAddress = string | { url: string; integrity?: string };
```

A plain file's address: https://, or http:// on this computer; or a path on the game's own site ("/audio/roar.mp3"). With `integrity` ("sha256-" and its SHA-256 in base64), the file must be that one, and it is kept in the browser by its hash, so loading it again fetches nothing.

### LoadItems

```ts
interface LoadItems
```

What a level loads (GAME-84): at least one.

#### LoadItems.music

```ts
music?: string;
```

A song's web bundle: the level's music.

#### LoadItems.sounds

```ts
sounds?: string;
```

A sound bank's web bundle: its tracks are the level's sound effects.

#### LoadItems.files

```ts
files?: Files;
```

Plain audio files, each a sound by its name. In a level with music, none is named music: `ready("music")` names the song.

### LoadOptions

```ts
interface LoadOptions
```

What `load` takes besides the items, each left out as its words say.

#### LoadOptions.progress

```ts
progress?: (p: Loading) => void;
```

Told how far the loading is, by bytes, for a loading bar (GAME-83).

#### LoadOptions.signal

```ts
signal?: AbortSignal;
```

Stops the level's downloads: what isn't ready fails, "Loading roar was stopped."

#### LoadOptions.cache

```ts
cache?: boolean;
```

Keep the files in the browser: gameAudio's unless given.

#### LoadOptions.loop

```ts
loop?: boolean;
```

The level's music loops (GAME-40): gameAudio's unless given.

#### LoadOptions.maxSeconds

```ts
maxSeconds?: number;
```

The longest a plain file may be, in seconds: gameAudio's (120) unless given.

### Loading

```ts
interface Loading
```

How far a loading is (GAME-83), as `progress` is told it: at each change of an item's state, and at most every 50 ms between.

#### Loading.fraction

```ts
fraction: number;
```

0 to 1, for a bar: the bytes come over the bytes expected. It never goes back (but at retry()), and is 1 only once every item is ready or failed: while sounds are prepared it holds, at 0.99 at most.

#### Loading.done

```ts
done: number;
```

The bytes come, of every item.

#### Loading.total

```ts
total: number;
```

The bytes expected so far: each item's size once known (an item not known yet counted as the mean of those known).

#### Loading.items

```ts
items: LoadItem[];
```

Each item being loaded: its state, its bytes, and why it failed.

### LoadItem

```ts
interface LoadItem
```

One address loaded (GAME-82).

#### LoadItem.name

```ts
name: string;
```

The sound's name for a file; "music" or "sounds" for a bundle.

#### LoadItem.kind

```ts
kind: "music" | "sounds" | "file";
```

What it is: a song ("music"), a sound bank ("sounds") or a plain audio file ("file").

#### LoadItem.address

```ts
address: string;
```

As the game gave it.

#### LoadItem.state

```ts
state: "waiting" | "downloading" | "preparing" | "ready" | "failed";
```

"preparing": its bytes are in, and a song is built, a bank's takes baked, a file decoded.

#### LoadItem.done

```ts
done: number;
```

The bytes come so far.

#### LoadItem.total

```ts
total: number;
```

Its size once known; 0 until then.

#### LoadItem.error

```ts
error: string | null;
```

Why it failed, in words that say the fix; null while it hasn't.

### LoadError

```ts
interface LoadError extends Error
```

What a level's ready() rejects with: the failed item's words (or, for several, each, a line each), and the items that failed.

#### LoadError.failed

```ts
failed: LoadItem[];
```

The items that failed, each with its `error`.

### Level

```ts
interface Level
```

A group of music, sounds and files, loaded together and freed together (GAME-84).

#### Level.music

```ts
readonly music: Song | null;
```

Its song, on the game's context, through the music's volume, looping (gameAudio's `loop`): null until it is ready, and for a level without music. One song at a time is the rule of thumb on a phone: stop one before you play the next.

#### Level.sounds

```ts
readonly sounds: string[];
```

Its sounds' names, sorted: its files' at once, its bank's once the bank has opened.

#### Level.ready()

```ts
ready(name?: string): Promise<void>;
```

Resolves once every item is ready, or once the sound `name` is; `ready("music")`, in a level with music, once its song is (`music` is then the song), so it can take over before the sounds arrive. Rejects with a LoadError once every item is ready or failed and one failed (what loaded stays usable; `error.failed` says which), or with the sound's or the music's own error; and in words for a name the level hasn't. After `retry()`, call it again: a new `ready()` waits for what loads again (one that rejected stays rejected).

#### Level.progress

```ts
readonly progress: Loading;
```

The last [`Loading`](#loading) told.

#### Level.retry()

```ts
retry(): void;
```

Load again what failed, and nothing else: phones lose the network. Then `await ready()` again, which waits for it: a Try again button calls `retry()`, then `ready()`. Throws once the level is freed, or its signal stopped it.

#### Level.free()

```ts
free(): Promise<void>;
```

Stop its sounds (faded out over 5 ms; at once one not heard yet), close its song, let its sounds go and free their names. The files the browser kept stay, so loading it again is quick.

### Volume

```ts
interface Volume
```

A game's volume (GAME-50): each a gain from 0 to 1, and muted.

#### Volume.master

```ts
master: number;
```

Everything the game plays: the music and the sound effects.

#### Volume.music

```ts
music: number;
```

The music.

#### Volume.sounds

```ts
sounds: number;
```

The sound effects.

#### Volume.muted

```ts
muted: boolean;
```

Silence everything, keeping the three volumes as they are.

### PlayOptions

```ts
interface PlayOptions
```

What `play` takes besides the sound's name, each left out as its words say.

#### PlayOptions.pitch

```ts
pitch?: number;
```

Semitones up (or down, below 0), by playing it faster, as a tape: 0 unless given.

#### PlayOptions.volume

```ts
volume?: number;
```

0 to 1, times the take's own level (as the bank's mixer set it): 1 unless given.

#### PlayOptions.vary

```ts
vary?: number;
```

0 to 1: a random spread of speed and volume for each play, such as 0.05: 0 unless given.

#### PlayOptions.at

```ts
at?: Position | { getWorldPosition(target: any): any };
```

Where the sound comes from, read again each animation frame while it plays: a position, or a three.js mesh (anything with `getWorldPosition`). Through an HRTF panner. A point is read again too: `enemy.position` (a THREE.Vector3 the game moves) follows it; a copy, `enemy.position.clone()`, stays where it was.

#### PlayOptions.max

```ts
max?: number;
```

The most copies of this sound at once: 8 unless given. One more stops the oldest: faded out over 5 ms, or at once when it started in the same moment, so many plays in one frame sound as one copy at `max: 1`.

#### PlayOptions.distanceModel

```ts
distanceModel?: DistanceModel;
```

With `at`: how this sound gets quieter with distance, over gameAudio's (GAME-42).

#### PlayOptions.refDistance

```ts
refDistance?: number;
```

With `at`: the distance at and within which it plays at its own level (gameAudio's, else 10).

#### PlayOptions.rolloffFactor

```ts
rolloffFactor?: number;
```

With `at`: how fast it gets quieter beyond refDistance (gameAudio's, else 1).

#### PlayOptions.maxDistance

```ts
maxDistance?: number;
```

With `at`: beyond it the sound gets no quieter (gameAudio's, else 10000).

### Position

```ts
interface Position
```

A point in your scene, in its own units, as three.js's Vector3 has it: where a sound comes from.

#### Position.x

```ts
x: number;
```

Its x, in your scene's units.

#### Position.y

```ts
y: number;
```

Its y: up, in a three.js scene.

#### Position.z

```ts
z: number;
```

Its z.

### Played

```ts
interface Played
```

One copy of a sound effect, playing.

#### Played.stop()

```ts
stop(): void;
```

Stop it, faded out over 5 ms (at once if it hasn't been heard yet).

## @music2/web/vite

The Vite plugin that turns a song's folder, imported with ?music2, into the URL of its web bundle. For the import's own type, add @music2/web/client to tsconfig.json's "types". These are vite.mjs's types, written by hand (WEB-33).

### Music2Options

```ts
interface Music2Options
```

What the plugin takes, each left out as its words say.

#### Music2Options.m2

```ts
m2?: string;
```

The path of an m2 to run, in place of the one @music2/web installs for this computer: `music2({ m2: "/usr/bin/m2" })` with music2's Linux package. One that doesn't start is said in words, over the page in the dev server.

### music2()

```ts
function music2(options?: Music2Options): Plugin;
```

The plugin: `plugins: [music2()]` in vite.config. Then `import url from "../audio/music?music2"` gives the URL of that song's web bundle, for `open(url)` or `gameAudio({ music: url })`. The dev server exports the song again and reloads the page when it changes, and shows m2's words when it doesn't build; `vite build` puts its files under `assets/<name>-<hash>/`.

It is the module's default export too: `import music2 from "@music2/web/vite"`.

## @music2/web/client

The type of a music2 song imported by a game built with Vite (WEB-36). Add `"@music2/web/client"` to `tsconfig.json`'s `types`, or write `/// <reference types="@music2/web/client" />` in a `.d.ts` file of the game.

### `*?music2`

```ts
declare module "*?music2" {
  const url: string;
  export default url;
}
```

A song's folder imported with `?music2` at its end, through the Vite plugin (`@music2/web/vite`): `import music from "../audio/music?music2"`. For TypeScript to know it, add `"@music2/web/client"` to `types` in `tsconfig.json`'s `compilerOptions`, beside what is there.

The URL of the song's web bundle, a folder: give it to open() or gameAudio().
