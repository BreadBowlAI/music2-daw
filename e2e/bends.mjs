// A note's bend in Notes (NOTE-11): the line on the note, looked at and never edited.
//   - a clip with no bends draws no line at all;
//   - bends written into the lane's file show as they land: from the note's start to its end, one row
//     a semitone; none on a note whose bend is 0 all through it;
//   - the line takes no click: a press on it reaches what lies under;
//   - a zoom, a scroll and taller rows move it with its note, and change nothing in it;
//   - the note it is on takes it along (↑);
//   - a waiting version's notes show theirs, faint as they are (VER-6);
//   - where the lane is played by something that can't bend (DIAG-7) the line is dashed, and the
//     note's tooltip says why in the notice's words, a drum its own notes cut too; plain again once
//     it can;
//   - the clip exported as a MIDI file says how many bends the file leaves out;
//   - each state linted.
//
//   node e2e/bends.mjs <root> <home> <project>     (the `fix` kind: examples/first-song open)
import { lint } from "./lintlib.mjs";
import { ROOT, check, done, open, read, sess, sleep, until, write } from "./fixlib.mjs";

const { page, errors, toasts, key, state, box, caughtUp } = await open(1440, 900);
const FILE = "data/bass/notes.json";
const CLIP = "db9f9t5s";
const ROW = 14;
const shot = (name) => page.screenshot({ path: `${ROOT}/bends-${name}.png` });
const settle = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
const linted = async (what) => {
  const bad = await page.evaluate(lint, "[data-testid=dock]");
  check(bad.length === 0, `the lint finds nothing in ${what}${bad.length ? `: ${bad.slice(0, 6).join(" | ")}` : ""}`);
};
/**
 * The lines drawn, each with its note: where the line starts and ends on screen, from the note's own
 * left, right and middle, in px (down the screen positive), and how it is drawn.
 */
const lines = (sel = "[data-testid=roll-grid] [data-note]") =>
  page.$$eval(`${sel} [data-bend]`, (els) =>
    els.map((e) => {
      const note = e.parentElement;
      const b = note.getBoundingClientRect();
      const path = e.querySelector("path");
      const at = (l) => path.getPointAtLength(l).matrixTransform(path.getScreenCTM());
      const [from, to] = [at(0), at(path.getTotalLength())];
      const px = (x) => Math.round(x * 10) / 10 + 0;
      return {
        note: note.dataset.note ?? note.dataset.waiting,
        from: [px(from.x - b.left), px(from.y - b.top - b.height / 2)],
        to: [px(to.x - b.right), px(to.y - b.top - b.height / 2)],
        said: e.dataset.bend,
        dashed: getComputedStyle(path).strokeDasharray !== "none",
        clicks: getComputedStyle(e).pointerEvents,
        d: path.getAttribute("d"),
      };
    }),
  );
const places = async () => (await lines()).map((l) => `${l.note}: ${l.from} to ${l.to}`).join(" | ");
const titles = () => page.$$eval("[data-testid=roll-grid] [data-note]", (els) => els.map((e) => e.title));
/** ⌘-scroll over the roll, `n` frames of `dy` px each. */
const zoom = (n, dy) =>
  page.$eval(
    "[data-testid=roll-scroller]",
    async (el, n, dy) => {
      const b = el.getBoundingClientRect();
      for (let i = 0; i < n; i++) {
        el.dispatchEvent(new WheelEvent("wheel", { deltaY: dy, clientX: b.left + 200, clientY: b.top + 120, metaKey: true, bubbles: true, cancelable: true }));
        await new Promise((r) => requestAnimationFrame(r));
      }
    },
    n,
    dy,
  );
/** The Bass clip's notes, written into the lane's file as an agent writes them. */
const notes = (list, more = {}) => write(FILE, JSON.stringify({ clips: [{ id: CLIP, start: 0, length: 32, notes: list, ...more }] }));

// ---------------------------------------------------------------- none

const clip = await box(`[data-lane="bass.notes"] [data-clip="${CLIP}"]`);
await page.mouse.click(clip.x + 60, clip.y + clip.height / 2, { count: 2 });
await page.waitForSelector("[data-testid=roll-grid] [data-note]");
check((await page.$$("[data-testid=roll-grid] [data-note] svg")).length === 0, "a clip with no bends draws nothing more on its notes");

// ---------------------------------------------------------------- the lines (NOTE-11)

