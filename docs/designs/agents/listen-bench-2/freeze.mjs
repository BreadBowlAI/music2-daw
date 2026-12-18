#!/usr/bin/env node
// listen-bench-2's freeze (README.md): every arm's first answers, hashed before any key is opened
// or anything is scored. It needs no key: it checks each file as far as protocol.mjs can, and
// refuses one that can't be scored (another protocol or arm, no pack, a pair no pack has).
//
//   node freeze.mjs --audio <answers.json> --measures <answers.json> --combined <answers.json>
//                   --out <freeze.json>
//
// Commit the printed hashes, and the answers, before running score.mjs.

import fs from "node:fs";
import path from "node:path";

import { ARMS, check } from "./protocol.mjs";
import { sha } from "./project.mjs";

const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : undefined;
};
function fail(why) {
  console.error(`freeze.mjs: ${why}`);
  process.exit(1);
}

const out = path.resolve(arg("out") ?? fail("--out is needed: see the head of freeze.mjs"));
if (fs.existsSync(out)) fail(`${out} is there already: a freeze is made once`);
const frozen = { protocol: "listen-bench-2", frozen_at: new Date().toISOString(), answers: {} };
const refused = [];
for (const arm of Object.keys(ARMS)) {
  const at = path.resolve(arg(arm) ?? fail(`--${arm} is needed: every arm is frozen at once`));
  const bytes = fs.readFileSync(at);
  let given;
  try {
    given = JSON.parse(bytes);
  } catch (e) {
    refused.push(`${arm}: ${at} isn't JSON (${e.message})`);
    continue;
  }
  const { fatal, problems } = check(given);
  if (given.arm !== arm) fatal.push(`it says it is for the ${JSON.stringify(given.arm)} arm, given as --${arm}`);
  if (fatal.length) refused.push(...fatal.map((f) => `${arm}: ${f}`));
  frozen.answers[arm] = { file: path.relative(path.dirname(out), at), sha256: sha(bytes), pack_sha256: given.pack_sha256, problems };
}
if (refused.length) fail(`nothing was frozen:\n- ${refused.join("\n- ")}`);
fs.writeFileSync(out, JSON.stringify(frozen, null, 2) + "\n");
for (const [arm, a] of Object.entries(frozen.answers)) {
  console.log(`${arm.padEnd(8)} answers sha256 ${a.sha256}${a.problems.length ? ` (${a.problems.length} problems: see the freeze)` : ""}`);
}
console.log(`freeze   sha256 ${sha(fs.readFileSync(out))} (${out})`);
