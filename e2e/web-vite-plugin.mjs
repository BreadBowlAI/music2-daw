// A game that imports its songs with @music2/web/vite (the games note, section 6, track
// `vite-plugin`; WEB-33 to WEB-36). In a scratch folder the suite makes a small game as a developer
// would: @music2/web installed in its node_modules (the files its package.json lists, the engine
// module as js/engine.wasm), a vite.config.js that adds the plugin from `@music2/web/vite` (m2 the
// one this checkout built), a TypeScript script that imports two songs, `../audio/starter?music2`
// (templates/starter) and `../audio/bank?music2` (the sound bank core/session/tests/fixtures/bank),
// and gives both to gameAudio, which plays them from a click. Then, with the Vite in
// web/node_modules (8.x), as its own API runs it:
//   - types: tsc (web/node_modules) accepts the import as a string with the line
//     `"types": ["@music2/web/client"]`, refuses it as a number, and without that line doesn't
//     know the module; it takes music2() as a Vite plugin in a vite.config.ts;
//   - the dev server (`vite`): each import's URL is <base>@music2/<name>-<hash>/, the hash the
//     manifest's that `m2 export` writes of the song; every file of the bundle served as m2 wrote
//     it, with its type; the music and a sound effect play from a click;
//   - the starter's code changed in its folder: the page reloads by itself, with a new bundle
//     (its hash moved, the bank's didn't), which opens;
//   - its code broken: Vite's error overlay shows m2's own words, with the file and line, and the
//     page isn't reloaded; mended, the page reloads with the bundle it had;
//   - `vite build`, with base `/` and `./`: each song's files under one folder of assets/, named
//     by its manifest's hash, exactly the files m2 writes; the built game, served as it is (with
//     `./` from a folder deep in the site), plays both from a click; a song that doesn't build
//     fails the build in m2's words;
//   - no error on a page or in its Workers.
//
//   node e2e/web-vite-plugin.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import { execFileSync, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import puppeteer from "puppeteer-core";
import { real } from "./chrome.mjs";
import { viteOf } from "./vitelib.mjs";
import { REPO, check, counts } from "./weblib.mjs";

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
const TSC = path.join(REPO, "web/node_modules/typescript/bin/tsc");
const HERE = path.join(ROOT, "web-vite-plugin");
const game = path.join(HERE, "game");
const STARTER = path.join(game, "audio/starter");
const BANK = path.join(game, "audio/bank");

