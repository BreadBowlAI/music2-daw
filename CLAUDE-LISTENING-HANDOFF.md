# Claude handoff for music2 listening and Last Light

**In short** — Start with the `--wav` implementation already on `main`. Use the Last Light branch as a source of songs, a real proposed edit and a comparison player. Keep the listening research separate. First reproduce a change without altering the song. Then make it easy to decide which version to keep, even in a session that can only read measurements.

## Paste this into a new Claude Code session

> Read CLAUDE-LISTENING-HANDOFF.md and the repository instructions. Check the branch map against Git. Tell me which listening features already ship, what this session can actually hear, and which work is still a proposal. Start with the read-only Last Light exercise in section 3. Report both takes, any limits on what reached you, and the smallest next change you recommend. Keep the existing safe WAV implementation. Treat the research, the songs, the player and the DAW changes as separate decisions. If you cannot receive audio, finish the engineering checks and prepare a fair listening choice for me. Do not guess a winner. Follow the decision table before making product changes.

If Claude can only read one attachment, give it this file. The commit IDs below also work when the handoff is outside the repository. A benchmark listener must receive only its assigned pack, never this document.

| Your assignment | Read first | Deliverable |
|---|---|---|
| Review and recommend | 1–3 | Branch decision and a reproducible preview pair |
| Produce or judge music | 4 and 7 | One controlled A/B and a decision or a question for the listener |
| Build the comparison workflow | 3–5 and 8 | Small design, tests and a local prototype if approved |
| Coordinate the research | 6 | Verified packs and isolated judgments, or an honest account of what is missing |

## 1. What we are trying to achieve

Jerry wants a production-grade DAW for adventurous, emotionally direct pop. SOPHIE and A. G. Cook are references for the ambition around sound, arrangement and detail. For this song the specific test is whether two small sounds can make a listener feel that someone answered from a window. A louder mix alone cannot answer that question.

Keep three questions separate.

| Question | Evidence that answers it | Decision |
|---|---|---|
| Did music2 play the requested change faithfully? | Matched musical ranges, reliable outputs, unchanged source, sample comparisons under controlled conditions | Ship or fix the preview path |
| Can the listener identify what changed? | Blind trials with known changes and unchanged controls | Choose which evidence to give an agent |
| Does the song move the listener more? | A preference made before the reveal, with a time and reason, then a full-song check | Keep, revise or discard this musical idea |

A single remake changed several things at once. It cannot establish whether music2, a particular model, the vocal source or the arrangement caused the original disappointment. Preserve the ability to test each independently.

### Decision table for the owner

The rows are independently acceptable. The suggested next step is **A**, followed by **B** if Jerry wants another product change. **C** can proceed independently when fresh listeners are available. For immediate musical value, try **D** before investing in a new singing instrument.

| ID | Scope | Recommendation | If declined |
|---|---|---|---|
| A | Existing listening command | Keep the shipped interface. Reproduce the real proposal on a clean build. File a focused regression only for a demonstrated problem. | Keep the available previews and document any incompatibility. |
| B | Reusable, local A/B comparison | Build the smallest separate player or helper that consumes the existing report. Preserve original levels and offer matched playback. | Keep using the standalone song player and two raw WAVs. |
| C | Three-way listening study | Finish the existing protocol in its research branch. Score only after blind answers have been frozen. | Leave its record at dry run. No dependency on this for A or B. |
| D | A better vocal performance | Replace one phrase on a disposable song copy, hold the backing fixed, then A/B. | Keep the synthetic take. Improve pauses, emphasis and contrast with the current sounds. |
| E | Playable named slices | Prototype shared source ranges and a detached copy on the vocal and metal breaks. Review the data model first. | Keep explicit audio clips and a source-offset list. |
| F | Per-note expression | Prove an independent pitch curve on one stock instrument before extending other voices or controls. | Keep the current lead and automation. |
| G | Distribution of the music | Keep the sizable masters, experimental player and projects on the example branch unless the owner chooses a home for them. | A small generated fixture can cover product tests. |

These are recommendations. No approval to merge two branches, migrate a format, upload music, or replace a performance follows from this handoff. For a large change, write the design under `docs/designs/` and get the owner's yes as AGENTS.md requires. When the owner has already selected a particular task, proceed within that assignment. Ask only about unresolved decisions that affect the result.

## 2. Branches and what to retain

