# Handoff for the remaining output fixes and the three-way listening benchmark

**In short**

**Status, 2026-12-18: both fixes are done (the alias fix still needs a Mac run), and listen-bench-2 is built, tested and dry-run; nobody has judged** ([Status](#status-2026-12-18)).

On `codex/listen-wav`, fix two more ways preview outputs can go wrong, then set up a reproducible comparison of **audio alone**, **measurements alone** and **both together**. These tasks were open when this note was written. The first listening pilot is complete. This note supersedes the pending-listening status in the [previous handoff](LISTEN-P0-P1-HANDOFF.md) and the original dry-run record.

Keep music2 a local tool. The external agent chooses when to render and what to inspect. No MCP, embedded model, uploads, automatic playback or model calls from CI. The owner assigned this directly. Stay on this feature branch. No issue, PR, merge to main, rebase or force push.

## Status (2026-12-18)

**In short:** both fixes are done, and the three-way benchmark is built, tested and dry-run. Nobody
has judged. Done by Claude Code (Opus 5.5) on the Linux build server, on `codex/listen-wav` only.

| Commit | What |
|---|---|
| `9a83ff11` | Contract first: AGENT-47 tightened, and the WAV design's section 4, "What a second review found" |
| `3acd647d` | Fix 1: a picture edited in place is kept |
| `b41d4dcb` | Fix 2: names the volume treats as one |
| `8374180b` | listen-bench-2's tools, tests and protocol; listen-bench-1's timing rows corrected and its record pointed to the pilot |
| `8a14e289` | listen-bench-2's dry run |

### 1. A picture edited in place: done

- The PNG checked is known by its id and the SHA-256 of its bytes, read through one open
  (`Seen`, with `m2_song::Sha::reading`: no new dependency). Just before it is replaced, the path
  must still be that file, with one name and those bytes.
- Then `Rename::Swap`. The PNG it replaced, now at the hidden name, is read again: if it changed,
  the two are swapped back and the listen fails, saying so; else it is removed. Where a volume
  can't swap, the check just before a plain rename is the last.
- A new picture goes with `Rename::Excl`, or, where the volume can't, is copied into a file made
  with `create_new` (`copy_new`). The plain-rename fallback that could replace a file that came
  meanwhile is gone. `Drop` removes the hidden file only while it is still the drawing.
- **The guarantee,** as AGENT-47 now states it: a program that holds the old PNG open and writes
  to it after the last read, in the instant before it is removed, loses that write. Only a lock
  both programs take could stop that.
- **Seen failing first,** on Linux, each listen succeeding and replacing the writer's bytes:
  `a_picture_edited_in_place_is_kept` (unit: other bytes, and another PNG of the same length);
  `a_picture_edited_in_place_while_a_song_listens_is_kept` (a listen, and a comparison that
  must leave neither preview, each paused deterministically by holding the listen's turn); and
  `a_picture_edited_in_place_while_a_file_is_measured_is_kept` (a file's listen takes no turn,
  so it is stopped with `SIGSTOP` once its hidden file is there, and the test checks it stopped
  before its picture went in place). New steps, with nothing to fail before:
  `a_swap_puts_back_a_picture_edited_after_the_check` and `a_new_picture_is_never_copied_over_a_file`.
  Every volume here can rename exclusively, so the copy runs only in its unit test.
- The four earlier data-loss tests, the WAV tests and the redraw of an unchanged PNG pass as they were.

### 2. Names that alias: done on Linux; **a Mac run is still needed**

- `Picture::new` makes its hidden file first. For each name kept for a WAV in the same folder
  (the comparison's base name included), it looks up that name's hidden twin: if that finds its
  own hidden file, the volume treats the two names as one, and the picture is refused before
  anything renders. Folders are compared by id (`Place`), the song is found among the output
  folder's parents by id, and hidden names are built byte for byte.
- Tests: `a_picture_knows_the_names_its_volume_treats_as_one` (unit; a hard link stands in for a
  volume that folds names) and `a_comparison_keeps_its_wav_names_as_the_volume_compares_them`
  (a fresh base, an existing PNG at the base, both suffixes in other capitals, the other Unicode
  form of é, exact names and a name of its own; it asks its volume with probe files and expects a
  refusal or a picture to match).
- **Volumes tested:** ext4 and tmpfs on Linux (`TMPDIR=/dev/shm`), both case- and form-sensitive.
  There the old build was right, so the integration test passed before the fix as after; no red
  was possible. No case-insensitive volume could be made here without root.
- **To verify on a Mac,** on its usual APFS volume:
  `cargo test --locked -p m2 --bin m2 listen::tests` and
  `cargo test --locked -p m2 --test listen -- a_comparison_keeps a_picture_edited`.
  Expect the capitals and é cases refused, the folder unchanged. Windows' trailing dots and 8.3
  names aren't handled; Windows isn't a platform yet.

### 3 and 4. listen-bench-2: built, tested, dry-run; not judged

- [docs/designs/agents/listen-bench-2/](docs/designs/agents/listen-bench-2/README.md): the
  protocol, `build.mjs` (wraps listen-bench-1's builder: one render of each pair),
  `project.mjs` (three packs, allowlisted readings, an order per arm), `protocol.mjs` (the
  question and fixed choices), `freeze.mjs`, `score.mjs` and `test.mjs`.
- listen-bench-1's scripts are unchanged, so its record stays reproducible. Its protocol's two
  subtle timing rows now say 1/16 of a beat, a 64th note. Its record keeps the dry run's text and
  adds the first pilot, as section 3 above reports it: its key and answers aren't in the repo.
- `test.mjs` (13 tests, made-up data) runs in CI's lint (`ci/pr.sh`). No judgment is in CI.
- **The dry run** ([record](docs/designs/agents/listen-bench-2/record.md)): built at `8374180b`,
  rebuilt with the same seed byte for byte, nothing of the key in any pack, the same evidence
  across arms, freeze and score end to end on made-up answers. Its pack and key hashes are
  committed there.
- **Ready for fresh listeners:** the three packs. The key, seed and work folder stay with the
  builder, outside the repository; the owner can fetch the packs from the build server. Follow
  the README's "Run it", steps 2 to 5.
- **Unverified:** that each WAV reaches the judging model as audio, whole. Mark any that don't.

### Checks

- On Linux (Ubuntu 24.04, x86_64): the targeted checks of
  [LISTEN-WAV-HANDOFF](LISTEN-WAV-HANDOFF.md#test-environment-and-commands) all pass (`m2`'s
  unit tests 28, agents 9, docs 11, flags 13 and listen 29; `m2-editor`'s listen 16; the skill's
  4; fmt, clippy and the guide), with the bench's 13.
- `ci/check.sh --pr` at `8a14e289`, no retries, the bench's tests in its lint (`listen bench PASS`):

```
music2 check --pr: PASS
commit   8a14e289acf0 on codex/listen-wav (clean)
machine  Ubuntu 24.04.5 LTS, x86_64, 32 threads
tools    rustc 1.99.0, node v24.22.2, 20 min
plugins  the builds ci/plugins.sha256 records

changes          PASS  LISTEN-COMPARISON-HANDOFF.md changed since 9d7074a10b56, and it isn't documentation (ci/docs-only.sh's DOCS_FREE): the whole PR tier runs
pr quick         PASS  2 min 6 s
pr clippy        PASS  0 min 9 s
pr rust          PASS  8 min 29 s
pr suites        PASS  7 min 46 s
pr renders       PASS  0 min 40 s
repo unchanged   PASS
```

A first run of it, with the scratch HOME the targeted checks use, failed `pr rust` and `pr suites`
at once: the check looks for the test plugins under HOME. `ci/check.sh` gives everything that runs
music2 a scratch HOME of its own, so it runs with the real one, as above.

## Start here

The reviewed revision was `cbf249c8`. This handoff follows it. In a clean directory on the remote machine use

```sh
git clone --single-branch --branch codex/listen-wav https://github.com/BreadBowlAI/music2-daw.git
cd music2-daw
git status --short --branch
git log -5 --oneline
```

For a clean existing feature checkout, verify the current branch first and use `git pull --ff-only origin codex/listen-wav`. Read [AGENTS.md](AGENTS.md), its reading list, [AGENT-46 and AGENT-47](docs/architecture.md#agents) and the [WAV design](docs/designs/agents/wav.md). Update the design before implementation. Commit any contract change ahead of code. Write each regression first and see it fail. Keep the existing checks intact.

Use the [scratch environment and build commands](LISTEN-WAV-HANDOFF.md#test-environment-and-commands) and [disposable first-song example with a valid edit](LISTEN-WAV-HANDOFF.md#reproduce-the-before-and-after-example). Preserve the real Cargo and rustup directories. Set a scratch HOME and `M2_AUDIO=none M2_MIDI=none M2_REGISTRY=none` for every music2 invocation. Use locked builds, never real songs or a visible desktop. Run Git outside the scratch HOME.

## 1. Protect an existing picture edited in place

**Reproduced twice on macOS.** A writer changed an existing PNG during the render. The CLI exited successfully and silently replaced that writer's contents. In [Picture::publish](apps/m2/src/listen.rs#L685-L714) the final check considers file type, link count and file identity. An in-place edit keeps the same identity. The existing test replaces the file with another inode, which misses this case.

- Extend the [CLI unit tests](apps/m2/src/listen.rs#L1096) deterministically. Create an ordinary PNG, reserve it through `Picture::new`, overwrite the contents *in the same file* before publication and assert the ID stayed the same. Exercise both non-PNG bytes and a different PNG with the same byte length and signature. No sleeps. Require an error, preserved concurrent contents and no leftover hidden file. A normal redraw of an unchanged PNG must still work.
- For the integration reproduction, render a disposable song with `--bars 1 --png drawing.png`. Once the hidden sibling exists, truncate and rewrite the destination without renaming it. Cover preview cleanup on failure, including both comparison WAVs. Check the measured-file path too. Both call the shared publisher.
- Compare the version actually validated with the one about to be replaced. Consider a content digest from the opened file alongside identity and version metadata. A signature, size or timestamp alone is insufficient. Assess the remaining interval between the check and rename. A check followed by unconditional replacement cannot guarantee protection from arbitrary concurrent writers. Document the guarantee precisely. Avoid discarding a conflicting version. For a previously absent destination, review the ordinary rename fallback on unsupported exclusive rename. Prefer failing safely over overwriting a file that arrived meanwhile.
- Review [filesystem helpers](core/os/src/fs.rs) for `Stamp`, `FileId`, `entry` and rename semantics. Keep OS-specific Rust in `core/os`. Preserve exclusive WAV creation, safe cleanup, ordinary PNG redraw and the previous four data-loss regressions.

## 2. Detect names that alias on the destination volume

**Reproduced twice on a case-insensitive Mac.** From a fresh scratch directory with the example song and transaction, run

```sh
"$bin" listen demo --bars 1 --with quieter.json --wav mix.wav --png MIX.wav --json
```

The old command succeeds, creates the two valid suffixed WAVs and leaves PNG bytes at the path `mix.wav`. In comparison mode the base name is reserved logically but never opened. [The name comparison](apps/m2/src/listen.rs#L650-L665) uses the literal final component. The generated WAVs have IDs, but a fresh base name has none.

- Use the actual destination directory's name-equivalence behavior. Cover the absent base name as well as existing aliases. File identity alone misses the fresh case. Lowercasing every path would reject distinct names on a case-sensitive filesystem. Keep canonical parent checks and consider filesystem normalization and alternate spellings of the same directory.
- Test a fresh base, an existing PNG at the base, aliases of both generated suffixes, exact collisions and a distinct valid name. On a case-insensitive volume expect an early refusal, no newly created files and no changed originals. On a case-sensitive volume verify that genuinely distinct names still work. Detect the behavior with a harmless scratch probe rather than guessing from the OS.
- A Linux-only run may miss the Mac case. Exercise portable decision logic on all hosts and record which real volumes were tested. Leave any untested platform explicitly marked for verification.

## 3. What the first audio pilot established

The Linux review prepared the scripts. A later Codex session generated a fresh pack on macOS at `cbf249c8`, delivered all 48 original 24-bit stereo, 48 kHz WAVs as typed audio, froze 24 answers and then opened the key. The session had seen the public fixture descriptions. A/B assignments and trial labels stayed hidden. The precise model build was unverified. This was a label-blind pilot with one listener.

| First pilot | Result |
|---|---|
| Detected any change | 10 of 18 edited pairs |
| Correct change category | 7 of 18 edited pairs |
| Correct category, part and direction together | 3 of 18 edited pairs |
| Correct identical controls | 4 of 6, with 2 false positives |
| Correct class including controls | 11 of 24 |
| Per category | Timing and distortion 2/3 each. Balance, arrangement and masking 1/3 each. Pitch 0/3. |

Both correctly classified timing edits had the direction reversed. A bright backing layer was mistaken for distortion in a masking trial. There was no measurements baseline. Do not use these scores as the audio arm of the new test. The old private key and WAVs are unnecessary. Keep the original dry-run record historically accurate and distinguish the later pilot from this new comparison.

## 4. Set up a matched three-way comparison

Start with the existing [protocol](docs/designs/agents/listen-bench/README.md), [builder](docs/designs/agents/listen-bench/build.mjs), [fixtures](docs/designs/agents/listen-bench/trials.mjs) and [scorer](docs/designs/agents/listen-bench/score.mjs). Version the new protocol so old records remain reproducible. The owner's request here is setup. Deliver a tested builder, three independent packs, listener instructions, scoring and a dry run. Actual judgments can follow in fresh sessions. Never fabricate listening results.

### Build once and project the same evidence into three packs

Use one new private seed, the same 24 pairs (18 edits, six identical controls), the same A/B direction per underlying trial and the same renders for all arms. The current builder already has `--measures`. Extend or wrap it instead of rendering separately. Run outside the checkout with fresh paths. Keep the key, mapping, working files and logs private.

| Arm | What the listener receives |
|---|---|
| Audio alone | Neutral IDs and the original A/B WAVs. No measurements, images or edit information. |
| Measurements alone | Neutral IDs and A/B JSON from those renders. Use an explicit allowlist of mix, before-master, track and masking readings and duration. No audio, paths, code, edit IDs, change summary or images. |
| Both combined | The exact WAVs and the exact measurement payloads above, paired correctly in the same A/B order. No extra clues. |

Give each pack only its own data plus the same question, class choices and answer template. Keep trial and clip names opaque. Shuffle presentation order independently per arm with a private crosswalk, preserving A/B orientation. Compare the payloads by hash after mapping back. Strip identifying metadata recursively. Inspect track labels for leaks while keeping musical part names available. No access to other arms, the repo, fixture descriptions or the answer key during judging.

### Keep judgments independent

- Use three fresh contexts of the same verified model and host when possible, one per arm. Record model, build if exposed, host, prompt, replay policy and allowed tools. Use the same question and response budget. Do not let a listener see earlier answers. In audio arms, listen directly without computing new measurements from WAVs. The JSON arm may reason from only its supplied readings.
- GPT-6.3 Astra is the intended listener. [This Codex transport](LISTEN-WAV-HANDOFF.md#how-astra-actually-received-sound) delivered raw WAVs using a typed audio result. Verify complete bytes and actual audio delivery. Mark unavailable audio as undelivered. A path, printed base64, transcript or PNG cannot stand in for sound. A text-only agent can build and validate all three packs.
- Ask every time, “What changed from A to B? Choose timing, distortion, masking, pitch, balance, arrangement, no change or unsure. Name the affected part, direction, what you observed and confidence from 0 to 100.” Prefer structured part and direction fields with fixed choices, plus a brief explanation. Separate delivery failures and abstentions.
- Freeze the protocol and pack/key hashes before judging. Freeze and hash the first answers for all three arms before revealing any key or running any scoring. Use new IDs and independent sessions for any repeat. Keep real judgments separate from synthetic scorer tests.

### Score the comparison and test the tooling

- Predeclare correct change category out of 18 as the primary metric. Report control false positives out of six separately, detection, correct part and direction, all three together, per-category counts, abstentions and missing deliveries. Show both total and judged denominators. For controls, part and direction are inapplicable.
- Align by hidden trial ID. Report paired wins, losses and ties for combined versus each single arm and audio versus measurements. Distinguish both-right from both-wrong ties. Show exactly where adding evidence helped or hurt. Separate unavailable pairs from comparable ones. Avoid claims about musical preference or population-level performance from this pilot.
- Test reproducibility, hidden-key separation, shuffled ID alignment, order reversals, identical controls and cross-arm payload equality. Use synthetic perfect, wrong, mixed and incomplete answers to test the scorer. Catch duplicate or unknown IDs, changed hashes, blank answers and ambiguous directions. Check the scorer's substring matching before relying on free text. Correct the old timing documentation in the new protocol. The subtle moves are 0.0625 beat (1/16 of a beat, a 64th note here), roughly 32 and 30 ms.
- Document exact build, judge, freeze and score commands, how a remote listener gets only one pack, and how to reproduce the dry run. Commit small scripts, tests, instructions and the dry-run summary. Keep generated audio, private keys, unblinded mappings and scratch paths out of Git. Use deterministic tooling tests in CI if appropriate. Never gate CI on subjective responses.

## Finish on the feature branch

Run the [targeted checks](LISTEN-WAV-HANDOFF.md#test-environment-and-commands), new benchmark tests, guide checks and `ci/check.sh --pr`. Record the actual summary, any skips or retries, OS and volume coverage, and the tests seen failing first. Commit the two fixes and the benchmark setup separately. Report what is ready for fresh listeners and what remains unverified. Confirm the branch before pushing.

```sh
git status --short --branch
git diff --check
git diff --cached --check
test "$(git branch --show-current)" = codex/listen-wav && git push origin HEAD:refs/heads/codex/listen-wav
git rev-parse HEAD
git ls-remote origin refs/heads/codex/listen-wav
```
