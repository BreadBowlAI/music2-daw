# Web game audio: the landscape (research for the music2-for-games design note)

Researched 2026-12-07. Web sources only. Every fact has a link. "Unknown" means I looked and found no good source. "One source" means only one place says it.

## In short

1. **Nobody gives web games adaptive music today.** Howler.js leads (1.50 M npm downloads a week) but its last release was 2.2.4 in September 2023. Tone.js (413 k a week, 77 KB gzipped) is the music library. Neither has stems, quantised transitions or stingers. Only FMOD's commercial HTML5 build and Godot 4.3's engine-bound `AudioStreamInteractive` do; Wwise on the web is still experimental. That gap is music2's opening.
2. **A small set of primitives covers most indie needs.** You need: clips on a bar/beat grid, layers whose gain follows a parameter, and a transition table (from, to, when: now/beat/bar/cue/end, where: start or same position, a fade, an optional bridge clip). Add stingers quantised to beat or bar, parameters with curves, buses with ducking and snapshots, and beat/bar callbacks. Godot 4.3 shipped the core of this set in 2024, and FMOD and Wwise are supersets of it.
3. **three.js accepts any AudioNode.** Call `THREE.AudioContext.setContext(ctx)` before `new THREE.AudioListener()`. Then `positionalAudio.setNodeSource(node)` wires `node → PannerNode → gain → listener`. three sets HRTF panning. All nodes must share one AudioContext, and a PannerNode takes mono or stereo only. So use one AudioWorkletNode output per emitter, each through its own GainNode.
4. **Cross-origin isolation is missing where many games live, so the no-SharedArrayBuffer path must be the default.** Discord Activities cannot enable it (Discord maintainer, May 2024). itch.io's opt-in uses COEP `credentialless`, which Safari lacks, so Safari players get a separate window. GitHub Pages cannot set headers. Poki and CrazyGames do not document it. Godot hit the same wall and made single-threaded web export its answer in 4.3 (August 2024).
5. **Never tie audio to the main thread or the frame rate.** Godot's single-threaded web build garbled audio because mixing ran per frame. Main-thread timers drift by tens of milliseconds under rendering and GC. Tone.js defaults to a 100 ms look-ahead to hide that. music2's Worker plus AudioWorklet design is the right shape.
6. **The latency budget is small and per-browser.** The render quantum is 128 frames (2.67 ms at 48 kHz). Chrome's "interactive" setting uses the hardware buffer: at least 256 frames on macOS, Windows' default 10 ms, and the device's buffer on Android (raised to a multiple of 128 frames when smaller, capped at 512). WebKit asks for 128-frame buffers while Web Audio plays. Firefox has not implemented `latencyHint` yet. One measurement put AirPods at 178 ms. Research puts the limit for touch-to-sound feedback at 20–70 ms, and musicians notice 10–20 ms. Keep music2's own added latency for sound effects near 20 ms. Jitter matters as much as the mean.
7. **iOS Safari causes most audio bugs in every library.** Unlock on `touchend`, `click` or `keydown`: `touchstart` does not count. The silent switch mutes Web Audio unless `navigator.audioSession.type = "playback"` (iOS 17 per WebKit; Safari 16.4 per MDN). The context goes `"interrupted"` after calls or backgrounding, and resume has had bugs for years. The library must own this lifecycle.
8. **Render at the device's sample rate, and keep wasm memory small on iOS.** The spec says browsers must resample a forced `sampleRate`, possibly adding a lot of latency. WebKit has many distortion bugs with forced 44.1 kHz. Shared `WebAssembly.Memory` with a 2 GB maximum failed with out-of-memory on iOS 16.2 and 16.4, and Godot found a 256 MB maximum worked.
9. **Agents learn from docs that ship with the library, and today they get little about audio.** Phaser 4.2.1 ships 28 agent skills (`SKILL.md` files) in its npm package, including `audio-and-sound`. three.js' `llms.txt` says nothing about audio. The default agents fall back on is one-oscillator beeps: on 3 December 2026 a Claude Code–written issue rated exactly that "major" in a web game whose whole audio was one `tone()` function.
10. **Portals push small downloads, and audio is a big share of them.** Poki: at most 5 MB initial and 8 MB in total. CrazyGames: at most 50 MB initial, 20 MB for its mobile homepage. GameSnacks: under 15 MiB, aiming for 5 MiB. Estimates put audio at 15–43% of a web game's size. Rendering from notes saves most of that. But players accept synthesised sound as a retro style (PICO-8, js13k, sfxr), not as realism. Good evidence on "cheap" or "fake" complaints is thin and anecdotal.

---

## 1. Web game audio libraries today

