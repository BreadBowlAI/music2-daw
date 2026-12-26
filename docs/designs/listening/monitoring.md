# A song over time, in numbers and one picture

**In short**
- Today `m2 listen` says how loud eight bars are. It can't say *which* of them drops, or that the bass is missing in bar 17, unless you ask for each bar alone.
- **Proposed:** the same listen also gives its numbers **bar by bar**, and draws **one picture with words on it**: loudness, tracks, notes, masking and stereo, over the same bar lines.
- For an agent that sees, the picture shows where to look. For one that only reads, the numbers by bar say the same. For one that hears, both say which bars to hear.
- No second engine. One render, the one meter music2 has. A trial on a 24-track song took about 3 % longer.
- `m2 listen` as it is today doesn't change: not its words, not `--png`.

**Status:** a proposal, for [#306](https://github.com/BreadBowlAI/music2-daw/issues/306). **Nothing is built, and nothing may be before the owner says yes.** The [roadmap](roadmap.md) lists the decisions. Beside this page: [the review folder](review-folder.md) and [the test for listening agents](evaluation.md).

Code is cited at `dcb713cc` (the branch of [#293](https://github.com/BreadBowlAI/music2-daw/pull/293)). Rule ids are [the contract's](../../architecture.md). **The agent that wrote this can't hear.** It says nothing here about how a song sounds.

![A mock of the picture: loudness, tracks, notes, spectrum, masking and stereo over bars 1 to 8 of the starter song](images/overview-mock.png)

*A mock, drawn by a script in a browser from real numbers of the starter song. music2 can't draw it yet.*

## What you could do with it

1. **Find a hole.** In a test song of 24 tracks and 64 bars, the bass rests for one bar, bar 17. One bar of 64 moves the bass's own loudness by less than 0.1 dB, so today's number says nothing. In the picture there is a gap.
2. **See if the chorus lifts.** The parts side by side, by the names of the song's markers. In the starter song the second half is 0.7 dB louder than the first, and that is when the hook comes in. If a lift is wanted, or a drop, is the musician's to say.
3. **See when two tracks cover each other**, not only that they do: the bass and the hook, from bar 5 on.
4. **Check a change without ears.** Before, after and the difference, bar under bar: "only bars 5 to 8 changed, and only the hook".

## What exists today

| Piece | What it does | Where |
|---|---|---|
| The meter | loudness (LUFS), true peak, crest, bands, stereo, silence, clipping, for a whole range | `crates/editor/src/listen.rs` |
| Its 10 ms steps | the loudness of every 10 ms, for the mix, the mix before the master, and each track twice (its own sound, and as heard) | `listen.rs:394` |
| Its 50 ms moments | ten octave bands for each track; masking is counted from them, then they are thrown away | `listen.rs:157`, `:740` |
| The picture | 31 rows of a third of an octave, a column each 50 ms. No words, no bar numbers, no scale | `listen.rs:164`, `listen/png.rs` |
| One render for all | every track's sound is measured on its way through one render | `listen/hear.rs:62`, `:420` |
| Exact bar lines | `--every 4` cuts the sound at the bar's own frame | AGENT-54; `apps/m2/src/listen_parts.rs` |
| Before and after | two renders, measured; the gain that matches them | AGENT-48, AGENT-52; `crates/editor/src/compare.rs` |
| Parts of a song | the markers and their names | `m2 markers` |
| The notes as they play | every note's start, end, pitch and velocity in beats, with no render | `core/song/src/lane.rs:1366` |
| Waveforms in the app | the peaks of one audio file, kept in a cache | `crates/server/src/peaks.rs` |

So the numbers over time are mostly there already, inside one listen, and not given out. [The gaps list](../../gaps.md) names the rest: no words on the picture, no loudness of each moment, nothing about what is lost in mono.

## The proposal: three ways out of one listen

### A. Numbers by the bar: `--per`

```bash
m2 listen . --per bar --strict --json      # a row for each bar
m2 listen . --per beat --bars 5-6 --json   # closer
m2 listen . --per part                     # a row for each marker's part
```

The JSON as it is today, and under it `per`. Shortened:

```json
"per": {
  "unit": "bar",
  "silent_under": -70,
  "rows": [
    { "bars": [4, 4], "frames": [297931, 397241], "seconds": [6.207, 8.276],
      "mix": { "level": -12.5, "true_peak": -1.2, "crest": 11.4, "clipped": 0,
               "correlation": 0.95, "width": -15.6, "mono": -0.1 },
      "tracks": { "bass": -18.4, "chords": -23.3, "hook": null },
      "notes": { "bass": 4, "chords": 3, "hook": 0 },
      "masking": [ { "tracks": ["bass", "chords"], "hz": 1000, "share": 0.62 } ] }
  ]
}
```

*(The shape, not a measurement: some of these values are made up.)*

- `level` is loudness **without the meter's gates**. A gate leaves quiet parts out of a song's one number. In a bar you want them in. It has its own name, so that nobody takes it for the `lufs` beside it.
- `null` means silent: under −70. Never a very small number, never a missing key.
- `notes` counts what is **written**. `tracks` is what **sounds**. They stand side by side as they can differ: a tail sounds on in a bar without notes, and a track with notes can be silent by mistake. That second case is the one worth finding.
- `masking` has at most the three pairs that meet most in that bar, each in its strongest band. All pairs of every bar would be megabytes.
- `mono` is what a phone's one speaker loses, in dB. It follows from sums the stereo meter keeps already.
- With `--per part`, a row also has `name`, and `change`: how far its level moved from the part before. A song without markers says so and exits 1.
- In words, `--per` prints a short table: the bar, the mix, and which tracks came in or stopped.

**And one small thing for every `--json`**: the song's hash and music2's version, which today come only with `--every`. Then two listens can be known to be of the same song.

### B. One picture with words on it: `--overview out.png`

The picture above. From the top: loudness; how loud each track reaches the mix; the written notes; where the mix sits from low to high; the pairs that cover each other; left and right.

- **Bars run along the top and the bottom**, and every panel uses the same lines. The axis counts beats, not seconds, so a change of tempo moves nothing, and the same bars always sit at the same place.
- **The scales never change** with the song: −36 to −6 for loudness, −50 to −10 for tracks. Two pictures can be laid side by side.
- **Silent is white. Very quiet is not**: it gets a faint fill. In the first mock a hi-hat at −55 looked as if it wasn't there.
- **The title says what it is of**: the song, its bars, the first letters of its hash, music2's version, and whether the render is exact. If a part was left out, a red line says which. With `--strict` there is no picture at all.
- **At most 24 tracks**, the loudest, in the order of the song, and "9 more in the JSON".
- **The JSON maps the picture to the song**: for each panel its box in pixels, and for the time axis the pixel, the frame, the bar and the second of each bar line. An agent that sees something at x = 730 can say "bar 6".
- `--png` stays what it is. Agents and the guide use it today, and its rows are finer.

**More detail is fewer bars, not another format.** `--overview --bars 17-18` draws two bars as wide as 64, so a cell is an eighth of a beat instead of a beat. The compact report and the detailed one are then the same picture.

### C. Before, after and the difference

`m2 compare . --with ../edit.json --overview ../change.png` draws the panels for Before, for After, and for the difference: blue for less, red for more, ±12 dB always. The two sides are **as they are**, and the picture says which gain would match them. If they were drawn matched, a change that only made the song louder would look like no change. `--per` gives the same three as numbers.

Two sides with different tempos or lengths aren't drawn one over the other. It says why.

## The eleven things asked for

| # | | Verdict | Out through |
|---|---|---|---|
| 1 | Waveform, peaks over time | **numbers yes, picture no** | `true_peak`, `crest`, `clipped` in each row; a red mark in the loudness panel where the mix clips |
| 2 | Loudness over time, 3 s and 400 ms | **yes** | `level` in each row; both lines in the picture |
| 3 | Spectrogram | **yes**, with words | a panel; `--png` stays for more |
| 4 | Stereo width and correlation over time | **yes** | `width`, `correlation`, `mono`; a panel |
| 5 | Which tracks play, and how loud | **yes, first** | `tracks`; a panel |
| 6 | Masking by track and time | **yes** | `masking`; a panel |
| 7 | Notes, the line of a melody | **yes** | `notes`; a panel |
| 8 | Before and after, lined up | **yes, after the others** | `m2 compare --overview`, `--per` |
| 9 | Contrast from part to part | **yes** | `--per part` |
| 10 | Attacks | **later** | `crest` in each row does part of it |
| 11 | One set of coordinates | **yes, first**: the others stand on it | `frames`, `bars`, `seconds` in each row; the picture's map |

### Each one, closer

**1. Waveform.** *Solves:* finding a click, a hole, a clipped place. *Today:* the peak and the count of clipped samples of a whole range; peaks of audio files in the app. *Reuse:* the meter's peak, reset at each row, as the live meter in the app does. *A picture tells:* where it is loud, where it stops. *It can't tell:* tone, pitch or balance; a mix after a limiter is one full block. That is why it gets no panel: the loudness line and the clip marks show the same, and more.

**2. Loudness over time.** *Solves:* "does it lift", "is it flat". *Today:* one number, and the loudest 3 s. *Reuse:* the 10 ms steps. *A picture tells:* rises, drops, a flat line. *It can't tell:* if a rise feels like one: that is also harmony, density and what came before.

**3. Spectrogram.** *Solves:* too much low end, a harsh band, a dull part. *Today:* `--png`, without words. *Reuse:* its rows, as they are. *A picture tells:* where the energy sits, and when. *It can't tell:* which instrument it is, if a note is in tune, or if bright is good. At 31 rows, notes aren't told apart.

**4. Stereo.** *Solves:* a pad that disappears on a phone. *Today:* correlation and width of the whole range. *Reuse:* the same sums, one set for each row. *A picture tells:* the bars where the two sides fight. *It can't tell:* where in the room something sits, or if wide is right. One track that cancels can hide behind a mix that doesn't, so the numbers can also give a track's own (`--tracks pad`).

**5. Tracks.** *Solves:* a silent instrument, a missing bass, everything playing all the time. *Today:* `silent`, for a whole range. *Reuse:* each track's 10 ms steps. *A picture tells:* who plays when, holes, entries. *It can't tell:* if a rest is meant. The words of the musician do that, so an agent has to ask, or report it and not repair it.

**6. Masking.** *Solves:* a melody nobody can follow. *Today:* pairs, and how much of the range. *Reuse:* the moments it is counted from, before they go. *A picture tells:* which pair, in which bars. *It can't tell:* if it is heard as a problem. The count doesn't know about pan, and two parts that double each other are meant to meet.

**7. Notes.** *Solves:* a tune with no shape, a wrong register, bars that all repeat. *Today:* only the data files. *Reuse:* the notes as they play. *A picture tells:* range, rests, density, repeats. *It can't tell:* what an arpeggiator or a sampler makes of them; it is what is written, and says so. Bends are drawn as lines once [per-note pitch](../expression/design.md) is in.

**8. Before and after.** *Solves:* a change that did more than it said. *Today:* one difference for the range. *Reuse:* both listens. *A picture tells:* where it changed, and where nothing did. *It can't tell:* which is better.

**9. Contrast.** *Solves:* a song that is as full in the verse as in the chorus. *Today:* one listen for each part, by hand. *Reuse:* rows, by the markers. *Numbers tell:* level, bands and the number of tracks from part to part. *They can't tell:* if the listener is moved.

**10. Attacks.** *Solves:* weak drums, late hits. *Today:* nothing measures an attack. For written notes the start is known exactly and needs no measuring. For recordings it does, and a detector is new sound analysis with its own errors. So later, if the [test](evaluation.md) shows agents miss what it would find.

**11. Coordinates.** *Solves:* "at 0:43" from one agent and "bar 22" from another. *Today:* only `--every` gives frames. *Reuse:* its cuts at the bar lines.

## What a trial showed

I put the extra sums into the real meter, in a throwaway build, and timed it on this project's Linux server. Other work ran beside it, so these are rough.

| | Today | With rows |
|---|---|---|
| 16 bars, 24 tracks | 8.0 s | 8.3 s |
| the same, with a true peak in each row | | 8.5 to 9.1 s |
| memory | 69 MB | 69 MB |
| the whole song, 64 bars, 24 tracks | 32 s | not timed |

| Size | |
|---|---|
| a row for each bar, 6 tracks | about 220 bytes a bar |
| a row for each bar, 24 tracks | about 540 bytes a bar: 35 KB for 64 bars |
| every 10 ms step as JSON, for the same song | 12.6 MB: so they are never printed |
| the mock picture | 100 KB for 8 bars and 6 tracks, 113 KB for 64 bars and 24 tracks |

It also found four mistakes that the real one must not make:

1. **Rows have to be cut at the bar line's own frame.** Cut on the meter's 10 ms steps, the hook "played" at −36 in bar 4, one bar before it comes in.
2. **Cells have to be parts of a beat**: an eighth, a quarter, a beat, a bar; the smallest that is 4 pixels wide. Cells of 50 ms drift against the beat and draw stripes that aren't in the music.
3. **One row for a pair**, in its strongest band. Listed by band, one pair filled four rows.
4. **An average over a bar hides a hole.** So the picture's cells are finer than its bar numbers.

**Long songs.** A listen's memory grows with the length and the tracks already today: worked out, not measured, about 40 MB for 10 minutes and 24 tracks (the 10 ms steps and the 50 ms moments). Rows add a few sums each. The picture has a fixed width, so a cell of a long song is a bar. The time is the render's: on a Mac a listen runs on the slow cores ([gaps](../../gaps.md)), and nobody has measured there how long.

**Nothing is stored.** No cache, nothing in the song's folder.

## Letters without a new dependency

music2 has nothing that draws text into a picture. The words need only letters, digits and a few signs. So: a small bitmap font of our own in the code, about 100 characters of 5 × 7 dots. A font library would be a dependency, a licence and a source of small differences between computers, all for labels. A track whose name it can't write gets its key, which is always plain letters.

## Same song, same picture

- The same song, bars and music2 on the same computer give the same bytes. A test holds that.
- Between a Mac and Linux the last digits of a sound can differ. Whether the pictures differ is to be checked, and written down, before anything promises it.
- A render that isn't exact (a plugin, a random stream that started elsewhere) says so in the title, as the JSON does today.

## Rules it would need

One new rule for `--per` and one for `--overview`, beside AGENT-25 and AGENT-47, in the contract before the code. In short: they come from the listen's one render and one meter; rows are cut at the bar line's frame; they change nothing `m2 listen` says without them; a song with a part left out can't be drawn as if it were whole; outputs follow AGENT-47.

## Built in steps, and how each is checked

Sizes: **S** is under about 400 lines with its tests, **M** about 800 to 1,200. Each step is one pull request.

| Step | What | Size | Stands on | Done when |
|---|---|---|---|---|
| 1 | The song's hash and music2's version in every `--json` | S | nothing | the same song gives the same hash, an edited note another; nothing else in the JSON moved |
| 2 | `--per bar`, `beat`, `part` | M | 1 | rows are cut at the frame `--every` cuts at; the rows' energy adds up to the range's; a track that comes in on bar 5 is `null` in bar 4; a tempo change and a 7/8 bar hold; without `--per`, words and JSON are the same bytes as before |
| 3 | The picture: letters, axes, tracks, loudness | M | 2 | each cell's colour is read back from the PNG and matches the row it stands for; the same run twice gives the same bytes; a part left out is written on it; `--strict` draws nothing |
| 4 | The other panels: notes, spectrum, masking, stereo | M | 3 | as step 3, a test for each panel |
| 5 | `m2 compare` with `--per` and `--overview` | M | 4 | a change of one track in two bars colours that track and those bars, and nothing else |
| 6 | The guide: what an agent reads in it, and what it can't | S | each step takes its part along | a new agent with only the guide finds a planted hole |

**How much good it does is not known.** A picture that a person reads easily may not help an agent. [The test](evaluation.md) is there to find out, with and without the picture, before step 5 is worth building.
