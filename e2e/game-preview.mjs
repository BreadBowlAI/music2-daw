// The game preview (GAME-60 to GAME-65; docs/designs/games/preview.md): the open song played as a game
// plays it, from one card at the timeline's lower right. On a copy of the `parts` fixture (explore,
// fight and boss, the stinger tracks win and lose) with a game value, danger, that brings the pad in:
// stinger tracks carry their mark in their headers and Mix strips; the command palette opens the card
// on Music; a part moves on the next bar (the engine's loop and beat say it landed) or at once; a
// stinger plays (its track's meter says so), never the same take twice; danger set listening only
// brings the pad in (its meter) and writes nothing, and ⌥-click puts it back; a marker's Move here on
// the next bar moves there. On a copy of the sound bank fixture the card opens on Sounds, and each
// row plays one take, as the engine says. The card's lint and tooltips, and screenshots of both pages.
//
//   node e2e/game-preview.mjs <root> <home> <project>     (the `fix` kind)
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { lint } from "./lintlib.mjs";
import { tips } from "./tiplib.mjs";
import { ROOT, check, done, open, sess, sleep, until } from "./fixlib.mjs";

const FIXTURES = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../core/session/tests/fixtures");
const copy = (from, to) => fs.cpSync(from, to, { recursive: true });
const MUSIC = `${ROOT}/gp-music`, BANK = `${ROOT}/gp-bank`;
copy(`${FIXTURES}/parts`, MUSIC);
copy(`${FIXTURES}/bank`, BANK);
// The pad comes in with danger, a game value: silent at 0, whole at 1.
const PAD = `import { poly, track, value } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";
import { scale } from "std/math";

// Chords the game brings in as danger rises: silent at 0, whole at 1.
export default track("pad", { name: "Pad" }, ({ lane }) => {
  const danger = value("danger", 0, { range: [0, 1] });
  return vca(poly(lane.notes("chords"), (n) => vca(osc.saw(n.pitch), adsr(n.gate, { attack: 0.02, release: 0.4 }))), scale(danger, danger));
});
`;
fs.writeFileSync(`${MUSIC}/tracks/pad.ts`, PAD);

const { page, errors, api, key } = await open(1440, 900);

// The server's meters messages, as the page gets them: each track's peaks (linear).
const meters = [];
const cdp = await page.createCDPSession();
await cdp.send("Network.enable");
cdp.on("Network.webSocketFrameReceived", ({ response }) => {
  try {
    const m = JSON.parse(response.payloadData);
    if (m.t === "meters") meters.push(m.tracks ?? {});
  } catch {}
});
const peak = (track, from) => Math.max(0, ...meters.slice(from).map((m) => Math.max(...[m[track] ?? 0].flat())));
const game = () => page.evaluate(async (token) => (await fetch("/api/game", { headers: { "x-m2-token": token } })).json(), sess.page_token);
const status = async () => (await api("/status")).body;
const post = (p, body) => api(p, { method: "POST", body: JSON.stringify(body) });
const songOpen = async (dir, name) => {
  check((await post("/open", { path: dir })).status === 200, `${name} opens`);
  await page.reload({ waitUntil: "domcontentloaded" });
  await page.waitForSelector("[data-module-tab]", { timeout: 10000 });
  return until(async () => (await page.$eval("[data-testid=bar-song-name]", (e) => e.textContent).catch(() => "")) === name, 8000);
};
const card = () =>
  page
    .$eval("[data-testid=game-preview]", (e) => ({
      page: e.dataset.page,
      parts: [...e.querySelectorAll("[data-testid=game-part]")].map((r) => [r.dataset.name, r.querySelector("[data-said]")?.textContent, !!r.querySelector("svg")]),
      stingers: [...e.querySelectorAll("[data-testid=game-stinger]")].map((r) => [r.dataset.name, r.querySelector("[data-said]")?.textContent]),
      sounds: [...e.querySelectorAll("[data-testid=game-sound]")].map((r) => [r.dataset.name, r.querySelector("[data-said]")?.textContent]),
      values: [...e.querySelectorAll("[data-testid=game-value]")].map((r) => [r.dataset.name, r.querySelector("[data-value]")?.textContent, !!r.dataset.set]),
      error: e.querySelector("[data-testid=game-error]")?.textContent ?? null,
    }))
    .catch(() => null);
const row = (kind, name) => `[data-testid=game-preview] [data-testid=game-${kind}][data-name="${name}"]`;
/** Open the command palette and run the one row whose words hold `words`. */
const palette = async (words) => {
  await key("Meta+Shift+KeyP");
  await page.waitForSelector("[data-testid=palette] input", { timeout: 3000 });
  await page.type("[data-testid=palette] input", words);
  await until(async () => (await page.$$("[data-testid=palette] [data-command]")).length === 1, 2000);
  await key("Enter");
};

// ---------------------------------------------------------------- the music: marks

