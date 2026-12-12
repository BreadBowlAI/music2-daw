#!/usr/bin/env node
// ci/ci-ok.mjs: the verdict of the "ci-ok" job, the one check a pull request must pass (the merge
// queue's ruleset requires it alone, so adding or renaming a job never needs a settings change).
//
//   NEEDS='<the needs context as JSON>' EVENT=<github.event_name> node ci/ci-ok.mjs
//
// In short: it reads what every job before it did (GitHub's `needs` context, given by the
// workflow as toJSON(needs)) and the event the run is for, and passes only when the "changes" job
// succeeded and then either
//   - the change is documentation only (changes said docs_only=true), and every other job was
//     skipped by that rule or succeeded; or
//   - the run is a pull request's light one (EVENT is pull_request, and changes said full=false):
//     the light run's own jobs (LIGHT: quick, clippy) succeeded, and every other job was skipped
//     or succeeded (the merge queue runs them, PLAT-6); or
//   - every other job succeeded: the whole tier, as the merge queue, a push to main and a run by
//     hand always are, and a pull request that touches CI.
// A failed or cancelled job fails it; so does a job skipped for any other reason. Prints one line
// per job, then the verdict. Exit 0 or 1.
//
//   node ci/ci-ok.mjs --check-workflow [<ci.yml>]
//
// checks instead that ci-ok's `needs:` in .github/workflows/ci.yml (or the file named) names every
// other job of it, so a new job can't be left out of the verdict; and that the jobs a light run
// leaves out are exactly those whose `if:` asks for the whole tier (needs.changes.outputs.full ==
// 'true'), so this script and the workflow agree on what a light run skips. ci/pr.sh lint runs it;
// ci/ci-ok-test.mjs holds the cases of both.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** The jobs a pull request's light run runs, besides changes; the rest it leaves out. */
const LIGHT = ["quick", "clippy"];
/** What a job's `if:` says when it runs only in the whole tier. */
const FULL = "needs.changes.outputs.full == 'true'";

if (process.argv[2] === "--check-workflow") {
  const file = process.argv[3] ?? path.join(path.dirname(fileURLToPath(import.meta.url)), "../.github/workflows/ci.yml");
  const lines = fs.readFileSync(file, "utf8").split("\n");
  const start = lines.findIndex((l) => /^jobs:\s*$/.test(l));
  const jobs = [];
  const conds = {};
  let needs = null;
  let current = null;
  for (const l of lines.slice(start + 1)) {
    const job = /^  ([A-Za-z0-9_-]+):\s*$/.exec(l);
    if (job) current = job[1], jobs.push(current), conds[current] = "";
    const n = /^    needs:\s*\[(.*)\]\s*$/.exec(l);
    if (n && current === "ci-ok") needs = n[1].split(",").map((x) => x.trim()).filter(Boolean);
    const c = /^    if:\s*(.*)$/.exec(l);
    if (c && current) conds[current] = c[1];
  }
  const want = jobs.filter((j) => j !== "ci-ok");
  if (start < 0 || !jobs.includes("ci-ok") || !needs) {
    console.log(`FAIL  ${file} has no ci-ok job with needs: [...] on one line`);
    process.exit(1);
  }
  const bad = [];
  for (const j of want.filter((j) => !needs.includes(j))) bad.push(`ci-ok doesn't need ${j}: its result would be left out`);
  for (const j of needs.filter((j) => !want.includes(j))) bad.push(`ci-ok needs ${j}, which isn't a job`);
  for (const j of want.filter((j) => j !== "changes")) {
    const full = conds[j].includes(FULL);
    if (LIGHT.includes(j) && full) bad.push(`${j} is a light run's job (ci/ci-ok.mjs's LIGHT), but its if: asks for the whole tier (${FULL}): ci-ok would fail every light run`);
    if (!LIGHT.includes(j) && !full) bad.push(`${j} runs on every pull request, but ci-ok lets a light run leave it out: give its if: ${FULL}, or add it to ci/ci-ok.mjs's LIGHT`);
  }
  for (const b of bad) console.log(`FAIL  ${b}`);
  console.log(bad.length ? "ci-ok's needs: FAIL" : `ci-ok's needs: ok (${want.join(", ")}; a light run: changes, ${LIGHT.join(", ")})`);
  process.exit(bad.length ? 1 : 0);
}

let needs = null;
try {
  needs = JSON.parse(process.env.NEEDS ?? "null");
} catch {}
if (!needs || typeof needs !== "object" || !needs.changes) {
  console.log("FAIL  no needs context, or no changes job in it: ci-ok can't judge");
  console.log("ci-ok: FAIL");
  process.exit(1);
}
const event = process.env.EVENT ?? "";
const judged = needs.changes.result === "success";
const docsOnly = judged && needs.changes.outputs?.docs_only === "true";
// Light only when both say so: the event (a pull request) and changes (full=false, exactly).
const light = judged && event === "pull_request" && needs.changes.outputs?.full === "false";
let ok = true;
for (const [job, { result }] of Object.entries(needs)) {
  let fine;
  let why;
  if (job === "changes") {
    fine = judged;
    why = !fine ? "the change couldn't be judged" : docsOnly ? "the change is documentation only" : light ? "a pull request's light run (changes, quick, clippy): the merge queue runs the rest" : "this run is the whole tier";
  } else if (result === "success") {
    fine = true;
    why = "passed";
  } else if (result === "skipped" && docsOnly) {
    fine = true;
    why = "skipped: documentation only (ci/docs-only.sh)";
  } else if (result === "skipped" && light && !LIGHT.includes(job)) {
    fine = true;
    why = "skipped: a pull request's light run (the merge queue runs it)";
  } else if (result === "skipped") {
    fine = false;
    if (light) why = "skipped, but a light run runs it";
    else if (judged && event !== "pull_request" && needs.changes.outputs?.full === "false") why = `skipped, but only a pull request's run is light (this is ${event || "no event"})`;
    else if (judged) why = "skipped, but this run is the whole tier";
    else why = "skipped";
  } else {
    fine = false;
    why = result;
  }
  ok &&= fine;
  console.log(`${fine ? "ok  " : "FAIL"}  ${job}: ${why}`);
}
console.log(ok ? "ci-ok: PASS" : "ci-ok: FAIL");
process.exit(ok ? 0 : 1);
