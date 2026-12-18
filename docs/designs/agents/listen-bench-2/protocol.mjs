// listen-bench-2's fixed parts (README.md): the arms, the question, the answers' choices, and the
// checks an answers file passes without the key. The builder, the freezer and the scorer read them
// here, so all three agree.

import { CLASSES } from "../listen-bench/trials.mjs";

export { CLASSES };

export const PROTOCOL = "listen-bench-2";

/** What each arm's pack holds for a pair: the two WAVs, the readings, or both. */
export const ARMS = {
  audio: { wav: true, readings: false },
  measures: { wav: false, readings: true },
  combined: { wav: true, readings: true },
};

/** Every pair's id in a pack, in the order they are given. */
export const IDS = Array.from({ length: 24 }, (_, i) => String(i + 1).padStart(2, "0"));

/** The parts: every track of the passages, by its name in the song; then the other answers. */
export const TRACKS = ["kick", "clap", "hats", "bass", "chords", "keys", "hook"];
export const PARTS = [...TRACKS, "whole mix", "other", "unsure", "none"];

/** The directions, from A to B. */
export const DIRECTIONS = [
  "later", "earlier", "higher", "lower", "louder", "quieter", "more distorted", "less distorted",
  "more masked", "less masked", "added", "removed", "other", "unsure", "none",
];

/** listen-bench-1's directions (its key's `direction_ab`) in these words. */
export const FROM_BENCH_1 = {
  later: "later", earlier: "earlier", up: "higher", down: "lower", louder: "louder", quieter: "quieter",
  more: "more distorted", less: "less distorted", "more masked": "more masked", "less masked": "less masked",
  added: "added", removed: "removed",
};

/** The question, word for word the same in every arm. */
export const QUESTION =
  "What changed from A to B? Choose timing, distortion, masking, pitch, balance, arrangement, no change or unsure. " +
  "Name the affected part, direction, what you observed and confidence from 0 to 100.";

/** What each pack holds and how to use it: the one part of QUESTION.txt that differs by arm. */
export const EVIDENCE = {
  audio: `Each numbered folder holds A.wav and B.wav: the same short passage of music, 3.8 to 4.2
seconds, 24-bit stereo WAV at 48 kHz. Listen to A, then B, as often as you like. Judge by
ear: don't measure the files, turn them into numbers or pictures, or read their bytes.`,
  measures: `Each numbered folder holds readings.json: two renders of the same short passage of music,
A and B, as music2's m2 listen measured them. There is no audio. Judge from these readings
only: what they say is in READINGS below.`,
  combined: `Each numbered folder holds A.wav and B.wav, the same short passage of music, 3.8 to 4.2
seconds, 24-bit stereo WAV at 48 kHz; and readings.json, the same two renders as music2's
m2 listen measured them (READINGS below). Listen to A, then B, as often as you like, and read
the readings. Don't measure the WAVs yourself, turn them into numbers or pictures, or read
their bytes.`,
};

/** What readings.json holds, for the two arms that have it. */
export const READINGS = `READINGS: readings.json has A and B, each with:
- duration_s: the passage's length in seconds.
- mix: the song's output, what a player hears. before_master: the sum of the mixer's
  channels, before whatever processes the whole mix.
- tracks: each part by its name in the song. own: its sound alone, before its fader.
  heard: as it reaches the mix, after its pan and fader.
- Each reading: lufs (integrated loudness), lufs_short_max (the loudest 3 s), true_peak and
  peak (dBTP, dBFS), rms (dBFS), crest (peak over RMS, dB), clipped and non_finite (samples
  over 0 dBFS, or not numbers), silent; with bands (ten octave bands, 31.5 Hz to 16 kHz,
  dB) and stereo (correlation, width, lows_mono) where measured. null where there is
  nothing to measure, such as the loudness of a part that is silent there.
- masking: pairs of parts that cover each other in a band (hz) in the same moments: share
  is how much of the passage they do, db the two parts' levels there.`;

/** An empty answer for each pair, and who listened, to be filled in. */
export const blankAnswers = (arm, packSha) => ({
  protocol: PROTOCOL,
  arm,
  pack_sha256: packSha,
  listener: { model: "", build: "", host: "", date: "", prompt: "", replay: "", tools: "", notes: "" },
  answers: IDS.map((trial) => ({ trial, delivered: null, class: "", part: "", direction: "", observed: "", confidence: null })),
});

/**
 * An answers file checked as far as it can be without the key: the first answer for each pair, and
 * every problem, in words. `fatal` problems stop scoring: a file for another protocol or no pack,
 * and an id no pack has. The rest are counted when scored: a pair answered twice (the first
 * counts), a pair not answered or left blank, and a choice not in the lists (unread).
 */
export function check(given) {
  const fatal = [];
  const problems = [];
  if (given?.protocol !== PROTOCOL) fatal.push(`protocol is ${JSON.stringify(given?.protocol)}, not ${PROTOCOL}`);
  if (!ARMS[given?.arm]) fatal.push(`arm is ${JSON.stringify(given?.arm)}, not one of ${Object.keys(ARMS).join(", ")}`);
  if (!/^[0-9a-f]{64}$/.test(given?.pack_sha256 ?? "")) fatal.push("pack_sha256 is missing");
  const first = new Map();
  for (const a of Array.isArray(given?.answers) ? given.answers : []) {
    if (!IDS.includes(a?.trial)) {
      fatal.push(`pair ${JSON.stringify(a?.trial)} is in no pack`);
      continue;
    }
    if (first.has(a.trial)) {
      problems.push(`pair ${a.trial} is answered twice: the first counts`);
      continue;
    }
    first.set(a.trial, a);
    if (a.delivered === null || a.delivered === undefined) {
      problems.push(`pair ${a.trial} is blank`);
      continue;
    }
    if (a.delivered !== true && a.delivered !== false) problems.push(`pair ${a.trial}: delivered is ${JSON.stringify(a.delivered)}, not true or false`);
    if (a.delivered !== true) continue;
    for (const [field, list] of [["class", CLASSES], ["part", PARTS], ["direction", DIRECTIONS]]) {
      if (!list.includes(a[field])) problems.push(`pair ${a.trial}: ${field} ${JSON.stringify(a[field])} is not one of the choices`);
    }
    if (!(typeof a.confidence === "number" && a.confidence >= 0 && a.confidence <= 100)) {
      problems.push(`pair ${a.trial}: confidence ${JSON.stringify(a.confidence)} is not 0 to 100`);
    }
  }
  for (const id of IDS) if (!first.has(id)) problems.push(`pair ${id} has no answer`);
  return { fatal, problems, first };
}
