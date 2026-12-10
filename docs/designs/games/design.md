# music2 for web games

**In short**
- **The aim.** A game developer runs `npm install @music2/web` and writes the game's music and sound effects as music2 songs in the game's own repo. The game then plays them live: music that follows the game, and sound effects with no wait. The developer's coding agent learns all of it from docs that come inside the package. The owner asked for this on 2026-12-07: "turn music2 into something that developers can use to render sound in their vibe coded games … documentation where another dev can just ask Claude to use this framework in their 3JS games".
- **Most of the engine is built.** `@music2/web` already plays a song in a page with the app's bits. It turns knobs and takes notes live (WEB-1 to WEB-15, the [web player note](../live/web-player.md)). It isn't on npm yet. This note adds what games need on top of it.
- **Why music2 fits.** No web library gives games adaptive music today. Howler.js, with 1.5 M downloads a week, plays sound files (last release September 2023). Tone.js is a synth toolkit, without parts, quantised moves or stingers. Only FMOD's paid HTML5 build does it. And music made from notes is small to download, while game portals cap a game at a few MB (Poki: 8 MB in all). Sources: [research-landscape.md](research-landscape.md).
- **Seven pieces:**
  1. one audio object for the whole game;
  2. sound effects, made when the game loads and played at once;
  3. music that follows the game: parts, moves on the beat, game values, stingers;
  4. every browser where games are played: Safari and iPhones too, and pages without special headers;
  5. `m2` on npm;
  6. a Vite plugin;
  7. docs for agents, checked by a fresh agent building a game from them alone.
- **Status: accepted, 2026-12-07.** The owner said yes to the plan ("Yes, build it") and chose to publish only once it is proven: Firefox, Safari and the iPhone pass, the example game plays, and a fresh agent adds sound to a game from the docs alone. Docs only. Each track adds its rules to the contract first, as always.
- **The publish gate is met, 2026-12-10.** The web suites pass in Firefox and WebKit, the example game plays (`web-game`), fresh agents added sound to games from the docs alone (the dogfood tests), and the owner's second iPhone check passed (WEB-45). The owner: "iPhone check, then publish". `@music2/web` goes to npm with music2 0.5.0 (WEB-47).

## Words used here

| Word | Meaning |
|---|---|
| sound effect | a short sound a game plays when something happens: a jump, a coin, a hit |
| sound bank | a music2 song whose tracks are a game's sound effects, one track each |
| bake | render a sound effect once, at load, into a buffer the browser plays |
| part | a stretch of the music the game moves between (explore, fight, boss), named by a marker |
| game value | a number the game sets, such as how dangerous it is, which the song reads |
| stinger | a short phrase played over the music on the next beat or bar (a win, a death) |
| layer | a track brought in or out by a game value (the drums join when danger rises) |
| emitter | where a sound comes from in a 3D scene |
| listener | where the player hears from: the camera |
| cross-origin isolation | two headers (COOP, COEP) a host must send for `SharedArrayBuffer`. Many game hosts can't send them |

## 1. What a developer does

```text
my-game/
  audio/
    music/            a music2 song: music2.toml, song.ts, tracks/, data/, layout.json (its markers)
    sounds/           a sound bank: a music2 song, one track per sound effect
  src/main.ts
  vite.config.ts      plugins: [music2()]
  AGENTS.md           a block that `m2 agents` writes, pointing at the docs in node_modules
```

```ts
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2";   // the Vite plugin turns the folder into a bundle's URL
import sounds from "../audio/sounds?music2";

const audio = await gameAudio({ music, sounds });
startButton.onclick = () => audio.start();     // browsers start sound only from a click or a key

audio.music.play();                            // from its first part
audio.music.to("fight", { at: "bar" });        // the part marked "fight", from the next bar line
audio.music.set("danger", 0.8, { over: 2 });   // a game value the song reads, moved over 2 seconds
audio.music.stinger("win", { at: "beat" });    // the track "win" plays its clip on the next beat
audio.music.on("bar", (bar, time) => {});      // so the game can move in time with the music

audio.play("jump");                            // a sound effect, now
audio.play("coin", { pitch: 2, volume: 0.7 }); // 2 semitones up, a little quieter
audio.ears(camera);                            // hear from the camera (any three.js camera)
audio.play("hit", { at: enemy });              // from where the enemy is, in 3D
```

