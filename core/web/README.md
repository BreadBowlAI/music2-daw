# @music2/web

**In short**
- Music and sound effects for a web game, written as [music2](https://github.com/BreadBowlAI/music2-daw) songs in the game's own repo and played live in the browser.
- The music follows the game: parts that change on the beat, layers a game value brings in, stingers over the top. Sound effects play at once, in 3D with three.js.
- A song is a folder of TypeScript and JSON. `m2`, music2's command line, comes with this package: `npx @music2/web`.
- It is tested in Chrome, Firefox and WebKit (Safari's engine), and plays from any static host: no special headers needed.

## Install

```bash
npm install @music2/web
npx @music2/web new audio/music
npx @music2/web new audio/sounds --template game-sounds
npx @music2/web agents
```

`audio/music` starts as a short song that plays, `audio/sounds` as twelve game sounds to keep, change or drop (`--template empty` starts with none). `npx @music2/web agents` tells your coding agent where these docs are.

`m2` runs on a Mac with Apple silicon and on Linux on x64 (on Windows, in WSL). It runs in `vite build` too, so a CI build needs one of those: on Linux, glibc 2.35 or newer and ALSA's library (the package `libasound2`, or `libasound2t64` on Ubuntu 24.04 and newer).

## A game's sound

```ts
// vite.config.ts: import music2 from "@music2/web/vite"; export default { plugins: [music2()] };
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2"; // a song's folder: the plugin builds it
import sounds from "../audio/sounds?music2"; // the sound bank: one track per sound effect

const audio = await gameAudio({ music, sounds });

startButton.addEventListener("click", async () => {
  await audio.start(); // browsers start sound only at a click, a key or a tap's end (elsewhere it waits for one)
  await audio.music?.play();
});

audio.play("jump"); // a sound effect, now
audio.play("explosion", { at: enemyMesh }); // in 3D; audio.ears(camera) hears from the camera
audio.music?.set("danger", 0.8, { over: 2 }); // a game value the song reads
audio.music?.to("fight", { at: "bar" }); // the part marked "fight", from the next bar line
const level = audio.load({ files: { roar: "https://cdn.example.com/roar.mp3" } }); // more, later: a level
```

With TypeScript, add `"@music2/web/client"` to `types` in `tsconfig.json`, beside what is there: `"types": ["vite/client", "@music2/web/client"]`. To check types, `npm install --save-dev typescript` first, and `@types/three` for a three.js game: without TypeScript, `npx tsc` fetches npm's unrelated `tsc`.

On GitHub Pages a game lives at `/<repo>/`: set `base: "./"` in `vite.config.ts`. The games guide's Hosting has a whole workflow that builds and publishes it.

Not Vite? Any build tool works: export each song into your public folder (`npx @music2/web export audio/music --web public/audio/music --watch`) and give `gameAudio` its address (`{ music: "/audio/music/" }`). Next.js, webpack and Parcel carry the engine themselves; with esbuild or Rollup, `npx @music2/web copy-engine public/music2-web` and `engineFiles("/music2-web/")`. The games guide's "Any build tool" says more.

## Docs

They come with the package, matched to its version:

| Where | What |
|---|---|
| `node_modules/@music2/web/docs/games.md` | start here: a game's sound, every call with an example, std's blocks a sound is built from, hosting, every refusal with its fix |
| `node_modules/@music2/web/docs/web-page.md` | every call of `@music2/web` |
| `node_modules/@music2/web/docs/llms.txt` | the index of these docs, for agents |
| `node_modules/@music2/web/docs/llms-full.txt` | these docs in one file, to read or search at once |
| `node_modules/@music2/web/examples/three-game/` | a small three.js game with music and sound effects, to copy from |
| `node_modules/@music2/web/CHANGELOG.md` | what changed for a game in each version, and what to write instead |
| `npx @music2/web docs` | the whole guide of music2, built into `m2` |

Online: [the guide](https://breadbowlai.github.io/music2-daw/docs/games.html), and [the example game](https://github.com/BreadBowlAI/music2-daw/tree/main/core/web/examples/three-game).

MIT OR Apache-2.0.
