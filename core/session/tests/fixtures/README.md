# Editing fixtures

`first-song` is the example project as of commit `283af19`, before its controls
were changed while exercising the canvas, converted to format 1 (`data/`, track
keys) by the step 4 conversion script. Editing tests depend on its original
written numbers, comments, units, note pitches, and tempo. Each test copies this
fixture to its own temporary directory before making changes.

Keep these inputs stable when adjusting the example song. The complete project,
including its `data/` folder, is stored here so demo edits cannot silently change
the test's starting state. Update the fixture only when intentionally changing the
behavior covered by its assertions.

`sidechain/env` and `sidechain/follow` are gate 8's ducking fixtures (8b.4): a kick
on every beat, a bass drone ducked to it, and std's mixer. In `env` the duck reads
the kick's envelope, a control export the kick track makes (`kick.env`); in `follow`
it reads `follow(kick.out)`, written in `song.ts`, whose input is a sidechain input.
`core/play/tests/mute.rs` edits their `song.ts` by exact text: keep the
`track("kick", { name: "Kick" }`, `mixer({ kick: kick.out, bass:` and sidechain
expressions as written, or update the test with them.

`buses` is first-song's tracks and data with three buses (RENDER-34): a drum group the
kick and hats go to, a shared reverb and a shared delay, which sends on to the reverb;
the keys send to the delay before their fader. `core/play/tests/bit_identity.rs` renders
it on several thread counts, and puts a latent probe on its delay bus
(`a_latent_plugin_on_a_bus_stays_aligned`): keep the `echo` bus, the `keys` track and
their keys, or update the tests with them.

`packs/tiny` is the pack `@test/tiny` (PACK-1 to PACK-12): Tiny keys (std's synth pluck),
Tiny sampler (std's Sampler playing the pack's own `samples/pluck.wav` through
`file(import.meta, …)`), Tiny crunch (std's drive) and one sound, Dark. `packs/song-path`
uses it from its folder (`{ path = "../tiny" }`), and `packs/song-store` from the store, with
a `music2.lock` that pins its hash: any change to the pack's files changes that hash, and
`a_song_builds_with_a_locked_pack_from_the_store` says the lock to write.

`packs/recorded` is the pack `@test/recorded` (WEB-54): one data instrument, Recorded keys
(`instruments/keys.toml`), the made-up instrument of `sampler-regions` with its five recordings in the
pack, three of them FLAC (`soft-1.wav` and `soft-2.flac` the two takes, `hard.flac`, `release.wav` the
release sound, `pad.flac` the loop), made from `sampler-regions/assets` by `make-pack-sampler.py`.
`pack-sampler` plays `sampler-regions`' notes on it, from its folder (`{ path = "../packs/recorded" }`):
it is one of the renders of `e2e/renders.sha256`, and so of the web suites, where its bundle holds the
pack's recordings. It renders the very bits of `sampler-regions`: a FLAC gives the WAV's numbers (FMT-24).
`e2e/baseline.sh`, `core/web/bundles.sh` and `core/session/tests/bytes/mod.rs` copy the pack with it:
keep it beside, at that path.

`packs/recorded` also holds Long keys (`instruments/long.toml`, WEB-55): three long made-up tones,
`long-low.wav` (1.2 s), `long-high.flac` (1.5 s, looped while a key is held) and `long-top.flac`, for
keys no note plays, made by `make-pack-sampler.py`. `pack-cut` plays short notes on it, and one held
high note that loops: its web bundle keeps the first part of the WAV (to a sample frame) and of the
looped FLAC (to a FLAC frame), and leaves the top keys' FLAC out, its header alone. It is one of the
renders of `e2e/renders.sha256`, so the web suites play the cut bundle to the app's bits (WEB-56), and
`apps/m2/tests/export.rs` holds the export's cut to WEB-55's reach and proves it: a copy of the pack
silenced past each cut renders the same file.

`layers` is a song for game values (GAME-1 to GAME-6): a pad whose filter opens, and a drum
layer that comes in, as the game value `danger` rises, each track reading it from its own call,
`value("danger", 0, { range: [0, 1] })`. `core/play/tests/values.rs` edits that text in both
tracks' files, and its glide's bits are `e2e/values.sha256`'s, which the browser suite
`web-values` holds a page to: keep the tracks, their notes and that call as written, or record the
glide again.

`bank` is a sound bank (GAME-21, GAME-22): a game's sound effects, one track each, built from
std, `@m2/synths` and `@m2/drums`. `jump` is two square blips with more than 8 silent blocks
between them, `coin` a pluck with two clips (two takes), and `hit` a kick under a noise burst,
its note a quarter beat into its clip; the mixer turns the coin down 6 dB, which its takes hear
(`core/play/tests/takes.rs` changes that `db(-6)` by its text).
`core/play/tests/takes.rs` and the browser suite `web-sfx` (each take against `m2 bounce` of
its clip alone) read its tracks, clip ids and notes, and `web-sfx-bake` builds a bank of 12
from its three tracks' files, replacing `track("jump", { name: "Jump" }` and the like: keep
them as written, or update the tests with them.

`parts` is a song for music that follows a game (GAME-10 to GAME-15): three parts by its markers
(`layout.json`: explore at 0, fight at 8, boss at 16, at 70 BPM so every beat and bar line falls
inside a block), a blip on every beat, chords through the fight and the boss, and two stinger
tracks (`stinger("win", …)`), whose clips play only as stingers: `win`, one take at beat 0, and
`lose`, three takes, one clip each. `core/play/tests/parts.rs`
edits `track("beat", { name: "Beat" }`, `track("pad", { name: "Pad" }` and `stinger("win"` by exact
text, and its scenarios' bits are `e2e/parts.sha256`'s, which the browser suite `web-parts` holds a
page to: keep the tracks, their notes, the markers and the tempo as written, or record them again.
