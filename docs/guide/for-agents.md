# music2 for agents

**In short**
- music2 is a music studio where a song is a folder, and the folder is a small TypeScript program.
  It comes two ways: the **app**, a DAW (a music studio app) for the Mac and Linux, and
  **`@music2/web`**, an npm package that plays music2 songs in a web page or a web game.
- There's no AI inside music2. You work from outside: on the song's files, with `m2` (its command
  line). While the app has the song open, the musician sees each change you make land, and can take
  it back.
- Find your task in the first table, and read the one page it names.
- `m2 docs <page>` prints any page of this guide, matched to the `m2` you have. Online, each page is
  also Markdown, listed in `https://music2.breadbowl.ai/llms.txt`, and the whole guide
  is one file, `https://music2.breadbowl.ai/llms-full.txt`.
- music2's Agent Skill sends an agent here whenever it is asked for music: [install it](#install-the-skill).

## Which task is yours?

| You are asked to | You have | Start with |
|---|---|---|
| help with a song: write a part, add drums, fix the mix | a song folder, with an `AGENTS.md` | that `AGENTS.md`. It names the `m2` to use, the commands you'll use most, and the rules |
| make a new song | music2 installed | [Make a song](#make-a-song) below |
| add music or sound effects to a web game | the game's folder (Vite, three.js…) | [Add sound to a web game](#add-sound-to-a-web-game) below |
| play a song in a web page that isn't a game | a song, and a page | [A song in your web page](web-page.md) |
| change music2 itself: fix a bug, add a feature | music2's source | `AGENTS.md` at the top of [its repo](https://github.com/BreadBowlAI/music2-daw) |

## Get m2

`m2` comes with every download of music2. It works on a song with the app open or closed.

| Where music2 is | Its `m2` |
|---|---|
| the Mac app | `/Applications/music2.app/Contents/MacOS/m2` |
| the Linux `.deb` | `/usr/bin/m2`, so plain `m2` |
| the Linux AppImage | `m2-<version>-linux-x86_64/bin/m2`, unpacked from `m2-<version>-linux-x86_64.tar.gz` on the same Releases page |
| a game with `@music2/web` installed | `npx @music2/web`, typed where this guide says `m2`, in the game's folder |
| music2's source, built | `target/release/m2` |

`m2 --version` says which one you have. If music2 isn't installed, ask the musician to install it:
[Install and run music2](install.md).

## Make a song

Every line below was run with the `m2` this page came with. `m2` here is the one from the table above.

```bash
m2 new ~/Music/music2/rainy-day             # a new song: the starter beat, with its AGENTS.md
cd ~/Music/music2/rainy-day
m2 tempo . 80 --as agent --why "slower and calmer"
m2 check . --strict                         # builds the song, says what's wrong, exits 1 on an error
m2 listen . --strict                        # measure loudness, peaks and bands; stops if a part is left out
m2 render . ../rainy-day.wav --strict       # the whole song as a WAV, outside its folder
```

- `~/Music/music2` is the app's songs folder. The musician opens the song from the app's start
  screen: **Open Project Folder…**.
- The starter is in A minor at 116 BPM, 8 bars, with six tracks: `kick`, `clap`, `hats`, `bass`,
  `chords` (a pad) and `hook` (a plucked tune). Change what's there, or start empty.
- `--template empty` starts with no tracks. `--example first-song` copies an example to read.
- Now read the song's own `AGENTS.md`: the commands for tracks, notes, drums, effects and the mix,
  and the rules. Each change you make with `m2` is one undo step for the musician.

## Add sound to a web game

In the game's folder:

```bash
npm install @music2/web
npx @music2/web agents                                   # adds music2's part to the game's AGENTS.md
npx @music2/web new audio/music                          # the music: a short song that plays
npx @music2/web new audio/sounds --template game-sounds  # 12 sound effects, one track each: jump, coin…
```

- Then the game's code: the Vite plugin in `vite.config.ts` (`plugins: [music2()]`, from
  `@music2/web/vite`), each song imported with `?music2`, `gameAudio({ music, sounds })`, `start()`
  on a click, and `audio.play("jump")`.

