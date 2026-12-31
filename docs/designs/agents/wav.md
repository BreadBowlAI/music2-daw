# WAV previews for agents

**In short**

- The agent chooses which bars to hear and when. It asks `m2 listen` for local files, opens
  them with its own tools and can compare a change before writing it.
- music2 stays offline for this work. No model, uploads, MCP server, live audio capture or
  changes to the musician's playback. The musician decides what sounds better.
- Requested by the owner on 2026-12-18, phases 1 through 3. See
  [AGENT-7 and AGENT-46](../../architecture.md#agents).

## 1. Let the agent use its own tools

Start with the bars the musician means. With the song open, `m2 focus .` can tell the agent
where the selection is. Without explicit bars, `listen` uses the loop or the whole song.
Prefer a short range. Listen to the mix first, then use `--tracks` to hear parts alone.

The skill and the instructions for songs and games teach the agent to read the WAV as
audio if its tools can, view the PNG if they can, and use the measurements either way.
A path, a transcript or bytes printed as text do not mean the agent heard the song.
For older installations, check the command's help and use an existing WAV or a short
`m2 render` for the saved mix. Never claim to have heard a file the tools did not deliver.

## 2. Write the bars already measured

```sh
m2 listen . --bars 3-4 --tracks kick,bass --wav ../pair.wav --png ../pair.png --json
```

The WAV holds the mix after the master, including the same solos, listening settings
and game moves as the meters. One stereo file, 24-bit PCM at the song's sample rate.
The JSON adds `wav` with `path`, `rate`, `channels`, `bits` and `frames`. In words,
print the path. Without `--wav` keep today's output. Measuring a file stays read-only.

Use the existing offline copy of the output in the editor's listen loop. Hand only
the samples that count toward the mix meter to the export WAV writer, in blocks.
This keeps the latency correction, drops the warm-up and avoids another render or a
whole song in memory. Silence invalid samples. Keep the meter readings before the
24-bit conversion, including any clipping. Keep the two bars of preroll and say when
tails are approximate. Use `m2 render` for an exact export.

## 3. Compare a proposed edit

```sh
m2 listen . --bars 3-4 --with ../edit.json --wav ../try.wav --json
```

Write `../try.before.wav` and `../try.after.wav` only. Report each under its own
`before.wav` or `after.wav` in JSON and name both in words. Each side measures the
same musical span at its own tempo and meter. Their lengths can differ. As today,
one PNG shows the result after the edit. Check the transaction once on the same
read-only session and leave the song and its undo history alone.

Use fresh WAV paths outside the song, and reserve all outputs before rendering
(section 4). If either side or the picture fails, remove new previews. Wait for the
command to succeed before opening them. The caller owns the files and decides when
to remove them.

## 4. Outputs never touch inputs

A review of the first build found four ways a listen that said it succeeded wrote a
picture over a file it should never touch: through a link or a hard link to `song.ts`,
over the WAV or FLAC it measured, over the Tx it checked, and over the WAV named as
`--wav` in a comparison (which writes only the two suffixed files). A check of the
folder misses links, a comparison of names misses other spellings, and the picture's
writer opened the path a second time, which can open another file. So
([AGENT-47](../../architecture.md#agents)):

- **One check for every output,** a song's listen and a file's alike, before anything
  renders. The inputs are the song's folder, the file measured and the Tx (not stdin).
- **WAVs first,** each made new (`create_new`): an existing file or any link is refused,
  and nothing that was there is touched or removed.
- **Then the picture.** Its folder must be there and outside the song. Its name may not
  be the `--wav` name or either preview's, as the folder's volume compares names (see
  below). If something is at the path, it is looked at itself, a link not followed: a
  link (even to nowhere), a folder, a file with other names (a hard link), a file with
  the same id as an input or a preview, or a file that doesn't start with PNG's signature
  is refused. Only an ordinary PNG with one name may be drawn again.
- **Drawn beside, then put in place.** A hidden file is made new beside the picture when
  outputs are reserved, which proves the folder can be written. The picture is drawn into
  that file, written to disk, and put at the path only if what is there is still what was
  checked: nothing, or the same PNG with the same bytes (below). The path is never opened
  to write, and a rename replaces a link itself, never what it points at. A failure
  leaves the old picture as it was and removes the hidden file.
- **Words:** each refusal names the flag, the path, why, and that nothing was rendered.

The identity of what is at a path (its volume and index, whether it is a link, its
number of names) is the OS's, so it is read in `core/os` (`m2_os::fs::entry`, PLAT-2).

### What a second review found

A second review, on a Mac, found two more ways to lose a file. Both were reproduced twice.

**A picture edited in place.** A program rewrote the old PNG while the listen rendered:
the same file, new bytes. Its id didn't change, so the last check passed, and the
rename threw its bytes away. So the PNG checked is known by its id **and** a SHA-256 of
its bytes, read through one open. Its size or time isn't enough: a rewrite of the same
length keeps the size, and a volume's clock (1 or 2 seconds on HFS+ and FAT) can keep
the time.

- **Just before:** the path must still hold that file, with one name and the same bytes.
- **Then a swap,** where the volume can swap two names in one step (`Rename::Swap`: APFS,
  HFS+, ext4, btrfs, xfs, tmpfs). The PNG it replaced is then at the hidden name. It is
  read again. If it isn't what was checked, the two are swapped back, and the listen
  fails, saying so. If it is, it is removed. So a file put at the path in between, or an
  edit made before that second read, is never lost.
- **What is left.** A program that holds the old PNG open and writes to it after that
  second read, in the instant before it is removed, loses that write. It would lose it to
  any program that replaces a file. Only a lock both programs take could stop it, and an
  image viewer takes none. So the contract states it as the guarantee's limit.
- **Where a volume can't swap** (some network volumes), the check just before a plain
  rename is the last one. A write in that instant is lost.
- **Where nothing was:** the picture goes only where nothing is still (`Rename::Excl`).
  Where the volume can't do that, it is copied into a file made new at the path
  (`create_new`). That never replaces a file that came in the meantime, but a reader can
  see it half written until the copy ends. The first build fell back to a plain rename,
  which replaced such a file.

**Names a volume treats as one.** A Mac's usual volume ignores capitals. Beside a
comparison's `--wav mix.wav`, `--png MIX.wav` passed the comparison of spellings and
drew at the name kept for the WAV. Only the two suffixed WAVs exist, so ids miss it too.
Making every name lowercase would refuse different names on a volume that tells
capitals apart. APFS also treats the two Unicode spellings of a name as one (é as one
character, or as e and an accent). So the volume answers, never a guess from the OS:

- The picture's hidden file, made new in its folder anyway, is a probe. For each name
  kept for a WAV in the same folder, m2 looks up that name's hidden twin
  (`.<name>.<pid>.listen.part`). If the lookup finds the picture's hidden file, the two
  names are one there, and the picture is refused before anything renders.
- Folders are compared by id, so two spellings of one folder are one. The song is found
  among the output folder's parents by id too.
- Limits: a name so long that its twin can't exist is compared by spelling. Windows'
  trailing dots and short (8.3) names aren't handled; Windows isn't a platform yet.

The tests ask the volume they run on how it compares names, and expect a refusal or a
picture to match. On a volume that tells capitals apart (Linux's usual ones), a hard link
stands in for one that doesn't: it makes the two hidden names one file, as such a volume
would. Only a run on a case-insensitive Mac volume shows the real thing.

## 5. A long stretch, in short files

```sh
m2 listen . --bars 1-32 --wav ../mix.wav --every 4 --json
```

Some agents can take only a few seconds of sound at a time
([#280](https://github.com/BreadBowlAI/music2-daw/issues/280)). Asking for bars 1-4, then
5-8, gives files that don't join up: each is a render of its own that starts 2 bars early
with nothing playing, so notes held from before then and long tails are missing at each
start. `--every 4` ([AGENT-54](../../architecture.md#agents)) renders once and cuts that
render at bar lines, so the files joined together are the one file `--wav` writes.

- **Names.** `../mix.01-04.wav`, `../mix.05-08.wav`, …, `../mix.29-32.wav`: the bars, padded
  so the names sort. One bar alone is `../mix.33.wav`. In a comparison
  `../mix.before.01-04.wav` and `../mix.after.01-04.wav`: the same bars of both sides, each
  at its own tempo. `../mix.wav` itself isn't written.
- **What each holds.** The JSON's `parts.files` gives each file's `path`, `bars`, `start`,
  `end` and `frames`. `start` and `end` count frames from the song's first. `end` isn't in the
  file: it is the next one's `start`. Beside them: `every`, `rate`, `channels`, `bits`,
  `music2` (the version that rendered) and `song`, a hash of the song rendered. The same
  `song` and the same `music2` from two listens mean both heard the same song. (A pack tried
  from a folder isn't locked, so a change to its code alone doesn't show.)
- **When the files are made.** Their names need the song's bars, so they are made after the
  song is read and any change is checked, still before anything renders. The picture is
  checked first, as before, and then no part may take its name. The files are opened one at a
  time while rendering, each only if it is still the file made: a long song can have more
  parts than a program may hold open (256 on a Mac).
- **Where it ends.** As `--wav` does: at the end of the range, or of the song's last clip. What
  still rings after the last clip is in `m2 render`'s file.
- **Refused:** `--every` without `--wav`, and with `--to`, which jumps to another part of the
  song, so a file wouldn't hold the bars it is named by.

Considered and not taken: a longer preroll for each short listen (exact only from the song's
start, so each would render the song again); a flag on `m2 render` (it has no `--with`,
`--tracks` or `--as-heard`); a smaller format (not what the song sounds like).

## Checks

Compare a preview with an exact export sample for sample, including a range after
bar one. Check a solo against listening settings and both sides against independent
renders. Cover a tempo change, a stale edit, unsafe paths, cleanup and file inputs.
For section 4: links, links to nowhere, hard links and `..` spellings into the song; a
file listen's own WAV or FLAC by every name; the Tx, the `--wav` name and each preview's
name as the picture; a failure after the reservations, a file that isn't a PNG and a
folder that can't be written; and the redraw of an ordinary PNG. From the second review:
a PNG rewritten in place while the listen runs (other bytes, and another PNG of the same
length), in a song's listen, a comparison and a file's listen, and after the swap; a new
picture copied where a file came meanwhile; and the `--wav` names spelled in other
capitals or another Unicode form, as the volume under the test compares them.

What a listener can tell from the previews is measured apart, by hand, in a blind pilot,
listen-bench, and then against music2's readings and both together, listen-bench-2. Both stay on
the branch `codex/listen-wav` until someone has listened: they are tools to judge the previews, no
part of music2.
Check the generated guide, the agent instructions and the old measurement-only calls.
For section 5: the files joined against `--wav`'s one file and against an export, over a long
reverb, a tempo change and a last file that is shorter; a range that starts late; both sides
of a comparison; more files than a program may hold open; a name already taken, the picture's
name, a failure after the files are made, and words it can't take.
