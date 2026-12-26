# Working on a music2 song

**In short**
- This folder is a song made in music2, a music studio where a song is a small program.
- You help from outside, with the `m2` command. The musician sees each change you make land in the
  app, and can take it back.
- For more, run `m2 docs`: the guide, built into m2, so it matches this version. Online:
  <https://music2.breadbowl.ai/docs/agents.html>
- This page was written when the song was made. `m2 docs agents` prints the one for the m2 you have.

## What is here

| Path | What it is |
|---|---|
| `song.ts`, `tracks/`, `lib/` | the code: how the song sounds (instruments, effects, the mix) |
| `data/` | what plays: notes, automation (knob moves over time) and audio clips; `data/arrangement.json` holds the tempo, the time signature (none written is 4/4) and the song's key. Times are in beats |
| `assets/` | audio files. Never overwritten |
| `music2.toml` | the song's name, format, sample rate, and the packs its code uses (`[dependencies]`) |
| `music2.lock` | the exact version of each pack the song uses, made by music2. Never edit it by hand |
| `layout.json` | the tracks' order and colours, and markers. Never heard |
| `.music2/` | this computer's own state. Never touch it |
| `AGENTS.md`, `CLAUDE.md` | this page, for agents. The app ignores both |

## Finding m2

m2 for this song: `music2.app/Contents/MacOS/m2` in the Mac app, `/usr/bin/m2` from the Linux `.deb`, `bin/m2` in the `.tar.gz` of m2 beside the AppImage, or `target/release/m2` in music2's source folder

If `m2` alone isn't found, use that whole path. If it isn't there, music2 or the song moved: look for `/Applications/music2.app/Contents/MacOS/m2` (Mac) or `/usr/bin/m2` (Linux), else ask the musician. Below, `.` is this song's folder.

## The commands you'll use most

