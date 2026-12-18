# Handoff for safe outputs and a blind Astra listening benchmark

**In short**

**Follow-up.** The audio pilot has since run. Continue with the [remaining output fixes and three-way benchmark](LISTEN-COMPARISON-HANDOFF.md). The status below describes the earlier review.

The owner wants the next agent to fix the output safety issues (P0), run a blind listening benchmark with GPT-6.3 Astra (P1), then commit and push the work to `codex/listen-wav` only. **Status, 2026-12-18: P0 is done; P1's tools are built and dry-run, and its listening is still open** ([Status](#status-2026-12-18)). The previous review found a reproducible risk of losing song data. Do P0 first. No change to `main`, issue, PR, merge or force push. Keep the workflow entirely agent-driven, with no MCP, model integration in music2, automatic playback or uploads.

## Start on the right branch

```sh
git clone --branch codex/listen-wav --single-branch https://github.com/BreadBowlAI/music2-daw.git
cd music2-daw
git status --short --branch
git log -5 --oneline
```

In an existing clean feature checkout, fetch that branch and fast-forward only. Keep other checkouts undisturbed. The owner assigned this work directly. Follow [AGENTS.md](AGENTS.md) and its reading list. Use the [design](docs/designs/agents/wav.md), the [contract](docs/architecture.md#agents) (AGENT-7, 25, 33, 46) and the [previous handoff](LISTEN-WAV-HANDOFF.md). Update the design first for the new output rules. If a contract rule changes, commit that change ahead of the code. Write the regression tests and see them fail before fixing anything.

The original design is `fb2954a6`, implementation `99624057`, first handoff `93d5b2fd` and second review `a3c14e64`. The second review reported a PR-tier PASS with one known web test passing on retry. That result predates P0. The reviewer could view PNGs in Claude Code but could not receive WAV audio there.

**Protect the musician's work.** Follow the [scratch setup and build instructions](LISTEN-WAV-HANDOFF.md#test-environment-and-commands). Keep the real `CARGO_HOME` and `RUSTUP_HOME`, use a disposable HOME and set `M2_AUDIO=none M2_MIDI=none M2_REGISTRY=none`. Never use real songs, the real music2 home or a visible desktop. Build with `--locked`. Use normal Git configuration outside the scratch subshell.

## P0 — prevent output files from destroying inputs

The Codex follow-up review reproduced all the data-loss cases below on disposable files. The command returned success and the affected file acquired PNG bytes. Treat the earlier handoff's comment about links as a blocker. The old PNG behavior predates the WAV feature. The new comparison mode adds a collision involving the unsuffixed WAV name.

Use the [first-song fixture and checked transaction](LISTEN-WAV-HANDOFF.md#reproduce-the-before-and-after-example) for setup. In the table, arguments follow `m2 listen`. Work in a fresh temporary directory per case. Use copies of the inputs. **These examples destroy data on the old build.**

| Case | Regression test setup and arguments |
|---|---|
| Link into a song | Make `alias.png` a symlink to `demo/song.ts`. Repeat with a hard link. Run `demo --bars 1 --wav mix.wav --png alias.png`. |
| Source audio is also the picture | Copy a valid preview to `input.wav`. Run `input.wav --png input.wav`. Cover FLAC and aliases too. |
| Proposed edit is also the picture | Run `demo --bars 1 --with quieter.json --wav trial.wav --png quieter.json`. |
| Same base for PNG and WAV during comparison | Put a real WAV at `existing.wav`. Run `demo --bars 1 --with quieter.json --wav existing.wav --png existing.wav`. Also test a fresh base name. The old build wrote PNG data there and created both suffixed WAVs. |

For each unsafe case assert a clear error and a nonzero exit, byte-for-byte preservation of originals, unchanged links and song tree, and no new preview, half-pair or temporary file. Include aliases through relative paths, existing and dangling links, and collisions with each generated suffix. Test errors after reservations too. Keep successful redraw of an existing ordinary PNG and all no-WAV behavior covered. Verify a clean before/after comparison still works.

### Where to look

- [CLI listener](apps/m2/src/listen.rs) has two paths, `listen_file` and `listen`. Follow `Claimed::new`, its drop guard, the original WAV argument and both `with_extension` calls. The current comparison reserves only the suffixed WAVs. Validate the requested base too when checking conflicting output names.
- [PNG writer](crates/editor/src/listen/png.rs) reopens the path with `File::create` after the CLI checked the parent and opened a file. That second open can truncate a different file. Checking just the parent or comparing argument strings misses aliases. A canonical path alone cannot detect hard links.
- Prefer one shared validation and publication policy for both CLI paths. Reject unsafe links, protected input identities, non-regular destinations and conflicting outputs before rendering. Preserve exclusive creation for WAVs. For PNGs, consider encoding to a guarded sibling temporary file and publishing it only after successful encoding and flush. Keep an existing valid picture intact on failure. Recheck the destination as needed. Avoid reopening a validated user path for truncation. A rename alone still replaces a directly named input. Review [the existing filesystem helpers](core/os/src/fs.rs) before adding any. OS-specific Rust belongs in `core/os`.
- [CLI tests](apps/m2/tests/listen.rs) include `wav_preview_protects_the_song_and_existing_files` and `m2_listen_png_writes_a_band_picture`. The latter writes the same PNG twice. Preserve that behavior without weakening any test. Cover the encoder and I/O failures where practical. Fix the stray punctuation in the existing-file message while touching that path.
- Document the behavior in [the listening guide](docs/guide/listening.md). Regenerate the guide if the command table changes. Rerun the targeted suites in the previous handoff, then `ci/check.sh --pr`. Save the actual summary, failures, retries and any missing coverage.

## P1 — test what Astra can identify from audio alone

**GPT-6.3 Astra received raw, unmodified 24-bit stereo WAVs in an audio-capable Codex session.** The agent has to deliver the actual bytes as a typed audio result. A path, transcript, printed base64, PNG or meter report is insufficient. See [the tested transport and chunking example](LISTEN-WAV-HANDOFF.md#how-astra-actually-received-sound). In a compatible JavaScript tool the final call is `audio("data:audio/wav;base64," + completeBase64)`. Adapt the working directory and use opaque trial IDs. Avoid printing descriptive filenames or the answer key. A large shell result may be truncated. Check byte counts and successful audio delivery before judging.

An earlier three-case test used extreme fader cuts. A separate known example lowered the keys by 30 dB. Both were useful transport checks. Neither counts toward this benchmark. Use new fixtures. If the remote agent lacks Astra or native audio delivery, finish P0 and prepare the blinded pack and scorer. Keep the key separate, provide the exact reproduction command to an audio-capable Astra session and report P1 as pending until real listening is complete. Do not substitute another model, spectrograms or an inferred result.

### Suggested pilot protocol

The owner requested the six categories below. The following trial counts and scoring are a proposed starting point. Record the chosen protocol before listening.

1. Prepare at least two distinct short musical passages from bundled or newly authored material. Use fixed bars, tempo, rate and duration within each pair. Render with the patched binary using `m2 listen ... --with ... --wav ... --json` where possible. Use only local scratch files. Confirm expected signal changes programmatically in the fixture builder without showing the listener the analysis. Verify source hashes stay unchanged.
2. Aim for **24 pairs** with three per category (one obvious and two subtler examples) plus six hidden identical controls. Vary the affected part and passage. Use short clips, preferably 2–5 seconds. Keep the gain setting consistent within pairs. Avoid accidental loudness clues on non-balance trials and preserve intentional level changes. Explain any gain matching.
3. Have a script privately randomize trial order and A/B order with a saved seed. Present neutral IDs and only the two audio clips. Hide the seed, mapping, edits, project files, CLI output, filenames, PNGs, meters and differences from the listener. Use a clean Astra session for judging if the builder has seen the mapping. Keep the key out of the listener's context until answers are frozen. A key hash can establish that the key stayed fixed.
4. Ask the same question for every pair. “What changed from A to B? Choose timing, distortion, masking, pitch, balance, arrangement, no change or unsure. Name the sound affected, the direction of the change, what you heard and your confidence from 0 to 100.” Do not identify either clip as the preferred mix. Record answers before feedback. Never select only the good trials.
5. Freeze and hash the raw answers before revealing the key. Score the chosen class separately from the part and direction. Account for reversed A/B order. Count abstentions and failed deliveries explicitly. Report correct/total by category, overall class accuracy, false positives on controls, and misses with examples. Distinguish missing audio from a wrong answer. Keep the first valid judgment per pair. These are small-sample pilot results.

| Category | Example controlled change |
|---|---|
| Timing | Shift a snare hit earlier or later while holding the beat fixed. |
| Distortion | Add or reduce saturation on a part at comparable perceived level. |
| Masking | Change spectral overlap between two parts so one becomes harder to pick out. Verify the overlap independently. |
| Pitch | Move a melody note up or down without changing its onset. |
| Balance | Raise or lower a fader without removing the part. |
| Arrangement | Add or omit a short fill or phrase without changing duration. |
| No change | Deliver identical audio twice under different neutral IDs. |

If practical, run a separate measurements-only baseline with a fresh context, the same pairs and scoring rules, and no descriptive metadata. Without that comparison, limit conclusions to audio identification. Even a strong score does not establish that musicians prefer the resulting edits.

### What to deliver

- Commit the P0 fix, regression tests and relevant docs. Separately commit reproducible fixture generation and scoring instructions, a compact trial record, frozen responses, ground truth after unblinding and an honest report of P1 status. Record the build revision, model and host, sample format, seed after unblinding, fixture hashes and any excluded trials. Keep generated media, scratch directories, credentials and personal paths out of Git. No model dependency or subjective listening gate in CI.
- State which changes Astra heard reliably, which required measurements and where evidence is inconclusive. Suggest practical guidance for agents. Leave selection and stem features for later.
- Verify the branch and staged diff before committing. Push only the feature branch and compare the remote hash with local HEAD. If the remote moved, inspect it and preserve others' work. Never force push.

```sh
git status --short --branch
git diff --check
git diff --cached --check
# After the intended commits, from codex/listen-wav only
git push origin HEAD:refs/heads/codex/listen-wav
git rev-parse HEAD
git ls-remote origin refs/heads/codex/listen-wav
```

## Status (2026-12-18)

Done by Claude Code (Opus 5.5) on the Linux server, on `codex/listen-wav` only.

**P0: done.**

| Commit | What |
|---|---|
| `21402554` | The contract first: AGENT-47, "nothing `m2 listen` writes may change what it reads". The WAV design's section 4 says how |
| `f637e80b` | The fix, its tests and docs |

How the fix works:
- One check covers a song's listen and a file's, before anything renders.
- WAVs are made new first.
- Then the picture is checked, looking at the path itself (`m2_os::fs::entry`, a link not followed). It is refused if it is:
  - a link or a hard link;
  - not a file;
  - an input or a preview, by id;
  - the `--wav` name, in any spelling;
  - an existing file that isn't a PNG.
- The picture is drawn into a hidden file beside it, pushed to the disk, and renamed over the path only if nothing there changed. `png::draw` opens no path.
- A failure keeps the old picture and leaves nothing new. The stray `.:` is gone.

The evidence:

| Check | Result |
|---|---|
| Test first | `listen_writes_through_no_link`, `a_file_listen_never_draws_over_what_it_measures`, `a_comparison_keeps_its_tx_and_its_wav_names` and `a_failed_listen_keeps_the_picture_it_would_redraw` failed on the old build. Each listen there succeeded and wrote over the file. All four pass now |
| New unit tests | `a_picture_leaves_a_path_that_changed_as_it_is` and `a_failed_drawing_keeps_the_old_picture` (m2), `entry_tells_a_file_from_a_link` (core/os) |
| Targeted | fmt. Skill test: 4. m2: 24 unit, 9 agents, 11 docs, 13 flags, 26 listen. m2-editor `listen::`: 16. m2-os: 65 unit and its two test files (PLAT-2's one place included). Clippy on m2, m2-editor and m2-os. `ci/guide.sh check`: 41 pages |
| `ci/check.sh --pr` at `f637e80b` | **PASS**, no retries: quick, clippy, rust, suites and renders. The plugins ran (the builds `ci/plugins.sha256` records) |

The read-only-folder case of `a_failed_listen_keeps_the_picture_it_would_redraw` is skipped where permissions don't hold (as root). It ran here.

**P1: pending. Nobody has listened.** This session has no audio input (Claude Code's Read refuses a WAV) and no Astra. So, as this handoff says for that case, it built the blinded pack and the scorer and stopped there.

| Commit | What |
|---|---|
| `d42cd38a` | [listen-bench](docs/designs/agents/listen-bench/README.md): the protocol, fixed before listening; `trials.mjs`, `build.mjs` and `score.mjs`; and [the record](docs/designs/agents/listen-bench/record.md) of one dry run |

The dry run:
- 24 trials, every check passed.
- Non-balance trials moved the mix by at most 0.3 LU.
- The pack and key hashes are committed. The seed and mapping are kept outside the repository, on the build server.
- A rebuild with the same seed gave the same pack.

What's left:
1. **Build.** A builder who won't listen either builds a fresh pack with a new seed (README, "Run it"), or uses the dry run's pack as it is (its key stays with the owner). Commit the pack and key hashes before anyone listens.
2. **Listen.** A fresh Astra session with audio input hears the pack, and only the pack, through the tested transport. It writes `answers.json`.
3. **Freeze, score and record.** Freeze the answers' SHA-256 and commit it before the key is opened. Then run `score.mjs`, and record the results and an honest reading in the record.

Optionally, a measurement-only baseline runs on `measures/`.
