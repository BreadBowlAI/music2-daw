// Matched V (step 3 of the compare design; AGENT-50, AGENT-51): what the Compare pill says of the
// two sides' loudness, and its switch. On the run's server with a song of its own, two tones that go
// on for ever, where each change's loudness is known:
//   - V plays Before at once and says "Matching…" beside it, then what the server found: "Only
//     louder: 2.0 dB" for a change of level alone, "Matched" for another sound, with how far a side
//     is turned down while it plays, "Same loudness", "Short: a rough match" for a short loop, and
//     "Not matched" and why for a loop over 3 minutes, a side too quiet to measure and a song with
//     plugins;
//   - the pill's words are the server's, letter for letter, and its hover says "by the meter";
//   - a click on the words switches the match off: the same side plays on, and the pill says how
//     much louder it is; it is kept in the settings, for the next change too; an agent can't switch;
//   - V again on the same change measures nothing;
//   - a loop that moves is measured again;
//   - the keyboard: Tab reaches the words and keeps the pill, Return switches, Space is the
//     transport's, and Return on another button closes the pill as a click there does;
//   - the pill keeps its place and its width, whatever it says; in a bar too full for it, it alone
//     is narrower;
//   - lint, no console errors.
//
//   node e2e/ag-match.mjs <root> <home> <project>     (the `fix` kind: examples/first-song open)
//   AG_SHOT=<folder> also saves a picture of each state there.
import fs from "node:fs";
import path from "node:path";
import { HOME, PROJ, check, done, open, read, sess, sleep, until, write } from "./fixlib.mjs";
import { lint } from "./lintlib.mjs";

/** The song: two tones that go on for ever, and a level after their mixer. */
function song() {
  for (const d of ["tracks", "data"]) for (const f of fs.readdirSync(path.join(PROJ, d))) if (f !== "arrangement.json") fs.rmSync(path.join(PROJ, d, f), { recursive: true });
  write("data/arrangement.json", read("data/arrangement.json").replace('"bpm": 124', '"bpm": 120'));
  for (const [key, name, hz] of [["low", "Low", 220], ["high", "High", 660]]) {
    write(`tracks/${key}.ts`, `import { db, track } from "@m2/core";\nimport { gain, osc } from "std/dsp";\n\nexport default track("${key}", { name: "${name}" }, () => gain(osc.sine(${hz}), db(-8)));\n`);
  }
  write(
    "song.ts",
    `import { song, db } from "@m2/core";
import { gain } from "std/dsp";
import { mixer } from "std/mix";
import low from "./tracks/low";
import high from "./tracks/high";

export default song(() => gain(mixer({ low: { in: low.out, db: db(-6) }, high: { in: high.out, db: db(-12) } }), db(-1)));
`,
  );
}

const { page, errors, api, key } = await open(1440, 900);
const post = (p, body) => api(p, { method: "POST", body: JSON.stringify(body) });
const state = async () => (await api("")).body;
const status = async () => (await api("/status")).body;
const matched = async () => (await state()).comparing?.match ?? null;
const settings = () => JSON.parse(fs.readFileSync(`${HOME}/.music2/settings.json`, "utf8"));
const kept = () => { try { return settings().compare?.match ?? null; } catch { return null; } };
const PILL = "[data-testid=compare-pill]";
const WORDS = "[data-testid=compare-match]";
/** The pill as it shows: its side, what it says of the match, and how that is told. */
const pill = () =>
  page
    .$eval(PILL, (e) => {
      const m = e.querySelector("[data-testid=compare-match]");
      return { side: e.dataset.side, words: m.textContent, state: m.dataset.state, on: m.getAttribute("aria-pressed") === "true", idle: m.getAttribute("aria-disabled") === "true", hover: m.title, said: e.querySelector("[role=status]").textContent };
    })
    .catch(() => null);
