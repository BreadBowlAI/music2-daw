#!/usr/bin/env node
// ci/ci-ok-test.mjs: the cases of ci/ci-ok.mjs, the one required check's verdict (PLAT-6): what it
// says for a pull request's light run, a pull request that touches CI, the merge queue's run, a
// push to main, a docs-only change, and a job that failed, was cancelled or was skipped when it
// shouldn't be; and that its --check-workflow finds a job left out of ci-ok's needs, a job a light
// run leaves out that runs on every pull request anyway, and a light run's job that asks for the
// whole tier. ci/pr.sh lint runs it ("ci-ok").
//
//   node --test ci/ci-ok-test.mjs
//
// In short: each case runs the real script with a made-up `needs` context and event, or a made-up
// workflow file. Node's own modules only.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SCRIPT = path.join(HERE, "ci-ok.mjs");

/** ci-ok.mjs on <needs> for <event>: its exit status and what it printed. */
function judge(needs, event) {
  const env = { ...process.env, NEEDS: JSON.stringify(needs) };
  delete env.EVENT;
  if (event !== undefined) env.EVENT = event;
  const r = spawnSync(process.execPath, [SCRIPT], { env, encoding: "utf8" });
  return { status: r.status, out: r.stdout + r.stderr };
}

/** A needs context: changes' outputs, then each other job's result (success unless named). */
function needs(outputs, results = {}) {
  const jobs = { changes: { result: "success", outputs: { docs_only: "false", deps: "false", ...outputs } } };
  for (const job of ["quick", "clippy", "rust-build", "rust", "suites"]) jobs[job] = { result: results[job] ?? "success", outputs: {} };
  if (results.changes) jobs.changes.result = results.changes;
  return jobs;
}
const LEFT_OUT = { "rust-build": "skipped", rust: "skipped", suites: "skipped" };
const ALL_SKIPPED = { quick: "skipped", clippy: "skipped", ...LEFT_OUT };

function passes(name, ctx, event, words) {
  test(name, () => {
    const r = judge(ctx, event);
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /ci-ok: PASS/);
    if (words) assert.match(r.out, words);
  });
}
function fails(name, ctx, event, words) {
  test(name, () => {
    const r = judge(ctx, event);
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /ci-ok: FAIL/);
    assert.match(r.out, words);
  });
}

