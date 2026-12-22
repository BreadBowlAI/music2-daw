# listen-bench-2: audio, readings, or both?

**In short**

- A blind comparison of three kinds of evidence for the same 24 pairs: **audio alone**, music2's
  **readings alone** (`m2 listen`'s measures), and **both together**. It asks how much each helps an
  agent tell what changed in a short passage of music.
- One build renders each pair once. The three packs get the same WAVs and the same readings,
  each pack in its own order, with A and B the same way round in all three.
- Three fresh listener sessions, one for each arm. Every arm's answers are frozen (hashed) before
  anyone opens the key or scores anything.
- **Status, 2026-12-18:** the tools are built and tested, and a dry run passed. **Nobody has
  judged yet.** See [the record](record.md).
- Not part of music2, and not a CI gate: CI runs only the tools' tests, on made-up data.

## Why a second protocol

[listen-bench-1](../listen-bench/README.md) ran once with audio alone ([its record](../listen-bench/record.md)).
That listener got the class right for 7 of the 18 changes. Nothing measured what the readings alone
would have told it. It had also seen the fixtures' descriptions. So its scores aren't this
comparison's audio arm.

listen-bench-1 stays as it was, so its record can be reproduced. listen-bench-2 uses its fixtures
([trials.mjs](../listen-bench/trials.mjs)) and its builder ([build.mjs](../listen-bench/build.mjs))
unchanged, and adds:
- **Three arms** from one build.
- **Fixed choices** for the part and the direction. listen-bench-1 scored free text by the words
  in it, and words hide inside other words: "what" and "that" hold "hat", so they counted as the
  hats; "chord" names both the chords and the keys; "up" counts for both louder and higher.
  listen-bench-2 scores only choices from the lists. Anything else is "unread", counted apart.
- **A freeze** of all three arms' answers, then a scorer that refuses any changed file.
- **Pair-by-pair comparisons** of the arms, by the hidden pair behind each arm's ids.
- **A correction.** listen-bench-1's table calls the subtle timing moves "1/64 of a beat". They
  are 0.0625 of a beat: 1/16 of a beat, a 64th note here. That is about 32 ms at the starter's
  116 BPM (timing-2) and 30 ms at first-song's 124 BPM (timing-3). The obvious one (timing-1) is
  a quarter of a beat, a 16th note, 129 ms.

## The protocol, fixed before any judging

**The pairs.** listen-bench-1's 24: 18 changes (3 each of timing, distortion, masking, pitch,
balance and arrangement) and 6 controls, one render given as both A and B. Each is 2 bars, 3.9 or
4.1 seconds, 24-bit stereo WAV at 48 kHz. The changes, and what its builder checks before a pair
counts, are in [its protocol](../listen-bench/README.md#the-protocol-fixed-before-any-listening),
with the timing corrected above.

**The arms.**

| Arm | What the listener gets for each pair | Files |
|---|---|---|
| audio | the two WAVs | `NN/A.wav`, `NN/B.wav` |
| measures | the two renders' readings | `NN/readings.json` |
| combined | both: the same WAVs, and the same readings | `NN/A.wav`, `NN/B.wav`, `NN/readings.json` |

Each pack also holds `QUESTION.txt` and `answers-template.json`, and nothing else.

**The readings,** by an allowlist ([project.mjs](project.mjs)). For A and B: the duration, the
mix, the mix before the master, each track by its name in the song (its own sound and as heard),
and the masking. Each reading keeps only loudness, peaks, RMS, crest, clipped and broken samples,
silence, the ten octave bands and the stereo reading. Everything else is left out: where the bars
are in the song (`seconds`, which would tell the passage), paths, a track's label and channel, and
any field `m2 listen` adds later. The build stops if a track has a name that isn't one of the
parts (kick, clap, hats, bass, chords, keys, hook), or a reading isn't a number, true or false,
or null (nothing to measure, such as a silent part's loudness).

**Blinding.**
- One seed, 16 random bytes unless given. listen-bench-1's builder uses it for its order and for
  which of each pair is A (SHA-256 of `seed:n`). Each arm's order comes from SHA-256 of
  `seed:arm:n`, a Fisher–Yates shuffle of its own.
- In every pack the pairs are `01` to `24`. Which pair each id is, in each arm, is only in the key
  (its `crosswalk`).
- The key and the work folder (listen-bench-1's own pack, key and measures) stay with the builder.
  The builder prints only counts and hashes, and refuses to write any of it into the checkout.

**The question,** word for word in every arm:

> What changed from A to B? Choose timing, distortion, masking, pitch, balance, arrangement, no
> change or unsure. Name the affected part, direction, what you observed and confidence from 0 to
> 100.

**The answer,** one entry for each pair, in a copy of `answers-template.json`:
- `delivered`: true once the pair reached the listener whole (as sound, for a WAV); false
  otherwise, with the rest left empty.
- `class`, `part` and `direction` from fixed lists ([protocol.mjs](protocol.mjs)). The parts are
  the seven tracks, then whole mix, other, unsure and none. The directions run from A to B:
  later, earlier, higher, lower, louder, quieter, more or less distorted, more or less masked,
  added, removed, then other, unsure and none.
- `observed`, 40 words or fewer, and `confidence`, 0 to 100.
- `listener`: the model, its build if shown, the host, the date, the prompt, how often each pair
  was replayed, and the tools used.

**The listeners.**
- Three fresh sessions, one for each arm: the same model on the same host where possible. The
  intended listener is GPT-6.3 Astra in an audio-capable Codex session.
- Each session gets only its pack: no other arm, no repository, no fixture descriptions, no key,
  and no earlier answers. The same question, choices and length of answer for all three.
- The audio and combined arms listen directly. They don't measure the WAVs, turn them into numbers
  or pictures, or read their bytes. The measures arm reasons from its readings only.
- A WAV counts as delivered only when it reached the model as audio. A path, printed base64, a
  transcript or a picture is not hearing. Mark a pair that didn't arrive as not delivered.

**Freezing.** Before any key is opened or anything scored, [freeze.mjs](freeze.mjs) hashes all
three arms' first answers and checks what it can without the key. Commit its hashes and the
answers. A repeat is a new build with a new seed, judged in new sessions, never a second try at
the same pack.

**Scoring** ([score.mjs](score.mjs)), declared now:
- **The primary measure** is the right class out of the 18 changes, for each arm.
- Then, for each arm: the controls said to be changed (false positives) out of 6; changes
  detected (any class but no change); the right part, the right direction, and all three right;
  and each category's counts.
- Every count is given over all the pairs, and the class also over the pairs judged.
  Abstentions (unsure), pairs not delivered, blank or missing answers, and choices not in the
  lists are each counted apart, never as right or wrong.
- The part of a masking change is the part masked (the hats). Naming the part that masks it is
  counted apart. For the controls, part and direction don't apply.
- **Pair by pair:** combined against audio, combined against measures, and audio against
  measures, by hidden pair: right in one arm only, right in both, wrong in both. An abstention
  counts as not right. A pair either arm didn't answer (not delivered, blank, missing, unread) is
  listed apart, as unavailable. The report names every pair where adding evidence helped or hurt.
- A key, freeze or answers file whose hash isn't the committed one is refused, and so are answers
  for another pack or arm, or for a pair no pack has. Of two answers for one pair, the first
  counts.

## Run it

Use an m2 built from this branch. The builder gives music2 a scratch HOME, as AGENTS.md says.

1. **Build,** as someone who won't judge: the owner, or a separate session.
   ```sh
   node docs/designs/agents/listen-bench-2/build.mjs --m2 target/debug/m2 \
     --out ../bench-2/packs --key ../bench-2-key/key.json --work ../bench-2-key/work
   ```
   It takes about a minute, and prints each pack's SHA-256 and the key's. Commit them in the
   record before anyone judges. Keep `bench-2-key/` away from every listener.
2. **Send one pack to each listener.** Copy only that arm's folder, for example
   `tar -C ../bench-2/packs -cf audio.tar audio`, into a new, empty folder on the listener's
   machine. To check a copy against the record, whoever sends it runs, in the pack's folder:
   ```sh
   find . -type f ! -name answers-template.json | sed 's|^\./||' | LC_ALL=C sort |
     while read -r f; do shasum -a 256 "$f"; done | shasum -a 256
   ```
3. **Judge.** Start a fresh session in that folder, with that pack's exact prompt from
   [sessions.md](sessions.md) and no other context. Every arm's prompt starts the same way:
   > Read QUESTION.txt in this folder and do what it says. Write your answers to answers.json, a
   > copy of answers-template.json.

   The audio and combined arms' prompt also holds the code that delivers each WAV's bytes as a
   typed audio result (the transport in
   [LISTEN-WAV-HANDOFF.md](../../../../LISTEN-WAV-HANDOFF.md#how-astra-actually-received-sound)),
   and checks each file's byte count against what was delivered.
4. **Freeze,** once all three arms are done:
   ```sh
   node docs/designs/agents/listen-bench-2/freeze.mjs --audio audio/answers.json \
     --measures measures/answers.json --combined combined/answers.json --out freeze.json
   ```
   Commit the printed hashes, the freeze and the three answers files.
5. **Score,** with the hashes committed in steps 1 and 4:
   ```sh
   node docs/designs/agents/listen-bench-2/score.mjs --key ../bench-2-key/key.json \
     --key-sha256 <key's> --freeze freeze.json --freeze-sha256 <freeze's>
   ```
   Then commit the report, and the key with its seed, in the record.

**Reproduce a build:** run step 1 again with `--seed <the key's seed>` into new folders. The
packs and the key's trials come out the same; the record's dry run did this.

**The tools' tests:** `node --test docs/designs/agents/listen-bench-2/test.mjs`, in CI's lint.
They use a made-up build and made-up answers: the sessions' prompts and the code in them,
reproducibility, a key kept out of every pack, the arms' ids leading back to the same pairs, A
and B the same way round, identical controls, the same bytes across arms, and the scorer on
perfect, wrong, mixed and incomplete answers, duplicate and unknown ids, changed hashes, blanks
and choices not in the lists.

## What it can say

- **Small numbers:** 18 changes and 6 controls, one listener for each arm. It can show what
  clearly works and what clearly fails. It can't give rates, and says nothing about other models.
- **The controls are easy with readings:** a control is one render twice, so its two readings
  are the same, number for number. That is what two renders of an unchanged song give in real
  use too, but it makes "no change" easy for the measures and combined arms.
- **Some changes barely move the readings:** in listen-bench-1's dry run, the parts in the timing
  and pitch changes moved 0 to 0.2 LU. The record counts the changes whose two readings are the
  same.
- **Masking can be confused:** a masking change also changes the part that masks. A listener who
  names that part's brightness heard something real, but chose the wrong class.
- **Not about preference:** a right answer says the change was identified, not that a musician
  would prefer the edit.
