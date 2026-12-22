# Off Hours production roadmap

**In short** — An agent can render a non-silent mix with the entire lead missing and still get two successful command exits. Start with the two-tone reproduction below. Then make articulation, expression and sample mapping easier to edit, and make comparisons easier to hear. The music stays private. Everything needed for the first investigation is on this page.

## How to use this handoff

1. Read [AGENTS.md](../AGENTS.md), the [contract](architecture.md), [goals](goals.md), [UI direction](designs/step8/taste.md), [gaps](gaps.md) and [current handoff](../HANDOFF.md). Work from up-to-date `main` in a fresh branch per issue. This branch is a reference. Keep it out of product merges.
2. Check existing issues, PRs and the current comparison, expression and slicing branches before starting new work. The pinned results below are historical baselines. A branch tip can move. Gap numbers refer to `docs/gaps.md`.
3. Reproduce P0 first. Claim the issue, add a failing regression test and keep the first change small. Follow the repo rules for design approval and test runs. The proposals here grant no approval for large changes. Preserve user edits, the default recovery path and existing JSON consumers.
4. Use synthetic fixtures for CI. Never commit the private song, excerpts, edit transactions or recordings. Bar references below are optional listening cues for the owner. Without the song, build short original test phrases for the same cases. Identify what was measured, what was heard and what still needs a listener.

## P0 • Tell an agent when a lane was dropped

On the 0.6.2 release, a score with per-note bends lost both horns. In bars 29–30 the backing continued. Both `m2 check` and `m2 listen --json` returned 0 and printed `lane.invalid` to stderr. The listening report showed both horns as silent. The same parts played on the matching bend build. A release-compatible arrangement using separate track pitch controls also played.