const FALL = { pitch: 45, start: 1, length: 2, velocity: 0.8, bend: [[1, 0], [2, -3]] };
const list = [
  { pitch: 40, start: 0, length: 1, velocity: 0.8 },
  FALL,
  { pitch: 45, start: 4, length: 2, velocity: 0.4, bend: [[0, -12], [1, 0]] },
  { pitch: 40, start: 7, length: 1, velocity: 0.8, bend: [[1, 0], [2, 5]] },
  { pitch: 48, start: 9, length: 2, velocity: 1, bend: [[0, 0.5], [1, 0.5], [1, -2]] },
];
notes(list);
check(await until(async () => (await lines()).length === 3), `three of five notes have a line: ${await places()}`);
await caughtUp();
await page.$eval('[data-testid=roll-grid] [data-note="1"]', (e) => e.scrollIntoView({ block: "center" }));
await settle();
const want = `1: 0,0 to 0,${3 * ROW} | 2: 0,${12 * ROW} to 0,0 | 4: 0,${-0.5 * ROW} to 0,${2 * ROW}`;
check((await places()) === want, `each goes from its note's start to its end, a row a semitone, none where the bend is 0 all through: ${await places()}`);
check((await lines()).every((l) => l.said === "heard" && !l.dashed), "each is a plain line, for the bass plays its bends");
check((await titles()).every((t) => !/bend/.test(t)), "and its note's tooltip says nothing of it");
await linted("the roll with bends");
await shot("heard");

// Pressed where the fall's line is and its note isn't: the empty grid's own click.
const under = await page.evaluate((ROW) => {
  const b = document.querySelector('[data-testid=roll-grid] [data-note="1"]').getBoundingClientRect();
  const el = document.elementFromPoint(b.right - 2, b.bottom + 2 * ROW);
  return `${el?.closest("[data-note]") ? "a note" : el?.dataset.testid}`;
}, ROW);
check(under === "roll-grid" && (await lines()).every((l) => l.clicks === "none"), `the line takes no click: a press on it reaches ${under}`);

// ---------------------------------------------------------------- moved, never drawn again

await page.evaluate(() => {
  window.redrawn = [];
  const seen = new MutationObserver((all) => window.redrawn.push(...all.map((m) => `${m.type} ${m.attributeName ?? ""}`)));
  for (const e of document.querySelectorAll("[data-testid=roll-grid] [data-bend]")) seen.observe(e, { attributes: true, childList: true, subtree: true });
});
const wide = () => page.$eval('[data-testid=roll-grid] [data-note="1"]', (e) => e.getBoundingClientRect().width);
const w0 = await wide();
await zoom(6, -30);
await settle();
const w1 = await wide();
check(w1 > w0 * 1.3 && (await places()) === want, `zoomed in (a note ${w0} px wide, then ${w1}), each line is still on its note, a row a semitone: ${await places()}`);
await shot("zoomed");
await zoom(6, 30);
await page.$eval("[data-testid=roll-scroller]", (e) => void (e.scrollTop += 40));
await settle();
await page.focus("[data-testid=notes]");
await key("Meta+ArrowDown");
await settle();
const tall = Number(await page.$eval("[data-testid=roll-grid]", (e) => e.dataset.rowHeight));
check(tall === ROW + 2 && (await places()) === want.replaceAll(String(3 * ROW), String(3 * tall)).replaceAll(String(12 * ROW), String(12 * tall)).replace(String(-0.5 * ROW), String(-0.5 * tall)).replace(String(2 * ROW), String(2 * tall)), `taller rows (${tall} px): a row a semitone still: ${await places()}`);
await key("Meta+ArrowUp");
await settle();
const redrawn = await page.evaluate(() => window.redrawn);
check(redrawn.length === 0, `no zoom, scroll or row height changed anything in a line: ${redrawn.slice(0, 4).join(", ")}`);

