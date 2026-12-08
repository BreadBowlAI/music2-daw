# Sound and music for a web game

**In short**
- `@music2/web` gives a web game its music and its sound effects. You write both as music2 songs, folders in the game's own repo, and the game plays them live in the browser.
- Install it with `npm install @music2/web`, add its Vite plugin, and import each song's folder with `?music2` at the end.
- The music loops by itself, and follows the game: it moves between parts on the beat, a game value brings a layer in, and a stinger plays over it.
- Sound effects play at once. A sound bank is a song: each track is one sound effect, and each clip on it is one take.
- In a three.js game, sounds play in 3D: hear from the camera with `ears(camera)`, play from a mesh with `{ at: mesh }`.
- A browser starts sound only from a click, a key press or a tap's end: call `audio.start()` from one.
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
| web bundle | the folder music2 makes from a song for a page to play; the Vite plugin makes it for you |

## Install

```bash
npm install @music2/web
npx @music2/web --version
```

- `@music2/web` is the player, its Vite plugin, and `m2`, music2's command line, for this computer: a Mac with Apple silicon, or Linux on x64. On Windows, use WSL (Linux inside Windows).
- `npx @music2/web` runs that `m2`: it is the package's one command. Run it in the game's folder, or a folder inside it, after `npm install`: then it needs no network.
- Write it so, never `npx m2`. npm has an unrelated package called `m2`, which `npx m2` would fetch and run wherever `@music2/web` isn't installed, without asking in a script.
- Vite 8 is what music2 is tested with.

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

- `audio/music` starts as the Starter beat, a song that plays.
- `audio/sounds` starts as twelve designed game sounds, one track each (`click`, `hover`, `coin`, `jump`, `powerup`, `laser`, `hit`, `explosion`, `footstep`, `door`, `pickup`, `lose`), balanced in its mixer. Keep the ones you want, change them, add your own. `--template empty` starts with no tracks.
- Keep the songs outside `src/`. A song's TypeScript runs in `m2` when it builds the song, never in the game, so the game's own TypeScript must not check it.
- Each song gets its own `AGENTS.md`, about working on that song.
- After each change to a song, run `npx @music2/web check audio/music`: it builds the song and says what is wrong.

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

## The Vite plugin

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

| When you run | What the plugin does |
|---|---|
| `vite` (the dev server) | makes each song's bundle as the page first loads it, and again each time you save a change to the song: the page reloads with the new sound. A song that doesn't build shows `m2`'s words, with the file and line, over the page |
| `vite build` | puts each song's files in `dist/assets/<name>-<hash>/`. `<hash>` changes whenever the song does, so a host may keep the files for ever |

**Without Vite**, make the bundle yourself, into a new, empty folder your host serves, and give `gameAudio` its address:

```bash
npx @music2/web export audio/music --web public/audio/music
```

Then `gameAudio({ music: "/audio/music/" })`: the folder's address on your site. To export again, delete that folder first. [A song in your web page](web-page.md#in-a-game-built-with-vite) says how other bundlers do.

## Start: gameAudio and start()

`gameAudio` is one object for the whole game: the music, the sound effects, and the one `AudioContext` they play through. It opens both songs at once, and bakes every sound effect as the game loads.

```ts
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2";
import sounds from "../audio/sounds?music2";

const audio = await gameAudio({ music, sounds });

const button = document.createElement("button");
button.textContent = "Play";
document.body.append(button);
button.addEventListener("click", async () => {
  await audio.start(); // sound starts only from a click, a key press or a tap's end
  await audio.music?.play(); // start() plays no music; play() plays it, looping
  button.remove();
});
```

