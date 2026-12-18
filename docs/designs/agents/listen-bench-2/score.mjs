#!/usr/bin/env node
// listen-bench-2's scorer (README.md): every arm's frozen answers against the key, by the hidden
// pair each arm's id stands for. The primary measure, declared before any listening, is the right
// change class out of the 18 changes. Then: the controls' false positives out of 6, detection,
// the part, the direction, all three, each category, abstentions and missing deliveries, each over
// all the pairs and over those judged; and each pair of arms compared pair by pair.
//
//   node score.mjs --key <key.json> --key-sha256 <hex> --freeze <freeze.json>
//                  --freeze-sha256 <hex> [--json]
//
// The two hashes are the ones committed: the key's before anyone judged, the freeze's before this
// runs. A key, a freeze or an answers file that isn't the one committed is refused, and so are
// answers for another pack.

import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { ARMS, CLASSES, DIRECTIONS, PARTS, check } from "./protocol.mjs";
import { sha } from "./project.mjs";

/** How a pair was answered: judged, abstained ("unsure"), unread (a class not in the list), blank or missing, or not delivered. */
function status(a) {
  if (!a || a.delivered === null || a.delivered === undefined) return "missing";
  if (a.delivered !== true) return "not delivered";
  if (a.class === "unsure") return "abstained";
  return CLASSES.includes(a.class) ? "judged" : "unread";
}

/** One arm's rows, one for each pair, by the key. */
function rows(key, arm, given) {
  const { fatal, problems, first } = check(given);
  if (given.arm !== arm) fatal.push(`its arm is ${JSON.stringify(given.arm)}`);
  if (given.pack_sha256 !== key.arms[arm]?.pack_sha256) fatal.push(`it answers pack ${given.pack_sha256}, not this key's ${key.arms[arm]?.pack_sha256}`);
  if (fatal.length) throw new Error(`${arm}: ${fatal.join("; ")}`);
  const truth = new Map(key.trials.map((t) => [t.hidden, t]));
  const out = Object.entries(key.arms[arm].crosswalk).map(([id, hidden]) => {
    const t = truth.get(hidden);
    const a = first.get(id);
    const row = { id, hidden, fixture: t.fixture, category: t.category, difficulty: t.difficulty, status: status(a) };
    if (a) row.answer = { class: a.class, part: a.part, direction: a.direction, observed: a.observed, confidence: a.confidence };
    if (row.status !== "judged") return row;
    row.class_ok = a.class === t.category;
    if (t.category === "no change") {
      row.false_positive = a.class !== "no change";
      return row;
    }
    row.detected = a.class !== "no change";
    // A choice not in the list is unread (null), never matched by its words.
    row.part_ok = PARTS.includes(a.part) ? a.part === t.part : null;
    row.direction_ok = DIRECTIONS.includes(a.direction) ? a.direction === t.direction : null;
    row.all_ok = row.class_ok && row.part_ok === true && row.direction_ok === true;
    if (t.masker && a.part === t.masker) row.named_masker = true;
    return row;
  });
  return { rows: out, problems };
}

const tally = (rs) => {
  const n = (f) => rs.filter(f).length;
  return {
    total: rs.length,
    judged: n((r) => r.status === "judged"),
    abstained: n((r) => r.status === "abstained"),
    not_delivered: n((r) => r.status === "not delivered"),
    missing: n((r) => r.status === "missing"),
    unread: n((r) => r.status === "unread"),
  };
};

function summary(rs) {
  const changes = rs.filter((r) => r.category !== "no change");
  const controls = rs.filter((r) => r.category === "no change");
  const n = (list, f) => list.filter(f).length;
  const edits = (list) => ({
    ...tally(list),
    class_right: n(list, (r) => r.class_ok),
    detected: n(list, (r) => r.detected),
    part_right: n(list, (r) => r.part_ok === true),
    direction_right: n(list, (r) => r.direction_ok === true),
    all_three: n(list, (r) => r.all_ok),
    part_unread: n(list, (r) => r.part_ok === null),
    direction_unread: n(list, (r) => r.direction_ok === null),
    named_masker: n(list, (r) => r.named_masker),
  });
  const categories = [...new Set(changes.map((r) => r.category))];
  return {
    changes: edits(changes),
    controls: { ...tally(controls), said_no_change: n(controls, (r) => r.class_ok), false_positives: n(controls, (r) => r.false_positive) },
    by_category: Object.fromEntries(categories.map((c) => [c, edits(changes.filter((r) => r.category === c))])),
  };
}

/** Two arms, pair by pair: which got it right where the other didn't. A pair either didn't answer (missing, not delivered, unread) is apart, unavailable. */
function paired(key, x, y, rx, ry, right) {
  const byHidden = (rs) => new Map(rs.map((r) => [r.hidden, r]));
  const [hx, hy] = [byHidden(rx), byHidden(ry)];
  const out = { arms: [x, y], [`${x}_only`]: [], [`${y}_only`]: [], both_right: 0, both_wrong: 0, unavailable: [] };
  for (const t of key.trials.filter((t) => right.applies(t))) {
    const [a, b] = [hx.get(t.hidden), hy.get(t.hidden)];
    const usable = (r) => r.status === "judged" || r.status === "abstained";
    if (!usable(a) || !usable(b)) {
      out.unavailable.push({ hidden: t.hidden, fixture: t.fixture, [x]: a.status, [y]: b.status });
      continue;
    }
    const [ra, rb] = [right.ok(a), right.ok(b)];
    const said = { hidden: t.hidden, fixture: t.fixture, [x]: a.answer.class, [y]: b.answer.class };
    if (ra && rb) out.both_right++;
    else if (!ra && !rb) out.both_wrong++;
    else out[ra ? `${x}_only` : `${y}_only`].push(said);
  }
  out.comparable = out.both_right + out.both_wrong + out[`${x}_only`].length + out[`${y}_only`].length;
  return out;
}

