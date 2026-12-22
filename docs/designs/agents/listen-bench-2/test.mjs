// listen-bench-2's tooling, tested without music2 and without anyone listening: a made-up build of
// 24 pairs, projected into three packs, and made-up answers scored. None of this is a judgment.
//
//   node --test docs/designs/agents/listen-bench-2/test.mjs

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { ARMS, FROM_BENCH_1, IDS, blankAnswers, check } from "./protocol.mjs";
import { packSha, project, readings, sha } from "./project.mjs";
import { score } from "./score.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SEED = "0123456789abcdef0123456789abcdef";

/** A made-up listen-bench-1 build: 18 changes (3 of each class) and 6 controls, with secrets in its measures that no pack may hold. */
function base() {
  const kinds = [
    ["timing", "clap", "later"], ["pitch", "hook", "up"], ["balance", "hook", "quieter"],
    ["distortion", "bass", "more"], ["masking", "hats", "more masked"], ["arrangement", "hook", "removed"],
  ];
  const trials = [];
  for (const [category, part, forward] of kinds) {
    for (let i = 1; i <= 3; i++) trials.push({ category, part, forward, fixture: `${category}-${i}`, masker: category === "masking" ? "chords" : undefined });
  }
  for (let i = 1; i <= 6; i++) trials.push({ category: "no change", part: null, forward: null, fixture: `control-${i}` });
  const opposite = { later: "earlier", up: "down", quieter: "louder", more: "less", "more masked": "less masked", removed: "added" };
  const key = {
    protocol: "listen-bench-1", seed: "secret-base-seed", pack_sha256: "f".repeat(64), built: { revision: "abc" },
    trials: trials.map((t, i) => {
      const flipped = i % 2 === 1;
      return {
        trial: IDS[i], fixture: t.fixture, category: t.category, difficulty: i % 3 ? "subtle" : "obvious", passage: "starter-5-6",
        part: t.part, masker: t.masker ?? null, a: flipped ? "edited" : "original",
        direction_ab: t.forward && (flipped ? opposite[t.forward] : t.forward), checks: { secret_note: t.fixture },
      };
    }),
  };
  const level = (lufs) => ({
    lufs, lufs_short_max: lufs + 1, true_peak: -1, peak: -1.2, rms: -12, crest: 10, clipped: 0, non_finite: 0, silent: false,
    bands: { 1000: -20, "31.5": -40, 63: -30 }, stereo: { correlation: 0.9, width: 0.2, lows_mono: true, origin: "/secret/a" },
    path: "/secret/song",
  });
  const side = (id, which) => {
    const k = key.trials[IDS.indexOf(id)];
    const moved = k.category === "no change" || which === "A" ? 0 : 1;
    return {
      seconds: [8.276, 12.414], song: "/secret/song", wav: { path: `/secret/${k.fixture}.wav` },
      mix: level(-14 - moved), before_master: level(-15),
      tracks: {
        hook: { channel: "hook", label: `Hook ${k.fixture}`, own: level(-20), heard: level(-18 - moved) },
        hats: { channel: "hats", label: "Hats", own: { ...level(-30), lufs: null }, heard: level(-31) },
      },
      masking: [{ tracks: ["hats", "hook"], hz: 4000, share: 0.1, db: [-30, -25], note: k.fixture }],
    };
  };
  const wav = (id, s) => {
    const k = key.trials[IDS.indexOf(id)];
    return Buffer.from(`RIFF-made-up ${k.category === "no change" ? `${id} same` : `${id} ${s}`}`);
  };
  return { base: key, baseKeySha: "e".repeat(64), wav, measures: (id) => ({ trial: id, A: side(id, "A"), B: side(id, "B") }), built: { revision: "abc" } };
}

const build = (seed = SEED) => project({ ...base(), seed });
const file = (packs, arm, rel) => packs[arm].find(([p]) => p === rel)?.[1];

