# Loading sounds from anywhere

**In short**
- **The aim.** A game loads its music and sounds from any address (its own site, a CDN, an R2 bucket, another server) whenever it needs them. It sees how far each has got, and hears, in words, when each is ready or has failed. On 2026-12-10 the owner asked for it to be "super flexible", and chose three of the four parts offered: plain audio files, one loader, and loading level by level. Long audio that plays while it downloads comes later.
- **What there is today.** `open(url, { progress, signal, integrity, maxBytes, cache })` opens a music2 song from any address whose server lets the page read it (CORS). `gameAudio({ music, sounds })` opens one song and one sound bank, once, at the start, with no progress and no way to load more.
- **Three additions:**
  1. **Plain audio files:** `files: { roar: "https://…/roar.mp3", step: [".../1.wav", ".../2.wav"] }`. They play by name with every `play()` option: takes, pitch, vary, volume, 3D, max.
  2. **One loader:** gameAudio takes `progress` and `signal`, and so does a new `audio.load()`. `progress(p)` gives one number for a bar, `p.fraction` from 0 to 1, and each item's state. Each item is ready as soon as it is ready, and a failed item has its own error in words. What loaded stays usable.
  3. **Levels:** `audio.load({ music, sounds, files })` gives a **level**, a group loaded together and freed together: `level.music`, `level.ready()`, `level.free()`.
- **Status: accepted, 2026-12-10.** The owner said yes ("Yes, build it"), with the decisions below. One track, `game-load`, rules GAME-80 to GAME-87.

## Words used here

| Word | Meaning |
|---|---|
| address | a URL: `/audio/sounds/` on the game's own site, or `https://…` anywhere |
| CORS | the rule that a page may read a file from another site only if that site's server says so in a header |
| item | one thing to load: a song, a sound bank, or one sound's files |
| level | the items one `audio.load()` asked for, loaded and freed together |
| plain file | an audio file music2 didn't make: MP3, M4A, WAV, Ogg |
| take | one way a sound sounds; `play()` picks one, never the last one played (GAME-24) |
| decode | turn a compressed file (MP3) into the samples a speaker plays |

## 1. What a developer writes

```js
import { gameAudio } from "@music2/web";

const showLoading = (p) => (bar.style.width = `${Math.round(p.fraction * 100)}%`);

// The start: the sounds every level uses (the menu's clicks), with a loading bar.
const audio = await gameAudio({ sounds: "/audio/menu-sounds/", progress: showLoading });

// Level 1, from the game's own site.
const level1 = audio.load({ music: "/audio/level1/music/", sounds: "/audio/level1/sounds/" }, { progress: showLoading });
await level1.ready();
level1.music.play();

// Level 2 loads in the background while the player is still in level 1.
const level2 = audio.load({
  music: "https://cdn.example.com/level2/music/",          // a music2 song
  sounds: "https://pub-123.r2.dev/level2/sounds/",          // a music2 sound bank
  files: {
    roar: "https://cdn.example.com/roar.mp3",               // one file: one take
    rain: ["https://cdn.example.com/rain-1.mp3", "https://cdn.example.com/rain-2.mp3"], // two takes
  },
}, { progress: showLoading });

await level2.ready("roar");      // just this one: the boss can roar before the rest arrives
audio.play("roar", { at: boss });

await level2.ready();            // everything, or an error that names each item that failed
level1.music.stop();
level2.music.play();
level1.free();                   // its sounds stop, its music closes, its memory is let go
```

## 2. Plain audio files

**What they are for.** Sounds that only exist elsewhere: an asset library on a CDN, voice lines a server makes, a player's own upload. A sound the musician has, they should put in a sound bank instead, by dragging the WAV onto a track. Then its takes, its mix and its effects are music2's, the app's Game Preview plays it, and `m2 listen` measures it.

**What plays.** Whatever the browser can decode (`decodeAudioData`). MP3, M4A (AAC) and WAV play in every browser. Ogg and Opus don't play on every iPhone. A file the browser can't decode fails in words that name the file and suggest MP3. The browser converts each file to the context's rate.

