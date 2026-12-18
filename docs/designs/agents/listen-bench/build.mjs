#!/usr/bin/env node
// listen-bench-1's builder (README.md): renders every trial with `m2 listen --with … --wav`,
// confirms each change from the measures, then writes a blind pack (neutral ids, A and B only)
// and, apart from it, the key. It prints only counts and hashes: what each trial is stays in the
// key, which the listener never sees before its answers are frozen.
//
//   node build.mjs --m2 <m2> --out <pack folder> --key <key.json> [--seed <hex>] [--work <folder>]
//                  [--measures <folder>] [--repo <checkout>]
//
// Runs music2 with a scratch HOME in the work folder, no audio, no MIDI and no registry. Reads the
// checkout; writes only the work folder, the pack, the key and the measures.

import { execFileSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { PASSAGES, TRIALS, fader } from "./trials.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : fallback;
};
const need = (name) => arg(name) ?? fail(`--${name} is needed: see the head of build.mjs`);
function fail(why) {
  console.error(`build.mjs: ${why}`);
  process.exit(1);
}

const m2 = path.resolve(need("m2"));
const repo = path.resolve(arg("repo", path.join(HERE, "../../../..")));
const out = path.resolve(need("out"));
const keyAt = path.resolve(need("key"));
const measuresAt = arg("measures") && path.resolve(arg("measures"));
const seed = arg("seed", randomBytes(16).toString("hex"));
if (!/^[0-9a-f]{16,}$/.test(seed)) fail("--seed is 16 or more hex digits");
for (const p of [out, keyAt, measuresAt].filter(Boolean)) if (fs.existsSync(p)) fail(`${p} is there already: name a new one`);
if (keyAt.startsWith(out + path.sep) || measuresAt?.startsWith(out + path.sep)) fail("the key and the measures go outside the pack");
const work = path.resolve(arg("work", fs.mkdtempSync(path.join(os.tmpdir(), "listen-bench-"))));
// Generated media and the key stay out of Git.
for (const p of [out, keyAt, measuresAt, work].filter(Boolean)) if (p.startsWith(repo + path.sep)) fail(`${p} is in the checkout: name a folder outside it`);
fs.mkdirSync(path.join(work, "home"), { recursive: true });

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const env = { PATH: process.env.PATH, HOME: path.join(work, "home"), M2_AUDIO: "none", M2_MIDI: "none", M2_REGISTRY: "none" };
const run = (args) => {
  try {
    return execFileSync(m2, args, { env, encoding: "utf8", maxBuffer: 64 << 20, stdio: ["ignore", "pipe", "pipe"] });
  } catch (e) {
    fail(`m2 ${args.join(" ")}: ${e.stderr || e.message}`);
  }
};

/** Every file of a song but its `.music2/`, hashed: the song must read the same after each listen. */
function treeHash(dir) {
  const h = createHash("sha256");
  const walk = (d) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      if (e.name === ".music2") continue;
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p);
      else h.update(path.relative(dir, p) + "\0").update(fs.readFileSync(p));
    }
  };
  walk(dir);
  return h.digest("hex");
}

// The passages: each song copied once, as `m2 new` makes it.
const songs = {};
for (const [name, p] of Object.entries(PASSAGES)) {
  const dir = path.join(work, "songs", name);
  if (!fs.existsSync(dir)) {
    const [kind, id] = p.from.startsWith("examples/") ? ["--example", path.basename(p.from)] : ["--template", path.basename(p.from)];
    run(["new", dir, kind, id]);
  }
  songs[name] = { dir, bars: p.bars, tree: treeHash(dir) };
}

/** The Tx that writes these files whole, from the song as it is. */
function tx(id, dir, files) {
  const base = {};
  const ops = [];
  for (const [file, now] of Object.entries(files)) {
    const was = fs.readFileSync(path.join(dir, file), "utf8");
    if (now === was) fail(`${id}: ${file} doesn't change`);
    base[file] = `sha256:${sha(was)}`;
    ops.push({ op: "write", file, text: now });
  }
  // A lane's file (`data/<track>/<lane>.json`) changes its lane; code changes where it is written.
  const lane = (f) => f.match(/^data\/([^/]+)\/([^/]+)\.json$/);
  const names = Object.keys(files);
  const confined = {};
  const lanes = names.filter(lane).map((f) => lane(f).slice(1, 3));
  const code = names.filter((f) => !lane(f));
  if (lanes.length) confined.lanes = lanes;
  if (code.length) confined.ranges = Object.fromEntries(code.map((f) => [f, "whole"]));
  return { id, base, ops, expect: { confined } };
}