test("the same seed builds the same packs and key; another orders them anew", () => {
  const [one, two, other] = [build(), build(), build("fedcba9876543210fedcba9876543210")];
  assert.deepEqual(two.key, one.key);
  for (const arm of Object.keys(ARMS)) {
    assert.deepEqual(two.packs[arm].map(([p, b]) => [p, sha(b)]), one.packs[arm].map(([p, b]) => [p, sha(b)]));
    assert.notDeepEqual(other.key.arms[arm].crosswalk, one.key.arms[arm].crosswalk, arm);
  }
});

test("each arm has its own order, and every pair once", () => {
  const { key } = build();
  const orders = Object.values(key.arms).map((a) => Object.values(a.crosswalk));
  for (const o of orders) assert.deepEqual([...o].sort(), IDS);
  assert.ok(new Set(orders.map((o) => o.join())).size === 3, "three orders");
});

test("every arm's ids lead back to the same pair, A and B the same way round, with the same bytes", () => {
  const b = base();
  const { packs, key } = build();
  const truth = new Map(key.trials.map((t) => [t.hidden, t]));
  const payloads = {};
  for (const [arm, holds] of Object.entries(ARMS)) {
    for (const [id, hidden] of Object.entries(key.arms[arm].crosswalk)) {
      const t = truth.get(hidden);
      if (holds.wav) {
        assert.deepEqual([file(packs, arm, `${id}/A.wav`), file(packs, arm, `${id}/B.wav`)], [b.wav(hidden, "A"), b.wav(hidden, "B")], `${arm} ${id}`);
        assert.equal(sha(file(packs, arm, `${id}/A.wav`)), t.wav_a_sha256);
      } else {
        assert.equal(file(packs, arm, `${id}/A.wav`), undefined, `${arm} has no audio`);
      }
      if (holds.readings) {
        const r = file(packs, arm, `${id}/readings.json`);
        assert.equal(sha(r), t.readings_sha256, `${arm} ${id}`);
        (payloads[hidden] ??= []).push(sha(r));
        const m = b.measures(hidden);
        assert.deepEqual(JSON.parse(r), { A: readings(m.A, "A"), B: readings(m.B, "B") }, "A is A");
      } else {
        assert.equal(file(packs, arm, `${id}/readings.json`), undefined, `${arm} has no readings`);
      }
    }
  }
  for (const [hidden, hashes] of Object.entries(payloads)) assert.equal(new Set(hashes).size, 1, `pair ${hidden}: the same readings in both arms`);
});

test("a pair given B first keeps its direction from A to B", () => {
  const { key } = build();
  const b = base();
  for (const t of key.trials) {
    const was = b.base.trials.find((x) => x.trial === t.hidden);
    assert.equal(t.a, was.a);
    assert.equal(t.direction, was.direction_ab ? FROM_BENCH_1[was.direction_ab] : "none");
  }
  assert.ok(key.trials.some((t) => t.a === "edited" && t.direction === "earlier"), "a timing pair given B first is earlier, A to B");
});

test("controls are the same WAV twice and the same readings; changes are not", () => {
  const { packs, key } = build();
  for (const t of key.trials) {
    assert.equal(t.wav_a_sha256 === t.wav_b_sha256, t.category === "no change", t.fixture);
    assert.equal(t.same_readings, t.category === "no change", t.fixture);
  }
  const control = Object.entries(key.arms.audio.crosswalk).find(([, h]) => key.trials.find((t) => t.hidden === h).category === "no change")[0];
  assert.deepEqual(file(packs, "audio", `${control}/A.wav`), file(packs, "audio", `${control}/B.wav`));
});

