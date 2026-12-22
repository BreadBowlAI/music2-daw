# listen-bench-2: the record

**In short**

- The tools were built and dry-run on 2026-12-18. Every check passed, and a second build with
  the same seed came out byte for byte the same.
- **Three packs are ready for three fresh listeners: audio, measures and combined.** Their
  hashes are below, committed before anyone judges.
- **The listeners' prompts were fixed on 2026-12-22,** in [sessions.md](sessions.md). The code in
  them was run on every WAV of the audio and combined packs, with a stand-in for Codex's tool: all
  96 came through whole. That a WAV reaches the model as sound is still to be seen.
- **Nobody has judged.** This session was Claude Code (Opus 5.5), the builder. It has no audio
  input here, and as the builder it knows the key, so it must not judge.

## The dry run

| What | Value |
|---|---|
| Built at | `8374180b706b4a3d2acaf4cd05a9b23723e2b221` (clean), the commit that added these tools |
| m2 | m2 0.6.0, a debug build of `codex/listen-wav` (its Rust as at `b41d4dcb`) |
| Host | linux 6.8.0-147-generic x64 (Ubuntu 24.04, 32 threads), Node v24.22.2 |
| Format | 24-bit stereo PCM WAV, 48 kHz (`m2 listen --wav`) |
| Pairs | 24: 18 changes, 6 controls |
| audio pack SHA-256 | `f327d4af21047059f4ed4d804ac5da11ed16722901262ba1d316a5a074cb2f9a` (50 files, 54 MB) |
| measures pack SHA-256 | `beffa085a06e48d15e0ceac7f99020844f94a09a9c24285b26d3756795d837f6` (26 files, 620 KB) |
| combined pack SHA-256 | `cd395c6caf10916bbc726e50b9b00cb636d249129cbdf7f94b30e3b28cc21755` (74 files, 55 MB) |
| Key SHA-256 | `7f7a1f8300e16b1bccf23d7e9bf5c3893e79741bec1de433985205d6b6160835` |
| listen-bench-1's build inside it | key `93f0537f8de59e7bc9d6f5c5d3c1c034e493667380a5d16063e5d56c93a6d62b`, pack `97910685b5a021a03499dd5f175273f59f9b4d486bebcd8e4fe1624c07ae18e7` (never given to a listener) |
| Seed, orders, crosswalks, file hashes | in the key, kept by the builder outside the repository until every arm's answers are frozen |
| Excluded pairs | none |

A pack's hash is of its file list: each file's SHA-256 and path, `answers-template.json` aside,
since the template holds the hash. Each template holds its own pack's hash.

**What was checked,** beyond the builders' own checks (listen-bench-1's, on every change, and
the projection's allowlist):
- **Reproduced:** built again from the same commit with the key's seed, into new folders. The
  key and every file of every pack were byte for byte the same.
- **The copy check** in the README's step 2 gave each pack's hash above.
- **Nothing leaks:** a script read all 150 files. Each pack holds only `NN/A.wav`, `NN/B.wav`,
  `NN/readings.json`, `QUESTION.txt` and `answers-template.json`, as its arm has them. No file
  holds the seed, a fixture's name, a passage's name, a path, or "original" or "edited". Every
  field of every `readings.json` is on the allowlist, and its only words are part names.
- **The same evidence in every arm:** each arm's files are the key's, pair by pair. For every
  pair, the audio and combined arms have the same two WAVs, and the measures and combined arms
  the same readings. The three arms' orders all differ.
- **Controls:** all 6 are one WAV twice, with the same readings for A and B. **Changes:** none of
  the 18 has the same readings for A and B, so the readings show some difference for each.
- **Freeze and score, end to end,** on this key, with made-up answers written without it (audio:
  all "no change"; measures: all "unsure"; combined: all timing, hook, later). The counts were
  what such answers must give: 6 of 6 controls for audio; nothing judged for measures; for
  combined, the 3 timing changes right and 6 false positives. Its report names pairs, so it stays
  with the key.

The dry run found one fault, fixed in the commit it was built from: a part that is silent in a
passage has no loudness (`null`), and the first allowlist refused it.

## Results

None yet. When the three arms have been judged, record here:
- each listener: model, build if shown, host, date, prompt, replays and tools, and how the audio
  was delivered;
- the freeze's hash and each answers file's, committed before the key was opened, and the
  answers;
- the key, with its seed;
- `score.mjs`'s report;
- what each kind of evidence identified, where adding evidence helped or hurt, and what is
  inconclusive.

**Still to verify** on the listener's side: that each WAV reaches the model as audio, whole, in
the session that judges. That can't be tested here.