// The note takes its line along.
await page.$eval('[data-testid=roll-grid] [data-note="1"]', (e) => e.scrollIntoView({ block: "center" }));
await settle();
const n1 = await box('[data-testid=roll-grid] [data-note="1"]');
await page.mouse.click(n1.x + 6, n1.y + n1.height / 2);
await key("ArrowUp");
check(await until(() => /"pitch": ?"?(46|A#2|Bb2)/.test(read(FILE))), "↑ moves the note a semitone");
await until(async () => (await page.$$eval("[data-testid=roll-grid] [data-note]", (els) => els.map((e) => e.dataset.pitch).join())) === "40,46,45,40,48");
check((await places()) === want, `its line goes with it: ${await places()}`);
await shot("picked");
await key("Escape");
await caughtUp();

// ---------------------------------------------------------------- a waiting version (VER-6)

await key("Alt+p");
await page.waitForSelector("[data-testid=playground]");
const added = await fetch(`${sess.url}/api/graph/clips`, {
  method: "POST",
  headers: { "x-m2-token": sess.token, "x-m2-as": "Claude", "content-type": "application/json" },
  body: JSON.stringify({
    session: (await state()).session,
    gesture: {
      op: "versions",
      clip: { module: "bass", lane: "notes", id: CLIP },
      act: "add",
      versions: [{ name: "bent", notes: [{ pitch: 44, start: 13, length: 4, velocity: 0.8, bend: [[2, 0], [4, 4]] }, { pitch: 38, start: 18, length: 1, velocity: 0.8 }] }],
    },
  }),
});
check(added.status === 200, `an agent adds a version with a bend: ${added.status}`);
const waiting = "[data-testid=roll-grid] [data-waiting]";
await until(async () => (await page.$$(waiting)).length === 2);
const [ghost, ...others] = await lines(waiting);
check(others.length === 0 && ghost?.note === "bent" && `${ghost.from} to ${ghost.to}` === `0,0 to 0,${-4 * ROW}`, `the version that waits shows its bend: ${JSON.stringify(ghost)}`);
const faint = await page.$$eval(waiting, (els) => els.map((e) => getComputedStyle(e).opacity).join());
check(ghost?.clicks === "none" && faint === "0.2,0.2", `faint as its note is (${faint}), and taking no click`);
await linted("the roll with a bend in a waiting version");
await shot("waiting");
await key("Escape");
await until(async () => !(await page.$("[data-testid=playground]")));

// ---------------------------------------------------------------- where it isn't heard (DIAG-7)

const SONG = "tracks/bass.ts";
const bass = read(SONG);
write(SONG, 'import { hz, poly, track } from "@m2/core";\nimport { osc } from "std/dsp";\n\nexport default track("bass", { name: "Bass" }, ({ lane }) => poly(lane.notes("notes"), () => osc.saw(hz(55))));\n');
check(await until(async () => (await lines()).length === 3 && (await lines()).every((l) => l.said === "unheard" && l.dashed)), `played by a voice that has no pitch, the lines are dashed: ${JSON.stringify((await lines()).map((l) => l.said))}`);
const says = "Bass: 3 notes have a bend that the voice in its code can't play. They sound at their written pitch.";
const told = await titles();
check([1, 2, 4].every((i) => told[i].endsWith(`\n\n${says}`)) && [0, 3].every((i) => !/bend/.test(told[i])), `pointing at a bent note says why, in the notice's words, and at no other: ${JSON.stringify(told[1])}`);
check((await places()) === want, "each where it was");
await linted("the roll with bends that aren't heard");
await shot("unheard");
// A drum cut by its own notes plays them and listens to them: it plays them all the same.
write(SONG, 'import { track } from "@m2/core";\nimport { drums } from "@m2/drums";\n\nexport default track("bass", { name: "Bass" }, ({ lane }) => {\n  const notes = lane.notes("notes");\n  return drums.drum(notes, notes);\n});\n');
const drum = "Bass: 3 notes have a bend that Drum can't play. They sound at their written pitch.";
const unheard = async () => (await state()).problems.filter((p) => p.code === "bend.unheard").map((p) => `${p.src}: ${p.message}`);
check(await until(async () => (await unheard()).join(" | ") === `${FILE}: ${drum}`), `played by a drum its own notes cut, one notice says so, in the notes' file: ${JSON.stringify(await unheard())}`);
const why = async () => (await titles()).filter((t) => t.endsWith(`\n\n${drum}`)).length;
check(await until(async () => (await lines()).length === 3 && (await lines()).every((l) => l.said === "unheard" && l.dashed) && (await why()) === 3), `the lines are dashed, and pointing at each note says why: ${JSON.stringify((await lines()).map((l) => l.said))}, ${await why()} notes`);
write(SONG, bass);
check(await until(async () => (await lines()).length === 3 && (await lines()).every((l) => l.said === "heard" && !l.dashed)), "plain again once the bass plays them");
// The bass's code is back, and with it two lanes that nothing played meanwhile: the server says so
// in a toast each (DIAG-3), up to 300 ms after the page shows the change. A new toast replaces the
// one that shows, so the export's own comes after them.
await until(async () => (await toasts()).some((t) => t.includes("Bass now plays data/bass/drop.json")));

// ---------------------------------------------------------------- a MIDI file holds no bends

const lane = await box(`[data-lane="bass.notes"] [data-clip="${CLIP}"]`);
await page.mouse.click(lane.x + 60, lane.y + lane.height / 2, { button: "right" });
await page.waitForSelector("[data-testid=clip-menu]");
await page.click('[data-testid=clip-menu] [data-menu-item="export-midi"]');
const saved = "Saved Bass as a MIDI file: first-song Bass.mid, in ~/Music/music2/Exports. 3 bends are left out.";
check(await until(async () => (await toasts()).some((t) => t.includes(saved))), `a MIDI file says how many bends it leaves out: ${(await toasts()).join(" | ")}`);

done(errors);
