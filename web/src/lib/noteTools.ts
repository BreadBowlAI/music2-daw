// The roll's note tools (D1): transpose, quantize, legato and humanize. Each is pure: it
// takes the clip's notes and the indices it acts on, and gives the notes after, or null when
// nothing would change. The roll writes the result as one lane write, so one undo step.
//
// What a tool acts on (the plan's Q25): the selected notes; with none selected, every note. Swing
// and the other grooves are the server's (NOTE-7): the roll sends them as one clip gesture.

import { snapTo } from "./grid";
import type { Meter, Note } from "./graph";

/** The highest pitch; the lowest is 0. */
const TOP = 127;
/** The shortest a note gets, in beats. */
const MIN_LEN = 1 / 64;

/** Beats and lengths as the roll writes them: to a millionth of a beat, never -0. */
const clean = (x: number) => Math.round(x * 1e6) / 1e6 + 0;
const clamp = (x: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, x));

/** All of a note as one string, its bend too: two notes with the same are the same note (NOTE-10). */
export const noteKey = (n: Note) => JSON.stringify([n.pitch, n.start, n.length, n.velocity, n.bend ?? []]);

/**
 * A bent note's line on the roll (NOTE-11): an SVG path from the note's start to its end, across in
 * beats, up in semitones from the note's own row, and how far it goes above and below that row.
 */
export interface BendLine { d: string; up: number; down: number }

/** A bend's semitones at `beat`, between the points either side of it (FMT-26); `next` is the first of those after it. */
function between(bend: [number, number][], next: number, beat: number): number {
  if (next < 0) return bend[bend.length - 1][1];
  if (next === 0) return bend[0][1];
  const [[a, x], [b, y]] = [bend[next - 1], bend[next]];
  return x + ((y - x) * (beat - a)) / (b - a);
}

const lines = new WeakMap<Note, BendLine | null>();
/**
 * A note's line, or null when it has no bend, or one that is 0 all through the note, as the notice
 * that counts bends has it (DIAG-7). A step right at the note's end is past it. Kept by the note, so
 * a zoom or a scroll makes no line again.
 */
export function bendLine(n: Note): BendLine | null {
  if (!n.bend?.length) return null;
  const kept = lines.get(n);
  if (kept !== undefined) return kept;
  const bend = n.bend;
  const at: [number, number][] = [
    [0, between(bend, bend.findIndex(([b]) => b > 0), 0)],
    ...bend.filter(([b]) => b > 0 && b < n.length),
    [n.length, between(bend, bend.findIndex(([b]) => b >= n.length), n.length)],
  ];
  const semitones = at.map(([, v]) => v);
  const line = semitones.every((v) => v === 0)
    ? null
    : {
        // Down the screen is down in pitch.
        d: at.map(([b, v], i) => `${i ? "L" : "M"}${+b.toFixed(5)} ${+(-v).toFixed(4)}`).join(""),
        up: Math.max(0, ...semitones),
        down: Math.max(0, ...semitones.map((v) => -v)),
      };
  lines.set(n, line);
  return line;
}
/** Whether two lists hold the same notes, in the same places. */
export const sameNotes = (a: readonly Note[], b: readonly Note[]) => a.length === b.length && a.every((n, i) => n === b[i] || noteKey(n) === noteKey(b[i]));

/** The notes a tool acts on: the picked ones, or every note when none is picked. */
export const targets = (notes: readonly Note[], picked: readonly number[]) => (picked.length ? [...picked] : notes.map((_, i) => i));

/** `notes` with the notes at `which` changed by `f`; null when nothing changed. */
function change(notes: readonly Note[], which: readonly number[], f: (n: Note, i: number) => Note): Note[] | null {
  const set = new Set(which);
  const out = notes.map((n, i) => (set.has(i) ? f(n, i) : n));
  return sameNotes(out, notes) ? null : out;
}

/**
 * Move the notes `by` semitones. The notes move together: when some would leave the keyboard,
 * they all move only as far as the last one can.
 */
export function transpose(notes: readonly Note[], picked: readonly number[], by: number): Note[] | null {
  const which = targets(notes, picked);
  if (!which.length) return null;
  const pitches = which.map((i) => notes[i].pitch);
  const d = clamp(by, -Math.min(...pitches), TOP - Math.max(...pitches));
  if (!d) return null;
  return change(notes, which, (n) => ({ ...n, pitch: n.pitch + d }));
}

/**
 * Move each note's start to the nearest line of a grid `step` beats wide (Q). The grid follows
 * the song's bars, as the roll's own lines do; `start` is where the clip starts in the song.
 * Lengths stay as they are.
 */
export function quantize(notes: readonly Note[], picked: readonly number[], step: number, start: number, meter: readonly Meter[]): Note[] | null {
  if (!(step > 0)) return null;
  return change(notes, targets(notes, picked), (n) => ({ ...n, start: clean(Math.max(0, snapTo(meter, start + n.start, step) - start)) }));
}

/**
 * Legato: each note lasts until the next note starts. The notes of a chord (one start) move
 * together. The last notes keep their length: nothing comes after them.
 */
export function legato(notes: readonly Note[], picked: readonly number[]): Note[] | null {
  const which = targets(notes, picked);
  const starts = [...new Set(which.map((i) => notes[i].start))].sort((a, b) => a - b);
  return change(notes, which, (n) => {
    const next = starts.find((s) => s > n.start + 1e-9);
    return next === undefined ? n : { ...n, length: clean(Math.max(next - n.start, MIN_LEN)) };
  });
}

/** How far humanize moves a note: its start up to this many ms either way. */
export const HUMANIZE_MS = 10;
/** How far humanize moves a note's velocity, up or down (8% of full). */
export const HUMANIZE_VELOCITY = 0.08;

/**
 * Humanize: each note's start moves a little (up to ±10 ms at the song's tempo where it is) and
 * its velocity a little (up to ±8%), so the part sounds played. `beatsPerMs(beat)` is how many
 * beats a millisecond is at clip beat `beat`; `random` gives numbers in [0, 1).
 */
export function humanize(
  notes: readonly Note[],
  picked: readonly number[],
  beatsPerMs: (beat: number) => number,
  random: () => number = Math.random,
): Note[] | null {
  const spread = () => random() * 2 - 1;
  return change(notes, targets(notes, picked), (n) => {
    // Rounded as the roll writes them: to a thousandth of a beat would lose a 10 ms move at a slow tempo, so to a millionth.
    const start = clean(Math.max(0, n.start + spread() * HUMANIZE_MS * beatsPerMs(n.start)));
    const velocity = Math.round(clamp(n.velocity + spread() * HUMANIZE_VELOCITY, 0.01, 1) * 100) / 100;
    return { ...n, start, velocity };
  });
}

/**
 * What swing pairs: eighths when the roll's grid is 1/8 or wider, else sixteenths (Q26). Swing is a
 * groove (NOTE-7): the server applies it, with the other grooves, as the `groove` clip gesture.
 */
export const swingUnit = (gridStep: number) => (gridStep >= 0.5 - 1e-9 ? 0.5 : 0.25);