check(await songOpen(MUSIC, "parts"), "the music song shows");
const marked = await page.$$eval("[data-module-tab]", (rows) => rows.map((r) => [r.dataset.moduleTab, !!r.querySelector("[data-testid=stinger-mark]")]));
check(
  JSON.stringify(marked.filter(([m]) => m !== "song")) === JSON.stringify([["beat", false], ["pad", false], ["win", true], ["lose", true]]),
  `the stinger tracks, and only they, carry the mark in their headers: ${JSON.stringify(marked)}`,
);
const markTip = await page.$eval('[data-module-tab="win"] [data-testid=stinger-mark]', (e) => e.title).catch(() => "");
check(markTip.startsWith("Win is a stinger track: its clips play only when a game calls for one, over the music."), `its tooltip says what one is: ${markTip}`);

// ---------------------------------------------------------------- the card, from the palette

check(!(await card()), "no card until it is opened");
await palette("game preview");
check(await until(async () => (await card())?.parts.length === 3), "the command palette's Game preview opens the card");
const c1 = await card();
check(
  c1?.page === "music" && JSON.stringify(c1.parts.map((p) => p.slice(0, 2))) === JSON.stringify([["explore", "bars 1–2"], ["fight", "bars 3–4"], ["boss", "bars 5–6"]]),
  `it opens on Music, the parts by their markers with their bars: ${JSON.stringify(c1?.parts)}`,
);
check(JSON.stringify(c1?.stingers) === JSON.stringify([["Lose", "3 takes"], ["Win", "1 take"]]), `the stinger tracks with their takes: ${JSON.stringify(c1?.stingers)}`);
check(JSON.stringify(c1?.values) === JSON.stringify([["danger", "0.00", false]]), `the game value, as the code says it: ${JSON.stringify(c1?.values)}`);
// After its rise (taste.md §2.13's base, 140 ms).
await sleep(400);
const where = await page.evaluate(() => {
  const c = document.querySelector("[data-testid=game-preview]").getBoundingClientRect();
  const t = document.querySelector("[data-testid=timeline]").getBoundingClientRect();
  return { right: Math.round(t.right - c.right), bottom: Math.round(t.bottom - c.bottom), width: Math.round(c.width) };
});
check(where.right === 16 && where.bottom === 16 && where.width === 280, `at the timeline's lower right, 16 px in, 280 px wide: ${JSON.stringify(where)}`);
const bad = await page.evaluate(lint, "[data-testid=game-preview]");
check(bad.length === 0, `the lint finds nothing in the card${bad.length ? `: ${bad.slice(0, 6).join(" | ")}` : ""}`);
const untipped = await page.evaluate(tips, "[data-testid=game-preview]");
check(untipped.length === 0, `every control in it has a tooltip${untipped.length ? `: ${untipped.slice(0, 6).join(" | ")}` : ""}`);

// ---------------------------------------------------------------- a move, on the next bar

check((await post("/transport", { action: "play" })).status === 200, "the song plays");
await until(async () => (await status()).beat > 0.2, 4000);
await page.click(row("part", "fight"));
const waits = await until(async () => /^on bar \d+$/.test((await card())?.parts[1][1] ?? ""), 3000);
check(waits, `fight says the bar it waits for: ${(await card())?.parts[1][1]}`);
check((await game()).waiting?.part === "fight", "and the server says the move waits");
const landed = await until(async () => {
  const s = await status();
  return s.loop?.start === 8 && s.loop?.end === 16 && s.loop?.on && s.beat >= 8 && s.beat < 16;
}, 8000);
check(landed, `on its bar line the song jumps to the fight and loops it: ${JSON.stringify(await status())}`);
check(await until(async () => (await card())?.parts[1][2] === true && (await card())?.parts[1][1] === "bars 3–4", 3000), "the card marks the fight as the part that plays");

// ---------------------------------------------------------------- at once

await page.click('[data-testid=game-preview] [data-line="now"]');
await page.click(row("part", "boss"));
check(await until(async () => {
  const s = await status();
  return s.loop?.start === 16 && s.loop?.end === 24 && s.beat >= 16 && s.beat < 24;
}, 3000), "Now: the boss at once");

// ---------------------------------------------------------------- stingers

let from = meters.length;
await page.click(row("stinger", "Win"));
check(await until(async () => (await card())?.stingers[1][1] === "take 1 of 1", 3000), "Win says the take it played");
check(await until(async () => peak("win", from) > 0.01, 4000), `the engine plays it: Win's meter rises (${peak("win", from).toFixed(3)})`);
const loses = [];
for (let i = 0; i < 4; i++) {
  const before = (await card())?.stingers[0][1];
  await page.click(row("stinger", "Lose"));
  // Never the take before: what the row says changes each time.
  await until(async () => (await card())?.stingers[0][1] !== before, 3000);
  loses.push((await card())?.stingers[0][1]);
}
check(loses.every((w) => /^take [123] of 3$/.test(w)) && loses.every((w, i) => i === 0 || w !== loses[i - 1]), `Lose plays one of its three takes, never the one before: ${loses.join(", ")}`);

// ---------------------------------------------------------------- a game value, listening only