/** `m2 listen` of a passage, with a Tx when given; its JSON, and the song checked unchanged. */
function listen(name, wav, change) {
  const s = songs[name];
  const args = [s.dir, "--bars", s.bars, "--wav", wav, "--json"];
  if (change) {
    const at = path.join(work, "tx", `${change.id}.json`);
    fs.mkdirSync(path.dirname(at), { recursive: true });
    fs.writeFileSync(at, JSON.stringify(change));
    args.splice(3, 0, "--with", at);
  }
  const v = JSON.parse(run(["listen", ...args]));
  if (treeHash(s.dir) !== s.tree) fail(`${name} changed during a listen`);
  return v;
}

const heard = (side, part) => side.tracks[part].heard;
const share = (side, a, b) => side.masking.filter((m) => m.tracks.includes(a) && m.tracks.includes(b)).reduce((t, m) => t + m.share, 0);
const round = (x, n = 2) => Math.round(x * 10 ** n) / 10 ** n;

const renders = path.join(work, "render");
fs.mkdirSync(renders, { recursive: true });
const built = [];
for (const t of TRIALS) {
  const s = songs[t.passage];
  if (t.category === "no change") {
    const wav = path.join(renders, `${t.id}.wav`);
    const v = listen(t.passage, wav);
    built.push({ t, original: wav, edited: wav, before: v, after: v, notes: {} });
    continue;
  }
  const edit = (extra) => {
    const files = {};
    for (const [file, change] of Object.entries(t.files)) files[file] = change(fs.readFileSync(path.join(s.dir, file), "utf8"));
    if (extra) files["song.ts"] = extra(files["song.ts"] ?? fs.readFileSync(path.join(s.dir, "song.ts"), "utf8"));
    return tx(t.id, s.dir, files);
  };
  let v = listen(t.passage, path.join(renders, `${t.id}.wav`), edit());
  const notes = {};
  if (t.level) {
    // The part as loud as before: its fader moved by what the change moved it.
    const moved = heard(v.after, t.level).lufs - heard(v.before, t.level).lufs;
    notes.level = { track: t.level, moved_lu: round(moved, 1) };
    v = listen(t.passage, path.join(renders, `${t.id}.level.wav`), edit(fader(t.level, -moved)));
    const left = heard(v.after, t.level).lufs - heard(v.before, t.level).lufs;
    notes.level.after_lu = round(left, 1);
    if (Math.abs(left) > 0.5) fail(`${t.id}: ${t.level} still moved ${left.toFixed(1)} LU after its fader`);
  }
  const base = path.join(renders, `${t.id}${t.level ? ".level" : ""}`);
  const [original, edited] = [`${base}.before.wav`, `${base}.after.wav`];
  if (sha(fs.readFileSync(original)) === sha(fs.readFileSync(edited))) fail(`${t.id}: the change made no difference to the WAV`);
  const [b, a] = [heard(v.before, t.part), heard(v.after, t.part)];
  notes.part_lu = round(a.lufs - b.lufs, 1);
  notes.mix_lu = round(v.after.mix.lufs - v.before.mix.lufs, 1);
  const check = t.check;
  if (check === "part-differs" && JSON.stringify(a) === JSON.stringify(b)) fail(`${t.id}: ${t.part} measures the same`);
  if (check?.heard !== undefined) {
    const moved = a.lufs - b.lufs;
    const ok = check.heard === "lower" ? moved < -0.1 : check.heard === "higher" ? moved > 0.1 : Math.abs(moved - check.heard) <= 0.6;
    if (!ok) fail(`${t.id}: ${t.part} moved ${moved.toFixed(1)} LU, not ${check.heard}`);
  }
  if (check === "distorted") {
    // Saturation flattens the peaks and adds harmonics: a lower crest, or more top against the whole.
    const crest = a.crest - b.crest;
    const top = a.bands["4000"] - a.lufs - (b.bands["4000"] - b.lufs);
    notes.crest_db = round(crest, 1);
    notes.top_db = round(top, 1);
    if (!(crest <= -1 || top >= 1)) fail(`${t.id}: no sign of saturation (crest ${crest.toFixed(1)} dB, top ${top.toFixed(1)} dB)`);
  }
  if (check === "masks") {
    // The part over the masker, in the part's three loudest octave bands before: how far it stands
    // out where it sounds. The part itself isn't changed; its margin must fall by 3 dB or more.
    const bands = Object.entries(b.bands).sort((x, y) => y[1] - x[1]).slice(0, 3).map(([k]) => k);
    const margin = (side) => bands.reduce((sum, k) => sum + heard(side, t.part).bands[k] - heard(side, t.masker).bands[k], 0) / bands.length;
    const [was, now] = [margin(v.before), margin(v.after)];
    notes.margin_db = { bands, was: round(was, 1), now: round(now, 1) };
    notes.masking_share = [round(share(v.before, t.part, t.masker)), round(share(v.after, t.part, t.masker))];
    if (Math.abs(notes.part_lu) > 0.2) fail(`${t.id}: ${t.part} itself moved ${notes.part_lu} LU`);
    if (!(was - now >= 3)) fail(`${t.id}: ${t.part} over ${t.masker} ${was.toFixed(1)} dB, then ${now.toFixed(1)}: not 3 dB less`);
  }
  built.push({ t, original, edited, before: v.before, after: v.after, notes });
}