/** The whole score: `given` maps each arm to its answers (parsed). */
export function score(key, given) {
  const arms = {};
  for (const [arm, answers] of Object.entries(given)) {
    if (!ARMS[arm]) throw new Error(`${arm} is no arm`);
    const { rows: rs, problems } = rows(key, arm, answers);
    arms[arm] = { listener: answers.listener ?? null, problems, ...summary(rs), rows: rs };
  }
  const change = { applies: (t) => t.category !== "no change", ok: (r) => r.class_ok === true };
  const control = { applies: (t) => t.category === "no change", ok: (r) => r.class_ok === true };
  const pairs = [["combined", "audio"], ["combined", "measures"], ["audio", "measures"]].filter(([x, y]) => arms[x] && arms[y]);
  return {
    protocol: key.protocol,
    arms,
    paired: {
      changes: pairs.map(([x, y]) => paired(key, x, y, arms[x].rows, arms[y].rows, change)),
      controls: pairs.map(([x, y]) => paired(key, x, y, arms[x].rows, arms[y].rows, control)),
    },
  };
}

/** The score in words, as Markdown. */
export function words(s, hashes) {
  const lines = [];
  const p = (l = "") => lines.push(l);
  const both = (c) => `${c.class_right}/${c.total} (${c.class_right}/${c.judged} judged)`;
  p(`# ${s.protocol}: scored`);
  p();
  for (const [k, v] of Object.entries(hashes)) p(`- ${k}: \`${v}\``);
  p();
  p("| Arm | Right class (of 18 changes) | Detected | Part | Direction | All three | Controls said no change | False positives (of 6) | Abstained | Not delivered | Missing or blank | Unread |");
  p("|---|---|---|---|---|---|---|---|---|---|---|---|");
  for (const [arm, a] of Object.entries(s.arms)) {
    const c = a.changes;
    const k = a.controls;
    p(`| ${arm} | ${both(c)} | ${c.detected}/${c.total} | ${c.part_right}/${c.total} | ${c.direction_right}/${c.total} | ${c.all_three}/${c.total} | ${k.said_no_change}/${k.total} | ${k.false_positives}/${k.total} | ${c.abstained + k.abstained} | ${c.not_delivered + k.not_delivered} | ${c.missing + k.missing} | ${c.unread + k.unread} |`);
  }
  p();
  p("Right class by category (of 3 each):");
  p();
  const cats = Object.keys(Object.values(s.arms)[0]?.by_category ?? {});
  p(`| Category | ${Object.keys(s.arms).join(" | ")} |`);
  p(`|---|${Object.keys(s.arms).map(() => "---").join("|")}|`);
  for (const c of cats) p(`| ${c} | ${Object.values(s.arms).map((a) => `${a.by_category[c].class_right}/${a.by_category[c].total}`).join(" | ")} |`);
  p();
  for (const [what, list] of Object.entries(s.paired)) {
    p(`Pair by pair, ${what === "changes" ? "the right class of the 18 changes" : "\"no change\" for the 6 controls"}:`);
    p();
    for (const q of list) {
      const [x, y] = q.arms;
      p(`- ${x} against ${y}: ${q.comparable} comparable; ${q[`${x}_only`].length} right in ${x} only, ${q[`${y}_only`].length} in ${y} only, ${q.both_right} right in both, ${q.both_wrong} wrong in both; ${q.unavailable.length} unavailable.`);
      for (const d of [...q[`${x}_only`], ...q[`${y}_only`]]) p(`  - ${d.fixture}: ${x} said ${d[x]}, ${y} said ${d[y]}`);
    }
    p();
  }
  for (const [arm, a] of Object.entries(s.arms)) if (a.problems.length) p(`${arm}'s answers: ${a.problems.join("; ")}.`);
  p();
  p("A pilot: 18 changes and 6 controls, one listener for each arm. It says what each kind of evidence let that listener identify, not how often it would, and nothing about which edit a musician prefers.");
  return lines.join("\n");
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const arg = (name) => {
    const i = process.argv.indexOf(`--${name}`);
    return i > 0 ? process.argv[i + 1] : undefined;
  };
  const fail = (why) => {
    console.error(`score.mjs: ${why}`);
    process.exit(1);
  };
  const need = (name) => arg(name) ?? fail(`--${name} is needed: see the head of score.mjs`);
  const keyBytes = fs.readFileSync(need("key"));
  const freezeAt = path.resolve(need("freeze"));
  const freezeBytes = fs.readFileSync(freezeAt);
  if (sha(keyBytes) !== need("key-sha256")) fail(`the key's sha256 is ${sha(keyBytes)}, not the one committed`);
  if (sha(freezeBytes) !== need("freeze-sha256")) fail(`the freeze's sha256 is ${sha(freezeBytes)}, not the one committed`);
  const freeze = JSON.parse(freezeBytes);
  const given = {};
  const hashes = { key: sha(keyBytes), freeze: sha(freezeBytes) };
  for (const [arm, f] of Object.entries(freeze.answers ?? {})) {
    const bytes = fs.readFileSync(path.resolve(path.dirname(freezeAt), f.file));
    if (sha(bytes) !== f.sha256) fail(`${arm}'s answers' sha256 is ${sha(bytes)}, not the frozen ${f.sha256}`);
    given[arm] = JSON.parse(bytes);
    hashes[`${arm} answers`] = f.sha256;
  }
  let s;
  try {
    s = score(JSON.parse(keyBytes), given);
  } catch (e) {
    fail(e.message);
  }
  console.log(process.argv.includes("--json") ? JSON.stringify({ hashes, ...s }, null, 2) : words(s, hashes));
}