test("no pack holds the key, a fixture, the seed or what the measures said about the song", () => {
  const { packs, key } = build();
  const secrets = ["/secret", "secret-base-seed", SEED, "8.276", "12.414", "original", "edited", "fixture", "hidden", "crosswalk", "Hook ", ...key.trials.map((t) => t.fixture)];
  for (const [arm, files] of Object.entries(packs)) {
    for (const [rel, bytes] of files) {
      assert.ok(!/key/i.test(rel), `${arm}/${rel}`);
      const text = bytes.toString("latin1");
      for (const s of secrets) assert.ok(!text.includes(s), `${arm}/${rel} holds ${s}`);
    }
  }
  // Only the allowlist's fields, all the way down.
  const allowed = new Set(["A", "B", "duration_s", "mix", "before_master", "tracks", "masking", "own", "heard", "hook", "hats", "lufs", "lufs_short_max",
    "true_peak", "peak", "rms", "crest", "clipped", "non_finite", "silent", "bands", "stereo", "correlation", "width", "lows_mono", "hz", "share", "db",
    "1000", "31.5", "63"]);
  const walk = (v, at) => {
    if (Array.isArray(v)) return v.forEach((x, i) => walk(x, `${at}[${i}]`));
    if (v && typeof v === "object") for (const [k, x] of Object.entries(v)) assert.ok(allowed.has(k), `${at}.${k}`), walk(x, `${at}.${k}`);
  };
  walk(JSON.parse(file(packs, "measures", "01/readings.json")), "readings");
  assert.equal(JSON.parse(file(packs, "measures", "01/readings.json")).A.duration_s, 4.138);
});

test("the question, choices and answer form are the same in every arm but for what the pack holds", () => {
  const { packs, key } = build();
  const q = (arm) => file(packs, arm, "QUESTION.txt").toString();
  const tail = (t) => t.slice(t.indexOf("For each numbered pair"));
  assert.equal(tail(q("audio")), tail(q("measures")).split("\nREADINGS")[0]);
  assert.equal(tail(q("measures")), tail(q("combined")));
  assert.ok(!q("audio").includes("readings.json") && q("measures").includes("There is no audio"));
  for (const arm of Object.keys(ARMS)) {
    const template = JSON.parse(file(packs, arm, "answers-template.json"));
    assert.deepEqual(template, blankAnswers(arm, key.arms[arm].pack_sha256));
    assert.equal(packSha(packs[arm].filter(([p]) => p !== "answers-template.json")), key.arms[arm].pack_sha256);
  }
});

test("a build stops on a track named for no part, a reading that isn't one, or controls that differ", () => {
  const b = base();
  const named = { ...b, measures: (id) => { const m = b.measures(id); m.A.tracks["hook-edited"] = m.A.tracks.hook; return m; } };
  assert.throws(() => project({ ...named, seed: SEED }), /hook-edited/);
  const path_ = { ...b, measures: (id) => { const m = b.measures(id); m.A.mix.lufs = "/secret/x"; return m; } };
  assert.throws(() => project({ ...path_, seed: SEED }), /a reading is a number/);
  assert.equal(JSON.parse(file(build().packs, "measures", "01/readings.json")).A.tracks.hats.own.lufs, null, "nothing to measure");
  const differs = { ...b, wav: (id, s) => Buffer.from(`${id} ${s}`) };
  assert.throws(() => project({ ...differs, seed: SEED }), /control-1\): its WAVs are not the same/);
});

/** Answers for one arm: `pick(truth)` gives each pair's answer from the truth; the truth is the key's, so only a test may do this. */
function answers(key, arm, pick) {
  const truth = new Map(key.trials.map((t) => [t.hidden, t]));
  const given = blankAnswers(arm, key.arms[arm].pack_sha256);
  given.answers = given.answers.map((a) => ({ ...a, ...pick(truth.get(key.arms[arm].crosswalk[a.trial]), a.trial) }));
  return given;
}
const perfect = (t) => ({ delivered: true, class: t.category, part: t.part, direction: t.direction, observed: "made up", confidence: 90 });
const nothing = () => ({ delivered: true, class: "no change", part: "none", direction: "none", observed: "", confidence: 50 });

