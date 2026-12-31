# What changed in @music2/web

**In short**
- What changed for a game in each version of `@music2/web`, newest first. Each change that needs your game's code to change says what to write instead.
- `npx @music2/web agents` updates music2's block in your `AGENTS.md` to the version you installed; then read the part of this file for that version.
- The whole guide for this version is in `docs/` beside this file: `docs/games.md` first.

## 0.7.0

Nothing in your game's code needs to change. What is new comes with the `m2` and the engine it brings:

- **Notes can bend.** A note's `bend` slides its pitch while it sounds, and a page plays it (`docs/code.md`, "Bend a note").
- **`npx @music2/web compare <song> --with edit.json --wav try.wav`** writes the song before and after a change, at the same loudness, so louder isn't taken for better.
- **`--strict`** on `check`, `listen`, `render` and `compare`: exit 1 when a part of the song can't be read. Without it that part is silent.
- **`npx @music2/web listen <song> --every 4 --wav out.wav`** cuts a preview into files of 4 bars, for an agent that can take only short files.
- **`npx @music2/web pack get`** takes eight files at once, and asks again for one that broke off.
- **`@m2/drums` is 2.3.0.** A song that names 2.2.0 plays as it is on a computer that has it. On another, CI's too, run `npx @music2/web pack lock <song>` once and commit `music2.lock`.
- Run `npx @music2/web agents` to update music2's block in your `AGENTS.md`: it tells agents about `--strict`, `compare` and how to listen.

## 0.6.2

Nothing in your game's code needs to change, and the package's code didn't change. **Update anyway:** the `m2` it brings has a security fix. It runs each song's code in QuickJS, a small JavaScript engine, and the old one had memory bugs (RUSTSEC-2026-0709). They matter most if you build or check songs other people made. A game that already plays doesn't carry QuickJS: no player of your game needs anything.

## 0.6.1

Nothing in your game's code needs to change. The `m2` it brings is new:
- `npx @music2/web listen <song> --wav out.wav` saves a WAV of the bars it measures, and with `--with` the song before and after a change, so an agent can hear it. It never writes over the song or a file it reads.
- `npx @music2/web check` warns (`control.out-of-range`) about a plain number far outside its knob's range, such as `brightness: 0.45` on a pluck: most likely the wrong unit. Write the unit, `hz(4500)`.
- Run `npx @music2/web agents` to update music2's block in your `AGENTS.md`: it now tells agents about the WAV previews.

## 0.6.0

