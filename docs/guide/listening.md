# Listening

**In short**
- `m2 listen` measures loudness, peaks, octave bands, stereo and masking. It can also save a [WAV preview](#preview-a-change), whole or in [short files that join up](#a-long-stretch-in-short-files), and a picture of the bands.
- `m2 compare` measures a change against the song as it is, turns the louder one down to the other, and saves both, for you or something that can hear: [Compare a change](#compare-a-change).
- Both render in a program of their own, at background priority, and write nothing into the song.
- Neither reads pitch: they can't say which notes play, or if one is in tune. That takes ears, or the notes' file.
- Report what you measured separately from what you heard, and [which bars nobody has heard](#say-which-bars-were-heard). Ask the musician to listen.
- A song meant for streaming aims at about −14 LUFS, its true peak at −1 dBTP or under: [How loud a song should be](#how-loud-a-song-should-be).
- A track more than about 20 dB under the mix before the master is hardly heard: [Will a track be heard?](#will-a-track-be-heard)

`m2 listen` renders the bars on its own, in a program of its own, never through the app's playback: at background priority (on a Mac the efficiency cores, which playback doesn't use; on Linux the lowest class there is, which gives a core to playback at once), its plugins in a program of their own at background priority too, and one at a time on the computer (a second waits for the first). With the app open it reads the song's saved files, as `m2 render` does. It asks the app only for what it needs, its loop (without `--bars`) and your mute and solo (with `--as-heard`), and waits 5 seconds at most: when the app doesn't answer, it reads the ones the song keeps in `.music2/` and says so (`app`). When a plugin's window changed its sound and it isn't saved yet, it names it (`unsaved_plugins`): the listen hears its saved state. It writes nothing into the song, and refuses a flag it doesn't know, or a picture in the song, before it renders anything.

- **The range.** `--bars 9-16` (or `--bars 9`), counted from 1; without it, the loop when one is on, else the song to the end of its last clip. A song with no clips has no bars to listen to, and says so. It starts 2 bars early with nothing playing, as playback does after a jump, so a range from bar 4 on is approximate (notes held from before then and the tails of what played earlier are missing), and it says so; from the song's start it is exact, the export's sound. The second before the range only sets the meters going, so a range that starts on a loud note reads it as it is. A track that plays nothing in the bars can still read quiet, not silent: what it played in the 2 bars before rings on into them (an echo, a reverb's tail).
- **The mix**: loudness in LUFS (integrated, and the loudest 3 seconds), as ITU-R BS.1770 and EBU R128 measure it; the true peak in dBTP, between samples too; the sample peak, RMS and crest (peak minus RMS) in dB; ten octave bands, 31.5 Hz to 16 kHz, in dBFS; stereo: how alike the two sides are (correlation, from −1 to 1), the side's level against the middle's (width, in dB), and whether the lows under 120 Hz are mono; samples over 0 dBFS; and samples that weren't numbers (NaN, infinity), counted and read as 0, for the mix and each track.
- **Each track, two ways**: its own sound, before its mixer channel, as a stem is; and as it reaches the mix ("as heard"), after its channel's pan and fader, with its bands and stereo too: before the master. A track whose channel goes to a group bus (`to: "drums"`) is read at its own fader, and says so (`to`); the bus is measured as a track of its own, as it reaches the mix. A track in no channel, in two, or in one with another track has only its own sound, and says why.
- **The mix, two places**: `mix` is the song's output, what you hear, after the master and whatever follows the mixer (a compressor on the whole mix). `before the master` (`before_master`) is what the mixer sums: every track as heard, added up. Compare a track's "as heard" with that line, never with `mix`: the master moves both alike, and the words say by how much. A song without std's mixer has none, and says why.
- `--tracks kick,bass` measures those alone: every other track silent, as your solo of them makes it (a bus they reach still plays, and a sidechain still hears its track), so the mix lines are theirs too. With `--as-heard` your mute holds, and your solo keeps only the tracks both name.
- **Masking**: which tracks cover each other, among what the master adds up (a group bus, not the tracks inside it), moment by moment, every 50 ms: two tracks mask each other in a band only in a moment where both sound, each has sound of its own in that band (louder than −60 dBFS, and not just what the band beside lets through), and each is within 6 dB of the loudest there. Each pair says its band, how much of the range they mask each other for (`share`, 0 to 1), and their levels then; two tracks that take turns never mask each other, and a bass ducked under the kick masks it only where the duck lets go. The words show the 12 pairs that mask the most; `--json` has them all (`jq '.masking[] | select(.share > 0.2)'`). Silent tracks are listed.
- `--as-heard` hears what you hear: your listening mute and solo (the open app's, else the ones the song keeps in `.music2/`), by each track's key, in a change too. It says so (`"as_heard": true`, with what is muted and soloed). Without it, every track is heard, whatever you muted.
- `--with tx.json` checks a Tx (as `m2 tx --check` does) and leaves the song alone. Then it measures the same bars of the song as it is and as it would be after the change, each at its own tempo (a change of tempo moves them, and it says so, `moved`), and says both and the difference: only what changed, tracks by key, what was measured and isn't now (a track gone silent: `"silent": {"was": false, "now": true}`), tracks added or taken out, and masking that began, ended or changed how long. Is the change better, or only louder? [`m2 compare`](#compare-a-change) says.
- **A part left out.** A song with an `error:` in it (a lane file that is refused, a sample that is missing) still plays, with that part silent, and the numbers can't tell that from a rest. `m2 listen` prints the error beside them. With `--strict` it stops instead: exit status 1, nothing rendered, no new file, and the picture that was there stays. It judges the whole song, as [`m2 check --strict`](code.md#when-somethings-wrong) does, whichever tracks and bars you name. `m2 render --strict` does the same.
- `--png out.png` draws the bands over time. With `--with`, it shows the proposed mix. Its blocks, top to bottom: the mix, then with `--tracks` one for each track, in that order, as heard. In each block, 31 rows, a third of an octave each, 20 Hz at the bottom to 20 kHz at the top; a column for each 50 ms, left to right (longer songs merge columns: `column_ms`). A cell's colour is its level: black at −80 dBFS or quieter, through violet, magenta and orange, to pale yellow at −10 dBFS or louder. The words and the JSON (`png`) say so too.
- `--to boss@bar` plays the song with a move to a part, as a game's `to("boss", { at: "bar" })` makes it, asked just after the first of the bars starts: with `@bar` it lands on the next bar line (`@beat`, `@end`, `@now` as `to()` takes them). It measures the bars' time: before the move, the move, and the part after it, looping as a game's does, and says where it landed (`to`). The song needs markers ([games](games.md#music-parts-and-to)).
- `--json` prints it all as one JSON object; without it, in words. The numbers describe the render. Only an agent that opened the audio can say what it heard. With the app open, it can point at the bars (`m2 point <song> bars:9-16 "…"`) for you to play, and after its change you press V to hear before and after; its last line says so only then.

```bash
m2 listen ~/Music/music2/song --bars 9-16 --json | jq '.mix.lufs, .masking'
m2 listen ~/Music/music2/song --bars 9-16 --with brighter-hats.json --json | jq .difference
```

## Preview a change

From the song folder, start with two bars. Pick fresh names in a folder outside the song.
The first line saves the mix. The second checks a [proposed edit](api.md) in `../edit.json`
and saves both versions without applying it.

```bash
m2 listen . --bars 1-2 --wav ../mix.wav --png ../bands.png --json
m2 listen . --bars 1-2 --with ../edit.json --wav ../try.wav --strict --json
```

- **One preview.** `../mix.wav` holds the mix after the master. Add `--tracks bass` to hear
  just the bass through the same mixer and master. Add `--as-heard` to respect your mute and solo.
  The WAV starts at the first sample of the range and stops at its end. Earlier bars warm up
  the sound. For a later range check `exact` and `approximate` above.
- **Before and after.** The second line writes `../try.before.wav` and `../try.after.wav` only.
  A tempo change can make one longer. Check `before.seconds` and `after.seconds`.
  If the command fails, it removes the new previews. It never replaces an existing WAV.
  These two are as loud as they come out. To judge which is better, use
  [`m2 compare`](#compare-a-change), which writes them matched in loudness.
- **A change music2 can't read.** If the edit puts something wrong in a lane's file, that lane plays
  what it had before, so both files sound the same and the difference is empty. It isn't a change
  that does nothing: look for an `error: with the change:` line. With `--strict` the command stops
  there: exit status 1, no files. With `--json` it prints `"ok": false` and each side's `problems`
  (`before` and `after`): an error in `after` alone is the edit's.
- **Safe outputs.** Nothing `m2 listen` writes can change what it reads. It refuses, before it
  renders, an output that is a link or a hard link, that is the file it measures or the change it
  checks, or that shares a name with another output (in a comparison, the `--wav` name too). Names
  count as the same the way the disk compares them: on a Mac's usual disk, `MIX.wav` and `mix.wav`
  are one name.
  `--png` may draw over only a PNG with one name. It draws beside it first, and replaces the old
  picture only if no other program changed it in the meantime. If anything fails, the old picture
  stays.
- **What the numbers mean.** Look under `wav` in the JSON, or `before.wav` and `after.wav` for a
  pair. Each gives the file's `path`, sample rate in Hz (`rate`), `channels` (2), `bits` (24)
  and `frames` (pairs of samples). The meters read the mix before conversion to the WAV.
  A sample above 0 dBFS is clipped in the file. The meters still report it.
- **For agents.** [How an agent listens](agent-listening.md) has a test of what reaches you (sound,
  pictures or numbers), and how to work with each. Wait for success before you open a file. With audio
  input, open the WAV as audio using your own tools, both files at the same level. With image input,
  open the PNG and read `png.blocks` for the track names. Say which evidence you used. music2 itself
  plays and uploads nothing. Remove temporary previews when you're done.

## Compare a change

The louder of two sounds seems better for a moment, whatever else changed. `m2 compare` takes that
away. It renders the same bars of the song as it is and with your change, measures both, and turns
the louder one down until the meter reads the same for both files. It never turns one up. A side over
0 dBFS, the most a file can hold, goes down too, and the other with it: its tops would be cut off, and
it would read quieter. It plays nothing, and writes nothing into the song.

You can do all of this before the change is in the song, with the app open or closed:

1. **Change.** Write the change as a Tx, music2's name for one edit, in a file outside the song:
   `../edit.json` ([how](api.md#edits)). Don't make it yet.
2. **Compare.** From the song's folder, the bars it changes, and a fresh name for the files:

   ```bash
   m2 compare . --with ../edit.json --bars 5-6 --wav ../try.wav --strict
   ```

3. **Read the numbers.** Here the hook is 3 dB louder:

   ```text
   bars 5-6, 4.1 s
   before  -12.2 LUFS, peak -1.1 dBTP   gain  0.00 dB   ../try.before.wav
   after   -11.7 LUFS, peak -1.2 dBTP   gain -0.56 dB   ../try.after.wav
   matched at -12.2 LUFS. Approximate: it played from bar 3.
   once matched, what differs is 16.5 dB under the song
   Nothing was played, and the song is as it was.
   ```

4. **Send the two files** to something that can hear: your own audio input, another agent, or the
   musician. Say that they are matched, and each one's gain.
5. **Land it**, if it's better, then delete the two files:

   ```bash
   m2 tx . ../edit.json --as agent --why "the hook, 3 dB up"
   ```

| It says | It means |
|---|---|
| `before`, `after` | the song as it is, and with the change: its loudness and true peak, as they come out |
| `gain` | how much that side's file was turned down. `0.00 dB`: not at all |
| `Same loudness` | under 0.2 dB apart, too little to change a choice: neither was turned down, unless one is over 0 dBFS, or over a `--target` or `--ceiling` you gave |
| `Only louder: 2.0 dB`, `Only quieter` | once matched, nearly nothing is left: the change is a change of volume |
| `once matched, what differs is 16.5 dB under the song` | how much of the sound isn't the same, wave for wave, once its loudness is taken away. It isn't how big the change sounds: a tiny detune of a wide synth can leave more than a drum taken out. Only the bars that changed are counted, so one changed bar gives nearly the same number over the whole song as by itself: a few dB apart, by how loud that bar is in the song |
| `Short: a rough match` | under 3 seconds: one loud hit decides the loudness. Compare more bars |
| `Not matched:` and why | a side is silent, too quiet (as it is, or once it is turned down), or shorter than 0.4 seconds: there is no loudness to match. Or, very rarely, a part of it is right at the level where the meter stops counting: compare other bars |

- **Matched is not equal.** The meter reads the same for both. Your ears may still find one louder,
  as when one is much brighter. And the numbers can't say which is better.
- **As they are.** `--levels raw` writes both sides without a gain: of a song, bit for bit what
  `m2 listen --wav` writes. `--levels both` writes the matched pair and the raw one:
  `../try.before.raw.wav` and `../try.after.raw.wav`. The words and the JSON say each file's gain,
  so a file turned down is never taken for the song. A raw side over 0 dBFS is cut off in its file.
- **Lower still.** `--target -15` turns both down to −15 LUFS, for many pairs at one level. When one
  side is quieter than that already, it changes nothing. `--ceiling -1` turns both down until no true
  peak is over −1 dBTP, which leaves room for an MP3.
- **The same as `m2 listen`.** `--bars`, the 2 bars it plays first, `--as-heard`, plugins, and
  [what it refuses to write over](#preview-a-change).
- **A part left out.** A change that music2 can't read in full leaves that part playing what it had,
  so it measures as no change at all. `--strict` stops there: it prints the problems, exits 1 and
  makes no file, as [`m2 listen --strict`](#preview-a-change) does. Two files take no `--strict`.
- **Two files.** `m2 compare old.wav new.wav --wav ../pair.wav` compares two WAV or FLAC files, each
  whole and at its own sample rate, and writes `../pair.a.wav` and `../pair.b.wav`.
- **`--json`** has it all: `a` and `b`, the two sides; `match`, with the loudness both end at
  (`target`) and the two `gains`, or `why` there is none; `left_over`; and `files`, each with its
  `side`, `levels` (`matched` or `raw`), `gain`, and the loudness and true peak of the sound
  `without_gain`, and of the file as it reads, `with_gain`.
- **Exit status.** 0: done, also when you only measured and there is no match. 1: it failed, `--strict`
  found a part left out, or you asked for matched files and there is no match; no file is left. 2: a word it doesn't take.

### Without knowing which is which

Who knows which side is the change hears what they expect. With `--blind` the files have no names:

```bash
mkdir ../blind
m2 compare . --with ../edit.json --bars 5-6 --wav ../blind/pair.wav --blind --key ../key.json --strict
```

- It writes `../blind/pair.1.wav` and `../blind/pair.2.wav`. Which is 1 is drawn at random, each time.
- Its words and its JSON don't say which is which, and give no side's numbers. Only the key does:
  `1` and `2`, each side's numbers, and both files' SHA-256, to check an answer against the right
  pair.
- The key has to go to another folder than the files, and not to one inside it. Then you can hand
  over the folder as it is. Start with an empty one: an earlier `try.after.wav` beside them would
  give the answer away.
- Don't read the key before the answer is in. If you made the change and will listen too, let
  someone else listen: one agent makes the pair, another hears it.
- What the files can't hide, it says (`may_tell`): with `--levels raw`, that the loudness may tell; and
  that they have different lengths or sample rates.

### A long stretch, in short files

Some listeners take only a few seconds of sound at a time, and an agent's audio input may leave a longer
file out without a word: it [finds its length first](agent-listening.md#how-long-a-file-reaches-you-whole).
`--every 4` cuts the preview into files of 4 bars each:

```bash
m2 listen . --bars 1-10 --wav ../mix.wav --every 4 --json
```

It writes `../mix.01-04.wav`, `../mix.05-08.wav` and `../mix.09-10.wav`, and no `../mix.wav`. They
are cut from one render, so what rings on at the end of one file goes on in the next. Joined
together, they are the one file `--wav` makes, sample for sample. Three listens of their own don't
join up: each starts 2 bars early with nothing playing, so held notes and long tails are missing.

| In the JSON, under `parts` | It says |
|---|---|
| `files` | each file's `path`, its `bars` (`[5, 8]`), and its `start`, `end` and `frames`. `start` and `end` count frames from the song's first one. `end` isn't in the file: it is where the next one starts |
| `every`, `rate`, `channels`, `bits` | the bars in each file, frames a second, 2 channels, 24 bits |
| `music2`, `song` | the version that rendered, and a hash of the song it rendered. If both are the same as in an older listen, the song hasn't changed since. (Not for a pack you try from a folder: a change to its code doesn't show) |

- A second is about 290 KB at 48,000 frames a second. Choose the number of bars by what your
  listener takes.
- With `--with`, both versions are cut at the same bars: `../mix.before.01-04.wav` and
  `../mix.after.01-04.wav`. The JSON has `parts` under `before` and under `after`.
- The last file stops where the bars stop. What still rings after the song's last clip is in
  `m2 render`'s file.
- It needs `--wav`, and doesn't go with `--to`.

### Say which bars were heard

A report says three things apart, by bars:

| Say | For |
|---|---|
| heard | bars whose audio you opened as sound, or the musician played |
| measured | bars you only have numbers or a picture for |
| not checked | the rest |

If you can't hear, give the musician the files and ask one question they can answer by ear about
bars you name: "In `../mix.05-08.wav`, can you hear the bass under the kick in bar 6?" Not "does it
sound good?".

## How loud a song should be

The first line, `mix`, says how loud the song is, and its true peak:

```text
mix          -12.9 LUFS, short-term max -12.7; true peak -0.7 dBTP; crest 12.6 dB; …
```

| Measure | Aim for | Why |
|---|---|---|
| Loudness, in LUFS (loudness as ears hear it): the first number | about −14 LUFS, for a song meant for streaming | streaming services play songs at about −14 LUFS: a louder song is turned down there, so being louder wins nothing |
| True peak, in dBTP (the loudest point, between samples too; 0 is the most a file can hold) | −1 dBTP or under | over 0 the song can distort when it's played; the MP3 or AAC a streaming service makes of it can raise its peaks a little, so leave 1 dB |

- Measure the whole song: `m2 listen .` with no `--bars` (with the app open, its loop when one is on), or the WAV you rendered, `m2 listen ../song.wav`.
- The master's `db` moves the whole song up or down. `m2 controls .` lists it, and the master's `ceiling`: in the starter, `song.ts#1/@db` and `song.ts#1/1.ceiling`.
- The master's limiter keeps every sample under its `ceiling`, but a true peak, between samples, can read a little over it. The starter's ceiling is −1.5 dB, so its true peak stays under −1 dBTP. A master that leaves its ceiling out has −1 dB, and its true peak can read −0.7 dBTP: set the ceiling to −1.5 (`m2 set . 'song.ts#1/@ceiling' -1.5`, the id `m2 controls` lists) and measure again.
- Turning the master's `db` up pushes the song into its limiter, which flattens the peaks: a few dB too far, and the drums lose their punch. Measure after each change.
- A game's music has its own target, against the game's sound effects: [How loud: the music against the sound effects](games.md#how-loud-the-music-against-the-sound-effects).

## Will a track be heard?

`m2 listen` gives each track's loudness as it goes into the mix: its "as heard", in LUFS, after its channel's level and pan, before the master. Beside the mix, the line `before the master` is the mix at that same place: every track as heard, summed. Compare the two. The master (its level, its limiter, a compressor on the whole mix such as the starter's) comes after both and moves them alike, so it doesn't change the gap; the `mix` line is after it, so a track compared with that is off by whatever the master does. A rule of thumb from mixing, not a measure of anyone's hearing:

| A track's "as heard", against the mix before the master | What a listener hears |
|---|---|
| within about 10 dB | plainly: it changes the music |
| 10 to 20 dB under | a detail, heard by someone listening for it |
| more than about 20 dB under | little or nothing, unless it plays where nothing else does: compare its octave bands with the mix's, and see the masking lines |

- Say the line before the master reads −14 LUFS. A track at −20 as heard is plainly heard; at −30, a detail; at −40, little or nothing, unless it is the only sound that high or that low (hats often are).
- A track that should be heard and isn't: turn its level in the mixer up (`m2 controls .`), or turn down a track that masks it in its band.
- `--tracks kick,bass` measures those alone, every other track silent: the two mix lines are then theirs.