test("perfect, wrong and mixed answers score as they should, arm by arm and pair by pair", () => {
  const { key } = build();
  const s = score(key, {
    audio: answers(key, "audio", (t) => (t.category === "timing" || t.category === "pitch" ? perfect(t) : nothing(t))),
    measures: answers(key, "measures", nothing),
    combined: answers(key, "combined", perfect),
  });
  assert.equal(s.arms.combined.changes.class_right, 18);
  assert.equal(s.arms.combined.changes.all_three, 18);
  assert.equal(s.arms.combined.controls.false_positives, 0);
  assert.deepEqual([s.arms.measures.changes.class_right, s.arms.measures.changes.detected, s.arms.measures.controls.said_no_change], [0, 0, 6]);
  assert.equal(s.arms.audio.changes.class_right, 6);
  assert.deepEqual(s.arms.audio.by_category.timing, { ...s.arms.audio.by_category.timing, class_right: 3, total: 3, judged: 3 });
  const [ca, cm, am] = s.paired.changes;
  assert.deepEqual([ca.arms, ca.both_right, ca.combined_only.length, ca.audio_only.length, ca.both_wrong, ca.comparable], [["combined", "audio"], 6, 12, 0, 0, 18]);
  assert.deepEqual([cm.both_right, cm.combined_only.length, cm.measures_only.length], [0, 18, 0]);
  assert.deepEqual([am.audio_only.length, am.measures_only.length, am.both_wrong], [6, 0, 12]);
  assert.ok(ca.combined_only.every((d) => d.audio === "no change"), "where adding readings helped, and what audio said");
  assert.equal(s.paired.controls[0].both_right, 6);
});

test("blank, undelivered, abstained and missing answers are counted apart, never as right or wrong", () => {
  const { key } = build();
  const given = answers(key, "audio", (t, id) =>
    id === "01" ? { delivered: false } : id === "02" ? { class: "unsure", delivered: true } : id === "03" ? {} : perfect(t));
  given.answers = given.answers.filter((a) => a.trial !== "04");
  const s = score(key, { audio: given, combined: answers(key, "combined", perfect) });
  const a = s.arms.audio;
  const all = (k) => a.changes[k] + a.controls[k];
  assert.deepEqual([all("not_delivered"), all("abstained"), all("missing")], [1, 1, 2]);
  assert.equal(a.changes.judged + a.controls.judged, 20);
  assert.equal(a.changes.class_right + a.controls.said_no_change, 20);
  assert.ok(a.problems.includes("pair 03 is blank") && a.problems.includes("pair 04 has no answer"), a.problems.join("; "));
  const ca = s.paired.changes[0];
  assert.equal(ca.comparable + ca.unavailable.length, 18);
  assert.equal(ca.unavailable.length, ["01", "03", "04"].filter((id) => key.trials.find((t) => t.hidden === key.arms.audio.crosswalk[id]).category !== "no change").length);
});

test("a choice not in the list is unread, never matched by its words; the first of two answers counts", () => {
  const { key } = build();
  const given = answers(key, "measures", (t) => ({ ...perfect(t), part: t.part === "hats" ? "what" : t.part, direction: "louder or quieter" }));
  given.answers.unshift({ ...given.answers[0] });
  given.answers.push({ ...given.answers[1], class: "timing" });
  const s = score(key, { measures: given });
  const c = s.arms.measures.changes;
  assert.deepEqual([c.class_right, c.direction_right, c.direction_unread, c.all_three], [18, 0, 18, 0]);
  assert.equal(c.part_unread, 3, "\"what\" holds \"hat\", and is not the hats");
  assert.ok(s.arms.measures.problems.some((p) => p.includes("answered twice")));
});

