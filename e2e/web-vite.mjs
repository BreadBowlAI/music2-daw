// @music2/web in a game built by a bundler (the games note, section 4, track `web-ground`;
// WEB-16). In a scratch folder the suite makes a small game as a developer would: @music2/web
// installed in its node_modules (the files its package.json lists, the engine module as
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
//   - the dev server (`vite`) serves the same game, which plays the same way;
//   - no error on a page or in its Worker.
// The underruns each play saw are printed, not judged: that judges speed (web-play, nightly).
//
//   node e2e/web-vite.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { pathToFileURL } from "node:url";
import puppeteer from "puppeteer-core";
import { real } from "./chrome.mjs";
import { REPO, bundles, check, counts } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const VITE = path.join(REPO, "web/node_modules/vite/dist/node/index.js");
if (!fs.existsSync(VITE)) {
  check(false, `Vite is in web/node_modules: run (cd web && npm ci)`);
  process.exit(1);
}
const vite = await import(pathToFileURL(VITE).href);
const work = path.join(ROOT, "web-vite");
const dir = bundles(CLI, work, ["templates/starter"]);

// The game, as a developer would have it.
const game = path.join(work, "game");
fs.rmSync(game, { recursive: true, force: true });
const pkg = JSON.parse(fs.readFileSync(path.join(REPO, "core/web/package.json"), "utf8"));
const installed = path.join(game, "node_modules", ...pkg.name.split("/"));
fs.mkdirSync(installed, { recursive: true });
fs.copyFileSync(path.join(REPO, "core/web/package.json"), path.join(installed, "package.json"));
for (const file of pkg.files) {
  fs.mkdirSync(path.dirname(path.join(installed, file)), { recursive: true });
  fs.copyFileSync(file === "js/engine.wasm" ? ENGINE : path.join(REPO, "core/web", file), path.join(installed, file));
}
fs.writeFileSync(path.join(game, "package.json"), JSON.stringify({ name: "game", private: true, type: "module" }, null, 2));
fs.writeFileSync(
  path.join(game, "index.html"),
  '<!doctype html>\n<html>\n<head><meta charset="utf-8"><title>A game</title></head>\n<body><button id="go">Play</button><script type="module" src="./src/main.js"></script></body>\n</html>\n',
);
fs.mkdirSync(path.join(game, "src"));
fs.writeFileSync(
  path.join(game, "src/main.js"),
  `// A game's own script: the music opened as the game loads, played from the first click.
import { open } from "@music2/web";

const game = { song: null, states: [], said: null, error: null };
globalThis.game = game;
open(new URL("./music/", location.href).href).then(
  (song) => {
    game.song = song;
    song.on("state", (s) => game.states.push(s));
    document.querySelector("#go").addEventListener("click", () => {
      game.said = song.play().then(
        () => "",
        (e) => String(e?.message ?? e),
      );
    });
  },
  (e) => (game.error = String(e?.message ?? e)),
);
`,
);
fs.cpSync(path.join(dir, "templates-starter"), path.join(game, "public/music"), { recursive: true });

const errors = [];
const browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--autoplay-policy=user-gesture-required"] });

/** The game at `url` in a new page: opened, its first 2 s of the Worker's frames captured, played
 * from a click, and held against the offline render; what it said. */