The music loops by itself: `play()` plays its first part over and over, or, when it has no parts (no markers), the whole song, to the end of its last bar. Background music never stops after one pass. `to()` moves it to another part ([below](#music-parts-and-to)), and `gameAudio({ music, loop: false })` plays it once.

| Option of `gameAudio` | What it is |
|---|---|
| `music` | the music's address: what `?music2` gives |
| `sounds` | the sound bank's address. Give `music`, `sounds` or both |
| `context` | your own `AudioContext`; without it, one is made at the speakers' own rate |
| `hidden` | `"pause"` (unless given): the sound pauses while the page is hidden; `"play"`: it plays on |
| `seed` | a whole number: the same random takes and spreads each run, for tests |
| `cache` | `true` (unless given): keep the files and the baked takes in the browser, so the next visit is fast |
| `loop` | `true` (unless given): the music loops, its first part, or the whole song when it has no parts. `false`: it plays once, then stops |
| `refDistance`, `rolloffFactor`, `maxDistance`, `distanceModel` | how every sound played in 3D gets quieter with distance ([below](#how-loud-with-distance)) |

| What it gives | What it is |
|---|---|
| `audio.start()` | starts sound. Call it from a `click`, `keydown` or `touchend` handler, before anything plays. Calling it again does no harm |
| `audio.play(name, options)` | plays a sound effect now ([below](#play-and-its-options)) |
| `audio.ears(camera)` | hears from the camera, in 3D ([below](#3d-with-threejs)) |
| `audio.music` | the music: `play()`, `stop()`, `to()`, `set()`, `stinger()`, `on()`; null without `music` |
| `audio.sounds` | the sound effects' names, sorted |
| `audio.context` | the one `AudioContext` everything plays through |
| `audio.close()` | stops everything and lets it go |

`audio.music` is a song, as [A song in your web page](web-page.md#what-a-song-does) tells: every call it has works here too.

## Sound effects: a sound bank

A sound bank is a music2 song:

- **Each track is one sound effect**, named by its key: the track `jump` is `audio.play("jump")`.
- **Each clip on a track is one take.** A sound with several takes plays one of them each time, never the one it played last, so a sound heard often doesn't sound like a machine.
- **A take** is what the bank plays when only that clip sounds: from the clip's start until it falls silent (10 s at most). So start a take's notes at its clip's start, or it starts with that silence.
- **Its level is the track's channel in the bank's mixer**, in `song.ts`: a quiet coin, a loud hit. Where a clip sits on the timeline doesn't matter.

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

Make a sound effect with `npx @music2/web`: add a track with its key, write its clips, check it, and render it to measure it.

```bash
npx @music2/web add-track audio/sounds @m2/synths:synth-pluck --key coin --name Coin
echo '{"op": "set", "module": "coin", "lane": "notes", "put": [{"start": 4, "length": 1, "notes": [{"pitch": "B5", "start": 0, "length": 0.1}, {"pitch": "E6", "start": 0.125, "length": 0.4}]}, {"start": 8, "length": 1, "notes": [{"pitch": "C6", "start": 0, "length": 0.1}, {"pitch": "G6", "start": 0.125, "length": 0.4}]}], "delete": []}' | npx @music2/web clips audio/sounds json -
npx @music2/web check audio/sounds
npx @music2/web render audio/sounds sounds.wav
```

- `npx @music2/web search <words>` finds instruments and effects, each with the id `add-track` takes; [Sounds and effects](sounds.md) lists them all. A sound can also be built from std's blocks, as the example's jump, hit and explosion are.
- Only std and music2's own packs (`@m2/…`) play in a page. A CLAP plugin can't.
- The game sounds template (`--template game-sounds`, above) has twelve designed sounds to copy from: each track's code says how it is made.
- Take out a sound with `npx @music2/web delete-track audio/sounds door`. A sample it played stays in `assets/`, and the command names it; `npx @music2/web delete-data audio/sounds assets/door.wav` deletes it, with its note.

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
| `at` | where the sound comes from in 3D: a three.js mesh (followed while it plays) or `{ x, y, z }` ([below](#3d-with-threejs)) |
| `max` | the most copies of this sound at once: 8 unless given. One more stops the oldest |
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
- A move lands exactly on that line, and from there the part loops until the game moves again.
- Called while the music is stopped, the music waits at the part's start, and `play()` plays from there.
- Another `to()` before a move lands replaces it.
- `audio.music.parts` lists the parts: `{ name, start, end }`, in beats.
- The `"state"` events say a move waits (`waiting`) and where it landed (`moved`); the `"part"` event names each part as it starts ([below](#beat-and-bar-events)).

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
- A value's name is a key: lowercase letters, digits and hyphens.
- `value()` with one name in several files is one game value: each call must say the same default, unit and range.
- `npx @music2/web controls audio/music` lists it by its name.
- `npx @music2/web listen audio/music --bars 1-4 --value danger=1` measures the music as the game plays it with danger at 1, and writes nothing into the song. Give `--value` once for each value; `render` takes it too.
- `npx @music2/web set audio/music danger 0.2` changes its default, in the code: what the music starts with.
- Set it before `play()`, and the music starts with it.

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

- Each clip of a stinger track is one take, as a sound effect's: a stinger plays one, never the one it played last.
- A move or a loop doesn't cut it; `stop()` does. A second stinger on the same track replaces the first.
- `to("fight")` and `stinger("win", { at: "bar" })`, called together, land on the same bar line.
- A stinger track can't have an audio lane: it plays notes.
- Add one with `npx @music2/web add-track audio/music @m2/synths:synth-pluck --key win --name Win --stinger`, then write its clip. `npx @music2/web check audio/music` names it a `stinger track`.
- No render plays a stinger where its clip sits. `npx @music2/web listen audio/music --bars 5-6 --stinger win` plays its take from bar 5's first beat over the music, and measures both (`--take 2` for its second take; `--tracks win` measures it alone).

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

## Phones and the iPhone's rules

| What happens | What music2 does, or you do |
|---|---|
| a tap | sound starts at a tap's end. Call `audio.start()` from `click` (a tap gives one too) or `touchend`, never `touchstart` or `pointerdown`: an iPhone starts no sound there, and `start()` refuses in words |
| the iPhone's silent switch is on | the game still plays: `start()` sets the page's audio session to `"playback"`, as music plays |
| the page is hidden: another tab, a locked phone, another app | the sound pauses, and goes on when the page shows again. `gameAudio({ hidden: "play" })` plays on |
| a call, Siri or another app takes the sound | it comes back when the page shows again, or at the next click, key or tap |
| the speakers run at another rate than the song (44.1 kHz) | music2 converts the song to the speakers' rate itself, with the app's own converter |
| testing on a phone from your computer over Wi-Fi | a page must come over https, or from the computer itself (`localhost`): serve the dev server over https (Vite's `server.https`), or test a build on your host |

## Hosting

- `vite build` puts the whole game in `dist/`. Put that folder on any static host: itch.io, GitHub Pages, Netlify, Cloudflare Pages, a game portal.
- **No special headers are needed.** A page without the two headers for shared memory (COOP and COEP) plays through messages instead, with the same sound. One with them plays through shared memory; both are fine.
- The page must come over https (or from `localhost`, to test).
- The browser keeps each file and each baked sound effect by its hash, so a second visit downloads almost nothing and bakes nothing.
- A strict Content-Security-Policy must allow WebAssembly (`'wasm-unsafe-eval'`), the game's own Workers (`worker-src 'self'`) and `blob:` scripts (`script-src 'self' blob:`).

## Size

| What | Its size |
|---|---|
| the engine, `engine.wasm`, once for every song | 3.7 MB, about 1.1 MB as a host sends it, compressed |
| the example's music, its bundle | 315 KB, about 100 KB compressed |
| the example's sound bank, its bundle | 305 KB, about 100 KB compressed |

- The whole example game, three.js included, is about 1.4 MB as a host sends it.
- A song is notes, not recordings, so its own files are small: 70 to 80 KB here. The rest of a bundle is the kernels (the compiled sound code) of the packs it plays: std's 133 KB, `@m2/synths`' 57 KB, `@m2/drums`' 47 KB. The browser keeps a file both songs hold once.
- Samples (recordings) a song plays go into its bundle whole: that is where a bundle grows.
- Game portals limit a game's size: Poki asks for 8 MB in all.

## When it says no

Every refusal is an `Error` whose words say the fix first.

| You see | The fix |
|---|---|
| The browser starts sound only after a click, a key press or a tap's end on the page: call audio.start() from one. | call `audio.start()` inside a `click`, `keydown` or `touchend` handler, not as the game loads |
| Sound starts at the end of a tap, a click or a key: call audio.start() from touchend, click or keydown, not touchstart. | listen for `click` or `touchend` |
| Call audio.start() first, from a click, a key press or a tap's end: browsers start sound only then. | a sound played before `start()`: start first |
| Play a sound the bank has: coin, hit or jump. It has no sound named "jmp". | name a track of the sound bank by its key |
| Put a clip on the track laser of the sound bank: it has no clip, so there is nothing to play. | write the track's clip: a clip is a take |
| gameAudio was given no sounds: give it sounds, the address of a sound bank's web bundle, to play jump. | `gameAudio({ music, sounds })` |
| gameAudio takes music, sounds, context, hidden, seed, cache, loop, distanceModel, refDistance, rolloffFactor and maxDistance, not musc. | the options' spelling |
| Name one of the song's parts: explore or fight. It has no part figth. | a part is a marker's name, as written in `layout.json` |
| Mark the song's parts first: each marker names a part, to the next marker (…). This song has none. | `npx @music2/web markers audio/music add explore 1` ([above](#music-parts-and-to)) |
| This song has no control danger. | add `value("danger", 0, { range: [0, 1] })` to the song's code, then `npx @music2/web check audio/music` |
| Set song.ts#1/@db without over: only a game value glides. | `over` only on a game value |
| Declare a stinger track in the song's code first: stinger("win", fn), whose clips play only as a stinger. This song has none. | declare it with `stinger("win", …)` ([above](#stingers)) |
| at takes a position, { x, y, z }, or an object with getWorldPosition, such as a three.js mesh: not 5. | give a mesh or `{ x, y, z }` |
| ears takes an object with a matrixWorld, such as a three.js camera, or null: not {}. | give the camera itself |
| refDistance is for a sound played at a position: give at too, or leave refDistance out. | a distance only with `at` ([above](#how-loud-with-distance)) |
| Cannot find module '../audio/music?music2' or its corresponding type declarations. (TypeScript) | add `"@music2/web/client"` to `types` in `tsconfig.json` |
| Give the import the folder of a music2 song: audio/musc has no music2.toml (imported by src/main.ts). | import the song's folder, the one with `music2.toml` |
| Fix the song in audio/music and save it: the page then reloads. m2 export said: … (over the page, in `vite`) | fix what `m2` names, at the file and line it gives; `npx @music2/web check audio/music` says it too |
| Top-level await is not available in the configured target environment (`vite build`) | Vite 7 or later, or `build: { target: "es2022" }` in `vite.config.ts` |
| m2 isn't installed for this computer: delete node_modules and package-lock.json, then run npm install, without --omit=optional. | as it says: a lockfile made on another computer left `m2` out |
| m2 doesn't run on Windows on x64 yet: … | use WSL, a Mac with Apple silicon, or Linux on x64 |
| `npx m2` runs something that isn't music2 | write `npx @music2/web`: npm's `m2` is another package |
| `npx @music2/web` asks to install `@music2/web` | it isn't installed where you ran it: say no, and run `npm install @music2/web` in the game's folder, so `m2` is the game's own version |
| This song plays a plugin (…). A web page can't load plugins. … | play std's or music2's own instruments instead of the plugin |
| This song plays @alice/felt-piano, which isn't one of music2's own packs. … | play music2's own packs, or serve the page with COOP and COEP ([A song in your web page](web-page.md#when-a-sound-takes-too-long)) |
| music2 opens songs over https only (or http on this computer, for testing). | serve over https, or test on `localhost` |
| Write the same default, unit and range in both, or give this one another name: the game value "danger" is 0 at song.ts:4:16, and 0.5 at tracks/drums.ts:6:18. (`npx @music2/web check`) | make each `value("danger", …)` call say the same |
| Put the stinger "win"'s sound in a notes lane: a stinger plays notes, so it can't have an audio lane ("take"). (`npx @music2/web check`) | a stinger plays notes only |
| This game's audio is closed. | a call after `audio.close()` |

## The example game

`core/web/examples/three-game/` in music2's code, and `node_modules/@music2/web/examples/three-game/` once installed: a three.js game in one short file, with both songs.

| File | What it is |
|---|---|
| `src/main.ts` | the game: a player who moves and jumps, five coins, and an enemy whose distance sets `danger` |
| `audio/music/` | the music: two parts (explore, fight), a drums layer that follows `danger`, a stinger `win` |
| `audio/sounds/` | the sound bank: jump, coin (two takes), hit, and an explosion heard in 3D |
| `vite.config.ts`, `tsconfig.json`, `index.html`, `package.json` | a Vite game's own files |

To run it, copy the folder out of `node_modules`, then in the copy:

```bash
npm install
npx vite
```

[A song in your web page](web-page.md) tells every call of `@music2/web`, and [m2 commands](commands.md) every command of `m2`.