test("answers for another pack or arm, or a pair no pack has, are refused", () => {
  const { key } = build();
  assert.throws(() => score(key, { audio: answers(key, "measures", perfect) }), /arm|pack/);
  const stray = answers(key, "audio", perfect);
  stray.answers.push({ ...stray.answers[0], trial: "25" });
  assert.throws(() => score(key, { audio: stray }), /pair "25" is in no pack/);
  assert.deepEqual(check(stray).fatal, ['pair "25" is in no pack']);
  const other = answers(key, "audio", perfect);
  other.pack_sha256 = "0".repeat(64);
  assert.throws(() => score(key, { audio: other }), /not this key's/);
});

test("freeze and score from the command line: a changed key, freeze or answers file is refused", () => {
  const { key } = build();
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "listen-bench-2-test-"));
  try {
    const put = (name, v) => fs.writeFileSync(path.join(dir, name), typeof v === "string" ? v : JSON.stringify(v, null, 2));
    put("key.json", key);
    for (const arm of Object.keys(ARMS)) put(`${arm}.json`, answers(key, arm, perfect));
    const node = (script, ...args) => execFileSync(process.execPath, [path.join(HERE, script), ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
    const fails = (script, ...args) => {
      try {
        node(script, ...args);
      } catch (e) {
        return e.stderr;
      }
      assert.fail(`${script} ran`);
    };
    const at = (n) => path.join(dir, n);
    const frozen = node("freeze.mjs", "--audio", at("audio.json"), "--measures", at("measures.json"), "--combined", at("combined.json"), "--out", at("freeze.json"));
    const freezeSha = frozen.match(/freeze\s+sha256 ([0-9a-f]{64})/)[1];
    const keySha = sha(fs.readFileSync(at("key.json")));
    const scoreArgs = (k = keySha, f = freezeSha) => ["--key", at("key.json"), "--key-sha256", k, "--freeze", at("freeze.json"), "--freeze-sha256", f];
    const report = node("score.mjs", ...scoreArgs());
    assert.match(report, /\| combined \| 18\/18 \(18\/18 judged\)/);
    assert.match(fails("score.mjs", ...scoreArgs("0".repeat(64))), /key's sha256/);
    assert.match(fails("score.mjs", ...scoreArgs(keySha, "0".repeat(64))), /freeze's sha256/);
    const later = answers(key, "audio", nothing);
    put("audio.json", later);
    assert.match(fails("score.mjs", ...scoreArgs()), /audio's answers' sha256 .* not the frozen/);
    assert.match(fails("freeze.mjs", "--audio", at("measures.json"), "--measures", at("audio.json"), "--combined", at("combined.json"), "--out", at("f2.json")), /nothing was frozen/);
    assert.ok(!fs.existsSync(at("f2.json")));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("the sessions' prompts ask every arm the same, and their code hands a WAV over whole or stops", async () => {
  const page = fs.readFileSync(path.join(HERE, "sessions.md"), "utf8");
  const prompts = [...page.matchAll(/^````text\n([\s\S]*?)^````$/gm)].map((m) => m[1]);
  assert.equal(prompts.length, 2);
  const [first, scope, order] = prompts[0].split("\n\n");
  assert.equal(prompts[1].split("\n\n")[0], first);
  assert.equal(prompts[1].split("\n\n")[1], scope);
  assert.equal(prompts[1].split("\n\n")[2], order.replace("play", "open"));
  for (const word of ["starter", "first-song", "control", "listen-bench-1"]) assert.ok(!prompts.join().includes(word), word);

  const code = prompts[0].match(/^```js\n([\s\S]*?)^```$/m)[1];
  const Run = (async () => {}).constructor;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "bench-2-sessions-"));
  try {
    fs.mkdirSync(path.join(dir, "07"));
    const wavs = { A: Buffer.alloc(1191794, "A\0b"), B: Buffer.alloc(393216, "B") };
    for (const side of ["A", "B"]) fs.writeFileSync(path.join(dir, "07", `${side}.wav`), wavs[side]);
    // The Codex tool's shell, as the page's code calls it; `cut` loses the end of what it prints.
    const play = async (cut = 0) => {
      const heard = [];
      const tools = {
        exec_command: async ({ cmd }) => {
          const output = execFileSync("sh", ["-c", cmd], { cwd: dir, encoding: "utf8", maxBuffer: 1 << 24 });
          return { exit_code: 0, output: cmd.startsWith("dd") ? output.trimEnd().slice(0, output.trimEnd().length - cut) : output };
        },
      };
      await new Run("tools", "text", "audio", code.replace('pair = "01"', 'pair = "07"'))(tools, (t) => heard.push(t), (url) => heard.push(url));
      return heard;
    };
    const wav = (side) => `data:audio/wav;base64,${wavs[side].toString("base64")}`;
    assert.deepEqual(await play(), ["07/A.wav", wav("A"), "07/B.wav", wav("B")]);
    await assert.rejects(play(4), /07\/A\.wav arrived cut short/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
