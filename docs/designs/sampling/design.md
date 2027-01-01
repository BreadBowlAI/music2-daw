# Sampling: cut a sound once, play it anywhere

**In short**
- You cut one recording into named pieces, **slices**: "light", "on", "latch". You play them from keys, place them on an audio track, or call them by name in code.
- A slice is written **once**. Move its edge, and every hit that uses it follows. Detach one hit, and only that one changes.
- First, and useful alone, the Sampler learns three things it can't do today: stop at an **end point**, play **backwards**, and **fade** its edges so a cut doesn't click.
- The slices live in one new file, `data/slices.json`: your ears' decisions, one line a slice, easy to read, to compare and to undo.
- The engine learns nothing about slices. By the time a sound plays, a slice is plain numbers. So the app, an export and a web page keep playing the same bits.
- You make slices by hand first. A list of word times comes next, and finding the hits by itself comes last, as an option.
- A song with no slices keeps its exact bits, and a test proves it.
- Status: **proposed, 2026-12-22: nothing is built; the owner reviews it first**.

Base: main `fe740e51` (0.6.1). Claims about today's code name the file and line. Sizes in the plan are estimates.

| Word | What it means |
|---|---|
| Slice | a named part of a recording: where it starts, where it ends |
| Region | the Sampler's word for "this file, on these keys, played this way" |
| Fade | a few thousandths of a second where the sound rises from, or falls to, silence |
| Choke | a new hit stops the last one, as a closed hat stops an open one |
| Frame | one moment of a digital recording: 48,000 of them make a second at 48 kHz |

## What you can do with it

1. **Play a break.** Four sounds from two recordings: the words "light" and "on", a phone's latch, one metal hit. Each gets a key. You write bars 25 to 28 in the piano roll, whose rows say the names, and try ten rhythms in a minute. Today each hit is a clip you place and trim by hand.
2. **Fix a clipped word once.** "light" starts a little late, so its L is missing, and it plays twelve times. Drag its edge left once: all twelve are fixed. The one hit you liked short was detached, so it stays.
3. **Pull a word into the chorus.** The last word plays backwards into the downbeat, from the same slice as the word itself. It fades in, stops dead on the beat, and doesn't click.

A producer who knows Simpler, Slicex or Serato Sample expects: cut at the hits or by hand; a piece per key, in order; each piece stopping the last; reverse and fades; one piece played as a melody. All of that is here. What those keep inside one instrument, music2 keeps in the song, so an audio track and code can use the same piece.

## What exists today

