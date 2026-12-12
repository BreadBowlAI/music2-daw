// What the suites of a game built by a bundler share (web-vite, web-vite-play; the games note,
// section 4, track `web-ground`; WEB-16): a small game made in a scratch folder as a developer
// would, with @music2/web installed in its node_modules and templates/starter's web bundle in its
// public/ folder; the Vite in web/node_modules, run by its own API; a static host for the built
// game; and a play of it in a page, from a click.
//
//   const vite = await viteOf()                 Vite's API, or null (then `(cd web && npm ci)`)
//   installWeb(game, engine)                    @music2/web in <game>/node_modules (web-bundlers too)
//   const game = makeGame(root, cli, engine)    the game's folder
//   const built = await buildGame(vite, game)   { dist, worker, engine, worklets } or { error }
//   const host = await hostGame(dist)           { url, stop }: the built game at /plain/ (no COOP,
//                                               no COEP) and at /iso/ (cross-origin isolated)
//   const got = await playGame(browser, url, { seconds, errors, where })
//                                               the game opened, played from a click for `seconds`
//                                               of the song, its first 2 s of the Worker's frames
//                                               held against the offline render
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { REPO, bundles } from "./weblib.mjs";

/** Vite's API, from web/node_modules: null when it isn't installed. */
export async function viteOf() {
  const at = path.join(REPO, "web/node_modules/vite/dist/node/index.js");
  return fs.existsSync(at) ? import(pathToFileURL(at).href) : null;
}

/** @music2/web installed in `<game>/node_modules`, as npm would: its package.json, and the files it
 * lists that a page or the launcher reads (js/, bin/), the engine module as js/engine.wasm. The
 * installed package's folder. */
export function installWeb(game, engine) {
  const pkg = JSON.parse(fs.readFileSync(path.join(REPO, "core/web/package.json"), "utf8"));
  const installed = path.join(game, "node_modules", ...pkg.name.split("/"));
  fs.mkdirSync(installed, { recursive: true });
  fs.copyFileSync(path.join(REPO, "core/web/package.json"), path.join(installed, "package.json"));
  for (const file of pkg.files) {
    // The licences and notices are put beside the package's own files as `ci/npm.mjs` packs it
    // (WEB-30), from a release's folder; no bundler reads them.
    if (!file.startsWith("js/") && !file.startsWith("bin/")) continue;
    fs.mkdirSync(path.dirname(path.join(installed, file)), { recursive: true });
    fs.copyFileSync(file === "js/engine.wasm" ? engine : path.join(REPO, "core/web", file), path.join(installed, file));
  }
  return installed;
}

/** The game, as a developer would have it, in `<root>/game`: its folder. */
export function makeGame(root, cli, engine) {
  const dir = bundles(cli, root, ["templates/starter"]);
  const game = path.join(root, "game");
  fs.rmSync(game, { recursive: true, force: true });
  installWeb(game, engine);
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
  return game;
}

/** `vite build` of the game, minified, with a relative base, as the game's own build would run
 * it: what it made. */
export async function buildGame(vite, game) {
  const dist = path.join(game, "dist");
  try {
    await vite.build({ root: game, base: "./", configFile: false, logLevel: "warn", build: { outDir: dist, emptyOutDir: true } });
  } catch (e) {
    return { error: String(e?.message ?? e) };
  }
  const files = fs.readdirSync(path.join(dist, "assets"));
  return {
    dist,
    worker: files.find((f) => /^worker.*\.js$/.test(f)),
    engine: files.find((f) => /^engine.*\.wasm$/.test(f)),
    worklets: files.filter((f) => /worklet/.test(f)),
  };
}

/** The built game, served as it is: at /plain/ without COOP and COEP, at /iso/ with them. */
export async function hostGame(dist) {
  const isolated = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
  const types = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".wasm": "application/wasm" };
  const host = http.createServer((req, res) => {
    const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
    const [, mount, ...rest] = url.split("/");
    if (rest.includes("..") || (mount !== "plain" && mount !== "iso")) return res.writeHead(404).end();
    let file = path.join(dist, ...rest);
    if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, "index.html");
    if (!fs.existsSync(file)) return res.writeHead(404).end();
    const body = fs.readFileSync(file);
    res.writeHead(200, { ...(mount === "iso" ? isolated : {}), "Content-Type": types[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
  });
  await new Promise((r) => host.listen(0, "127.0.0.1", r));
  return {
    url: `http://127.0.0.1:${host.address().port}`,
    stop: () =>
      new Promise((r) => {
        host.close(r);
        host.closeAllConnections();
      }),
  };
}

/** The game at `url` in a new page of `browser`: opened, its first 2 s of the Worker's frames
 * captured, played from a click until `seconds` of the song were heard, and held against the
 * offline render. Errors on the page or in its Worker go to `errors`, named by `where`. */
export async function playGame(browser, url, { seconds = 1.6, errors, where }) {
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
    return await p.evaluate(
      async (frames, seconds) => {
        const g = globalThis.game;
        const until = async (f, ms) => {
          const t0 = performance.now();
          while (!f() && performance.now() - t0 < ms) await new Promise((r) => setTimeout(r, 10));
          return f();
        };
        await until(() => g.said, 5000);
        const said = await g.said;
        const tap = g.song[Symbol.for("@music2/web tap")];
        // Bounded: the song's seconds in real time, and 20 s more at most.
        await until(() => g.states.some((s) => s.why === "time" && s.seconds >= seconds), 1000 * seconds + 20000);
        const [left, right, from] = await Promise.race([globalThis.capture, new Promise((r) => setTimeout(() => r([null, null, null]), 20000))]);
        const times = g.states.filter((s) => s.why === "time");
        const play = g.states.find((s) => s.why === "play");
        const late = tap.latency;
        let differ = left ? -1 : -2;
        if (left) {
          const [sl, sr] = await tap.stream({ from: 0, frames });
          const bits = (a) => new Uint32Array(a.buffer, a.byteOffset, a.length);
          const [ll, lr, el, er] = [bits(left), bits(right), bits(sl), bits(sr)];
          for (let i = 0; i < frames && differ < 0; i++) if (ll[late + i] !== el[i] || lr[late + i] !== er[i]) differ = i;
        }
        const last = times.at(-1);
        await g.song.close();
        return {
          said,
          play: play && { beat: play.beat, playing: play.playing },
          times: times.map((s) => s.beat),
          heard: last?.seconds,
          from,
          differ,
          underruns: last?.underruns,
          isolated: last?.isolated,
          crossOriginIsolated: globalThis.crossOriginIsolated,
        };
      },
      frames,
      seconds,
    );
  } catch (e) {
    return { error: String(e?.message ?? e) };
  } finally {
    await p.close();
  }
}