// The blind order: a Fisher–Yates shuffle and an A/B coin for each trial, from the seed alone.
let counter = 0;
const draw = () => createHash("sha256").update(`${seed}:${counter++}`).digest().readUInt32BE(0) / 2 ** 32;
const order = built.map((_, i) => i);
for (let i = order.length - 1; i > 0; i--) {
  const j = Math.floor(draw() * (i + 1));
  [order[i], order[j]] = [order[j], order[i]];
}
const flips = order.map(() => draw() < 0.5);

fs.mkdirSync(out, { recursive: true });
if (measuresAt) fs.mkdirSync(measuresAt, { recursive: true });
const strip = (side) => ({ seconds: side.seconds, mix: side.mix, before_master: side.before_master, tracks: side.tracks, masking: side.masking });
const trials = [];
const files = [];
order.forEach((k, n) => {
  const b = built[k];
  const id = String(n + 1).padStart(2, "0");
  const editedFirst = flips[n];
  const [A, B] = editedFirst ? [b.edited, b.original] : [b.original, b.edited];
  fs.mkdirSync(path.join(out, id));
  for (const [side, from] of [["A", A], ["B", B]]) {
    const to = path.join(out, id, `${side}.wav`);
    fs.copyFileSync(from, to);
    files.push([`${id}/${side}.wav`, sha(fs.readFileSync(to))]);
  }
  if (measuresAt) {
    const [mA, mB] = editedFirst ? [b.after, b.before] : [b.before, b.after];
    fs.writeFileSync(path.join(measuresAt, `${id}.json`), JSON.stringify({ trial: id, A: strip(mA), B: strip(mB) }, null, 1));
  }
  const t = b.t;
  const direction = t.forward && (editedFirst ? { later: "earlier", earlier: "later", up: "down", down: "up", louder: "quieter", quieter: "louder", more: "less", less: "more", "more masked": "less masked", "less masked": "more masked", added: "removed", removed: "added" }[t.forward] : t.forward);
  trials.push({
    trial: id, fixture: t.id, category: t.category, difficulty: t.difficulty, passage: t.passage, part: t.part, masker: t.masker ?? null,
    a: editedFirst ? "edited" : "original", direction_ab: direction ?? null, checks: b.notes,
  });
});

const question = `Blind listening pack

Each numbered folder holds A.wav and B.wav: the same short passage, 2 to 5 seconds,
24-bit stereo WAV at 48 kHz. For each folder, listen to A, then B, as often as you like,
and answer the same question:

  What changed from A to B? Choose timing, distortion, masking, pitch, balance,
  arrangement, no change or unsure. Name the sound affected, the direction of the
  change, what you heard and your confidence from 0 to 100.

Write your answers in a copy of answers-template.json, one entry per folder. If a clip
did not reach you as audio, set "delivered" to false for that folder and leave the rest
empty. Judge by ear only: open nothing outside this folder, and don't measure the files.
`;
fs.writeFileSync(path.join(out, "QUESTION.txt"), question);
const template = {
  listener: { model: "", host: "", date: "" },
  answers: trials.map((t) => ({ trial: t.trial, delivered: null, class: "", sound: "", direction: "", heard: "", confidence: null })),
};
fs.writeFileSync(path.join(out, "answers-template.json"), JSON.stringify(template, null, 2) + "\n");
for (const f of ["QUESTION.txt", "answers-template.json"]) files.push([f, sha(fs.readFileSync(path.join(out, f)))]);
files.sort((a, b) => a[0].localeCompare(b[0]));
const packSha = sha(files.map(([f, h]) => `${h}  ${f}\n`).join(""));

const git = (...a) => {
  try {
    return execFileSync("git", ["-C", repo, ...a], { encoding: "utf8" }).trim();
  } catch {
    return null;
  }
};
const key = {
  protocol: "listen-bench-1",
  seed,
  built: {
    revision: git("rev-parse", "HEAD"),
    clean: git("status", "--porcelain") === "",
    m2: run(["--version"]).trim(),
    host: `${os.platform()} ${os.release()} ${os.arch()}`,
    format: "24-bit stereo PCM WAV, 48 kHz (m2 listen --wav)",
  },
  passages: Object.fromEntries(Object.entries(songs).map(([n, s]) => [n, { from: PASSAGES[n].from, bars: s.bars, song_sha256: s.tree }])),
  pack_sha256: packSha,
  files,
  trials,
};
fs.writeFileSync(keyAt, JSON.stringify(key, null, 2) + "\n");
console.log(`built ${trials.length} trials in ${out}`);
console.log(`pack sha256 ${packSha}`);
console.log(`key  sha256 ${sha(fs.readFileSync(keyAt))} (${keyAt}: keep it from the listener)`);