| Piece | Today | Where |
|---|---|---|
| Start point | A region has `offset`, in frames | `core/script/sdk/core.ts:455`, [PKG-15](../../architecture.md#component-descriptors) |
| End point, reverse, fades | None. A one-shot region plays to the end of its file | `std/kernels-src/src/sampler.rs:596`; [gaps #22](../../gaps.md) |
| Click at the start | A region starts at full level, even in the middle of a sound, unless `attack` is above 0 | `std/kernels-src/src/sampler.rs:417` |
| Attack, release, one-shot or gate | One setting for the whole Sampler | `std/src/sampler.ts:85` |
| Each piece stops the last | Works: give every region the same `group` and `off_by`. The cut is a 4 ms fade to exact silence | PKG-16 rule 8; `CUT_FADE`, `sampler.rs:96` |
| Loop | Start and end, both played, with a short crossfade | PKG-16 rule 5 |
| Audio clips | Start, length, `offset`, fades, `reverse`, pitch, each written in every clip. No link between two clips | `core/song/src/lane.rs:292` |
| Names on the roll's keys | Yes, for an instrument whose descriptor names its notes (a kit). Not for one song's Sampler | `crates/editor/src/note_names.rs:24`, `web/src/lib/rowNames.ts` |
| A file many regions share | Decoded once and shared | `core/runtime/src/tests.rs:1945` |
| A song file a Sampler plays | Its hash isn't written down, so a changed file isn't noticed. A clip's is ([FMT-15](../../architecture.md#assets-and-hashes)) | `core/song/src/data.rs:676`, `:637` |
| Slicing | Nothing | gaps #52 |

**Memory.** The Sampler holds a file whole ([FMT-24](../../architecture.md#assets-and-hashes)): one minute of stereo at 48 kHz is about 11.5 MB for a 16-bit file, and 23 MB for a 24-bit one. Forty slices of it add forty short rows of numbers, not forty copies. Audio tracks stream from the disk, so a slice placed as a clip holds nothing whole.

## The design

### 1. The Sampler's foundation

A region gains four optional fields:

| Field | Meaning | Left out |
|---|---|---|
| `end` | the last frame played, as a loop's end is; at or after `offset` | the file's last frame |
| `reverse` | plays the same part backwards, from `end` to `offset` | `false` |
| `fade_in` | seconds, from silence, a smooth curve | 0, as today |
| `fade_out` | seconds, reaching exact silence at the region's edge | 0.004 when the sound stops inside the file: at an `end`, or backwards at an `offset`. Else 0 |

**How they play** (new rules of PKG-16):
- **The fade out is worked out from the frames left**, divided by the speed. So it ends on the edge at any pitch, and when the pitch bends. In a very short slice both fades apply at once, multiplied: quieter, never a click.
- **Backwards is a mirror.** The kernel reads the file through a small window (`Window::fill`, `sampler.rs:302`). For a reversed region it fills that window from the other side. The loop, the end, the crossfade and the fades then run forwards in mirrored frames, unchanged. So a reversed region gives the exact bits of a file saved backwards. That is a strong test.
- **A loop with an end:** the loop lies inside `offset..end`; one outside it is refused at the build. The loop holds while the note does, then the sound plays on to `end`, not to the end of the file.
- **A choke, a release and a fade** multiply. The first to reach silence ends the region.
- **A note's end in gate mode** works as today.

**Attack, release and mode, per region or not?**

| Value | Decision | Why |
|---|---|---|
| attack | Not per region | `fade_in` is that. The Sampler's own `attack` still applies to all, on top |
| release | Per region, later and optional | One word may ring while the others stop. Chops don't need it on day one |
| mode | Per region, later and optional | A held vowel beside one-shot hits needs it. Two Samplers do it today |

**How the kernel's numbers grow.** A region reaches the kernel as a row of numbers that says its own length first: 15, or 17 with choke groups (`std/src/sampler.ts:46`). A shorter row takes the defaults, and extra numbers are skipped (`regions_of`, `sampler.rs:177`). So the four new ones go **at the end**: 21 in a row, sent only when some region of that Sampler uses one of them, as choke groups did it.

- An old song sends the same 15 or 17 numbers, so its compiled graph is the same, byte for byte.
- The kernel skips the new maths when a region has none, so an old song's samples are the same.
- A pack made before this keeps working. A pack that uses `end` asks for the newer `@m2/core` ([PACK-23](../../architecture.md#packs)).
- One other place reads these rows: the web export's own copy (`crates/editor/src/web/cut.rs:535`). It changes in the same pull request.

**Packs and SFZ.** A pack's `instruments/*.toml` takes the same four fields (`core/song/src/instrument.rs:158`). The SFZ import reads `end` and `direction=reverse`, which it counts as ignored today (`crates/editor/src/sfz.rs:617`), and `ampeg_attack` as `fade_in` where regions differ.

### 2. Where slices live

One file for the song, `data/slices.json`:

```json
{"sounds": [
  {"asset": "vox/hook.wav", "hash": "9f2c3a1be07d44c1", "slices": [
    {"id": "k3f9q2zt", "name": "light", "from": 57600, "to": 76800, "key": 36},
    {"id": "m8w1xn40", "name": "on", "from": 76800, "to": 91200, "key": 38, "fade_out": 0.02}]}]}
```

| Field | Meaning |
|---|---|
| `asset`, `hash` | the file in `assets/`, and the 16-character pin a clip also writes (FMT-15) |
| `id` | 8 characters, as a clip's ([FMT-11](../../architecture.md#lane-files-and-clip-ids)); unique in the song; never changes |
| `name` | unique in its file, 1 to 40 characters |
| `from`, `to` | frames of the file. `to` is the first frame **not** played, so two slices side by side share one number |
| `key` | the key it sits on, 0 to 127. Optional |
| `root` | the note it was sung or played at, for playing it as a melody. Optional, 60 |
| `fade_in`, `fade_out` | seconds. Optional: 0.001 and 0.004 |

**Why frames.** They are exact. The file can't change under them, because an asset is never overwritten ([FMT-14](../../architecture.md#assets-and-hashes)) and its hash is written beside them. And the build mustn't open audio files ([FMT-16](../../architecture.md#assets-and-hashes)), so it couldn't turn seconds into frames. The app and `m2` show and take seconds.

**Why the key is written on the slice.** If keys were counted from the order, cutting a new slice in the middle would push the later ones up a key, and your melody would play the wrong words. A new slice takes the next free key.

**What a slice owns, and what a hit owns:**

| The slice (all hits follow) | Each hit (its own) |
|---|---|
| its two edges, its fades, its name, its key, its root | when it plays, how loud, at what pitch, forwards or backwards |

The request for this note put reverse in the slice. I'd put it in the hit: the same word forwards and then backwards is one slice, not two edges to keep in step.

**Rules for the file.** It is read as part of a snapshot, like the arrangement ([FMT-6](../../architecture.md#paths)). It has one written form, one slice a line, sorted by `from`, so git merges it. Unknown fields are refused. A broken file blocks an edit as a broken arrangement does ([FMT-9](../../architecture.md#lane-files-and-clip-ids)), and the last good version plays on. The song's format number stays: before 1.0 an optional file needs no bump. An older music2 says it doesn't know the file, and refuses a lane that links to it.

### 3. Three uses of one slice

**From a key.** `@m2/core` gains one function, `slices(file)`. It gives ordinary regions:

```ts
import { slices, track } from "@m2/core";
import { sampler } from "std/sampler";

const hook = slices("vox/hook.wav");

// Every slice, each on its own key, each one stopping the last.
export default track("chop", { name: "Chop" }, ({ lane }) => sampler(lane.notes("hits"), { regions: hook }));
```

| You write | You get |
|---|---|
| `hook` | every slice that has a key |
| `hook.on({ 36: "light", 38: { slice: "light", reverse: true } })` | keys chosen in code, as `zones` writes them |
| `hook.across("light", { keys: [48, 72] })` | one slice on many keys, sped up or slowed down around its `root` |
| `hook.get("latch")` | one region, for a list you write yourself |
| `hook.ring()` | the same slices, none stopping another |

A name that isn't there is an error at the build, naming the nearest one. **Each slice stops the last** by default: every region gets the same `group` and `off_by`, which plays today.

**As a clip.** An audio clip may say `slice` in place of its file, offset, length and fades:

```json
{"id": "p4c7v2ha", "start": 100, "slice": "k3f9q2zt", "gain_db": -2, "reverse": true}
```

music2 fills in the rest when it reads the lane, so the engine gets the clip it knows today. Its length in beats comes from the slice's seconds and the song's tempo at that place. Writing `slice` beside `asset`, `offset`, `length`, a fade, warp or sung notes is refused: a value has one home ([HOME-1](../../architecture.md#homes-of-values)). A tempo drag shares every lane as it is (`with_arrangement`, `core/song/src/data.rs:131`), so lanes with linked clips must be worked out again there.

**From code by name.** As above: `hook.get("light")`, in any call that takes a region.

**How the build learns them.** Code may not read `data/` (FMT-6a), and that stays. The slices of the snapshot are handed to the build as an input, as code is. A pack's data instruments already reach a build as something made for it (`DataReader`, `core/script/src/lib.rs:145`). So the same snapshot still gives the same song. The cost: moving an edge compiles the song, which should stay under 100 ms ([PLANE-4](../../architecture.md#planes-of-change)). While you drag, linked clips follow live; a Sampler follows when you let go, and a slice ringing at that moment fades out ([RENDER-25](../../architecture.md#plans-data-and-arrangement-swaps)).

### 4. Follow, detach, and what goes wrong

| You do | What happens |
|---|---|
| Move a slice's edge | Every key, clip and code use follows. One undo step |
| **Detach** a clip | The slice's numbers are written into that clip, and the link goes. It sounds the same, and is alone from then on |
| **Make this hit its own** on notes in the roll | A copy of the slice, "light 2", on the next free key; the chosen notes move to it |
| Rename | Clips link by id, so they don't notice. Code calls by name: the app says which lines use it, and changes nothing until they can all follow |
| Delete a slice in use | The app lists the uses, and offers to detach the clips first. Notes on its key would be silent, and it says so |
| **Use another file** (a new take) | The slices keep their ids, names and keys, and point at the new file. Any that don't fit are named, and nothing is written |
| The file is gone | `asset.missing`, as today: silent there only |
| The file changed outside music2 | `asset.changed`, with **Pin it as it is now**. This now covers Samplers too |
| A slice ends past its file, or a link has no slice | A new error, `slice.missing` or `slice.range`, naming it. Silent there only |

### 5. Making slices

1. **By hand.** In the wave: ⌘E cuts at the playhead, drag an edge, ⌘R names, Delete removes, ⌘J joins two that touch. The keys already mean split, join and rename in the app ([the taste guide](../step8/taste.md) §5.1).
2. **Equal parts, or a list of times.** "Into 8." Or a plain text file with a start, an end and a word on each line, in seconds, which free audio editors and word-timing programs write. music2 calls no such program. A song has no lyrics of its own today, so words come only from that file.
3. **Find slices, optional.** As Find notes works (`crates/editor/src/sung.rs:41`): a pack's **measure** reads the file ([VOX-41](../../architecture.md#a-voices-notes)) and says how strongly a hit starts at each moment. The editor turns that into slices, writes them, and you fix them. Running it again keeps your names, keys and moved edges where they still overlap, as Find notes keeps your edits.

### 6. The app, `m2`, agents, the web

**The app.** One new thing on screen, the **slice strip**: the file's wave with thin lines at the edges and each name at its start. It sits above the grid in the Notes view, when the track's Sampler plays slices or the clip you chose is linked.
- The roll's rows say the slice names, through the names it already draws for kits. The build passes each region's name along beside the graph, so no name can change the sound.
- A linked clip shows its slice's name and a small link mark.
- An edge two slices share moves both. Snapping goes to the nearest zero crossing; holding ⌘ turns it off.
- Click a slice to hear it. Motion, colour and words follow the taste guide. A mockup comes before the code, for the owner.

**`m2` and agents.** `m2 slices <song>` with `list`, `add`, `split`, `set`, `delete` and `relink`; a slice is written `vox/hook.wav:light`. `m2 clips detach`. One route, declared once ([AGENT-8](../../architecture.md#agents)), takes the same gestures as JSON. Each is one checked Tx and one undo step (AGENT-2). An agent may also edit the file.

**The web.** The slices are gone before the bundle is made. Only two things change in the export:
- A one-shot region a note plays is kept whole today ([WEB-55](../../architecture.md#the-web)). With an `end`, it is kept up to its end, so a pack's long file shrinks.
- A cut always keeps the first part of a file. So a slice from minute three keeps the three minutes before it. And only **packs'** files are cut: the song's own go in whole (`cut.rs:186`). One 24-bit vocal of three minutes stereo is about 52 MB. §Foundation lists the fix as optional.

**Plugins.** Nothing changes. A CLAP sampler keeps its own files and its own cuts.

### 7. New contract rules

The pull requests would add these to [the contract](../../architecture.md), each in a commit ahead of its code. `SLICE-` is a new, unused prefix.

| Id | Draft |
|---|---|
| PKG-15 | adds `end`, `reverse`, `fade_in`, `fade_out`, and `name` (words, never sent to the kernel), with their checks |
| PKG-16, rules 9 to 11 | the end and its fade; backwards as a mirror; a loop inside the end |
| WEB-55 | a one-shot region with an `end` is reached to its end, not whole |
| SLICE-1 | `data/slices.json`: its fields, its one written form, in the snapshot, class Code |
| SLICE-2 | `from` and `to` are frames of the file its hash names |
| SLICE-3 | an id never changes; a name is unique in its file; a key is written, never counted |
| SLICE-4 | the build is given the snapshot's slices; `slices()` returns PKG-15 regions, and nothing else reaches the graph |
| SLICE-5 | a linked clip writes no value its slice owns; it is resolved where the song's data is read |
| SLICE-6 | an edge's move is one undo step and reaches every use; Detach keeps the sound of the clip |
| SLICE-7 | Find slices keeps names, keys and edited edges |

## Foundation and options

| Piece | Kind | Why | Phase |
|---|---|---|---|
| `end`, `reverse`, fades | **Foundation** | Everything else stands on it, and it helps every sampled sound | 1 |
| `data/slices.json`, `slices()`, `m2 slices` | **Foundation** | One home for a cut. Nothing links without it | 2 |
| Names on the roll | **Foundation** | A chop on rows called C2 and D2 can't be read | 2 |
| Linked clips and Detach | **Foundation** | The owner's ask: one edge, every hit | 3 |
| The slice strip | **Foundation** | A musician cuts by eye and ear, not in a file | 4 |
| Equal parts, a list of times | Optional | Quick to build, quick to use | 5 |
| Find slices | Optional | Saves time on drums. Weak on soft words, so never the only way | 6 |
| `mode` and `release` per region | Optional | Real SFZ instruments want them | 7 |
| A smaller web file: only the parts used, from the song's own recordings | Optional | Only matters for a long file on a page. Needs a new WAV written | not planned |

## Alternatives

| Instead | Why not |
|---|---|
| Keep clips as they are, and a list of start times in code | It works today, and is the fallback. But an edge is then written twelve times, and is fixed twelve times |
| Slices in a file beside the recording, in `assets/` | Assets never change and aren't in a snapshot (FMT-14, FMT-6). A file there that you edit all day breaks both, and undo with them |
| Slices written inside each clip or each Sampler call | Two homes. The audio track and the Sampler couldn't share one |
| Write each slice as its own WAV | An edge moved is a new file each time. Many files, and the material past the edge is lost |
| Copy the numbers into every clip, and update them all on a move | A hand edit or an agent makes one copy differ, and nothing says which is right |
| The engine reads slices itself | A drag wouldn't need a compile. But the engine, the web player and every export would learn a new thing, and each could disagree |
| A new Slicer instrument beside the Sampler | A second engine with the same loops, chokes and turns to keep in step |
| Slices that stretch to the tempo | A different job, already done by a clip's warp. Left out on purpose |

## Phases

Each is one pull request, useful alone. The contract goes first, then the tests, which must fail, then the code.

| Phase | You get | Tests first |
|---|---|---|
| **1. End, reverse, fades** | Any Sampler region, pack or SFZ can stop, turn round and fade. No slices yet | reversed equals a file saved backwards; the click bound; the same graph for old songs; a page keeps less |
| **2. Slices and names** | `data/slices.json`, `slices()`, `m2 slices`, the route, names in the roll | the file's round trip; build refusals; one edge, all keys; undo; a changed file is noticed |
| **3. Linked clips** | The same slice on an audio track; Detach | one edge, all clips; a detached clip's bits; a tempo drag |
| **4. The slice strip** | Cut, drag, name and hear them in the app | a browser suite: cut, name, play, undo; nothing moves on its own |
| **5. Parts and times** (optional) | "Into 8", and a word-times file | bad lines named by number; a file at 44.1 kHz |
| **6. Find slices** (optional) | A first cut to fix | clicks at known places; edits kept when run again |
| **7. Mode and release per region** (optional) | Closer SFZ | as phase 1's |

Stopping after phase 1 or 2 leaves nothing half built.

## Dependencies

- **Repo rules.** A kernel changes, so `std/build.sh` rebuilds it, std's version goes from 0.10.0 to 0.11.0 and `@m2/core`'s from 2.6.0 to 2.7.0 (then 2.8.0 for `slices()`). Neither crate nor npm dependency is added.
- **Owner first.** Phase 4 needs a yes on a mockup.
- **Outside programs.** None. Phase 5 reads a text file that others may write.
- **The other three notes.** This one needs none of them, and can be accepted alone.

| If this is built first | What changes here |
|---|---|
| Per-note pitch and expression | The Sampler already follows its note's pitch sample by sample, so a bend plays on a slice. The fade out is worked out from the speed, so it holds |
| The matched and blind A/B | Nothing. It would be the way to judge two fade lengths |
| Outside voices and vocal takes | A take is a new file. **Use another file** moves the slices to it, and the take's word times come in through phase 5 |

## Risks

| Risk | What I'd do |
|---|---|
| An old song changes by one bit | The null tests below run first and stay. If one fails, the phase stops |
| The default fades soften a drum's first hit | 1 ms is a guess. The owner listens; each slice can say 0 |
| Every use follows, and someone wanted only one to | The link mark, the number of hits shown while you drag, one undo, and Detach |
| Your code has an error, so a slice's edge can't move until it is fixed: slices are part of the build. (Clips and notes can still move, [WRITE-14](../../architecture.md#bases-and-revisions).) | Say so on the strip, naming the line. The last good version plays on |
| Two people write the file at once | One line a slice; a Tx names the hash it started from ([WRITE-12](../../architecture.md#bases-and-revisions)) |
| An edge moved while the song plays cuts a ringing slice | It fades, as any sound edited while it plays. Clips follow live |
| Longer slices make linked clips overlap the next ones | They add together, as overlapping clips do today (`core/runtime/src/audio.rs:1010`). The app shows it |
| Eight notes starting on one sample may miss a choke | A limit of choke groups today. A chop is one or two notes at a time |
| A long vocal fills memory | Say its size on the card. Streaming the Sampler is gaps #22 |

## Acceptance tests

"Machine" is a test in CI. "Ears" needs a person. **Nobody has judged any of this by ear, and I can't.** So this note never says a sound is good, only what must be true of it.

| Done | Must happen | Checked by | Who |
|---|---|---|---|
| Every recorded render, before and after | The same hashes, `sampler-regions` and `examples/sampler` among them | `core/session/tests/renders.json`, `e2e/renders.sha256` | machine |
| A song with no slices, compiled by both versions | The same graph, byte for byte | a new test over every fixture | machine |
| A 1 kHz tone cut mid-wave by `end`, at 0.5, 1 and 4 times its speed | No jump between two samples above the tone's own steepest plus the fade's (π ÷ 2 ÷ the fade's samples). The last sample is exact silence. Without the fade, the same test fails | `std/kernels-src/src/sampler/tests.rs` | machine |
| A reversed region, with a loop, at three pitches | The bits of the same region on a file saved backwards | the same file | machine |
| The same slice hit 16 times, each cutting the last | Each cut fades to exact silence in 4 ms; no hit is late | the same file; `m2 listen` | machine |
| One vocal, 8 slices, a two-bar hook in notes | Live, the export, 1, 2, 3, 4 and 7 threads, and a page: the same bits | a new fixture in `core/play/tests/bit_identity.rs` and the web renders | machine |
| **One edge moved once** in bars 25 to 28 | Twelve hits change: keys, clips and code. A detached clip keeps its bits. One undo brings every bit back | `crates/editor`, then `m2 render` twice and compare | machine |
| A clip detached | The song's bits don't change | the same | machine |
| A slice added in the middle | No other slice's key moves | `crates/editor` | machine |
| The file removed, then changed | `asset.missing`, then `asset.changed`; the rest plays | `core/song` | machine |
| The same cut by the app, by `m2` and by hand | The same file, byte for byte | the browser suite and `apps/m2` tests | machine |
| 40 slices of a one-minute file | One copy in memory | as `a_kernels_file_is_decoded_once_across_edits` | machine |
| A drag of an edge | Every frame sharp; the wave follows the hand | frame times in the browser suite; then a person | machine, ears and hand |
| The hook, beside the same hook made of today's clips | Someone says which they'd keep, not knowing which is which | the owner | **ears** |
| The default fades on a word, a drum and a metal hit | No click heard, and the hit still hits | the owner | **ears** |

## Effort

Agents build this repo, so the time is mine: writing, then builds and checks. Writing is small: a line is about 12 tokens, and I count six times that for reading back, thinking and changes. At 7.25 s per 1,000 tokens, 1,000 lines is about 9 minutes. A round of `ci/check.sh --pr` is 20 to 23 minutes here, and the merge queue about 16.

| Phase | Lines, code + tests | Writing | Builds and small tests | Full checks + queue | **Agent time** | Owner's time |
|---|---|---|---|---|---|---|
| 1. End, reverse, fades | 650 + 750 | 12 min | 40 min | 2 to 3 rounds + 16 min | **about 2 h** | 15 min: listen for clicks |
| 2. Slices and names | 1,500 + 1,300 | 24 min | 60 min | 3 rounds + 16 min | **about 2¾ h** | 15 min: read one file, try one hook |
| 3. Linked clips | 800 + 900 | 15 min | 45 min | 2 to 3 rounds + 16 min | **about 2¼ h** | 15 min: move an edge |
| 4. The slice strip | 1,400 + 600 | 17 min | 75 min | 3 rounds + 16 min | **about 3 h** | 45 min: mockup, then the feel; likely twice |
| 5. Parts and times | 350 + 300 | 6 min | 25 min | 2 rounds + 16 min | **about 1½ h** | 5 min |
| 6. Find slices | 550 + 500 | 9 min | 45 min | 2 to 3 rounds + 16 min | **about 2 h** | 20 min: try it on five sounds |
| 7. Mode and release | 250 + 300 | 5 min | 25 min | 2 rounds + 16 min | **about 1½ h** | 10 min |

- **The foundation, phases 1 to 4: about 10 hours of agent time.** With the options, about 15. One after another: 2 to 4 each stand on the one before.
- **The line counts lean on two like it.** Choke groups added 2,293 lines in 67 files, docs and recorded files too (#83). A voice's notes added 4,788 in 59 (#91).
- **What makes it unsure:** a wrong first idea in the kernel or the strip costs a whole round; a flaky suite costs one more. Phase 4 can double if the feel is wrong.
- **What sets the date** is the owner's listening and trying, about 1½ hours in all for the foundation, over several days.

## What it doesn't do

- It doesn't stretch a slice to the tempo, or keep a slice's length when its pitch moves. A slice played higher is shorter.
- No crossfade between two slices, no velocity layers of slices, no filter or envelope per slice.
- No slices on the takes of a comp, and none inside a pack for others to use. A pack writes regions.
- It doesn't hear words. No lyrics, no speech tools, no AI, nothing sent anywhere.
- The Sampler still holds whole files, and very high notes still sound harsh (gaps #22).
- It doesn't change what an unlinked clip does.

## Questions for the owner

1. **Should I build phase 1 alone first, and stop for your ears?** I recommend yes. It helps every sampled sound, even if slices are never built.
2. **When you drag the edge of one linked clip, should they all move?** I recommend yes, with the number of hits shown, and Detach for the one that differs. The other way, one clip quietly unlinks, and you find out twelve hits later.
3. **Should each slice stop the last one by default?** I recommend yes: chopped vocals and breaks usually work like that. One word in code lets them ring.
4. **Are the options (word times, Find slices, mode per region) wanted now?** I recommend waiting until you have cut one real hook by hand. That shows which one is missed.