async function play(url, where) {
  const p = await browser.newPage();
  p.on("console", (m) => m.type() === "error" && errors.push(`${where}: ${m.text()}`));
  p.on("pageerror", (e) => errors.push(`${where}: ${e}`));
  p.on("workercreated", (w) => w.on("console", (m) => m.type() === "error" && errors.push(`${where}, Worker: ${m.text()}`)));
  try {
    await p.goto(url);
    const ready = await p.waitForFunction(() => globalThis.game?.song || globalThis.game?.error, { timeout: 60_000 }).then(
      () => p.evaluate(() => globalThis.game.error ?? ""),
      (e) => `the song didn't open in 60 s (${e.message})`,
    );
    if (ready) return { error: ready };
    const frames = 2 * 48000;
    await p.evaluate((frames) => {
      const tap = globalThis.game.song[Symbol.for("@music2/web tap")];
      globalThis.capture = tap.capture(tap.latency + frames);
    }, frames);
    await p.click("#go");
    return await p.evaluate(async (frames) => {
      const g = globalThis.game;
      const until = async (f, ms) => {
        const t0 = performance.now();
        while (!f() && performance.now() - t0 < ms) await new Promise((r) => setTimeout(r, 10));
        return f();
      };
      await until(() => g.said, 5000);
      const said = await g.said;
      const tap = g.song[Symbol.for("@music2/web tap")];
      await until(() => g.states.filter((s) => s.why === "time").length >= 10, 20000);
      const [left, right, from] = await Promise.race([globalThis.capture, new Promise((r) => setTimeout(() => r([null, null, null]), 20000))]);
      const times = g.states.filter((s) => s.why === "time").map((s) => s.beat);
      const play = g.states.find((s) => s.why === "play");
      const late = tap.latency;
      let differ = left ? -1 : -2;
      if (left) {
        const [sl, sr] = await tap.stream({ from: 0, frames });
        const bits = (a) => new Uint32Array(a.buffer, a.byteOffset, a.length);
        const [ll, lr, el, er] = [bits(left), bits(right), bits(sl), bits(sr)];
        for (let i = 0; i < frames && differ < 0; i++) if (ll[late + i] !== el[i] || lr[late + i] !== er[i]) differ = i;
      }
      const underruns = g.states.at(-1)?.underruns;
      const isolated = g.states.at(-1)?.isolated;
      await g.song.close();
      return { said, play: play && { beat: play.beat, playing: play.playing }, times, from, differ, underruns, isolated, crossOriginIsolated: globalThis.crossOriginIsolated };
    }, frames);
  } catch (e) {
    return { error: String(e?.message ?? e) };
  } finally {
    await p.close();
  }
}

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
  console.log(`      measured: ${got.underruns} underruns in its first ${got.times.length} tenths of a second`);
}

try {
  // vite build, as the game's own build would run it.
  const dist = path.join(game, "dist");
  let built = "";
  try {
    await vite.build({ root: game, base: "./", configFile: false, logLevel: "warn", build: { outDir: dist, emptyOutDir: true } });
  } catch (e) {
    built = String(e?.message ?? e);
  }
  const files = built ? [] : fs.readdirSync(path.join(dist, "assets"));
  const worker = files.find((f) => /^worker.*\.js$/.test(f));
  const engine = files.find((f) => /^engine.*\.wasm$/.test(f));
  const worklets = files.filter((f) => /worklet/.test(f));
  check(!built && worker && engine, `vite build carries the engine's Worker (${worker}) and the engine module (${engine}) into the built game${built ? `: ${built}` : ""}`);
  check(!built && worklets.length === 0 && fs.statSync(path.join(dist, "assets", engine ?? "")).size === fs.statSync(ENGINE).size, `and the engine module whole, and no worklet file (${worklets.join(", ") || "none"}): its code is in the game's script`);

  // The built game, served as it is: at /plain/ without COOP and COEP, at /iso/ with them.
  const isolatedHeaders = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
  const types = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".wasm": "application/wasm" };
  const host = http.createServer((req, res) => {
    const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
    const [, mount, ...rest] = url.split("/");
    if (rest.includes("..") || (mount !== "plain" && mount !== "iso")) return res.writeHead(404).end();
    let file = path.join(dist, ...rest);
    if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, "index.html");
    if (!fs.existsSync(file)) return res.writeHead(404).end();
    const body = fs.readFileSync(file);
    res.writeHead(200, { ...(mount === "iso" ? isolatedHeaders : {}), "Content-Type": types[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
  });
  await new Promise((r) => host.listen(0, "127.0.0.1", r));
  const at = `http://127.0.0.1:${host.address().port}`;
  try {
    judge(await play(`${at}/plain/`, "the built game, not isolated"), "the built game, not isolated", false);
    judge(await play(`${at}/iso/`, "the built game, isolated"), "the built game, isolated", true);
  } finally {
    await new Promise((r) => {
      host.close(r);
      host.closeAllConnections();
    });
  }

  // The dev server, as `vite` runs it.
  let server = null;
  try {
    server = await vite.createServer({ root: game, configFile: false, logLevel: "warn", server: { host: "127.0.0.1", port: 0, strictPort: false } });
    await server.listen();
    const dev = `http://127.0.0.1:${server.httpServer.address().port}/`;
    judge(await play(dev, "the dev server's game"), "the dev server's game", false);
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