[FMT-9](architecture.md#strictness) requires recovery. On a fresh open a rejected lane plays empty. In a live session the last accepted data can keep playing. DIAG-4 requires printing diagnostics. The CLI did print them. The gap is that an agent using exit status and meters cannot distinguish rejection from an intentional rest or stale data. It needs a reliable way to request a complete result.

### Reproduce without the song

Use a clean checkout of [0.6.2 at 97c15d7](https://github.com/BreadBowlAI/music2-daw/commit/97c15d7433052bec69a8f6c2592fe2b99343b73d), repeat on [bend-reach at 9f9e5ff](https://github.com/BreadBowlAI/music2-daw/commit/9f9e5ff55ca4c1bf53111f5cf2a58fc9edd68731), then run on current main. Run `cargo build --locked --release -p m2` at the root of each checkout with the default target directory. Use a separate target directory for each revision to avoid accidentally testing the wrong binary. Node is used only to read JSON.

Run this block in a fresh Bash subshell at the corresponding checkout root. It uses the checkout's std and packs, generates two independent sine tones in a scratch folder and leaves its reports there. No hardware, online registry or external audio files are required.

```bash
(
set -eu
repo="$PWD"
work="$(mktemp -d)"
echo "Reports in $work"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export HOME="$work" M2_AUDIO=none M2_MIDI=none M2_REGISTRY=none
export M2_STD="$repo/std" M2_PACKS="$repo/packs"
m="$repo/target/release/m2"
"$m" --version
p="$work/tones"
mkdir -p "$p/data/lead" "$p/data/backing"
cat > "$p/music2.toml" <<'TOML'
[project]
name = "Lane probe"
format = 1
sample_rate = 48000
[dependencies]
"@m2/core" = "2"
std = "0.10"
TOML
cat > "$p/song.ts" <<'TS'
import { song, track, poly } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";
import { master, mixer } from "std/mix";
function tone(id: string) {
  return track(id, { name: id }, ({ lane }) =>
    poly(lane.notes("notes"), n =>
      vca(osc.sine(n.pitch), adsr(n.gate, {
        attack: 0.01, decay: 0.03, sustain: 0.2, release: 0.05
      })), { voices: 2 }));
}
const lead = tone("lead");
const backing = tone("backing");
export default song(() => master(mixer({ lead: lead.out, backing: backing.out })));
TS
echo '{"tempo":[{"beat":0,"bpm":120}],"meter":[]}' > "$p/data/arrangement.json"
echo '{"clips":[{"id":"baseline","start":0,"length":4,"notes":[{"pitch":48,"start":0,"length":3,"velocity":0.5}]}]}' > "$p/data/backing/notes.json"
for mode in valid rest bend unknown; do
  case "$mode" in
    valid) extra='' ;;
    rest) extra='' ;;
    bend) extra=',"bend":[[0,0],[1,0.5]]' ;;
    unknown) extra=',"futureField":1' ;;
  esac
  note='{"pitch":72,"start":0,"length":3,"velocity":0.5'"${extra}"'}'
  if [ "$mode" = rest ]; then note=''; fi
  printf '{"clips":[{"id":"probeone","start":0,"length":4,"notes":[%s]}]}\n' "$note" > "$p/data/lead/notes.json"
  c=0
  l=0
  "$m" check "$p" >"$work/$mode.check" 2>&1 || c=$?
  "$m" listen "$p" --bars 1-1 --json >"$work/$mode.json" 2>"$work/$mode.err" || l=$?
  echo "$mode check=$c listen=$l"
  grep -h 'lane.invalid' "$work/$mode.check" "$work/$mode.err" || true
  if [ "$l" -eq 0 ]; then
    node -e 'const j=require(process.argv[1])
      console.log({silent:j.silent, backing:j.tracks.backing.heard.lufs, lead:j.tracks.lead.heard.lufs})' "$work/$mode.json"
  else
    cat "$work/$mode.err"
  fi
done
)
```

### Observed results

Every row returned 0 for both commands on both tested builds. The backing measured −15.7 LUFS throughout. The lead measured −14.9 LUFS when it played. These levels identify the fixture. Do not turn rounded meter levels into pass criteria.

| Lead input | 0.6.2 at 97c15d7 | Bend build at 9f9e5ff |
| --- | --- | --- |
| Valid note | Plays | Plays |
| Intentional rest | Silent, no lane error | Silent, no lane error |
| Valid bend on a note | Silent, `lane.invalid` | Plays |
| Unknown `futureField` on a note | Silent, `lane.invalid` | Silent, `lane.invalid` |

In the silent cases `tracks.lead.heard.lufs` was null and `silent` included `lead`. The unknown field stays useful on builds that support bends. Use a field that really is unknown to the build under test.

### First change to evaluate

- Trace `apps/m2/src/main.rs` lines 291–311 and 504–512 on 0.6.2. The check path prints problems and continues with the compiled graph. `check --json` currently returns the IR. The listen path opens a reader at `apps/m2/src/listen.rs:384` through `apps/m2/src/main.rs:399`. Lane diagnostics originate in `core/song/src/data.rs` around lines 342 and 441.
- Start with a regression for a strict check, for example `m2 check --strict`. Agree on its exact interface first. Use compiler diagnostics to flag a rejected lane with a stable code, file, module, lane and reason. Keep the existing default behavior and JSON shape. A future structured report should distinguish empty from last accepted data. Consult FMT-9/10, DIAG-1/4, AGENT-7 and AGENT-13. Update the command table and generated guide for a CLI change.
- Cover valid notes, an intentional rest, an unsupported field, a unit mismatch and a warning alone. Assert a failing strict result for rejected lanes, successful valid cases, unchanged original files and a usable ordinary edit session. Test a live edit after a good revision separately to protect last-known-good playback. Assert behavior instead of matching English text.
- Follow up separately on strict listening and export. Test that a refusal leaves any existing output untouched and gives the agent actionable diagnostics. Ensure a before/after preview identifies which side lost a lane. Keep a valid backing track in the negative tests so a mix-silence check cannot pass for the wrong reason.

### Separate portability issue

The bend-capable executable identifies itself as 0.6.1. Stock 0.6.2 rejects those bends. Both projects declared format 1 and std 0.10. A generated agent guide also recorded an absolute binary path that became stale when copied. Inspect `templates/song-agents.md`, the manifest and pack lock, the version command and the expression design. Consider reporting supported features and build identity. Test relocation, a missing executable and a numerically newer executable that lacks a required feature.

## What the production trial taught us

Five passes produced a fully editable sample-based arrangement. The most useful musical work was separating tongued and connected attacks, easing high brass notes, varying the brush accents and narrowing the piano and bass. The low-end mono indicator changed from false to true on the final pass. The most obvious remaining weaknesses were repeated brush texture and audible joins between sampled notes. The final mix was spot-checked after a full pass through the preceding arrangement in consecutive excerpts. These were listening observations without a blind preference test.

The work below is ordered by priority. Use the existing [expression](designs/expression/design.md) and [comparison](designs/compare/design.md) designs where applicable. Verify rule IDs against the relevant revision. Expression rules on the experimental branch may be absent on 0.6.2.

### P1 • Make a quiet connected horn phrase possible without velocity tricks

**High musical impact.** In the private sax and trumpet instruments the same key and file have two mappings. Velocities 1–92 skip to frame 7710 on sax or 9350 on trumpet. Velocities 93–127 start much earlier at 585 or 1400. Those offsets simulate a slur by skipping the onset. A one-step velocity edit can reintroduce a tongue attack. Both mappings share a 32 ms attack and a common release per instrument. Repeated notes expose the same recorded onset.

**Scope.** See `std/src/sampler.ts` lines 55–95, `std/kernels-src/src/sampler.rs`, PKG-16 and gaps #22 and #49. First design a way to select a region by articulation independently of velocity. Allow per-region envelope overrides with existing defaults. Prototype an attack and connected region on just G4. Then evaluate linked transitions, crossfades or recorded intervals. Keep round robin, sustain, release triggers, voice limits and SFZ handling intact. Existing round robin can already vary repeated notes when recordings are available.

**Regression and listening.** Hold articulation constant while stepping through velocities 91–94. Assert the same source start, a smooth level change and no switch at 93. Hold velocity fixed, explicitly change articulation and assert the intended source offset and envelope. Exercise note overlap, retrigger, release and voice stealing. Listen to bars 5–8 and 13–16, matched in level. Can a quiet isolated note still speak and can a stronger joined note stay connected?

### P1 • Keep pitch, breath and timing together

**High editing impact.** The bend build played all 171 horn-note curves. The fallback feeds one pitch control into each Sampler. Changing a note during a previous release can move both. Both editions use continuous track gain for air. Moving an individual note alone in the data leaves the breath curve at its original beat. A crescendo changes loudness but cannot morph the recorded tone. I authored these curves in data. I did not test desktop drawing, controller capture or MIDI round trips.

**Scope.** Review `docs/designs/expression/`, RENDER-43/44, FMT-26 and NOTE-11. Verify the existing bend implementation first. Start with a command to move a phrase with selected automation as one undoable edit. Define how it handles boundaries and points shared with adjacent phrases. Separately design note-relative gain or pressure with an explicit instrument response. Preserve the track fader as a mix control. For timbre, a later instrument could crossfade recorded dynamic layers. Evaluate breath or expression controller capture only after playback works. Do not silently lower polyphonic bends to global tune.

**Regression and listening.** Move the first note at bar 5 by half a beat and back. Test undo, copy, split, trim, save/reopen, tempo changes in bars 37–40 and a sustained second voice on the same track. Compare a two-note test against isolated voice renders in music2. The held pitch must remain steady when its neighbor bends. Compare the same lead with and without its pitch curves. Is the scoop audible without making the note sound out of tune?

### P1 • Start from playable sounds and import notes without creating clips

**High setup cost.** With the registry disabled, local searches did not yield the specific sax, muted trumpet, upright and brush setup I needed. This says nothing about the online catalog. I selected individual WAVs and built the maps. The documented import route also places clips. I used a temporary track, then removed it while retaining the assets. A direct asset-write transaction also passed validation, so this is workflow friction. The SDK already supports regions, layers, loops and round robin. `m2 pack import-sfz` already exists for suitable SFZ folders.

**First PR.** Consider an asset-only option to `m2 import`. Follow `apps/m2/src/main.rs` around lines 1089 and 1550, `crates/editor/src/import.rs` and FMT-24. Return final paths and hashes. Test duplicate bytes, same-name different content, invalid input midway, undo, untouched shared assets and path safety. The result must leave track count, arrangement length and playback unchanged.

**Next PR.** Build a mapper using existing data instruments, with a waveform, root audition, editable key ranges, zones and an equivalent JSON preview. The piano file C4 maps to MIDI 60. Sax and trumpet C3 also map to 60. Bass C1 maps to 36. Never trust an octave suffix on its own. Suggest roots with confidence or ask for a convention. Flag holes, overlaps, out-of-range gain, missing sources and suspicious pitch shifts. Test these naming conventions, accidentals, mixed sample rates and a file with no pitch. Move the generated instrument to a new project and render the same phrase offline.

**Level calibration.** Upright G0 and D1 measured −55.6 and −41.4 LUFS. Muted A♯2 and A4 measured −47.7 and −29.3. These whole-file readings include different tails. Use them to flag large differences before adjusting gains by ear. Upright G0 reached the +24 dB region ceiling in `std/kernels-src/src/sampler.rs:215`. I balanced the instrument by ear with region gains, an overall level and a quiet synthesized body. Offer a same-duration note audition across adjacent roots, preserving intended dynamics. Test silence, short transients, and gain bounds. Listen for a bass line that changes pitch without jumping forward.

### P1 • Let an agent hear and compare what it changed

**Observed limits.** `m2 listen --with --wav` made safe previews practical. `m2 listen` does not measure pitch, as noted in the bend build’s `docs/guide/code.md:211`. A LUFS or spectrum reading cannot confirm the shape of a bend. The host audio channel accepted early eight-bar excerpts, then failed on larger payloads. The fallback required short raw music2 renders, usually one bar. This is a listener transport limit. The engine exported both full songs normally. Range listens use preroll, so consult the exactness fields. For critical tails use `m2 render --from-bar` without a shortened preroll or listen to the full master.

**Do first.** Review existing `docs/designs/compare/design.md`, `compare-same` and `compare-timing` before adding anything. The production trial used raw previews on the bend build. Use the shared matching logic for the app and CLI when available. Keep raw originals, record applied gains, use the same musical boundaries for both sides, and keep blind identities out of filenames and listener reports until after voting. A gain-only change should become indistinguishable after matching. Test silence, very short excerpts, unequal tails, a note starting before the comparison and the tempo change at bar 37. Preserve original exports.

**Then address delivery.** Let an external agent request a sequence of bounded, lossless listening excerpts with exact start and end frames, sample rate, bar range and source version. Keep audio generation inside music2. Test consecutive excerpts against the same continuous native render for no missing or duplicated frames. Include a long reverb tail and a tempo change. The host still needs audio input. When it cannot hear, return the files and ask a listener a specific question. A report must distinguish measured, heard and unreviewed ranges.

**Optional diagnostic.** For a solo tonal lane, compare known pitch points with a native pitch estimate and report confidence. Test a steady tone, a bend, silence, noise and a chord. Abstain where pitch is ambiguous. This would help catch a bend that is absent or applied twice. It cannot decide whether the phrasing is good.

### P2 • Accept the recordings musicians already have

**Hard block for one source.** In a scratch empty project, `m2 import` rejected `AltoSax.NoVib.mf.C4B4.aiff` and suggested another app to convert it. I used original WAVs from another source. Reproduce with a small PCM AIFF fixture. The recorded source also groups pitches into one file. Decoding alone would still leave a mapping task.

**Two independent changes.** Review `core/runtime/src/decode.rs` and FMT-24 for native AIFF support. Specify supported PCM formats, sample rate, channel count and rejection behavior. Test known sample values, truncated chunks, corrupt lengths and unsupported encodings. Then look at #52 and #22 for non-destructive slice ends and fades. An offset sets the start. A loop end is not a one-shot stop. Test two consecutive tones in a single asset, boundaries at first and last frames, transposition, release, seek, undo and save/reopen. The first region must never play the second tone. This would remove the need to pre-cut a library elsewhere.

### P2 • Package the rhythm section for reuse

**Sound design cost.** The sweep and taps use independently shaped filtered noise. The tap adds three quiet resonances, the pedal a low sine. The bass body extends a pluck that otherwise dies quickly. Both instruments work with the present engine. The brush still has a relatively uniform texture. The narrower final bass image was achievable with the existing width control.

**Small experiment.** Build a new test kit from those primitives as a reusable instrument or example with explicit sweep, tap and pedal controls. Vary sweep pressure and duration independently of tempo. Try a second version with subtle bristle variation. Test repeatable seeded renders, overlap, long held sweeps, abrupt stop, project reload and portability across projects. Compare bars 1–4, 21–24 and 37–40. Ask whether the brush follows the band and whether the bass support becomes an audible synth note. Get a listener’s preference before expanding a factory library. Keep third-party assets and attribution separate from code review.

## Acceptance for the next production trial

1. Start with a clean project and documented sources. Build the five playable parts without an external audio editor, pre-rendered performances or manual file surgery.
2. Make one connected note louder and one accented note softer without swapping their attack. Move a phrase with its expression, then undo it.
3. Reopen a copy on a second compatible install. Confirm the intended tracks are playing and explicitly flag any unsupported features on an incompatible build.
4. Ask a listener for a level-matched choice on the pickup, the alto, the high trumpet, the duet and the ending. Allow “no preference.” Record the reason and reveal identities afterward. Keep only changes that solve a stated problem.
5. Keep timings for sound discovery, mapping, score entry, editing and listening separately. That will show whether the next investment belongs in the instrument library, the editor or the listening workflow.
