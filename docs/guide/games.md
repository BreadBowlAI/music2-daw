# Sound and music for a web game

**In short**
- `@music2/web` gives a web game its music and its sound effects. You write both as music2 songs, folders in the game's own repo, and the game plays them live in the browser.
- Install it with `npm install @music2/web`. It works with any build tool, or none: export each song into the game's public folder and give `gameAudio` its address ([Any build tool](#any-build-tool)). With Vite, its plugin is a shortcut: import each song's folder with `?music2` at the end, and it makes the bundles for you.
- The music loops by itself, and follows the game: it moves between parts on the beat, a game value brings a layer in, and a stinger plays over it.
- Sound effects play at once. A sound bank is a song: each track is one sound effect, and each clip on it is one take.
- In a three.js game, sounds play in 3D: hear from the camera with `ears(camera)`, play from a mesh with `{ at: mesh }`.
- A browser starts sound only at a click, a key press or a quick tap's end: call `audio.start()` from one, such as a Start button's click. Called anywhere else, it waits for the player's next tap, click or key press. Once it has run, `play()` and the music sound from any event.
- The player's volume, for an options menu: `audio.setVolume({ master, music, sounds, muted })`.
- Load more while the game runs, from any site: `audio.load({ music, sounds, files })` loads a level, with a loading bar, at the page's load too (it needs no click), and `level.free()` lets it go; plain MP3, M4A and WAV files play as sound effects too. A game whose first level is all its audio starts with `gameAudio()`, nothing in it. A file on another site needs that site's CORS rule ([Loading from anywhere](#loading-from-anywhere)).
- A sound is built from std's blocks, in a track's code: [a table](#building-blocks-std) says what each does, with an example.
- `vite build` makes the whole game, its songs too. For GitHub Pages set `base: "./"`, and build on a computer `m2` runs on ([Hosting](#hosting)).
- A whole small game to copy from: `node_modules/@music2/web/examples/three-game/` once installed, or [on GitHub](https://github.com/BreadBowlAI/music2-daw/tree/main/core/web/examples/three-game).

| Word | Meaning |
|---|---|
| song | a music2 song: a folder of TypeScript (how it sounds) and JSON (what plays) |
| track | one instrument's part of a song, named by its key, such as `jump` |
| clip | a stretch of notes on a track |
| sound effect | a short sound the game plays when something happens: a jump, a coin, a hit |
| sound bank | a song whose tracks are the game's sound effects, one track each |
| take | one clip of a sound effect's track: one way it sounds. A sound with two takes plays one, then the other |
| bake | make each take into sound once, as the game loads, so it plays at once |
| part | a stretch of the music the game moves between (explore, fight), named by a marker |
| marker | a name at a beat on a song's timeline, kept in its `layout.json` |
| beat, bar | a beat is a quarter note, counted from 0; a bar is 4 beats in 4/4, counted from 1 |
| game value | a number the game sets, such as how dangerous it is now, which the song reads |
| layer | a track a game value brings in or takes out: the drums join as danger rises |
| stinger | a short phrase played over the music from the next beat or bar: a win, a death |
| listener | where the player hears from in a 3D scene: the camera |
| web bundle | the folder music2 makes from a song for a page to play: `npx @music2/web export`, or the Vite plugin, makes it |
| build tool | a program that gathers a game's code into a few files for the web: Vite, webpack, Parcel, esbuild; Next.js has its own |
| level | music, a sound bank and files loaded together and freed together: `audio.load()` |
| plain file | an audio file music2 didn't make (MP3, M4A, WAV), played as a sound effect |
| CORS | the rule that a page may read a file from another site only when that site's server says so |
| std | music2's toolbox: the blocks a sound is built from, such as oscillators, envelopes, filters and levels ([below](#building-blocks-std)) |

## Install

```bash
npm install @music2/web
npx @music2/web --version
```

- `@music2/web` is the player, its Vite plugin, and `m2`, music2's command line, for this computer: a Mac with Apple silicon, or Linux on x64. On Windows, use WSL (Linux inside Windows).
- `npx @music2/web` runs that `m2`: it is the package's one command. Run it in the game's folder, or a folder inside it, after `npm install`: then it needs no network.
- Write it so, never `npx m2`. npm has an unrelated package called `m2`, which `npx m2` would fetch and run wherever `@music2/web` isn't installed, without asking in a script.
- Any build tool works: Vite, Next.js, webpack and Parcel carry its engine by themselves; esbuild and Rollup with one command more ([Any build tool](#any-build-tool)). A browser suite tries each with a tiny page ([the table](web-page.md#build-tools)).

## Tell your coding agent

```bash
npx @music2/web agents
```

It writes music2's block into the game's `AGENTS.md`, between the lines `<!-- BEGIN:music2 -->` and `<!-- END:music2 -->`: what music2 is, its API in a few lines, the rules that trip agents, the `m2` commands, and where these docs are in `node_modules`. A coding agent reads that file before it starts.

- A game with a `CLAUDE.md` and no `AGENTS.md` gets the block in `CLAUDE.md`: Claude Code reads `AGENTS.md` only where there is no `CLAUDE.md`.
- It changes only the block. Run it again after you update `@music2/web`; when the block is up to date, it changes nothing.

## The folder layout

```text
my-game/
  audio/
    music/          the music: a music2 song
    sounds/         the sound bank: a music2 song, one track per sound effect
  src/main.ts       the game
  index.html
  vite.config.ts    plugins: [music2()]
  AGENTS.md         music2's block, from npx @music2/web agents
```

Make the two songs:

```bash
npx @music2/web new audio/music
npx @music2/web new audio/sounds --template game-sounds
```

- `audio/music` starts as the Starter beat, a song that plays: A minor, 116 BPM, 8 bars, the chords Am, F, C, G, a bar each, twice. Its `song.ts` says so, and its key is set, in `data/arrangement.json`.
- `audio/sounds` starts as twelve designed game sounds, one track each (`click`, `hover`, `coin`, `jump`, `powerup`, `laser`, `hit`, `explosion`, `footstep`, `door`, `pickup`, `lose`), balanced in its mixer. Keep the ones you want, change them, add your own. `--template empty` starts with no tracks.
- To drop sounds, name them: `npx @music2/web delete-track audio/sounds door hover laser`. Each is its own change, so `undo` takes back the last; a name that isn't a sound of the bank deletes nothing. Then fix the comments in its `song.ts` that still name them. A sample (a recording) a dropped sound played stays in the song's `assets/` folder, with a `.json` note beside it, and `delete-track` names it. The game never downloads it, as a web bundle carries only what a track plays; `npx @music2/web delete-data audio/sounds assets/door.wav` takes it out of the repo too, with its note.
- A pack no sound plays any more stays in the song's `music2.toml` (`@m2/synths`, once the last sound made with it is gone). Leave it: it costs the game nothing, as a web bundle carries only the kernels of what plays, and each of music2's own packs comes with `m2`, so nothing is downloaded for it.
- Keep the songs outside `src/`. A song's TypeScript runs in `m2` when it builds the song, never in the game, so the game's own TypeScript must not check it.
- Each song gets its own `AGENTS.md`, about working on that song.
- After each change to a song, run `npx @music2/web check audio/music`: it builds the song and says what is wrong.
- A command that changes a song ends with `(revision 2, …)`, and some that read it start with `revision 1`. The revision counts the song's versions since it was opened: with the app closed, each command opens the song afresh, so it reads revision 1, and its change makes revision 2, every time. Nothing to act on.
- `--as <your name> --why "<a few words>"`, last on a command that changes a song, name the change in the song's undo history: `npx @music2/web undo audio/music --as <your name>` takes back your newest one. They are optional. While the app has the song open, its musician sees them there too.

A song's folder:

| Path | What it is |
|---|---|
| `song.ts` | the mix: which tracks play, how loud |
| `tracks/` | one file per track: its instrument and effects |
| `data/` | what plays: each track's clips and notes, as JSON; `data/arrangement.json` holds the tempo |
| `layout.json` | the tracks' order and colours, and the markers. Never heard |
| `music2.toml` | the song's name, and the packs its code uses |
| `music2.lock` | the exact version of each pack. Written by music2: never edit it |
| `.music2/` | this computer's own state. Never touch it |

[How a song is written](code.md) says more.

## Any build tool

A game built with any tool, or none, plays its songs in three steps. Vite's plugin does the first two for you ([The Vite plugin](#the-vite-plugin)).

1. **Export each song** into the game's public folder, the one your build tool copies as it is (`public/` for Vite, Next.js and most others). While you work, `--watch` makes the bundle again each time you save a change to the song; run one for each song, beside your dev server, and reload the page to hear a change:

```bash
npx @music2/web export audio/music --web public/audio/music --watch
npx @music2/web export audio/sounds --web public/audio/sounds --watch
```

2. **Give `gameAudio` their addresses**, the folders' on your site:

```ts
import { gameAudio } from "@music2/web";

const audio = await gameAudio({ music: "/audio/music/", sounds: "/audio/sounds/" });
```

3. **Only with esbuild or Rollup**, which don't carry the engine's two files (`engine.wasm`, and its Worker): copy them into the public folder, and say where they are before `gameAudio`. Next.js, webpack and Parcel carry them by themselves, as Vite does.

```bash
npx @music2/web copy-engine public/music2-web
```

```ts
import { engineFiles, gameAudio } from "@music2/web";

engineFiles("/music2-web/"); // where copy-engine put the engine, as the site serves it
const audio = await gameAudio({ music: "/audio/music/", sounds: "/audio/sounds/" });
```

- Without `--watch`, `export` writes only into a new, empty folder: for a build on CI, delete the old one first. With `--watch`, it replaces the bundle it made before.
- `copy-engine` again after each update of `@music2/web`: the game's script and its engine must be one version. In the build script, it never forgets.
- In React or Next.js, open the audio in an effect, and close it when the component goes; in Next.js, in a client component (`"use client"`): [React and Next.js](web-page.md#react-and-nextjs).
- Each tool, and what it needs, is in [a table](web-page.md#build-tools), each tried by a browser suite with a tiny page.

## The Vite plugin

A shortcut for a game built with Vite: it makes each song's bundle as the game builds, from the song's folder, so you never run `export` yourself.

```ts
// vite.config.ts
import music2 from "@music2/web/vite";
import { defineConfig } from "vite";

export default defineConfig({ plugins: [music2()] });
```

Then the game imports a song's folder with `?music2` at the end, and gets its web bundle's address, a string:

```ts
import music from "../audio/music?music2";

console.log(music); // "/assets/music-1a2b3c4d/" after vite build
```

With TypeScript, add `"@music2/web/client"` to `types` in `tsconfig.json`, beside what is there (Vite's own `"vite/client"`), so TypeScript knows such an import is a string. This is the example game's:

<!-- three-game: tsconfig.json -->
```json
{
  "compilerOptions": {
    "target": "es2022",
    "module": "esnext",
    "moduleResolution": "bundler",
    "lib": ["es2022", "dom"],
    "strict": true,
    "noEmit": true,
    "skipLibCheck": true,
    "types": ["vite/client", "@music2/web/client"]
  },
  "include": ["src"]
}
```

- Add to what `types` has, never replace it: it names the packages whose types TypeScript loads for the whole game, and one left out isn't loaded. A Vite game starts with `"vite/client"` there.
- **No `types` in `tsconfig.json`?** Then TypeScript loads no package's types for the whole game: `[]` is the default since TypeScript 6. Add one line to a `.d.ts` file in `src/` (Vite's `src/vite-env.d.ts`, or a new `src/music2.d.ts`): `/// <reference types="@music2/web/client" />`. Or add a `types` list, as above. Either way, a package the game imports, such as `three`, finds its types; only a name the game uses without importing it (`process`, from `@types/node`) needs its package in `types`, or a reference line of its own.
- To check the game's types, install TypeScript in the game, and for a three.js game three.js's types too, as the example does: `npm install --save-dev typescript @types/three`. Give `@types/three` the version of `three` (`three` 0.187, `@types/three` 0.187). Then `npx tsc` checks it (with `noEmit`, as above, it writes nothing). Without `@types/three`, `npx tsc` stops at three's import: "Could not find a declaration file for module 'three'" (TS7016). Without TypeScript installed, `npx tsc` fetches and runs npm's unrelated package `tsc`: the same trap as `npx m2`.

| When you run | What the plugin does |
|---|---|
| `vite` (the dev server) | makes each song's bundle as the page first loads it, and again each time you save a change to the song: the page reloads with the new sound. A song that doesn't build shows `m2`'s words, with the file and line, over the page |
| `vite build` | puts each song's files in `dist/assets/<name>-<hash>/`. `<hash>` changes whenever the song does, so a host may keep the files for ever |

## Start: gameAudio and start()

`gameAudio` is one object for the whole game: the music, the sound effects, and the one `AudioContext` they play through. It opens both songs at once, and bakes every sound effect as the game loads. Start a game this way, as the example game does:

```ts
import { type GameAudio, gameAudio } from "@music2/web";
import music from "../audio/music?music2";
import sounds from "../audio/sounds?music2";

// The game draws from its first frame, while the sound loads.
function frame() {
  // … move and draw the game …
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);

// In index.html: <button id="start" disabled>Loading…</button>
const button = document.querySelector("#start") as HTMLButtonElement;
let audio: GameAudio | null = null;
try {
  audio = await gameAudio({ music, sounds });
} catch (e) {
  console.warn("The game plays without sound:", e); // a browser that can't play music2
}
button.textContent = "Play";
button.disabled = false;
button.addEventListener("click", async () => {
  await audio?.start(); // sound starts only from a click, a key press or a tap's end
  await audio?.music?.play(); // start() plays no music; play() plays it, looping
  button.remove();
  // … start the game …
});
```

- **Draw first.** `await gameAudio(…)` waits for both songs to open and every sound effect to bake: the engine (about 1.1 MB as a host sends it) and each song's files on a first visit, then the baking (half a second or so for the twelve sounds of the game sounds template, on music2's test server; a second visit bakes nothing). Start the game's frames before it, so the scene shows while it loads.
- **Start stays disabled** until `gameAudio` settles: `start()` and `play()` need it.
- **Sound starts at the click.** A browser starts sound only at a click, a key press or a quick tap's end, so a Start button (or the first click or key) is the place for `start()`: the sound starts at once. Called anywhere else, as the game loads or from `touchstart`, `start()` doesn't fail: it waits for the player's next tap, click or key press, and says so once in the browser's console. An iPhone doesn't count the end of a touch held a moment (a virtual joystick's) as a tap: `start()` called there waits for the next quick tap.
- **Then sound plays from anywhere.** Once `start()` has run, `audio.play()` and the music's `play()` sound at once from any event or none: a timer, a level's `ready()`, a `touchstart`. Only before `start()` does a call wait for a click.
- **Silent where it can't.** A browser that can't play music2 (an old one, with no AudioWorklet) makes `gameAudio` throw, saying what it lacks. The `catch` leaves `audio` null, and the game plays on without sound: every call is then `audio?.…`. Without the `try`, such a browser stops the game before its Start button works.
- The rest of this page writes `const audio = await gameAudio(…)`, to keep each example short.

The music loops by itself: `play()` plays its first part over and over, or, when it has no parts (no markers), the whole song, to the end of its last bar. Background music never stops after one pass. `to()` moves it to another part ([below](#music-parts-and-to)), and `gameAudio({ music, loop: false })` plays it once.

| Option of `gameAudio` | What it is |
|---|---|
| `music` | the music's address: what `?music2` gives |
| `sounds` | the sound bank's address. Give `music`, `sounds`, `files`, any of them, or none: `gameAudio()` loads nothing, and every level comes from `audio.load()` ([below](#loading-from-anywhere)) |
| `files` | plain audio files, each a sound by its name: `{ roar: "/audio/roar.mp3" }` ([below](#loading-from-anywhere)) |
| `progress` | a function told how far the loading is, for a loading bar ([below](#the-loading-bar)) |
| `signal` | an `AbortController`'s signal: stops the loading |
| `maxSeconds` | the longest a plain file may be, in seconds: 120 unless given |
| `context` | your own `AudioContext`; without it, one is made at the speakers' own rate |
| `hidden` | `"pause"` (unless given): the sound pauses while the page is hidden; `"play"`: it plays on |
| `seed` | a whole number: the same random takes and spreads each run, for tests |
| `cache` | `true` (unless given): keep the files and the baked takes in the browser, so the next visit is fast |
| `loop` | `true` (unless given): the music loops, its first part, or the whole song when it has no parts. `false`: it plays once, then stops |
| `refDistance`, `rolloffFactor`, `maxDistance`, `distanceModel` | how every sound played in 3D gets quieter with distance ([below](#how-loud-with-distance)) |

| What it gives | What it is |
|---|---|
| `audio.start()` | starts sound. Call it from a `click`, `keydown` or `touchend` handler, before anything plays, and the sound starts at once. Called anywhere else, it waits for the player's next tap, click or key press, and a sound effect played meanwhile plays nothing. Once it has run, `play()` and the music sound from any event. Calling it again does no harm |
| `audio.play(name, options)` | plays a sound effect now ([below](#play-and-its-options)) |
| `audio.load(items, options)` | loads more in the background, a level ([below](#loading-from-anywhere)). It needs no click: call it at the page's load |
| `audio.ears(camera)` | hears from the camera, in 3D ([below](#3d-with-threejs)) |
| `audio.setVolume({ master, music, sounds, muted })` | the player's volume, for an options menu ([below](#volume-the-options-menu)) |
| `audio.volume` | the volume as last set: `{ master, music, sounds, muted }` |
| `audio.music` | the music: `play()`, `stop()`, `to()`, `set()`, `stinger()`, `on()`; null without `music` |
| `audio.sounds` | the sound effects' names, sorted: every one the game can play now |
| `audio.context` | the one `AudioContext` everything plays through |
| `audio.close()` | stops everything and lets it go |

`audio.music` is a song, as [A song in your web page](web-page.md#what-a-song-does) tells: every call it has works here too.

### Which browsers and iPhones play it

| Browser | Plays the sound |
|---|---|
| Chrome, Edge and Firefox, on a computer or Android | yes. Tested: Chrome 133 and Firefox 158 |
| Safari, and every browser on an iPhone or iPad (all of them run Safari's engine, WebKit) | from iOS 15.1 and Safari 15.1, worked out below. Tested: today's WebKit (WebKitGTK 2.52, on Linux), and one real iPhone by hand (Safari 27.3, December 2026) |

The oldest iPhone whose sound plays runs **iOS 15.1**: an iPhone 6s, 6s Plus or SE (1st generation), or newer. That is the newest of the versions in which Safari on iOS added what `@music2/web` needs, by [MDN's browser compatibility data](https://github.com/mdn/browser-compat-data):

| What `@music2/web` needs | Safari on iOS has it since |
|---|---|
| AudioWorklet (`AudioWorkletNode`), `new AudioContext({ latencyHint })`, and Web Audio's nodes made with `new` (`new GainNode(…)`) | 14.5 |
| a Worker that is a module (`new Worker(url, { type: "module" })`) | 15 |
| WebAssembly's bulk memory, non-trapping float-to-int conversions and reference types, which music2's engine uses | 15.1 |
| `crypto.subtle`, to check each file's hash (over https only) | 11 |
| Cache Storage, to keep the files for the next visit (without it, each visit downloads them again) | 11.3 |

- **The silent switch** is passed by `navigator.audioSession`: since iOS 16.4 by MDN's data (a WebKit engineer has said 17). On an older iPhone, a game plays its sound only with the switch off. iOS 16 runs on an iPhone 8, 8 Plus or X, or newer.
- **Vite builds a game for iOS 16.4 and newer** unless told (its default `build.target`, `"baseline-widely-available"`). For an older iPhone, set `build: { target: ["es2022", "safari15"] }` in `vite.config.ts`. That build isn't tested.
- What is tested: every suite of `@music2/web` in Chrome and Firefox, and in WebKit as WebKitGTK 2.52 on Linux, with the same sound as Chrome, bit for bit. No real iPhone, no Mac Safari and no older WebKit has run them. One iPhone (Safari 27.3) passed [the iPhone check](#the-iphone-check) by hand: a held touch and a quick tap, the silent switch, Siri, a locked screen and Bluetooth headphones. Every version above is MDN's data, not a test. A page to try a game's music on an iPhone by hand comes with the package: [The iPhone check](#the-iphone-check).
- A browser without what it needs throws from `gameAudio` ("This browser can't play music2 songs: it has no AudioWorklet."), and the game above plays on, silent.

## Volume: the options menu

A game's options menu has a slider for everything, one for the music and one for the sound effects, and a mute. `setVolume` sets them, and `volume` says what they are:

```ts
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2";
import sounds from "../audio/sounds?music2";

const audio = await gameAudio({ music, sounds });

// In index.html, three sliders and a box:
// <input id="master" type="range" min="0" max="1" step="0.01"> (and "music", "sounds")
// <input id="mute" type="checkbox">
const keep = () => localStorage.setItem("volume", JSON.stringify(audio.volume));
try {
  audio.setVolume(JSON.parse(localStorage.getItem("volume") ?? "{}")); // the player's, from last time
} catch {
  // none kept yet
}
for (const name of ["master", "music", "sounds"] as const) {
  const slider = document.querySelector(`#${name}`) as HTMLInputElement;
  // The volume is the slider's value squared, so the slider feels even along its length; the
  // square root puts a kept volume back where the player left the slider.
  slider.value = String(Math.sqrt(audio.volume[name]));
  slider.addEventListener("input", () => {
    audio.setVolume({ [name]: Number(slider.value) ** 2 });
    keep();
  });
}
const mute = document.querySelector("#mute") as HTMLInputElement;
mute.checked = audio.volume.muted;
mute.addEventListener("change", () => {
  audio.setVolume({ muted: mute.checked });
  keep();
});
```

| `setVolume` takes | What it is |
|---|---|
| `master` | everything the game plays, from 0 (silent) to 1 (as the songs are). 1 unless set |
| `music` | the music, 0 to 1 |
| `sounds` | the sound effects, 0 to 1 |
| `muted` | `true` silences everything and keeps the three as they are; `false` brings them back |

- Give any of them, at any time, before `start()` too. Each moves to its new value smoothly, in about 60 ms, so a slider dragged or a mute clicked never clicks.
- `audio.volume` is what they are now, `{ master, music, sounds, muted }`: keep it, as above, and give it back at the next visit.
- A volume is a level, as `play()`'s `volume` is: 0.5 is 6 dB down, which sounds a little more than half as loud. So the example squares the slider's value: half way along is a quarter, 12 dB down, and the slider feels even along its length. It puts a kept volume back with the square root, `Math.sqrt(audio.volume[name])`, so the slider comes back where the player left it. Square it one way only, and a slider left half way comes back a quarter of the way.
- It is the player's. Balance the music against the sound effects in the songs themselves ([below](#how-loud-the-music-against-the-sound-effects)), so every slider starts at 1.
- It refuses a key it doesn't take, a volume outside 0 to 1, and `muted` that isn't `true` or `false`, changing nothing.
- three.js's own `Audio` and `PositionalAudio` go past it: set their volume with three.js.

## Sound effects: a sound bank

A sound bank is a music2 song:

- **Each track is one sound effect**, named by its key: the track `jump` is `audio.play("jump")`.
- **Each clip on a track is one take.** A sound with several takes plays one of them each time, never the one it played last, so a sound heard often doesn't sound like a machine. With two takes that rule makes them take turns, A, B, A, B, which a player hears too: give a sound heard often three takes or more, or a little `vary` ([below](#play-and-its-options)), or both.
- **A take** is what the bank plays when only that clip sounds: from the clip's start until it falls silent (10 s at most). So start a take's notes at its clip's start, or it starts with that silence.
- **Its level is the track's channel in the bank's mixer**, in `song.ts`: a quiet coin, a loud hit. Where a clip sits on the timeline doesn't matter.
- **Where a new take goes**: anywhere on its sound's track, as the game plays each take alone. Put it where nothing else plays, so the bank, played as a song, plays one sound at a time, and `listen --bars` measures the take alone: just after the sound's own takes when there is room before the next sound, else after the bank's last sound, which is always free (from bar 14 in the game sounds template, whose `song.ts` says so).

This is the example game's sound bank. Its mixer:

<!-- three-game: audio/sounds/song.ts -->
```ts
// The game's sound bank. Each track is one sound effect, named by its key ("jump"), which the game
// plays with audio.play("jump"). Each clip on a track is one take: play() picks one, never the
// one it played last. Each sound's level is set here, in the mixer.

import { db, song } from "@m2/core";
import { mixer } from "std/mix";
import coin from "./tracks/coin";
import explosion from "./tracks/explosion";
import hit from "./tracks/hit";
import jump from "./tracks/jump";

export default song(() =>
  mixer({
    jump: { in: jump.out, db: db(-6) },
    coin: { in: coin.out, db: db(-4) },
    hit: hit.out,
    explosion: explosion.out,
  }),
);
```

Its coin, a track that plays a pluck:

<!-- three-game: audio/sounds/tracks/coin.ts -->
```ts
import { hz, track } from "@m2/core";
import { synth } from "@m2/synths";

// A bright pluck, two notes up: the classic coin. It has two clips, so two takes.
export default track("coin", { name: "Coin" }, ({ lane }) => synth.pluck(lane.notes("notes"), { brightness: hz(8000) }));
```

And the coin's two clips, two takes, each two notes up. Inside a clip, a note's `start` counts from the clip's start, in beats:

<!-- three-game: audio/sounds/data/coin/notes.json -->
```json
{"clips": [
  {"id": "coin0001", "start": 4, "length": 1, "notes": [
    {"pitch": "B5", "start": 0, "length": 0.1, "velocity": 0.9},
    {"pitch": "E6", "start": 0.125, "length": 0.4, "velocity": 0.9}
  ]},
  {"id": "coin0002", "start": 8, "length": 1, "notes": [
    {"pitch": "C6", "start": 0, "length": 0.1, "velocity": 0.9},
    {"pitch": "G6", "start": 0.125, "length": 0.4, "velocity": 0.9}
  ]}
]}
```

Make a sound effect with `npx @music2/web`: add a track with its key, write its clips, check it, and measure it.

```bash
npx @music2/web add-track audio/sounds @m2/synths:synth-pluck --key coin --name Coin
echo '{"op": "set", "module": "coin", "lane": "notes", "put": [{"start": 4, "length": 1, "notes": [{"pitch": "B5", "start": 0, "length": 0.1}, {"pitch": "E6", "start": 0.125, "length": 0.4}]}, {"start": 8, "length": 1, "notes": [{"pitch": "C6", "start": 0, "length": 0.1}, {"pitch": "G6", "start": 0.125, "length": 0.4}]}], "delete": []}' | npx @music2/web clips audio/sounds json -
npx @music2/web check audio/sounds
npx @music2/web listen audio/sounds --bars 2-3 --tracks coin
```

- `listen` measures the bars you name, counted from 1, 4 beats each: the take at beat 4 is in bar 2, the one at beat 8 in bar 3. `--tracks coin` measures the coin alone, every other sound silent: its `mix` line is the coin through the bank's master, as the game plays its take, and its own line's "as heard" is the coin out of the bank's mixer, before the master. `npx @music2/web render audio/sounds sounds.wav` renders the whole bank, one sound after another, to listen to.
- `listen` starts 2 bars before the bars you name, with nothing playing before that, so what rings on into them from those 2 bars is heard. From bar 4 on it says so: `approximate: it played from bar 2, 2 bars before bar 4, …`, as a note held from before bar 2, and the tails of what played earlier, are missing. Bars 1 to 3 start from the song's start, and are exact. For a take alone in its bars, nothing is missing.
- `listen` stops at the song's last bar. A sound whose tail rings past it (an explosion in the last bar) is measured only to there: `npx @music2/web render audio/sounds sounds.wav --seconds 30` renders it whole, to listen to.
- `npx @music2/web search <words>` finds instruments and effects, each with the id `add-track` takes; [Sounds and effects](sounds.md) lists them all. A sound can also be built from std's blocks ([below](#building-blocks-std)), as the example's jump, hit and explosion are.
- Only std and music2's own packs (`@m2/…`) play in a page. A CLAP plugin can't.
- The game sounds template (`--template game-sounds`, above) has twelve designed sounds to copy from: each track's code says how it is made.
- Take out sounds with `npx @music2/web delete-track audio/sounds door laser`. A sample one played stays in `assets/`, and the command names it; `npx @music2/web delete-data audio/sounds assets/door.wav` deletes it, with its note.

## play() and its options

```ts
import { gameAudio } from "@music2/web";
import sounds from "../audio/sounds?music2";

const audio = await gameAudio({ sounds });

addEventListener("keydown", async (e) => {
  await audio.start(); // the first key press starts sound
  if (e.code === "Space") audio.play("jump", { vary: 0.05 });
  if (e.code === "KeyC") audio.play("coin", { pitch: 2, volume: 0.7 });
  if (e.code === "KeyX") {
    const hit = audio.play("hit", { max: 3 });
    setTimeout(() => hit.stop(), 100); // cut it short
  }
});
```

| Option | What it does |
|---|---|
| `pitch` | semitones up (or down, below 0), by playing the take faster or slower, as a tape: 12 is an octave up, twice as fast. 0 unless given |
| `volume` | 0 to 1, times the take's own level from the bank's mixer. 1 unless given |
| `vary` | 0 to 1: a random spread of pitch and volume, new for each play. 0.05 is a little. 0 unless given |
| `at` | where the sound comes from in 3D: a three.js mesh (followed while it plays) or `{ x, y, z }` ([below](#3d-with-threejs)). A `THREE.Vector3` is an `{ x, y, z }`, read again each frame too: give a copy, `enemy.position.clone()`, for a sound that stays where the enemy was |
| `max` | the most copies of this sound at once: 8 unless given. One more stops the oldest. Many plays in one frame sound as one copy at `max: 1` |
| `refDistance`, `rolloffFactor`, `maxDistance`, `distanceModel` | with `at`: how this sound gets quieter with distance, over `gameAudio`'s ([below](#how-loud-with-distance)) |

- It plays at once: the browser starts it at its next block, about 3 ms, plus the device's own delay.
- It gives `{ stop() }`, which stops that copy.
- While the page is hidden it plays nothing: a sound effect is now or never.

## 3D with three.js

```ts
import { gameAudio } from "@music2/web";
import * as THREE from "three";
import sounds from "../audio/sounds?music2";

const camera = new THREE.PerspectiveCamera(60, innerWidth / innerHeight, 0.1, 100);
const enemy = new THREE.Mesh(new THREE.SphereGeometry(0.5), new THREE.MeshBasicMaterial());
enemy.position.set(4, 0, -6);

const audio = await gameAudio({ sounds });
THREE.AudioContext.setContext(audio.context); // only when the game also uses three.js's own audio
audio.ears(camera); // hear from the camera, wherever it goes

addEventListener("click", async () => {
  await audio.start();
  audio.play("explosion", { at: enemy }); // from the enemy, followed while it plays
  audio.play("hit", { at: { x: -2, y: 0, z: -5 } }); // from a point
});
```

- `ears(camera)` follows the camera each frame: where it is, and where it looks. `ears(null)` stops.
- `at: enemy` follows the mesh each frame while the sound plays. Any object with `getWorldPosition` works, and `ears` takes any object with a `matrixWorld`: music2 never imports three.js, so any version works, and so does another engine.
- `at` can be a point, `{ x, y, z }`. A `THREE.Vector3` is one, and is read again each frame too: `at: enemy.position` follows the enemy as the game moves it (in its parent's space), while `at: enemy.position.clone()` is a fixed point, where the enemy was. Give a copy for a sound that stays where something happened, such as an explosion where the enemy was destroyed.
- The sound gets quieter with distance from the camera ([below](#how-loud-with-distance)).
- Without `at` a sound plays as it is, in both ears.
- `THREE.AudioContext.setContext(audio.context)` makes three.js's own `Audio` and `PositionalAudio` play through music2's context, so one click starts all of it. Call it before you make any of them.

### How loud with distance

A sound played `at` a position plays at its own level as far as `refDistance` from the camera, then gets quieter: at twice that distance half as loud (6 dB down), at four times a quarter. `refDistance` is 10 unless you give another, in your scene's units.

Set it to how far your camera is from the action, so a sound there is as loud as the same sound played without `at`:

```ts
import { gameAudio } from "@music2/web";
import * as THREE from "three";
import sounds from "../audio/sounds?music2";

const camera = new THREE.PerspectiveCamera(60, innerWidth / innerHeight, 0.1, 100);
const player = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshBasicMaterial());
camera.position.set(0, 9, 11); // above and behind the player: about 14 units away
camera.lookAt(player.position);

// A sound as far from the camera as the player is, or nearer, plays at its own level.
const audio = await gameAudio({ sounds, refDistance: camera.position.distanceTo(player.position) });
audio.ears(camera);

addEventListener("click", async () => {
  await audio.start();
  audio.play("hit", { at: player }); // as loud as audio.play("hit")
  audio.play("explosion", { at: player, refDistance: 30 }); // a big sound: full level to 30 units away
});
```

| Option | What it is |
|---|---|
| `refDistance` | the distance, in your scene's units, at and within which a sound plays at its own level: 10 unless given. Web Audio's own, which three.js keeps, is 1: a sound 15 units away then plays 23 dB down |
| `rolloffFactor` | how fast it gets quieter beyond `refDistance`: 1 unless given; 2 is faster, 0.5 slower |
| `maxDistance` | beyond it, the sound gets no quieter: 10000 unless given |
| `distanceModel` | `"inverse"` unless given: half as loud at twice the distance. `"linear"`: silent at `maxDistance`. `"exponential"`: it falls faster |

- Give them to `gameAudio` for every sound in 3D, or to one `play()`, which goes over `gameAudio`'s. They are Web Audio's own names, which three.js's `PositionalAudio` sets too (`setRefDistance`).
- Measure your camera's distance once the scene is set up: `camera.position.distanceTo(player.position)`. A third-person or top-down camera is often 10 to 20 units away.
- They work only with `at`: given to a `play()` without it, they are refused.

## Music: parts and to()

A part is a stretch of the music the game moves between. Each marker of the song names one, which runs to the next marker; the last runs to the end of the song's last bar. The markers are in the song's `layout.json`, each at a beat. This is the example game's, two parts of 4 bars each:

<!-- three-game: audio/music/layout.json -->
```json
{
  "markers": [
    {"beat": 0, "name": "explore"},
    {"beat": 16, "name": "fight"}
  ]
}
```

Mark the parts with `npx @music2/web markers`: each marker goes on the first beat of a bar, counted from 1, and the rest of `layout.json` (the tracks' order and colours) stays as it is.

```bash
npx @music2/web markers audio/music add explore 1
npx @music2/web markers audio/music add fight 5
npx @music2/web markers audio/music
```

The last lists the markers, each with its bar and the bars of its part. `npx @music2/web markers audio/music remove fight` takes one away.

Then the game moves between parts with `to()`:

```ts
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2";

const audio = await gameAudio({ music });

addEventListener("click", async () => {
  await audio.start();
  await audio.music?.play(); // from its first part, explore, looping it
});

export function enemyNear(near: boolean) {
  audio.music?.to(near ? "fight" : "explore"); // from the next bar line
}
```

| `at` | The move lands |
|---|---|
| `"bar"` (unless given) | on the next bar line |
| `"beat"` | on the next beat |
| `"end"` | at the end of the part that plays |
| `"now"` | at once (within 3 ms) |

- The music starts in its first part, looping it: `gameAudio` moves it there as it loads, as `to("explore", { at: "now" })` would. A song opened with `open()` doesn't: call that `to()` before `play()`.
- A move lands exactly on that line, at the part's start: its first bar, whichever bar of the part before the music was in. From there the part loops until the game moves again.
- Called while the music is stopped, the music waits at the part's start, and `play()` plays from there.
- Another `to()` before a move lands replaces it.
- `audio.music.parts` lists the parts: `{ name, start, end }`, in beats.
- The `"state"` events say a move waits (`waiting`) and where it landed (`moved`); the `"part"` event names each part as it starts ([below](#beat-and-bar-events)).
- `npx @music2/web listen audio/music --bars 3-10 --to fight@bar` hears a move, as the game makes it: the music plays from bar 3, and `to("fight", { at: "bar" })` is asked just after bar 3 starts, so the move lands on bar 4's line; `listen` measures what plays for those 8 bars' time (the bar before the move, the move, and the part after it) and says where it landed. `@beat`, `@end` and `@now` are `to()`'s other `at`; `bar` unless given. Nothing is written. Add `--png` to see it over time.

**A version of a part**, such as the fight's for the boss, starts as a copy of its bars:

```bash
npx @music2/web sections audio/music duplicate fight --to 9
```

- It copies every track's clips in the part's bars (here bars 5 to 8) to bar 9 on, as one change, and prints each new clip's id.
- Mark bar 9 (beat 32) as a part of its own, `boss`, as above. Then change the copies: their notes with `clips … json`, a `set` gesture naming the ids printed (`npx @music2/web docs api` shows each gesture), their sound in a track's code.
- A stinger's clips in those bars are copied too, each one more take of the stinger: delete a copy you don't want, with `"delete": ["<its id>"]` in a `set` gesture.
- [Sections](sections.md) tells the other gestures on whole bars (move, delete, insert); `npx @music2/web docs sections` prints it.

## Game values: music that follows the game

A game value is a number the game sets while the music plays, which the song reads wherever a number goes: a track's level, a filter, a mix. In the song's code it is `value(name, default, { range })`. The example's drums are a layer: they come in as the value `danger` rises.

<!-- three-game: audio/music/tracks/drums.ts -->
```ts
import { track, value } from "@m2/core";
import { drums } from "@m2/drums";
import { vca } from "std/dsp";
import { scale, sum } from "std/math";

// A kick and hats: the layer that the game's danger brings in. "danger" is a game value, a number
// from 0 to 1 that the game sets: audio.music.set("danger", 0.8, { over: 0.25 }). The drums' level
// is danger times danger: silent at 0, a quarter (-12 dB) at 0.5, full at 1.
export default track("drums", { name: "Drums" }, ({ lane }) => {
  const danger = value("danger", 0, { range: [0, 1] });
  const kick = drums.drum(lane.notes("kick"));
  const hats = drums.drum(lane.notes("hats"), { drum: "hats" });
  return vca(sum(kick, hats), scale(danger, danger));
});
```

The game sets it by its name:

```ts
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2";

const audio = await gameAudio({ music });

// Each frame: 1 when the enemy is close, 0 when it is 12 or more away.
export function update(distance: number) {
  const danger = Math.min(1, Math.max(0, 1 - distance / 12));
  audio.music?.set("danger", danger, { over: 0.25 }); // moved there smoothly, over a quarter second
}
```

- Without `over` the value jumps, at the next block (about 3 ms). With `over`, in seconds, it moves there in a straight line.
- The 12 is the example's: the distance, in the scene's units, at which the enemy starts to matter. Take your own game's: about how far the player can see, or where the enemy starts.
- A value's name is a key: lowercase letters, digits and hyphens.
- It goes into an instrument's knob too, wherever the knob takes a number: `synth.pluck(lane.notes("notes"), { brightness: xrange(danger, hz(1200), hz(7000)) })` brightens a pluck as danger rises. `npx @music2/web controls audio/music` lists every knob of the song, with its id.
- `value()` with one name in several files is one game value: each call must say the same default, unit and range.
- `npx @music2/web controls audio/music` lists it by its name.
- `npx @music2/web listen audio/music --bars 1-4 --value danger=1` measures the music as the game plays it with danger at 1, and writes nothing into the song. Give `--value` once for each value; `render` takes it too.
- `npx @music2/web set audio/music danger 0.2` changes its default, in the code: what the music starts with.
- Set it before `play()`, and the music starts with it.

**A game value in the mix.** `song.ts` reads a game value too, for several channels at once. Give `song()` a function with a body, `{ … return …; }`, so it can declare the value first. This is the example's: the pad opens up and the bass comes up as danger rises, while the drums read the same value in their own file.

<!-- three-game: audio/music/song.ts -->
```ts
// The game's music. It has two parts, each a marker in layout.json: explore (bars 1 to 4) and
// fight (bars 5 to 8). The game moves between them with audio.music.to("fight"). The game value
// "danger" brings the drums in (tracks/drums.ts), and "win" is a stinger the game plays over the
// music (tracks/win.ts).

import { db, hz, song, value } from "@m2/core";
import { vca } from "std/dsp";
import { lowpass } from "std/filter";
import { range, xrange } from "std/math";
import { master, mixer } from "std/mix";
import bass from "./tracks/bass";
import drums from "./tracks/drums";
import pad from "./tracks/pad";
import win from "./tracks/win";

// A function with a body, { … return …; }, so the mix can read a game value: danger, here read by
// two channels at once. As it rises, the pad opens up (its lowpass from 800 Hz to 8 kHz) and the
// bass comes up 6 dB. The drums read it too, in their own file, with the same default and range.
export default song(() => {
  const danger = value("danger", 0, { range: [0, 1] });
  return master(
    mixer({
      pad: { in: lowpass(pad.out, xrange(danger, hz(800), hz(8000))), db: db(-10) },
      bass: { in: vca(bass.out, range(danger, 0.5, 1)), db: db(-8) },
      drums: drums.out,
      win: { in: win.out, db: db(-4) },
    }),
  );
});
```

**Will the player hear a layer?** Measure it with the layer's game value up (`npx @music2/web listen audio/music --bars 1-8 --value danger=1`), and compare the layer's "as heard" with the line `before the master`, never with the `mix` line: how far under that line a track can sit and still be heard is the rule of thumb in [Will a track be heard?](listening.md#will-a-track-be-heard), the same for a game's music as for any song.

- The mix's own loudness may not rise as a layer comes in: a compressor on the whole mix, such as the starter's, holds it level. Judge the layer by its own line, and by the bands it fills.
- `--tracks drums` measures the layer alone, every other track silent: the two mix lines are then the layer's own, through the master.
- A layer plays in every part. With `danger` at 0 the drums leave the boss part too: keep the value up while the boss plays, or give that part a track of its own.

## Stingers

A stinger is a short phrase the game plays over the music, from the next beat or bar: a win, a death, a level up. It is a track declared with `stinger()` in place of `track()`, so its clips never play where they sit:

<!-- three-game: audio/music/tracks/win.ts -->
```ts
import { stinger } from "@m2/core";
import { synth } from "@m2/synths";

// A stinger: four notes up, which the game plays over the music with audio.music.stinger("win").
// It is declared with stinger(), not track(), so its clip never plays where it sits.
export default stinger("win", { name: "Win" }, ({ lane }) => synth.pluck(lane.notes("notes")));
```

```ts
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2";

const audio = await gameAudio({ music });

export function won() {
  audio.music?.stinger("win", { at: "bar" }); // "beat" unless given
}
```

- Each clip of a stinger track is one take, as a sound effect's: a stinger plays one, never the one it played last, so two takes take turns.
- A move or a loop doesn't cut it; `stop()` does. A second stinger on the same track replaces the first.
- `to("fight")` and `stinger("win", { at: "bar" })`, called together, land on the same bar line.
- A stinger is heard, as every track is, through its channel in `song.ts`'s mixer: the example's `win: { in: win.out, db: db(-4) }`, which `add-track` writes. No render plays its clips where they sit, but the take a game plays goes from its sound through that channel and the master. Take the channel out, and the song leaves the stinger out: `check` warns `tracks/win.ts isn't in song.ts's mix, so the stinger win isn't in the song`, and the game's `stinger("win")` throws.
- A stinger track can't have an audio lane: it plays notes.
- Add one with `npx @music2/web add-track audio/music @m2/synths:synth-pluck --key win --name Win --stinger`, then write its clip. `npx @music2/web check audio/music` names it a `stinger track`.
- No render plays a stinger where its clip sits. `npx @music2/web listen audio/music --bars 5-6 --stinger win` plays its take from bar 5's first beat over the music, and measures both (`--take 2` for its second take; `--tracks win` measures it alone). Judge its level as a layer's (above): its "as heard" against the mix before the master.
- Its clips can sit anywhere inside the song's bars, such as at beat 0, where the example's is: they never play there. A clip past the song's last bar makes the song longer, and its last part with it, which then loops bars of silence at its end.
- A stinger plays over whatever chord is sounding, so notes of the song's key sit best: the starter's is A minor, its chords Am, F, C and G, and its `song.ts` says so. For a phrase that needs a chord of its own, move to a part written for it in the same call: `to("victory")` with `stinger("win", { at: "bar" })`.
- After the stinger the music plays on. To end on it, move to a calm part in the same call, or call `stop()` once the stinger has rung out: `stop()` cuts it.

## Beat and bar events

The game can move in time with the music:

```ts
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2";

const audio = await gameAudio({ music });
const light = document.body;

audio.music?.on("bar", (bar, time) => {
  // time is when the bar line sounds, on audio.context's clock: about 0.1 s from now.
  const wait = (time - audio.context.currentTime) * 1000;
  setTimeout(() => light.animate([{ opacity: 0.5 }, { opacity: 1 }], 200), Math.max(0, wait));
});
audio.music?.on("beat", (beat) => console.log("beat", beat));
audio.music?.on("part", (part) => console.log("now in", part));
```

| Event | `f` gets |
|---|---|
| `"beat"` | the beat (quarter notes from the song's start), and the time it sounds |
| `"bar"` | the bar, counted from 1, and the time it sounds |
| `"part"` | the part's name, and the time it starts: when playing starts in one, when a move lands, and when the music plays on into the next |
| `"state"` | each change: `{ why, playing, beat, bar, part, waiting, … }` ([the fields](web-page.md#what-a-song-does)) |

Each `on` gives back a function that removes `f`. A time is on `audio.context.currentTime`'s clock, so a game can start a sound or an animation exactly then.

## How loud: the music against the sound effects

Keep the music about **6 dB under the sound effects the player hears most** (a jump, a coin), so each is heard over it. Measure each with `listen`'s `mix` line, in LUFS: the music's whole song, and each sound alone with `--tracks`, as the game plays it, through its bank's master.

```bash
npx @music2/web listen audio/music
npx @music2/web listen audio/sounds --bars 2 --tracks coin
npx @music2/web listen audio/sounds --bars 3 --tracks jump
```

Measured with this version, each song as `npx @music2/web new` makes it:

| Song, as made | Its loudness (the `mix` line) |
|---|---|
| the music, the starter | -12.2 LUFS |
| the game sounds template's laser, lose | -17 to -18 LUFS |
| its coin, jump, power-up, pick-up, door, and the explosion over its two bars | -18 to -20 LUFS |
| its hit, click and footstep | -22 to -25 LUFS |
| its hover, the quietest | -27 LUFS |

So the starter, as it comes, is about 8 dB over the coin and the jump. Turn its master down 15 dB, to about -26 LUFS:

```bash
npx @music2/web set audio/music 'song.ts#1/@db' -15
npx @music2/web check audio/music
```

- `song.ts#1/@db` is the starter's master level; `npx @music2/web controls audio/music` lists each level with its id.
- Balance it in the song, not with `setVolume`: the player's sliders then start at 1, and `listen` measures what the game plays.
- A short sound's loudness is measured while it sounds, near its loudest moment, which is what the player hears over the music; a long one, such as the explosion, reads lower than its loudest.
- A sound that came as a file (`files`, [below](#plain-audio-files)) is measured with `npx @music2/web listen roar.wav`: a WAV or FLAC file, measured whole with the same meters, its loudness on the `file` line. An MP3 isn't: music2 has no MP3 decoder, so measure the WAV or FLAC it was made from.
- The starter's tracks, summed, peak over 0 dBFS before its master (`listen`'s `before the master` line), and its master's limiter holds them at -1 dBFS. Turned down 15 dB, the limiter has nothing to do.

## Hear it in the app

Open a song in the app and choose View ▸ Game Preview (or Game preview in the command palette, ⇧⌘P) to hear it as the game will play it. The card's **Music** page moves the song to a part on the next beat, bar or part end, plays a stinger over the music, and sets a game value listening only: the song's code keeps its own number. Its **Sounds** page plays each sound effect one take at a time, never the same take twice in a row, through the sound bank's mixer. Each is the engine command a game's page sends, so what you hear is what the game plays. A stinger track has a lightning mark beside its name. The musician presses the buttons. An agent can add `--wav mix.wav` to `listen` to [preview](listening.md#preview-a-change) the same choices offline, including a part with `--bars`, a move to one with `--to` (`--to boss@bar`), a stinger with `--stinger` and a game value with `--value` (`npx @music2/web listen audio/music --bars 3-4 --value danger=1`). While the app has the song open, `npx @music2/web call audio/music /api/game` lists what there is to play.

## Building blocks: std

A song's sounds are built from **std**, music2's toolbox of blocks: a sound effect's voice, a layer's level, a filter that follows a game value. The example's jump is std's blocks alone:

<!-- three-game: audio/sounds/tracks/jump.ts -->
```ts
import { poly, track } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";

// Two short square blips, a fifth apart: a retro jump, from std's blocks alone.
export default track("jump", { name: "Jump" }, ({ lane }) =>
  poly(lane.notes("notes"), (n) => vca(osc.square(n.pitch), adsr(n.gate, { attack: 0.001, decay: 0.05, sustain: 0, release: 0.02 })), { voices: 2 }),
);
```

- `poly(notes, (n) => …)` plays the voice for each note: `n.pitch`, `n.gate` (1 while the note is held) and `n.velocity`. It, `track`, `value` and the units come from `@m2/core`: [How a song is written](code.md) tells them.
- Each block is a function: import it from its module, then give its arguments in order. The ones the table puts in `{ … }` go by name in an object at the end, and any left out take the value the table gives.
- Blocks pass two kinds of signal: **audio**, a sound, and **controls**, numbers that move, such as an envelope or a game value. A control, or a plain number, goes wherever a number goes.
- A number is in the unit the block says. `hz()`, `db()`, `ms()` and `secs()` from `@m2/core` say it outright: `ms(150)` is 0.15 s.

In the examples, `sound` and `kick` are sounds (a track's `out`, or what a block gives), `n` is the note `poly` gives a voice, and `danger` is the game value `value("danger", 0, { range: [0, 1] })`.

<!-- std-blocks -->
| Block | From | What it does | Arguments, in order | Example |
|---|---|---|---|---|
| `vca` | `std/dsp` | multiplies a sound by a gain: a level, an envelope, a layer's fade. 0 is silence, 1 the sound as it is | `x`, the sound; `gain`, 1 unless given | `vca(sound, scale(danger, danger))` |
| `gain` | `std/dsp` | turns a sound up or down, in dB, smoothly | `x`; `db`, 0 unless given (-60 to 12) | `gain(sound, db(-6))` |
| `pan` | `std/dsp` | places a sound from left (-1) to right (1): a mono sound becomes stereo, a stereo one is balanced | `x`; `position`, 0 unless given | `pan(sound, -0.5)` |
| `scale` | `std/math` | multiplies a sound or a control by a number or a control. `scale(danger, danger)` is danger squared: a quarter (-12 dB) at 0.5, so a layer comes in late | `x`; `by`, 1 unless given | `scale(danger, danger)` |
| `sum` | `std/math` | adds sounds (or controls) into one: layers, the parts of an explosion | one or more | `sum(sound, kick)` |
| `add` | `std/math` | adds two signals, or a signal and a number. A pitch plus a number is still a pitch: 12 is an octave up | `a`; `b` | `add(n.pitch, 12)` |
| `blend` | `std/math` | crossfades: `a` where `m` is 0, `b` where it is 1. A calm and a tense version of one sound, mixed by a game value | `a`; `b`; `m`, 0 to 1 | `blend(sound, kick, danger)` |
| `range` | `std/math` | maps a control from 0 to 1 onto `lo` to `hi`, in a straight line: for a level or a mix. Under 0 counts as 0, over 1 as 1 | `x`; `lo`; `hi` | `range(danger, 0.2, 1)` |
| `xrange` | `std/math` | maps a control from 0 to 1 onto `lo` to `hi` by equal ratios, so each step sounds as big: for a frequency or a time. Both ends above 0, else it maps as `range` does | `x`; `lo`; `hi` | `xrange(danger, hz(400), hz(4000))` |
| `mtof` | `std/math` | a pitch in semitones (60 is middle C) to its frequency in Hz: for a filter that follows the note. An oscillator does this itself | `pitch` | `svf.lowpass(sound, mtof(add(n.pitch, 24)))` |
| `osc.sine` | `std/dsp` | a sine wave: pure and round, for a boom or a whistle | `freq`, in Hz or a pitch such as `n.pitch`; 440 Hz unless given | `osc.sine(n.pitch)` |
| `osc.saw` | `std/dsp` | a sawtooth wave: bright and buzzy, for a bass or a lead | `freq` | `osc.saw(hz(110))` |
| `osc.square` | `std/dsp` | a pulse wave: hollow, old consoles' sound. `width` 0.5 is a square, 0.25 thinner | `freq`; `width`, 0.5 unless given (0.05 to 0.95) | `osc.square(n.pitch, 0.25)` |
| `osc.tri` | `std/dsp` | a triangle wave: soft, between a sine and a square | `freq` | `osc.tri(n.pitch)` |
| `noise` | `std/dsp` | white noise: hiss, for wind, a hit, a blast. The same seed always gives the same noise, so give each layer of noise its own | `seed`, 1 unless given | `noise(21)` |
| `adsr` | `std/dsp` | an envelope from 0 to 1 that a note's gate starts: up over `attack`, down to `sustain` over `decay`, held while the note is, down to 0 over `release`. With `sustain: 0` and `release` as long as `decay`, it rings out the same however long the note | `gate`; `{ attack, decay, sustain, release }`: seconds, seconds, 0 to 1, seconds; 0.005, 0.2, 0.7 and 0.2 unless given | `adsr(n.gate, { attack: 0.002, decay: 0.3, sustain: 0, release: 0.3 })` |
| `follow` | `std/dsp` | how loud a sound is right now, from 0 to 1: what `duck` listens to. It only listens: muting what it follows changes nothing | `x`; `{ attack, release }`: seconds; 0.002 and 0.12 unless given | `follow(kick, { release: ms(150) })` |
| `svf.lowpass` | `std/dsp` | darker: takes away the highs above `cutoff`. A higher `q` rings at the cutoff | `x`; `cutoff`, 1000 Hz unless given; `q`, 0.707 (flat: no ring) unless given, 0.3 to 20 | `svf.lowpass(sound, xrange(danger, hz(400), hz(4000)))` |
| `svf.highpass` | `std/dsp` | thinner: takes away the lows below `cutoff` | `x`; `cutoff`; `q` | `svf.highpass(sound, hz(150))` |
| `svf.bandpass` | `std/dsp` | keeps only a band around `cutoff`; a higher `q` makes it narrower | `x`; `cutoff`; `q` | `svf.bandpass(noise(9), hz(2500), 0.8)` |
| `lowpass` | `std/filter` | `svf.lowpass` as an effect, the same sound: its card in the app draws its curve | `x`; `cutoff`; `q`, or `{ q }` | `lowpass(sound, 1000, 2)` |
| `highpass` | `std/filter` | `svf.highpass` as an effect | `x`; `cutoff`; `q` | `highpass(sound, 200)` |
| `bandpass` | `std/filter` | `svf.bandpass` as an effect | `x`; `cutoff`; `q` | `bandpass(sound, 1000)` |
| `notch` | `std/filter` | cuts a narrow band out around `cutoff` | `x`; `cutoff`; `q` | `notch(sound, 1000)` |
| `duck` | `std/fx` | turns a sound down while `side` is up: the music under a voice, the bass under the kick. By `depth` when `side` is 1, part of it in between | `x`; `side`, 0 to 1, such as `follow(kick)` or a game value; `{ depth }`, -8 dB unless given | `duck(sound, follow(kick), { depth: db(-10) })` |
| `compress` | `std/fx` | evens out loud and quiet moments: above `threshold` the level rises only 1/`ratio` as fast. Given a second sound, it listens to that one instead | `x`; `key`, a sound, if any; `{ threshold, ratio, attack, release, makeup }`: -18 dB, 3, 0.01 s, 0.15 s and 0 dB unless given | `compress(sound, { threshold: db(-12), ratio: 2 })` |
| `limit` | `std/fx` | stops the peaks passing `ceiling` | `x`; `ceiling`, -1 dB unless given | `limit(sound, -1)` |
| `mixer` | `std/mix` | the mix: a channel for each track, by its key, each its sound or `{ in, db, pan }`. In a sound bank, each sound's level | the channels | `mixer({ jump: sound, coin: { in: kick, db: db(-4) } })` |
| `master` | `std/mix` | the end of the chain: a gain, then a limiter, so no peak passes the ceiling | `x`; `{ db, ceiling }`: 0 and -1 dB unless given | `master(mixer({ jump: sound }))` |

- `npx @music2/web check` builds the song and says, at its file and line, a block given what it can't take.
- std has more (`lfo`, `eq3`, the Sampler), and music2's packs add instruments and effects (`synth.pluck`, `drums.drum`, `reverb`, `drive`): [Sounds and effects](sounds.md) lists them.

## Phones and the iPhone's rules

| What happens | What music2 does, or you do |
|---|---|
| a tap | sound starts at a quick tap's end. Call `audio.start()` from `click` (a tap gives one too) or `touchend`. An iPhone starts no sound at `touchstart` or `pointerdown`, nor at the end of a touch held a moment: `start()` called there waits for the player's next quick tap, click or key |
| the iPhone's silent switch is on | the game still plays: `start()` sets the page's audio session to `"playback"`, as music plays |
| the page is hidden: another tab, a locked phone, another app | the sound pauses, and goes on when the page shows again. `gameAudio({ hidden: "play" })` plays on |
| a call, Siri or another app takes the sound | it comes back when the page shows again, or at the next click, key or tap |
| the speakers run at another rate than the song (its `sample_rate` in `music2.toml`: 48 kHz in the starter; many devices run at 44.1 kHz) | music2 converts the song to the speakers' rate itself, with the app's own converter |
| an old iPhone | sound plays from iOS 15.1, and through the silent switch from iOS 16.4 ([Which browsers](#which-browsers-and-iphones-play-it)); where it can't, the game plays on silent, as [the first example](#start-gameaudio-and-start) does |
| testing on a phone | a page must come over https, or from the computer itself (`localhost`). The simplest: put a build on your host, such as GitHub Pages ([below](#hosting)), and open it on the phone. Or serve the dev server over https (Vite's `server.https`, which needs a certificate). The silent switch, a call and a locked screen are checked only on a real phone: [the iPhone check](#the-iphone-check) below tries each, step by step |
| a phone has no keys | a game played on one needs touch controls, buttons on the screen or taps, for each thing that plays a sound: a jump, a shot. Only `start()` needs a tap's end: once it has run, `play()` and the music work from any event, `touchstart` too |

### The iPhone check

`@music2/web` carries a page that plays a song on a phone and asks you, step by step, about what only a phone does: a held touch and a quick tap, the silent switch, a call or Siri, a locked screen, Bluetooth headphones. Beside your answers it notes what the page saw (what `play()` did at each touch, when the sound started, how fast the phone's engine is, each moment the sound ran dry, an underrun, and each moment the page was too busy), and **Copy report** puts both on the phone's clipboard. Its last step asks for a second run at `/isolated/`, the page with shared memory, and both reports. Nothing is sent anywhere. On a Mac or a Linux computer on the same Wi-Fi as the phone, in the game's folder:

```bash
node node_modules/@music2/web/tools/iphone/serve.mjs audio/music
```

- It makes the song's web bundle with the package's `m2`, serves it over https on the computer's address on the Wi-Fi (10.x, 172.16-31.x or 192.168.x), and prints the address to open on the phone. It never listens on a public address: on a computer with none on a home network, such as a server on the internet, it refuses.
- Its certificate is made for that address by `openssl`, which a Mac has, and kept a week. Safari warns that it isn't trusted: tap Show Details, then visit this website.
- The same address with `/isolated/` is the page with the two headers for shared memory: run every step there a second time, and send both reports.
- Ctrl-C stops it.

## Loading from anywhere

A game can load more sound while it runs, from its own site or from any other: the next level's music, its sound bank, and plain audio files music2 didn't make (MP3, M4A, WAV). `audio.load()` loads them a **level** at a time, in the background, with a loading bar, and `level.free()` lets a level go.

- **What `gameAudio` loads is for every level** (the menu's clicks): it lives until `audio.close()`, and `gameAudio` rejects when any of it fails.
- **A game whose first level is all its audio**, as most are, gives `gameAudio` nothing: `await gameAudio()`. Then every level comes from `audio.load()`, the first too, so the game can free each.
- **Loading needs no click.** Call `audio.load()` at the page's load, while the Start button waits; only `start()` goes in the button's click.

A whole game's loading, as the player sees it:

```ts
import { gameAudio, type Level, type LoadError, type LoadItem, type Loading } from "@music2/web";

// In index.html:
//   <button id="start" disabled>Loading…</button>
//   <div id="loading"><div id="bar"></div><span id="words"></span><button id="again" hidden>Try again</button></div>
const start = document.querySelector("#start") as HTMLButtonElement;
const bar = document.querySelector("#bar") as HTMLDivElement;
const words = document.querySelector("#words") as HTMLSpanElement;
const again = document.querySelector("#again") as HTMLButtonElement;

// Nothing loaded yet: every level, the first too, comes from audio.load(), so each can be freed.
const audio = await gameAudio();

// The bar, by bytes; "Preparing sounds…" while sounds are baked or decoded.
function showLoading(p: Loading) {
  bar.style.width = `${Math.round(p.fraction * 100)}%`;
  words.textContent = p.items.some((x) => x.state === "preparing") ? "Preparing sounds…" : `Loading: ${Math.round(p.fraction * 100)}%`;
}

// What failed, as a player reads it: "the music", "the sound effects", or a file's sound.
const what = (x: LoadItem) => (x.kind === "music" ? "the music" : x.kind === "sounds" ? "the sound effects" : x.name);

// Wait for a level: "ready", or what failed and a Try again button, as often as it takes.
async function whenReady(level: Level, name: string): Promise<void> {
  for (;;) {
    try {
      await level.ready();
      words.textContent = `${name} ready`;
      return;
    } catch (e) {
      const failed = (e as LoadError).failed ?? [];
      words.textContent = `${name}: ${[...new Set(failed.map(what))].join(", ")} didn't load.`;
      console.warn(e); // the whole words, each with its fix (a CORS rule, an address)
      again.hidden = false;
      await new Promise((go) => again.addEventListener("click", go, { once: true }));
      again.hidden = true;
      level.retry(); // loads again only what failed; the next ready() waits for it
    }
  }
}

// Level 1 loads now, at the page's load: no click needed to load.
const level1 = audio.load({ music: "/audio/level1/music/", sounds: "/audio/level1/sounds/" }, { progress: showLoading });
await whenReady(level1, "Level 1");
start.textContent = "Play";
start.disabled = false;
start.addEventListener(
  "click",
  async () => {
    await audio.start(); // sound starts at this click
    await level1.music?.play();
    start.remove();
    // … start the game; level 2 loads while the player is in level 1.
    void loadLevel2();
  },
  { once: true },
);

// Level 2, from other sites: each needs its CORS rule, which check-address checks.
async function loadLevel2() {
  const level2 = audio.load(
    {
      music: "https://cdn.example.com/level2/music/", // a music2 song
      sounds: "https://pub-123.r2.dev/level2/sounds/", // a music2 sound bank
      files: {
        roar: "https://cdn.example.com/roar.mp3", // one file: one take
        rain: ["https://cdn.example.com/rain-1.mp3", "https://cdn.example.com/rain-2.mp3"], // two takes
      },
    },
    { progress: showLoading },
  );
  // Just one sound: the boss can roar before the rest arrives.
  const boss = { x: 0, y: 0, z: -20 };
  level2.ready("roar").then(() => audio.play("roar", { at: boss }), () => {});
  // Just the music: it takes over the moment it is ready. Sound runs since start(), so it plays
  // at once from here, no click needed. If it failed, level 1's plays on until a Try again.
  let moved = false;
  const moveMusic = async () => {
    const music = level2.music;
    if (moved || !music) return;
    moved = true;
    level1.music?.stop();
    await music.play();
  };
  level2.ready("music").then(moveMusic, () => {});
  await whenReady(level2, "Level 2"); // everything, or what failed and Try again
  await moveMusic(); // the music, if a Try again brought it
  await level1.free(); // its sounds stop, its music closes, its memory is let go
}
```

- **A level returns at once.** `audio.load()` starts the downloads and gives the level back; `await level.ready()` waits for it. The downloads and the baking run in Workers, and the browser decodes a file off the page's thread, so the music plays on while the next level loads.
- **Try again:** `level.retry()` loads again only what failed, then a new `level.ready()` waits for it. The `ready()` that rejected stays rejected: a promise doesn't change.
- **Once sound runs, it plays from anywhere.** After `start()` has run, `play()`, `audio.music.play()` and a level's `music.play()` sound at once from any event or none, as above after a `ready()`. Only before `start()` does a call wait for the player's click.
- **Names are one per game.** A sound named like one already loaded is refused before anything downloads: "A sound named roar is loaded already, from https://cdn.example.com/level1/roar.mp3. Free that level first, or give this one another name." In a level with music, no sound may be named `music`: `ready("music")` names the song.
- **One song at a time, as a rule of thumb.** Each song is a Worker running the engine: two can play, but on a phone two cost twice. Stop one before you play the next.

| A level | What it does |
|---|---|
| `level.music` | its song: `play()`, `to()`, `set()` and every call of `audio.music`, looping as `audio.music` does. `null` until it is ready, and for a level without music |
| `level.sounds` | its sounds' names: its files' at once, its sound bank's once the bank has opened |
| `level.ready()` | waits for every item: resolves once all are ready, and rejects once all are ready or failed and one failed, its `error.failed` listing them. What loaded stays usable |
| `level.ready("roar")` | waits for one sound: its files, or the sound bank that has it |
| `level.ready("music")` | waits for the level's music alone, so it can take over before the sounds arrive |
| `level.progress` | how far it is, as the last `progress` call was told |
| `level.retry()` | loads again only what failed: phones lose the network. Then call `level.ready()` again: it waits for what loads again |
| `level.free()` | stops its sounds (a 5 ms fade), closes its song, lets its sounds go and frees their names. The browser keeps its files, so loading it again is quick |

| Option of `audio.load` | What it is |
|---|---|
| `progress` | a function told how far the loading is ([below](#the-loading-bar)) |
| `signal` | an `AbortController`'s signal: stops every download of the level, as `free()` does. What is ready stays |
| `maxSeconds` | the longest a plain file may be, in seconds: `gameAudio`'s, 120 unless given |
| `cache`, `loop` | as `gameAudio`'s, unless given |

**What `play()` does while a level loads, or after it failed:**
- A sound still loading, or whose file failed, plays nothing, and the console says why, once: one missing file never stops the game.
- While a level's sound bank loads, or after it failed, its sounds' names aren't known: `play()` of any name the game doesn't know plays nothing, and the console names the bank and why ("music2: powerup plays nothing: no sound of that name is loaded, and the sound bank https://pub-123.r2.dev/level2/sounds/ didn't load. …"), once for each name. So no `try` is needed around `play()`.
- Once every sound bank has opened (or the level of one that failed is freed), a name no sound has throws: that is a typo.

### Plain audio files

`files` gives sounds that exist only elsewhere: an asset library on a CDN, voice lines a server makes, a player's own upload. A sound you have yourself is better as a track of the sound bank: drag its WAV onto a track in the app. Then its takes, its mix and its effects are music2's, Game Preview plays it, and `npx @music2/web listen` measures it.

- Each file is one take; a list of files is a sound's takes. `play()` takes every option for it (`pitch`, `volume`, `vary`, `at`, `max`), picks a take as for a bank's sound, never the one it played last, and plays it through the sound effects' volume.
- It plays as the file is: no mix, no effects.
- MP3, M4A (AAC) and WAV play in every browser. Ogg doesn't play on every iPhone. The browser converts each file to the speakers' rate.
- A file may be 120 seconds long at most, unless `maxSeconds` says another: two minutes of stereo take 46 MB once decoded, which is a lot for a phone.
- `{ url, integrity }` pins a file to its SHA-256, as a script's `integrity` does: `integrity: "sha256-…"`, from `openssl dgst -sha256 -binary roar.mp3 | openssl base64 -A`. The browser then keeps it by its hash, and loading it again fetches nothing. A file without `integrity` is kept as its server's headers say.
- A sound whose file failed plays nothing, and the console says why, once: one missing file never stops the game. A sound still loading plays nothing too ([above](#loading-from-anywhere)).
- `npx @music2/web listen roar.wav` measures a WAV or FLAC file as a song's mix is measured, to balance it against the music ([How loud](#how-loud-the-music-against-the-sound-effects)). An MP3 isn't measured: music2 has no MP3 decoder, so measure the WAV or FLAC it was made from. `check-address` says a file's length, and a WAV's or FLAC's loudness, too.

### The loading bar

`progress` is told how far a loading is at each item's change of state, and at most every 50 ms between. An **item** is one address: a song, a sound bank, or one file.

| Field | What it is |
|---|---|
| `fraction` | 0 to 1, for a bar: the bytes come over the bytes expected. It never goes back, and is 1 only once every item is ready or failed |
| `done`, `total` | the bytes come, and the bytes expected so far |
| `items` | each item: `name` (the sound's for a file, `"music"` or `"sounds"` for a bundle), `kind` (`"music"`, `"sounds"` or `"file"`), `address`, `state`, `done`, `total`, `error` |

- An item is `waiting` (at most 6 download at once), then `downloading`, then `preparing` (a song built, a bank's sounds baked, a file decoded), then `ready`; or `failed`, with its `error` in words.
- The bar moves by bytes, not by items: one big song and four small files don't jump to 80%.
- While items prepare, the bar holds still, at 99% at most: show "Preparing sounds…" when an item's `state` is `"preparing"`.
- A file's size is known once its server says it (`Content-Length`); until then it counts as the files whose size is known.

### Other sites: CORS

A file from another site loads only when that site's server lets the page read it: its answer carries `Access-Control-Allow-Origin` with the game's address (or `*`, any site). That rule is CORS. Files on the game's own site need nothing, nor do files beside the game on itch.io and GitHub Pages.

Your coding agent can't open a browser to see a CORS error. `check-address` asks the server as a browser would, and says whether a page at the game's address may read the file, what the file is, how big, and the rule to add when not:

```bash
npx @music2/web check-address https://pub-123.r2.dev/level2/roar.mp3 --from https://mygame.com
npx @music2/web check-address https://pub-123.r2.dev/level2/music/ --from https://mygame.com
```

It exits 0 when the game can load the file. It also says what your code needs to know:
- **A song's bundle** (an address ending in `/`: it asks for its `m2web.json`, then its `controls.json`): its parts (what `to()` takes), its stinger tracks (`stinger()`), its tracks (a sound bank's sounds, `play()`) and its game values (`set()`), each "none" when it has none. A song with no parts makes `to("boss")` throw: read these before writing the calls.
- **A file:** its length, against the 120 s a game loads unless told (`maxSeconds`); and a WAV's or FLAC's loudness, as `listen` measures it. An MP3's length is read from its frames; its loudness isn't measured.
- **An address no player can load,** whatever its server sends: one on your computer or your network (`127.0.0.1`, `localhost`, `192.168.…`, `10.…`) for a game that isn't ("players' browsers look on their own device, where the file isn't"), and an `http://` one for a game on `https://` (browsers block it: mixed content). Give the bucket's public `https://` address.

The rule to add, with your game's own address:

**Cloudflare R2:** the bucket's Settings ▸ CORS policy ▸ Add CORS policy. **Amazon S3:** the bucket's Permissions ▸ Cross-origin resource sharing (CORS) ▸ Edit. Both take this rule:

```text
[
  {
    "AllowedOrigins": ["https://mygame.com"],
    "AllowedMethods": ["GET"]
  }
]
```

**A plain server** sends the header with each file. nginx:

```text
location /audio/ {
    add_header Access-Control-Allow-Origin "https://mygame.com";
}
```

Netlify and Cloudflare Pages, in a file `_headers` beside the site's files:

```text
/audio/*
  Access-Control-Allow-Origin: https://mygame.com
```

- No cookie is sent with a file. A private file takes a signed address (R2's and S3's presigned URLs), which works as any other.
- music2 follows no redirect: give the address the file is at. And the page itself must come over https (or from `localhost`, to test), as each file must.

| You see | The fix |
|---|---|
| Couldn't load roar from cdn.example.com: its server doesn't let this page read it (CORS). Add a CORS rule that allows https://mygame.com: on R2, in the bucket's Settings ▸ CORS policy. | the rule above; `check-address` checks it |
| Couldn't load roar from cdn.example.com: the server didn't answer, or it doesn't let this page read it (CORS). See which with npx @music2/web check-address … | run that `check-address`: it says which |
| The music didn't open: Couldn't fetch m2web.json from cdn.example.com: its server doesn't let this page read it (CORS). Add a CORS rule that allows https://mygame.com: … | a song's bundle, or a sound bank's ("The sound bank didn't open: …"), without the CORS rule: the rule above, for its folder |
| Couldn't load roar from cdn.example.com: the server answered 404 Not Found. Check the address. | the address is wrong, or the file isn't uploaded |
| Couldn't load roar from cdn.example.com: the server sends it elsewhere (a redirect), and music2 fetches only from the address it is given. Give it the address the server sends it to. | the address the redirect goes to |
| roar.html, from cdn.example.com, isn't audio this browser can play: it is a web page (HTML). Check the address; a sound plays as an MP3, M4A or WAV file. | a server answers a page for a file it hasn't: the address is wrong |
| roar.wav, from cdn.example.com, is 150 s long: a file may be 120 s at most here (maxSeconds). Give maxSeconds a larger number, or cut the file. | cut it, or `maxSeconds` |
| roar.mp3, from cdn.example.com, isn't the file this game asked for: its hash differs from its integrity. The file changed, or its integrity is wrong. | make the `integrity` again from the file |
| A sound named roar is loaded already, from …. Free that level first, or give this one another name. | `free()` the level that has it, or another name |
| A level with music can't have a sound named music: ready("music") waits for its song. Give the sound another name. | another name for the file, or the sound bank's track |
| This level has no music, nor a sound named music: its sounds are … | `ready("music")` only in a level with `music` |
| Some of this level didn't load (2 of 5): … | each line is one item's words; `level.retry()` loads those again |
| music2: roar plays nothing: it didn't load. … (a warning in the console) | fix what it says; the game plays on |
| music2: powerup plays nothing: no sound of that name is loaded, and the sound bank … didn't load. … (a warning in the console) | the bank's level failed: fix what it says, then `level.retry()`; the game plays on |
| Loading roar was stopped. | its level's `signal` aborted, or `free()` |

## Hosting

- `vite build` puts the whole game in `dist/` (another tool in its own folder: Next.js's static export in `out/`, with the songs you exported into `public/`). Put that folder on any static host: itch.io, GitHub Pages, Netlify, Cloudflare Pages, a game portal.
- **The game's address.** Vite builds a game for the top of a site, `/`, unless its `base` says another. A GitHub Pages project site lives at `https://<user>.github.io/<repo>/`, where such a build finds none of its files, music included. Set `base: "./"`: every file is then found beside the page, at any address, itch.io's too. The plugin follows `base`, so each song's bundle is found the same way.

```ts
// vite.config.ts, for GitHub Pages and any other address
import music2 from "@music2/web/vite";
import { defineConfig } from "vite";

export default defineConfig({ base: "./", plugins: [music2()] });
```

- **No special headers are needed.** A page without the two headers for shared memory (COOP and COEP) plays through messages instead, with the same sound. One with them plays through shared memory; both are fine.
- The page must come over https (or from `localhost`, to test).
- The browser keeps each file and each baked sound effect by its hash, so a second visit downloads almost nothing and bakes nothing.
- A strict Content-Security-Policy must allow WebAssembly (`'wasm-unsafe-eval'`), the game's own Workers (`worker-src 'self'`, and `blob:` when `engineFiles` names another site) and `blob:` scripts (`script-src 'self' blob:`).

### Building on CI

`vite build` runs `m2` to make each song's bundle, so the computer that builds the game needs what `m2` needs:

| Builds on | It needs |
|---|---|
| Linux on x64 | glibc 2.35 or newer (Ubuntu 22.04 and newer), and ALSA's library `libasound.so.2`, even with no sound card: the package `libasound2`, or `libasound2t64` on Ubuntu 24.04 and newer. A slim Docker image often lacks it |
| a Mac | Apple silicon |
| Windows, Linux on Arm, or Linux with musl (Alpine) | not yet: build on one of the two above |

`npm ci` installs what `package-lock.json` names, so commit it. A lock file made on a Mac names Linux's package of `m2` too: npm writes every computer's optional package into it, whichever computer installs (tried with npm 11, which Node 24 has). Check it before you push, on any computer:

```bash
npm ls @music2/cli-linux-x64-gnu --package-lock-only
```

- It reads only `package-lock.json`, and prints the package under `@music2/web`, with its version.
- `(empty)` means the lock file lacks it. Delete `node_modules` and `package-lock.json`, run `npm install`, check again, and commit the new lock file. Without it, `npm ci` on Linux stops: "Missing: @music2/cli-linux-x64-gnu@ from lock file".
- When `vite build` on CI says "m2 isn't installed for this computer", the install left `m2` out, as [When it says no](#when-it-says-no) tells.

**GitHub Pages.** This workflow builds the game on each push to `main` and puts it on the repo's Pages site. Save it as `.github/workflows/pages.yml`, set `base: "./"` (above), and in the repo's **Settings → Pages** pick **GitHub Actions** as the source. Each action is pinned by its full commit, its version in the comment, as music2's own workflows are.

```yaml
name: Pages

on:
  push:
    branches: [main]
  workflow_dispatch:

permissions:
  contents: read

concurrency:
  group: pages
  cancel-in-progress: false

jobs:
  build:
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: actions/setup-node@949feb2413d6458794dcd2491c4babbbce0c15c1 # v7.1.0
        with:
          node-version: 24
          cache: npm
      # vite build runs m2, which needs ALSA's library, even with no sound card.
      - run: dpkg -s libasound2t64 > /dev/null 2>&1 || { sudo apt-get update && sudo apt-get install -y libasound2t64; }
      - run: npm ci
      - run: npm run build
      - uses: actions/upload-pages-artifact@fc324d3547104276b827a68afc52ff2a11cc49c9 # v5.0.0
        with:
          path: dist

  deploy:
    needs: build
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    # Only this job may write: the Pages site, and the token Pages checks it by.
    permissions:
      pages: write # publish the site
      id-token: write # prove to Pages that this workflow built it
    environment:
      name: github-pages
      url: ${{ steps.deployment.outputs.page_url }}
    steps:
      - id: deployment
        uses: actions/deploy-pages@368f82528645a54fb793d4d04e342629a3f51346 # v5.0.1
```

- `npm run build` is the game's own script, `vite build` (the example's `package.json` has it).
- A self-hosted runner, or another image, may not run Ubuntu 24.04: there the package is `libasound2`.

## Size

| What | Its size |
|---|---|
| the engine, `engine.wasm`, once for every song | 3.7 MB, about 1.1 MB as a host sends it, compressed |
| the example's music, its bundle | 315 KB, about 100 KB compressed |
| the example's sound bank, its bundle | 305 KB, about 100 KB compressed |

- The whole example game, three.js included, is about 1.4 MB as a host sends it.
- A song is notes, not recordings, so its own files are small: 70 to 80 KB here. The rest of a bundle is the kernels (the compiled sound code) it runs: std's, 133 KB, always, and a pack's own only when a sound the song plays runs one: `@m2/effects`' 104 KB (its delay, reverb, widen and others), `@m2/synths`' 57 KB (its `synth` and `fm` sounds), `@m2/drums`' 47 KB. `@m2/synths`' `bass`, `pad` and `pluck`, the starter's, are built from std's kernels and add none. The browser keeps a file both songs hold once.
- Samples (recordings) a song plays go into its bundle: that is where a bundle grows. Of a recorded pack (a piano, a drum kit) the bundle keeps only what the song's notes play, the first part of each recording: the kit's 41 s groove is 14.7 MB, not 51.6 MB. Then a page can't feed that track new notes, or raise its sampler's `tune` or `release`; `m2 export <song> --web <folder> --whole <track>` keeps a track's recordings whole, and `--whole` all of them ([A song in your web page](web-page.md#recorded-instruments-only-what-the-song-plays)).
- Game portals limit a game's size: Poki asks for 8 MB in all.

## When it says no

Every refusal is an `Error` whose words say the fix first.

`audio.start()` and a song's `play()` never refuse for the browser's rule on sound. Before sound runs on the page, called outside a click, a key press or a tap's end, each waits for the player's next one, and the browser's console says so once, as a warning: "music2: to start sound at once, call audio.start() from a click, a key press or the end of a quick tap. This one waits for the player's next tap, click or key press: browsers start sound only then." To start it at once, call it inside a `click`, `keydown` or `touchend` handler. Once sound runs (after `start()`), every `play()` sounds at once, from any event.

| You see | The fix |
|---|---|
| Call audio.start() first, from a click, a key press or a tap's end: browsers start sound only then. | a sound played before `start()`: start first |
| Play a sound the bank has: coin, hit or jump. It has no sound named "jmp". | name a track of the sound bank by its key |
| Put a clip on the track laser of the sound bank: it has no clip, so there is nothing to play. | write the track's clip: a clip is a take |
| Load sounds first to play jump: audio.load({ sounds, files }) for a level, or gameAudio({ sounds, files }) for every level. | `audio.load({ sounds })`, or `gameAudio({ sounds })` |
| gameAudio takes music, sounds, files, context, hidden, seed, cache, loop, progress, signal, maxSeconds, distanceModel, refDistance, rolloffFactor and maxDistance, not musc. | the options' spelling |
| Name one of the song's parts: explore or fight. It has no part figth. | a part is a marker's name, as written in `layout.json` |
| Mark the song's parts first: each marker names a part, to the next marker (…). This song has none. | `npx @music2/web markers audio/music add explore 1` ([above](#music-parts-and-to)) |
| This song has no control danger. | add `value("danger", 0, { range: [0, 1] })` to the song's code, then `npx @music2/web check audio/music` |
| Set song.ts#1/@db without over: only a game value glides. | `over` only on a game value |
| Declare a stinger track in the song's code first: stinger("win", fn), whose clips play only as a stinger. This song has none. | declare it with `stinger("win", …)` ([above](#stingers)) |
| at takes a position, { x, y, z }, or an object with getWorldPosition, such as a three.js mesh: not 5. | give a mesh or `{ x, y, z }` |
| ears takes an object with a matrixWorld, such as a three.js camera, or null: not {}. | give the camera itself |
| refDistance is for a sound played at a position: give at too, or leave refDistance out. | a distance only with `at` ([above](#how-loud-with-distance)) |
| Cannot find module '../audio/music?music2' or its corresponding type declarations. (TypeScript) | add `"@music2/web/client"` to `types` in `tsconfig.json`, or, with no `types`, the reference line ([The Vite plugin](#the-vite-plugin)) |
| Give the import the folder of a music2 song: audio/musc has no music2.toml (imported by src/main.ts). | import the song's folder, the one with `music2.toml` |
| Fix the song in audio/music and save it: the page then reloads. m2 export said: … (over the page, in `vite`) | fix what `m2` names, at the file and line it gives; `npx @music2/web check audio/music` says it too |
| Top-level await is not available in the configured target environment (`vite build`) | Vite 7 or later, or `build: { target: "es2022" }` in `vite.config.ts` |
| m2 isn't installed for this computer: delete node_modules and package-lock.json, then run npm install, without --omit=optional. | as it says: a lockfile made on another computer left `m2` out |
| m2 doesn't run on Windows on x64 yet: … | use WSL, a Mac with Apple silicon, or Linux on x64 |
| `npx m2` runs something that isn't music2 | write `npx @music2/web`: npm's `m2` is another package |
| `npx tsc` asks to install a package `tsc`, or runs something that isn't TypeScript | `npm install --save-dev typescript` in the game's folder: then `npx tsc` is TypeScript's |
| on GitHub Pages the game's page is blank, and its files are "404 Not Found" | `base: "./"` in `vite.config.ts` ([Hosting](#hosting)), then build again |
| `npx @music2/web` asks to install `@music2/web` | it isn't installed where you ran it: say no, and run `npm install @music2/web` in the game's folder, so `m2` is the game's own version |
| This song plays a plugin (…). A web page can't load plugins. … | play std's or music2's own instruments instead of the plugin |
| This song plays @alice/felt-piano, which isn't one of music2's own packs. … | play music2's own packs, or serve the page with COOP and COEP ([A song in your web page](web-page.md#when-a-sound-takes-too-long)) |
| Piano's release is 1 s in this bundle, and its recordings are cut to fit it: it can go lower, not higher. Export with --whole piano to raise it. | lower it, or export the song with `--whole piano` ([Size](#size)) |
| music2 opens songs over https only (or http on this computer, for testing). | serve over https, or test on `localhost` |
| Write the same default, unit and range in both, or give this one another name: the game value "danger" is 0 at song.ts:4:16, and 0.5 at tracks/drums.ts:6:18. (`npx @music2/web check`) | make each `value("danger", …)` call say the same |
| Put the stinger "win"'s sound in a notes lane: a stinger plays notes, so it can't have an audio lane ("take"). (`npx @music2/web check`) | a stinger plays notes only |
| This game's audio is closed. | a call after `audio.close()` |
| setVolume takes master, music, sounds and muted, not musik. | the names' spelling ([Volume](#volume-the-options-menu)) |
| music takes a number from 0 to 1: not 2. | a volume from 0 to 1: a slider's `min="0" max="1"` |
| This browser can't play music2 songs: it has no AudioWorklet. | an old browser: catch it, and the game plays on silent ([the first example](#start-gameaudio-and-start)) |
| Could not find a declaration file for module 'three'. (`npx tsc`, TS7016) | `npm install --save-dev @types/three`, of `three`'s version |

## The example game

`core/web/examples/three-game/` in music2's code, and `node_modules/@music2/web/examples/three-game/` once installed: a three.js game in one short file, with both songs.

| File | What it is |
|---|---|
| `src/main.ts` | the game: a player who moves and jumps, five coins, and an enemy whose distance sets `danger`. It draws while the sound loads, and plays on silent where a browser can't play music2 |
| `audio/music/` | the music: two parts (explore, fight), a drums layer that follows `danger`, a stinger `win` |
| `audio/sounds/` | the sound bank: jump, coin (two takes), hit, and an explosion heard in 3D |
| `vite.config.ts`, `tsconfig.json`, `index.html`, `package.json` | a Vite game's own files |

To run it, copy the folder out of `node_modules`, then in the copy:

```bash
npm install
npx vite
```

[A song in your web page](web-page.md) tells every call of `@music2/web`, [@music2/web reference](web-reference.md) each one's TypeScript, options, events and errors, and [m2 commands](commands.md) every command of `m2`.
