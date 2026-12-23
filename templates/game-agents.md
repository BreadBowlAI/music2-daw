## music2: this game's music and sound effects

**In short**
- This game plays its music and sound effects with `@music2/web`. Each is a music2 song: a folder in
  this repo, `audio/music` (the music) and `audio/sounds` (the sound bank: one track per sound
  effect). A song is TypeScript (`song.ts`, `tracks/*.ts`) and JSON (`data/`, `layout.json`).
- Read `node_modules/@music2/web/docs/games.md` first. Other audio libraries work differently.
- Edit a song with `npx @music2/web`, and run `npx @music2/web check <song> --strict` after each edit.

### The API

```ts
// vite.config.ts: import music2 from "@music2/web/vite"; export default { plugins: [music2()] };
// tsconfig.json: add "@music2/web/client" to compilerOptions.types (beside "vite/client")
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2"; // a song's folder: the plugin builds it, you get its URL
import sounds from "../audio/sounds?music2";

// Draw frames first; await gameAudio in a try, so an old browser (no AudioWorklet) plays silent
const audio = await gameAudio({ music, sounds, refDistance: 14 }); // 3D: full level to 14 units
button.addEventListener("click", async () => {
  await audio.start(); // a click, a key or a tap's end starts sound at once
  await audio.music?.play(); // start() plays no music; it loops its first part (loop: false: once)
});
audio.setVolume({ music: 0.5, muted: false }); // options menu: master, music, sounds (0 to 1), muted
audio.play("jump"); // a sound effect: the bank's track "jump"
audio.play("coin", { pitch: 2, volume: 0.7, vary: 0.05 }); // semitones, 0 to 1, a random spread
audio.ears(camera); // hear from a three.js camera
audio.play("explosion", { at: enemy }); // in 3D, from a mesh (followed) or { x, y, z }
audio.play("hit", { at: enemy.position.clone() }); // a fixed point: where the enemy was
audio.music?.to("fight", { at: "bar" }); // the part marked "fight", from the next bar line
audio.music?.set("danger", 0.8, { over: 2 }); // a game value, moved there over 2 seconds
audio.music?.stinger("win", { at: "bar" }); // the stinger track "win", over the music
audio.music?.on("beat", (beat, time) => {}); // time: the AudioContext time it sounds at
const level = audio.load({ music: "/audio/l2/", files: { roar: "https://x.com/roar.mp3" } }, { progress });
await level.ready(); // load() needs no click; level.free() frees it; progress(p): p.fraction, a bar
```

### Rules that trip agents

1. Sound starts only at a `click`, a `keydown` or a quick tap's `touchend`: call `audio.start()` in
   one, such as a Start button's click. Called anywhere else (at load, `touchstart`), it waits for
   the player's next one, and sound effects played meanwhile play nothing. `start()` plays no
   music: `audio.music.play()` does, after it. Once it has run, every `play()` sounds from any
   event.
2. A sound effect is a track of the sound bank, named by its key (`jump`). Each clip on that track is
   one take: `play()` picks one, never the one it played last, so two takes alternate: give a sound
   heard often three or more, or `vary`. A sound's level is its channel in the bank's mixer
   (`song.ts`). A take starts at its clip's start, so start its notes there.
3. A part of the music is a marker: `npx @music2/web markers audio/music add fight 9` puts one on
   bar 9. It runs to the next marker, and `to()` loops it. The music starts in its first part,
   looping it. A beat is a quarter note; bar 9 of a 4/4 song is beat 32.
4. A game value is `value("danger", 0, { range: [0, 1] })` in the song's code, read wherever a number
   goes (a level, a filter); the game sets it by its name, `audio.music.set("danger", 0.5)`.
5. A stinger is a track declared with `stinger("win", …)` in place of `track("win", …)`: its clips
   play only when the game calls `stinger("win")`.
6. A song's code runs in `m2`, never in the game: import a song only as its folder with `?music2`,
   and keep songs outside `src/`. The page plays std and music2's own packs (`@m2/…`); no CLAP plugins.
