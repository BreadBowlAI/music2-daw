// @music2/web in a game built by a bundler (the games note, section 4, track `web-ground`;
// WEB-16). In a scratch folder the suite makes a small game as a developer would (vitelib.mjs):
// @music2/web installed in its node_modules (the files its package.json lists, the engine module as
// js/engine.wasm), a page whose script imports it by name and plays a song from a click, and
// templates/starter's web bundle in its public/ folder. Then, with the Vite in web/node_modules
// (8.x), as its own API runs it:
//   - `vite build` (minified, with a relative base) carries the engine's Worker and the engine
//     module into the built folder, and no worklet file is needed: the worklet's code comes in the
//     page's own script;
//   - the built game, served as it is, plays in headless Chrome (the browser's own autoplay rule)
//     on a page that isn't cross-origin isolated (a MessagePort, as most game hosts give) and on
//     one that is (a SharedArrayBuffer ring): play() from a click, the play state and time states
//     whose beats move on (the worklet reads the ring), and the Worker's frames the offline
//     render's, bit for bit, after the song's latency;
//   - the dev server (`vite`) serves the same game, which plays the same way: its bundle in
//     public/, whose scoped packs' paths hold an `@` (WEB-8);
//   - no error on a page or in its Worker.
// The underruns each play saw are printed, not judged: that judges speed (web-vite-play, nightly).
//
//   node e2e/web-vite.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import fs from "node:fs";
import path from "node:path";
import puppeteer from "puppeteer-core";
import { real } from "./chrome.mjs";
import { buildGame, hostGame, makeGame, playGame, viteOf } from "./vitelib.mjs";
import { check, counts } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const vite = await viteOf();
if (!vite) {
  check(false, "Vite is in web/node_modules: run (cd web && npm ci)");
  process.exit(1);
}
const game = makeGame(path.join(ROOT, "web-vite"), CLI, ENGINE);
const errors = [];
const browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--autoplay-policy=user-gesture-required"] });

/** What one play said, checked. */
function judge(got, where, isolated) {
  if (got.error) {
    check(false, `${where}: the game plays: ${got.error}`);
    return;
  }
  const moved = got.times.length >= 10 && got.times.every((b, i) => i === 0 || b > got.times[i - 1]);
  check(got.said === "" && got.play?.playing === true && got.play.beat === 0, `${where}: play() from a click plays, from beat 0: ${got.said || JSON.stringify(got.play)}`);
  check(moved && got.isolated === isolated && got.crossOriginIsolated === isolated, `${where}: the time states' beats move on, the worklet reading the ring (${got.times.length} states, to beat ${got.times.at(-1)?.toFixed(2)}; isolated: ${got.isolated})`);
  check(got.from === 0 && got.differ === -1, `${where}: the Worker's first 2 s are the offline render's f32 bits, after the song's latency${got.differ === -1 ? "" : got.differ === -2 ? ": nothing was captured" : `: frame ${got.differ} differs`}`);
  console.log(`      measured: ${got.underruns} underruns in its first ${got.heard?.toFixed(1)} s`);
}

try {
  const built = await buildGame(vite, game);
  const whole = !built.error && fs.existsSync(path.join(built.dist, "assets", built.engine ?? "-")) && fs.statSync(path.join(built.dist, "assets", built.engine)).size === fs.statSync(ENGINE).size;
  check(!built.error && built.worker && built.engine, `vite build carries the engine's Worker (${built.worker}) and the engine module (${built.engine}) into the built game${built.error ? `: ${built.error}` : ""}`);
  check(whole && built.worklets.length === 0, `and the engine module whole, and no worklet file (${built.worklets?.join(", ") || "none"}): its code is in the game's script`);

  if (!built.error) {
    const host = await hostGame(built.dist);
    try {
      for (const [mount, isolated] of [["plain", false], ["iso", true]]) {
        const where = `the built game, ${isolated ? "isolated" : "not isolated"}`;
        judge(await playGame(browser, `${host.url}/${mount}/`, { errors, where }), where, isolated);
      }
    } finally {
      await host.stop();
    }
  }

  // The dev server, as `vite` runs it.
  let server = null;
  try {
    server = await vite.createServer({ root: game, configFile: false, logLevel: "warn", server: { host: "127.0.0.1", port: 0, strictPort: false } });
    await server.listen();
    const where = "the dev server's game";
    judge(await playGame(browser, `http://127.0.0.1:${server.httpServer.address().port}/`, { errors, where }), where, false);
  } catch (e) {
    check(false, `the dev server serves the game: ${e?.message ?? e}`);
  } finally {
    await server?.close();
  }
  check(errors.length === 0, `no error on a page or in its Worker${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} finally {
  await browser.close();
}
const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