const says = (want, side) => until(async () => { const p = await pill(); return !!p && (want instanceof RegExp ? want.test(p.words) : p.words === want) && (!side || p.side === side); }, 20000);
const shot = async (name) => {
  if (!process.env.AG_SHOT) return;
  fs.mkdirSync(process.env.AG_SHOT, { recursive: true });
  const bar = await (await page.$("header")).boundingBox();
  await page.screenshot({ path: `${process.env.AG_SHOT}/${name}.png`, clip: { x: bar.x + bar.width - 760, y: bar.y, width: 760, height: bar.height + 12 }, captureBeyondViewport: false });
};
/** Every look the pill has had, in order: what it said, and where it and its words sat. */
const watch = () =>
  page.evaluate(() => {
    window.__looks = [];
    const look = () => {
      const p = document.querySelector("[data-testid=compare-pill]");
      if (!p) return;
      const m = p.querySelector("[data-testid=compare-match]");
      const now = { side: p.dataset.side, words: m.textContent, left: p.getBoundingClientRect().x, width: p.getBoundingClientRect().width };
      if (JSON.stringify(now) !== JSON.stringify(window.__looks.at(-1))) window.__looks.push(now);
    };
    new MutationObserver(look).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true });
  });
const looks = () => page.evaluate(() => window.__looks);
/** What the pill said since look `n`, each once. */
const saidSince = async (n) => (await looks()).slice(n).map((l) => l.words).filter((w, i, all) => w !== all[i - 1]);
/** `was` in `file` saved as `now` by another program: one outside step, the newest. */
let steps = 0;
const save = async (file, was, now, what = `${was} to ${now}`) => {
  const before = (await state()).undo_name?.step ?? 0;
  const text = read(file);
  check(text.includes(was), `change ${++steps}: ${file}, ${what}`);
  write(file, text.replace(was, now));
  check(await until(async () => { const u = (await state()).undo_name; return u?.source === "outside" && u.step > before; }), "is one outside step");
  // Off the notes and the notice, where a key is the page's.
  await page.mouse.move(700, 880);
};
const closed = async () => (await pill()) === null && (await state()).comparing == null;

song();
check(await until(async () => !!(await page.$('[data-module-tab="high"]')) && !(await page.$('[data-module-tab="bass"]')), 20000), "the suite's own song shows: Low and High");
await sleep(500);
await watch();
// 16 bars, 32 s: long enough to be seen measuring.
await post("/loop", { start: 0, end: 64, on: true });
await post("/transport", { action: "play" });
check(await until(async () => (await status()).playing), "the loop plays");
const layoutOk = [];
const linted = async (what) => {
  const bad = await page.evaluate(lint, PILL);
  if (bad.length) layoutOk.push(`${what}: ${bad.slice(0, 2)}`);
};

// ---------------------------------------------------------------- a change of level alone

await save("song.ts", "db(-1)))", "db(1)))");
await key("KeyV");
check(await says("Only louder: 2.0 dB", "before"), `V plays Before, and it is only 2 dB louder: ${JSON.stringify(await pill())}`);
let said = await saidSince(0);
check(said[0] === "Matching…" && said.length === 2, `it said it was matching meanwhile: ${said}`);
let m = await matched();
check(m?.state === "matched" && m.on === true && m.match.gains[0] === 0 && Math.abs(m.match.gains[1] + 2) < 0.06, `the server turns After down by it: ${JSON.stringify(m?.match)}`);
check(m.bars[0] === 1 && m.bars[1] === 16, `over the loop's bars: ${m.bars}`);
check(/^Matched by the meter, over bars 1–16:/.test((await pill()).hover), `the hover says it is by the meter, and which bars: ${(await pill()).hover}`);
await shot("only-louder-before");
await key("KeyV");
check(await says("Only louder: 2.0 dB", "after"), "and so on After");
check((await pill()).said === "After. Only louder: 2.0 dB", `a screen reader is told: ${(await pill()).said}`);
await shot("only-louder-after");
await linted("only louder");
await key("Escape");
check(await until(closed), "Esc closes the pill");

// ---------------------------------------------------------------- another sound: matched