- Read `node_modules/@music2/web/docs/games.md` (there once it's installed) before you write that code. What you know
  of Howler, Tone.js or three.js audio is wrong here.
- A whole small three.js game to copy from: `node_modules/@music2/web/examples/three-game/`.
- `m2` from npm runs on a Mac with Apple silicon and on Linux on x64 (on Windows, in WSL). The game
  itself plays in every browser.
- The same, online: [Sound and music for a web game](games.md).

## What you can do, and what's the musician's

| You can | With |
|---|---|
| make any change the app can make | `m2` commands; `m2 call` for the rest (`m2 routes` lists them) |
| find out if you hear, see or only measure, and work on the sound with that | the test and the loop in [How an agent listens](agent-listening.md) |
| preview and measure the mix | `m2 listen` with `--wav` for audio (`--every` for [files short enough to reach you](agent-listening.md#how-long-a-file-reaches-you-whole) that [join up](listening.md#a-long-stretch-in-short-files)), `--png` for a picture and `--json` for measurements ([Listening](listening.md)) |
| compare a change with the song before you make it, and hand both to something that can hear | `m2 compare` ([below](#compare-before-you-change)) |
| slide a note's pitch: a fall, a slide into it, a quarter tone | the note's `bend`, `[[0.76, 0], [1, -0.7]]`, as `[beat, semitones]` points, in `m2 clips . json -`. Organs, drums, plugins and note effects can't play one, and `m2 check` says so ([Bend a note](code.md#bend-a-note)) |
| move a phrase with its automation, or copy it, as one undo step | `m2 clips <song> move-phrase` ([Clips](commands.md#m2-clips)) |
| offer ideas for a part, without replacing it | `m2 versions` ([Versions](versions.md)) |
| see what the musician selected, and show them where to listen | `m2 focus`, `m2 point` (while the app has the song open) |
| play a track live, a few bars ahead of the playhead | `m2 feed` ([Playing live](live.md)) |

- Playing, recording, mute and solo, and what the window shows are the musician's. Ask them.
- Before you judge a sound, find out what reaches you, once a session: [the test](agent-listening.md#find-out-what-reaches-you)
  takes a minute. If you hear, find [how long a file reaches you whole](agent-listening.md#how-long-a-file-reaches-you-whole)
  too: a longer one can go missing without a word. Finding, reading or playing a WAV isn't hearing it.
  Say apart what you heard, saw, measured and guess, and ask the musician to listen. No number is a
  pitch: `m2 listen` can't say if a bend is in tune.
- Change a song only with `m2`, never by editing its files yourself, and never touch its `.music2/`
  folder or `music2.lock`.

## Compare before you change

The louder of two sounds seems better, whatever changed. `m2 compare` measures the song as it is and
with your change, and turns the louder one down to the other. The app needn't be open, and the song
stays as it was.

1. **Change**: write it as a Tx (one edit, as JSON: [how](api.md#edits)) in `../edit.json`, outside the song.
2. **Compare**: `m2 compare . --with ../edit.json --bars 9-16 --wav ../try.wav --strict --json`.
   Exit 1 with `"ok": false`: a part is left out, so your change may not be heard at all. Fix it first.
3. **Read the numbers**: each side's loudness and true peak, each file's gain, and `says`: is it only louder?
4. **Send the two files**, `../try.before.wav` and `../try.after.wav`, to something that can hear: your
   own audio input, another agent, or the musician. Say they are matched, and each one's gain.
5. **Land it**, if it's better: `m2 tx . ../edit.json --as <your name> --why "<a few words>"`.

- `--levels raw` writes both as loud as they come out; `--levels both` writes the two kinds.
- `--wav ../blind/pair.wav --blind --key ../key.json` names the files 1 and 2, at random, so whoever
  listens doesn't know which one is the change. The key says, and has to be in another folder than
  the files. [All of it](listening.md#compare-a-change).

## Where everything is

| Where | What |
|---|---|
| `m2 docs`, `m2 docs <page>` | this guide, built into `m2`, so it matches your version |
| `https://music2.breadbowl.ai/llms.txt` | the guide online: each page's Markdown, listed for agents |
| `https://music2.breadbowl.ai/llms-full.txt` | the whole guide in one file, to read or search at once |
| `node_modules/@music2/web/docs/` | a game's docs, matched to the package it installed, with their own `llms.txt` and `llms-full.txt` |
| `m2 <command> --help`, [m2 commands](commands.md) | every command |
| [The local API](api.md), [API routes](routes.md) | the app's API, and every route |
| `m2 docs sound-reference`, [Sound reference](sound-reference.md) | every instrument, effect and sound of music2's own: each knob's unit, default and range, and each sound's values |
| [Song code reference](sdk-reference.md) | every function a song's code calls, `@m2/core`'s and std's, with its arguments |
| [@music2/web reference](web-reference.md) | every call of `@music2/web`, with its options, events and errors |
| `m2 docs missing`, [What music2 can't do yet](missing.md) | what's missing, so you don't look for it. Every gap, in detail: [the full list](https://github.com/BreadBowlAI/music2-daw/blob/main/docs/gaps.md) |
| `skills/music2/` in [music2's repo](https://github.com/BreadBowlAI/music2-daw/tree/main/skills/music2) | music2's Agent Skill: [Install the skill](#install-the-skill) |

## Install the skill

An Agent Skill is a folder an agent reads when a task fits it: Claude Code, Codex, Cursor and Gemini
CLI load one by its description. music2's, `skills/music2/`, tells an agent asked for music or sound
which page to read, how to get `m2`, the loop (change, `m2 check`, `m2 listen`, render) and the rules.

| To install it | Do |
|---|---|
| with the `skills` tool | `npx skills add BreadBowlAI/music2-daw`, in the project's folder |
| by hand, for one project | copy `skills/music2/` from music2's repo into the project's `.claude/skills/` (Claude Code) or `.agents/skills/` |
| by hand, for every project | copy it into `~/.claude/skills/` |
