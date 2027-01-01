---
name: music2
description: "Make or change music and sound with music2, a music studio where a song is a folder that is a small TypeScript program, worked on from outside with its command line, m2. Use it when asked to make a song or a beat; to write or change a part (chords, a tune, a bass line, drums); to add instruments or effects, balance a mix, measure how loud a song is, or render it to a WAV; when a folder holds a music2 song (a music2.toml file) or the task names m2 or music2; and when asked for music or sound effects for a web page or a web game (Vite, three.js) with @music2/web. It says which page of music2's guide fits the task, how to get m2, the loop (change, m2 check, m2 listen, render) and the rules."
license: MIT OR Apache-2.0
---

# music2

**In short**
- music2 is a music studio where a song is a folder, and the folder is a small TypeScript program:
  code says how it sounds, data files say what plays.
- Work from outside with `m2`, its command line. Ask for a local preview when sound matters.
- Find your task below, and read the one page it names. `m2 docs <page>` prints any page of the
  guide, matched to the `m2` you have.

## Which task is yours?

| You are asked to | Read first |
|---|---|
| help with a song: a part, drums, an effect, the mix | the song's own `AGENTS.md` (every folder with a `music2.toml` has one): the `m2` to use, its commands, its rules |
| make a new song | [Make a song](#make-a-song) below, then the new song's `AGENTS.md` |
| add music or sound effects to a web game | [A web game](#a-web-game) below |
| play a song in a web page that isn't a game | `m2 docs web-page` |
| change music2 itself: fix a bug, add a feature | `AGENTS.md` at the top of [music2's repo](https://github.com/BreadBowlAI/music2-daw), not this skill |

## Get m2

`m2` comes with every download of music2. It works on a song with the app open or closed.

| Where music2 is | Its `m2` |
|---|---|
| the Mac app | `/Applications/music2.app/Contents/MacOS/m2` |
| the Linux `.deb` | `/usr/bin/m2`, so plain `m2` |
| the Linux AppImage | `m2-<version>-linux-x86_64/bin/m2`, unpacked from `m2-<version>-linux-x86_64.tar.gz` of the same release |
| a game with `@music2/web` installed | `npx @music2/web`, typed where this page says `m2`, in the game's folder |

`m2 --version` says which one you have. If music2 isn't installed, ask the musician to install it:
[Install and run music2](https://music2.breadbowl.ai/docs/install.html).

## Make a song

```bash
m2 new ~/Music/music2/rainy-day             # a new song: the starter beat, with its AGENTS.md
cd ~/Music/music2/rainy-day
m2 tempo . 80 --as agent --why "slower and calmer"
```

- `~/Music/music2` is the app's songs folder. The musician opens the song from the app's start
  screen: **Open Project Folder…**.
- The starter is in A minor at 116 BPM, 8 bars, with six tracks: `kick`, `clap`, `hats`, `bass`,
  `chords` (a pad) and `hook` (a plucked tune). Change them, or start with none: `--template empty`.
- Now read the song's own `AGENTS.md`: the commands for tracks, notes, drums, effects and the mix.

## The loop

1. **Change** the song with an `m2` command: `m2 set`, `m2 add-track`, `m2 clips`, `m2 edit`… The
   song's `AGENTS.md` lists the ones you'll use most. Each change is one undo step for the musician.
2. **Check**: `m2 check . --strict` builds the song. Exit status 1: a part with an `error:` is left
   out, and silent. Fix that first. (An older `m2` has no `--strict`: look for `error:` lines.)
3. **Listen** with `m2 listen .` for loudness, peaks, octave bands and masking. Compare the same
   bars as before the change. Say which bars you heard, which you only measured, and which neither.
4. **Render**, when a file is asked for: `m2 render . ../song.wav`, outside the song's folder.

## Hear a short preview

- Start with the bars in question (`m2 focus .` shows the app's selection), in fresh files outside the song:
  `m2 listen . --bars 1-2 --wav ../mix.wav --png ../bands.png --strict --json`. Omit files you won't use.
- Once a session, test if sound or pictures reach you, and how many bars of sound at a time: a longer file
  can go missing without a word. `m2 docs agent-listening` has both tests, and how to work with either or
  neither (an older `m2`'s may not: try 1 bar, then 2, then 4). Give the WAV to your audio input. A path,
  printed bytes or a WAV played on this computer isn't hearing. If your tool exposes `audio(dataUrl)`, pass it,
  inside that tool, `data:audio/wav;base64,` plus the complete encoded file, and don't print it. No sound? Say so.
- The whole mix first, then `--tracks kick,bass`. `--every <your bars>` cuts a long stretch into files that join up.
- Before applying an edit, run `m2 compare . --with ../edit.json --bars 1-2 --wav ../try.wav --strict --json`.
  Read the numbers, hear `../try.before.wav` and `../try.after.wav` (matched in loudness, as louder
  always seems better), then land it: `m2 tx . ../edit.json`. No `compare`? `m2 listen --with`.
- If `m2 listen --help` lacks `--wav`, open an existing WAV or use
  `m2 render . ../short.wav --from-bar 1 --seconds 5` for the saved mix.

For levels, masking and streaming loudness (about −14 LUFS), see `m2 docs listening`.

## The rules that matter most

1. Change a song only with `m2`, never by editing its files yourself. Never touch its `.music2/`
   folder or `music2.lock`.
2. Every command that writes ends with `--as <your name> --why "<a few words>"`, last.
3. Run `m2 check . --strict` after every change, and fix what it says. But keep a field it
   doesn't know, and ask: it may be another music2's, whatever that one's number.
4. Only describe sound you received as audio. Label measurements and ask the musician to listen.
5. Explain each change in plain words: the musician may be new to music.
6. Asked for ideas for a part, add each as a version of its clip (`m2 versions`), never over the
   notes that play.
7. Playing, recording, mute and solo, and what the window shows are the musician's. Ask.
8. Exit status 3: the musician is busy with that part, so wait and try again. Exit status 2: `m2`
   didn't take a word, and says how to call the command.
9. After a change, fix what it made wrong in the song's comments (`song.ts`, a track's file): a
   tempo, a track's name, a part that's gone.
10. Before you look long for something, check it exists: `m2 docs missing` lists what music2 can't
    do yet (there's no acoustic piano, for one).

## A web game

In the game's folder, the one with `package.json`:

```bash
npm install @music2/web
npx @music2/web agents                                   # adds music2's part to the game's AGENTS.md
npx @music2/web new audio/music                          # the music: a short song that plays
npx @music2/web new audio/sounds --template game-sounds  # 12 sound effects, one track each: jump, coin…
```

- Then the game's code: the Vite plugin in `vite.config.ts` (`plugins: [music2()]`, from
  `@music2/web/vite`), each song imported with `?music2`, `gameAudio({ music, sounds })`, `start()`
  on a click, and `audio.play("jump")`.
- Read `node_modules/@music2/web/docs/games.md` (there once it's installed) before you write that
  code. What you know of Howler, Tone.js or three.js audio is wrong here.
- A whole small three.js game to copy from: `node_modules/@music2/web/examples/three-game/`.
- Each song has its own `AGENTS.md`. Change it with `npx @music2/web`, and run
  `npx @music2/web check audio/music --strict` after each change.
- `m2` from npm runs on a Mac with Apple silicon and on Linux on x64 (on Windows, in WSL). The game
  itself plays in every browser.

## Everything else: m2 docs

`m2 docs` lists the guide's pages, and `m2 docs <page>` prints one. Online, each page is Markdown,
listed in [llms.txt](https://music2.breadbowl.ai/llms.txt), and the whole guide is one
file, [llms-full.txt](https://music2.breadbowl.ai/llms-full.txt).

| Page | What it says |
|---|---|
| `m2 docs for-agents` | the start page for agents: each task, and where everything is |
| `m2 docs agents` | a song's `AGENTS.md`: the commands you'll use most, and the rules |
| `m2 docs commands` | every command; `m2 <command> --help` says how to call one |
| `m2 docs api` | the app's API, and clip gestures as JSON: notes, chords, a drum's steps |
| `m2 docs code` | how a song is written: tracks, the mix, buses and sends |
| `m2 docs sounds` | the instruments and effects, and their knobs |
| `m2 docs sound-reference` | every instrument, effect and sound: each knob's unit, default and range |
| `m2 docs sdk-reference` | every function a song's code calls, with its arguments |
| `m2 docs web-reference` | every call of `@music2/web`, with its options, events and errors |
| `m2 docs agent-listening` | what reaches you, how to work on a sound with it, and what to report |
| `m2 docs listening` | what `m2 listen` measures, how loud to aim, when a track is heard |
| `m2 docs changes` | how a change reaches the song, with the app open or closed |
| `m2 docs versions` | ideas for a part, offered as versions |
| `m2 docs games` | music and sound effects for a web game |
| `m2 docs missing` | what music2 can't do yet |

## Install this skill

- `npx skills add BreadBowlAI/music2-daw`, or
- copy the folder `skills/music2/` of [music2's repo](https://github.com/BreadBowlAI/music2-daw)
  into a project's `.claude/skills/` or `.agents/skills/`, or `~/.claude/skills/` for every project.
