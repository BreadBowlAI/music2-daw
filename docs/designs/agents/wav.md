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
  be the `--wav` name or either preview's, compared by real folder and file name. If
  something is at the path, it is looked at itself, a link not followed: a link (even
  to nowhere), a folder, a file with other names (a hard link), a file with the same id
  as an input or a preview, or a file that doesn't start with PNG's signature is refused.
  Only an ordinary PNG with one name may be drawn again.
- **Drawn beside, then renamed.** A hidden file is made new beside the picture when
  outputs are reserved, which proves the folder can be written. The picture is drawn into
  that file, written to disk, and renamed over the path only if what is there is still
  what was checked (nothing, or the same PNG). The path is never opened to write, and a
  rename replaces a link itself, never what it points at. A failure leaves the old
  picture as it was and removes the hidden file.
- **Words:** each refusal names the flag, the path, why, and that nothing was rendered.

The identity of what is at a path (its volume and index, whether it is a link, its
number of names) is the OS's, so it is read in `core/os` (`m2_os::fs::entry`, PLAT-2).

## Checks

Compare a preview with an exact export sample for sample, including a range after
bar one. Check a solo against listening settings and both sides against independent
renders. Cover a tempo change, a stale edit, unsafe paths, cleanup and file inputs.
For section 4: links, links to nowhere, hard links and `..` spellings into the song; a
file listen's own WAV or FLAC by every name; the Tx, the `--wav` name and each preview's
name as the picture; a failure after the reservations, a file that isn't a PNG and a
folder that can't be written; and the redraw of an ordinary PNG.

What a listener can tell from the previews is measured apart, by hand, in a blind pilot:
[listen-bench](listen-bench/README.md).
Check the generated guide, the agent instructions and the old measurement-only calls.
