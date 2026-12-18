// listen-bench-2's projection (README.md): one build of listen-bench-1's 24 pairs, its WAVs and
// its measures, given to three packs: audio alone, readings alone, and both. Each arm has its own
// order, from the seed, and the same A and B for every pair. Pure: it reads what it is given and
// returns every file, so a test runs it without music2.

import { createHash } from "node:crypto";

import { ARMS, CLASSES, DIRECTIONS, EVIDENCE, FROM_BENCH_1, IDS, PARTS, PROTOCOL, QUESTION, READINGS, TRACKS, blankAnswers } from "./protocol.mjs";

export const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** A pack's hash: of its files' list, each file's SHA-256 and path, sorted. */
export const packSha = (files) =>
  sha(files.map(([path, bytes]) => [path, sha(bytes)]).sort((a, b) => (a[0] < b[0] ? -1 : 1)).map(([p, h]) => `${h}  ${p}\n`).join(""));

const READING = ["lufs", "lufs_short_max", "true_peak", "peak", "rms", "crest", "clipped", "non_finite", "silent"];
const STEREO = ["correlation", "width", "lows_mono"];

/** A value the allowlist keeps: a number, true or false, or null where there is nothing to
 * measure (a silent part's loudness); anything else stops the build. */
function plain(v, where) {
  if (v === null || typeof v === "number" || typeof v === "boolean") return v;
  throw new Error(`${where} is ${JSON.stringify(v)}: a reading is a number, true or false, or null`);
}

/** One reading, field by field from the allowlist: nothing else of the measures is kept. */
function reading(r, where) {
  if (!r || typeof r !== "object") throw new Error(`${where} has no reading`);
  const out = {};
  for (const k of READING) if (k in r) out[k] = plain(r[k], `${where}.${k}`);
  if (r.bands) {
    out.bands = {};
    for (const [hz, v] of Object.entries(r.bands).sort((a, b) => Number(a[0]) - Number(b[0]))) {
      if (!/^\d+(\.\d+)?$/.test(hz)) throw new Error(`${where}.bands has ${JSON.stringify(hz)}, not a frequency`);
      out.bands[hz] = plain(v, `${where}.bands.${hz}`);
    }
  }
  if (r.stereo) {
    out.stereo = {};
    for (const k of STEREO) if (k in r.stereo) out.stereo[k] = plain(r.stereo[k], `${where}.stereo.${k}`);
  }
  return out;
}

/**
 * What a pack gives of one render's measures: its duration, the mix, before the master, each track
 * by its name in the song, and the masking. Not its place in the song (`seconds`), a path, a track's
 * label or channel, or anything m2 adds later.
 */
export function readings(side, where) {
  const [from, to] = side.seconds ?? [];
  if (typeof from !== "number" || typeof to !== "number") throw new Error(`${where} has no seconds`);
  const tracks = {};
  for (const name of Object.keys(side.tracks ?? {}).sort()) {
    // A part's name is the musical part, one of the answers' choices: never a word about the edit.
    if (!TRACKS.includes(name)) throw new Error(`${where} has a track named ${JSON.stringify(name)}, not one of ${TRACKS.join(", ")}`);
    const t = side.tracks[name];
    tracks[name] = { own: reading(t.own, `${where}.tracks.${name}.own`), heard: reading(t.heard, `${where}.tracks.${name}.heard`) };
  }
  const masking = (side.masking ?? []).map((m, i) => {
    const at = `${where}.masking[${i}]`;
    if (!Array.isArray(m.tracks) || m.tracks.length !== 2 || !m.tracks.every((t) => t in tracks)) throw new Error(`${at} names no two tracks`);
    if (!Array.isArray(m.db) || m.db.length !== 2) throw new Error(`${at} has no two levels`);
    return { tracks: [...m.tracks], hz: plain(m.hz, `${at}.hz`), share: plain(m.share, `${at}.share`), db: m.db.map((d, j) => plain(d, `${at}.db[${j}]`)) };
  });
  return {
    duration_s: Math.round((to - from) * 1000) / 1000,
    mix: reading(side.mix, `${where}.mix`),
    before_master: side.before_master ? reading(side.before_master, `${where}.before_master`) : null,
    tracks,
    masking,
  };
}

/** `n` draws in [0, 1) from the seed, for one arm. */
function draws(seed, arm) {
  let counter = 0;
  return () => createHash("sha256").update(`${seed}:${arm}:${counter++}`).digest().readUInt32BE(0) / 2 ** 32;
}

