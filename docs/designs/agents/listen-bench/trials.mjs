// The fixtures of listen-bench-1 (README.md): four short passages from music2's own songs, and
// one controlled change for each trial, written as the files it changes. Every choice is here, as
// data, so a build is the same anywhere; which trial is which, and in which order A and B come, is
// the builder's secret seed.

/** The passages: a song in this checkout, copied, and the bars heard. Each is 2 bars, 3.9 to 4.2 s. */
export const PASSAGES = {
  "starter-3-4": { from: "templates/starter", bars: "3-4" },
  "starter-5-6": { from: "templates/starter", bars: "5-6" },
  "starter-7-8": { from: "templates/starter", bars: "7-8" },
  "first-song-1-2": { from: "examples/first-song", bars: "1-2" },
};

/** The classes a listener chooses from, in the question's order. */
export const CLASSES = ["timing", "distortion", "masking", "pitch", "balance", "arrangement", "no change", "unsure"];

/** The words that name each part, for scoring the "sound affected" answer. */
export const PART_WORDS = {
  clap: ["clap", "snare"],
  kick: ["kick", "bass drum"],
  hats: ["hat", "hihat", "cymbal"],
  bass: ["bass"],
  chords: ["chord", "pad"],
  keys: ["key", "chord", "pluck", "piano", "stab"],
  hook: ["hook", "melody", "lead", "pluck", "tune", "topline"],
};

/** Each direction's words and its opposite: the change from the original to the edit, and back. */
export const DIRECTIONS = {
  later: { opposite: "earlier", words: ["later", "late", "behind", "delayed", "dragg"] },
  earlier: { opposite: "later", words: ["earlier", "early", "ahead", "sooner", "rush"] },
  up: { opposite: "down", words: ["up", "higher", "raised", "sharp"] },
  down: { opposite: "up", words: ["down", "lower", "flat"] },
  louder: { opposite: "quieter", words: ["louder", "up", "raised", "boost", "more"] },
  quieter: { opposite: "louder", words: ["quieter", "softer", "down", "lowered", "cut", "less", "reduced"] },
  more: { opposite: "less", words: ["more", "added", "increase", "dirtier", "grittier", "harsher", "driven", "crunch"] },
  less: { opposite: "more", words: ["less", "removed", "cleaner", "reduced", "decrease", "smoother"] },
  "more masked": { opposite: "less masked", words: ["more mask", "harder", "buried", "muddier", "less clear", "obscured", "covered", "drowned"] },
  "less masked": { opposite: "more masked", words: ["less mask", "clearer", "easier", "unmasked", "separated", "distinct", "cleaner"] },
  added: { opposite: "removed", words: ["added", "extra", "new", "inserted", "more notes", "fill"] },
  removed: { opposite: "added", words: ["removed", "omitted", "dropped", "missing", "gone", "fewer", "deleted"] },
};

/** `old` replaced by `now`, where it is written exactly once. */
const swap = (old, now) => (text) => {
  const n = text.split(old).length - 1;
  if (n !== 1) throw new Error(`"${old}" is written ${n} times, not once`);
  return text.replace(old, now);
};

/** Several changes to one file, in order. */
const all = (...fs) => (text) => fs.reduce((t, f) => f(t), text);

/** The notes of clip `id` in a lane file, edited as objects; the file keeps one note a line. */
const notes = (id, edit) => (text) => {
  const lines = text.split("\n");
  const head = lines.findIndex((l) => l.includes(`"id": "${id}"`));
  if (head < 0) throw new Error(`no clip ${id}`);
  let end = head + 1;
  while (!lines[end].trim().startsWith("]")) end++;
  const indent = lines[head + 1].match(/^\s*/)[0];
  const list = lines.slice(head + 1, end).map((l) => JSON.parse(l.trim().replace(/,$/, "")));
  const next = edit(list.map((n) => ({ ...n })));
  const said = next.map((n, i) => `${indent}{${Object.entries(n).map(([k, v]) => `"${k}": ${JSON.stringify(v)}`).join(", ")}}${i < next.length - 1 ? "," : ""}`);
  return [...lines.slice(0, head + 1), ...said, ...lines.slice(end)].join("\n");
};

