#!/usr/bin/env node
// listen-bench-1's scorer (README.md): the frozen answers against the key, after the answers'
// hash was recorded. Class, part and direction are scored apart; A/B order is the key's. Failed
// deliveries and "unsure" are counted, never scored as wrong or right. Only the first answer for
// a trial counts.
//
//   node score.mjs --key <key.json> --answers <answers.json> [--key-sha256 <hex>] [--json]
//
// With --key-sha256, a key that isn't the one committed before listening is refused.

import { createHash } from "node:crypto";
import fs from "node:fs";

import { CLASSES, DIRECTIONS, PART_WORDS } from "./trials.mjs";

const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : undefined;
};
const fail = (why) => {
  console.error(`score.mjs: ${why}`);
  process.exit(1);
};
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

const keyBytes = fs.readFileSync(arg("key") ?? fail("--key is needed"));
const answerBytes = fs.readFileSync(arg("answers") ?? fail("--answers is needed"));
if (arg("key-sha256") && sha(keyBytes) !== arg("key-sha256")) fail(`the key's sha256 is ${sha(keyBytes)}, not the one committed`);
const key = JSON.parse(keyBytes);
const given = JSON.parse(answerBytes);

const norm = (s) => String(s ?? "").toLowerCase().replace(/[-_]/g, " ").replace(/hi hat/g, "hihat").trim();
const klass = (s) => {
  const w = norm(s);
  if (["none", "identical", "same", "nothing"].includes(w)) return "no change";
  return CLASSES.find((c) => w === c) ?? (w === "" ? null : `other: ${w}`);
};
const words = (text, list) => list.some((w) => norm(text).includes(w));

// The first answer for each trial.
const answers = new Map();
for (const a of given.answers ?? []) if (!answers.has(a.trial)) answers.set(a.trial, a);

const rows = key.trials.map((t) => {
  const a = answers.get(t.trial);
  const delivered = a?.delivered === true;
  const chosen = delivered ? klass(a.class) : null;
  const row = { trial: t.trial, fixture: t.fixture, category: t.category, difficulty: t.difficulty, delivered, chosen, confidence: a?.confidence ?? null };
  if (!delivered || chosen === "unsure" || chosen === null) return { ...row, outcome: !delivered ? "not delivered" : "abstained" };
  row.class_ok = chosen === t.category;
  if (t.category !== "no change") {
    // The part: by its words; "bass drum" is the kick's, not the bass's.
    const said = norm(a.sound).replace(/bass drum/g, "kick");
    row.part_ok = words(said, PART_WORDS[t.part]);
    const right = DIRECTIONS[t.direction_ab];
    const wrong = DIRECTIONS[right.opposite];
    const [r, w] = [words(a.direction, right.words), words(a.direction, wrong.words)];
    row.direction_ok = r && !w ? true : w && !r ? false : null;
  }
  return { ...row, outcome: row.class_ok ? "right class" : "wrong class", answer: { class: a.class, sound: a.sound, direction: a.direction, heard: a.heard } };
});

const count = (f) => rows.filter(f).length;
const categories = [...new Set(key.trials.map((t) => t.category))];
const byCategory = categories.map((c) => {
  const all = rows.filter((r) => r.category === c);
  const judged = all.filter((r) => r.class_ok !== undefined);
  return {
    category: c,
    trials: all.length,
    judged: judged.length,
    class_right: count((r) => r.category === c && r.class_ok),
    part_right: count((r) => r.category === c && r.part_ok),
    direction_right: count((r) => r.category === c && r.direction_ok === true),
    direction_unread: count((r) => r.category === c && r.class_ok !== undefined && r.direction_ok === null && c !== "no change"),
    abstained: count((r) => r.category === c && r.outcome === "abstained"),
    not_delivered: count((r) => r.category === c && r.outcome === "not delivered"),
  };
});
const changes = rows.filter((r) => r.category !== "no change" && r.class_ok !== undefined);
const controls = rows.filter((r) => r.category === "no change" && r.class_ok !== undefined);
const summary = {
  protocol: key.protocol,
  key_sha256: sha(keyBytes),
  answers_sha256: sha(answerBytes),
  listener: given.listener ?? null,
  built: key.built,
  seed: key.seed,
  class_right: `${changes.filter((r) => r.class_ok).length}/${changes.length} changes judged`,
  controls: { said_no_change: controls.filter((r) => r.class_ok).length, false_positives: controls.filter((r) => !r.class_ok).length, judged: controls.length },
  abstained: count((r) => r.outcome === "abstained"),
  not_delivered: count((r) => r.outcome === "not delivered"),
  by_category: byCategory,
  misses: rows.filter((r) => r.class_ok === false || r.part_ok === false || r.direction_ok === false),
  rows,
};

if (process.argv.includes("--json")) {
  console.log(JSON.stringify(summary, null, 2));
} else {
  const p = (s) => console.log(s);
  p(`# ${key.protocol}: scored`);
  p("");
  p(`- Key sha256 \`${summary.key_sha256}\`; answers sha256 \`${summary.answers_sha256}\`.`);
  p(`- Listener: ${JSON.stringify(summary.listener)}. Built at ${key.built.revision} with ${key.built.m2} on ${key.built.host}. Seed \`${key.seed}\`.`);
  p(`- Class right: ${summary.class_right}. Controls: ${summary.controls.said_no_change} said no change, ${summary.controls.false_positives} false positives, of ${summary.controls.judged} judged.`);
  p(`- Abstained (unsure or blank): ${summary.abstained}. Not delivered as audio: ${summary.not_delivered}.`);
  p("");
  p("| Category | Trials | Judged | Class right | Part right | Direction right | Direction unread | Abstained | Not delivered |");
  p("|---|---|---|---|---|---|---|---|---|");
  for (const c of byCategory) {
    p(`| ${c.category} | ${c.trials} | ${c.judged} | ${c.class_right} | ${c.category === "no change" ? "—" : c.part_right} | ${c.category === "no change" ? "—" : c.direction_right} | ${c.category === "no change" ? "—" : c.direction_unread} | ${c.abstained} | ${c.not_delivered} |`);
  }
  p("");
  p("Misses (a wrong class, part or direction):");
  p("");
  for (const m of summary.misses) {
    p(`- ${m.trial} (${m.fixture}, ${m.difficulty}): said ${JSON.stringify(m.answer)}, confidence ${m.confidence}; class ${m.class_ok ? "right" : "wrong"}, part ${m.part_ok ?? "—"}, direction ${m.direction_ok ?? "unread"}`);
  }
  p("");
  p("A small pilot: 24 pairs, one listener. It says what was identified from audio, not whether musicians prefer an edit.");
}