passes("a pull request's light run: quick and clippy passed, the rest left out", needs({ full: "false" }, LEFT_OUT), "pull_request", /rust: skipped: a pull request's light run/);
fails("a light run whose quick failed", needs({ full: "false" }, { ...LEFT_OUT, quick: "failure" }), "pull_request", /FAIL {2}quick: failure/);
fails("a light run whose clippy was skipped", needs({ full: "false" }, { ...LEFT_OUT, clippy: "skipped" }), "pull_request", /FAIL {2}clippy: skipped, but a light run runs it/);
passes("a pull request that touches CI: the whole tier, every job passed", needs({ full: "true" }), "pull_request");
fails("a pull request that touches CI, its Rust tests skipped", needs({ full: "true" }, { rust: "skipped" }), "pull_request", /FAIL {2}rust: skipped, but this run is the whole tier/);
fails("a pull request whose changes said nothing of full: the whole tier, nothing skipped", needs({}, LEFT_OUT), "pull_request", /FAIL {2}rust-build: skipped/);
passes("the merge queue's run: every job passed", needs({ full: "true" }), "merge_group");
fails("the merge queue's run, a job skipped", needs({ full: "true" }, { suites: "skipped" }), "merge_group", /FAIL {2}suites: skipped/);
fails("the merge queue's run that changes called light: still nothing skipped", needs({ full: "false" }, LEFT_OUT), "merge_group", /FAIL {2}rust: skipped, but only a pull request's run is light/);
fails("a light run with no event named: nothing skipped", needs({ full: "false" }, LEFT_OUT), undefined, /FAIL {2}rust: skipped/);
passes("a push to main: every job passed", needs({ full: "true" }), "push");
fails("a push to main, a Rust part failed", needs({ full: "true" }, { rust: "failure" }), "push", /FAIL {2}rust: failure/);
passes("a run by hand: every job passed", needs({ full: "true" }), "workflow_dispatch");
passes("a docs-only pull request: only changes ran", needs({ docs_only: "true", full: "false" }, ALL_SKIPPED), "pull_request", /documentation only/);
passes("a docs-only change in the merge queue: only changes ran", needs({ docs_only: "true", full: "true" }, ALL_SKIPPED), "merge_group", /documentation only/);
fails("changes failed", needs({ full: "true" }, { changes: "failure" }), "merge_group", /FAIL {2}changes: the change couldn't be judged/);
fails("changes failed on a pull request: no job may be skipped", needs({ docs_only: "true", full: "false" }, { changes: "failure", ...LEFT_OUT }), "pull_request", /FAIL {2}rust: skipped/);
fails("a cancelled job", needs({ full: "true" }, { suites: "cancelled" }), "merge_group", /FAIL {2}suites: cancelled/);
fails("no needs context", null, "pull_request", /can't judge/);

/** --check-workflow on a made-up ci.yml: its exit status and what it printed. */
function checkWorkflow(yml) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "m2-ci-ok-test-"));
  const file = path.join(dir, "ci.yml");
  fs.writeFileSync(file, yml);
  const r = spawnSync(process.execPath, [SCRIPT, "--check-workflow", file], { encoding: "utf8" });
  fs.rmSync(dir, { recursive: true, force: true });
  return { status: r.status, out: r.stdout + r.stderr };
}
const FULL = "    if: needs.changes.outputs.docs_only != 'true' && needs.changes.outputs.full == 'true'\n";
const LIGHT = "    if: needs.changes.outputs.docs_only != 'true'\n";
/** A workflow with these jobs (name: its if: line), and ci-ok needing <needs>. */
function workflow(jobs, needs) {
  let y = "name: CI\non: [pull_request]\njobs:\n  changes:\n    runs-on: ubuntu-24.04\n";
  for (const [job, cond] of Object.entries(jobs)) y += `  ${job}:\n    needs: changes\n${cond}    runs-on: ubuntu-24.04\n`;
  return `${y}  ci-ok:\n    if: always()\n    needs: [${needs.join(", ")}]\n    runs-on: ubuntu-24.04\n`;
}
const GOOD = { quick: LIGHT, clippy: LIGHT, "rust-build": FULL, rust: FULL, suites: FULL };
const ALL = ["changes", ...Object.keys(GOOD)];

test("--check-workflow: the repo's own ci.yml", () => {
  const r = spawnSync(process.execPath, [SCRIPT, "--check-workflow"], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout, /ci-ok's needs: ok/);
});
test("--check-workflow: a made-up workflow that is right", () => {
  const r = checkWorkflow(workflow(GOOD, ALL));
  assert.equal(r.status, 0, r.out);
});
test("--check-workflow: a job left out of ci-ok's needs", () => {
  const r = checkWorkflow(workflow(GOOD, ALL.filter((j) => j !== "suites")));
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /ci-ok doesn't need suites/);
});
test("--check-workflow: a job a light run leaves out, but with no ask for the whole tier", () => {
  const r = checkWorkflow(workflow({ ...GOOD, rust: LIGHT }, ALL));
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /rust runs on every pull request/);
});
test("--check-workflow: a new job with no if: at all", () => {
  const r = checkWorkflow(workflow({ ...GOOD, renders: "" }, [...ALL, "renders"]));
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /renders runs on every pull request/);
});
test("--check-workflow: a light run's job that asks for the whole tier", () => {
  const r = checkWorkflow(workflow({ ...GOOD, clippy: FULL }, ALL));
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /clippy is a light run's job/);
});
