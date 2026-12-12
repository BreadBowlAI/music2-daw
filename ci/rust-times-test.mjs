#!/usr/bin/env node
// ci/rust-times-test.mjs: the cases of ci/rust-times.mjs, which makes ci/rust-times.txt from
// cargo-nextest's JUnit reports (PLAT-6: CI's Rust parts are split by these times). ci/pr.sh lint
// runs it ("rust times").
//
//   node --test ci/rust-times-test.mjs
//
// In short: made-up reports in a scratch folder: a test of 5 s or more gets its own line, sorted;
// the rest count as one default, their mean; a test in two reports keeps its longest time; a name
// the split can't ask nextest for, a report with no test cases and no --from each fail. Node's own
// modules only.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const SCRIPT = path.join(path.dirname(fileURLToPath(import.meta.url)), "rust-times.mjs");

/** A JUnit report as nextest writes one, of these [binary id, test name, seconds]. */
function report(cases) {
  const tc = cases.map(([b, n, t]) => `    <testcase name="${n}" classname="${b}" timestamp="2026-12-12T00:00:00Z" time="${t}">\n    </testcase>`);
  return `<?xml version="1.0" encoding="UTF-8"?>\n<testsuites name="nextest-run">\n  <testsuite name="x" tests="${cases.length}">\n${tc.join("\n")}\n  </testsuite>\n</testsuites>\n`;
}
/** rust-times.mjs on these reports: its exit status, its output, and what it said on stderr. */
function times(reports, from = "made-up reports") {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "m2-rust-times-test-"));
  const files = reports.map((r, i) => {
    const f = path.join(dir, `junit-${i}.xml`);
    fs.writeFileSync(f, r);
    return f;
  });
  const args = from === null ? files : ["--from", from, ...files];
  const r = spawnSync(process.execPath, [SCRIPT, ...args], { encoding: "utf8" });
  fs.rmSync(dir, { recursive: true, force: true });
  return { status: r.status, out: r.stdout, err: r.stderr };
}
const data = (out) => out.split("\n").filter((l) => l && !l.startsWith("#"));

test("a test of 5 s or more gets a line, sorted; the rest one default, their mean", () => {
  const r = times([report([["m2-b", "tests::slow", 12.34], ["m2-a", "tests::five", 5], ["m2-a", "tests::quick", 0.2], ["m2-b", "tests::four", 4.6]])]);
  assert.equal(r.status, 0, r.err);
  assert.deepEqual(data(r.out), ["default 2.400", "m2-a tests::five 5.0", "m2-b tests::slow 12.3"]);
  assert.match(r.out, /^# Measured: made-up reports\. 4 tests, 22 s in all; 2 took 5 s or more\.$/m);
});
test("a test in two reports keeps its longest time", () => {
  const r = times([report([["m2-a", "tests::t", 3]]), report([["m2-a", "tests::t", 6], ["m2-a", "tests::u", 1]])]);
  assert.equal(r.status, 0, r.err);
  assert.deepEqual(data(r.out), ["default 1.000", "m2-a tests::t 6.0"]);
});
test("a name the split can't ask nextest for fails", () => {
  const r = times([report([["m2-a", "tests::a(b)", 1]])]);
  assert.equal(r.status, 1);
  assert.match(r.err, /can't split on/);
});
test("a report with no test cases fails", () => {
  const r = times(['<?xml version="1.0"?>\n<testsuites/>\n']);
  assert.equal(r.status, 1);
  assert.match(r.err, /no test cases/);
});
test("no --from fails", () => {
  const r = times([report([["m2-a", "tests::t", 1]])], null);
  assert.equal(r.status, 2);
  assert.match(r.err, /usage/);
});
test("the repo's own ci/rust-times.txt reads as the split reads it", () => {
  const lines = data(fs.readFileSync(path.join(path.dirname(SCRIPT), "rust-times.txt"), "utf8"));
  assert.match(lines[0], /^default \d+(\.\d+)?$/);
  for (const l of lines.slice(1)) assert.match(l, /^[^\s(),\\]+ [^\s(),\\]+ \d+(\.\d+)?$/, l);
});