// The game, as a developer would have it.
fs.rmSync(HERE, { recursive: true, force: true });
const pkg = JSON.parse(fs.readFileSync(path.join(REPO, "core/web/package.json"), "utf8"));
const installed = path.join(game, "node_modules", ...pkg.name.split("/"));
fs.mkdirSync(installed, { recursive: true });
fs.copyFileSync(path.join(REPO, "core/web/package.json"), path.join(installed, "package.json"));
for (const file of pkg.files) {
  // The licences and notices are put beside the package's own files as `ci/npm.mjs` packs it
  // (WEB-30), from a release's folder, and so are the docs (WEB-37), from the guide; no bundler
  // reads them, nor the README or the example game.
  if (/^(LICENSE|THIRD-PARTY|README|docs\/|examples\/)/.test(file)) continue;
  fs.mkdirSync(path.dirname(path.join(installed, file)), { recursive: true });
  fs.copyFileSync(file === "js/engine.wasm" ? ENGINE : path.join(REPO, "core/web", file), path.join(installed, file));
}
fs.cpSync(path.join(REPO, "templates/starter"), STARTER, { recursive: true });
fs.cpSync(path.join(REPO, "core/session/tests/fixtures/bank"), BANK, { recursive: true });
const write = (file, text) => {
  fs.mkdirSync(path.dirname(path.join(game, file)), { recursive: true });
  fs.writeFileSync(path.join(game, file), text);
};
write("package.json", JSON.stringify({ name: "game", private: true, type: "module" }, null, 2));
write(
  "vite.config.js",
  `// The game's Vite config: the plugin, with the m2 this checkout built (a game leaves it out:
// the m2 @music2/web installs).
import music2 from "@music2/web/vite";

export default { plugins: [music2({ m2: process.env.M2_FOR_VITE })] };
`,
);
write("index.html", '<!doctype html>\n<html>\n<head><meta charset="utf-8"><title>A game</title></head>\n<body><button id="go">Play</button><script type="module" src="./src/main.ts"></script></body>\n</html>\n');
write(
  "src/main.ts",
  `// A game's own script: its music and its sound effects, imported as songs; played from a click.
import { gameAudio, type State } from "@music2/web";
import music from "../audio/starter?music2";
import sounds from "../audio/bank?music2";

interface Game {
  music: string;
  sounds: string;
  loaded: number;
  names: string[];
  states: State[];
  said: Promise<string> | null;
  error: string | null;
  ready: boolean;
}
const game: Game = { music, sounds, loaded: performance.timeOrigin, names: [], states: [], said: null, error: null, ready: false };
(globalThis as unknown as { game: Game }).game = game;
gameAudio({ music, sounds }).then(
  (audio) => {
    game.names = audio.sounds;
    audio.music?.on("state", (s) => game.states.push(s));
    game.ready = true;
    document.querySelector("#go")?.addEventListener("click", () => {
      game.said = audio.start().then(
        async () => {
          await audio.music?.play();
          audio.play("coin");
          return "";
        },
        (e: Error) => String(e?.message ?? e),
      );
    });
  },
  (e: Error) => (game.error = String(e?.message ?? e)),
);
`,
);
write("src/wrong.ts", 'import music from "../audio/starter?music2";\n\nexport const n: number = music;\n');
// vite.config as TypeScript, as Vite's own templates check it (skipLibCheck: Vite's own types want
// @types/node), Vite's types from web/node_modules: once as a game writes it, once with an option
// the plugin doesn't take.
const config = (options) => `import { defineConfig } from "vite";\nimport music2 from "@music2/web/vite";\n\nexport default defineConfig({ plugins: [music2(${options})] });\n`;
write("typed.config.ts", config('{ m2: "m2" }'));
write("wrong.config.ts", config('{ m3: "m2" }'));
const tsconfig = (types, files, more = {}) => JSON.stringify({ compilerOptions: { target: "es2022", module: "esnext", moduleResolution: "bundler", lib: ["es2022", "dom"], strict: true, noEmit: true, skipLibCheck: false, types, ...more }, files });
const VITE_TYPES = { skipLibCheck: true, paths: { vite: [path.join(REPO, "web/node_modules/vite/dist/node/index.d.ts")] } };

/** What tsc says of the game with `types` and `files`: { status, out }. */
function tsc(types, files, more) {
  write("tsconfig.json", tsconfig(types, files, more));
  const r = spawnSync(process.execPath, [TSC, "-p", path.join(game, "tsconfig.json")], { encoding: "utf8", timeout: 120_000 });
  return { status: r.status, out: `${r.stdout}${r.stderr}`.trim() };
}

/** What `m2 export` writes of `song`, in a folder of its own: { dir, hash, files }. */
let exports = 0;
function exported(song) {
  const dir = path.join(HERE, `export-${++exports}`);
  execFileSync(CLI, ["export", song, "--web", dir], { stdio: ["ignore", "ignore", "inherit"] });
  const walk = (d, r = "") => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(d, e.name), `${r}${e.name}/`) : [`${r}${e.name}`]));
  const hash = crypto.createHash("sha256").update(fs.readFileSync(path.join(dir, "m2web.json"))).digest("hex").slice(0, 8);
  return { dir, hash, files: walk(dir).sort() };
}

const ORIGINAL = fs.readFileSync(path.join(STARTER, "song.ts"), "utf8");
const QUIETER = ORIGINAL.replace("hook: { in: hook.out, db: db(4) },", "hook: { in: hook.out, db: db(1) },");
const BROKEN = ORIGINAL.replace("hook: { in: hook.out, db: db(4) },", "hook: { in: hook.out, db: db(4) }, oops: nope.out,");
if (QUIETER === ORIGINAL || BROKEN === ORIGINAL) {
  check(false, "templates/starter's song.ts has the line the suite changes: hook: { in: hook.out, db: db(4) },");
  process.exit(1);
}
const starter = exported(STARTER);
const bank = exported(BANK);
process.env.M2_FOR_VITE = CLI;

const errors = [];
const browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--autoplay-policy=user-gesture-required"] });

/** A page of `browser` at `url`, its errors and its Workers' into `errors`, named by `where`. */
async function page(url, where) {
  const p = await browser.newPage();
  p.on("console", (m) => m.type() === "error" && errors.push(`${where}: ${m.text()}`));
  p.on("pageerror", (e) => errors.push(`${where}: ${e}`));
  p.on("workercreated", (w) => w.on("console", (m) => m.type() === "error" && errors.push(`${where}, Worker: ${m.text()}`)));
  await p.goto(url);
  return p;
}

