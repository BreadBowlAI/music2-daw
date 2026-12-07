// A game built by Vite plays with no underrun (the games note, section 4, track `web-ground`;
// WEB-7, WEB-16). The game of web-vite (vitelib.mjs: @music2/web installed in its node_modules,
// templates/starter in its public/ folder) built by `vite build`, served as it is, and played in
// headless Chrome from a click for 10 s of the song, on a page that isn't cross-origin isolated (a
// MessagePort, as most game hosts give) and on one that is (a SharedArrayBuffer ring): no underrun
// after the ring first filled. Nightly: it judges speed (the engine's Worker isn't a real-time
// thread, so a busy machine underruns with correct code), as web-play does.
//
//   node e2e/web-vite-play.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
//
// To measure, the environment may set M2_PLAY_SECONDS (10) and M2_PLAY_UNDERRUNS (the most it
// allows, 0: web-play's).
import fs from "node:fs";
import path from "node:path";
import puppeteer from "puppeteer-core";
import { real } from "./chrome.mjs";
import { buildGame, hostGame, makeGame, playGame, viteOf } from "./vitelib.mjs";
import { check, counts } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
const SECONDS = Number(process.env.M2_PLAY_SECONDS ?? 10);
const MOST = Number(process.env.M2_PLAY_UNDERRUNS ?? 0);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const vite = await viteOf();
if (!vite) {
  check(false, "Vite is in web/node_modules: run (cd web && npm ci)");
  process.exit(1);
}
const game = makeGame(path.join(ROOT, "web-vite-play"), CLI, ENGINE);
const errors = [];
const browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--autoplay-policy=user-gesture-required"] });
try {
  const built = await buildGame(vite, game);
  check(!built.error && built.worker && built.engine, `vite build makes the game${built.error ? `: ${built.error}` : ""}`);
  if (!built.error) {
    const host = await hostGame(built.dist);
    try {
      for (const [mount, isolated] of [["plain", false], ["iso", true]]) {
        const where = `the built game, ${isolated ? "isolated" : "not isolated"}`;
        const got = await playGame(browser, `${host.url}/${mount}/`, { seconds: SECONDS, errors, where });
        check(!got.error && got.said === "" && got.heard >= SECONDS && got.isolated === isolated, `${where}: plays ${got.heard?.toFixed(1)} s of the song from a click${got.error ? `: ${got.error}` : ""}`);
        check(!got.error && got.underruns <= MOST, `${where}: underruns after the ring first filled: ${got.underruns}, at most ${MOST}`);
      }
    } finally {
      await host.stop();
    }
  }
  check(errors.length === 0, `no error on a page or in its Worker${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} finally {
  await browser.close();
}
const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
