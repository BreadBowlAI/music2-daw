# Per-note pitch: a bend on one note

**In short:**

- One note of a chord can slide, fall or scoop while the others hold still. Today a bend moves every note of the track.
- You draw it on the note in Notes, or write a few points in the lane's file: `"bend": [[0.76, 0], [1, -0.7]]`.
- It is part of the note. It moves, copies and undoes with it, and each version of a clip has its own.
- A song without bends renders the same bits as today.
- A note keeps its own recording or its own drum, however bent it starts. For that the Sampler and the drums learn one new input, so two `.wasm` files are rebuilt.
- Where an instrument can't follow a bend, music2 says so, by name.
- What you hear live is what you export, sample for sample.
- Phase 1 is the data and the engine, phase 2 the drawing, phase 3 note effects, plugins and game feeds.
- Pressure, brightness ("timbre") and MPE keyboards are options. The format leaves room for them.
- Not yet: bends recorded from a keyboard, and curved lines between points.

**Status:** the owner accepted the direction and **phase 1** on 2026-12-22, with four answers and seven more demands ([section 12](#12-the-owners-decisions)). This page has them all. Phase 1 may be built. Phases 2 to 4 each wait for their own yes, after the owner has heard phase 1. Nothing is built yet.

Checked against `main` at `fe740e51` (0.6.1). A line such as `lane.rs:145` is where today's code says it. No one has judged any of this by ear.

| Word | Meaning |
|---|---|
| semitone | one key on a piano to the next one, black keys included |
| cent | a hundredth of a semitone. 70 cents is a bit more than half a key |
| voice | one sounding note inside an instrument; a chord of three uses three voices |
| segment | one straight piece of a bend, between two points |
| gate, release | the gate is how long a note is held; the release is the sound after it is let go |
| block | the 128 samples the engine works out at once, about 2.7 ms at 48 kHz |
| MPE | keyboards that send pitch and pressure for each finger on its own |

## 1. What you can do with it

| Use | What you'd do |
|---|---|
| **A falling last note.** The lead plays two notes together. Only the top one drops 70 cents in its last 120 ms, as if it ran out of air. | Two points on the top note. The other note isn't touched. |
| **A chord that comes apart.** Three held notes: one sags, one scoops up from below, one wobbles. The chord smears, then lands. | Three notes in one clip, three bends. One track, one instrument, one setting. |
| **A slide in a hook.** The last note of a chopped lead glides up into the next bar's first note, in one version of the clip and not in the other. | Draw it in version B, press play, compare ([VER-1](../../architecture.md#a-clips-versions)). |

Today the first two need a second track with the same instrument, and its settings must be kept equal by hand.

## 2. What exists today

| Piece | Today | Where |
|---|---|---|
| A note | `pitch`, `start`, `length`, `velocity`. A field it doesn't know is refused (FMT-8) | `core/song/src/lane.rs:145` |
| The pitch wheel | Bends every note of the lane. Heard live, not recorded (gap #24) | `core/runtime/src/lib.rs:2094` |
| The event for this | `NoteExpression` with a pitch, a pressure and a timbre is defined (RENDER-14, ABI-8's kind 2). **Nothing sends it** | `core/runtime/src/event.rs:41`, `docs/kernel-abi.md:168` |
| Room in the event | An event is six words. Kind 2 uses five; the sixth is always 0 | `core/runtime/src/event.rs:80` |
| What a voice hears | `note.pitch` is a signal with a value for every sample, but it is filled with one number | `core/runtime/src/lib.rs:2079` |
| `note.pressure`, `note.timbre` | In the SDK, always 0 | `core/runtime/src/lib.rs:2081` |
| Glide and legato | `Mono` already writes a moving pitch for every sample | `core/runtime/src/poly.rs` |
| Tempo | Changes in steps, never as a ramp | `core/song/src/arrangement.rs:226` |
| Bake to notes | Designed in [events](../events/design.md), not built. Bounce to audio is (RENDER-40) | |

**Most instruments are ready.** They read their pitch as a signal, so a moving pitch already works in them:

| Instrument | With a moving pitch |
|---|---|
| Sampler (and every sampled pack) | Its playing speed is worked out again whenever the pitch changes, every sample if need be (`std/kernels-src/src/sampler.rs:550`). The recording is picked once, at the note's start, **by the pitch heard at that moment**: a note that starts bent would pick another one. Phase 1 changes that (3.4) |
| Synth, FM, Wavetable, Clav, Electric piano | The pitch is taken every 16 samples (0.33 ms), with the sound smoothed in between (`std/kernels-src/dsp/src/voice.rs:16`) |
| Unison | The copies are inside the instrument, so they move together |
| Organ | Takes notes on and off only. **It ignores a bend** |
| Drums | Read the pitch once, at the hit. They ignore a bend after it, but one that starts off zero **could play another drum** (`std/kernels-src/dsp/src/kit.rs:46`). Phase 1 changes that too |

**Things in the docs that were out of step:**

- FMT-2 said a data addition raises `format`, and two deferred rows, RENDER-36 and gap #24 called this data "a format bump". In practice optional fields (`versions`, `render`, `sung`) were added with `format` still 1, and VER-1 says why. **Settled before any code, in this note's own pull request:** FMT-2 now says when `format` goes up and when it must not (3.1).
- RENDER-42 stops a note effect that *gives* a kind 2 event. A bend coming *in* is no fault: the four effects of `@m2/notes` ignore it (for example `packs/@m2/notes/kernels-src/src/chords.rs:120`). So the bend would be lost quietly, not loudly. Section 3.7 says what we show.

## 3. The design

```text
lane file              off the audio thread         audio thread
"bend": [[beat, st]]   segments, in samples         one event a segment   ->  each voice's own offset
                       (built when you edit)        (kind 2: target,          added to note.pitch
                                                     length in samples)       for each sample
```

### 3.1 The data

One optional field on a note, in the same `[beat, value]` shape as automation points (FMT-8):

```json
{"id": "k3f9q2zt", "start": 0, "length": 4, "notes": [
  {"pitch": 69, "start": 0, "length": 1, "velocity": 0.8, "bend": [[0.76, 0], [1, -0.7]]},
  {"pitch": 72, "start": 0, "length": 1, "velocity": 0.8}
]}
```

At 120 bpm, 120 ms is 0.24 of a beat, so the fall starts at 0.76.

| Rule | Why |
|---|---|
| Beats count from the note's start; values are semitones added to the note's pitch | The note can move and be transposed, and the bend needs no change |
| Straight lines between points; level before the first and after the last; two points on one beat are a step | It is how automation reads (`core/song/src/lane.rs:1339`): one rule to learn |
| Only the part from 0 to the note's `length` is heard. Points outside it are kept | A note past its clip's end is kept unheard today. Shorten a note, lengthen it, and the bend is back |
| −48 to 48 semitones, at most 256 points a note. Anything else is refused in words | It bounds the memory and the events. A recorded bend is thinned to fit |
| Written after `velocity`, points in order, and only when a value isn't 0 | One way to write each state (canonical form); notes without one keep their exact text |
| `format` stays 1. An older music2 refuses that one lane and says which field | FMT-2, as amended: a new optional field, written only where it is used, doesn't raise `format`. Every song without a bend still opens in an older music2, and nothing is dropped in silence (FMT-8) |

**In beats, not in ms:** the bend follows the song's tempo like the note does. At 90 bpm the same fall lasts 160 ms. A tempo change in the middle of a note keeps the line straight in beats: the engine adds a point at the change.

**Later, with no new layout:** `"pressure"` and `"timbre"` take the same points, from 0 to 1. They are more optional fields, refused by a music2 that doesn't know them.

**When `format` does go up (FMT-2).** When something already written changes its shape, its place or its meaning, so that an older music2 would read it wrongly without knowing. A bend is none of these.

### 3.2 What the gestures do

The window rule above does most of the work: a gesture carries the bend whole, and nothing has to cut curves.

| Gesture | The bend |
|---|---|
| Move, duplicate, copy, paste, stamp, versions, undo | Goes with the note, unchanged |
| Transpose, Lock to key, a new key for the song | Unchanged: the written pitch moves, the bend rides on it |
| Quantize, swing, groove, humanize | Unchanged; with the ends quantized, as resize |
| Shorten, Legato | The part past the new end isn't heard, and is **kept in the file**. A fall at the end is hidden until the note is longer again |
| Lengthen | Points stay where they are, counted from the note's start; the last value holds (the owner's decision). A "stretch the bend with the note" gesture may come later, as its own choice |
| Split a clip through a note | The note ends at the cut, as today (`crates/editor/src/clips.rs:1284`); the bend's rest is hidden with it |
| Join clips, or a clip's edge over a note | The note plays its part of the bend. If its head is hidden, it starts part-way along |
| Two notes that overlap, even on one key | Each has its own bend. The events carry the note's id |
| Loop | At the wrap the note ends, and the next pass starts its bend from the beginning |
| Play from the middle of a note | The note doesn't sound (RENDER-11), so neither does its bend |
| Merging two equal notes | They are equal only if their bends are equal |

Code that builds a note from four numbers would drop the bend, so phase 1 changes each: the roll's edit (`web/src/components/NoteView.tsx:450`), its tools (`web/src/lib/noteTools.ts:19`), a note's order (`core/song/src/lane.rs:909`), the zoom's picture, feeds (`crates/server/src/graph/feeds.rs`) and recording. A test runs **every** clip gesture on a bent clip, so a new gesture can't forget it.

### 3.3 The engine

Three ways to get a curve to a voice:

| | A. Many small values (kind 2 as reserved) | **B. One event a segment (chosen)** | C. A ready-made signal for each voice |
|---|---|---|---|
| What is sent | A value every few samples | The target and how many samples to get there | 128 values a voice, each block |
| Exact at every sample? | No: steps, or an event for each sample | Yes | Yes |
| The 70-cent fall (5,760 samples) | 360 events at one every 16 samples | **1 event** | 45 blocks of values |
| Reaches note effects and plugins? | Yes | Yes | No: they take events |
| Kernels | None change to follow a bend | None change to follow a bend | A new way into each kernel that takes events |
| Room in the lane's buffer | Grows with the note's length | Grows with the number of points | None, but a buffer for each voice of each reader |

**B, and the host turns it into C at the last step.** The sound graph gets a normal `note.pitch` signal, as it does from `Mono` today.

1. **Building, off the audio thread.** `NotesData::build` (`core/runtime/src/sched.rs:120`) already turns notes into sample times when you edit. It does the same for points: each segment becomes a start, a length in samples and a target. Level parts make no segment.
2. **Sending.** In the block where a segment starts, the lane sends kind 2: `id`, `0` (pitch), the target, and in the **sixth word the length in samples**. A length of 0 is a jump. A bend that starts off zero is a jump after the note's On, in the same sample (3.5).
3. **The voice.** The host keeps four numbers a voice: from, to, start and length. At sample `k` of `n` the offset is `from + (to − from) × k ÷ n`. It is worked out from the count, never by adding up. So it doesn't depend on where blocks fall, and live equals export (RENDER-33). At `k = n` it is exactly the target.
4. **Adding it.** The offset is added to `note.pitch` only for a note that has a bend, as the wheel is added only when it isn't at rest (`lib.rs:2094`). Everything in the voice that uses `note.pitch` follows, such as a filter that tracks the key.
5. **No new cuts.** A segment doesn't split the voice's block, as a new note does. It fills one spare block of 128 numbers that the instrument owns.

| Case | What happens |
|---|---|
| **An old song** | No segments, no events, the same code path. The offset isn't even added as 0 |
| **Release** | The bend stops where it is when the note is let go, and the tail holds that pitch. The same with the pedal down |
| **The wheel** | Adds on top, for all notes, as today |
| **Glide and legato (`Mono`)** | The sounding note's bend adds on top of the slide. A held note underneath keeps its bend running, so it is right when it comes back. A slide starts from the pitch you heard, so there is no jump |
| **A stolen voice** | A bend goes to a note by its id. A voice that is given a new note starts it from no bend, at that sample; what was left of the old note's bend does nothing |
| **Key counts, the pedal, which voice to steal, which recording or drum to play** | Use the written pitch (3.4) |
| **An edit or a tempo change while it plays** | The same bend sends nothing, so an edit elsewhere changes no bit. A bend that changed, or whose times did, jumps to its new value at the block where the new version starts, then goes on. From the next time the note starts it is exact again |
| **A bend taken off while it plays** | A jump to 0, the same way |
| **Songs in a game, stingers** | The same engine and the same rule |

**No allocation (RENDER-28).** The segments are built with the notes. The lane's event room gets a third count: the most bends that can start or sound at once, with a floor of 64 as notes have theirs (`sched.rs:80`). So drawing the first bend swaps in without making the instrument new. By my count the room for most lanes goes from 812 events to 940, 3 KB more a reader; the implementing PR measures it. It is part of ABI-8's shape, not of its sound.

**Cost.** One event a segment, and 128 additions a block for each voice that is bending. The dearer part is in the instruments: the Sampler works out its speed for each sample while the pitch moves, as it does under a glide today. Not measured yet; phase 1 adds a timing fixture with 32 bent Sampler voices.

### 3.4 Which recording plays, when a note starts bent

A scoop starts a note some semitones low and slides up to it. Today the Sampler would take the recording for the *low* pitch and play the whole note from it. With drums or slices, it would be another drum or another slice.

**Rule: a note plays the recording, the drum or the slice of its written pitch. The bend only changes how fast it plays.** SFZ samplers work the same way: the key picks, the wheel bends.

| | How |
|---|---|
| A new part of a note | `note.bend`: the semitones now added to the written pitch, the note's own bend and the wheel together. So `note.pitch − note.bend` is what was written. It costs nothing in a voice that doesn't read it. `@m2/core` gets a new minor version |
| Kernels that pick by pitch | `std:sampler`, `std:regions`, `std:regionmark`, `std:drumhit` and the drums pack's own get one more input, `bend`, silent when it is left out (ABI-12). The key is `pitch − bend`, rounded |
| A pitch between two keys | `pitch − bend` can be off by a millionth. So it is first rounded to a thousandth of a semitone, and a quarter-tone note picks the same key bent or not |
| No bend | `bend` is exactly 0, and the kernel does exactly what it does today. **Old renders keep their hashes** |
| Another pack that calls these kernels itself | Works as today until it passes `bend` along |
| The wheel, live | One small change: a key struck while the wheel is up now picks its own recording. An export never has a wheel, so none changes |
| Glide (`Mono`) | As today: the slide's pitch at the note's first sample picks |

Two `.wasm` files are rebuilt from source with `std/build.sh`: std's and the drums pack's.

| Instead | Why not |
|---|---|
| Leave it: pick by the pitch heard | A note scooped from an octave below plays from the wrong recording to its end |
| Give the kernel the unbent pitch for the first sample only | Then the first sample's pitch is wrong, and voices that read the pitch every 16 samples would chirp |
| An input with the written key itself | Left out, it reads 0, so a pack that doesn't pass it would play key 0 |

**An exported web song** holds only the parts of recordings its notes reach (WEB-55, `crates/editor/src/web/cut.rs:487`). It works out how far from each note's written pitch. With a bend upward the Sampler reads faster and further. So the cut counts the bend's highest point, or the song would run out of sound in the browser and not in the app.

### 3.5 What comes first in one sample

Several things can happen to a lane in the same sample. The order is fixed, so live, export and every size of block agree. **Controllers, then Offs, then Ons, then bends.** In each group, the order the lane gives them. (Today bends share a place with Ons, and nothing says which is first: `core/runtime/src/event.rs`, `rank`.)

| In the same sample | The order sent | What you hear |
|---|---|---|
| A note starts with no bend | On | Its written pitch |
| A note starts bent | On, then a jump | Its first sample is already bent. The unbent pitch is never heard |
| A note starts bent and moving | On, a jump, then the segment | The same, then it moves. The jump is left out when the bend starts at 0 |
| One note ends and another starts on the same key (retrigger) | Off of the old, On of the new, then the new one's jump | The old one's tail keeps the pitch it ended on. The new one starts from its own bend, never from the old one's |
| Two notes start on the same key | On, On, then their jumps, each with its note's id | Two voices, each with its own bend |
| A segment ends where its note ends | Off | The tail holds the segment's exact last value |
| A point where its note ends, as a step | Off. The step isn't sent | The tail holds the value before the step |
| Two steps on one beat, or two points that fall on one sample | One jump, to the last | One change |
| A loop's end | Offs, then the next pass's Ons, then their jumps | Each pass starts the same |
| A seek or Stop | Controllers, Offs | The tails hold their pitch. No bend is sent for a note that has ended |
| An edit, at the start of a block | Offs of notes that are gone, Ons, then jumps for bends that changed | As 3.3 says |
| A note's end exactly between two blocks | Its Off is first in the next block | The same bits as with any other block size |

So there is never a bend for a note that hasn't started, and never one after its end. The lane's room counts bends, so none is dropped; a build with checks on stops if that is ever wrong.

### 3.6 Drawing it in Notes

It follows [taste.md](../step8/taste.md): quiet until asked for, no motion on a drag, the velocity strip stays as it is.

- A bent note shows a thin line that leaves it and moves over the rows. **One row is one semitone**, so the line is where the pitch is. A small label says "−70 cents" while you drag.
- **Bend** is a third tool beside Select and Draw, key **P** (free today, except while the computer keyboard plays notes, where the button does it).

| In the Bend tool | Mouse | Keys |
|---|---|---|
| Pick a note | Click it | As in Select |
| Add a point | Click within 6 px of the note's line, as on an automation clip (TL-6) | Return: halfway to the next point |
| Move a point | Drag it | ↑ ↓ 10 cents, with ⇧ a semitone; ← → a grid step |
| Off the grid, single cents | Hold ⌘ (Ctrl on Linux), as notes do (NOTE-6) | Hold ⌘ |
| Next or last point | | `]` `[` (Tab still goes round the controls) |
| Delete a point | Click it, then Delete | Delete |
| Leave | | Esc: the point, then the tool |

- **Right-click, Bend:** Fall, Scoop in, Clear. They work on every selected note and in every tool. Fall is 70 cents over the last 120 ms, worked out at the song's tempo there. One click makes it; the points can then be dragged.
- A drag is heard while you hold it, through the lane's lease (WRITE-22a), and is one undo step.
- Waiting versions show their bends in their ghosts. Drum lanes (Beat) have no Bend tool.
- Rows are 14 px high at first, so 10 cents is 1.4 px. The rows can already be made taller; the label and the arrow keys do the rest. A clickable mockup comes before phase 2's code, as it did for note effects. The bend is drawn on the note (the owner's decision); the mockup shows the strip as well, so the choice can be seen.

### 3.7 Where a bend can't be heard

The file keeps the bend. music2 tells you it isn't heard, in three places: `m2 check`, the app's problems, and the note itself, whose line is drawn dashed, with the reason when you point at it. It is a warning: the song builds and plays.

> Keys: 3 notes have a bend that Organ can't play. They sound at their written pitch.

| Where the lane goes | How music2 knows | Phase 1 |
|---|---|---|
| Sampler, Synth, FM, Wavetable, Clav, Electric piano, your own voices | The voice reads `note.pitch` | Heard. No notice |
| Organ, and any kernel that takes notes as events | From the graph: it takes events. A kernel that does follow says `bends = true` in its pack's `m2pkg.toml` | Notice |
| Drums | Their kernels say `bends = false` | Notice |
| A voice that never reads `note.pitch` | From the graph | Notice |
| A note effect (Chords, Arpeggiator, Scales, Echoes) | From the graph | Notice, with the effect's name |
| A CLAP plugin | From the graph | Notice, with the plugin's name |
| Two instruments on one lane, one of which follows | Each is looked at by itself | Notice for the other |
| MIDI export | | "4 bends are left out" |

- One notice for an instrument and a lane, not one for each note. Its code is `bend.unheard`. It is there in `--json`, so an agent finds out too.
- **A test keeps this true.** It plays a bent note through every instrument of std and the packs. Each that gives a notice must sound bit for bit as without the bend; each that gives none must not.

### 3.8 For agents, the CLI and TypeScript

| Way | What it is |
|---|---|
| The lane's file | Add `bend` to a note, as in 3.1. music2 checks it and reloads |
| A Tx | `m2 clips . json -` with the `notes` gesture and the clip's whole notes. The server checks the same limits |
| Reading | The graph gives a note's `bend` with the rest of it |
| `song.ts` | Nothing to add: notes are data, not code. `note.pitch` in a voice includes the bend; `note.bend` is the bend alone |
| Measuring | `m2 listen --wav` for a person's ears. `m2 listen` has no pitch reading, so an agent can't prove a bend with it. This note doesn't add one |

The guide's pages for the lane file and for agents get the field and the example of 3.1. A one-line `m2 clips . bend …` is optional: the file is already the short way.

### 3.9 Note effects, plugins, MIDI, the web

| Place | Phase 1 and 2 | Phase 3 |
|---|---|---|
| **Note effects** (RENDER-41) | The bend isn't heard behind one, and a notice says so (3.7) | The guard lets kind 2 through for a note its kernel is playing, gives it that note's new id, and sends it after the Ons. Scales, Chords and Echoes pass a bend on to each note they make (an echo's comes late with it). The Arpeggiator drops it: its notes are its own |
| **CLAP plugins** | The note plays unbent, with a notice | The host sends CLAP's tuning for that note every 32 samples along a segment and exactly at its end. Today it sends one at the start for a pitch between keys (`lib.rs:868`). A plugin may ignore tuning; the guide says so |
| **MIDI export** | Bends are left out, and the export says how many. Tuned pitches are rounded today too (`crates/editor/src/midifile.rs:12`) | Optional: a channel a note, as MPE files do |
| **MIDI import** | Skips bends, as today (`crates/editor/src/smf.rs:7`) | Optional |
| **A song on the web** | Works: the page runs the same engine on the same lane files. The exported recordings reach as far as the bends need (3.4) | |
| **Feeds from a game's page** | A feed's note is four numbers (`core/web/src/page.rs:638`), so no bend | `bend?` on the feed's note in `index.d.ts`, sent as a second list. Old calls keep working |
| **`m2 feed put`** | Takes a lane file's note, so it takes `bend` from phase 1. "Keep what played" keeps it (FEED-7) | |
| **Bounce** | The bend is in the audio | |
| **Bake to notes**, when it is built | | Writes the bends it hears into the notes |

## 4. Foundation and options

| Piece | Kind | Why | Phase |
|---|---|---|---|
| The `bend` field, its limits, every gesture keeping it | Foundation | Without it a bend is lost on the next edit | 1 |
| Segments, the lane's events and their order, the voice's offset | Foundation | The sound | 1 |
| Recordings and drums picked by the written pitch; the web's cut | Foundation | Without it a scoop plays the wrong recording | 1 |
| The notices of 3.7 | Foundation | A bend must never be lost quietly | 1 |
| The line shown on a note, not yet editable | Foundation | You must see what you'd otherwise overwrite | 1 |
| The Bend tool, its keys, Fall, Scoop in, Clear | Foundation | The owner's way in | 2 |
| Note effects pass bends on | Foundation for chords made by an effect | Or two features don't work together | 3 |
| CLAP tuning during a note; `bend` in page feeds | Foundation for those who use them | Same | 3 |
| Pressure and timbre | Optional | Few of our instruments would use them until each is given a meaning for them | 4a |
| MPE keyboards, and recording a bend | Optional | It needs such a keyboard, and gap #24's recording | 4b |
| Slide to the next note, curved lines, MIDI files with bends, a CLI verb | Optional | Comforts. Curved lines belong with automation's (gap #14) | later |

## 5. Alternatives

| Instead | Why not |
|---|---|
| Automate the track's pitch | It moves every note. That is today's limit |
| A track for each note | Works today for one fall. Settings drift apart, legato and voice limits break, and a chord of three is three tracks |
| Record the wheel into the clip (gap #24) | Useful, but still one bend for all notes |
| A bend lane beside the notes, tied to them by id | Notes have no ids. A second list must be kept in step on every edit |
| Named shapes only (`"fall": 0.7`) | Short, but the next shape needs a new word. The menu gives the shapes; the file keeps points |
| Points in ms | A tempo change would pull the bend off the beat. The menu does the sum for you |
| Pitches, not offsets | Transposing would have to rewrite every point |
| A and C in section 3.3 | A is steps or a flood; C never reaches an effect or a plugin |

## 6. Phases

Each is its own pull request, useful alone. The contract's rules come first, in a commit ahead of the code. Each test is written first and seen failing.

**Phase 1: a bend you can write and hear.** Two pull requests, so each can be reviewed by itself:

- **1a. The written pitch picks the recording** (3.4): `note.bend`, the kernels' new input, the two `.wasm` files. No file format, no new sound in any export.
- **1b. The bend:** the field, the engine and its order, every gesture keeping it, the web's cut, the notices of 3.7, the line shown on the note, the guide.

- First tests: a bent note reads and writes in canonical form; a bad one is refused in words; every gesture on a bent clip keeps it; a probe voice that puts out its own pitch matches the formula at every sample, at each block split.
- Then: section 9's list, live equals export, no allocation, old renders the same.
- Last: the three listening examples of [section 9.1](#91-the-listening-examples). **Then we stop.**

**Phase 2: a bend you can draw.** The mockup and the owner's yes, then the tool, keys, menu, preview while dragging.

- First tests: a browser suite that draws the fall with the mouse and again with keys only, checks the file is the same both ways, and undoes it in one step.

**Phase 3: bends everywhere notes go.** Two small pull requests: note effects (the kit learns the sixth word, so their pack's `.wasm` is rebuilt), then plugins and page feeds.

- First tests: a chord made by Chords bends as one; an echo's bend comes late by the echo's time; a plugin is sent the tuning values at the samples we expect; a page's feed bends one of two notes.

**Phase 4, options, each asked for on its own:** 4a pressure and timbre; 4b MPE input and recording.

**The first go or no-go is after phase 1:** the owner hears the three examples. If it isn't worth it, stop there, and the lead and its automation stay as they are. The field stays harmless.

### Contract rules the pull requests would add

The numbers are the next free ones when each lands; another design may take them first.

| Id | Draft |
|---|---|
| FMT-26 | A note MAY hold `bend`: up to 256 `[beat, semitones]` points from its start, −48 to 48, read as automation points are. Only 0 to `length` is heard; points outside are kept. One that is always 0 MUST NOT be written |
| RENDER-43 | Pull request 1a's, in the contract with it: `note.bend` is what is added to a note's written pitch, and what picks a recording or a drum picks by the written pitch |
| RENDER-44 | A bend MUST be added to its own note's pitch only, by the count of samples since its segment began, so any split into blocks gives the same bits. It stops at the note's Off. A lane without bends MUST render the same bits as without this rule |
| ABI-8 and RENDER-14, edited | Kind 2's third value is the length in samples to reach its value; 0 is at once. At one frame: controllers, Offs, Ons, then kind 2. None comes before its note's On or at or after its Off. The room counts them. (Phase 1: the host sends it to readers of a lane) |
| PKG-16 and KIT-20, edited | The key that picks a region or a drum is the note's written pitch, rounded: what `note.pitch` is without `note.bend` |
| WEB-55, edited | A recording's reach counts the highest point of the notes' bends |
| DIAG, one more | A lane with bends whose reader can't follow them MUST give the warning `bend.unheard`, naming both. A kernel says so in `m2pkg.toml` (`bends`) |
| RENDER-42, edited | Phase 3: a kernel MAY give kind 2 for a note of its own that sounds |
| NOTE-10 | Every note gesture MUST keep a note's bend whole. The Bend tool, its keys and its menu |

## 7. Dependencies

| On | What |
|---|---|
| The repo | A contract commit first; a mockup before the UI; `ci/check.sh --pr`; the nightly-only browser suites run by hand for phase 2 |
| The other three design notes | None is needed. **Matched A/B:** if it is built first, phase 1's listening uses it; else two exported files do. **Outside voices:** a voice is an audio clip, which this doesn't touch. **Sampling and slices:** a slice is picked by the note's written pitch (3.4), so a bend changes a slice's speed and never which slice plays |
| Gap #24 (recording) | Only phase 4b. Gap #14 (curved automation): shared drawing and maths, whichever is first |
| Outside | Nothing new to install. For plugins, our tests record what the host sends (`core/runtime/src/tests/live.rs:521`). Whether Surge XT, the plugin CI has, follows a tuning that moves isn't checked yet |

## 8. Risks

| Risk | What we'd do |
|---|---|
| A place that builds notes drops the bend without a word | The test over every gesture; the type has the field, so Rust won't build where it is forgotten. TypeScript would not notice, so its tests carry it |
| An old song's sound changes | The 30 fixed renders in `e2e/renders.sha256` must keep their hashes. If one moves, the design is wrong, not the hash |
| A bend is written but not heard (Organ, drums, an effect, a plugin) | The notices of 3.7, and the test that keeps them true for every instrument |
| Rebuilding std's kernels moves an old song's sound | The same 30 hashes. Pull request 1a is only this, so a moved hash has one cause |
| A third-party pack picks recordings by itself and doesn't pass `bend` | It works as today. The guide for pack writers says to pass it |
| A Sampler pitched far moves in quality, or many bends cost too much | The timing fixture of phase 1. The limit of 48 semitones is the one the Sampler's own tune has (`sampler.rs:552`) |
| Clicks at a jump, or a slide that sounds wrong on real recordings | Can't be known from numbers. The owner listens after phase 1 |
| Bending is fiddly at 14 px rows | The mockup finds out before code. The strip is the fallback |
| `Mono` with bends has many cases | A test for each line of 3.3's table; if it slows phase 1, `Mono` becomes its own small pull request before phase 2 |

## 9. Acceptance tests

"Machine" is checked by a test. "Ears" needs a person, and no number stands in for it.

| # | Do | Must happen | Tool | By |
|---|---|---|---|---|
| 1 | A4 and C5 together for a beat at 120 bpm, 48 kHz; A4 has `[[0.76, 0], [1, -0.7]]` | A4's pitch is 69 to sample 18,240 and 68.3 at 24,000 (440 to 422.6 Hz), on the formula at each sample between. C5's voice is bit for bit what it is with no bend | A probe voice, `core/runtime/src/tests` | machine |
| 2 | The same with the fall over early and held to the end, on a sine | The held tone is 422.6 Hz within 1 cent; C5 is 523.3 Hz | An engine test that counts cycles | machine |
| 3 | A chord A3, C4, E4: A3 falls 70 cents at its end, C4 scoops up from −1 over a quarter beat, E4 wobbles ±0.25 | Each voice follows its own formula, and equals that note played alone with its bend | Probe voice | machine |
| 4a | Two notes on one key that overlap, one bent up and one down; then the first one's Off | Two voices, each on its own formula. The Off ends the right one, and its tail keeps its pitch | `core/runtime/src/tests` | machine |
| 4b | A retrigger: a bent note ends and another starts on the same key, in the same sample | The order of 3.5. The new note doesn't inherit the old bend | the same | machine |
| 4c | More bent notes than voices, with each `steal` | A voice that is taken starts from no bend. The other voices don't change by a bit | the same | machine |
| 4d | A bent note let go with the pedal down | The bend stops at the Off, and its value holds until the pedal lifts and through the tail | the same | machine |
| 4e | Glide and legato between bent notes, there and back | No jump in pitch at either switch; the held note's bend is where it should be | the same | machine |
| 4f | A loop over bent notes, 3 passes, then a loop that starts inside one | Every pass is the same bits. The cut note doesn't sound | the same | machine |
| 4g | An edit of the bend, of the note's length, of another note, and of the tempo, each while the note sounds | 3.3's table: one jump and on, or not one bit changed. No click bigger than the jump itself | the same, and `core/play/tests/bit_identity.rs` | machine |
| 4h | **Every row of 3.5's table**, in blocks of 1, 7, 64 and 128 samples | The order given, and the same bits for every size | the same | machine |
| 4i | A Sampler with a recording for each octave; a note that starts at −12, −0.6, +0.6 and on a quarter tone | The recording of the written pitch each time, at the bent speed. The same for regions with turns, and for a drum | `std/kernels-src/src/sampler.rs` tests, `packs/@m2/drums` tests, one song | machine |
| 4j | The same song exported for the web, with a bend up of 12 | The page plays the same bits as the app, to the end | the `web-cut` suite | machine |
| 4k | A bent note into every instrument of std and the packs, and through each note effect | A notice exactly where the sound doesn't change (3.7) | a test over all of them; `m2 check --json` | machine |
| 5 | Render the 30 fixed songs | The same hashes | `e2e/renders.sha256` | machine |
| 6 | A bent song live, in blocks of odd sizes, and exported | The same bits. A swap that changes nothing changes no bit | `core/play/tests/bit_identity.rs` | machine |
| 7 | Bends starting, edits and loops while it plays | No allocation, lock or file read on the audio thread | `core/play/tests/no_alloc.rs`, `no_blocking.rs` | machine |
| 8 | Every clip gesture on a bent clip, then undo | The bend as in 3.2; undo gives the same bytes | `crates/editor/src/clips_tests.rs` | machine |
| 9 | A tempo change written inside a bent note | The line is straight in beats, right at the change | `sched.rs` tests | machine |
| 10 | Bends of 49 semitones, 257 points, a word for a number | Refused in words that name the note | `core/song/src/lane.rs` tests | machine |
| 11 | Draw test 1's fall by mouse, then by keys; shorten and lengthen the note; undo | The same file both ways; the fall comes back; one undo step each | A new browser suite, PR tier | machine |
| 12 | Phase 3: through Chords, Echoes, the plugin host, a page's feed | As section 6 says | Engine, plugin and web tests | machine |
| 13 | The three examples of 9.1, each against the same bars without its bends | Is the gesture as meant, with no click and nothing odd? | Exported files, or V and `m2 compare` | **ears** |
| 14 | The same three, as music | Is the song better with it, or only different? | The same | **ears** |
| 15 | Draw a fall and a scoop with no help | Did it go well, without the guide? | A try build | **the owner** |

### 9.1 The listening examples

Three short pieces, 8 to 16 bars each. Each is one song in two states. **The only difference between "before" and "after" is the `bend` fields**: "before" is made by a script that takes them out, and a check compares the two folders to prove it. Same notes, same sounds, same mix, same bars.

| | The music | What the bends do | What to listen for |
|---|---|---|---|
| **1. A falling note** | Slow, few notes: a held chord and a lone line on a recorded instrument | Two or three notes only. The last one sinks 70 cents as it ends; one leans in from 30 cents below | Does it sound like a feeling, or like a mistake? |
| **2. A chord that moves apart** | A pad chord of four notes, held for two bars, then the next | Each voice goes its own way, one down, one up, one still, one wavering, and all land together on the next chord | Can you hear the voices apart? Does the landing feel good? |
| **3. Rubber** | Loud electronic pop: a hard, plastic lead over a beat | Leaps of an octave and more that overshoot and spring back, dives at the ends, fast scoops | Is it exciting? Does it stay in tune where it lands? |

For each: the whole mix, and the bent instrument alone; as they are, and at matched loudness, with the gains written beside them.

**For a listening agent outside music2,** a folder it can take as it is: the pairs with names that don't say which is which, in random order, with the questions and a form for the answers. The key stays apart until the answers are in. `m2 compare --blind` makes these files if it is built by then; else a script does. No model is called from music2 or from its checks, and nobody's answer decides a merge.

Three separate things come out, and the report keeps them apart: **what the machine proved** (tests 1 to 12), **what listeners heard** (13), and **whether the music got better** (14). The agent that builds this can't hear, so it claims only the first.

The songs' text goes into the repo, beside this note. The sound files don't.

## 10. Effort

Agent time is what I'd take. Writing is quick, about 7.25 s for 1,000 tokens, so all the code of a phase is minutes. The rest is builds and checks.

| Phase | Code | Tests | How the time adds up | Agent time | The owner's time |
|---|---|---|---|---|---|
| 1a | ~200 | ~250 | writing and reading 10 min; the kernels' rebuild and ~5 builds, 30; 1 to 2 full checks at 22, 33; the queue, 16 | **about 1½ h** (1 to 2½) | none |
| 1b | ~900 | ~1,000 | writing and reading 30 min; ~18 builds with their tests at ~4 min, 72; 3 full checks, 66; the queue, 16; the three examples, 30 | **about 3½ h** (3 to 6) | 30 min: listen, go or no-go |
| 2 | ~900 | ~500 | mockup 15; writing 20; ~15 rounds of UI build and browser suites at ~4, 60; 3 checks, 66; the queue, 16 to 32 | **about 3 h** (2.5 to 5), plus one more round for each change you ask for | 45 min: the mockup, then a try build |
| 3 | ~700 | ~600 | two pull requests: writing 20; ~15 builds, 60; the kernels' rebuild 10; 4 checks, 88; the queue twice, 32 | **about 3.5 h** (3 to 6) | 10 min: listen |
| 4a, 4b | not sized | | Each needs its own page first | | a keyboard, for 4b |

- **For scale:** the versions feature was 1,615 lines in 33 files, docs included, and went from its first commit to merged in about 2 hours (`62400032`). Phase 1 touches the audio path, so I put it higher. The first draft of this note said about 3 hours for it; the kernels, the web's cut, the notices and the three examples are what was added.
- **What makes it unsure:** the 4-minute build round is a guess from past work, not a measurement. `Mono` and edits while playing are the likely places to need another round, and each extra check and queue is about 40 minutes.
- **What sets the date** is the owner's listening after phase 1 and the mockup before phase 2, not the building.

## 11. What it doesn't do

- It doesn't judge or claim that a bend sounds good.
- No bend recorded from a wheel or a keyboard, and no MPE input, unless phase 4b is asked for.
- No curved lines between points, no vibrato that keeps going by itself (a bend is points; a voice's own LFO is code).
- No bend on audio clips: a clip has its own pitch, and a voice its own notes (`sung`).
- No bends on Organ or drums. They say so.
- No scale or tuning system, and no change to how a written pitch between keys plays.
- No AI in the app, nothing sent anywhere. An agent writes the same file a person does.

## 12. The owner's decisions

Given on 2026-12-22, after reading the first draft.

| Question | Decision | Where |
|---|---|---|
| A note is made longer. Does its fall move to the new end? | **No.** Points stay where they were put, counted from the note's start, and hidden ones are kept. An explicit "stretch" may come later | 3.2 |
| Draw on the note, or in a strip below? | **On the note.** The mockup shows both | 3.6 |
| Stop after phase 1 to listen? | **Yes** | 6 |
| MPE keyboards? | **Later.** Nothing here may stand in their way | below |

| Also asked for | Where |
|---|---|
| FMT-2 settled in the contract before any code | 3.1; done in this note's pull request |
| A fixed order for events in one sample | 3.5 |
| Same key twice, stealing, the pedal, glide, loops, tempo, edits while playing | 9, tests 4a to 4h |
| Which recording a bent start picks | 3.4, test 4i |
| Clear words where a bend can't be heard | 3.7, test 4k |
| Old hashes unchanged, and safe in real time | 9, tests 5 and 7 |
| Three examples, before and after, for ears and for an outside agent | 9.1 |

**What keeps MPE possible.** An event names its note by id, live notes too, so each finger can send its own. Kind 2 already has pressure and timbre beside pitch, with the same length word. The lane's fields `pressure` and `timbre` are left free, with the same points. A live finger would send short segments, and nothing in the voice would change. Phase 1 tests that the event carries all three kinds; it plays only pitch.