7. Never edit `music2.lock` or anything in `.music2/`.
8. With audio input, open the WAV as audio. With image input, view the PNG. Otherwise report the
   measurements alone. Ask the person to listen in the game.
   A track's "as heard" compares with `listen`'s "before the master" line, not the mix. Keep the music
   about 6 dB under the sound effects heard most (games.md, "How loud").
   A sound in 3D is at its own level up to `refDistance` (10 unless given) from the camera: set it
   to the camera's distance from the action.
9. A sound is std's blocks (`vca`, `adsr`, `xrange`, the filters …) in a track's code: games.md's
   "Building blocks: std" says what each takes, with an example. Read it before you guess.
10. `vite build` runs `m2`. On GitHub Pages set `base: "./"` in `vite.config.ts`; games.md's
    "Hosting" has the CI workflow (Linux needs ALSA's `libasound2`). To type-check the game,
    `npm install --save-dev typescript @types/three` first: else `npx tsc` runs npm's unrelated `tsc`.
11. A file on another site loads only if its server allows CORS: `npx @music2/web check-address <url> --from <game's address>`.

### m2 commands

After `npm install`, run `npx @music2/web` in the game folder. Never use the unrelated `npx m2`.

| Command | What it does |
|---|---|
| `npx @music2/web new audio/music` | a new song (`--template game-sounds` for twelve designed sound effects, `--template empty` for no tracks) |
| `npx @music2/web check audio/music --strict` | build the song, say what is wrong, and exit 1 if any of it is an `error:` |
| `npx @music2/web search <words>` | find instruments, effects and samples, each with its id |
| `npx @music2/web add-track audio/sounds @m2/synths:synth-pluck --key coin --name Coin` | a track: a new sound effect |
| `npx @music2/web clips audio/sounds json -` | write clips and their notes: one gesture as JSON, on standard input (`npx @music2/web docs api` shows each) |
| `npx @music2/web write audio/music layout.json -` | write a whole file of the song, from standard input |
| `npx @music2/web controls audio/music` | every knob and game value, with its id |
| `npx @music2/web render audio/music mix.wav` | the song as a WAV |
| `npx @music2/web listen audio/music --bars 1-2 --wav mix.wav --png bands.png --strict --json` | loudness, bands, previews; exit 1 if a part is left out |
| `npx @music2/web compare audio/music --with edit.json --wav try.wav` | a change against the song, matched in loudness: `try.{before,after}.wav` |
| `npx @music2/web listen audio/music --value danger=1` | measure it with a game value set, never written |
| `npx @music2/web listen audio/music --bars 5 --stinger win` | measure a stinger's take, from bar 5, over the music |
| `npx @music2/web listen audio/music --bars 3-10 --to boss@bar` | measure a move to a part, as `to()` makes it |
| `npx @music2/web markers audio/music` | the markers (parts); `add <name> <bar>`, `remove <name>` |
| `npx @music2/web add-track audio/music @m2/synths:synth-pluck --key win --stinger` | a stinger track |
| `npx @music2/web delete-track audio/sounds door laser` | take sounds out, each its own undo step; then `delete-data audio/sounds assets/door.wav` for a sample one leaves |
| `npx @music2/web docs <page>` | any page of music2's guide (`npx @music2/web docs` lists them) |

### The docs

| Path | What |
|---|---|
| `node_modules/@music2/web/docs/games.md` | start here: a game's sound, every call with an example, std's blocks, hosting, every refusal with its fix |
| `node_modules/@music2/web/docs/web-page.md` | every call of `@music2/web` |
| `node_modules/@music2/web/docs/web-reference.md` | each call's TypeScript, options, events and errors |
| `node_modules/@music2/web/docs/code.md` | how a song is written: tracks, the mix, notes, units |
| `node_modules/@music2/web/docs/sounds.md` | the instruments and effects music2 has |
| `node_modules/@music2/web/docs/commands.md` | every `m2` command |
| `node_modules/@music2/web/examples/three-game/` | a whole small three.js game with music and sound effects, to copy from |
| `node_modules/@music2/web/js/index.d.ts` | the types |