/** The game in `p` once it opened its songs, or why it didn't: { music, sounds, loaded, names }. */
async function opened(p) {
  const ok = await p.waitForFunction(() => globalThis.game?.ready || globalThis.game?.error, { timeout: 60_000 }).then(
    () => p.evaluate(() => globalThis.game.error ?? ""),
    (e) => `the songs didn't open in 60 s (${e.message})`,
  );
  if (ok) return { error: ok };
  return p.evaluate(() => ({ music: game.music, sounds: game.sounds, loaded: game.loaded, names: game.names }));
}

/** A click on Play, and what the game did: the music's play and time states, the sound's start. */
async function played(p, where) {
  await p.click("#go");
  const got = await p.evaluate(async () => {
    const g = globalThis.game;
    const until = async (f, ms) => {
      const t0 = performance.now();
      while (!f() && performance.now() - t0 < ms) await new Promise((r) => setTimeout(r, 10));
      return f();
    };
    await until(() => g.said, 5000);
    const said = g.said ? await g.said : "the click did nothing";
    await until(() => g.states.filter((s) => s.why === "time").length >= 5, 20000);
    const times = g.states.filter((s) => s.why === "time").map((s) => s.beat);
    return { said, play: g.states.find((s) => s.why === "play")?.playing === true, times };
  });
  const moved = got.times.length >= 5 && got.times.every((b, i) => i === 0 || b > got.times[i - 1]);
  check(got.said === "" && got.play && moved, `${where}: from a click the music plays (its time states move on: ${got.times.length}, to beat ${got.times.at(-1)?.toFixed(2)}) and a sound effect starts${got.said ? `: ${got.said}` : ""}`);
}

