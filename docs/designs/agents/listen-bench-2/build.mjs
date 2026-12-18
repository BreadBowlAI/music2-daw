#!/usr/bin/env node
// listen-bench-2's builder (README.md): renders listen-bench-1's 24 pairs once, with its builder
// and its checks, then gives the same WAVs and the same measures to three packs, audio alone,
// readings alone and both, each in its own order (project.mjs). It prints only counts and hashes:
// what each pair is stays in the key, which no listener sees before every arm's answers are frozen.
//
//   node build.mjs --m2 <m2> --out <folder> --key <key.json> [--seed <hex>] [--work <folder>]
//                  [--repo <checkout>]
//
// Writes the packs to <out>/audio, <out>/measures and <out>/combined. The work folder (by default
// a new one in the system's temporary folder) keeps listen-bench-1's build: its pack, its key and
// its measures, all as private as the key. Nothing goes in the checkout.

import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { packSha, project, sha } from "./project.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : fallback;
};
function fail(why) {
  console.error(`build.mjs: ${why}`);
  process.exit(1);
}
const need = (name) => arg(name) ?? fail(`--${name} is needed: see the head of build.mjs`);

const m2 = path.resolve(need("m2"));
const repo = path.resolve(arg("repo", path.join(HERE, "../../../..")));
const out = path.resolve(need("out"));
const keyAt = path.resolve(need("key"));
const seed = arg("seed", randomBytes(16).toString("hex"));
if (!/^[0-9a-f]{32,}$/.test(seed)) fail("--seed is 32 or more hex digits");
const work = path.resolve(arg("work", fs.mkdtempSync(path.join(os.tmpdir(), "listen-bench-2-"))));
for (const p of [out, keyAt]) if (fs.existsSync(p)) fail(`${p} is there already: name a new one`);
for (const p of [out, keyAt, work]) if (p.startsWith(repo + path.sep)) fail(`${p} is in the checkout: name a folder outside it`);
if (keyAt.startsWith(out + path.sep) || work.startsWith(out + path.sep)) fail("the key and the work folder go outside the packs");
const base = path.join(work, "bench-1");
for (const p of ["pack", "key.json", "measures"]) if (fs.existsSync(path.join(base, p))) fail(`${path.join(base, p)} is there already: name a new work folder`);

// listen-bench-1's build: every render, every check, once. Its own seed is this one, so the same
// seed builds the same pairs in the same A and B order.
fs.mkdirSync(base, { recursive: true });
try {
  execFileSync(process.execPath, [
    path.join(HERE, "../listen-bench/build.mjs"), "--m2", m2, "--repo", repo, "--seed", seed, "--work", path.join(base, "work"),
    "--out", path.join(base, "pack"), "--key", path.join(base, "key.json"), "--measures", path.join(base, "measures"),
  ], { stdio: ["ignore", "pipe", "inherit"] });
} catch (e) {
  fail(`listen-bench-1's build failed (${e.status}): its words are above`);
}

const baseKeyBytes = fs.readFileSync(path.join(base, "key.json"));
const baseKey = JSON.parse(baseKeyBytes);
const git = (...a) => {
  try {
    return execFileSync("git", ["-C", repo, ...a], { encoding: "utf8" }).trim();
  } catch {
    return null;
  }
};
let projected;
try {
  projected = project({
    base: baseKey,
    baseKeySha: sha(baseKeyBytes),
    wav: (id, side) => fs.readFileSync(path.join(base, "pack", id, `${side}.wav`)),
    measures: (id) => JSON.parse(fs.readFileSync(path.join(base, "measures", `${id}.json`))),
    seed,
    built: { ...baseKey.built, revision: git("rev-parse", "HEAD"), clean: git("status", "--porcelain") === "", node: process.version },
  });
} catch (e) {
  fail(e.message);
}

for (const [arm, files] of Object.entries(projected.packs)) {
  for (const [rel, bytes] of files) {
    const to = path.join(out, arm, rel);
    fs.mkdirSync(path.dirname(to), { recursive: true });
    fs.writeFileSync(to, bytes);
  }
  // Read back: the pack on the disk is the one the key names.
  const written = files.filter(([rel]) => rel !== "answers-template.json").map(([rel]) => [rel, fs.readFileSync(path.join(out, arm, rel))]);
  if (packSha(written) !== projected.key.arms[arm].pack_sha256) fail(`${arm}: the pack on the disk isn't the one built`);
}
fs.writeFileSync(keyAt, JSON.stringify(projected.key, null, 2) + "\n");
const changes = projected.key.trials.filter((t) => t.category !== "no change");
console.log(`built ${projected.key.trials.length} pairs (${changes.length} changes) in three packs under ${out}`);
for (const [arm, a] of Object.entries(projected.key.arms)) console.log(`${arm.padEnd(8)} pack sha256 ${a.pack_sha256}`);
console.log(`key sha256 ${sha(fs.readFileSync(keyAt))} (${keyAt}: keep it, and ${work}, from every listener)`);