npm downloads are for the week 2026-11-30 to 2026-12-06 ([npm downloads API](https://api.npmjs.org/downloads/point/last-week/howler,tone,zzfx,jsfxr,three,phaser,playcanvas,babylonjs)). Sizes are min+gzip from [bundlephobia](https://bundlephobia.com/package/howler@2.2.4) unless marked "measured". "Measured" means I gzipped (level 9) the published minified file from jsDelivr.

### Summary table

| Library (version) | SFX API | Adaptive music | Size (min+gz) | Licence | npm/week |
|---|---|---|---|---|---|
| Howler.js 2.2.4 | sprites, `rate` 0.5–4, volume, loop, fade, seek; spatial plugin (`pos`, `orientation`, `pannerAttr`, `stereo`) | No | 9.7 KB (README: "as light as 7kb gzipped") | MIT | 1,502,406 |
| Tone.js 15.1.22 (`next`: 15.5.79) | `Player`/`Players`/`Sampler`, `playbackRate`, volume in dB, loop points, `Panner3D` | No primitives; a Transport with quantised times (`"@1m"`) | 76.6 KB | MIT | 413,174 |
| ZzFX 1.4.0 | `zzfx(...21 params)` renders a buffer and plays it; `playSamples(volume, rate, pan, loop)` | No | 1.3 KB; ZzFXMicro 0.86 KB (measured) | MIT | 16,342 |
| ZzFXM (master, 2023) | song arrays rendered to buffers | No (renders whole songs) | 0.46 KB player (measured), plus ZzFX | MIT | not on npm |
| jsfxr 1.4.1 | `sfxr.generate(preset)`, `play`, `toAudio`, `toBuffer`, `toWave` | No | 6.3 KB | Unlicense | 3,795 |
| Strudel (`@strudel/web` 1.4.0) | live-coded patterns | Patterns, not game transitions | 180 KB | AGPL-3.0-or-later | 28,432 |
| Phaser 4.2.1 sound | `this.sound.add/play`, volume, rate, detune, loop, delay, pan, markers, audio sprites, spatial (`source`) | No | part of the engine | MIT | 807,342 |
| Babylon.js 9.38.1 Audio Engine V2 | `CreateSoundAsync`, volume, `playbackRate`, `pitch` (cents), loop points, `maxInstances`, buses, spatial | No | part of the engine | Apache-2.0 | 454,841 (`@babylonjs/core`) |
| PlayCanvas 2.24.3 sound | `SoundComponent` slots: volume, pitch, loop, overlap, start/duration; positional | No | part of the engine | MIT | 204,356 |
| three.js r187 audio | `Audio`, `PositionalAudio`, `AudioListener` (see section 3) | No | part of three | MIT | 42,105,880 |
| @pixi/sound 6.1.0 | playback with filters | No | 11.0 KB | MIT | 49,747 |

### Howler.js

- **API.** Sprites, "full control for fading, rate, seek, volume". `rate()` runs from 0.5 to 4.0. The spatial plugin adds `stereo`, `pos`, `orientation` and `pannerAttr`. `autoUnlock` plays an empty buffer on the first `touchend` ([README](https://github.com/goldfire/howler.js)).
- **Maintenance.** The last release was v2.2.4 on 2023-09-19. The last commit was a README edit on 2025-11-23. There are 364 open issues and 55 open pull requests. Discussion #1594, "Update on updates to howler", dates from 2022-04-29 ([commits](https://github.com/goldfire/howler.js/commits), [#1594](https://github.com/goldfire/howler.js/discussions/1594)).
- **Most-upvoted complaints** ([issue search by reactions](https://github.com/goldfire/howler.js/issues?q=is%3Aissue+sort%3Areactions-%2B1-desc)):
  - "HTML5 Audio pool exhausted" ([#1110](https://github.com/goldfire/howler.js/issues/1110), 2018).
  - Starting the context under Chrome's autoplay rules ([#1105](https://github.com/goldfire/howler.js/issues/1105), [#939](https://github.com/goldfire/howler.js/issues/939)).
  - An iOS error when Siri is active ([#1559](https://github.com/goldfire/howler.js/issues/1559), 2022).
  - Streams buffering forever on iOS 17.4 ([#1711](https://github.com/goldfire/howler.js/issues/1711), 2024).
  - A Chrome memory leak when loading and unloading sounds ([#1365](https://github.com/goldfire/howler.js/issues/1365)).
  - No ESM build ([#1367](https://github.com/goldfire/howler.js/issues/1367)).
  - No pitch shift without changing speed ([#802](https://github.com/goldfire/howler.js/issues/802)).
  - No "cheap sound" complaints: Howler plays files, so its sound is only as good as the files.

### Tone.js

- **Versions.** npm `latest` is 15.1.22 (2025-04-27). `next` is 15.5.79 (2026-12-05). The repo is active: last push 2026-12-05, 15,025 stars, 56 open issues ([npm](https://www.npmjs.com/package/tone), [repo](https://github.com/Tonejs/Tone.js)).
- **Scheduling.** By default it uses `lookAhead: 0.1`, `updateInterval: 0.05`, `clockSource: "worker"` and `latencyHint: "interactive"` ([Context.js source, 15.1.22](https://cdn.jsdelivr.net/npm/tone@15.1.22/build/esm/core/context/Context.js)). The docs say `lookAhead` "can be set to 0 to get the lowest latency", and `Tone.now()` is "the current audio context time plus a short lookAhead" ([Context.d.ts](https://cdn.jsdelivr.net/npm/tone@15.1.22/build/esm/core/context/Context.d.ts)). The ticker runs in a Web Worker, but event callbacks run on the main thread. Time strings can be quantised with `@` to the next subdivision ([Time.js](https://cdn.jsdelivr.net/npm/tone@15.1.22/build/esm/core/type/Time.js)).
- **Complaints:**
  - Including the library alone triggered "The AudioContext was not allowed to start" ([#443](https://github.com/Tonejs/Tone.js/issues/443)).
  - Module side-effect warnings ([#1102](https://github.com/Tonejs/Tone.js/issues/1102)).
  - "Tone.js stops playing if too many events are scheduled (Context.clearTimeout is a performance hog)" ([#1168](https://github.com/Tonejs/Tone.js/issues/1168), 2023).
  - Offline render stops after N renders on iOS ([#871](https://github.com/Tonejs/Tone.js/issues/871)).
  - Size: the bundle is 76.6 KB gzipped, including its `standardized-audio-context` dependency ([bundlephobia](https://bundlephobia.com/package/tone@15.1.22)).
- **Sound quality.** Tone's `Synth` is one oscillator through an amplitude envelope ([docs](https://tonejs.github.io/docs/14.7.58/Synth)). For real instruments the docs point to `Sampler` with recorded files. I found no issue thread about "cheap" sound.

### ZzFX, ZzFXM, jsfxr (the sfxr family)

- **ZzFX** is "Less than 1 kilobyte when compressed" ([README](https://github.com/KilledByAPixel/ZzFX)).
  - It has 21 parameters: volume, randomness, frequency, attack, sustain, release, shape, shapeCurve, slide, deltaSlide, pitchJump, pitchJumpTime, repeatTime, noise, modulation, bitCrush, delay, sustainVolume, decay, tremolo, filter ([ZzFX.js 1.4.0](https://cdn.jsdelivr.net/npm/zzfx@1.4.0/ZzFX.js)).
  - Each call builds a new buffer and a new source node. The sample rate is hard-coded at 44,100. The full build's `playSamples` adds volume, rate, pan and loop. Micro has no pan.
  - The README lists about 67 games that use it. Version 1.4.0 was published 2026-10-01.
- **ZzFXM** is "a super small music generator for use in size-limited JavaScript productions". A song is instruments plus patterns plus a sequence, "loosely based on the MOD format". `zzfxM` renders sample arrays and `zzfxP` plays them as an `AudioBufferSourceNode` ([README](https://github.com/keithclark/ZzFXM)). Its limits: note periods 1–36, and attack, sustain and release capped at 3 s. The last push was 2023-12-25.
- **jsfxr** offers presets `pickupCoin`, `laserShoot`, `explosion`, `powerUp`, `hitHurt`, `jump`, `blipSelect`, `synth`, `tone`, `click` and `random`. It works at 44,100 Hz with 8-bit samples by default and is licensed under the Unlicense ([README](https://github.com/chr15m/jsfxr)).
- **What developers say.** People praise the retro sound and like generating variations ("generate 10 sounds with subtle variations"). Lineage: sfxr was a win32 app (about 2007), then as3sfxr (about 2010), then the JS port (about 2011). PuzzleScript embeds an sfxr rewrite ([HN thread](https://hn.svelte.dev/item/44721932)). Nobody claims it sounds realistic. The sound is a style.

### Strudel

- A JavaScript port of TidalCycles for live coding. The GitHub repo is archived ("MOVED TO CODEBERG", mid-June 2025). Development continues at [codeberg.org/uzu/strudel](https://codeberg.org/uzu/strudel) ([archived repo](https://github.com/tidalcycles/strudel)).
- The licence is AGPL-3.0-or-later ([npm metadata](https://www.npmjs.com/package/@strudel/web)). That is a real barrier for closed-source games. `@strudel/web` 1.4.0 (2026-12-04) is 180 KB gzipped.
- It is built for patterns and live coding, not for game events. I could not read the `@strudel/web` README: Codeberg served bot-blocking text. So the exact embedding API is unverified here.

### Phaser

- **Versions.** Phaser v4.0.0 is dated 10 April 2026 ([v4 changelog](https://raw.githubusercontent.com/phaserjs/phaser/HEAD/changelog/v4/4.0/CHANGELOG-v4.0.0.md)). npm `latest` is 4.2.1.
- **Sound config.** `SoundConfig` has `mute`, `volume`, `rate`, `detune` (cents), `seek`, `loop`, `delay`, `pan` and `source` (spatial) ([SoundConfig.js](https://cdn.jsdelivr.net/npm/phaser@4.2.1/src/sound/typedefs/SoundConfig.js)).
- **Spatial.** Since 3.60 it uses a `PannerNode`, defaulting to `panningModel 'equalpower'` and `distanceModel 'inverse'`. `follow` tracks a game object ([SpatialSoundConfig.js](https://cdn.jsdelivr.net/npm/phaser@4.2.1/src/sound/typedefs/SpatialSoundConfig.js), [3.60 changelog](https://unpkg.com/phaser@4.2.1/changelog/v3/3.60/SpatialSound.md)).
- **Backends.** It picks a Web Audio, HTML5 or "no audio" manager. The game config's `audio: { context }` reuses an existing AudioContext ([bundled skill](https://unpkg.com/phaser@4.2.1/skills/audio-and-sound/SKILL.md)).
- **Agent docs.** The npm package ships 36 files under `/skills/` (28 `SKILL.md` files plus references), including `audio-and-sound/SKILL.md` ([jsDelivr file list](https://data.jsdelivr.com/v1/packages/npm/phaser@4.2.1?structure=flat)).
- **Most-discussed audio issues** are nearly all iOS and focus problems:
  - "Web Audio does not work on iOS Safari" ([#5685](https://github.com/phaserjs/phaser/issues/5685)).
  - Audio doesn't resume after switching tabs ([#4790](https://github.com/phaserjs/phaser/issues/4790)).
  - iOS 17.5.1 stops sounds after a focus change ([#6829](https://github.com/phaserjs/phaser/issues/6829), 2024).
  - "Sound stops when clicking outside the iframe" ([#6168](https://github.com/phaserjs/phaser/issues/6168)).
  - "web audio memory leak" ([#5224](https://github.com/phaserjs/phaser/issues/5224)).

### Babylon.js

- **New engine.** Babylon.js 8.0 (2025-03-27) replaced the old audio engine with Audio Engine V2. The old one is off by default ([announcement](https://blogs.windows.com/windowsdeveloper/2025/03/27/announcing-babylon-js-8-0/), [audio post, 2025-03-31](https://blogs.windows.com/windowsdeveloper/2025/03/31/part-2-babylon-js-8-0-audio-gaussian-splat-and-physics-updates/)).
- **API in 9.38.1** ([audioEngineV2.d.ts](https://cdn.jsdelivr.net/npm/@babylonjs/core@9.38.1/AudioV2/abstractAudio/audioEngineV2.d.ts)):
  - Creation: `CreateAudioEngineAsync`, `CreateSoundAsync`, `CreateStreamingSoundAsync`, `CreateAudioBusAsync`, `unlockAsync()`.
  - **`CreateSoundSourceAsync(name, source: AudioNode)`**, which accepts an external AudioNode. This is a direct hook for music2.
  - `StaticSound` has `pitch` in cents, `playbackRate`, `loopStart`/`loopEnd`, and `maxInstances` (default `Infinity`) ([staticSound.d.ts](https://cdn.jsdelivr.net/npm/@babylonjs/core@9.38.1/AudioV2/abstractAudio/staticSound.d.ts)).
- **A defaults mismatch.** The code's spatial defaults are `distanceModel: "linear"` and `panningModel: "equalpower"`, but the doc comment says "Defaults to inverse" ([abstractSpatialAudio.js](https://cdn.jsdelivr.net/npm/@babylonjs/core@9.38.1/AudioV2/abstractAudio/subProperties/abstractSpatialAudio.js)).
- **Complaints** are about the V2 migration and thin docs:
  - Quick `setVolume` calls threw errors until old ramps were cancelled ([forum](https://forum.babylonjs.com/t/how-to-override-current-audio-ramp-in-audio-engine-v2/60591)).
  - Several spatial `StaticSound`s playing at once misbehaved ([forum](https://forum.babylonjs.com/t/v2-audioengine-not-working-with-multiple-spatial-staticsound/62482)).
  - Older ones: "Audio does not unlock on iOS" ([#8115](https://github.com/BabylonJS/Babylon.js/issues/8115)) and "Audio not working on AVP in immersive mode" ([#14927](https://github.com/BabylonJS/Babylon.js/issues/14927), 2024).

### PlayCanvas

- **Slots.** `SoundComponent` holds slots. A slot has volume, pitch (must be > 0.01), loop, `overlap`, `startTime`/`duration` and `autoPlay`.
- **Positional.** Positional sound defaults to `DISTANCE_LINEAR` and also exposes `refDistance`, `maxDistance` and `rollOffFactor` ([component.d.ts](https://cdn.jsdelivr.net/npm/playcanvas@2.24.3/build/playcanvas/src/framework/components/sound/component.d.ts)).
- **Custom nodes.** `slot.setExternalNodes(firstNode, lastNode?)` inserts your own Web Audio chain into a slot ([slot.d.ts](https://cdn.jsdelivr.net/npm/playcanvas@2.24.3/build/playcanvas/src/framework/components/sound/slot.d.ts)). I found no documented way to make an arbitrary AudioNode the *source* of a slot.
- **Complaints:**
  - Safari positional sound "distorted and deafening" ([#2866](https://github.com/playcanvas/engine/issues/2866), 2021). Commenters traced it to WebKit and reported it fixed in Safari 15.2 (January 2022). PlayCanvas debated warning every iOS user ([#3435](https://github.com/playcanvas/engine/issues/3435)).
  - iOS 15 sound not resuming after sleep ([#3977](https://github.com/playcanvas/engine/issues/3977)).
  - Oculus Browser decode errors ([#3511](https://github.com/playcanvas/engine/issues/3511)).

### Newer things worth knowing (2024–2026)

- **FMOD HTML5.**
  - Uses `FMOD_OUTPUTTYPE_AUDIOWORKLET` automatically where `AudioWorkletNode` exists. Otherwise it falls back to `ScriptProcessorNode`, "which is now deprecated".
  - The plain wasm build has no threads, and you "must call System::update regularly". The pthread build (`fmodP`) needs SharedArrayBuffer and "cross origin isolation".
  - It mixes at 48 kHz by default. For stutter it advises `setDSPBufferSize(2048, 2)`; the default is 4 × 1024.
  - Memory starts at 16 MB and may grow to 2 GB ([FMOD 2.03 HTML5 page](https://d1s9dnlmdewoh1.cloudfront.net/2.03/api/platforms-html5.html)).
  - It is commercial middleware.
- **Wwise on the web** is experimental. An Audiokinetic staff answer said Web Audio is supported "in some capacity, but not intended for production yet" ([Q&A](https://www.audiokinetic.com/qa/3074/webgl-html5-using-unity-wwise)). A third-party [wwise.js](https://www.Github.com/msub2/wwise.js) compiles the SDK with Emscripten. I found no official general release.
- **Godot 4.3** (released 2024-08-15) added `AudioStreamInteractive`, `AudioStreamSynchronized` and `AudioStreamPlaylist` "to create complex, layered music and transitions" ([release page](https://godotengine.org/releases/4.3/)). See section 2.
- **Elementary Audio** is MIT-licensed, declarative DSP in JS with a web renderer ([repo](https://github.com/elemaudio/elementary)). Its maintainers say they will be "careful and slow to add new features". Games are not a stated target.
- **Agent docs.** Phaser 4 ships agent skills (above). three.js serves [`/llms.txt`](https://threejs.org/llms.txt) and [`/docs/llms.txt`](https://threejs.org/docs/llms.txt); the second has no audio entries (checked 2026-12-07).
- **What vibe coders do now.** One Claude Code–built three.js game used Suno for music and ElevenLabs for sound effects, shipped as files ([Medium post](https://leocoout.medium.com/how-i-made-25k-in-15-days-with-a-game-built-entirely-by-claude-code-94b3b817f0ce)). One source.

### "Cheap" or "fake" sound complaints

The evidence is thin. What I found:

- **A game's issue tracker** (whether an agent built the game is my inference). A 2026-12-03 issue rated oscillator-only audio "Severity: major". It reads: "The whole game's audio is one `tone(freq, duration, volume)` function (a single oscillator with a gain envelope) called from 74 places". It asks for ambient beds, footsteps, positional sound and volume control. The issue was written by Claude Code ([Koede/oort #165](https://github.com/Koede/oort/issues/165)).
- **Project plans that choose beeps.** Other agent-era projects plan "procedural beep/noise synthesis, no audio files" on purpose ([examples](https://github.com/wentbackward/oneshot/issues/203)).
- **A common bug.** A guide to vibe-coded audio lists clicks from gain jumping instantly as a typical fault ([getvibepatch](https://getvibepatch.com/learn/troubleshooting-vibe-coded-plugins)). A weak source.
- **The sfxr family.** People like it as "a great retro vibe" ([HN](https://hn.svelte.dev/item/44721932)). No one claims realism.
- **Recordings for realism.** A vendor blog says samples are "unbeatable" when you need maximum realism ([sfxengine](https://sfxengine.com/blog/procedural-audio-generation-explained)). A weak source.
- **No hard data.** I found no forum thread or survey that measures players calling web synth sound "cheap". The complaint is real but anecdotal.

---

## 2. Adaptive music as games do it

### The two axes

- **Horizontal resequencing.** "When we compose music in segments that can be triggered in different orders, that's Horizontal Resequencing." (Winifred Phillips, GDC 2021, "From Spyder to Sackboy", [article 1](https://www.gamedeveloper.com/audio/horizontal-resequencing-and-dynamic-transitions-for-game-music-composers-from-spyder-to-sackboy-gdc-2021-)).
- **Vertical layering.** The engine plays several independent files at once, kept in sync. It feels reactive without cutting the music into segments ([article on vertical layering](https://www.gamedeveloper.com/game-platforms/pure-vertical-layering-for-game-music-composers-from-spyder-to-sackboy-gdc-2021-)).
- **Hybrids are common.** Sackboy's "Waltz of the Bubbles" used horizontal segments for level progress plus a vertical "success" layer ([hybrid article](https://www.gamedeveloper.com/game-platforms/hybrid-horizontal-vertical-structure-for-game-music-composers-from-spyder-to-sackboy-gdc-2021-)).

### FMOD Studio's model

Sources: FMOD 2.03 manual, [Authoring Events §4.11](https://d1s9dnlmdewoh1.cloudfront.net/2.03/studio/authoring-events.html) and [Glossary](https://d1s9dnlmdewoh1.cloudfront.net/2.03/studio/glossary.html).

- **Timeline logic.**
  - A *destination marker* is "a potential destination for transition markers and transition regions".
  - A *transition marker* makes the playhead "jump instantaneously … to a destination marker". A *transition region* does the same over a span of the timeline.
  - A *loop region* is a paired transition and destination. A *magnet region* pulls the playhead into itself.
- **Quantisation.** "Transition regions and magnet regions, unlike transition markers and loop regions, can be quantized." "Quantization is a behavior that can be added to any instrument or transition region."
  - It needs *tempo markers*. Without them it "defaults to 120 beats per minute and 4/4 time".
  - Offset modes (None, Relative, Inverted) decide where playback lands. Relative is "frequently used with music".
- **Transition timelines.** Markers and regions can carry a short *transition timeline*: a bridge the playhead travels before it reaches the destination.
- **Parameters.** A parameter is "an event property that can be used to trigger and control an event's instruments". A local parameter differs per instance; a global one is shared.
- **Snapshots** are "an instanceable unit of changes to the project mix". **Ducking** uses a *sidechain effect* that feeds a duplicate signal to a compressor elsewhere.
- **Other building blocks.** Multi instruments (playlists), scatterer instruments (random in time and space), event instruments and nested events, command instruments, programmer instruments (picked at run time).
- **No stinger object.** FMOD has no "stinger" entry in its glossary. Teams build stingers from quantised instruments or separate events. That last point is my reading.

### Wwise's model

Audiokinetic's docs returned HTTP 403 to my fetches. These points come from Audiokinetic community answers and Audiokinetic's blog.

- **Containers.** Music segments with entry and exit cues sit in *Music Playlist Containers* (sequences) and *Music Switch Containers* (chosen by States or Switches). Transitions set on the playlist apply while it loops, and transitions on the switch container apply when the state changes ([Q&A](https://www.audiokinetic.com/qa/1103/transitions-in-music-switch-container-not-working)).
- **"Exit source at" options** seen in community threads: *Immediate*, *Next Grid*, *Next Bar*, *Next Beat*, *Next Cue*, *Next Custom Cue*, *Exit Cue*. With no rule set, Wwise falls back to Exit Cue ([Q&A 10882](https://www.audiokinetic.com/qa/10882/music-exit-source-next-grid-should-include-the-exit-falls-grid), [Q&A 14223](https://www.audiokinetic.com/qa/14223/immediate-default-transition-source-option-interactive-music)).
- **"Sync to: Entry Cue"** is the common destination. A *Hell Is Us* case study exits at *Next Custom Cue*, so changes land only at phrase ends. It notes that *Next Bar* fails with irregular metres ([Audiokinetic blog](https://www.audiokinetic.com/en/community/blog/from-constraint-to-creativity-the-music-design-of-hell-is-us/)).
- **Cross-tempo transitions are hard.** "Next Beat" from 60 BPM into 90 BPM did not land where musicians expected ([Q&A 12957](https://www.audiokinetic.com/qa/12957/transition-to-the-next-beat-of-a-track-with-a-different-tempo)).
- **Stingers** are short phrases triggered by game events and scheduled on the music grid. Once triggered, they "can't be stopped" ([Q&A 31](https://audiokinetic.com/qa/31/how-to-stop-a-stinger)). Above about 100 BPM some users hit "Stinger could not be scheduled" ([Q&A 11580](https://audiokinetic.com/qa/11580/stinger-could-scheduled-segment-dropped-triggering-notes)).
- **Mixing.**
  - RTPCs map game parameters to properties through curves.
  - Buses can *auto-duck* other buses, but only while audio actually plays through the ducking bus. Auto-duck settings cannot change at run time. The workaround is a Meter effect driving an RTPC ([Q&A 350](https://www.audiokinetic.com/qa/350/changing-audio-bus-auto-ducking-settings-at-a-runtime), [Q&A 6536](https://www.audiokinetic.com/qa/6536/attenuate-sources-volume-except-single-dialogue-source-unity)).

### Godot 4.3: a minimal set an engine chose (2024)

From [`AudioStreamInteractive`](https://docs.godotengine.org/en/stable/classes/class_audiostreaminteractive.html), "an audio stream that can playback music interactively, combining clips and a transition table":

- **When to leave:** `IMMEDIATE`, `NEXT_BEAT`, `NEXT_BAR`, `END`.
- **Where to land:** `SAME_POSITION`, `START`, `PREVIOUS_POSITION`.
- **Fades:** disabled, in, out, cross, automatic ("recommended … by default").
- **A filler clip** between source and destination: a transition segment.
- **`hold_previous`** plus `AUTO_ADVANCE_RETURN_TO_HOLD`: play a sting or interlude, then return to the held clip.
- **Companions:** `AudioStreamSynchronized` (vertical layers) and `AudioStreamPlaylist` ([4.3 release](https://godotengine.org/releases/4.3/)).

### Shipped examples worth copying

- **Untitled Goose Game** (FMOD). Debussy Préludes were recorded in high-energy and low-energy takes. Each version was "split into hundreds of different audio files that each represent about two beats of music", chosen by what the goose does ([Game Developer](https://gamedeveloper.com/audio/getting-goosey-with-debussy-creating-an-adaptive-score-for-i-untitled-goose-game-i-), [FMOD interview](https://fmod.com/blog/untitled-goose-game-interview), [Golding, DiGRAA 2020](https://digraa.org/wp-content/uploads/2020/01/DiGRAA_2020_paper_47.pdf)). The developers say it worked because the music is solo piano. This is beat-level resequencing, which a note-level engine does natively.
- **Ape Out.** Real-time procedural jazz drums. Intensity pushes the drums toward denser patterns drawn from a large pool ([MCV](https://mcvuk.com/?p=178981), [Wikipedia](https://en.wikipedia.org/wiki/Ape_Out)). Secondary sources.
- **Tomb Raider** had a GDC talk on real-time procedural percussion scoring ([GDC Vault](https://www.gdcvault.com/play/1023215/Real-time-Procedural-Percussion-Scoring)). Title only; I did not watch it.

### The smallest set that covers most indie needs

This is my synthesis of the sources above. Each item names who has it.

| Primitive | What it does | Who has it |
|---|---|---|
| Clip or section on a tempo grid | Knows bars and beats; has entry and exit points and optional pre-entry/post-exit tails | FMOD tempo markers; Wwise segments and cues; Godot clips |
| Layers under one clock | Stems in sync; each layer's gain follows a parameter | Godot `AudioStreamSynchronized`; Phillips' vertical layering |
| Transition table | from → to; leave at now/beat/bar/cue/end; land at start/same/previous position; fade kind; optional bridge clip | Wwise transition rules; FMOD regions and transition timelines; Godot |
| Stingers | One-shot phrases quantised to the next beat or bar, over the music | Wwise stingers; FMOD quantised instruments |
| Parameters with curves | 0..1 game values mapped to volume, filter, layer mix or tempo | Wwise RTPC; FMOD parameters |
| Buses, ducking, snapshots | Duck music under dialogue or big hits; whole-mix states (pause, underwater, ads muted) | FMOD snapshots and sidechain; Wwise auto-ducking |
| Music callbacks | Beat, bar and marker events so gameplay can sync | Wwise cues and markers; FMOD markers |
| Variation and voice limits | Random pitch and volume, round-robin, playlists without repeats, max instances | FMOD multi and scatterer instruments; Babylon `maxInstances`; PlayCanvas `overlap` |

---

## 3. three.js audio (r187, `three@0.187.0`, published 2026-10-30)

All code facts come from the r187 source on jsDelivr: [AudioContext.js](https://cdn.jsdelivr.net/npm/three@0.187.0/src/audio/AudioContext.js), [AudioListener.js](https://cdn.jsdelivr.net/npm/three@0.187.0/src/audio/AudioListener.js), [Audio.js](https://cdn.jsdelivr.net/npm/three@0.187.0/src/audio/Audio.js), [PositionalAudio.js](https://cdn.jsdelivr.net/npm/three@0.187.0/src/audio/PositionalAudio.js).

### The pieces

- **`THREE.AudioContext`** is a static holder.
  - `getContext()` lazily runs `new (window.AudioContext || window.webkitAudioContext)()` with no options.
  - `setContext(value)` replaces the global context.
- **`AudioListener`** (an `Object3D`).
  - Its constructor reads `AudioContext.getContext()` once and creates `gain → context.destination`. **So `setContext` must run before the first `new AudioListener()`.**
  - `getInput()` returns that gain. `setFilter()` inserts one node before the destination. `setMasterVolume()` uses `setTargetAtTime(…, 0.01)`.
  - `updateMatrixWorld()` writes the listener's position, forward and up each frame. Where those values are AudioParams it uses `linearRampToValueAtTime(value, currentTime + timeDelta)`.
- **`Audio`** wires `gain → listener.getInput()`.
  - `setBuffer(audioBuffer)` makes `sourceType = 'buffer'`. Each `play()` creates a new `AudioBufferSourceNode` with `detune`, `playbackRate`, `loop`, `offset` and `duration`.
  - **`setNodeSource(audioNode)`** sets `hasPlaybackControl = false` and `sourceType = 'audioNode'`, then calls `connect()`, which runs `source.connect(this.getOutput())`. `play()`, `pause()` and `stop()` then do nothing; the node is always live.
  - `setMediaElementSource()` and `setMediaStreamSource()` work the same way. `setFilters([...])` chains nodes between the source and the output.
- **`PositionalAudio`** extends `Audio`.
  - It creates `this.panner = context.createPanner()`, **sets `panner.panningModel = 'HRTF'`**, and connects `panner → gain`. `getOutput()` returns the panner, so a node source feeds the panner.
  - Setters: `setRefDistance`, `setRolloffFactor`, `setDistanceModel`, `setMaxDistance`, `setDirectionalCone`.
  - `updateMatrixWorld()` ramps position and orientation each frame. It skips only when `hasPlaybackControl && !isPlaying`, so **node sources are updated every frame**.

### PannerNode defaults (spec)

`PannerOptions` defaults: `panningModel = "equalpower"`, `distanceModel = "inverse"`, `refDistance = 1`, `maxDistance = 10000`, `rolloffFactor = 1`, `coneInnerAngle = 360`, `coneOuterAngle = 360`, `coneOuterGain = 0` ([Web Audio API editor's draft, 17 Nov 2026](https://webaudio.github.io/web-audio-api/)).

three changes only the panning model, to HRTF. HRTF "uses a convolution with measured impulse responses from human subjects", which is costlier than equalpower ([Babylon doc comment](https://cdn.jsdelivr.net/npm/@babylonjs/core@9.38.1/AudioV2/abstractAudio/subProperties/abstractSpatialAudio.d.ts)). I found no measurement of HRTF's CPU cost per panner.

Two spec rules matter for a library:

- "If the destination parameter is an AudioNode that has been created using another AudioContext, an InvalidAccessError MUST be thrown." **One context for everything.**
- PannerNode: "The input of this node is either mono (1 channel) or stereo (2 channels) and cannot be increased." Its `channelCountMode` is `"clamped-max"`.

### How a library feeds its own AudioWorkletNode into PositionalAudio

```js
const ctx = new AudioContext({ latencyHint: "interactive" }); // device sample rate
THREE.AudioContext.setContext(ctx);          // before any AudioListener
const listener = new THREE.AudioListener();
camera.add(listener);

// engine node: one mono output per spatial emitter, plus a stereo music output
const node = new AudioWorkletNode(ctx, "m2", {
  numberOfOutputs: N + 1,
  outputChannelCount: [...Array(N).fill(1), 2],
});

for (let i = 0; i < N; i++) {
  const g = ctx.createGain();       // per-emitter handle
  node.connect(g, i);               // output i → this gain
  emitters[i].audio = new THREE.PositionalAudio(listener).setNodeSource(g);
  meshes[i].add(emitters[i].audio);
}
const music = new THREE.Audio(listener).setNodeSource(musicGain); // non-positional bus
node.connect(musicGain, N);
```

- `setNodeSource` only calls `source.connect(panner)`, which uses output 0. That is why each worklet output gets its own GainNode.
- Each `PositionalAudio` costs one PannerNode plus six AudioParam ramps per frame; the listener adds nine more. three has had performance bugs from exactly these per-frame ramps:
  - [#15422](https://github.com/mrdoob/three.js/issues/15422) (2018, Chrome).
  - [#17705](https://github.com/mrdoob/three.js/issues/17705) (2019): FPS drops when the context is suspended and ramps pile up.
  - [#20920](https://github.com/mrdoob/three.js/issues/20920): WebXR stutter near the source.
  - So keep the emitter pool small, and start the context before you add listeners.
- An alternative is to do panning inside the engine: send listener and emitter poses over the port and output stereo. That avoids N PannerNodes but loses three's familiar API. This is my inference; I found no source comparing the two.
- Unknown: the largest `numberOfOutputs` browsers accept for an `AudioWorkletNode`. I found no stated limit; test it.

---

## 4. Web Audio latency

### What the numbers mean

- `baseLatency` is "the number of seconds of processing latency" between the destination node and the audio subsystem. `outputLatency` is "the estimation in seconds of audio output latency" to the device ([spec](https://webaudio.github.io/web-audio-api/)).
- `latencyHint: "interactive"`: "Provide the lowest audio output latency possible without glitching. This is the default." MDN adds that it "is likely to require increased power consumption" ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/AudioContext/AudioContext)).

### Support ([MDN browser-compat-data](https://github.com/mdn/browser-compat-data), main branch, read 2026-12-07)

| Feature | Chrome | Firefox | Safari |
|---|---|---|---|
| `latencyHint` option | 58 | **no** | 14.1 |
| `baseLatency` | 58 | 70 | 14.1 |
| `outputLatency` | 102 | 70 | 18.4 |
| `getOutputTimestamp()` | 57 | 70 | 14.1 |
| `playbackStats` (underrun counts) | 146 | no | no |
| `renderSizeHint` / `renderQuantumSize` | 153 | no | no |
| `"interrupted"` state | 136 | no | 9 |

Chrome stable is 159 as of 2026-12-07 ([chromiumdash](https://chromiumdash.appspot.com/fetch_releases?channel=Stable&platform=Windows&num=1)), so every Chrome version above has shipped. Firefox is implementing `latencyHint` now ([bug 2020377](https://bugzilla.mozilla.org/show_bug.cgi?id=2020377), opened about March 2026). Its plan: "interactive" uses cubeb's default, "balanced" is about 10 ms, and every value is "rounded to the nearest multiple of the Web Audio render quantum (128 frames)".

### What each browser asks the OS for

No source gives a reliable table of measured `baseLatency`/`outputLatency` per browser and OS. That is **unknown**. What the browsers' own code requests:

- **Chrome, desktop.**
  - `GetInteractiveBufferSize` returns the hardware buffer size. "playback" uses about 20 ms: rounded up to a power of two on macOS and Linux, or to a multiple of the buffer on Windows ([audio_latency.cc](https://chromium.googlesource.com/chromium/src/+/main/media/base/audio_latency.cc)).
  - macOS output uses at least 256 frames, because "CoreAudio can get into under-run" with smaller ones ([audio_manager_mac.cc](https://chromium.googlesource.com/chromium/src/+/main/media/audio/mac/audio_manager_mac.cc)).
  - Windows uses the WASAPI preferred period. "By default all applications in Windows 10 and later will use 10-ms buffers" ([Microsoft Learn](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio)).
  - Chrome 135–136 turned off "adaptive buffering" on all desktop platforms. That gave "about 10ms" better playout latency for the balanced hint ([Chromium fugu-dev post](https://groups.google.com/a/chromium.org/g/fugu-dev/c/AavLqm3hk0Y)).
- **Chrome, Android.** "Interactive" is the hardware buffer. If that is under 128 frames, Chrome uses the least common multiple with 128, capped at 512 frames ("~10ms at 48K") ([audio_latency.cc](https://chromium.googlesource.com/chromium/src/+/main/media/base/audio_latency.cc)). The default low-latency output is 256 frames ([audio_manager_android.cc](https://chromium.googlesource.com/chromium/src/+/main/media/audio/android/audio_manager_android.cc)). Adaptive buffering was added "especially on Android with the AAudio backend" to stop glitches, and it raised latency (fugu-dev post above).
- **Safari, macOS and iOS.** When any Web Audio is active, WebKit sets the shared audio session's preferred buffer to `AudioUtilities::renderQuantumSize`, which is 128 frames ([MediaSessionManagerCocoa.mm](https://github.com/WebKit/WebKit/blob/main/Source/WebCore/platform/audio/cocoa/MediaSessionManagerCocoa.mm), last changed 2026-12-06). Whether iOS grants 128 frames is unknown.
- **Firefox.** "In Firefox, this is always 0 because we process the audio directly in the audio callback" (on `baseLatency`). One developer measured `outputLatency` in 2022:
  - 0 and 0.025 s on built-in speakers on macOS;
  - 0.015 s with wired headphones;
  - **0.178 s with AirPods** ([jamieonkeys](https://www.jamieonkeys.dev/posts/web-audio-api-output-latency/)).
  - Chrome on the same wired setup gave 0.024 s.
- **Rough OS ranges** from Mozilla's Paul Adenot (2019): Apple "sub-10 millisecond … without trouble"; Windows WASAPI "tens of milliseconds"; Linux about 50 ms round trip; Android varies widely ([blog](https://blog.paul.cx/post/audio-video-synchronization-with-the-web-audio-api/)).

### What latency is acceptable for game sound effects

| Source | Finding |
|---|---|
| Kaaresoja, PhD thesis, Glasgow 2016 ([record](https://theses.gla.ac.uk/7075)), building on Kaaresoja, Brewster & Lantz, ACM TAP 2014 | For touchscreen button feedback, audio latency should be **20–70 ms** (visual 30–85 ms, tactile 5–50 ms). From the abstract, via a search snippet. |
| Jack, McPherson & Stockman 2016 / Music Perception 2018 ([2016 paper](https://instrumentslab.org/data/andrew/jack_am2016.pdf)) | Percussionists rated **20 ms**, and **10 ms ± 3 ms jitter**, lower in quality than 0 ms. Plain 10 ms was not significantly different from 0. Timing performance did not change. |
| Wessel & Wright 2002 (cited by Jack 2016) | Instruments should aim under 10 ms with low jitter. |
| Halbhuber et al., Mensch und Computer 2022 ([paper](https://epub.uni-regensburg.de/53766/1/3543758.3543760.pdf), DOI 10.1145/3543758.3543760) | In an FPS, audio latency of 0/40/270/500 ms: more latency, worse experience; skilled players were hurt most; no significant effect on performance. |
| ITU-R BT.1359-1 (1998) ([PDF](https://www.itu.int/dms_pubrec/itu-r/rec/bt/R-REC-BT.1359-1-199811-I!!PDF-E.pdf)) | Sound with picture: detectable at about **+45 ms (audio early) to −125 ms (audio late)**; acceptable +90 to −185 ms. TV material, not games. |
| Paul Adenot 2019 ([blog](https://blog.paul.cx/post/audio-video-synchronization-with-the-web-audio-api/)) | "Generally not perceptible below about 20 ms", varying by task. |

My reading: for a hit or a jump, players feel latency above about 20–70 ms, and jitter hurts at 10 ms. So the engine should add only about one hardware buffer plus a few render quanta. Music can be scheduled far ahead because it is not a reaction to input.

### AudioWorklet timing

- **Render quantum.** The default is 128 frames ([spec](https://webaudio.github.io/web-audio-api/)). `currentTime` moves "in uniform increments, corresponding to one render quantum".
- **System callbacks.** The OS calls with "a varying number of sample-frames". If rendering takes longer than playing ("load value" above 1.0), the result is "an audio buffer underrun".
- **The budget.** About 2.67 ms per quantum at 48 kHz ([web.dev profiling article](https://web.dev/articles/profiling-web-audio-apps-in-chrome)), "only 3ms at … 44.1Khz" ([Chrome AudioWorklet design patterns](https://developer.chrome.com/blog/audio-worklet-design-pattern)).
- **Chrome 153** added `renderSizeHint` for other quantum sizes. Its "hardware" value currently still returns 128 in Chromium ([Intent to Ship](https://groups.google.com/a/chromium.org/g/blink-dev/c/i4c1unRSmcE)).

### Known glitch causes when the main thread is busy

- **Audio produced on the main thread.** Godot's single-threaded web build "introduced garbles in the audio … Audio rendering is tied with the frame rate. And if it drops, there's not enough audio frames to fill out the buffer" ([Godot, Adam Scott, 2024-05-15](https://godotengine.org/article/progress-report-web-export-in-4-3/)). Godot's fix was to hand samples to Web Audio node chains so audio no longer depends on frames.
- **Main-thread timers.** `setTimeout` and `setInterval` callbacks drift by tens of milliseconds because of layout, rendering and GC. Hence the look-ahead pattern ([A tale of two clocks](https://web.dev/articles/audio-scheduling)).
- **GC on the worklet thread.** In Chrome, GC "is managed on the worklet thread" and "synchronously blocks the thread". That article also says the AudioWorklet thread "is not a real-time priority" thread, while the OS audio thread is ([web.dev](https://web.dev/articles/profiling-web-audio-apps-in-chrome); the article is undated). A Chrome flag for a real-time worklet thread existed around 2020; its current state is **unknown** ([scheduler-dev](https://groups.google.com/a/chromium.org/g/scheduler-dev/c/-NRtiAlX1Xw/m/CnB-wnnHBAAJ)).
- **Firefox** runs worklet code on "a dedicated real-time system thread", and its GC "will never be triggered" there if the code makes no garbage ([Mozilla Hacks, 2020-05-07](https://hacks.mozilla.org/2020/05/high-performance-web-audio-with-audioworklet-in-firefox/)).
- **Over budget and jittery callbacks.** `process()` running past its budget and jittery device callbacks also glitch. Chrome's advice: allocate up front, raise latency, use SharedArrayBuffer patterns (web.dev above).
- **Safari.**
  - AudioWorklet glitches "that still remain … until it is recreated" ([WebKit 226240](https://bugs.webkit.org/show_bug.cgi?id=226240), 2021).
  - Choppy output after switching to headphones on Apple Silicon ([WebKit 241223](https://bugs.webkit.org/show_bug.cgi?id=241223), 2022).
- **WebGL itself.** I found no source showing WebGL rendering directly starving the worklet thread. The documented paths are CPU contention, GC and main-thread scheduling.

---

## 5. Browser constraints for a library like this

### iOS Safari audio unlock and lifecycle

- **Suspended start.** "New audio contexts are suspended until the `resume()` method is called via user action, such as the `click` event" (Safari note in [MDN compat data](https://github.com/mdn/browser-compat-data/blob/main/api/AudioContext.json)).
- **Which events count.** The activating events are `keydown` (not Esc), `mousedown`, `pointerdown` for a mouse, `pointerup` for anything else, and **`touchend`**. **`touchstart` is not one** ([HTML spec](https://html.spec.whatwg.org/multipage/interaction.html#activation-triggering-input-event)). Howler unlocks on the first `touchend`. CrazyGames tells developers to call `resume()` inside `touchend` or `click` ([CrazyGames technical requirements](https://docs.crazygames.com/requirements/technical/)).
- **Silent switch.** "By default the type is `ambient` and so audio will be muted if the phone is muted." "Since iOS 17, you can set the audio session type to "playback"" (WebKit engineer, 2024-09-25, [WebKit 237322](https://bugs.webkit.org/show_bug.cgi?id=237322)).
  - Versions disagree. MDN's compat data lists the Audio Session API from Safari 16.4; it is a Firefox preview and not in Chrome ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Audio_Session_API)).
  - Side effect: other media on the page also stop following the switch (developer write-ups; secondary).
  - A bug suspended the context in the background even with "playback". It is marked fixed, and a reporter said iOS 17.5 resolved it ([WebKit 261554](https://bugs.webkit.org/show_bug.cgi?id=261554)).
  - The [unmute](https://github.com/swevans/unmute) library instead loops a silent `<audio>` to force the media channel.
- **"Interrupted" state.** iOS moves the context to `"interrupted"` when the app is backgrounded. "Simply listening for a visibility change is insufficient" ([CrazyGames](https://docs.crazygames.com/requirements/technical/)). Long-running WebKit bugs:
  - stuck in interrupted ([273511](https://bugs.webkit.org/show_bug.cgi?id=273511), 2024);
  - silent after returning, iOS 17.4–17.5 ([276016](https://bugs.webkit.org/show_bug.cgi?id=276016));
  - not resuming in the foreground ([281955](https://bugs.webkit.org/show_bug.cgi?id=281955), October 2024);
  - `resume()` never resolving ([281566](https://bugs.webkit.org/show_bug.cgi?id=281566));
  - the lock screen causing it ([283419](https://bugs.webkit.org/show_bug.cgi?id=283419), Safari 18.1.1).

  `"interrupted"` is now in the spec and in Chrome 136.
- **Portal rules.** itch.io warns that "audio may be muted on some browsers when using auto-start" ([itch.io HTML5 docs](https://itch.io/docs/creators/html5)). Poki requires "automatically mute game audio during advertisement playback" ([Poki requirements](https://developers.poki.com/guide/requirements-quality)).

### `new AudioContext({ sampleRate })`

- **Support.** Chrome 74, Firefox 61, Safari 14.1 ([compat data](https://github.com/mdn/browser-compat-data/blob/main/api/AudioContext.json)). The range is 3,000–768,000 Hz ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/AudioContext/AudioContext)).
- **It resamples.** "If contextOptions.sampleRate differs from the sample rate of the output device, the user agent MUST resample … Note: If resampling is required, the latency of context may be affected, possibly by a large amount" ([spec](https://webaudio.github.io/web-audio-api/)).
- **WebKit bugs** with forced or mismatched rates:
  - a non-default rate glitching ([219201](https://bugs.webkit.org/show_bug.cgi?id=219201));
  - 44.1 kHz on 48 kHz hardware crackling ([221553](https://bugs.webkit.org/show_bug.cgi?id=221553));
  - asked for 44.1 kHz, got 48 kHz ([244203](https://bugs.webkit.org/show_bug.cgi?id=244203));
  - a switch to Bluetooth giving distortion and the wrong speed ([258864](https://bugs.webkit.org/show_bug.cgi?id=258864));
  - AudioWorklet at 44.1 kHz distorted on iPadOS 17.5, fixed in 2024 ([274507](https://bugs.webkit.org/show_bug.cgi?id=274507)).
- **For Firefox** I found no specific bugs. **Practice:** read `ctx.sampleRate` and render at it.

### AudioWorklet and SharedArrayBuffer support ([compat data](https://github.com/mdn/browser-compat-data))

| Feature | Chrome | Firefox | Safari |
|---|---|---|---|
| AudioWorklet | 66 | 76 | 14.1 |
| SharedArrayBuffer (needs cross-origin isolation) | 68 (Android 89) | 79 | 15.2 |
| `crossOriginIsolated` | 87 | 72 | 15.2 |
| COEP `credentialless` | 96 | 119 (desktop only) | no |
| `Document-Isolation-Policy` header | 137 (Android 146) | no | no |
| Permissions-Policy `cross-origin-isolated` | 88 | not listed | not listed |

`AudioWorkletNode` is `[SecureContext]`, so it needs HTTPS or localhost ([spec](https://webaudio.github.io/web-audio-api/)).

### Cross-origin isolation where games are hosted

| Host | Can the game be cross-origin isolated? | Source |
|---|---|---|
| itch.io | **Opt-in.** The "SharedArrayBuffer support" checkbox (April 2022) serves from `html.itch.zone`. The game page gets COOP `same-origin` and COEP `credentialless`; game files get COEP `require-corp` and CORP `cross-origin`. Safari lacks `credentialless`, so games open in a separate window: "It's still required for Safari" (about June 2026). The Firefox popup was removed then. Other iframes on the page (YouTube) break, and embedding the game elsewhere fails. | [leafo's thread](https://itch.io/t/2025776/experimental-sharedarraybuffer-support) |
| GitHub Pages | **No custom headers.** A staff reply said "a scenario we would support with custom headers. No ETA." The workaround is [coi-serviceworker](https://github.com/gzuidhof/coi-serviceworker): it reloads the page on first visit, must be a separate same-origin file over HTTPS, and can use `credentialless`. | [community #13309](https://github.com/orgs/community/discussions/13309) |
| Netlify | **Yes.** Set headers in `_headers` or `netlify.toml`. They do not apply to proxied content or functions. | [docs](https://docs.netlify.com/manage/routing/headers/) |
| Vercel | **Yes.** Use `vercel.json` `headers`; there is a dedicated page (updated 2026-11-17). It warns that iframes and popups break. | [docs](https://vercel.com/docs/cdn-security/cross-origin-isolation) |
| Cloudflare Pages | **Yes.** Use a `_headers` file: up to 100 rules, static assets only. | [docs](https://developers.cloudflare.com/pages/configuration/headers/) |
| Poki | **Unknown.** The docs never mention SharedArrayBuffer or headers. The engine guide says Godot 4.3 made SharedArrayBuffer optional because it "was incompatible with a lot of existing websites". | [engine guide](https://developers.poki.com/guide/web-game-engines) |
| CrazyGames | **Unknown officially.** The docs don't mention it. In December 2024 one Godot user's upload showed Godot's own "Cross Origin Isolation … SharedArrayBuffer … missing" errors. One report. | [Godot forum](https://forum.godotengine.org/t/help-with-exporting-to-crazy-games/96473) |
| Newgrounds | **Unverified.** One source says it "has options to enable" SharedArrayBuffer like itch.io. A forum thread says a Godot 4.0.3 export failed on Apple devices. Newgrounds blocked my fetch. | [search result](https://www.newgrounds.com/bbs/topic/1525855) |
| Discord Activities | **No.** "Due to the requirements to enable shared buffer arrays within discord we cannot enable them for activities" (2024-05-01). A follow-up in October 2024 got no answer. Activities "run in an iframe within Discord on desktop, mobile and web". | [embedded-app-sdk #194](https://github.com/discord/embedded-app-sdk/issues/194), [docs](https://docs.discord.com/developers/activities/how-activities-work.md) |

**The iframe problem.** Portals embed games in iframes on their own domain. For the game's frame to be isolated:

- The parent page must be isolated.
- In Chrome, the parent must delegate with `allow="cross-origin-isolated"`.
- The game's document must send COEP.
- "Every iframe on the page must participate in the same security headers" (itch.io admin, same thread).

The game's author controls none of the parent page. Chrome's `Document-Isolation-Policy` lets one document isolate itself "regardless of the crossOriginIsolated status of the page". But it is Chrome-only, and Safari and Firefox have not committed to it ([Chrome blog, 2025-05-01](https://developer.chrome.com/blog/document-isolation-policy), [Intent to Ship](https://groups.google.com/a/chromium.org/g/blink-dev/c/cFuPRXcpc84)).

**Conclusion.** Treat SharedArrayBuffer as an upgrade. The default must work with MessagePort only. Godot reached the same answer: 4.3 re-added single-threaded export to remove "complicated server-side configuration" ([4.3 release](https://godotengine.org/releases/4.3/)).

### WebAssembly memory on mobile Safari

- **Shared memory with a large maximum fails on iOS.**
  - `new WebAssembly.Memory({initial: ~196 MB, maximum: 2 GB, shared: true})` throws "Out Of memory" on iOS 16.4; `shared: false` works ([emscripten #19144](https://github.com/emscripten-core/emscripten/issues/19144), [WebKit 255103](https://bugs.webkit.org/show_bug.cgi?id=255103), still NEW).
  - Godot saw out-of-memory at a 2 GB maximum on iOS 16.2. It worked at 256 MB ([godot #70621](https://github.com/godotengine/godot/issues/70621), open).
- **Reloads.** With shared memory, Safari on iOS and macOS throws "RangeError: Out-of-memory" after several reloads. It depends on `MAXIMUM_MEMORY`, and it reproduced with a plain `WebAssembly.Memory` in an AudioWorklet ([emscripten #19374](https://github.com/emscripten-core/emscripten/issues/19374), 2023).
- **Per-tab limit.** Reports cite about 2,048 MB per Safari tab, for example "ActiveHard 2048 MB" in a device log ([onnxruntime #33793](https://github.com/microsoft/onnxruntime/issues/33793)). Secondary; Apple documents no limit.
- **Others' choices.** FMOD defaults to 16 MB initial memory ([FMOD HTML5](https://d1s9dnlmdewoh1.cloudfront.net/2.03/api/platforms-html5.html)). CrazyGames disables Unity games on iOS "due to frequent crashes (caused by memory shortage)" ([CrazyGames](https://docs.crazygames.com/requirements/technical/)).
- **Practice.** Request a small maximum, grow lazily, and use non-shared memory on the MessagePort path.

---

## 6. Procedural or synthesised audio in shipped web games

### Examples

- **js13kGames.** Everything must fit in 13 kB zipped (13,312 bytes) with no external libraries ([GitHub blog](https://github.blog/open-source/gaming/create-a-13kb-javascript-game-in-30-days-with-js13kgames/), [Wikipedia](https://en.wikipedia.org/wiki/Js13kGames)). So audio is synthesised. ZzFX's README lists about 67 games that use it, among them Space Huggers, Driven Wild and Clawstrike ([ZzFX](https://github.com/KilledByAPixel/ZzFX)).
- **PICO-8.** Every sound and song is note data: "4 channel, 64 definable chip blerps". Each of 64 SFX has 32 notes, with 8 built-in instruments plus custom waveforms. A cart is 32 kB, and `EXPORT FOO.HTML` makes a web player ([manual](https://www.lexaloffle.com/dl/docs/pico-8_manual.html)). A large catalogue of web-playable games (Celeste Classic among them) ships with no audio files. Players treat the chip sound as an aesthetic.
- **Blob Opera** (Google Arts & Culture with David Li, December 2020). Four voices are synthesised live by a machine-learning model trained on 16 hours of four opera singers. A later build used WebAssembly SIMD so 16 blobs could sing at once ([experiment page](https://artsandculture.google.com/experiment/blob-opera/AAHWrq360NcGbw), [Google blog](https://blog.google/outreach-initiatives/arts-culture/story-behind-blob-opera-world-tour/)). It went viral. It shows synthesis can read as "real" when the model is good.
- **PuzzleScript** embeds an sfxr rewrite. Its "sound codes" are seeds ([HN](https://hn.svelte.dev/item/44721932)).
- **Not web, but often cited.**
  - *No Man's Sky*'s generative music is built from 65daysofstatic recordings. Paul Weir concedes music can still become repetitious ([Vice](https://www.vice.com/en/article/paul-weir-no-mans-sky-audio-generative-music-interview/)).
  - A case study of *Spore*'s generative music found it worked only in restricted areas of play ([Inderscience](https://inderscience.com/filter.php?aid=135428)).
  - A dissertation argues procedural and adaptive scores often wear thin after hours of similar play ([Clark, UC Riverside](https://escholarship.org/content/qt5wj1q3j2/qt5wj1q3j2.pdf?t=r1ff0j)).

### What developers and players say

- **Developers like:**
  - variation ("generate 10 sounds with subtle variations to make things less repetitive") and the retro sound ([HN](https://hn.svelte.dev/item/44721932));
  - procedural SFX "easier to mutate", and reusing one MIDI track across levels with new instruments (Google GameSnacks talk, JS GameDev Summit, 2022-04-07, [GitNation](https://gitnation.com/contents/making-bite-sized-web-games-with-gamesnacks)).
- **Developers and players dislike:**
  - oscillator-only audio ([oort #165](https://github.com/Koede/oort/issues/165));
  - procedural music that wears thin over hours (Clark above).
- **Researchers** (procedural audio): Nicolas Fournel's GDC talk "Procedural Audio for Video Games: Are we there yet?" covers the production hurdles: design, tools, engines and QA ([GDC Vault](https://gdcvault.com/play/1012704/Procedural-Audio-for-Video-Games); the year is listed as 2010 on one Vault page).
- **No player survey found.** I found no survey or review aggregate on players' views of synthesised sound in web games.

### How much audio weighs in web games

No rigorous dataset exists that I could find. What does exist:

| Source | Figure |
|---|---|
| Google GameSnacks talk, 2022 ([GitNation](https://gitnation.com/contents/making-bite-sized-web-games-with-gamesnacks)) | "JavaScript composing only 20% of its overall size, compared to 43% of Visuals and Audio." It is ambiguous whether 43% is each or combined. |
| abratabia blog ([page](https://www.abratabia.com/web-game-performance/asset-compression.php)) | Audio 15–25% of payload; textures 40–60%. No method given. A weak source. |
| Defold manual ([page](https://defold.com/manuals/optimization-size)) | The biggest size wins "are usually gained by reducing the size of sounds and textures". |
| Unity case study, *Kasama* ([page](https://unity.com/en/resources/pigiama-kasama-the-awakening)) | Audio *memory* went from 86 MB to 9 MB (memory, not download). |

Portal size limits, which set the budget audio competes for:

| Portal | Limit | Source |
|---|---|---|
| Poki | ≤ 5 MB initial, 8 MB total (engine guide); players leave if loading takes more than 10 s | [engine guide](https://developers.poki.com/guide/web-game-engines), [requirements](https://developers.poki.com/guide/requirements-quality) |
| CrazyGames | ≤ 50 MB initial; ≤ 20 MB for the mobile homepage; 250 MB and 1,500 files total; gameplay within 20 s | [technical](https://docs.crazygames.com/requirements/technical/), [intro](https://docs.crazygames.com/requirements/intro/) |
| GameSnacks | initial < 15 MiB (target 5 MiB); total ≤ 100 MiB | [requirements](https://developers.google.com/gamesnacks/developer) |
| YouTube Playables | initial < 30 MiB (< 15 recommended); total < 250 MiB | [summerengine, checked September 2026](https://www.summerengine.com/make-great-games/publish-an-html5-game) (secondary) |
| itch.io | 1,000 files; 500 MB extracted; 200 MB per file | [docs](https://itch.io/docs/creators/html5) |

Poki shared data showing larger initial downloads lower conversion to play (W3C Games Workshop 2018, [slides](https://www.w3.org/2018/12/games-workshop/slides/12-size-matters.pdf)). I could not extract the slide text, so the exact numbers are unverified.
