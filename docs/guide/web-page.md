# A song in your web page

**In short**
- `@music2/web` plays a music2 song in a web page you write: open, play, stop, seek, loop, turn a knob, render a WAV, and let an agent play a track live.
- It plays the song's **web bundle**, the folder `m2 export <song> --web <folder>` writes ([Export for a web page](songs.md#export-for-a-web-page)). Put that folder on any web host, over https.
- It sounds like the app: the same engine, the same sounds, the same bits as `m2 render`.
- Install it with `npm install @music2/web`, or copy its files from music2's code into your site (below).
- For a game, [Sound and music for a web game](games.md) shows it all: music that follows the game, sound effects, 3D, and a whole small game to copy.
- A browser starts sound only at a click, a key press or the end of a quick tap. Call `play()` from one (`click`, `keydown` or `touchend`) and the sound starts at once. Called anywhere else (as the page loads, or from `touchstart`), it waits for the player's next tap, click or key press. Once sound runs on the page, `play()` plays at once from anywhere.
- It plays at the speakers' own rate, whatever the song's; on a phone it pauses while your page is hidden and comes back after a call ([below](#on-phones-and-in-tabs)).
- It works with any build tool, or none, in three steps: export the song into your site's public folder, give the player its address, and, where the build tool doesn't carry the engine's two files (esbuild, Rollup), copy them with `npx @music2/web copy-engine` and name them with `engineFiles` ([In any page](#in-any-page-three-steps)). Vite, webpack, Parcel and Next.js carry them by themselves: [a table](#build-tools) says what each needs.
- With Vite, music2's plugin is a shortcut: it imports a song's folder and makes its bundle for you ([With Vite](#with-vite-import-the-song)).
- A song with someone else's pack plays only on a page served with the two headers for shared memory: then the page can stop that pack's sound if it hangs ([below](#when-a-sound-takes-too-long)).
- Of a recorded instrument (a piano, a drum kit) the bundle keeps only what the song's notes play: a page can't feed that track new notes or raise its sampler's tune or release, and `--whole` keeps the recordings whole ([below](#recorded-instruments-only-what-the-song-plays)).

This page is for people who make web pages. The words a page uses:

| Word | Meaning |
|---|---|
| bundle | the folder `m2 export --web` writes: one song, ready for a page |
| beat | a quarter note, counted from the song's start (beat 0) |
| control | a knob of the song: a number it plays, like a filter's cutoff (`m2 controls` lists them) |
| setting | a choice that decides what is built, like a synth's voices: a page can't change one |
| CORS | headers a web host sends so a page on another site may read its files |
| cross-origin isolated | a page served with two headers (COOP and COEP); it gets shared memory |
| stranger's pack | a pack that isn't std or one of music2's own: someone else's code |

## Get @music2/web

```bash
npm install @music2/web
```

It brings `m2` too, for this computer: `npx @music2/web`. Without npm, it is plain JavaScript files and music2's engine, built from music2's code. In a checkout of music2:

```bash
cargo build --locked --release --target wasm32-unknown-unknown -p m2-web
mkdir -p mysite/music2-web
cp core/web/js/{index.mjs,index.d.ts,player.mjs,worker.mjs,worklet.mjs,ring.mjs,engine.mjs,bundle.mjs,feeds.mjs,life.mjs,game.mjs,load.mjs,random.mjs} mysite/music2-web/
cp target/wasm32-unknown-unknown/release/m2_web.wasm mysite/music2-web/engine.wasm
```

Keep the files together: `index.mjs` loads the others from beside itself. `index.d.ts` gives your editor the types. Served from another site than your page (a CDN), tell it where they are with `engineFiles` ([below](#copy-the-engine-enginefiles)): a browser starts a Worker only from the page's own site, and `engineFiles` starts it from there.

### In any page: three steps

`@music2/web` has two files besides its scripts: the engine, `engine.wasm`, and the engine's Worker, `worker.mjs` (with the four small modules it imports). A build tool (a program that gathers your site's code into a few files) must copy both into the built site. Most do it by themselves; where yours doesn't, step 3 does it.

1. **Export the song** into your site's public folder, the one your build tool copies as it is (`public/` for Vite, Next.js and most others): `npx @music2/web export audio/music --web public/music`. Add `--watch` while you work: it makes the bundle again each time you save a change to the song ([below](#make-the-bundle-again-as-the-song-changes)).
2. **Give the player its address**, in your page's code:

```js
import { open } from "@music2/web";
const song = await open(new URL("./music/", location.href).href);
startButton.onclick = () => song.play();
```

3. **Only if your build tool doesn't carry the engine** (esbuild, Rollup: [the table](#build-tools)): copy it into the public folder, and say where it is, before you open a song:

```bash
npx @music2/web copy-engine public/music2-web
```

```js
import { engineFiles, open } from "@music2/web";
engineFiles("/music2-web/"); // where copy-engine put the engine, as your site serves it
```

When the engine is missing, `open()` says so and gives step 3: "The engine's Worker didn't start: the build tool left out its file. …"

### Build tools

Each is tried by a browser suite: a tiny page built with the tool, minified, that plays a song from a click (`web-bundlers`, and `web-vite` for Vite).

<!-- build-tools -->
| Tool | Tried by | What it needs for music2 |
|---|---|---|
| Vite | web-vite, web-vite-plugin | nothing; its plugin is a shortcut that makes each song's bundle ([below](#with-vite-import-the-song)) |
| Next.js | web-bundlers | nothing: open the song in a client component ([React and Next.js](#react-and-nextjs)) |
| webpack 5 | web-bundlers | nothing |
| Parcel 2 | web-bundlers | nothing |
| Rollup | web-bundlers | `@rollup/plugin-node-resolve` (to find any npm package), then step 3: `copy-engine` and `engineFiles` |
| esbuild | web-bundlers | `bundle: true` and `format: "esm"`, then step 3: `copy-engine` and `engineFiles` |
| No build tool | web-bundlers | the package's files on your site, beside each other (nothing), or from a CDN: `engineFiles` with the CDN's address of its `js/` folder |
| Bun, Rspack, others | no | try it; if `open()` says the Worker didn't start, step 3 |

Tried with Vite 8.3, Next.js 16.4 (Turbopack, its default; its `--webpack` build by hand too), webpack 5.113, Parcel 2.16, Rollup 4.68 and esbuild 0.28.

From a CDN, with no build tool at all, as jsDelivr serves npm packages:

```html
<script type="module">
  import { engineFiles, open } from "https://cdn.jsdelivr.net/npm/@music2/web@0.6.2/js/index.mjs";
  engineFiles("https://cdn.jsdelivr.net/npm/@music2/web@0.6.2/js/");
</script>
```

### React and Next.js

**React.** Open the song in an effect, play it from a click, and close it when the component goes. In development, React runs an effect twice on purpose: this closes the first song before it opens the second.

```jsx
import { open } from "@music2/web";
import { useEffect, useRef } from "react";

export function Music() {
  const song = useRef(null);
  useEffect(() => {
    const opening = open(new URL("/music/", location.href).href).then((s) => (song.current = s));
    return () => void opening.then((s) => s.close(), () => {});
  }, []);
  return <button onClick={() => song.current?.play()}>Play</button>;
}
```

**Next.js.** The same component, with `"use client";` as its first line: a song opens only in the browser, never while Next.js renders a page on the server. Put the bundle in `public/music`. Next.js carries the engine itself, with Turbopack or webpack.

### Copy the engine: engineFiles

`npx @music2/web copy-engine <folder>` copies `engine.wasm`, `worker.mjs` and the modules it imports into `<folder>` (made if it isn't there), and nothing else. It needs no `m2`, so it runs on any computer with Node, Windows too. Run it again after each update of `@music2/web`: your page's script and its engine must be one version. Putting it in your build script does that for you, such as `"build": "npx @music2/web copy-engine dist/music2-web && esbuild src/main.js --bundle --format=esm --outdir=dist"`.

`engineFiles(where)` says where they are, for every song and game opened after it:

| `where` | Means |
|---|---|
| `"/music2-web/"` (or a `URL`) | the folder copy-engine filled, as your site serves it; a relative address is read from the page's |
| `{ engine, worker }` | each file's own address, when your tool renames files; leave one out for the package's own |
| `null` | the package's own files again, beside its script |

A Worker on another site starts from a small script of the page's own that imports it: that site must allow CORS (jsDelivr and unpkg do). With a strict Content-Security-Policy, allow `blob:` Workers then (`worker-src 'self' blob:`).

### Make the bundle again as the song changes

```bash
npx @music2/web export audio/music --web public/music --watch
```

Run it beside your build tool's dev server (`next dev`, `npx webpack serve`, `npx parcel`): each time you save a change to the song, it makes the bundle again, and puts it in place whole; reload the page to hear it. A song that doesn't build says why, with the file and line, and the page keeps the last bundle that did. Ctrl-C stops it. Started again, it replaces the bundle it made before. Don't give `open` an `integrity` while you watch: each export has a new one. With Vite, its plugin does all this and reloads the page itself.

### With Vite: import the song

`@music2/web/vite` is a plugin for Vite. It makes the song's bundle from the song's folder each time the game builds, so you never run `m2 export` yourself.

In `vite.config.js`:

```js
import music2 from "@music2/web/vite";

export default { plugins: [music2()] };
```

In your game's code, import the song's folder with `?music2` at the end. You get the address of its bundle:

```js
import { gameAudio } from "@music2/web";
import music from "../audio/music?music2";
import sounds from "../audio/sounds?music2";

const audio = await gameAudio({ music, sounds });
```

With TypeScript, add `"@music2/web/client"` to `types` in `tsconfig.json`'s `compilerOptions`, beside what is there, so it knows the import is an address (a string): in a Vite game, `"types": ["vite/client", "@music2/web/client"]`. A name left out of `types` isn't loaded, so never replace the list. To check types, install TypeScript in the game, `npm install --save-dev typescript`: without it, `npx tsc` fetches npm's unrelated package `tsc`.

| When you run | What the plugin does |
|---|---|
| `vite` (the dev server) | makes the bundle as the page first loads, and again each time you save a change to the song: the page reloads with the new sound. A song that doesn't build shows `m2`'s words, with the file and line, over the page |
| `vite build` | puts each song's files in `assets/<name>-<hash>/` beside the game's. `<hash>` changes whenever the song does, so a web host may keep the files for ever |

- Keep each song in a folder of its own, outside `src/` (here `audio/music`), so the game's TypeScript doesn't check the song's code.
- A GitHub Pages project site lives at `/<repo>/`, where a game built for `/` finds none of its files: set `base: "./"` in the Vite config, and the plugin follows it. [Hosting](games.md#hosting) has a whole workflow that builds and publishes it.
- The plugin runs the `m2` that npm installs with `@music2/web`. Without npm, name yours: `music2({ m2: "/Applications/music2.app/Contents/MacOS/m2" })` on a Mac, `music2({ m2: "/usr/bin/m2" })` with music2's Linux package.

## Put the song on the web

```bash
m2 export ~/Music/music2/"My song" --web mysite/songs/my-song
```

It prints `integrity sha256-…`: give that to `open`, and the page plays exactly these files or none.

### Recorded instruments: only what the song plays

A recorded instrument (a piano, a drum kit, guitars, strings) is many recordings: every note, every velocity layer, every take. A song plays a few of them, and only the start of most. So the bundle keeps of each recording only what the song's notes reach: the first part of the pack's own file, and none of a recording no note plays. The kit's 41 s groove: 51.6 MB whole, 14.7 MB kept so, and a page holds it in 69 MB of memory instead of 231 MB (a 16-bit recording takes 2 bytes a sample).

`m2 export` says what it kept, track by track:

```text
Recordings, each kept as far as the song's notes reach it (--whole keeps them whole):
  Drums: 540 recordings: 180 whole, 360 left out: 13.9 MB of 50.9 MB, and 68.6 MB of memory as a page plays them
A page can't open a feed on Drums: export with --whole drums for that.
```

The song plays as written, the same sound as in the app: from any place, in a loop, part by part, its sound bank's takes, `render()`. Two things could play what was left out, so a page refuses them, in words:

| A page can't | Because | To do it |
|---|---|---|
| open a feed on that track | a feed may play any note | `m2 export … --whole drums` |
| raise its sampler's `tune` or `release` (lower is fine) | it reads further into each recording | `m2 export … --whole piano` |

| Flag | Keeps whole |
|---|---|
| `--whole` | every recording |
| `--whole <track>` | the recordings of that track (its key, as `song.tracks` gives it); give it once for each track |

A track whose sampler something else moves (a note effect in front of it, or code that moves its pitch) can't be cut safely: export keeps it whole, and says so.

**Memory.** A phone closes a page that takes too much memory, without a word. So before it fetches anything but the manifest, `open()` counts the memory the song's recordings will take, the number `m2 export` prints, and refuses a song over `maxMemory` (256 MB unless you give another): "This song needs 137 MB of memory to play; this page allows 128 MB." Cut what you can, or give a page that knows its songs a bigger `maxMemory`.

**Credits.** Some packs' licences ask you to credit them where your page plays their sound: CC BY (Creative Commons Attribution), as the library's recorded drum kit and grand piano are. `m2 export` names each one after its list of samples, and the page reads the same lines as `song.credits`, one per pack: `name`, `version`, `authors`, `license`, `credit` (true when the licence asks) and `cut` (true when the bundle cut its recordings, which counts as a change).

```js
for (const c of song.credits.filter((c) => c.credit)) {
  // "@m2/grand-piano 0.2.0 by Alexander Holm (recordings), music2. CC-BY-3.0, cut by music2."
  credits.append(`${c.name} ${c.version} by ${c.authors}. ${c.license}${c.cut ? ", cut by music2" : ""}. `);
}
```

| The host must | Why |
|---|---|
| serve https (http works only for `localhost`, to test) | music2 opens songs over https only |
| serve the folder at the address you give, with no redirect | music2 never follows one: give the address the files are at, ending in `/` |
| serve `.mjs` files as `text/javascript` | browsers load modules only so |
| send `Access-Control-Allow-Origin` on the bundle's files, when the bundle is on another site than the page | without it the browser hides the files from the page (CORS) |

The bundle may be on another site; `@music2/web` itself may not.

**Shared memory.** Serve the page with `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`, and the engine hands sound to the speakers through shared memory. Without them it uses messages instead. Both play the same sound; `state.isolated` says which. With the two headers, every file from another site needs CORS (or `Cross-Origin-Resource-Policy`), images too. A song that plays a stranger's pack needs the two headers ([below](#when-a-sound-takes-too-long)).

**Content-Security-Policy.** A strict policy may block the engine: it needs `'wasm-unsafe-eval'` to run WebAssembly, `worker-src 'self'` (and `blob:` when `engineFiles` names another site), and `blob:` scripts (`script-src 'self' blob:`), as the part that sends sound to the speakers loads from one. Not tested yet.

## A page

```html
<!doctype html>
<button id="play">Play</button> <button id="stop">Stop</button>
<input id="cutoff" type="range" min="200" max="4000" value="420">
<span id="where"></span>
<script type="module">
  import { open } from "./music2-web/index.mjs";
  const $ = (id) => document.getElementById(id);
  const song = await open("https://example.com/songs/my-song/", {
    integrity: "sha256-…", // what m2 export printed
    progress: (done, total) => ($("where").textContent = `${Math.round((100 * done) / total)}%`),
  });
  song.on("state", (s) => ($("where").textContent = `bar ${s.bar}, beat ${s.beat.toFixed(1)}`));
  $("play").onclick = () => song.play().catch((e) => alert(e.message));
  $("stop").onclick = () => song.stop();
  $("cutoff").oninput = () => song.set("tracks/bass.ts#3/0", Number($("cutoff").value));
</script>
```

`tracks/bass.ts#3/0` is a control's id: `song.controls` lists them all, with each one's label, unit and range.

## What a song does

Each call's TypeScript, with every option, event and error: [@music2/web reference](web-reference.md).

| Call | What it does |
|---|---|
| `open(url, options)` | fetches the bundle, checks every file's hash, and starts the engine. Options: `integrity`, `maxBytes` (256 MB unless given), `maxMemory` (the most memory the song's recordings may take: 256 MB unless given), `cache` (keep files by hash; true unless given), `context` (your own `AudioContext`, at any rate), `hidden` (`"play"` to play on while the page is hidden; it pauses unless given), `seed` (a whole number: the stingers' takes in the same order each time), `signal` (an `AbortSignal` that stops the downloads), `progress(done, total)` |
| `song.name`, `sampleRate`, `seconds` | the song's name, its rate in Hz, and its length to the last clip's end |
| `song.beats`, `song.bars` | its length in music: the beats to the end of its last bar, and how many bars. `song.loop({ start: 0, end: song.beats })` loops the whole song |
| `song.tracks` | each track: `key`, `label`, `lanes`, and `feed` (the notes lane a feed plays, or null); and `stinger: true` for a stinger track |
| `song.parts` | the song's parts: each marker in the song names one, from it to the next marker (the last to the end of its last bar): `{ name, start, end }`, in beats. None without markers |
| `song.controls` | each knob: `id`, `label`, `unit`, `value`, `range`, `log`, `default` |
| `song.play()` | plays from where the song is. Once sound runs on the page (after a click started it, or a game's `audio.start()`), at once, from anywhere. Before then: from a click, a key press or a tap's end it starts at once; from anywhere else, at the player's next one, as browsers start sound only then. It resolves once the sound runs. After the song ended, from the start |
| `song.stop()` | stops; sounds ring out, as in the app |
| `song.seek(beat)` | goes to a beat, playing or not; at once, wherever it is |
| `song.loop({ start, end })` | loops between two beats; `loop(null)` stops looping |
| `song.set(id, value)` | turns a knob, in its unit; heard at once (about 0.1 s: the sound the engine has made ahead) |
| `song.set(name, value, { over })` | sets a game value (`value("danger", 0)` in the song's code) by its name; with `over`, in seconds, it moves there smoothly, in a straight line |
| `song.to(part, { at })` | moves to a part, by its marker's name, and loops it: at the next bar line, or `at: "beat"`, `"end"` (the end of the part that plays) or `"now"`. It lands exactly on that line. Stopped, the song waits at the part's start, and `play()` plays from there |
| `song.stinger(track, { at })` | plays a stinger track over the music, from the next beat, or `at: "bar"`. A stinger track is one the song's code declares with `stinger("win", …)` in place of `track(…)`: its clips play only so, never where they sit. Each clip is a take: a stinger plays one, at random, never the one it played last (`open`'s `seed`, a whole number, makes the order the same each time). A move or a loop doesn't cut it; `stop()` does |
| `song.on("beat" \| "bar" \| "part", f)` | tells `f(value, time)` each beat, bar line and part the song plays: the beat, the bar (from 1) or the part's name, and the `AudioContext` time it sounds at, about 0.1 s ahead, so a game can play a sound or draw a frame exactly on it |
| `song.render({ from, seconds })` | the WAV `m2 render` writes (seconds, as its `--from` and `--seconds`; the whole song without): `{ left, right, wav() }`. Your knob turns don't reach it: it renders the song as the bundle has it |
| `song.on("state", f)` | tells `f` each change: `{ why, playing, beat, bar, seconds, loop, part, waiting, underruns, isolated }` |
| `song.on("fault", f)` | tells `f` a sound that stopped while it played: `{ code, words }`; the rest plays on ([a sound that takes too long](#when-a-sound-takes-too-long)) |
| `song.close()` | stops and lets the engine go |

`why` in a state is `play`, `stop`, `seek`, `loop` or `to` (a call the engine has done), `moved` (a move to a part landed), `ended` (the song played to its end and stopped), or `time` (where it is heard, ten times a second while it plays). `part` is the part the state's beat is in, and `waiting` a move that waits for its line: `{ part, at, beat }`, the beat it lands on. `underruns` counts moments the speakers wanted sound the engine hadn't made yet: a busy computer, heard as a click.

A song with no loop ends like `m2 render` ends it: after the last clip, once it has been silent for half a second (10 s at most).

## A game's sound

`gameAudio` is one object for a whole game: its music, and its sound effects. [Sound and music for a web game](games.md) shows each call in a game, with a whole small game to copy. The sound effects are a **sound bank**: a music2 song in which each track is one sound effect, named by its key (`jump`), and each clip on that track is one **take** (one way it sounds). As the game loads, each take is made into sound once (**baked**), so `play()` sounds at once.

| Call | What it does |
|---|---|
| `gameAudio({ music, sounds, context, hidden, seed, cache })` | opens the music's bundle and the sound bank's, at once, and bakes each take. `music` and `sounds` are each a bundle's address (give one, both, or nothing: `gameAudio()` loads nothing, and every level comes from `audio.load()`); `context` your own `AudioContext`; `hidden` as `open`'s; `seed` a whole number, for the same random takes each run, the music's stingers too; `cache` (true unless given) keeps the baked takes, so the next visit bakes nothing |
| `audio.context` | the one `AudioContext` everything plays through. With three.js's own audio too, call `THREE.AudioContext.setContext(audio.context)` first |
| `audio.music` | the music: a song, as `open` gives it (the table above), or null |
| `audio.sounds` | the sound effects' names: every one the game can play now |
| `audio.load({ music, sounds, files }, { progress, signal })` | loads more in the background, from any site that allows it (CORS): a **level**, its music, its sound bank and its plain audio files (MP3, M4A, WAV, each a sound by its name), with a loading bar. It needs no click: call it at the page's load. `level.ready()` waits for it (`level.ready("music")` for its music alone), `level.retry()` loads again what failed, `level.free()` lets it go. `gameAudio` takes `files`, `progress`, `signal` and `maxSeconds` too ([Loading from anywhere](games.md#loading-from-anywhere)) |
| `audio.start()` | starts sound: at once from a click, a key press or a tap's end; from anywhere else, at the player's next one. Until then `audio.play(name)` plays nothing; from then, it and the music play at once from any event. It plays no music: `audio.music.play()` does |
| `audio.play(name, { pitch, volume, vary, at, max })` | plays one take of a sound effect, now; never the same take twice in a row. `pitch` in semitones (2 is a little higher), `volume` 0 to 1, `vary` a random spread of pitch and volume for each play (0.05 is a little), `at` where it comes from in 3D (`{ x, y, z }`, or a three.js mesh, followed while it plays), `max` the most copies at once (8 unless given; one more stops the oldest). Gives `{ stop() }` |
| `audio.ears(camera)` | hears from the camera (or anything with a `matrixWorld`), followed each frame; `ears(null)` stops |
| `audio.setVolume({ master, music, sounds, muted })` | the player's volume, for an options menu: any of `master` (everything), `music` and `sounds` (the sound effects), each 0 to 1, and `muted`; each moves smoothly, in about 60 ms. `audio.volume` says what they are ([Volume](games.md#volume-the-options-menu)) |
| `audio.close()` | stops everything and lets it go |

A take is what the sound bank plays when only that clip sounds, from its clip's start until it falls silent (10 s at most). It goes through the bank's mixer and master, so set each sound's level there: a quiet coin, a loud hit. Start a take's notes at its clip's start, or the take starts with that silence.

**A sound bank to start from:** `m2 new audio/sounds --template game-sounds` makes one with twelve sound effects, balanced in its mixer: `click`, `hover`, `coin`, `jump`, `powerup`, `laser`, `hit`, `explosion`, `footstep`, `door`, `pickup` and `lose`. Its code says how each is made, so change them, or copy one to make another.

## On phones and in tabs

| What happens | What music2 does |
|---|---|
| the speakers run at another rate than the song (44.1 kHz speakers, a 48 kHz song) | the engine makes the song at its own rate and converts it to the speakers', with the app's own converter: the same sound the app plays there |
| a tap | sound starts at the tap's end (`touchend`). An iPhone starts none at `touchstart`, nor at the end of a touch held a moment: a `play()` called there waits for the next quick tap |
| an iPhone's silent switch is on | the song still plays, as music does: `play()` sets the page's audio session to `"playback"` (unless you set another type) |
| your page is hidden: another tab, a locked phone, another app | the song pauses where it is, and goes on from there when the page is shown. `open(url, { hidden: "play" })` plays on |
| a phone call, Siri or another app takes the sound | when your page is shown again, or at the next click, key or tap, the sound comes back, while the song plays. To keep it quiet, call `stop()` |

A song listens for clicks, keys and taps on the whole page to bring its sound back. It never stops one or changes what it does.

## Let an agent play

An agent can play a track of the song live: it writes notes a few bars ahead of the playhead, and the page plays them, as in the app ([Playing live](live.md)). The messages are the app's, the [feed protocol](feed-protocol.md) (`feed/1`), but for one thing: a page plays a live note without its `bend`. The agent, its model and the connection to it are yours: `@music2/web` calls no model and opens no connection.

| Word | Meaning |
|---|---|
| feed | one track's notes, written live, named by its track (`bass`) |
| relay | your page's code that passes messages between your agent and the song |
| put | one write: "the notes from beat 16 to beat 24 are these" |
| `low` | the event that says: write the next bars now |

**Pass your agent's messages through.** `song.feeds` takes each message and gives the answer the app would give. Here the agent is on the other end of a WebSocket:

```js
const relay = song.feeds;
relay.on((event) => socket.send(JSON.stringify(event)));            // each feed event, to the agent
socket.onmessage = async (m) => {
  const { id, act, body } = JSON.parse(m.data);                     // act: open, put, status, close
  socket.send(JSON.stringify({ id, answer: await relay.handle(act, body) }));
};
```

The bodies are the app's without `session`: `{"track": "bass", "low_bars": 4, "as": "Claude"}` opens, `{"feed": "bass", "from": 16, "to": 24, "notes": [{"pitch": "A1", "start": 16, "length": 0.5}], "as": "Claude"}` puts. A refusal comes back as `{"error": "<words>"}`, never thrown. The play button stays yours: an agent can't press Play.

**Or play from your own code.** `song.feed` opens one feed:

```js
const bass = await song.feed("bass", { lowBars: 2, writer: "my bot" });
bass.on("low", async (s) => {
  const from = s.written_to;
  await bass.put(from, from + 8, notesFor(from)); // your notes, `start` in song beats
});
```

| Call | What it does |
|---|---|
| `song.feeds.handle(act, body)` | one `feed/1` message: its answer (refusals as `{ error }`) |
| `song.feeds.on(f)` | tells `f` each feed's state: `{ t: "feed", feed, why, playhead, written_to, buffer, … }` |
| `song.feed(track, { lowBars, writer })` | opens a feed on the track's notes lane (low mark: 4 bars unless given) |
| `feed.put(from, to, notes)` | the notes from beat `from` to before `to` are these (an empty list is a rest) |
| `feed.status()` | its state now |
| `feed.on(why, f)` | `low`, `empty`, `jump` or `closed`; or `state` for every state |
| `feed.played()` | the notes that played, as a lane file writes them: keep them as you like |
| `feed.close()` | ends its notes at once |

Notes reach the sound about 0.17 s after a put: a note that starts sooner is left out and counted as `late`. The app's **Keep what played** isn't on a page, as a page has no song files: `played()` gives you the notes instead.

## When a sound takes too long

A stranger's pack is someone else's code. If its sound hangs (it never finishes its work), the page stops it, as the app does. This needs the two headers for shared memory ([above](#put-the-song-on-the-web)): without them a page refuses the song.

| What happens | How long |
|---|---|
| the page sees the sound is stuck, and stops the engine | 0.1 s after the sound began its work (5 s while it renders a WAV) |
| a new engine starts, and the song goes on from where you heard it, without that sound | about 0.05 s more |
| `song.on("fault")` tells you which sound, once: "Spin on Spinner, from @test/spin, took too long and was stopped. It stays silent until the song is opened again. The rest of the song plays on." | |

- Everything you set goes on: each knob you turned, the loop, Play or Stop, and every feed with its notes.
- The page itself never waits: your buttons and animations go on while the engine starts again.
- Each time, the sound stops for a moment, about 0.15 s. The app silences just the one sound; a page stops it all for that moment.
- That sound stays silent until you open the song again (`open`).
- `render()` that reaches a stuck sound fails: "Spin on Spinner, from @test/spin, took too long and was stopped, so the file wasn't made." The song plays on.
- std's sounds and music2's own packs' are never stopped: they are music2's own code, tested with it.

## When it says no

Each refusal is an `Error` with these words; `set`, `seek`, `loop`, `to` and `stinger` throw at once, the others reject.

`play()` never refuses for the browser's rule on sound. Before sound runs on the page, called outside a click, a key press or a tap's end, it waits for the player's next one, and the console says so once (a warning, not an error): "music2: to start sound at once, call play() from a click, a key press or the end of a quick tap. This one waits for the player's next tap, click or key press: browsers start sound only then."

| When | Words |
|---|---|
| the browser lacks what it needs | "This browser can't play music2 songs: it has no AudioWorklet." (or WebAssembly, or Worker) |
| `set` on a setting | "\`voices\` decides what is built, so changing it needs the song's code, which a web bundle doesn't carry." |
| `set` on an id the song hasn't | "This song has no control tracks/bass.ts#9/@cutoff." |
| `set` with a value that isn't a number | "tracks/bass.ts#3/0 takes a number, not abc." |
| `seek` to no beat | "seek takes a beat: a number, 0 or more, not -1." |
| `loop` with no range | "A loop is { start, end } in beats, 0 or more, with start before end; or null for none." |
| `to` a part the song hasn't | "Name one of the song's parts: explore, fight or boss. It has no part figth." |
| `to` in a song without markers | "Mark the song's parts first: each marker names a part, to the next marker (m2 markers \<song\> add \<name\> \<bar\>, or the app's ruler). This song has none." |
| `stinger` on a track that isn't a stinger track | "Declare drums with stinger("drums", …) in the song's code, so its clips don't also play in the arrangement: a stinger plays a stinger track." |
| `stinger` in a song without one | "Declare a stinger track in the song's code first: stinger("win", fn), whose clips play only as a stinger. This song has none." |
| a call after `close()` | "This song is closed." |
| a stranger's pack, on a page without the two headers | "This song plays @alice/felt-piano, which isn't one of music2's own packs. A page plays other packs' code only when it can stop a sound that takes too long, and for that the page must be cross-origin isolated (served with Cross-Origin-Opener-Policy: same-origin and Cross-Origin-Embedder-Policy: require-corp)." |
| a stranger's sound too slow to get ready, as the song opens | "Spin on Spinner, from @test/spin, took too long to get ready and was stopped, so the song didn't open." |
| a feed message the song refuses | the [feed protocol's words](feed-protocol.md#refusals), as `{ error }` from the relay, thrown by `song.feed` and a feed's calls |
| a feed on a track whose recordings were cut | "Drums play recordings this bundle holds only in part: the notes the song plays. A feed could play others, so it can't open on Drums here. Export with --whole drums to feed it any note." |
| `set` raising a cut sampler's `tune` or `release` | "Piano's release is 1 s in this bundle, and its recordings are cut to fit it: it can go lower, not higher. Export with --whole piano to raise it." |
| `signal` aborted | "Opening the song was stopped." |
| the host sends no CORS headers | "Couldn't fetch m2web.json from example.com: its server doesn't let this page read it (CORS). Add a CORS rule that allows https://mygame.com: on R2, in the bucket's Settings ▸ CORS policy." ([the games guide](games.md#other-sites-cors) has the rule for R2, S3 and a plain server) |
| the host doesn't answer (or the page is cross-origin isolated, which can't tell) | "Couldn't fetch m2web.json from example.com: the server didn't answer, or it doesn't let this page read it (CORS). See which with npx @music2/web check-address https://example.com/songs/starter/ --from https://mygame.com." |
| a redirect | "Couldn't fetch m2web.json from example.com: the server sends it elsewhere (a redirect), and music2 fetches only from the bundle's own address." |
| `integrity` differs | "m2web.json isn't the file this page asked for: its hash differs." |
| a file changed on the host | "assets/kick.wav isn't the file the bundle names: its hash differs. The host changed it, or a copy is half written. Export it again." |

## What it can't do yet

- Change a setting or the song's code: export the song again from the app.
- Play a song with a CLAP plugin ([Export for a web page](songs.md#export-for-a-web-page)), or a stranger's pack on a page without the two headers for shared memory.
- `render()` while the song plays holds the engine, so the sound stops for that long.
- It is tested in Chrome, Firefox and WebKit (Safari's engine). A real iPhone's calls, lock screen and silent switch are checked by hand.
