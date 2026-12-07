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
npx @music2/web new audio/sounds --template empty
npx @music2/web agents
```

`m2` runs on a Mac with Apple silicon and on Linux on x64 (on Windows, in WSL). `npx @music2/web agents` tells your coding agent where these docs are.

## A game's sound

```ts
// vite.config.ts: import music2 from "@music2/web/vite"; export default { plugins: [music2()] };
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2"; // a song's folder: the plugin builds it
import sounds from "../audio/sounds?music2"; // the sound bank: one track per sound effect

const audio = await gameAudio({ music, sounds });

startButton.addEventListener("click", async () => {
  await audio.start(); // browsers start sound only from a click, a key or a tap's end
  await audio.music?.play();
});

audio.play("jump"); // a sound effect, now
audio.play("explosion", { at: enemyMesh }); // in 3D; audio.ears(camera) hears from the camera
audio.music?.set("danger", 0.8, { over: 2 }); // a game value the song reads
audio.music?.to("fight", { at: "bar" }); // the part marked "fight", from the next bar line
```

## Docs

They come with the package, matched to its version:

| Where | What |
|---|---|
| `node_modules/@music2/web/docs/games.md` | start here: a game's sound, every call with an example, every refusal with its fix |
| `node_modules/@music2/web/docs/web-page.md` | every call of `@music2/web` |
| `node_modules/@music2/web/docs/llms.txt` | the index of these docs, for agents |
| `node_modules/@music2/web/examples/three-game/` | a small three.js game with music and sound effects, to copy from |
| `npx @music2/web docs` | the whole guide of music2, built into `m2` |

Online: [the guide](https://breadbowlai.github.io/music2-daw/games.html), and [the example game](https://github.com/BreadBowlAI/music2-daw/tree/main/core/web/examples/three-game).

MIT OR Apache-2.0.