Snapshot from [BreadBowlAI/music2-daw](https://github.com/BreadBowlAI/music2-daw). Verify the named tips when you begin. Commit IDs anchor the descriptions if a branch moves.

| Ref at handoff | What is there | How to use it |
|---|---|---|
| [main at fe740e51](https://github.com/BreadBowlAI/music2-daw/tree/fe740e51201d8008f1f232a4f113d1f73d19292c) | 0.6.1. PR #237 merged the shipping preview implementation at `d81fdf28`. The shipping split is `de667f6a`. | Base new product work on current main. Read its contract, guide and tests first. |
| `listen-wav-ship` at `4404d6e9` | Integration history for #237. | Already merged. No follow-up branch needed here. |
| [codex/listen-wav at 994310f6](https://github.com/BreadBowlAI/music2-daw/tree/994310f6ddf024beabebeb64f4dfe26074b7188e) | Earlier implementation, safety fixes and two research protocols. The benchmark files and three earlier handoffs were intentionally left out of the shipping tree. | Read the research by commit. Keep its protocol and records there. An ancestor can contain files later removed on main. |
| [codex/last-light-listening at 75d9a6df](https://github.com/BreadBowlAI/music2-daw/tree/75d9a6dfbf7ef653a82b772e85d8e5596c5daee1) | An independent experiment based on `fb76bb70` (0.5.3). `cfa0b146` adds the experimental CLI, tests, design and instructions. `75d9a6df` adds the original, remake, players, audio, notes, sound sources and proposal. | Extract the fixture from the second commit. Review the first for ideas. Avoid merging the older CLI, templates, generated guide or large media wholesale. |
| `warn-number-out-of-range` at `fb76bb70` | Starting local checkout. The original working tree also contained unrelated session, guide, icon and video work. | Leave the working tree and other worktrees in their owner's hands. No reset, clean, stash, or broad staging. |

At review, main was 74 commits ahead of the experiment's base. The four listening source/test files listed below were identical between the research tip and the shipping tip. Confirm both observations against the refs you use. Some historical handoffs say to stay on their own branch. Those directions describe their original assignment.

```sh
git status --short --branch
git worktree list
git remote -v
git fetch origin
git rev-parse origin/main origin/codex/listen-wav origin/codex/last-light-listening
git merge-base origin/main origin/codex/last-light-listening
git rev-list --left-right --count origin/main...origin/codex/last-light-listening
git diff --stat 994310f6 fe740e51 -- apps/m2/src/listen.rs apps/m2/tests/listen.rs \
  crates/editor/src/listen.rs crates/editor/src/listen/hear.rs
git show 994310f6:LISTEN-COMPARISON-HANDOFF.md
git show 994310f6:docs/designs/agents/listen-bench-2/record.md
```

If the clone has only one branch, fetch the named refs explicitly from the verified origin. Offline, use the pinned objects already present and report that the live tips were unavailable. Use a separate checkout for verification. For example, with an unused sibling path, run `git worktree add --detach ../music2-listen-check origin/main`. Work from that directory. For an assigned product change create a fresh topic branch there before editing. Use merges for updates. Never force-push shared history.

### Read the right contract

On the product checkout read `AGENTS.md`, `CONTRIBUTING.md`, `HANDOFF.md`, `docs/architecture.md`, `docs/goals.md`, `docs/designs/step8/taste.md` and `docs/gaps.md`. Then read [the shipping design](https://github.com/BreadBowlAI/music2-daw/blob/fe740e51/docs/designs/agents/wav.md) and [listening guide](https://github.com/BreadBowlAI/music2-daw/blob/fe740e51/docs/guide/listening.md). For song work read `docs/guide/for-agents.md` and `templates/song-agents.md`. The sample projects intentionally exclude their generated, machine-specific agent instructions.

| Intent | Shipped 0.6.1 | Experimental 0.5.3 |
|---|---|---|
| Save the current bars | `--wav part.wav` → `.wav` in JSON | `--audio part.wav` → `.audio` |
| Check a proposed transaction (Tx) and hear both | `--with idea.json --wav test.wav` → `test.before.wav`, `test.after.wav` | `--with idea.json --compare pair` → fresh folder with `before.wav`, `after.wav` |
| Read the pair | `.before.wav` and `.after.wav` | `.before.audio` and `.after.audio` |
| Hear only the proposal | Take the after file from the pair | `--with idea.json --audio part.wav` → `.after.audio` |

Use an explicit binary path. Run `m2 --version` and `m2 listen --help` in the scratch environment. The system PATH on the original machine resolved to the experimental build. Version alone cannot detect a local patch. A shipped comparison creates two suffixed files. There is no third file at the base name. The commands in the Last Light notes describe the experiment.

**Why preserve main.** AGENT-7, AGENT-25, AGENT-46, AGENT-47 and RENDER-4/5 cover offline measurement, the mix tap, file output, output safety and approximate ranges. Main already streams the latency-corrected post-master frames as stereo 24-bit PCM, excluding warm-up and tail. It handles non-finite samples, reserves outputs, protects inputs and checks file identity. The early prototype's simpler cleanup is insufficient for replacement races, aliases and concurrent PNG edits. Reuse the shipping path for any approved interface extension. A small external adapter can translate the two reports while working with old examples. There is no established need for permanent aliases.

## 3. First task on a fresh checkout

First prove the current product can audition a real idea from the other branch. This exercise makes a disposable copy of the project using Git. It leaves the active song, playback and undo history alone. Run from the clean product checkout with both commit objects available. Keep the scratch path for inspection. If the build needs dependencies, follow that checkout's build instructions.

```bash
set -eo pipefail
root="$PWD"
scratch=$(mktemp -d)
echo "$scratch"
git archive 75d9a6df "Last-Light/Remake/Last Light - Two Flashes" \
  "Last-Light/Remake/more-metal.json" | tar -xf - -C "$scratch"
(
  export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
  export M2_TOOLS="${M2_TOOLS:-$HOME/.cache/m2-tools}"
  export HOME="$scratch/home" M2_AUDIO=none M2_MIDI=none M2_REGISTRY=none
  export CARGO_TARGET_DIR="$root/target"
  export M2_STD="$root/std" M2_PACKS="$root/packs" M2_TEMPLATES="$root/templates" M2_EXAMPLES="$root/examples"
  mkdir -p "$HOME"
  cargo build --locked -p m2-plugins --bin m2-plugin-host
  cargo build --locked -p m2
  m="$CARGO_TARGET_DIR/debug/m2"
  s="$scratch/Last-Light/Remake/Last Light - Two Flashes"
  tx="$scratch/Last-Light/Remake/more-metal.json"
  "$m" --version
  "$m" listen --help
  "$m" check "$s"
  "$m" tx "$s" "$tx" --check > "$scratch/checked.json"
  "$m" listen "$s" --bars 47-54 --wav "$scratch/answer.wav" --json > "$scratch/answer.json"
  "$m" listen "$s" --bars 25-32 --with "$tx" --wav "$scratch/break.wav" \
    --json > "$scratch/pair.json"
  node - "$scratch/pair.json" <<'JS'
const fs = require('node:fs')
const r = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'))
for (const key of ['before', 'after']) {
  const side = r[key], w = side.wav
  if (!fs.statSync(w.path).isFile() || !w.frames || w.bits !== 24 || w.channels !== 2)
    throw Error('Invalid preview for ' + key)
  console.log(key, w.path, w.frames, w.rate, side.seconds, side.exact,
              side.reproducible, side.mix.lufs, side.mix.true_peak)
}
console.log(r.moved, r.approximate)
JS
)
mkdir "$scratch/reference"
git archive 75d9a6df "Last-Light/Remake/Last Light - Two Flashes" | tar -xf - -C "$scratch/reference"
diff -r -x .music2 "$scratch/reference/Last-Light/Remake/Last Light - Two Flashes" \
  "$scratch/Last-Light/Remake/Last Light - Two Flashes"
```

The final diff checks the scratch song against a second fresh extraction. It should print nothing. This check passed in the experimental replay. Repository tests separately verify read-only behavior. Never inspect or edit the real `.music2` state. Repeat a preview with fresh names, since the command refuses to overwrite WAVs. For other commands below retain the same environment inside the subshell. Never use the real music library or a visible desktop for tests.

**What was verified for this handoff.** I extracted the committed fixture, checked it, checked the proposed transaction and re-ran the comparison with the local 0.5.3 experimental binary. The command was `"$m" listen "$s" --bars 25-32 --with "$tx" --compare "$scratch/pair" --json`. The sandbox prevented background scheduling. The measurements completed at normal priority. The proposed edit changes the Mercury audio lane only. The SHA-256 of `data/chrome/clips.json` before and after was `88c4b0940c48cd1488bd43199ff3bef81db287764c6bc4581b6dd22109dc5112`. The main commands above come from its source and guide. Verifying this fixture with a fresh main binary is the first outstanding check.

| Bars 25–32 | Frames per channel | Range in seconds | Integrated | True peak | Exact / reproducible |
|---|---:|---|---:|---:|---|
| Saved, sparser Mercury | 698,182 | 43.636–58.182 | −13.8 LUFS | −1.7 dBTP | false / true |
| Proposed, denser Mercury | 698,182 | 43.636–58.182 | −12.7 LUFS | −1.4 dBTP | false / true |

Both were 48 kHz stereo. These are observations for the pinned experiment. Investigate any differences on main by checking version, packs, sample rate, flags, source hash and range before deciding they are bugs. If a proposal is stale, extract the pinned project again for this exercise. On a live song rebuild the proposal against current state. Never weaken the base check or edit a lock to force it through.

## 4. How Claude can run a listening session

### Establish the available evidence

1. Check the tools in this session. Does one return a typed audio attachment the model can consume? A shell that can play or transcode a file, an HTML player, a transcript, a filename, base64 in text and a spectrogram each fall short of proving that audio reached the listener.
2. On a separate practice example, send a short file with a clear change. Check the duration, channel count, any downmix and whether the end arrived. A known left/right cue can reveal mono conversion. Keep this practice file out of the blind study. Mark a truncated or missing delivery. Retry with a supported length for ordinary production work.
3. With audio, describe the audible event and where it occurred before consulting the proposed edit. With images, use the PNG and `png.blocks` for timing and spectral clues. With text, report only what the readings support. Inspect clipping, non-finite samples, loudness, peaks, bass correlation, masking, and a track's `heard` level against `before_master`. A track's solo signal can survive while its contribution to the mix is tiny.
4. If the current Claude session cannot hear, it can still produce both takes, verify timing, make a level-matched review, test the player, and prepare a specific decision. If an independent audio-capable listener is available and authorized, give that listener anonymous files and the question only. Otherwise give Jerry the same choice in the local player. Keep files local absent permission to share. Do not make a model, a paid tool or a second agent a requirement for music2.
5. Keep the listener's role separate from the editor's role. A second pass by the editor is useful for catching issues. It does not qualify as a fresh independent judgment. An agent that has read this handoff already knows the preferred Mercury take.

A useful request for a musical review is “Listen through the two bells and the next two lines. Which entrance makes the second line feel like an answer? Give A, B, no preference, or unable to hear, plus the moment that decided it.” Avoid telling the listener which take is newer. Ask for a decision only after doing the checks you can do yourself.

### One production iteration

| Step | Action | What to retain |
|---|---|---|
| Frame | Pick one musical goal and a failure condition. Example — “Delay the drums for one bar so the first line feels exposed. Reject if the singer loses momentum.” | Song revision, bars, track IDs, one-sentence hypothesis |
| Baseline | Hear the full mix for 8–15 seconds when supported. Include the lead-in and the next downbeat. For detail, try two bars and then a solo such as `--tracks signal`. | Reference WAV, raw report, actual evidence received |
| Vary | Keep the original available. Build one reversible Tx against the same starting files per candidate. Isolate timing, sound or gain before combining ideas. | Tx and base hashes, checked delta and any diagnostics |
| Compare | Render both in one call, hear the two at original levels, then compare at matched loudness when judging tone or preference. Try the opposite order. | Exactness and timing flags, playback gains, blinded response and confidence |
| Decide | Choose A, B, tie, uncertain or undelivered. Explain the benefit and cost at a specific word or beat. Keep the incumbent if no change earns its place. | Decision made before reveal, what to try next |
| Verify | Hear a longer lead-in, the full transition and the ending. Check the result in stereo and mono when possible. Recheck peak and level after any gain change. | New full render, measurement report and unresolved issues |

Limit the first round to two alternatives and the baseline. If a listener cannot identify the difference reliably, try a more distinct musical alternative or leave it alone. If two rounds trade the same benefits back and forth, write down the tradeoff and seek a preference. These are working suggestions, not automatic scoring rules.

A compact entry in a local review log might read as follows.

```text
Song and revision     Two Flashes, extracted from 75d9a6df
Range and intent      25–32, keep the vocal fragments legible against the metal hits
Evidence received     measurements only in this example
Saved / proposed      −13.8 / −12.7 LUFS, 698182 frames each, approximate
Playback gain         −1.2 / −2.3 dB for a −15 LUFS comparison
Listener choice       pending
Decision              leave the song unchanged until reviewed
```

### Applying an accepted musical edit

Use the local song instructions. A Git commit and an m2 transaction are different operations. Use `m2` for song changes. A proposed clip idea can live as an `m2 versions` alternative under the song rules. Get the selected take before making it active. Leave playback, recording, mute, solo and the musician's view alone.

The following is **only for an approved edit** inside the scratch environment above, with `tx` pointing to that chosen proposal. Save the original reviewed `.checked.hash` as `approved_hash` when the choice is made. The example `more-metal.json` is a previously rejected option. Do not automatically apply it.

```bash
"$m" tx "$s" "$tx" --check > "$scratch/rechecked.json"
seen=$(node -e 'const h=require(process.argv[1]).checked?.hash
if (!h) process.exit(1)
console.log(h)' "$scratch/rechecked.json")
# Inspect diagnostics and the proposed delta again. A fresh hash alone is insufficient.
test "$seen" = "${approved_hash:?Missing the previously reviewed hash}" || exit 1
"$m" tx "$s" "$tx" --seen "$seen" --as Claude --why "Apply the selected phrase timing"
"$m" check "$s"
"$m" render "$s" "$scratch/accepted.wav"
"$m" listen "$scratch/accepted.wav" --json > "$scratch/accepted-measures.json"
```

Describe the actual change in `--why`. Stop if the hash or relevant files changed, the checked delta is unexpected, or the musician is editing that area. Rebuild and audition the proposal on the new base. When a write succeeds, check the saved range again against the preview using identical settings. A deterministic match on the same range is useful. A later range may still differ from the corresponding cut of a full export. Keep the full export for the final decision.

## 5. Recommended product follow-up B — compare two previews fairly

The existing [offline comparison](Last-Light/Remake/Compare.html) demonstrates synchronized switching, section loops, lyrics, a hidden-order option and keyboard A/B. It embeds the two full MP3s. It has fixed song data and can reveal details through its source. Use it for informal listening. It is a poor foundation for a blinded research protocol. The original [listening room](Last-Light/Listen.html) compares four earlier chorus passes and has a different purpose.

### Smallest useful implementation

Start with an external local helper accepting the successful `m2 listen --with ... --wav ... --json` result and the two WAVs. Build a generic two-take review first. Defer a DAW panel, multiple candidates, reference-track import, account storage and song-format changes. The existing gap #60 concerns a musician's reference track. This work can teach us about it without claiming to close it.

1. Read the per-side `wav.path`, `rate`, `frames`, `channels`, `bits`, `seconds`, `exact`, `reproducible`, `mix.lufs` and `mix.true_peak`. Keep the top-level `bars`, `moved` and `approximate` when present. Check the real WAV headers and frame counts. Resolve relative paths against the command's working directory. Prefer a fresh output folder outside the project. Never overwrite source audio or follow an untrusted report into arbitrary paths.
2. Use a single audio clock. Schedule both decoded buffers at the same playback time and offset. Switch with a short click-free gain ramp, around 5–15 ms to start. A seek, pause, resume or loop must preserve the shared position. Opening a review must stay silent until the user acts. Work offline. Show focus, keyboard controls, paused state and current loop. The studio UI has its own design rules. The standalone cover artwork need not become the application style.
3. Allow synchronized switching only for aligned ranges. Check the musical selection, rate, frame count and actual timing. `seconds` is a rounded [start, end] pair. A present `moved` explains a tempo or meter change. Matching endpoints alone cannot exclude a tempo change inside that interval. With uncertain alignment, offer sequential playback from each take's own musical start and explain why. Preserve both lengths. Avoid silently stretching, trimming or padding a diagnostic pair.
4. Let the user choose **original levels** or **matched loudness**. Retain the raw measurements, files and gains. To judge an intentional fader change, check the raw version first. To judge a different tone, match the same passage. Match the whole song once for a full-song comparison so that section dynamics remain audible.
5. For a simple attenuation-only implementation choose a common target `T` in LUFS. For both takes with usable measurements set `T = min(-15, L_A, L_B, L_A + C - P_A, L_B + C - P_B)`, where `L` is integrated LUFS, `P` is true peak in dBTP and `C` is the chosen ceiling, initially −1 dBTP. Apply `gain_dB = T - L` and linear gain `10 ** (gain_dB / 20)`. Never change the source mix or add a limiter for this test. For silent, invalid, clipped or unmeasurable material, flag the reason and provide raw playback. Do not calculate infinite gain. Use the actual decoded file for level checks if a codec, clipping or conversion changed it.
6. Keep the A/B mapping stable for one blind trial. Hide filenames, revision labels, metadata, distinguishing graphics and gain readouts until the choice. Allow a tie and an “I can't tell” response. Make a listener's saved preference local and reversible. Store the range, file hashes, settings, order, choice and comment separately from the song. The blind listener should see only anonymous inputs. A shuffled button label in a self-contained HTML file cannot secure a hidden key.
7. For an iteration history, key results to the song revision, candidate Tx, instrument and asset versions, range, flags and rendered file hashes. Reuse verified unchanged files. Invalidate cached results after relevant edits or changed listening conditions. Postpone caches until correctness is proven. Keep raw reports so another agent can inspect a decision after context loss.

### Acceptance checks to put in the proposal

| Case | Expected evidence |
|---|---|
| Unchanged pair | For a deterministic fixture with identical settings, subtract decoded PCM before any gain or crossfade. Exact zero. No “improvement” required from a listener. |
| Known level difference | Raw levels reflect the offset. Matched copies remeasure within 0.2 LU on a sufficiently long, measurable fixture. Check the ceiling separately. |
| Same bars and grid | An impulse at a known location survives range selection. Switching never restarts the phrase. Check decoded sample alignment as well as UI timestamps. |
| Tempo, meter, latency or tails | Moved ranges are marked. Misaligned takes use sequential review. Latency compensation excludes warm-up. Full export catches tails from earlier than the two-bar preroll. |
| Silence or a bad source | Stable controls, no gain explosion, clear reason matching is unavailable. Test a missing file, truncated header and clipped float mix too. |
| Failed transaction or conflicting output | No new partial pair. Existing files, inputs, links, musician state and undo history protected. Preserve AGENT-47 behavior. |
| Player UX | Toggle A/B ten times, seek, loop across the boundary, pause and resume, end and replay. Blind mode hides labels until reveal. No network, automatic playback or writes to the project. |
| Local performance | Record build, host, sample rate, bars, cold/warm elapsed time and render count. Measure preparation time separately from playback switching. Keep timing claims tied to the machine tested. |

The 0.2 LU goal, UI options and gain policy above are proposed acceptance criteria for B. They do not alter the existing WAV contract. Reuse a short generated fixture in automated tests. Keep subjective judgments outside CI.

## 6. Research C — finish the existing comparison without leaking answers

Read these files at `994310f6` in the research checkout. The top status in [LISTEN-COMPARISON-HANDOFF.md](https://github.com/BreadBowlAI/music2-daw/blob/994310f6/LISTEN-COMPARISON-HANDOFF.md) supersedes older pending tasks in its lower sections. The [protocol](https://github.com/BreadBowlAI/music2-daw/blob/994310f6/docs/designs/agents/listen-bench-2/README.md) and [record](https://github.com/BreadBowlAI/music2-daw/blob/994310f6/docs/designs/agents/listen-bench-2/record.md) govern the study. `LISTEN-WAV-HANDOFF.md` explains the earlier audio transport and test environment. `LISTEN-P0-P1-HANDOFF.md` is historical. Its P1 is the listening pilot. This document uses **B** for the proposed player to avoid confusing the two.

**Evidence so far.** The first pilot got 7 of 18 change classes right. That listener had seen fixture descriptions and the free-text scorer had ambiguities. Reusing its answers would bias the second study. The three-way protocol was built and dry-run at `8374180b` with made-up answers. Its pinned record says nobody had judged it. Check for newer results with the owner and current branch before running anything again. I ran its 13 tool tests from the archived research source for this handoff. They passed. This checks the machinery only.

### Roles and order

1. **Coordinator.** Claude can organize this work even without audio input. Decide whether the original packs and private key are available to their custodian. Check the recorded pack hashes. Keep the key, seed, work folder, repository, fixture explanations and prior answers away from listeners. If the original materials are unavailable, label a fresh build separately. Preserve the earlier record.
2. **Builder.** In a separate research checkout use its matching locked m2 build and the README's “Run it” commands. Run `node --test docs/designs/agents/listen-bench-2/test.mjs`. If building again, use a new seed, fresh output directories outside the checkout and a separate record. Freeze the pack and key hashes before judging. Each of the 24 pairs is rendered once for the three arms. The pack order varies by arm. Do not line up the arms by folder number.
3. **Three independent listeners.** Use fresh sessions when authorized, ideally with the same model, host and settings, one session per arm. The intended model in the original protocol was GPT-6.3 Astra. Record the actual build and interface available. If a different listener is used for one arm, model and evidence type become confounded. A coordinator who has read the fixture descriptions cannot serve as a blind listener. A session inheriting the editor's conversation is also unsuitable.
4. **Deliver one pack per listener.** Audio gets only the WAVs and the pack instructions. Measures gets the supplied readings. Combined gets both. Audio and combined listeners use direct sound without deriving their own tables or pictures. Preserve the exact WAVs here, including deliberate level changes. The matched player in B would erase part of this experiment. Verify complete audio delivery, logging failures as `delivered: false`. A session with no audio can still perform the measures arm if fresh and isolated.
5. **Freeze.** Keep the first answers. Record listener, environment, tools, replays and failures. Run `freeze.mjs` on all three arms before anyone scores or opens the key. Preserve the answers, freeze and printed hashes in the authorized research record. Then run `score.mjs` using those hashes and the original key. Follow the pinned protocol for publication after judging. Keep the key private until then.
6. **Report.** Lead with class correct out of 18 changes per arm and false positives out of six unchanged controls. Include detection, part, direction, all three correct, abstentions, missing deliveries and pairwise differences. Include the denominator of delivered trials. For a masking change identify the part being masked. The same readings on an unchanged pair make those controls easy for measurement-aware listeners. Treat the study as descriptive. It cannot rank models in general or decide which song is better.

Only the following prompt goes to a fresh judge, along with their isolated pack.

> Read QUESTION.txt in this folder and do what it says. Write your answers to answers.json, a copy of answers-template.json.

If isolated sessions or the original packs cannot be obtained, state what is missing. Continue player tests, source review and music preparation. Never substitute guessed answers or a dry-run score. No model calls in CI.

## 7. Music D–F — a concrete plan for Last Light

[Open the remake folder](Last-Light/Remake) or [browse the pinned example](https://github.com/BreadBowlAI/music2-daw/tree/75d9a6df/Last-Light). The original [studio notes](Last-Light/Studio%20notes.md), [lyrics](Last-Light/Lyrics.md) and [listening notes](Last-Light/Remake/Listening%20notes.md) are the production record. The first note predates shipped WAV support. Treat its product observations as historical.

Both arrangements run 68 bars at 132 BPM in F♯ minor. The remake adds `silk` (strings), `drops` (square-wave plucks) and `chrome` (Mercury). `signal` carries the lead, `choir` the doubles, `ghost` the chopped words, `blink` the two-note reply, `flare` the sliding lead, `rails` and `platform` the station sounds. Native music2 tracks, editing, routing, effects and mastering work alongside externally synthesized audio. Read the arrangement and [mixer](Last-Light/Remake/Last%20Light%20-%20Two%20Flashes/song.ts) before changing balance.

| Bars | Musical question | First controlled test |
|---|---|---|
| 1–4 and 5–8 | Does the opening hint at the hook while leaving the first line exposed? | Keep the sparse beat. Compare two performances of “I saved the last ten seconds of your voice” with identical processing. Listen for sibilance and lost syllables. |
| 13–16 and 17–24 | Does the count make “leave the light on” inevitable? | Compare the last pickup into the chorus. Hold melody and master fixed. Check the consonant at the entrance against the kick. |
| 25–32 | Does the metal answer compete with the chopped words? | Use `more-metal.json`. [Break test](Last-Light/Remake/Break%20test.mp3) plays the retained version then the denser one. This is a known example for practice. |
| 33–40 | Does the second verse change the story? | Keep “your window’s black” clear. Try one answering fragment under “oh no” and listen through the count. |
| 41–48 and 49–56 | Can the listener hear the reply and feel the next line arrive? | Preserve the two bells. Compare the drum entry on 49 versus 50 with the same strings and vocal. Audition 47–54, then 41–56 without looping. |
| 57–64 and 65–68 | Does the final break carry the hook into the empty carriage? | Let the lead compete against one additional sound at a time. Check the decay in a full render. |

The earlier editor preferred the sparser Mercury and the delayed final entrance. This is a working hypothesis for fresh listeners. The full original rendered to 126.269 s, −13.8 LUFS, −1.4 dBTP. The remake rendered to 125.359 s, −14.0 LUFS, −1.2 dBTP, with zero clipped samples reported. The offline player pads the shorter ending for switching. The author heard overlapping short mono copies at 24 kHz and checked stereo with meters. A stereo headphone or speaker review by a person is still useful. No blind panel established a preference.

### D. Replace one vocal phrase first

The diction remains the largest musical concern. The new voice and doubles come from [phrases.py](Last-Light/Remake/Sound%20sources/phrases.py) and [voice.py](Last-Light/Remake/Sound%20sources/voice.py). They write `hush.wav` and `halo.wav`. [chrome.py](Last-Light/Remake/Sound%20sources/chrome.py) writes six sounds at two-second intervals. Run the scripts in a new working directory with NumPy, leaving the committed WAVs intact. Use a fresh name when importing. A new import also places a clip. Account for that placement before judging a baseline.

- Start with a singer-supplied or independently synthesized take of “last train home” in the second chorus. Compare on a disposable copy. Keep timing, harmonies, sends, backing and master fixed for the first test. Reserve breath and consonant space at both edges. Check a dry phrase, then hear the full mix without displaying the lyric.
- Ask what words the listener understood before showing the line. Record diction and emotional preference separately. If the dry take is clear and the mix loses words, test masking, automation and de-essing. If the dry take is hard to understand, revise the source before adding effects.
- For an eventual product design, consider optional named word boundaries referencing a take and source times. Preview replacing one phrase and relink only selected chops. Leave the previous take available. Compare unaffected passages, undo and verify the first performance comes back. Check existing comping and pitch tools against gaps #25, #50 and #51. No embedded AI service is needed.

### E. Make the break playable

Read `core/song/src/lane.rs`, `crates/editor/src/clips.rs`, `crates/editor/src/sampler.rs`, `std/src/sampler.ts` and the sampler kernel and tests. Gaps #52 and #22 describe different jobs. Audio clip reversal already exists. Confirm what the sampler supports separately.

Propose stable slice IDs with an asset identity, source start and end in an unambiguous unit, a display name, fades, reverse and a key or pad. Define what happens when a source changes or disappears. Keep beat placement separate from source offsets. Begin with explicit boundaries for “light”, “on”, the latch and one Mercury strike. Defer automatic onset detection. In bars 25–28 move one slice boundary once, verify every linked hit follows, and verify a detached hit stays put. Test repeated triggers, pitched playback, reverse, fades, missing assets, offline rendering, CLI/UI parity and undo. Review the format and real-time implications before implementing storage.

### F. Keep expression with the note

Start with an expressive trajectory on one stock voice that can play two notes independently. Related gaps #24, #14 and #57 cover controller recording, automation curves and macros. They do not fully specify per-note expression. Try a 70-cent fall over the final 120 ms of just one note in a two-note chord. Keep the other pitch still. Define the behavior of copy, move, resize, split, loop, tempo changes and overlapping notes. Test old notes with no points for identical PCM. Inspect the real-time path for allocation, locks and disk access. Expand to timbre and pressure only after the pitch experiment is convincing.

## 8. Engineering checks and what to send back

For product changes, work on one assigned issue at a time. Follow the checkout's claim and PR requirements. Avoid external issue comments, pushes and PRs outside the owner's authorization. A contract change goes in an earlier commit than its implementation. Write the regression first, see it fail and retain it. Keep existing test bounds. No dependency update as a side effect. Use the checkout's tooling for generated documentation and kernels.

| Area | Starting points |
|---|---|
| Command parsing, checked Tx, output reservation and file safety | `apps/m2/src/listen.rs`, `apps/m2/src/commands.rs`, `apps/m2/tests/listen.rs` |
| Mix tap, latency, preroll, meter and image behavior | `crates/editor/src/listen.rs`, `crates/editor/src/listen/hear.rs`, `crates/editor/src/listen_tests.rs` |
| Agent behavior | `docs/guide/listening.md`, `docs/guide/for-agents.md`, `skills/music2/SKILL.md`, song and game templates |
| Research | `docs/designs/agents/listen-bench-2/` at `994310f6` only. Preserve the first study's fixtures and records. |

Run relevant checks in the scratch environment in section 3. For the product branch a starting set is below. Check the current package and target names first.

```sh
cargo fmt --all -- --check
cargo test --locked -p m2 --bin m2 --test docs --test agents --test flags --test listen --no-fail-fast
cargo test --locked -p m2-editor --lib listen
cargo clippy --locked -p m2 -p m2-editor --all-targets -- -D warnings
node --test ci/skill-test.mjs
ci/guide.sh check
git diff --check
```

When changing the command table, run `ci/guide.sh gen` with its required web dependencies and review the generated diff. Keep default measurement-only output compatible. Use `ci/check.sh --pr` per the repository instructions before a product PR. Its wrapper sets up scratch homes for music2 and needs the normal tool and plugin environment. Report its exact result. PART means some checks did not run.

The experiment passed 21 CLI listening tests, 24 editor listening tests, 10 docs and 13 flag tests, targeted Clippy and guide checks. Its full PR tier was not run. Its accepted break and chorus transition matched the saved range previews byte for byte. The muted headless browser check covered playback controls, synchronized switching, blind reveal, looping and narrow layout. It could not establish subjective sound quality. The earlier research branch has its own Linux results. Never transfer a pass between revisions.

The earlier handoff flagged case-insensitive Mac verification. Check later evidence first. If still open, run `cargo test --locked -p m2 --bin m2 listen::tests` and `cargo test --locked -p m2 --test listen -- a_comparison_keeps a_picture_edited` on an appropriate volume in the scratch environment. Test the actual filesystem behavior. Do not infer it from the operating system name.

### Return this summary after each selected task

- **Scope.** Which row the owner selected, which branch and commit you started from, which files changed, and which ideas remain optional.
- **Reproduction.** Exact binary, environment, project and Tx hashes, bars, commands, where to hear the result and how to reproduce it without editing the song.
- **Evidence.** What was measured, what actually reached a listener, what was preferred, uncertainty, and what was rejected. Include one concrete example where listening changed the decision, if any.
- **Verification.** Tests run and omitted, exactness and timing warnings, safety and undo checks, known limitations, and a path back to the last accepted state.
- **Next decision.** One recommendation with its cost, what success would sound like, and what can stay unchanged if the owner declines.

The first useful result is a verified preview pair on the shipping build and a clear explanation of what the listener received. That result remains useful even if every new feature is declined.
