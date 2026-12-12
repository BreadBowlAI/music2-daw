#!/usr/bin/env node
// ci/rust-times.mjs: makes ci/rust-times.txt, each Rust test's time, from cargo-nextest's JUnit
// reports, for ci/pr.sh rust to split the PR tier's tests into parts of about the same time.
//
//   node ci/rust-times.mjs [--from <words>] <junit.xml>... > ci/rust-times.txt
//
// In short: every test case of the reports, by its nextest binary id (the report's classname) and
// name; a test in more than one report keeps its longest time. A test that took MIN seconds or
// more gets a line of its own; every other test counts as the file's "default", their mean, so
// the file stays short and a new test is counted about right. --from says where the times were
// measured, for the file's header. CI's rust parts each keep their report, passed or not, as the
// artifact junit-rust-<n> (.github/workflows/ci.yml): download all of one run's, then run this on
// them. Node's own modules only.

import fs from "node:fs";

const MIN = 5;
const args = process.argv.slice(2);
let from = "";
if (args[0] === "--from") {
  from = args[1] ?? "";
  args.splice(0, 2);
}
if (!args.length || !from) {
  console.error("usage: node ci/rust-times.mjs --from <where they were measured> <junit.xml>... > ci/rust-times.txt");
  process.exit(2);
}

const times = new Map();
for (const file of args) {
  const xml = fs.readFileSync(file, "utf8");
  let n = 0;
  for (const m of xml.matchAll(/<testcase\s([^>]*?)\/?>/g)) {
    const a = {};
    for (const x of m[1].matchAll(/(\w+)="([^"]*)"/g)) a[x[1]] = x[2];
    const t = Number(a.time);
    if (!a.classname || !a.name || !Number.isFinite(t)) continue;
    // Names are Rust paths; the split names each test in a nextest filterset, which takes neither
    // spaces nor these.
    if (/[\s(),\\]/.test(a.classname + a.name)) {
      console.error(`${file}: ${a.classname} ${a.name}: a name ci/pr.sh can't split on`);
      process.exit(1);
    }
    const key = `${a.classname} ${a.name}`;
    times.set(key, Math.max(times.get(key) ?? 0, t));
    n++;
  }
  if (!n) {
    console.error(`${file}: no test cases in it (is it nextest's JUnit report?)`);
    process.exit(1);
  }
}

const long = [...times].filter(([, t]) => t >= MIN).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
const short = [...times].filter(([, t]) => t < MIN);
const mean = short.length ? short.reduce((s, [, t]) => s + t, 0) / short.length : 0.1;
const total = [...times.values()].reduce((s, t) => s + t, 0);
const out = [
  "# ci/rust-times.txt: how long each Rust test of the PR tier takes, for ci/pr.sh rust to split the",
  "# tests into parts of about the same time (CI's rust job runs them in parts, PLAT-6).",
  "#",
  `# In short: one line a test that took ${MIN} s or more, "<nextest binary id> <test name> <seconds>";`,
  '# "default <seconds>" is what every other test counts as (their mean). A test missing here, or',
  "# with a time grown stale, only makes the parts less even: each test still runs in exactly one",
  "# part. Made by ci/rust-times.mjs from cargo-nextest's JUnit reports, never by hand: when the",
  "# parts drift apart (their rows in a run's \"time split\" say each one's estimate), make it again",
  "# from a run's junit-rust-<n> artifacts.",
  `# Measured: ${from}. ${times.size} tests, ${total.toFixed(0)} s in all; ${long.length} took ${MIN} s or more.`,
  `default ${mean.toFixed(3)}`,
  ...long.map(([k, t]) => `${k} ${t.toFixed(1)}`),
];
process.stdout.write(`${out.join("\n")}\n`);