try {
  // Types (WEB-36).
  const typed = tsc(["@music2/web/client"], ["src/main.ts"]);
  check(typed.status === 0, `tsc accepts the game's imports of ?music2 as strings, with "types": ["@music2/web/client"]${typed.out ? `: ${typed.out}` : ""}`);
  const wrong = tsc(["@music2/web/client"], ["src/wrong.ts"]);
  check(wrong.status !== 0 && /TS2322: Type 'string' is not assignable to type 'number'/.test(wrong.out), `and refuses one as a number: ${wrong.out.split("\n")[0]}`);
  const untyped = tsc([], ["src/wrong.ts"]);
  check(untyped.status !== 0 && /TS2307: Cannot find module '\.\.\/audio\/starter\?music2'/.test(untyped.out), `and without the line, doesn't know the module: ${untyped.out.split("\n")[0]}`);
  fs.rmSync(path.join(game, "src/wrong.ts"));
  const plugin = tsc([], ["typed.config.ts"], VITE_TYPES);
  const unknown = tsc([], ["wrong.config.ts"], VITE_TYPES);
  check(
    plugin.status === 0 && unknown.status !== 0 && /TS2353: .*'m3' does not exist in type 'Music2Options'/.test(unknown.out),
    `tsc takes music2() as one of Vite's plugins in vite.config.ts, and refuses an option it doesn't take (${plugin.out || "no error"}; ${unknown.out.split("\n")[0]})`,
  );
  for (const f of ["typed.config.ts", "wrong.config.ts", "tsconfig.json"]) fs.rmSync(path.join(game, f));

  // The dev server (WEB-33, WEB-34).
  let server = null;
  try {
    server = await vite.createServer({ root: game, configFile: path.join(game, "vite.config.js"), logLevel: "silent", server: { host: "127.0.0.1", port: 0, strictPort: false } });
    await server.listen();
    const base = `http://127.0.0.1:${server.httpServer.address().port}`;
    const p = await page(`${base}/`, "the dev server's game");
    try {
      const first = await opened(p);
      check(!first.error && first.music === `/@music2/starter-${starter.hash}/` && first.sounds === `/@music2/bank-${bank.hash}/`, `the dev server: each import is its bundle's URL, <base>@music2/<name>-<the manifest's hash>/ (${first.error ?? `${first.music}, ${first.sounds}`})`);
      check(JSON.stringify(first.names) === JSON.stringify(["coin", "hit", "jump"]), `gameAudio opened both: the music, and the bank's sounds (${first.names?.join(", ")})`);
      let same = 0;
      const types = new Set();
      const differ = [];
      for (const [song, url] of [[starter, first.music], [bank, first.sounds]]) {
        for (const f of song.files) {
          const r = await fetch(`${base}${url}${f.split("/").map(encodeURIComponent).join("/")}`);
          const body = Buffer.from(await r.arrayBuffer());
          const want = f.endsWith(".json") ? "application/json" : f.endsWith(".wasm") ? "application/wasm" : f.endsWith(".toml") || f === "music2.lock" ? "application/toml" : null;
          if (r.status === 200 && body.equals(fs.readFileSync(path.join(song.dir, f))) && (!want || r.headers.get("content-type") === want)) same++;
          else differ.push(`${f} (${r.status}, ${r.headers.get("content-type")})`);
          types.add(r.headers.get("content-type"));
        }
      }
      const all = starter.files.length + bank.files.length;
      check(same === all && types.has("application/wasm") && types.has("application/json"), `the dev server serves every file of both bundles as m2 wrote it, each with its type (${same} of ${all}: ${[...types].join(", ")})${differ.length ? `: ${differ.slice(0, 3).join(", ")}` : ""}`);
      await played(p, "the dev server's game");

      // The starter's code changed in its folder: the page reloads by itself, with a new bundle.
      fs.writeFileSync(path.join(STARTER, "song.ts"), QUIETER);
      const quieter = exported(STARTER);
      const reloaded = await p.waitForFunction((loaded) => globalThis.game && globalThis.game.loaded !== loaded, { timeout: 20_000 }, first.loaded).then(
        () => opened(p),
        () => ({ error: "the page didn't reload in 20 s" }),
      );
      check(!reloaded.error && quieter.hash !== starter.hash && reloaded.music === `/@music2/starter-${quieter.hash}/` && reloaded.sounds === first.sounds, `the starter's code changed: the page reloads by itself, with the new bundle (${first.music} to ${reloaded.error ?? reloaded.music}; the bank's the same)`);

      // Broken: m2's words in Vite's error overlay, and no reload.
      const before = await p.evaluate(() => globalThis.game.loaded);
      fs.writeFileSync(path.join(STARTER, "song.ts"), BROKEN);
      const said = spawnSync(CLI, ["export", STARTER, "--web", path.join(HERE, "broken")], { encoding: "utf8" }).stderr.trim();
      const overlay = await p
        .waitForFunction(() => document.querySelector("vite-error-overlay")?.shadowRoot?.textContent, { timeout: 20_000 })
        .then(() => p.evaluate(() => ({ text: document.querySelector("vite-error-overlay").shadowRoot.textContent, file: document.querySelector("vite-error-overlay").shadowRoot.querySelector(".file")?.textContent ?? "" })))
        .catch(() => null);
      const line = /song\.ts:(\d+):(\d+):/.exec(said);
      check(
        overlay !== null && said.includes("nope is not defined") && said.split("\n").every((l) => overlay.text.includes(l)) && overlay.text.includes("Fix the song in audio/starter and save it"),
        `its code broken: Vite's error overlay shows m2's own words (${said.split("\n")[0]})${overlay ? "" : ": no overlay in 20 s"}`,
      );
      check(overlay !== null && line !== null && overlay.file.endsWith(`audio/starter/song.ts:${line[1]}:${line[2]}`), `with the file, line and column m2 names (${overlay?.file})`);
      check((await p.evaluate(() => globalThis.game.loaded)) === before, "and the page isn't reloaded: it keeps the song it has");

      // Mended: the page reloads, the overlay gone, with the bundle it had.
      fs.writeFileSync(path.join(STARTER, "song.ts"), ORIGINAL);
      const mended = await p.waitForFunction((loaded) => globalThis.game && globalThis.game.loaded !== loaded, { timeout: 20_000 }, before).then(
        () => opened(p),
        () => ({ error: "the page didn't reload in 20 s" }),
      );
      const gone = await p.evaluate(() => !document.querySelector("vite-error-overlay"));
      check(!mended.error && gone && mended.music === first.music, `mended: the page reloads, the overlay gone, with the bundle it had (${mended.error ?? mended.music})`);
      await played(p, "the dev server's game, reloaded");
    } finally {
      await p.close();
    }
  } catch (e) {
    check(false, `the dev server serves the game: ${e?.stack ?? e}`);
  } finally {
    await server?.close();
  }
  const left = fs.existsSync(path.join(game, "node_modules/.vite/music2")) ? fs.readdirSync(path.join(game, "node_modules/.vite/music2")) : [];
  check(left.length === 0, `the dev server closed: its exports are gone from Vite's cache folder (${left.join(", ") || "none left"})`);

  // vite build, with base / and ./ (WEB-35).
  for (const [base, mount] of [["/", "/"], ["./", "/deep/game/"]]) {
    const dist = path.join(HERE, `dist-${base === "/" ? "root" : "relative"}`);
    let built = null;
    try {
      await vite.build({ root: game, configFile: path.join(game, "vite.config.js"), base, logLevel: "silent", build: { outDir: dist, emptyOutDir: true } });
      built = fs.readdirSync(path.join(dist, "assets"), { withFileTypes: true });
    } catch (e) {
      check(false, `vite build with base ${base}: ${e?.message ?? e}`);
      continue;
    }
    const folders = built.filter((e) => e.isDirectory()).map((e) => e.name).sort();
    const want = [`bank-${bank.hash}`, `starter-${starter.hash}`];
    let whole = true;
    for (const [song, name] of [[bank, want[0]], [starter, want[1]]]) {
      const at = path.join(dist, "assets", name);
      if (!fs.existsSync(at)) {
        whole = false;
        continue;
      }
      const walk = (d, r = "") => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(d, e.name), `${r}${e.name}/`) : [`${r}${e.name}`]));
      const files = walk(at).sort();
      whole &&= JSON.stringify(files) === JSON.stringify(song.files) && files.every((f) => fs.readFileSync(path.join(at, f)).equals(fs.readFileSync(path.join(song.dir, f))));
    }
    check(JSON.stringify(folders) === JSON.stringify(want) && whole, `vite build, base ${base}: each song's files under one folder of assets/ named by its manifest's hash, exactly the files m2 writes (${folders.join(", ")})`);

    const host = await serve(dist, mount);
    const p = await page(`${host.url}${mount}`, `the built game, base ${base}`);
    try {
      const got = await opened(p);
      const music = base === "/" ? `/assets/starter-${starter.hash}/` : `${host.url}${mount}assets/starter-${starter.hash}/`;
      check(!got.error && got.music === music && got.sounds === music.replace(`starter-${starter.hash}`, `bank-${bank.hash}`), `the built game, base ${base}, served from ${mount}: each import is its folder's URL (${got.error ?? got.music})`);
      if (!got.error) await played(p, `the built game, base ${base}`);
    } finally {
      await p.close();
      await host.stop();
    }
  }

  // A song that doesn't build fails the build, in m2's words.
  fs.writeFileSync(path.join(STARTER, "song.ts"), BROKEN);
  const said = spawnSync(CLI, ["export", STARTER, "--web", path.join(HERE, "broken-build")], { encoding: "utf8" }).stderr.trim();
  const failed = await vite.build({ root: game, configFile: path.join(game, "vite.config.js"), logLevel: "silent", build: { outDir: path.join(HERE, "dist-broken"), emptyOutDir: true } }).then(
    () => null,
    (e) => String(e?.message ?? e),
  );
  fs.writeFileSync(path.join(STARTER, "song.ts"), ORIGINAL);
  const once = failed?.split("Fix the song in audio/starter and build again. m2 export said:").length === 2 && failed.split(said.split("\n")[0]).length === 2;
  check(failed !== null && once && said.split("\n").every((l) => failed.includes(l)), `vite build of a song that doesn't build fails in m2's words, said once: ${failed?.split("\n").filter((l) => /Fix the song|nope/.test(l)).join(" / ")}`);

  check(errors.length === 0, `no error on a page or in its Workers${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} finally {
  await browser.close();
}

/** The built game at `dist`, served as it is from `mount` of a site on this computer. */
async function serve(dist, mount) {
  const types = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".wasm": "application/wasm" };
  const host = http.createServer((req, res) => {
    const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
    if (!url.startsWith(mount) || url.split("/").includes("..")) return res.writeHead(404).end();
    let file = path.join(dist, url.slice(mount.length));
    if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, "index.html");
    if (!fs.existsSync(file)) return res.writeHead(404).end();
    const body = fs.readFileSync(file);
    res.writeHead(200, { "Content-Type": types[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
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

const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