The songs are ordinary music2 songs. So the developer, or their agent, edits them with `m2` (`m2 add-track`, `m2 clips`, `m2 render`, `m2 listen`), or opens them in the app to work by ear. Nothing here is a second format.

## 2. Sound effects

### A sound bank is a song

Each track of the sound bank is one sound effect, named by its key (`jump`). What it plays is its clip: one note or several (a coin's two notes, a hit's thud and crack). A track with several clips has several takes. `play()` picks one and never repeats the last, so a sound heard often doesn't sound like a machine.

- *Why a song:* the app, `m2` and agents already make, audition and edit tracks. A sound effect is an instrument playing a few notes, which is exactly a track.
- *The other choice:* a new file kind for sound effects. It would need its own editor, its own commands and its own docs.

### Baked at load, played by the browser

At load, a second Worker renders each track's clips on their own, at the song's rate, until each falls silent (RENDER-6a's −100 dBFS test, at most 10 s). It keeps each as an `AudioBuffer`. `play()` starts one with Web Audio's own player (`AudioBufferSourceNode`), so it sounds at the browser's next block (2.7 ms) plus the device's own delay. The baked buffers are kept in Cache Storage by the bundle's hash, so a second visit bakes nothing.

- *Why:* the stream's ring holds 85 ms of sound (WEB-7), too slow for a jump. A baked buffer has no queue. The research puts the limit for touch-to-sound at 20 to 70 ms ([research-landscape.md](research-landscape.md), section 4).
  - The buffer also goes straight into a 3D panner, and the browser resamples it to the device's rate for free.
  - It still is music2's sound, made from the sound design: only when it is made moves.
- *Why a second Worker:* a render holds its Worker, and the music would underrun meanwhile ([gaps.md](../../gaps.md) #64).
- *The cost:* the CPU to bake at load. That isn't measured on a phone yet: track `game-sfx` measures it.
- *The other choice:* play each effect through the live stream. That costs a ring's delay on every hit. It stays the way for held sounds whose sound follows the game (below).

### What `play()` takes

| Option | What it does |
|---|---|
| `pitch` | semitones, by playing the buffer faster or slower, as Howler's `rate` does (a tape sped up) |
| `volume` | 0 to 1, times the track's own level |
| `vary` | a random spread of pitch and volume for each play, such as 0.05 |
| `at` | a position, `{ x, y, z }` or any object with `getWorldPosition` (a three.js mesh); followed while the sound plays |
| `max` | the most copies at once (8 unless given); the oldest stops |

`audio.ears(camera)` moves the listener with any object that has a `matrixWorld`, each frame. So three.js is never imported, and any engine works. `audio.context` is the one `AudioContext`. A game that also uses three.js' own audio calls `THREE.AudioContext.setContext(audio.context)` first, so every sound shares it. three.js' per-frame ramps have caused stutter ([#17705](https://github.com/mrdoob/three.js/issues/17705)), so music2 sets the panner's values without ramps.

### Held sounds that follow the game (later)

An engine's hum whose pitch follows speed, or wind that grows with height, can't be baked. `audio.hold("engine")` will play the track's instrument live through the stream, a note held through `Msg::Live` (MON-7's live notes), with its sound moved by game values. It costs the ring's delay, which is fine for a sound that is held. It is its own later track, `game-held`.

## 3. Music that follows the game

The research's smallest useful set ([research-landscape.md](research-landscape.md), section 2) is listed below, as music2 would have it. FMOD, Wwise and Godot 4.3 each have it.

| A game needs | In music2 | New? |
|---|---|---|
| parts on a bar grid | the song's markers name its parts (`layout.json`, FMT-19); a part runs from its marker to the next | export carries the markers into the manifest |
| a part loops until the game moves on | the part is looped (`loop`, WEB-11) | no |
| a move on the beat | `to(part, { at })`: `"now"`, `"beat"`, `"bar"` or `"end"` (the part's end), landing at the part's start | yes: a seek at a beat or bar line, applied by the engine at that block line |
| layers | a track's level follows a game value (`db` in the mixer, as the mix is written today) | needs game values |
| game values | `value("danger", 0)` in song code: a named number the whole song can read, a level, a filter, a mix | yes: in `@m2/core`, one cell each (RENDER-22), listed by its name |
| a value moved smoothly | `set(name, v, { over })` | yes: the Worker steps the cell each block |
| stingers | a track of the music plays its clip on the next beat or bar, over the music | yes: its notes put at that beat, as a feed's are (FEED-1) |
| beat, bar and part events | `on("beat" \| "bar" \| "part", f)`, with the `AudioContext` time it sounds at | yes: from the transport, sent ahead with its exact time |
| ducking | `duck()` in the song's code, following a game value | no |
| notes from the game | feeds (WEB-14), as today | no |

**Left for later:** crossfades between two parts sounding at once, which needs two transports, and bridge clips. A writer can mark a bridge as its own short part and move to it first. Tempo that follows a game value comes later too.

- *Why markers:* a musician names parts in the app already, and `m2 sections` takes a marker's name. No new idea for the writer.
- *Why `value()`:* today a knob's id is where it is written (`song.ts#1/@db`). A game, and the agent writing it, needs a name that stays when the code moves.

## 4. Every browser where games are played

The web engine is checked in Chrome only. Games are played on iPhones, in Safari and in Firefox, and often on hosts that can't send COOP and COEP.

| Problem | The research | What music2 does |
|---|---|---|
| no cross-origin isolation | GitHub Pages can't send the headers; Discord Activities can't; itch.io's option fails in Safari | the `MessagePort` path (WEB-10) is the games' normal path: its latency and underruns measured, in every suite |
| a forced `sampleRate` | the spec lets the browser resample "possibly by a large amount" of latency; WebKit has bugs with forced 44.1 kHz | the context runs at the device's rate; the engine renders at the song's and resamples at the boundary in its Worker, with the app's own resampler (RENDER-31, `core/play/src/resample.rs`). WEB-10's refusal goes |
| iOS unlock and life | unlock on `click`, `keydown` or `touchend`, not `touchstart`; the silent switch mutes Web Audio unless `navigator.audioSession.type = "playback"`; the context goes `"interrupted"` after a call | `start()` owns all of it: the audio session where there is one, a resume after an interruption, and sound paused while the page is hidden |
| WebAssembly memory on iOS | shared memories with a 2 GB maximum fail on iOS 16; Godot found 256 MB works | small maximums, memories not shared on the `MessagePort` path, checked in WebKit |
| bundlers | only a literal `new Worker(new URL("./w.js", import.meta.url))` is found; no bundler finds an AudioWorklet (Tone.js and Elementary load theirs from a Blob) | the literal form, written in place; the worklet's code inlined and loaded from a Blob; checked by building a page with Vite 5 to 8, webpack 5 and Parcel. esbuild finds no worker at all, so the guide says what to copy |
| Firefox and Safari bits | Part 2 measured Chrome 133 and Node 24 only | the `web` suites run in Playwright's Firefox and WebKit; an iPhone check by the owner, as the swipe probe was |

## 5. `m2` on npm

A game's build turns `audio/music/` into a web bundle with `m2 export --web`. Today `m2` comes with the app, for the Mac (Apple silicon) and Linux.

**Native first:** one package for each platform, as esbuild, Biome, oxc and TypeScript 7 ship theirs ([research-packaging.md](research-packaging.md), section 1). `@music2/web` lists `@music2/cli-darwin-arm64` and `@music2/cli-linux-x64-gnu` in `optionalDependencies`, each with its `os`, `cpu` and `libc`, so npm installs only the one that runs. Each carries `m2`, std and music2's own packs (about 2.5 MB of sounds, as the app carries them). The release workflow already builds that `m2`.
- A small launcher, the package's `bin`, runs it. When the platform package is missing it says why and what to run, as TypeScript 7's launcher does. That happens with a lockfile made on another OS, or `--omit=optional`.
- There is no install script: npm 12 runs none without the user's approval.

**WebAssembly next:** the same `m2` compiler built to WebAssembly, for Windows and for coding tools that run in a browser (StackBlitz and Bolt run no native code). rquickjs lists `wasm32-wasip1`, and `oxc` builds for WebAssembly. Linking them with music2's own crates hasn't been tried. That is the [web engine note](../live/web-engine.md)'s decision 4, and later it also lets song code run in the page.

- *Why both:* native ships with what the release already builds, with every `m2` command an agent uses. WebAssembly reaches every OS, but its first link is a risk of its own, and running in Node it is slower.
- *The other choice:* WebAssembly only. That is one artifact for every OS, but nothing ships until that link works.

## 6. The Vite plugin

`@music2/web/vite` gives `import url from "../audio/music?music2"`:
- **In `vite dev`:** it runs `m2 export --web` into a cache, serves the bundle from the dev server, and watches the folder. When a song changes it exports again and tells the page, which opens the song again. Later the engine swaps the new plan in while the game plays.
- **In `vite build`:** it writes the bundle's files as assets (`this.emitFile`) and gives the folder's URL.
- **Without Vite:** `m2 export audio/music --web public/audio/music`, then the URL.

Vite 8 fixed the dependency pre-bundling that broke `new URL(…, import.meta.url)` in a package. On Vite 5 to 7 the plugin adds `@music2/web` to `optimizeDeps.exclude` itself.

## 7. Docs for agents

The best evidence is Vercel's eval of 2026-01-27. An agent with no docs passed 53% of tasks. With a skill it passed 53%, or 79% when told to use it. With an 8 KB docs index in `AGENTS.md`, always loaded, it passed 100%. Next.js now ships its docs inside its npm package and writes a managed block into the project's `AGENTS.md` ([research-packaging.md](research-packaging.md), section 4). Claude Code reads `AGENTS.md` when a project has no `CLAUDE.md`.

So:
1. **The docs come in the package**, matched to its version: `node_modules/@music2/web/docs/`, the guide's game pages and the API.
2. **`m2 agents` writes a block** into the project's `AGENTS.md`, or its `CLAUDE.md` when it has one, between `<!-- BEGIN:music2 -->` and `<!-- END:music2 -->`. The block is at most 8 KB:
   - what music2 is;
   - the API in a few lines;
   - the rules (sound starts from a click; a sound effect is a track; a part is a marker);
   - the `m2` commands;
   - where each doc is.
3. **Errors say the fix first**, in plain words, as music2's already do.
4. **An example game:** `examples/web-game/`, built with Vite and three.js. It has music with two parts and a game value, and four sound effects, one of them in 3D. A browser suite builds it and plays it.
5. **`llms.txt`** on the guide's website.
6. **The test that counts**, as the docs dogfood test of 2026-11-16 ran.
   - A fresh agent gets an empty Vite and three.js game, `@music2/web` from a local tarball, and nothing else.
   - It gets seven requests a developer would make: "add music that gets tense near enemies", "a jump sound", "a coin sound that doesn't repeat", "a boss part", "a 3D explosion", and two more.
   - Every dead end is fixed in the docs or the API, then the test runs again until it hits none.

A Claude Code plugin with skills can come later. The evidence says the always-loaded block does more.

## 8. Sounds for games

An agent copies what it sees. So a template, `m2 new --template game-sounds`, gives a sound bank of about twelve designed effects: UI clicks, a coin, a jump, a hit, a laser, an explosion, footsteps and a power-up. Each is built from music2's own instruments and effects. The research found that players accept synthesised sound as a retro style, not as realism. So the realistic ones (the explosion, footsteps) are judged by the owner's ears against real recordings, as the instruments were. Big sampled instruments such as the grand piano (306 MB) need small web versions first: the web player note's `web-samples`.

## Decisions (accepted, 2026-12-07)

1. **One package, `@music2/web`**: the player, `gameAudio`, the Vite plugin (`@music2/web/vite`) and `m2` (from its platform packages). The npm organisation is `music2`, which the owner makes on npmjs.com. The scope was free on 2026-12-07.
   - *Why:* the compiler and the engine must agree on the bundle format, the IR and the kernel ABI. One version number keeps them together, and an agent installs one thing.
   - *The other choice:* the unscoped name `music2`. npm may refuse it as too close to `music`, and the platform packages need a scope anyway.
2. **Sound effects are baked at load** in a second Worker and played by the browser. Pitch works like a tape's speed, and a track's clips are its takes.
3. **A sound bank is a song**, one track a sound effect.
4. **Parts are markers.** Moves land on beat, bar or part-end lines, game values are `value()` in `@m2/core`, and a stinger is a track's clip.
5. **Pages without isolation are the normal case**, and the engine resamples to the device's rate.
6. **`m2` ships native first** (Mac on Apple silicon, Linux x64). The WebAssembly build comes next, for Windows and browser coding tools.
7. **Agent docs:** the docs inside the package, a managed `AGENTS.md` block written by `m2 agents`, an example game, and the dogfood test before publishing.
8. **First publish** waits for Firefox and Safari to pass, the example game, and a clean dogfood test. It goes out by trusted publishing from GitHub Actions, and publishing stays the owner's call.

## As built: departures

| Date | The note said | Built | Why |
|---|---|---|---|
| 2026-12-08 | `start()` owns iOS unlock: sound starts at a `click`, `keydown` or `touchend`, and `play()` and `start()` refused a call outside one, and a touch's start, in words (WEB-10, WEB-18) | neither refuses for the autoplay rule: called outside a gesture the browser counts, each **waits** and starts at the page's next `click`, `keydown` or `touchend`, the context made or resumed inside that event, and the console says so once (track `iphone-start`; WEB-10, WEB-18, GAME-20). A sound effect played while `start()` waits is dropped | the owner's iPhone check (iOS 18.7) showed an iPhone counts a tap's end only for a quick tap, not a touch held a moment: refused there, with nothing trying again, the owner tapped many times before sound came, and a game played with a held stick would never have had any. Howler.js, Phaser and PixiJS's sound wait for the next gesture in the same way |

## Risks

| Risk | What would show it | Measured? |
|---|---|---|
| A phone can't run the music live and bake too | a mid-range Android phone and an iPhone playing the example game | no |
| Safari's audio life (interruptions, the silent switch, memory after reloads) | the WebKit suites; the owner's iPhone | partly: the owner's iPhone, 2026-12-10 (the silent switch, Siri, a locked screen, headphones); a real call, `/isolated/` and memory after reloads not yet |
| The `MessagePort` path underruns under a busy game | `web-play` with a page that draws WebGL on the main thread | no |
| Bundlers don't find the Worker | the bundler suite | no: `here()` in `player.mjs` probably hides both files from them today |
| Firefox's or Safari's floats give other bits | the bits suites in each | no |
| Baking at load is slow for big banks | the time to bake the template's twelve effects, on a phone | no |
| Linking the WebAssembly `m2` | a probe that builds `m2-script` for `wasm32-wasip1` and compiles the starter's IR byte for byte | no |
| The download: the engine is 0.93 MB compressed | Poki allows 5 MB before the game starts; the engine's size printed by the release check | yes, for the engine |
| Synthesised effects heard as cheap | the owner's ears, against real recordings | no |

## The build, in small tracks

| Track | What | Its test, first |
|---|---|---|
| `web-bundlers` | literal URLs, the worklet from a Blob; works under Vite 5 to 8, webpack 5 and Parcel | a suite that builds a small page with each and plays it |
| `web-browsers` | the `web` suites in Firefox and WebKit; the `MessagePort` path measured, with WebGL busy | the bits and play suites in each browser |
| `web-resample` | the device's rate (RENDER-31 on the web) | a 44.1 kHz context plays a 48 kHz song with the app's resampled bits |
| `web-life` | unlock, the audio session, interruptions, a hidden page | WebKit suites that suspend and interrupt the context |
| `game-sfx` | the sound bank, baking in a second Worker, `play()`, takes, limits, the cache, 3D (`at`, `ears`) | a bank's bakes against `m2 render` of each track alone; `play()` starts within one block |
| `game-values` | `value()` in `@m2/core`, controls by name, `set(…, { over })` | a value moves a layer's level, by name, in the app and on the web |
| `game-music` | parts from markers, `to()`, stingers, beat, bar and part events | a move at `"bar"` lands on the bar line's frame; a stinger on the beat's |
| `npm-cli` | platform packages from the release builds; the launcher and its words | a tarball installed in a scratch game on each OS; a missing platform package explained |
| `vite-plugin` | `?music2`, dev export and watch, build assets | the example game built and played by a suite |
| `game-docs` | docs in the package, `m2 agents`, the example game, the guide page, `llms.txt`; then the dogfood test | the dogfood test's dead ends, counted to zero |
| `game-sounds` | the game sounds template | the owner's ears |
| `web-compiler` | `m2` built to WebAssembly | the starter's IR, byte for byte, from Node |
| publish | `@music2/web` on npm | the owner's call; ready in 0.5.0 (track `release-0.5.0`) |

**Later:** held sounds (`game-held`), crossfades and bridges, song code in the page, web versions of big sampled instruments, a React Three Fiber helper, and a Claude Code plugin.