/** The one note at `start` with `pitch`, changed. */
const one = (pitch, start, change) => (list) => {
  const at = list.filter((n) => n.pitch === pitch && n.start === start);
  if (at.length !== 1) throw new Error(`${at.length} notes ${pitch} at ${start}, not one`);
  Object.assign(at[0], change);
  return list;
};

/** A track's fader in song.ts moved by `by` dB: its `db: db(x)`, or one added where it has none. */
export const fader = (track, by) => (text) => {
  const lines = text.split("\n");
  const i = lines.findIndex((l) => l.trimStart().startsWith(`${track}:`));
  if (i < 0) throw new Error(`no ${track} in the mixer`);
  const line = lines[i];
  const has = /([{,]\s*)db: db\((-?[\d.]+)\)/;
  const round = (x) => Math.round(x * 10) / 10;
  if (has.test(line)) {
    lines[i] = line.replace(has, (_, lead, x) => `${lead}db: db(${round(Number(x) + by)})`);
  } else {
    const m = line.match(/^(\s*)([a-z]+): (.*),$/);
    if (!m) throw new Error(`can't read ${track}'s line: ${line}`);
    lines[i] = `${m[1]}${m[2]}: { in: ${m[3]}, db: db(${round(by)}) },`;
  }
  return lines.join("\n");
};

/** A track's sound through @m2/effects' drive, `amount` dB, in a starter track file. */
const drive = (call, amount, imports) =>
  all(swap(call, `drive(${call.replace(/;$/, "")}, { amount: db(${amount}) })${call.endsWith(";") ? ";" : ""}`), ...imports);

/**
 * The 18 changes and 6 controls. `forward` is the direction from the original to the edit. A
 * change with `level` has its part's fader moved after a first render so the part measures as
 * loud as before, within 0.5 LU: what changes is not its loudness. `check` is what the builder
 * confirms from the measures before the trial counts.
 */
export const TRIALS = [
  // Timing: one hit moved, the beat held.
  { id: "timing-1", category: "timing", difficulty: "obvious", passage: "starter-5-6", part: "clap", forward: "later",
    files: { "data/clap/hits.json": notes("p81fc1fy", one("D2", 1, { start: 1.25 })) }, check: "differs" },
  { id: "timing-2", category: "timing", difficulty: "subtle", passage: "starter-7-8", part: "clap", forward: "earlier",
    files: { "data/clap/hits.json": notes("p81fc1fy", one("D2", 13, { start: 12.9375 })) }, check: "differs" },
  { id: "timing-3", category: "timing", difficulty: "subtle", passage: "first-song-1-2", part: "kick", forward: "later",
    files: { "data/kick/hits.json": notes("my53vvkc", one("C1", 4, { start: 4.0625 })) }, check: "differs" },

  // Pitch: one melody note moved, its start held.
  { id: "pitch-1", category: "pitch", difficulty: "obvious", passage: "starter-5-6", part: "hook", forward: "up",
    files: { "data/hook/notes.json": notes("s77vnt1v", one("A4", 5, { pitch: "E5" })) }, check: "part-differs" },
  { id: "pitch-2", category: "pitch", difficulty: "subtle", passage: "starter-7-8", part: "hook", forward: "down",
    files: { "data/hook/notes.json": notes("s77vnt1v", one("C5", 9, { pitch: "B4" })) }, check: "part-differs" },
  { id: "pitch-3", category: "pitch", difficulty: "subtle", passage: "first-song-1-2", part: "keys", forward: "up",
    files: { "data/keys/chords.json": notes("6ryexzev", one("E4", 1.5, { pitch: "F4" })) }, check: "part-differs" },

  // Balance: a fader moved, the part kept.
  { id: "balance-1", category: "balance", difficulty: "obvious", passage: "starter-5-6", part: "hook", forward: "quieter",
    files: { "song.ts": fader("hook", -8) }, check: { heard: -8 } },
  { id: "balance-2", category: "balance", difficulty: "subtle", passage: "starter-7-8", part: "chords", forward: "louder",
    files: { "song.ts": fader("chords", 3) }, check: { heard: 3 } },
  { id: "balance-3", category: "balance", difficulty: "subtle", passage: "first-song-1-2", part: "hats", forward: "quieter",
    files: { "song.ts": fader("hats", -2.5) }, check: { heard: -2.5 } },

  // Distortion: saturation added, the part as loud as before.
  { id: "distortion-1", category: "distortion", difficulty: "obvious", passage: "starter-5-6", part: "hook", forward: "more",
    files: { "tracks/hook.ts": drive('pluck(lane.notes("notes"), { brightness: hz(4200) });', 24, [
      swap('import { hz, track } from "@m2/core";', 'import { db, hz, track } from "@m2/core";'),
      swap('import { delay, reverb, widen } from "@m2/effects";', 'import { delay, drive, reverb, widen } from "@m2/effects";')]) },
    level: "hook", check: "distorted" },
  { id: "distortion-2", category: "distortion", difficulty: "subtle", passage: "starter-7-8", part: "chords", forward: "more",
    files: { "tracks/chords.ts": drive('pad(lane.notes("notes"), { cutoff: hz(1600) });', 9, [
      swap('import { hz, track } from "@m2/core";', 'import { db, hz, track } from "@m2/core";'),
      swap('import { chorus, reverb, widen } from "@m2/effects";', 'import { chorus, drive, reverb, widen } from "@m2/effects";')]) },
    level: "chords", check: "distorted" },
  { id: "distortion-3", category: "distortion", difficulty: "subtle", passage: "starter-3-4", part: "bass", forward: "more",
    files: { "tracks/bass.ts": drive('bass(lane.notes("notes"), { cutoff: hz(420), drive: 3 })', 10, [
      swap('import { hz, track } from "@m2/core";', 'import { db, hz, track } from "@m2/core";\nimport { drive } from "@m2/effects";')]) },
    level: "bass", check: "distorted" },

  // Masking: a pad or keys opened up over the quiet hats, as loud as before: the hats are harder
  // to pick out. Checked as the hats over the opened part, in the hats' three loudest bands.
  { id: "masking-1", category: "masking", difficulty: "obvious", passage: "starter-5-6", part: "hats", masker: "chords", forward: "more masked",
    files: { "tracks/chords.ts": swap("{ cutoff: hz(1600) }", "{ cutoff: hz(20000) }") }, level: "chords", check: "masks" },
  { id: "masking-2", category: "masking", difficulty: "subtle", passage: "starter-3-4", part: "hats", masker: "chords", forward: "more masked",
    files: { "tracks/chords.ts": swap("{ cutoff: hz(1600) }", "{ cutoff: hz(3000) }") }, level: "chords", check: "masks" },
  { id: "masking-3", category: "masking", difficulty: "subtle", passage: "first-song-1-2", part: "hats", masker: "keys", forward: "more masked",
    files: { "tracks/keys.ts": all(
      swap('import { track } from "@m2/core";', 'import { hz, track } from "@m2/core";'),
      swap('pluck(lane.notes("chords"))', 'pluck(lane.notes("chords"), { brightness: hz(9000) })')) }, level: "keys", check: "masks" },

  // Arrangement: a phrase or a fill left out or added, the length held.
  { id: "arrangement-1", category: "arrangement", difficulty: "obvious", passage: "starter-5-6", part: "hook", forward: "removed",
    files: { "data/hook/notes.json": notes("s77vnt1v", (l) => l.filter((n) => !(n.start >= 4 && n.start < 8))) }, check: { heard: "lower" } },
  { id: "arrangement-2", category: "arrangement", difficulty: "subtle", passage: "starter-7-8", part: "clap", forward: "removed",
    files: { "data/clap/hits.json": notes("p81fc1fy", (l) => l.filter((n) => ![15.25, 15.5, 15.75].includes(n.start))) }, check: { heard: "lower" } },
  { id: "arrangement-3", category: "arrangement", difficulty: "subtle", passage: "first-song-1-2", part: "hats", forward: "added",
    files: { "data/hats/hits.json": notes("92gr2959", (l) => [...l, ...[7, 7.25, 7.75].map((start) => ({ pitch: "F#2", start, length: 0.1, velocity: 0.5 }))].sort((a, b) => a.start - b.start)) },
    check: { heard: "higher" } },

  // No change: the same render twice.
  ...["starter-3-4", "starter-5-6", "starter-7-8", "first-song-1-2", "starter-5-6", "first-song-1-2"].map((passage, i) => ({
    id: `control-${i + 1}`, category: "no change", difficulty: "control", passage, part: null, forward: null, files: {}, check: "same",
  })),
];