await save("tracks/low.ts", "osc.sine(220), db(-8)", "osc.saw(110), db(-6)");
let from = (await looks()).length;
await key("KeyV");
check(await says(/^Matched/, "before"), `another sound is matched: ${JSON.stringify(await pill())}`);
said = await saidSince(from);
check(said[0] === "Matching…", `after matching: ${said}`);
m = await matched();
const [before, after] = m.match.gains;
check(Math.min(before, after) < -0.2 && Math.max(before, after) === 0, `one side is turned down, the other isn't: ${m.match.gains}`);
check((await pill()).words === m.words[0], `Before's words are the server's: ${(await pill()).words} / ${m.words[0]}`);
await shot("matched-before");
await key("KeyV");
check((await says(m.words[1], "after")) && m.words[after < 0 ? 1 : 0] === `Matched −${(-Math.min(before, after)).toFixed(1)} dB` && m.words[after < 0 ? 0 : 1] === "Matched", `and After's; the one turned down says by how much: ${m.words}`);
check((await status()).playing, "the song plays on");
await shot("matched-after");
await linted("matched");
const tree = await page.accessibility.snapshot({ root: await page.$(WORDS), interestingOnly: false });
check(tree?.role === "button" && tree.name === m.words[1] && tree.pressed === true, `a screen reader reads a switch that is on: ${JSON.stringify({ role: tree?.role, name: tree?.name, pressed: tree?.pressed })}`);

// ---------------------------------------------------------------- the switch

await page.click(WORDS);
check(await says(/^\d+\.\d dB (louder|quieter)$/, "after"), `a click hears both as they are: After still, and how much louder it is: ${JSON.stringify(await pill())}`);
let p = await pill();
check(p.on === false && /Click to turn the louder one down/.test(p.hover) && /By the meter/.test(p.hover), `the switch is off, and says so: ${p.hover}`);
check((await matched()).on === false && (await status()).playing, "for the server too, and the song plays on");
check(await until(() => kept() === false), `it is kept in the settings: ${JSON.stringify(kept())}`);
await shot("off-after");
const other = p.words.endsWith("louder") ? "quieter" : "louder";
await key("KeyV");
check(await says(`${p.words.split(" ")[0]} dB ${other}`, "before"), `Before says the other way round: ${(await pill())?.words}`);
await shot("off-before");
await linted("off");
const agent = await fetch(`${sess.url}/api/graph/compare`, { method: "POST", headers: { "x-m2-token": sess.token, "content-type": "application/json" }, body: JSON.stringify({ session: (await state()).session, match: true }) });
check(agent.status === 403 && (await matched()).on === false && kept() === false, `an agent can't switch it: ${agent.status}`);

// ---------------------------------------------------------------- the same change again: kept

await key("KeyV");
check(await says(p.words, "after"), "After again");
await key("Escape");
check(await until(closed), "Esc closes the pill");
from = (await looks()).length;
await key("KeyV");
check(await says(/dB (louder|quieter)$/, "before"), "V on the same change");
check((await saidSince(from)).length === 1, `is told at once, measuring nothing, and the switch is as it was left: ${await saidSince(from)}`);

// ---------------------------------------------------------------- the keyboard

await page.focus("[data-testid=compare-flip]");
await page.keyboard.press("Tab");
check((await page.evaluate((s) => document.activeElement?.matches(s), WORDS)) && (await pill()) !== null, "Tab goes to the words, and the pill stays");
await page.keyboard.press("Enter");
check((await says(/^Matched/, "before")) && (await pill()).on, `Return switches it on: ${JSON.stringify(await pill())}`);
check(await until(() => kept() === null), "and the settings keep nothing: on is the default");
await page.keyboard.press("Space");
check((await until(async () => !(await status()).playing)) && (await pill())?.on === true, "Space stops the song, as everywhere, and switches nothing");
await page.keyboard.press("Space");
check(await until(async () => (await status()).playing), "and plays it");
await page.keyboard.down("Shift");
await page.keyboard.press("Tab");
await page.keyboard.up("Shift");
await page.keyboard.press("Enter");
check(await says(/^Matched/, "after"), "Shift-Tab and Return on the name flip it, once");
await page.focus("[data-testid=browser-toggle]");
await page.keyboard.press("Enter");
check(await until(closed), "Return on another button is a press on it: the pill closes");
await page.keyboard.press("Enter");
await page.evaluate(() => document.activeElement?.blur());

// ---------------------------------------------------------------- the same loudness

await save("tracks/high.ts", "db(-8)", "db(-8.1)");
await key("KeyV");
check(await says("Same loudness", "before"), `one track a hair quieter: ${JSON.stringify(await pill())}`);
p = await pill();
check(p.idle && /Neither is turned down/.test(p.hover), `there is nothing to switch: ${p.hover}`);
await page.click(WORDS);
await sleep(400);
check((await pill())?.side === "before" && (await matched()).on === true, "a click there does nothing, and flips nothing");
await shot("same");
await linted("same");

