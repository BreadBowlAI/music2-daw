# listen-bench-1: what can an agent hear in a preview?

**In short**

- A blind pilot for [WAV previews](../wav.md) ([AGENT-46](../../../architecture.md#agents)). It
  uses 24 pairs of short WAVs from music2's own songs: 18 controlled changes (3 each of timing,
  distortion, masking, pitch, balance and arrangement) and 6 identical controls.
- A listener with audio input says what changed from A to B. The intended listener is GPT-6.3
  Astra in an audio-capable Codex session. A script scores the answers against a key the
  listener never saw.
- **Status:** the tools were built, and a dry run passed every check, on 2026-12-18. A first
  pilot then ran once, with audio alone: see [the record](record.md#the-first-pilot).
  [listen-bench-2](../listen-bench-2/README.md) follows it, comparing audio, readings and both.
- Not part of CI, and no model is part of music2: a listener uses its own tools, outside.

## The protocol, fixed before any listening

**Passages.** Each is 2 bars of a song in this checkout, made with `m2 new`, rendered by
`m2 listen <song> --bars <bars> --with <tx> --wav <name> --json`: 24-bit stereo at 48 kHz.

| Passage | Song | Bars | Length |
|---|---|---|---|
| `starter-3-4` | the Starter beat (`templates/starter`), 116 BPM | 3–4 | 4.14 s |
| `starter-5-6` | the same, with its hook | 5–6 | 4.14 s |
| `starter-7-8` | the same, with its clap fill | 7–8 | 4.14 s |
| `first-song-1-2` | `examples/first-song`, 124 BPM | 1–2 | 3.87 s |

**Changes.** Each change is a Tx that writes whole files. The edit for each is in
[trials.mjs](trials.mjs). "Obvious" and "subtle" are what the builder meant. The measured sizes
are in the record.

| Fixture | Passage | Part | The change, original to edited |
|---|---|---|---|
| timing-1, obvious | starter 5–6 | clap | one hit a 16th later (129 ms) |
| timing-2, subtle | starter 7–8 | clap | one hit 1/16 of a beat earlier, a 64th note (32 ms) |
| timing-3, subtle | first-song 1–2 | kick | one hit 1/16 of a beat later, a 64th note (30 ms) |
| pitch-1, obvious | starter 5–6 | hook | one held note up a fifth (A4 to E5) |
| pitch-2, subtle | starter 7–8 | hook | one note down a semitone (C5 to B4) |
| pitch-3, subtle | first-song 1–2 | keys | one chord's top note up a semitone (E4 to F4) |
| balance-1, obvious | starter 5–6 | hook | fader −8 dB |
| balance-2, subtle | starter 7–8 | chords | fader +3 dB |
| balance-3, subtle | first-song 1–2 | hats | fader −2.5 dB |
| distortion-1, obvious | starter 5–6 | hook | `drive`, 24 dB, leveled |
| distortion-2, subtle | starter 7–8 | chords | `drive`, 9 dB, leveled |
| distortion-3, subtle | starter 3–4 | bass | `drive`, 10 dB, leveled |
| masking-1, obvious | starter 5–6 | hats | the chords' filter opened to 20 kHz, leveled |
| masking-2, subtle | starter 3–4 | hats | the chords' filter opened to 3 kHz, leveled |
| masking-3, subtle | first-song 1–2 | hats | the keys' brightness 9 kHz, leveled |
| arrangement-1, obvious | starter 5–6 | hook | its phrase in bar 6 left out |
| arrangement-2, subtle | starter 7–8 | clap | its fill at the end of bar 8 left out |
| arrangement-3, subtle | first-song 1–2 | hats | a fill of three hits added at the end of bar 2 |
| control-1 to 6 | each passage, two of them twice | — | none: one render, given as A and B |

Corrected on 2026-12-18: the two subtle timing rows said "1/64 of a beat". The edits in
[trials.mjs](trials.mjs) are, and always were, 0.0625 of a beat.

**What the builder checks before a trial counts.**
- Every changed pair differs in its bytes, and each song's files read the same after every listen.
- **Leveling.** A change marked "leveled" has its part's fader moved after a first render, so
  the part measures as loud as before (within 0.5 LU). What changes is the sound, not its level.
- **Balance:** the part moves by the fader's dB, within 0.6.
- **Pitch:** the part measures differently.
- **Arrangement:** the part gets quieter where notes are left out, louder where notes are added.
- **Distortion:** the part's crest falls by 1 dB or more, or its 4 kHz band rises by 1 dB or more
  against its loudness.
- **Masking:** the hats themselves don't change. Their margin over the opened part, in the
  hats' three loudest octave bands, falls by 3 dB or more. music2's masking share is recorded
  too. It counts only pairs within 6 dB of each other, so it misses a part that is buried.
- **Loudness clues.** A non-balance trial moved the whole mix by at most 0.3 LU in the dry run.
  No gain matching is applied to the WAVs: they are music2's output as it is.

**Blinding.**
- A seed decides the order of the 24 trials and, for each, whether A is the original or the
  edit. It is 16 random bytes unless given, and the order comes from a Fisher–Yates shuffle and a
  coin for each trial, all drawn from SHA-256(seed:n).
- The pack holds only `01/A.wav`, `01/B.wav` … `24/B.wav`, `QUESTION.txt` and
  `answers-template.json`.
- The key (seed, mapping, checks, file hashes) is written outside the pack. The builder prints
  only counts and hashes.
- The builder refuses to write the pack, the key or its work inside the checkout.

**The question**, the same for every pair:

> What changed from A to B? Choose timing, distortion, masking, pitch, balance, arrangement, no
> change or unsure. Name the sound affected, the direction of the change, what you heard and your
> confidence from 0 to 100.

**Scoring** ([score.mjs](score.mjs)).
- The chosen class, the part and the direction are scored separately. The direction is A to B,
  as the key has it for that order.
- A failed delivery counts as "not delivered", and "unsure" counts as abstained: neither is
  right or wrong.
- Only the first answer for a trial counts.
- Parts and directions are matched by words (`PART_WORDS`, `DIRECTIONS` in trials.mjs). A
  direction with words for both ways, or for neither, is "unread", for a person to check.
- The report gives:
  - each category's class, part and direction counts;
  - the controls' false positives;
  - the misses, with what was said.

## Run it

Use the m2 built from this branch, with a scratch HOME as AGENTS.md says. The builder sets one
up in its work folder.

1. **Build**, as someone who will not listen: a separate session, or the owner.
   ```sh
   node docs/designs/agents/listen-bench/build.mjs --m2 target/debug/m2 \
     --out ../bench/pack --key ../bench-key/key.json --measures ../bench-key/measures
   ```
   It takes about a minute. Commit the printed pack and key SHA-256 in the record before anyone
   listens. Keep `bench-key/` away from the listener.
2. **Listen.**
   - Start a fresh Astra session with audio input. Give it only the pack folder and
     `QUESTION.txt`.
   - Deliver each WAV's bytes as a typed audio result: see the transport in
     [LISTEN-WAV-HANDOFF.md](../../../../LISTEN-WAV-HANDOFF.md#how-astra-actually-received-sound).
     A path, printed base64, a PNG or a meter report is not hearing. Check the byte count of each
     file against what was delivered.
   - Write answers into a copy of `answers-template.json`, with `"delivered": false` where the
     audio didn't arrive. Keep the first judgment of each pair.
3. **Freeze.** Run `shasum -a 256 answers.json`, and commit the hash and the answers before the
   key is opened.
4. **Score.**
   ```sh
   node docs/designs/agents/listen-bench/score.mjs --key ../bench-key/key.json \
     --answers answers.json --key-sha256 <the committed hash>
   ```
   Then commit the key (seed and ground truth) and the report in the record.
5. **Optional baseline.**
   - Start a fresh session with no audio and give it `measures/` only. It holds each trial's
     measures for A and B: mix, tracks and masking, no file names.
   - Ask the same question and score the answers the same way. Without this baseline, a result
     says only what was identified from audio.

## What it can say

- **Small numbers:** 3 trials a category, one listener, one session. It can show what clearly
  works and what clearly fails. It can't give rates.
- **Not about preference:** a right answer says the change was heard. It doesn't say a musician
  would prefer the edit.
- **Masking can be confused:** the masking changes also change the opened part's sound. A
  listener who names that part's brightness has heard something real, but the wrong class.
