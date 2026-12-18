# Handoff for music2 WAV previews and agent listening

**In short**

- Phases 1–3 are implemented on `codex/listen-wav`. They were reviewed and verified on 2026-12-18 (see [Second review](#second-review-2026-12-18)). `ci/check.sh --pr` passed. Publication is the owner's call.
- **GPT-6.3 Astra can listen to raw WAV files in an audio-capable Codex session.** This was tested with music2's unmodified 24-bit stereo previews. The agent must pass the file bytes through an audio-capable tool. A path or plain text alone won't deliver the sound.
- Keep it entirely agent-driven. No MCP, AI inside music2, automatic playback or uploads. The owner assigned this directly and authorized pushing this branch for handoff. No issue or pull request was requested.

## Where to resume

From a fresh directory on the other computer, run

```sh
git clone --branch codex/listen-wav https://github.com/BreadBowlAI/music2-daw.git
cd music2-daw
git status --short --branch
git log --oneline 9d7074a1..HEAD
git diff --stat 9d7074a1..HEAD
git diff --check 9d7074a1..HEAD
```

The isolated worktree started from freshly fetched `origin/main` at `9d7074a1` (0.6.0). Commit `fb2954a6` added [the design](docs/designs/agents/wav.md) and [the contract](docs/architecture.md#agents) before implementation. Read AGENT-7, 25, 32, 33, 35 and 46. Keep that history intact. Use a separate checkout if you already have changes on another branch.

Follow [AGENTS.md](AGENTS.md). Read [goals](docs/goals.md), [taste](docs/designs/step8/taste.md), [gaps](docs/gaps.md) and the project-wide [HANDOFF.md](HANDOFF.md). The owner chose to treat this request as the assignment. Write a failing test first for any further fixes. Never weaken a test, edit lockfiles or hand-edit WASM.

## What was requested and built

**Phase 1.** Teach agents to use their own audio or image tools and retain numerical analysis as the fallback. The skill, new song and game instruction templates, guide, README, repo overview and site copy were updated. The old universal claim that agents cannot hear was misleading. Check capabilities in each session. For older binaries, check `m2 listen --help` and use an existing WAV or a short `m2 render . ../short.wav --from-bar 1 --seconds 5` for the saved mix. Older installs cannot preview an unapplied edit this way. Existing users' song instructions are not rewritten automatically.

**Phase 2.** From a song folder, using fresh names outside it, the new CLI accepts

```sh
m2 listen . --bars 1-2 --wav ../mix.wav --png ../bands.png --json
m2 listen . --bars 1-2 --tracks kick,bass --wav ../pair.wav --json
```

The WAV is one stereo mix after the master, 24-bit PCM at the project's rate. `--tracks` solos the named tracks in that mix. It does not provide separate stems. `--as-heard` respects the musician's monitoring overlays. The same offline pass supplies audio, meters and image. JSON adds `wav.path`, `rate`, `bits`, `channels` and `frames` inside the wav object. Paths are as supplied, so resolve relative paths from the command's working directory. Plain output also names the files. WAV/FLAC input measurements reject `--wav`.

**Phase 3.** An edit is a checked, unapplied music2 transaction (Tx). It can be a file or stdin.

```sh
m2 listen . --bars 1-2 --with ../edit.json --wav ../try.wav --png ../after.png --json
```

The outputs are `../try.before.wav` and `../try.after.wav`, with metadata at `before.wav` and `after.wav` in JSON. There is no unsuffixed output. The existing `difference` stays intact. The one PNG shows the candidate. Compare corresponding bars at each revision's tempo and meter. Check each side's `seconds`, `exact` and `reproducible`. The same bars can last different lengths. The song, undo history and live playback stay unchanged.

**Scope boundaries.** Music2 is a local tool. The external agent decides when to request files, which files to ingest and whether to propose or apply an edit. No provider SDK, keys, MCP, polling daemon or streaming. Keep the musician in charge of playback, mute, solo, recording and the view. Existing `m2 focus` can inform the agent's choice of bars. Automatic selection previews, synchronized stem bundles and a broad musical evaluation benchmark were later phases and were not requested.

## How Astra actually received sound

Direct input was verified here in the Codex desktop session. We did not need to play the song through speakers, record system sound or transcribe anything. The model can receive the music itself. The host must support an audio result. Inspect the tools you actually have. Do not assume a universal `codex --audio` flag or that a shell command automatically attaches a file. In a host without audio input, open the PNG if possible and use JSON. Distinguish measured values, visual observations and what was actually heard.

- In this session the built-in JavaScript tool exposed `audio(dataUrl)` and `image(...)`. `audio("data:audio/wav;base64," + base64)` delivered a typed audio result. In a runtime that explicitly offers `nodeRepl.emitAudio`, an equivalent option is `await nodeRepl.emitAudio("data:audio/wav;base64," + bytes.toString("base64"))` with a Node Buffer. Use only a host's documented helpers. These are agent-side examples, never dependencies for music2.
- A single large shell result was truncated around 1 MiB in this environment, yielding “omitted audio”. The original 1,191,794-byte WAV worked once the complete bytes were delivered. No transcoding was required. Read the file directly if possible. Otherwise read short chunks aligned to three bytes before encoding, join inside the tool, verify length, then emit one audio result. Never paste the base64 into chat or an ordinary text result.
- A small blind check used the starter beat and three randomized versions. A single fader in each was reduced to −60 dB. The agent identified kick, hook and chords in order before reading the key. The hook change left the rounded overall loudness and true peak unchanged. This establishes that direct listening can add information. It does not establish performance on subtle production choices.
- For background, see [OpenAI audio understanding](https://developers.openai.com/api/docs/guides/audio-understanding), [Codex tool audio](https://github.com/openai/codex/pull/61394) and [Claude Code Read](https://code.claude.com/docs/en/tools-reference#read-tool-behavior). We verified PNG support in Claude Code documentation, not native WAV ingestion there. No separate API calls are needed for this feature.

Here is a reproducible example for a Codex JavaScript tool that exposes `tools.exec_command` and `audio`. Run the smoke test below first. Set the tool's working directory to the printed scratch directory for both shell calls. Run this JavaScript in the agent tool. Paths here are fixed trusted literals. Do not interpolate arbitrary filenames into shell commands.

```js
for (const side of ["before", "after"]) {
  const file = "./check." + side + ".wav"
  const size = await tools.exec_command({cmd: "wc -c < " + file})
  const bytes = Number(size.output)
  if (size.exit_code !== 0 || !(bytes > 0)) throw Error("Missing preview")
  const chunk = 393216
  let data = ""
  for (let i = 0; i < bytes; i += chunk) {
    const part = await tools.exec_command({
      cmd: "dd if=" + file + " bs=393216 count=1 skip=" + (i / chunk) +
           " 2>/dev/null | /usr/bin/base64",
      max_output_tokens: 250000
    })
    if (part.exit_code !== 0) throw Error("Could not read preview")
    data += part.output.replace(/\s/g, "")
  }
  if (data.length !== 4 * Math.ceil(bytes / 3)) throw Error("Truncated preview")
  text(side)
  audio("data:audio/wav;base64," + data)
}
```

## Implementation map

- [Command table](apps/m2/src/commands.rs) declares the usage, help and flag grammar. [CLI listener](apps/m2/src/listen.rs) also parses the words itself. Both were updated, including `SONG_FLAGS` for file inputs. Keep both in sync.
- In the CLI, `Claimed` checks canonical parent folders outside the song. The PNG is reserved first. WAVs are opened with exclusive creation, so a path collision or an existing file fails. Each file has a guard. New WAVs are kept only after both sides and any PNG succeed. The command writes directly into the reserved files, so wait for success before reading. This is cleanup on ordinary errors, not crash-atomic publication.
- CLI `measure` routes requests without WAVs through the existing listener. For WAVs it checks the RIFF size bound, interleaves finite samples into a fixed-size block, substitutes zero for invalid samples and writes with the existing buffered `m2_runtime::export::Out`. This gives export's 24-bit conversion. Meters still see original samples before clipping. No new dependency.
- [Editor listener](crates/editor/src/listen/hear.rs) exposes `hear_with_mix` via [listen.rs](crates/editor/src/listen.rs). The original `hear` delegates with a no-op callback. `feed` forwards only tap zero, only counted frames after latency correction. Earlier warm-up and later padding never enter the preview. The callback can return an error. This never touches live audio. The two-bar preroll rule still applies, so a range starting at bar 4 or later can omit earlier tails. Use normal export for exact delivery.
- [CLI integration tests](apps/m2/tests/listen.rs) cover exact bytes and duration starting at bar 2, PNG alongside WAV, track isolation versus solo, both sides of a tempo change versus independent exports, song preservation, text paths, collisions, error cleanup and file inputs. [Instruction tests](apps/m2/tests/docs.rs) cover the skill and all three templates.
- [Agent skill](skills/music2/SKILL.md), [song template](templates/song-agents.md), [game song template](templates/game-song-agents.md), [game block](templates/game-agents.md), [listening guide](docs/guide/listening.md) and [agent guide](docs/guide/for-agents.md) are the main instructions. The generated [command reference](docs/guide/commands.md) comes from `ci/guide.sh gen`. Review `git diff 9d7074a1..HEAD` for related copy edits in other files.

## Verification so far

| Check | Result |
|---|---|
| Test-first evidence | Three preview tests and one instruction test failed before the feature existed. All four subsequently passed. |
| Rust CLI | 22 unit, 13 flag and 22 listener tests passed. The listener suite took about six minutes because tests serialize. |
| Instructions | The game block initially exceeded its limit. After shortening it, 9 agent and 11 docs tests passed. The song template has an 80-line cap and the game block must fit 8,192 bytes including markers. |
| Skill | All four checks passed after shortening the skill to leave room for the test fixture. Keep the audio helper guidance. |
| Editor | 16 listening tests passed. |
| Other checks | Formatting and Clippy on m2 and m2-editor passed. The command guide was regenerated and the 41-page guide passed before the last example path edits. |
| Smoke test | Both WAVs and the PNG reached the agent. Each WAV had 92,903 frames at 48 kHz. The keys changed from −23.3 to −53.3 LUFS as heard. The source hash stayed unchanged. |

## Second review (2026-12-18)

Done by Claude Code (Opus 5.5) on the Linux server (Ubuntu 24.04, 32 threads), at `93d5b2fd`. No code changed.

| Step | Result |
|---|---|
| Review of the diff | **Output paths:** the parent is canonicalized and refused inside the song. WAVs use `create_new`, so an existing file or a dangling link is refused and left as it was. A failed claim builds no guard, so it never deletes a file it didn't make. **Pairs:** the guards remove both sides on any error, including the second claim failing. **Alignment:** only tap 0 (`TapAt::Out`, the mix after the master) and only the counted `first..end` span reach the writer. Slices never exceed `BLOCK`. No problem found |
| Targeted checks | `cargo fmt --check`. `node --test ci/skill-test.mjs`: 4 passed. m2: 22 unit, 9 agents, 11 docs, 13 flags and 22 listen tests passed. m2-editor `listen::`: 16 passed. Clippy on m2 and m2-editor passed. `ci/guide.sh check`: 41 pages, every link good |
| Smoke test (above) | The same as before: 92,903 frames a side at 48 kHz, keys −23.3 → −53.3 LUFS as heard, `exact` true, the song's hash unchanged, no unsuffixed WAV |
| The instructions, run as written from a song folder | `--wav ../mix.wav --png ../bands.png --json`, `--tracks kick,bass --wav ../pair.wav`, the words form (`preview   ../words.wav`), an existing WAV refused, the `m2 render … --from-bar 1 --seconds 5` fallback, `m2 listen --help` and `m2 docs listening` ("Preview a change"): all as documented. `m2 focus .` answers only while the app has the song open, as the guide says |
| `ci/check.sh --pr` | **PASS; 1 passed only on a retry**: `web-load-web` ("a freed sound … its Worker ended (2, …)"), the known flake in HANDOFF.md's table (`web-load`). This branch changes no web code. Plugins ran (the builds `ci/plugins.sha256` records) |
| Listening | **Not heard in this session.** Claude Code's Read tool showed `check.png`, but refused `check.before.wav` as a binary file. This host gave no audio input, so this review used the picture and the measurements. Hearing music2's WAVs directly stays verified for the Codex session above only |

Small things, not fixed (no test asks for them):
- The refusal of an existing WAV reads "…can't be written, so nothing was rendered. Give a new file name.: File exists (os error 17)". The `.:` comes from the context ending in a full stop.
- An existing `--png` path that is a link into the song is still followed. That predates this branch (AGENT-25); `--wav` refuses any existing path.

## Next steps

1. The owner decides whether to open a pull request from `codex/listen-wav`. Before merging, delete this file or fold what's useful into `HANDOFF.md`: it sits at the repo root, so a change to it runs the whole PR tier (`ci/docs-only.sh`).
2. Optionally, hear both previews in a host with audio input, as described above. Say which evidence was used.

## Test environment and commands

Use a scratch HOME for anything that runs music2. Keep the real Cargo and rustup directories. Never read or write the user's real `~/.music2` or `~/Music`. Never open the desktop UI on a real screen. Use `--locked`. Run these from the checkout root. The subshell keeps Git's normal HOME intact. Install the project tools as described in [AGENTS.md](AGENTS.md) if needed. Use `(cd web && npm ci && npm run build)` for web dependencies. If the command table changes, regenerate the command guide with `ci/guide.sh gen` in the test environment.

```sh
node --test ci/skill-test.mjs
scratch=$(mktemp -d)
echo "$scratch"
(
  set -e
  export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
  export M2_TOOLS="${M2_TOOLS:-$HOME/.cache/m2-tools}"
  export HOME="$scratch/home" M2_AUDIO=none M2_MIDI=none M2_REGISTRY=none
  export CARGO_TARGET_DIR="$PWD/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
  mkdir -p "$HOME"
  cargo fmt --all -- --check
  cargo build --locked -p m2-plugins --bin m2-plugin-host
  cargo build --locked -p m2
  cargo test --locked -p m2 --bin m2 --test docs --test agents --test flags --test listen --no-fail-fast
  cargo test --locked -p m2-editor --lib listen::
  cargo clippy --locked -p m2 -p m2-editor --all-targets -- -D warnings
  ci/guide.sh check
)
```

Some macOS tests need permission to bind a local test socket and lower their priority. Use the normal approval mechanism when necessary.

## Reproduce the before and after example

Run this from the checkout root after building. It creates a fresh demo and constructs a transaction using the actual source hash and byte offsets. It depends on the first-song example at this revision containing `db(-5)`. The transaction lowers the keys by 30 dB. Inspect the JSON and confirm that the song hash did not change.

```sh
(
set -e
scratch=$(mktemp -d)
echo "$scratch"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export HOME="$scratch/home" M2_AUDIO=none M2_MIDI=none M2_REGISTRY=none
mkdir -p "$HOME"
bin="$PWD/target/debug/m2"
"$bin" new "$scratch/demo" --example first-song
cd "$scratch"
python3 - <<'PY'
from pathlib import Path
import hashlib,json
s=Path("demo/song.ts").read_bytes()
old=b'db(-5)'
start=s.index(old)+3
tx={"id":"quieter-keys","base":{"song.ts":"sha256:"+hashlib.sha256(s).hexdigest()},"ops":[{"op":"text_edit","file":"song.ts","edits":[{"start":start,"end":start+2,"expected":"-5","text":"-35"}]}],"expect":{"confined":{"ranges":{"song.ts":[[start,start+2]]}}}}
Path("quieter.json").write_text(json.dumps(tx))
PY
"$bin" listen demo --bars 1 --with - --wav check.wav --png check.png --json < quieter.json > demo.json
python3 - <<'PY'
import json,hashlib,os
from pathlib import Path
v=json.load(open("demo.json"))
assert json.load(open("quieter.json"))['base']['song.ts']=='sha256:'+hashlib.sha256(Path('demo/song.ts').read_bytes()).hexdigest()
for side in ['before','after']:
 a=v[side]["wav"]
 print(side,a,v[side]['tracks']['keys']['heard']['lufs'])
 assert a['path']==f"check.{side}.wav" and os.path.getsize(a['path'])==68+6*a['frames']
assert not Path('check.wav').exists()
print(v['png']['path'],v['priority'])
PY
)
```

When reporting back, distinguish the WAVs music2 generated, the audio the agent successfully ingested, and the musician's judgment. The useful outcome is that an agent can inspect the same bars before and after a proposed change while the musician's project stays untouched.