/** The base's pairs in an arm's own order: a Fisher–Yates shuffle from the seed. */
export function order(seed, arm, hidden) {
  const draw = draws(seed, arm);
  const out = [...hidden];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(draw() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** `text` in lines of at most 90 characters, each after `indent`, the first after `first`. */
const wrap = (text, indent = "  ", first = indent) => {
  const lines = [];
  let [line, empty] = [first, true];
  for (const w of text.split(" ")) {
    if (!empty && line.length + 1 + w.length > 90) {
      lines.push(line);
      [line, empty] = [indent, true];
    }
    line += empty ? w : ` ${w}`;
    empty = false;
  }
  return [...lines, line].join("\n");
};

/** An arm's QUESTION.txt: the same question, choices and answer form in every arm. */
export function questionText(arm) {
  const choices = (field, list, more = "") => wrap(`${field}: one of ${list.join(", ")}.${more}`, "  ", "- ");
  return `Blind listening pack (${PROTOCOL})

${EVIDENCE[arm]}

For each numbered pair, 01 to 24, in that order, answer the same question:

${wrap(QUESTION)}

Write your answers in a copy of answers-template.json, one entry for each pair:
${wrap("delivered: true once the pair reached you whole (as sound, for a WAV); false if any part of it didn't, and then leave the rest empty.", "  ", "- ")}
${choices("class", CLASSES)}
${choices("part", PARTS, ' "none" for no change.')}
${choices("direction, from A to B", DIRECTIONS, ' "none" for no change.')}
- observed: what you noticed, in 40 words or fewer.
- confidence: 0 to 100.
Keep your first answer for each pair; don't go back and change it. Fill in "listener" too:
the model, its build if you know it, the host, the date, the prompt you were given, how
often you replayed each pair, and the tools you used. Open nothing outside this folder.
${ARMS[arm].readings ? `\n${READINGS}\n` : ""}`;
}

/**
 * The three packs and the key from one build of listen-bench-1: `base` is its key (JSON), `wav(id,
 * side)` the bytes of its pack's `<id>/<side>.wav`, and `measures(id)` its `<id>.json` (A and B,
 * in its pack's order). Returns `{ packs: { arm: [[path, bytes]] }, key }`.
 */
export function project({ base, baseKeySha, wav, measures, seed, built }) {
  if (base.protocol !== "listen-bench-1") throw new Error(`the base is ${base.protocol}, not listen-bench-1`);
  if (base.trials.length !== IDS.length) throw new Error(`the base has ${base.trials.length} pairs, not ${IDS.length}`);
  const pairs = base.trials.map((t) => {
    const m = measures(t.trial);
    const [ra, rb] = [readings(m.A, `${t.trial}.A`), readings(m.B, `${t.trial}.B`)];
    const payload = Buffer.from(JSON.stringify({ A: ra, B: rb }, null, 1) + "\n");
    const [a, b] = [wav(t.trial, "A"), wav(t.trial, "B")];
    const same = sha(a) === sha(b);
    if (same !== (t.category === "no change")) throw new Error(`pair ${t.trial} (${t.fixture}): its WAVs are ${same ? "" : "not "}the same`);
    return {
      truth: {
        hidden: t.trial, fixture: t.fixture, category: t.category, difficulty: t.difficulty, passage: t.passage,
        part: t.part ?? "none", masker: t.masker ?? null, a: t.a,
        direction: t.direction_ab ? FROM_BENCH_1[t.direction_ab] : "none",
        checks: t.checks,
        wav_a_sha256: sha(a), wav_b_sha256: sha(b), readings_sha256: sha(payload),
        same_readings: JSON.stringify(ra) === JSON.stringify(rb),
      },
      a, b, payload,
    };
  });
  const byHidden = new Map(pairs.map((p) => [p.truth.hidden, p]));
  const packs = {};
  const arms = {};
  for (const [arm, holds] of Object.entries(ARMS)) {
    const files = [];
    const crosswalk = {};
    order(seed, arm, pairs.map((p) => p.truth.hidden)).forEach((hidden, n) => {
      const id = IDS[n];
      const p = byHidden.get(hidden);
      crosswalk[id] = hidden;
      if (holds.wav) files.push([`${id}/A.wav`, p.a], [`${id}/B.wav`, p.b]);
      if (holds.readings) files.push([`${id}/readings.json`, p.payload]);
    });
    files.push(["QUESTION.txt", Buffer.from(questionText(arm))]);
    const packHash = packSha(files);
    const template = Buffer.from(JSON.stringify(blankAnswers(arm, packHash), null, 2) + "\n");
    packs[arm] = [...files, ["answers-template.json", template]];
    arms[arm] = { pack_sha256: packHash, template_sha256: sha(template), crosswalk };
  }
  const key = {
    protocol: PROTOCOL,
    seed,
    built,
    base: { protocol: base.protocol, key_sha256: baseKeySha, pack_sha256: base.pack_sha256, seed: base.seed, built: base.built },
    trials: pairs.map((p) => p.truth),
    arms,
  };
  return { packs, key };
}
