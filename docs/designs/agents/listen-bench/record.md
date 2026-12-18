# listen-bench-1: the record

**In short**

- The tools ran once, as a dry run, on 2026-12-18, and every check passed.
- **P1 is pending: nobody has listened.** This session was Claude Code (Opus 5.5), which has no
  audio input here: its Read tool refused a WAV as a binary file. It has no Astra session either.
- So there are no answers to freeze yet, and no ground truth to publish. The rest of this page is
  what a listening session needs, and where its results go.

## The dry run

| What | Value |
|---|---|
| Built at | `f637e80b2c5648bc36ade3396dee9962f7e8ff68` (clean: true), the P0 commit of `codex/listen-wav` |
| m2 | m2 0.6.0, a debug build of that commit |
| Host | linux 6.8.0-147-generic x64 (Ubuntu 24.04, 32 threads) |
| Format | 24-bit stereo PCM WAV, 48 kHz (m2 listen --wav) |
| Trials | 24: 18 changes, 6 controls |
| Pack SHA-256 | `abfc508a5608534a7a1d564e3a5710a2ee4f26e7116fbadea0639b1e58590e2e` (the hash of its file list: each file's SHA-256 and path) |
| Key SHA-256 | `ad0c3bed4e086be0845a83dfba1ff28b89a7b61072afbed5400b8b16a02d585c` |
| Seed, order, file hashes | in the key, kept by the builder outside the repository until answers are frozen |
| Excluded trials | none |
| Reproduced | rebuilt from this folder's scripts with the same seed: the same pack SHA-256 and trials |

A listener may use this pack, copied as it is, or a pack built afresh with a new seed (README,
"Run it"). A fresh pack's hashes replace the two above before anyone listens.

What the builder measured for each change, as the key has it (the original to the edit; the
controls are identical renders):

| Fixture | Measured |
|---|---|
| arrangement-1 | part -0.1 LU; mix -0.3 LU |
| arrangement-2 | part -1 LU; mix -0.1 LU |
| arrangement-3 | part +0.4 LU; mix 0 LU |
| balance-1 | part -8 LU; mix -0.7 LU |
| balance-2 | part +3 LU; mix +0.3 LU |
| balance-3 | part -2.5 LU; mix 0 LU |
| distortion-1 | part 0 LU; mix +0.2 LU; hook leveled by -16.8 dB (then 0 LU); crest -3.5 dB, 4 kHz band +0.2 dB |
| distortion-2 | part 0 LU; mix 0 LU; chords leveled by -6.3 dB (then 0 LU); crest -0.5 dB, 4 kHz band +1.8 dB |
| distortion-3 | part 0 LU; mix +0.1 LU; bass leveled by -3.5 dB (then 0 LU); crest -4 dB, 4 kHz band +8.5 dB |
| masking-1 | part 0 LU; mix 0 LU; chords leveled by -1 dB (then 0 LU); hats over the masker 19.4 → -6.1 dB (bands 8000, 4000, 16000 Hz); share 0.02 → 0.28 |
| masking-2 | part 0 LU; mix 0 LU; chords leveled by -0.5 dB (then 0 LU); hats over the masker 19.7 → 9.9 dB (bands 8000, 4000, 16000 Hz); share 0.02 → 0.15 |
| masking-3 | part 0 LU; mix 0 LU; keys leveled by -0.1 dB (then 0 LU); hats over the masker 1.4 → -4.9 dB (bands 8000, 16000, 4000 Hz); share 0.01 → 0.03 |
| pitch-1 | part +0.2 LU; mix 0 LU |
| pitch-2 | part 0 LU; mix 0 LU |
| pitch-3 | part 0 LU; mix 0 LU |
| timing-1 | part 0 LU; mix +0.1 LU |
| timing-2 | part +0.2 LU; mix +0.1 LU |
| timing-3 | part 0 LU; mix -0.1 LU |

Three earlier dry runs stopped, and each led to a fix:
- The first declared the lanes' files as code ranges, and music2 refused its Tx.
- Two stopped at the masking check. The hook was the masked part: the chords' filter opened, or
  the chords boosted in the hook's band, then leveled. music2's masking share went *down*.
- Scans of other masking edits moved the hook's margin over the chords by only 1.5 to 3.4 dB:
  narrowing the chords to the hook's band, or moving them up an octave. So masking became the
  quiet hats under an opened part, checked by the hats' margin in their own bands.

## Results

None yet. When a session has listened, record here:
- the listener (model and host) and how the audio was delivered;
- the answers file's SHA-256 before unblinding, and the answers;
- the key, seed and file hashes;
- `score.mjs`'s report;
- what was heard reliably, what needed measurements, and what is inconclusive.

## Guidance for agents until then

- Treat a claim to have heard a preview as unverified. Name the evidence used: audio delivered as
  audio, the picture, or the measurements.
- Level, saturation and masking changes show plainly in the measures. Balance moves by the
  fader's dB. Distortion shows as crest or a top band. Masking shows as a quiet part's margin.
- Timing and pitch changes barely move them: in the dry run those parts moved 0 to 0.2 LU.
  For those, read the Tx itself; the measures can't show the onset or the note.
- A masking change is easiest to confirm as a measure: a quiet part's margin over another, in its
  own loudest bands. music2's masking share misses a part that is buried rather than matched.