Nothing in your game's code needs to change, and the package's code didn't change: music2's website has its own address, [music2.breadbowl.ai](https://music2.breadbowl.ai/), and the docs in this package link there. Old links forward to it.

## 0.5.5

Nothing in your game's code needs to change, and the package's code didn't change: this release gives music2's website a light/dark button.

## 0.5.4

Nothing in your game's code needs to change. Songs with recorded instruments now play in a page.

- **Songs with recorded instruments play in a page.** A pack's recordings (a piano, a drum kit) are read from the bundle.
- **Smaller bundles.** `m2 export --web` keeps only the part of each recording the song's notes reach. A kit groove goes from 51.6 MB to 14.7 MB. Use `--whole <track>` to keep a track whole, for example one a feed plays.
- **A cut bundle refuses what it can't play, in words.** It won't open a feed on a cut track, or take a `set` that raises a cut Sampler's `tune` or `release`.
- **Less memory.** A page holds each recording once, and a 16-bit recording as 16-bit numbers. `render()` decodes nothing again. The groove's page uses 277 MB instead of 790 MB.
- **`open(url, { maxMemory })`** refuses a song too big to hold before it fetches anything. The default is 256 MB.
- **`song.credits`**: a line per pack your page gives out, with its authors and licence, and whether the licence asks you to credit it (CC BY). `m2 export --web` names those packs.
- **Big bundles open.** A bundle may have up to 8 MB of manifest, and its files load 32 at a time, so a song on recorded packs with thousands of files opens.
- **Bundle format 2.** A bundle that holds a cut recording is format 2. This version reads both formats; 0.5.3 refuses format 2 in words.

## 0.5.3

Nothing in your game's code needs to change, and the package's code didn't change: this release puts music2's website live.

- **The guide's address is now under `/docs/`**: [music2.breadbowl.ai/docs/](https://music2.breadbowl.ai/docs/). An old address takes you to the same page there. The front page, [music2.breadbowl.ai](https://music2.breadbowl.ai/), plays the example game's music live through this package, with no build tool.

## 0.5.2

Nothing in your game's code needs to change.

- **Any build tool, or none.** Vite, Next.js, webpack and Parcel carry the engine by themselves (Parcel now finds the package by its `main`). For esbuild, Rollup or a CDN, copy the engine with `npx @music2/web copy-engine <folder>` and say where it is with `engineFiles("<its address>")`, before `open()` or `gameAudio()`. `docs/web-page.md` has a table of each tool.
- **`m2 export --watch`** makes a song's bundle again after each change to the song: for a page whose build tool has no music2 plugin.
- **A Worker that doesn't start says why**, and how to fix it, where it said `[object Event]`.

## 0.5.1

Nothing in your game's code needs to change.

- **A burst of one sound in one frame is heard as one copy.** `audio.play("hit", { max: 1 })` called many times in one frame (ten enemies hit by one explosion) summed every copy for 5 ms before the older ones faded: up to 10 times as loud, a click. Now a copy that `max` stops before any of it is heard plays nothing. A copy already heard still fades out over 5 ms, as before. `Played.stop()` and `level.free()` stop a copy that hasn't been heard yet at once too.
- **References made from the code:** `docs/web-reference.md` lists every export of `@music2/web`, each with its type and its words. The whole guide for this version is one file too: `docs/llms-full.txt`.

## 0.5.0

The first version on npm: `npm install @music2/web`. Before it, `@music2/web` came only as files copied from music2's code (music2 0.4.0); what follows changed since then.

### Starting sound

- **`audio.start()` and `song.play()` no longer throw outside a click.** Called anywhere else (at load, from `touchstart`), each waits for the player's next tap, click or key press, and says so once in the console. A `try` around `start()` for that is no longer needed: call `start()` from your Start button's click.
- **Once sound runs on the page, everything plays from any event.** After `start()` has run (the context runs), `audio.play()`, `audio.music.play()` and a level's `music.play()` sound at once, from a timer, a `ready()`, or a `touchstart`. Only before then does a call wait for a gesture.

### Loading from anywhere

- **`audio.load({ music, sounds, files })` loads a level** in the background: a song, a sound bank and plain audio files, from the game's own site or any other whose server allows CORS. It returns at once; `await level.ready()` waits for it, and `level.free()` lets it go. See `docs/games.md`, "Loading from anywhere".
- **Plain files** (MP3, M4A, WAV) play as sound effects, with every `play()` option: `files: { roar: "https://…/roar.mp3" }`.
- **A loading bar:** `progress(p)` tells `p.fraction` by bytes, and each item's state.
- **`npx @music2/web check-address <url> --from <your game's address>`** asks a server what a page would get: whether the page may read it (CORS), the rule to add when not, what the file is and how big.

### What the fourth test of the docs asked for

- **`gameAudio()` with nothing loads nothing.** A game whose first level is all its audio starts with `const audio = await gameAudio()` and loads every level, the first too, with `audio.load()`, so it can free each. Before, `gameAudio({})` threw. What you give `gameAudio` itself is for what every level uses (the menu's clicks), and lives until `audio.close()`.
- **`level.ready("music")`** waits for the level's music alone, so it can take over before the sounds arrive. In a level with music, no sound may be named `music`: such a file is refused before anything downloads.
- **`load()` needs no click.** Call it at the page's load, while the Start button waits; `start()` still goes in the button's click.
- **A sound bank that failed to load:** `play()` of any name the game doesn't know plays nothing while that bank's level holds it, and the console names the bank and why, once for each name. Before, a name of that bank threw. Once every bank has opened (or its level is freed), an unknown name throws, as a typo.
- **`level.retry()`, then a new `level.ready()`**, waits for what loads again. The guide's level example shows the whole of it: the bar, "ready", the words naming what failed, and a Try again button.
- **A song's or a bank's bundle without CORS** now fails in the same words as a plain file: "its server doesn't let this page read it (CORS). Add a CORS rule that allows …" when the server answered, or the words naming `check-address` when it didn't.
- **`check-address` says more:** a bundle's parts, stinger tracks, tracks (a sound bank's sounds) and game values; a file's length, and a WAV's or FLAC's loudness; and when no player could load the address at all: one on your computer or your network (`127.0.0.1`, `192.168.…`) for a game that isn't, or `http://` for a game on `https://`.
- **`npx @music2/web listen roar.wav`** measures a WAV or FLAC file as a song's mix is measured (loudness, true peak, bands), to balance a sound that came as a file. An MP3 isn't measured: music2 has no MP3 decoder.
- **`npx @music2/web agents`** says where this file is when it updates the block.