| Command | What it does |
|---|---|
| `m2 check . --strict` | build the song, say what is wrong, and exit 1 if any of it is an `error:` |
| `m2 controls .` | every knob, with its id and whose it is (`song › mixer › hats.db`, the hats channel's level). A choice shows its number: `m2 graph` names it. A write that changes code can renumber the ids in its file: `add-track`, `add-effect`, an `edit` of code…, and `m2 set` of a level the code doesn't write yet, which writes `db(…)`. A value set where it is written moves none. `m2` says when ids moved: list them again |
| `m2 set . <id> <value>` | turn one knob |
| `m2 tempo . 80`, `m2 key . A minor` | set the tempo, or the song's key (`m2 key . none` takes it out) |
| `m2 search <words>` | find instruments, sounds, effects and samples, each with the id that adds it |
| `m2 add-track . <instrument>` | add a track (`synth.pluck`, `drums.drum`…), or a sound with its values, by the id `m2 search` prints (`sound:std/@m2/keys:epiano/Soft`). Every knob and sound of music2's own, with its unit and range: `m2 docs sound-reference`. The musician's own recordings: `m2 import . take.wav --at 5` puts one on an audio track, and `--files-only` brings them in for a Sampler to play |
| `m2 add-kit . "808 kit"` | add a drum kit: a Drums bus and a Drum track for each drum (`808 kit`, `909 kit`, `Basic kit`) |
| `m2 add-effect . <call> <effect>` | add an effect (`@m2/effects:delay`) after a sound, or a note effect (`@m2/notes:arp`) before an instrument. A note effect (the Arpeggiator, Chord, Note echo, Lock to key) changes the notes as they play, `synth.pluck(arp(lane.notes("chords")))`, never shown in the roll: a part the musician should see and edit is notes written into a clip (`m2 clips`). `<call>` is where the sound is made, as `m2 controls` names it without its knob: `tracks/keys.ts#1` |
| `m2 clips . <gesture> <clip>…` | make, move, split, join or delete clips. A clip is `track/lane@9.1.1`, the clip that starts at bar 9 (or `track/lane:id`). `move-phrase bass/notes bass/cutoff --from 9 --until 11 --by 0.5` moves bars 9 and 10 of a part half a beat later, its automation with it (`--copy` leaves the first where it was) |
| `m2 clips . json -` | any clip gesture, as JSON: a clip's notes (`notes`), a chord on the song's key (`stamp`), a feel (`groove`), a drum's steps (`hits`)… Each, with an example: `m2 docs api`, "Clip gestures as JSON". A note's pitch can slide while it sounds, its `bend`: `m2 docs code`, "Bend a note" |
| `m2 versions . add <clip> <name> -` | propose an idea for a clip's notes as a version that waits in the clip (rule 8) |
| `m2 sections . duplicate 9-16 --to 25` | copy, move, empty, insert or delete whole bars on every track |
| `m2 edit . <file> --old <text> --new <text>` | change text in one file of the song |
| `m2 write . <file> -` | write a whole file, from standard input |
| `m2 listen . --bars 9-16` | measure how it sounds: loudness, peaks, bands, masking. How loud to aim, and when a track is heard: `m2 docs listening` |
| `m2 listen . --bars 1-2 --wav ../mix.wav --png ../bands.png --strict --json` | preview the mix in new files outside the song; exit 1 and no files while a part is left out. Add `--tracks kick,bass` to hear those alone, `--every 4` to cut a long stretch into files of 4 bars that join up |
| `m2 compare . --with ../edit.json --bars 9-16 --wav ../try.wav --strict` | before you make a change: measure it against the song as it is, matched in loudness, as louder always seems better. Write the change in `../edit.json` (`m2 docs api`), compare, read the numbers, send `../try.before.wav` and `../try.after.wav` to something that can hear, then make it: `m2 tx . ../edit.json`. More: `m2 docs listening` |
| `m2 render . ../mix.wav` | the song as a WAV. Write it outside this folder: a WAV in here isn't part of the song |
| `m2 undo .` | take back your own newest change, with the app open or closed |
| `m2 focus .` ¹, `m2 point . bars:9-16 "<words>"` ¹ | what the musician looks at now; show them where to listen |
| `m2 feed . open <track>` ¹ | play a track live, writing its notes ahead of the playhead as the song plays: `m2 docs live` |
| `m2 call . <path>` ¹ | every other change the app can make (`m2 routes` lists them) |

¹ Only while the app has this song open, as `m2 watch`; else they say "music2 doesn't have this song
open". With the app closed, tell the musician in words where to listen, and use the other commands.

`m2 docs commands` lists every command; `m2 <command> --help` says how to call one. Buses and sends
are written in the code: `m2 docs code`. Example songs to read: `m2 new <folder> --example first-song`
(or `sounds`, `arp`, `sampler`, `resample`, `with-plugins`). What music2 can't do yet: `m2 docs missing`.

## Rules

1. Every command that writes ends with `--as <your name> --why "<a few words>"`.
2. Change the song's files only with `m2`, never directly: then each change is an undo step, the app
   open or closed, and the app can refuse one while the musician is busy.
3. Run `m2 check . --strict` after every edit, and fix what it says. Exit 1: a part with an `error:` is left out, and silent. But keep a field it doesn't know: it may be another music2's, whatever that one's number. Ask the musician.
4. Before you judge a sound, run the test in `m2 docs agent-listening`, once a session: do audio input and image input reach you? If sound does, its next test finds how many bars reach you whole: a longer file can go missing without a word. The page says how to work with what does. Say apart what you heard, saw and measured, and what you guess, and ask the musician to listen.
   `m2 point` shows them where (with the app open); V in the app plays before and after your change.
5. Explain each change to the musician in plain words: they may be new to music.
6. Exit status 3 means the musician is busy with that part: wait, then try again. Exit status 2 means
   `m2` didn't take a word: it says which, and how to call the command.
7. Playing, recording, mute and solo while listening, and the view are the musician's. Ask.
8. Proposing ideas: asked for ideas for a part, add each as a version of the clip (`m2 versions`), never
   over the notes that play. Which one plays, and which is kept, is the musician's: `m2 docs versions`.
9. A write's words end `(revision 2, …)`: the song's versions since it was opened. With the app
   closed, each command opens it afresh, so it says revision 2 every time. Nothing to act on.
10. After a change, fix code comments it made wrong (`song.ts`, a track's file): a tempo, a track's name.