**How it plays.** The same as a baked take (GAME-24, GAME-25):
- an array of files is one sound's takes;
- it accepts every `play()` option;
- it plays through the sounds' gain, so `setVolume` moves it (GAME-50).

It gets no music2 mix and no effects: it plays as the file is.

**Limits.**
- A file may be 120 seconds long at most, unless the developer passes another `maxSeconds`. Two decoded minutes of stereo take 46 MB, which is a lot for a phone. Longer audio is for the later streaming part.
- `integrity` pins a file to its hash, as it pins a bundle (WEB-8): `{ url, integrity }` in place of the address.
- Files are kept in Cache Storage, as bundles are, unless `cache: false`.

## 3. One loader

**Items and their states.** Each address is one item. An item is `waiting`, then `downloading`, then `preparing` (a bank's takes baking, a file decoding), then `ready`; or it is `failed`, with its words. At most 6 downloads run at once, the browser's own limit for one site.

**`progress(p)`** is called at each item's change of state, and at most every 50 ms between. It gets:

| Field | What it is |
|---|---|
| `fraction` | 0 to 1, for a bar: bytes received over bytes expected; 1 only once every item is ready or failed |
| `done`, `total` | the bytes received and expected so far |
| `items` | each item: `name`, `kind` (`"music"`, `"sounds"` or `"file"`), `address`, `state`, `done`, `total`, `error` |

- The bar moves by bytes, not by items. three.js's loading manager counts items, and a game with one big song and four small files would see the bar jump to 80% and then wait.
- A bundle's size is known from its manifest. A file's size comes from its `Content-Length` header, and is counted once it is known.
- While items prepare, the bar holds still and their state says `preparing`, so a game can show "Preparing sounds…".

**When something fails.**
- Every item loads or fails on its own. One missing file doesn't stop the rest, as with Phaser's and PixiJS's loaders.
- `level.ready()` rejects with an error that names each failed item, with the fix first (section 5), and `error.failed` lists them. What loaded stays usable.
- `play()` of a sound whose file failed plays nothing, and the console says why, once: a game must not crash over one missing sound. A name the game never asked for still throws, as today, because that is a typo.
- `level.retry()` loads again only what failed: phones lose the network.
- `signal` (an AbortController's) stops every download of the level. So does `level.free()`.

## 4. Levels

`audio.load(items, options)` returns a level at once, and loads in the background. The downloads and the baking run in Workers, and the browser decodes files off the page's main thread. That matters on an iPhone, where a busy main thread interrupts the music (`docs/gaps.md`, the web).

| Part | What it does |
|---|---|
| `level.music` | the level's song, on the game's context and through its music gain; it loops as GAME-40 says; null until ready, and null for a level without music |
| `level.sounds` | the names of its sounds |
| `level.ready(name?)` | a Promise: resolves once every item is ready, or once the one named is; rejects as section 3 says |
| `level.progress` | the last `p` given to `progress` |
| `level.retry()` | loads what failed again |
| `level.free()` | stops its sounds (a 5 ms fade), closes its song, lets its samples go, frees its names; the cached files stay, so loading it again is quick |

- **Names are one per game.** A level that asks for a sound named like one already loaded is refused before anything downloads, in words that name where the first came from: "A sound named roar is loaded already, from https://…/level1/sounds/. Free that level first, or give this one another name."
- **What gameAudio loads is the game's own**, a level that lives until `audio.close()`.
- **One song plays at a time, as a rule of thumb.** Each song is a Worker running the engine, so two can play, but on a phone two cost twice. Moving from one song to another on the beat, or crossfading, is later (the games note, "Later").

## 5. Other sites: what their servers must do

- **CORS.** A file from another site loads only if that site's server sends `Access-Control-Allow-Origin` for the game's address. The error says so and how: "Couldn't load roar from cdn.example.com: its server doesn't let this page read it (CORS). Add a CORS rule that allows https://mygame.com: on R2, in the bucket's Settings ▸ CORS policy." The games guide gets a short section with the rule for R2, S3 and a plain server. Files on the game's own site, and on itch.io and GitHub Pages beside the game, need nothing.
- **No cookies are sent** (`credentials: "omit"`, as bundles are fetched today). Private files take a signed address (R2's and S3's presigned URLs), which works as any other.
- **A cross-origin isolated page** (WEB-10's shared ring) reads another site's file under CORS too, as the fetch asks for CORS; nothing more is needed.
- **Agents can't open a browser to see a CORS error.** So `npx @music2/web check-address <url> --from <game's address>` asks the server as a browser would, and prints in words whether a page there may read it, and the file's kind and size.

## 6. For agents

- The games guide gets one section, "Loading from anywhere", with the example above, each part run as written (WEB-39).
- `templates/game-agents.md` gets three lines, within AGENT-16's 8 KB.
- `index.d.ts` gets the types, each field documented.
- Every error says the fix first, and names the item and its address.

## 7. Tests

A new browser suite, `web-load`, at the PR tier in Chrome, Firefox and WebKit, with a second local server on another origin:
- with CORS and without it;
- a slow server, sending bytes at a set pace: `fraction` only grows, and reaches 1 once all is ready;
- a 404, a file that isn't audio, a file longer than `maxSeconds`, a wrong `integrity`: each fails in its words while the rest load, and `retry()` loads a fixed one;
- abort and `free()`: the sounds stop, the names free, the song's Worker ends;
- WAV and MP3 files play, with takes, pitch and 3D, through the sounds' gain (checked on the gain's output, as `web-sfx` does);
- a name loaded twice is refused before any download.

`check-address` is tested in Rust against a local server, with and without CORS.

## 8. Not in this note

- Long audio that plays while it downloads (the owner: later).
- A sound that loops until the game stops it, as a car's engine (track `game-held`, already planned).
- Moving between two songs on the beat, and crossfades.
- Other people's packs in a page: they need a cross-origin isolated page, for the watchdog (WEB-15).
- A microphone, voice chat.

## Decisions (accepted, 2026-12-10)

1. **The loader lives on the game's object**, not in a separate `loader()`. Sounds share one context and one set of names, so one owner of both is simpler for an agent to use.
2. **The bar is bytes, not items** (section 3).
3. **Items fail one by one**, never all or nothing (section 3).
4. **`ready()` is a method returning a Promise.** The level itself isn't "thenable": an object you can `await` directly confuses people and agents.
5. **Plain files get no music2 mix.** Their place is the sounds that only exist elsewhere; a sound the musician has goes in a sound bank (section 2).
6. **120 seconds** is the longest plain file, unless asked for another (section 2).

## As built: departures (track `game-load`, 2026-12-10)

1. **Plain files are fetched on the page's thread**, not in a Worker: `decodeAudioData` needs the game's AudioContext, which a Worker can't hold. The browser still fetches and decodes off the main thread. Bundles still download and bake in Workers.
2. **Only a file with `integrity` is kept in Cache Storage**, by its hash. Without a hash, a kept copy can't be told from a changed file, so the browser's own cache keeps it.
3. **A byte limit per file**, `maxSeconds` × 768,000, so a huge file stops before it is decoded.
4. **A failed file asks once more**, with a `no-cors` request stopped at once, to tell a CORS refusal from no answer (NET-7 says so).
5. **The bar:** an item whose size isn't known yet counts as the mean of the known ones; the bar holds at 0.99 while items prepare; `retry()` starts it again.
6. **The API:**
   - `ready(name)` takes sound names only (the music is ready when `ready()` resolves).
   - `load()` also takes `cache`, `loop` and `maxSeconds`.
   - `retry()` returns nothing.
   - `gameAudio` still rejects, closing everything, when one of its own items fails.
7. **While a bank loads, `play()` of a name nobody asked for warns** instead of throwing, as the bank's names aren't known yet; a bank's name clash is found once it opens.

## The build

One track, `game-load`: the contract first (GAME-80 to GAME-87), then `web-load`'s tests, then the code (`core/web/js/game.mjs`, a new `load.mjs`, `index.d.ts`), `check-address`, the games guide, and `templates/game-agents.md`. Then a dogfood run: a fresh agent gives the example game a second level from another origin, from the docs alone.