from = meters.length;
await sleep(600);
const quiet = peak("pad", from);
const value = await page.$(row("value", "danger") + " [role=slider]").then((e) => e.boundingBox());
await page.mouse.move(value.x + value.width / 2, value.y + value.height / 2);
await page.mouse.down();
await page.mouse.move(value.x + value.width / 2, value.y - 320, { steps: 12 });
await page.mouse.up();
const set = await until(async () => {
  const v = (await game()).values?.[0];
  return v?.set && v.value === 1 && v.song === 0;
}, 3000);
check(set, `dragged up, danger plays at 1 as a game sets it, and the song's code still says 0: ${JSON.stringify((await game()).values)}`);
check(JSON.stringify((await card())?.values) === JSON.stringify([["danger", "1.00", true]]), `its number says so, in the accent: ${JSON.stringify((await card())?.values)}`);
from = meters.length;
check(await until(async () => peak("pad", from) > Math.max(0.01, quiet * 4), 4000), `the engine plays it: the pad comes in (${quiet.toFixed(4)} before, ${peak("pad", from).toFixed(3)} after)`);
check(fs.readFileSync(`${MUSIC}/tracks/pad.ts`, "utf8") === PAD, "and nothing is written");
await page.keyboard.down("Alt");
await page.mouse.click(value.x + value.width / 2, value.y + value.height / 2);
await page.keyboard.up("Alt");
check(await until(async () => (await game()).values?.[0]?.set === false && (await card())?.values[0][2] === false, 3000), "⌥-click puts back the song's own");

// ---------------------------------------------------------------- a marker's Move here on the next bar

const flag = await page.$('[data-testid=ruler] [data-marker-name="explore"]').then((e) => e.boundingBox());
await page.$eval('[data-marker-name="explore"]', (e, x, y) => e.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: x, clientY: y })), flag.x + 6, flag.y + 4);
await page.waitForSelector('[data-menu-item="move"]', { timeout: 3000 });
check((await page.$eval('[data-menu-item="move"]', (e) => e.textContent)) === "Move here on the next bar", "a marker's menu offers Move here on the next bar");
await page.click('[data-menu-item="move"]');
check(await until(async () => {
  const s = await status();
  return s.loop?.start === 0 && s.loop?.end === 8 && s.beat < 8;
}, 8000), `it moves there on the next bar, and loops it: ${JSON.stringify(await status())}`);

// ---------------------------------------------------------------- Mix's marks, the screenshot

await key("Alt+3");
await until(async () => (await page.$$("[data-strip]")).length > 0, 3000);
const strips = await page.$$eval("[data-strip]", (els) => els.map((e) => [e.dataset.strip, !!e.querySelector("[data-testid=stinger-mark]")]));
check(strips.filter(([, m]) => m).length === 2 && strips.some(([s, m]) => /win/.test(s) && m) && strips.some(([s, m]) => /lose/.test(s) && m), `Mix marks the two stinger tracks' strips: ${JSON.stringify(strips)}`);
await page.click(row("stinger", "Lose"));
await sleep(300);
await page.screenshot({ path: `${ROOT}/game-preview-music.png` });
check((await post("/transport", { action: "stop" })).status === 200, "stopped");
await key("Alt+1");

// ---------------------------------------------------------------- the bank: Sounds

check(await songOpen(BANK, "bank"), "the sound bank shows");
check(!(await card()), "the card was the other song's: it is closed");
await palette("game preview");
check(await until(async () => (await card())?.sounds.length === 3), "the palette opens it again");
const c2 = await card();
check(c2?.page === "sounds" && JSON.stringify(c2.sounds) === JSON.stringify([["Coin", "2 takes"], ["Hit", "1 take"], ["Jump", "1 take"]]), `a song with no part, stinger or value opens on Sounds: ${JSON.stringify(c2)}`);
const takes = [];
for (let i = 0; i < 3; i++) {
  const before = (await card())?.sounds[0][1];
  await page.click(row("sound", "Coin"));
  await until(async () => (await card())?.sounds[0][1] !== before, 3000);
  takes.push((await card())?.sounds[0][1]);
  if (i === 0) check(await until(async () => (await status()).takes >= 1, 2000), "the engine plays it over its output: the status counts a take playing");
  await sleep(200);
}
check(takes.every((w) => /^take [12] of 2$/.test(w)) && takes[0] !== takes[1] && takes[1] !== takes[2], `Coin alternates its two takes, as a game's play() does: ${takes.join(", ")}`);
check(await until(async () => (await status()).takes === 0, 6000), "and each ends when it has played");
await page.click(row("sound", "Jump"));
await until(async () => (await card())?.sounds[2][1] === "take 1 of 1", 3000);
await page.screenshot({ path: `${ROOT}/game-preview-sounds.png` });
await page.click('[data-testid=game-preview] [data-game-page="music"]');
check(await until(async () => (await card())?.page === "music"), "Music, picked by hand");
const empty = await page.$eval("[data-testid=game-preview]", (e) => e.textContent);
check(empty.includes("Mark the song's parts with markers on the ruler") && empty.includes('declare one with stinger("win", …)'), "its empty sections say what to do");
await page.focus('[data-testid=game-preview] [data-game-page="sounds"]');
await page.keyboard.press("Escape");
check(await until(async () => !(await card()), 2000), "Esc in the card closes it");

done(errors);
