# Working on a game's music2 song

**In short**
- This folder is a song made with music2, where a song is a small program. It belongs to a web game,
  which plays it in the browser with `@music2/web`: the game's music, or its sound effects (a sound
  bank: one track per sound effect).
- No one opens it in the music2 app here. You change it with `m2`, run as `npx @music2/web`, and the
  game plays what you write.
- Read the games guide first: `node_modules/@music2/web/docs/games.md`, or
  `npx @music2/web docs games`. It says what the game's code calls and how each part of a song is made.
- This page was written when the song was made. `npx @music2/web docs agents` prints the one for the
  m2 you have.

## What is here

| Path | What it is |
|---|---|
| `song.ts`, `tracks/`, `lib/` | the code: how the song sounds (instruments, effects, the mix, game values) |
| `data/` | what plays: notes, automation (knob moves over time) and audio clips; `data/arrangement.json` holds the tempo, the time signature (none written is 4/4) and the song's key. Times are in beats |
| `assets/` | audio files (samples). Never overwritten |
| `music2.toml` | the song's name, format, sample rate, and the packs its code uses (`[dependencies]`) |
| `music2.lock` | the exact version of each pack the song uses, made by music2. Never edit it by hand |
| `layout.json` | the markers, which name the music's parts, and the tracks' order and colours. Never heard |
| `.music2/` | this computer's own state. Never touch it |
| `AGENTS.md`, `CLAUDE.md` | this page, for agents. The game and music2 ignore both |

## Finding m2

m2 for this song: `npx @music2/web`, the m2 that @music2/web installed: type `npx @music2/web` where this page says `m2`, in the game's folder or a folder inside it

Never type `npx m2`: npm's `m2` is an unrelated package. Below, `.` is this song's folder.

## The commands you'll use most

| Command | What it does |
|---|---|
| `npx @music2/web check . --strict` | build the song, say what is wrong, and exit 1 if any of it is an `error:` |
| `npx @music2/web controls .` | every knob and game value, with its id. A write that changes code can renumber the ids in its file (`add-track`, an `edit` of code, a level the code doesn't write yet); a value set where it is written moves none. `npx @music2/web` says when ids moved: list them again |
| `npx @music2/web set . <id> <value>` | turn one knob, or set a game value's default: what the music starts with |
| `npx @music2/web search <words>` | find instruments, sounds, effects and samples, each with the id that adds it |
| `npx @music2/web add-track . <instrument>` | add a track (`synth.pluck`, `drums.drum`…); `--stinger` makes it a stinger track |
| `npx @music2/web delete-track . <track>…` | take a track out, or several; it names the samples nothing reads then |
| `npx @music2/web delete-data . assets/<file>` | delete a sample nothing reads, with its note |
| `npx @music2/web clips . json -` | any clip gesture, as JSON: a clip's notes (`notes`), a chord on the song's key (`stamp`)… Each, with an example: `npx @music2/web docs api`, "Clip gestures as JSON" |
| `npx @music2/web sections . duplicate 1-8 --to 9` | copy, move, empty, insert or delete whole bars on every track: a new part made from an old one |
| `npx @music2/web markers .` | the markers, which name the parts; `add <name> <bar>` puts one on a bar line, `remove <name>` takes one away |
| `npx @music2/web edit . <file> --old <text> --new <text>` | change text in one file of the song |
| `npx @music2/web write . <file> -` | write a whole file, from standard input |
| `npx @music2/web listen . --bars 9-16` | measure how it sounds: loudness, peaks, bands, masking. When a track is heard in the mix: `node_modules/@music2/web/docs/listening.md` |
| `npx @music2/web listen . --bars 1-2 --wav ../mix.wav --png ../bands.png --strict --json` | preview the mix in new files outside the song; exit 1 and no files while a part is left out |
| `npx @music2/web compare . --with ../edit.json --bars 1-2 --wav ../try.wav --strict` | before you make a change (a Tx: `npx @music2/web docs api`): measure it against the song as it is, matched in loudness, and write `../try.before.wav` and `../try.after.wav` for something that can hear |
| `npx @music2/web listen . --bars 1-8 --value danger=1` | measure it with a game value set as the game sets it; nothing is written |
| `npx @music2/web listen . --bars 3-4 --stinger win` | measure a stinger's take played over those bars, as the game plays it |
| `npx @music2/web listen . --bars 3-10 --to boss@bar` | measure a move to a part, as the game's `to()` makes it, asked just after bar 3 starts |
| `npx @music2/web render . ../mix.wav` | the song as a WAV. Write it outside this folder: a WAV in here isn't part of the song |
| `npx @music2/web undo .` | take back your newest change |

`npx @music2/web docs commands` lists every command; `npx @music2/web <command> --help` says how to
call one. Buses and sends are written in the code: `npx @music2/web docs code`. What music2 can't do
yet: `npx @music2/web docs missing`.

`m2 point`, `m2 focus`, `m2 watch`, `m2 feed` and `m2 call` work only while the music2 app has the song
open: here they say "music2 doesn't have this song open". You don't need them.

## Rules

1. Change the song's files only with `npx @music2/web`, never directly: each change is checked, and
   is one step `npx @music2/web undo .` takes back.
2. Run `npx @music2/web check . --strict` after every edit, and fix what it says. Exit status 1 means
   the song isn't whole: a part with an `error:` is left out of what plays. But keep a field it doesn't know: it may be another music2's, whatever that one's number. Ask first.
3. `--as` and `--why` aren't needed: with no app open, each change goes into the song's own history as
   `agent`'s. Give `--as <your name>` to name yours; `undo` then takes back only steps by that name.
4. Before you judge a sound, run the test in `npx @music2/web docs agent-listening`, once a session: do
   audio input and image input reach you? If sound does, its next test finds how many bars reach you
   whole: a longer file can go missing without a word. The page says how to work with what does. Say apart
   what you heard, saw and measured, and what you guess. Ask the person to listen in the game. Measure a game value with `--value`, a stinger with
   `--stinger`, a move with `--to`. None writes anything into the song. Compare a track's "as heard"
   with the line "before the master", not with the mix: the master comes after both.
5. The game decides when things play, in its own code (`start()`, `play()`, `to()`, `set()`,
   `stinger()`: the games guide). The song decides how they sound.
6. Explain each change in plain words: the person may be new to music.
7. Exit status 2 means `m2` didn't take a word: it says which, and how to call the command.
8. A change's words end `(revision 2, …)`: the song's versions since it was opened. Each command
   opens the song afresh, so it says revision 2 every time. Nothing to act on.
9. After a change, fix code comments it made wrong (`song.ts`, a track's file): a tempo, a sound's
   name.