// ---------------------------------------------------------------- the loop moves

from = (await looks()).length;
await post("/loop", { start: 0, end: 4, on: true });
check(await says("Same loudness", "before") && (await until(async () => (await matched())?.bars[1] === 1)), "a loop that moves is measured again, over its own bars");
await post("/loop", { start: 0, end: 364, on: true });
check(await says("Not matched: the loop is over 3 minutes"), `a loop over 3 minutes isn't matched, and says so: ${JSON.stringify(await pill())}`);
p = await pill();
check(p.idle && p.hover.startsWith("Not matched: the loop is over 3 minutes. Both play as they are."), `nor switched: ${p.hover}`);
await shot("not-matched-loop");
await linted("not matched");
await key("Escape");
check(await until(async () => (await pill()) === null), "Esc on Before undoes the change");

// ---------------------------------------------------------------- short, and too quiet

await post("/loop", { start: 0, end: 2, on: true });
await save("tracks/low.ts", "osc.saw(110)", "osc.saw(165)");
await key("KeyV");
check(await says(/^(Same loudness|Short: a rough match)/), `a loop of one second: ${JSON.stringify(await pill())}`);
await key("KeyV");
await key("Escape");
check(await until(closed), "Esc closes the pill");
await save("tracks/low.ts", "db(-6)", "db(-14)");
await key("KeyV");
check(await says(/^Short: a rough match/), `a short loop is a rough match: ${JSON.stringify(await pill())}`);
await shot("short");
await key("KeyV");
await key("Escape");
check(await until(closed), "Esc closes the pill");
await post("/loop", { start: 0, end: 16, on: true });
await save("song.ts", "db(1)))", "db(-60)))");
await key("KeyV");
check(await says(/^Not matched: After is too quiet here to measure/, "before"), `a side too quiet to measure: ${JSON.stringify(await pill())}`);
check((await pill()).hover.includes("all of it is under -70 LUFS"), `the hover says all of it: ${(await pill()).hover}`);
await shot("not-matched-quiet");
await key("KeyV");
check(await says(/^Not matched/, "after"), "and V flips all the same");
await linted("too quiet");
await key("Escape");
check(await until(closed), "Esc closes the pill");

// ---------------------------------------------------------------- a song with plugins

const high = read("tracks/high.ts");
await save("tracks/high.ts", high, high.replace("{ db, track }", "{ db, plugin, track }").replace("osc.sine(660)", 'plugin("clap:org.example.not-installed", { in: osc.sine(660) })'), "a plugin on High");
await key("KeyV");
check(await says("Not matched: this song uses plugins", "before"), `a song with plugins isn't matched, and says so: ${JSON.stringify(await pill())}`);
m = await matched();
check(m.state === "not matched" && m.match === null && m.a === null && m.why === "this song uses plugins", `nor measured: ${JSON.stringify(m)}`);
await shot("not-matched-plugins");
await key("KeyV");
check((await says("Not matched: this song uses plugins", "after")) && (await status()).playing, "V flips it as before, and the song plays on");
await linted("plugins");

// ---------------------------------------------------------------- where it sits

const all = await looks();
const places = new Set(all.map((l) => `${l.left} ${l.width}`));
check(places.size === 1 && all.length > 12, `the pill keeps its place and its width through all ${all.length} looks: ${[...places]}`);
// The narrowest window (taste.md §3.8), with the song's problem beside it.
const sizes = () => page.$eval("header", (h) => ({ over: h.scrollWidth - h.clientWidth, pill: h.querySelector("[data-testid=compare-pill]").offsetWidth, play: h.querySelector("[data-testid=play]").offsetWidth, export: h.querySelector("[data-testid=export]").offsetWidth }));
const wide = await sizes();
await page.setViewport({ width: 1100, height: 900 });
check(await until(async () => (await sizes()).pill < wide.pill), "at 1100 px the pill is narrower");
const narrow = await sizes();
check(narrow.over === 0 && narrow.play === wide.play && narrow.export === wide.export, `and nothing else is, nor is anything cut off: ${JSON.stringify([wide, narrow])}`);
await linted("narrow");
await page.setViewport({ width: 1440, height: 900 });
check(layoutOk.length === 0, `each is in the design system: ${layoutOk}`);
await key("Escape");
check(await until(closed), "Esc closes it");

done(errors);
