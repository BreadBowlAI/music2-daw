#!/usr/bin/env node
// ci/vite-test.mjs: the cases of @music2/web/vite that need no build and no Vite (WEB-33 to
// WEB-36): the plugin's hooks called as Vite calls them, with a stand-in for m2 (a Node script that
// writes a small bundle, or fails as m2 does when the song doesn't build) and a stand-in for Vite's
// dev server (its watcher, its messages to the page, its module graph). ci/pr.sh lint runs it
// ("vite plugin"); the browser suite web-vite-plugin runs the plugin in Vite itself.
//
//   node --test ci/vite-test.mjs
//
// In short: resolve and load; the URL with each base; the files served with their types; the
// changes that export again, after 100 ms of quiet, one export at a time, and reload the page; an
// export that fails, in m2's words with its file and line; m2 found as the launcher finds it; the
// package's exports and types. Node's own modules only.

import assert from "node:assert/strict";
import crypto from "node:crypto";
import { EventEmitter } from "node:events";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";

import { here, missing, packageFor } from "../core/web/bin/launch.mjs";
import music2 from "../core/web/js/vite.mjs";
import { manifest } from "./npm.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const WEB = path.join(ROOT, "core/web");
const web = JSON.parse(fs.readFileSync(path.join(WEB, "package.json"), "utf8"));
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "m2-vite-test-"));
process.on("exit", () => fs.rmSync(scratch, { recursive: true, force: true }));

// A stand-in for m2: `m2 export <song> --web <out>`. Each run is a line of $M2_STAND_IN_LOG:
// { song, out, start, end }. It waits $M2_STAND_IN_SLOW ms first. A song with a file BROKEN fails
// as m2 does when the song's code doesn't build; one with SAMPLE warns as m2 does of a sample's
// licence; one with WARNED too says a warning of another file before its error. The bundle's
// manifest holds the hash of song.ts, so it moves when the code does.
const STAND_IN = `#!/usr/bin/env node
const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");
const [cmd, song, flag, out] = process.argv.slice(2);
const start = Date.now();
const slow = Number(process.env.M2_STAND_IN_SLOW || 0);
if (slow) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, slow);
const log = (ok) => fs.appendFileSync(process.env.M2_STAND_IN_LOG, JSON.stringify({ song, out, start, end: Date.now(), ok }) + "\\n");
if (cmd !== "export" || flag !== "--web") { console.error("usage: m2 export <project> --web <folder>"); process.exit(2); }
if (fs.existsSync(path.join(song, "BROKEN"))) {
  log(false);
  // As m2 does: what needs attention first (a warning, here of another file), then the errors.
  if (fs.existsSync(path.join(song, "WARNED"))) process.stderr.write("warning: data/arrangement.json:1:2: the tempo is odd [data.odd]\\n");
  process.stderr.write("error: song.ts:3:7: nope is not defined [code.build]\\nerror: 1 problem found\\n");
  process.exit(1);
}
const code = fs.readFileSync(path.join(song, "song.ts"));
const files = {
  "ir.json": code,
  "music2.toml": fs.readFileSync(path.join(song, "music2.toml")),
  "music2.lock": "# the lock\\n",
  "data/arrangement.json": fs.readFileSync(path.join(song, "data/arrangement.json")),
  "packs/@m2/core/1.0.0/kernels/core.wasm": Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]),
  "assets/kick.wav": "RIFF",
  "assets/odd.xyz": "?",
};
fs.mkdirSync(out, { recursive: true });
const listed = [];
for (const [p, body] of Object.entries(files)) {
  fs.mkdirSync(path.dirname(path.join(out, p)), { recursive: true });
  fs.writeFileSync(path.join(out, p), body);
  listed.push({ path: p, size: Buffer.byteLength(body), sha256: crypto.createHash("sha256").update(body).digest("hex") });
}
fs.writeFileSync(path.join(out, "m2web.json"), JSON.stringify({ format: 1, files: listed }));
if (fs.existsSync(path.join(song, "SAMPLE"))) {
  process.stderr.write("warning: 1 sample goes into the bundle, and anyone who opens the page can download it. Their licences:\\n  assets/kick.wav: no licence on record\\n");
}
log(true);
console.log("exported a song to " + out);
`;

/** A program at `file` with `text`, run as m2. */
function program(file, text) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text, { mode: 0o755 });
  return file;
}
const M2 = program(path.join(scratch, "bin/m2"), STAND_IN);

let games = 0;
/** A game's folder, with the songs `names` in its audio/ folder: { root, song(name), log }. */
function game(names = ["music"]) {
  const root = path.join(scratch, `game-${++games}`);
  for (const name of names) {
    const s = path.join(root, "audio", name);
    fs.mkdirSync(path.join(s, "data"), { recursive: true });
    fs.mkdirSync(path.join(s, ".music2"), { recursive: true });
    fs.writeFileSync(path.join(s, "music2.toml"), `[project]\nname = "${name}"\n`);
    fs.writeFileSync(path.join(s, "song.ts"), '// A song.\nimport { song } from "@m2/core";\nexport default song(() => master(mixer({})));\n');
    fs.writeFileSync(path.join(s, "data/arrangement.json"), '{"tempo": [{"beat": 0, "bpm": 120}]}\n');
  }
  fs.mkdirSync(path.join(root, "src"), { recursive: true });
  const log = path.join(root, "m2.log");
  fs.writeFileSync(log, "");
  process.env.M2_STAND_IN_LOG = log;
  process.env.M2_STAND_IN_SLOW = "0";
  return { root, song: (name = names[0]) => path.join(root, "audio", name), runs: () => fs.readFileSync(log, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)) };
}

/** Vite's logger, keeping what is said. */
function logger() {
  const said = { info: [], warn: [], error: [] };
  return {
    said,
    info: (m) => said.info.push(m),
    warn: (m) => said.warn.push(m),
    warnOnce: (m) => said.warn.push(m),
    error: (m) => said.error.push(m),
    clearScreen() {},
    hasErrorLogged: () => false,
    hasWarned: false,
  };
}

/** The resolved config Vite gives configResolved. */
function resolved(root, { command, base = "/", assetsDir = "assets", headers = {} }) {
  return { root, base, command, cacheDir: path.join(root, "node_modules/.vite"), build: { assetsDir }, server: { headers }, logger: logger() };
}

/** The plugin in `vite build` of `root`: its hooks' `this`, which keeps the files emitted. */
function building(root, options = {}, config = {}) {
  const plugin = music2({ m2: M2, ...options });
  const c = resolved(root, { command: "build", ...config });
  plugin.configResolved(c);
  const emitted = [];
  const watched = [];
  const ctx = {
    emitFile: (f) => {
      emitted.push(f);
      return `ref${String(emitted.length).padStart(19, "0")}`;
    },
    addWatchFile: (f) => watched.push(f),
  };
  return { plugin, config: c, emitted, watched, ctx, load: (id) => plugin.load.call(ctx, id) };
}

/** The plugin in Vite's dev server of `root`, a stand-in for the server: what it sent the page,
 * the modules it made load again, and its middleware served over http on this computer. */
async function serving(root, options = {}, config = {}) {
  const plugin = music2({ m2: M2, ...options });
  const c = resolved(root, { command: "serve", ...config });
  plugin.configResolved(c);
  const sent = [];
  const invalidated = [];
  const watched = [];
  const watcher = new EventEmitter();
  watcher.add = (p) => watched.push(...[p].flat());
  const graph = { getModuleById: (id) => ({ id }), invalidateModule: (m) => invalidated.push(m.id) };
  const middlewares = [];
  const server = { config: c, watcher, ws: { send: (m) => sent.push(m) }, environments: { client: { moduleGraph: graph } }, middlewares: { use: (f) => middlewares.push(f) } };
  const post = plugin.configureServer(server);
  if (typeof post === "function") await post();
  assert.equal(middlewares.length, 1, "one middleware");
  const http_ = http.createServer((req, res) => middlewares[0](req, res, () => res.writeHead(418).end("next")));
  await new Promise((r) => http_.listen(0, "127.0.0.1", r));
  const url = `http://127.0.0.1:${http_.address().port}`;
  const ctx = { addWatchFile() {} };
  return {
    plugin,
    config: c,
    sent,
    invalidated,
    watched,
    url,
    /** Says the file `f` was `event`ed, as Vite's watcher does. */
    touch: (f, event = "change") => watcher.emit(event, f),
    load: (id) => plugin.load.call(ctx, id),
    async close() {
      await plugin.closeBundle?.();
      await new Promise((r) => http_.close(r));
    },
  };
}

/** Resolves once `ok()` is true; rejects after `ms`. */
async function until(ok, ms, what) {
  const end = Date.now() + ms;
  while (!ok()) {
    if (Date.now() > end) throw new Error(`waited ${ms} ms for ${what}`);
    await new Promise((r) => setTimeout(r, 10));
  }
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** The status of a GET of `url` sent as it is: no `..` or `.` taken out, as fetch would. */
function raw(url) {
  const u = new URL(url);
  const at = url.slice(u.origin.length);
  return new Promise((resolve, reject) => {
    http.get({ host: u.hostname, port: u.port, path: at }, (r) => {
      r.resume();
      resolve(r.statusCode);
    }).on("error", reject);
  });
}
/** The URL a module's code gives as its default export. */
const exported = (code) => JSON.parse(/export default (".*?");/.exec(code)?.[1] ?? "null");
/** A bundle's folder name: the song folder's name and its manifest's hash. */
const named = (name, dir) => `${name}-${crypto.createHash("sha256").update(fs.readFileSync(path.join(dir, "m2web.json"))).digest("hex").slice(0, 8)}`;

test("the config hook adds @music2/web to optimizeDeps.exclude, and nothing else", () => {
  const plugin = music2();
  assert.equal(plugin.name, "music2");
  assert.deepEqual(plugin.config({}, { command: "serve", mode: "development" }), { optimizeDeps: { exclude: ["@music2/web"] } });
  assert.deepEqual(plugin.config({ base: "./", optimizeDeps: { exclude: ["other"] } }, { command: "build", mode: "production" }), { optimizeDeps: { exclude: ["@music2/web"] } });
  assert.equal(plugin.config({ optimizeDeps: { exclude: ["@music2/web"] } }, { command: "serve", mode: "development" }) ?? null, null, "already excluded: nothing to add");
});

test("music2 is the default export and a named one", async () => {
  const m = await import(pathToFileURL(path.join(WEB, "js/vite.mjs")).href);
  assert.equal(m.default, m.music2);
});

test("an import with ?music2 resolves to the song's folder, as any import does", () => {
  const g = game();
  const p = music2({ m2: M2 });
  p.configResolved(resolved(g.root, { command: "serve" }));
  const main = path.join(g.root, "src/main.js");
  const id = p.resolveId("../audio/music?music2", main);
  assert.equal(id, `\0music2:${g.song()}`);
  assert.equal(p.resolveId("../audio/music/?music2", main), id, "a / at the end");
  assert.equal(p.resolveId("../audio/music?music2", `${main}?v=3`), id, "an importer with a query");
  assert.equal(p.resolveId("/audio/music?music2", main), id, "from / : Vite's root");
  assert.equal(p.resolveId(`${g.song()}?music2`, main), id, "a whole path, as it is");
  assert.equal(p.resolveId("./audio/music?music2", undefined), id, "no importer: from the root");
  assert.equal(p.resolveId("../audio/music", main), null, "no suffix: not the plugin's");
  assert.equal(p.resolveId("../audio/music?music2x", main), null);
  assert.equal(p.resolveId("../audio/music?raw", main), null);
});

test("a folder with no music2.toml is refused at the import, in words", () => {
  const g = game();
  const p = music2({ m2: M2 });
  p.configResolved(resolved(g.root, { command: "build" }));
  assert.throws(() => p.resolveId("../audio/nothing?music2", path.join(g.root, "src/main.js")), {
    message: "Give the import the folder of a music2 song: audio/nothing has no music2.toml (imported by src/main.js).",
  });
});

test("vite build: every file of the bundle emitted under one folder named with the manifest's hash, its URL Vite's", async () => {
  const g = game();
  const b = building(g.root);
  const id = b.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"));
  const code = await b.load(id);
  // What m2 exports, beside: the files emitted must be exactly these, byte for byte.
  const own = path.join(scratch, `own-${games}`);
  fs.mkdirSync(own);
  const { execFileSync } = await import("node:child_process");
  execFileSync(M2, ["export", g.song(), "--web", own]);
  const folder = `assets/${named("music", own)}`;
  const want = ["m2web.json", "ir.json", "music2.toml", "music2.lock", "data/arrangement.json", "packs/@m2/core/1.0.0/kernels/core.wasm", "assets/kick.wav", "assets/odd.xyz"];
  assert.deepEqual(b.emitted.map((f) => f.fileName).sort(), want.map((f) => `${folder}/${f}`).sort());
  for (const f of b.emitted) {
    assert.equal(f.type, "asset");
    assert.equal(f.name, undefined, "fileName, not name: kept as it is");
    assert.deepEqual(Buffer.from(f.source), fs.readFileSync(path.join(own, f.fileName.slice(folder.length + 1))), f.fileName);
  }
  const ref = `ref${String(b.emitted.findIndex((f) => f.fileName.endsWith("/m2web.json")) + 1).padStart(19, "0")}`;
  assert.ok(code.includes(`__VITE_ASSET__${ref}__`), `the manifest's URL is Vite's asset URL: ${code}`);
  // Each base, as Vite writes the asset's URL into the chunk (assets/index-….js).
  const at = async (replacement) => (await import(`data:text/javascript,${encodeURIComponent(code.replace(`__VITE_ASSET__${ref}__`, replacement))}`)).default;
  assert.equal(await at(`/${folder}/m2web.json`), `/${folder}/`, "base /");
  assert.equal(await at(`/game/${folder}/m2web.json`), `/game/${folder}/`, "base /game/");
  const chunk = `https://example.com/play/${folder.split("/")[0]}/index-abc.js`;
  assert.equal(await at(`"+new URL(${JSON.stringify(`${folder.split("/")[1]}/m2web.json`)}, ${JSON.stringify(chunk)}).href+"`), `https://example.com/play/${folder}/`, "base ./");
  // Nothing left in Vite's cache folder.
  assert.deepEqual(fs.readdirSync(path.join(b.config.cacheDir, "music2")), []);
  // vite build --watch builds again when the song changes: its files, not its .music2/.
  assert.ok(b.watched.includes(path.join(g.song(), "song.ts")) && b.watched.includes(path.join(g.song(), "data/arrangement.json")), "the song's files are watched");
  assert.ok(!b.watched.some((f) => f.includes(`${path.sep}.music2`)), "not .music2/");
});

test("vite build: the folder is under build.assetsDir, the song folder's name made plain", async () => {
  const g = game(["My song!"]);
  const b = building(g.root, {}, { assetsDir: "static/x" });
  await b.load(b.plugin.resolveId("../audio/My song!?music2", path.join(g.root, "src/main.js")));
  assert.ok(b.emitted.every((f) => /^static\/x\/My-song-[0-9a-f]{8}\//.test(f.fileName)), b.emitted[0].fileName);
});

test("vite build: an export that fails fails the build in m2's words, with the file and line", async () => {
  const g = game();
  fs.writeFileSync(path.join(g.song(), "BROKEN"), "");
  const b = building(g.root);
  const id = b.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"));
  await assert.rejects(b.load(id), (e) => {
    assert.equal(e.message, "Fix the song in audio/music and build again. m2 export said:\nerror: song.ts:3:7: nope is not defined [code.build]\nerror: 1 problem found");
    assert.deepEqual(e.loc, { file: path.join(g.song(), "song.ts"), line: 3, column: 7 });
    assert.equal(e.id, path.join(g.song(), "song.ts"));
    assert.match(e.frame, /^\s*3 \| /m, "the song's line 3, in a frame");
    return true;
  });
  assert.deepEqual(b.emitted, []);
});

test("the file and line are the error's, not a warning's m2 says before it", async () => {
  const g = game();
  fs.writeFileSync(path.join(g.song(), "BROKEN"), "");
  fs.writeFileSync(path.join(g.song(), "WARNED"), "");
  const b = building(g.root);
  await assert.rejects(b.load(b.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"))), (e) => {
    assert.match(e.message, /m2 export said:\nwarning: data\/arrangement\.json:1:2: the tempo is odd \[data\.odd\]\nerror: song\.ts:3:7: /);
    assert.deepEqual(e.loc, { file: path.join(g.song(), "song.ts"), line: 3, column: 7 });
    return true;
  });
});

test("m2's warnings as it exports (a sample's licence) are said in Vite's terminal", async () => {
  const g = game();
  fs.writeFileSync(path.join(g.song(), "SAMPLE"), "");
  const b = building(g.root);
  await b.load(b.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js")));
  assert.equal(b.config.logger.said.warn.length, 1);
  assert.match(b.config.logger.said.warn[0], /audio\/music: warning: 1 sample goes into the bundle.*\n {2}assets\/kick\.wav: no licence on record/s);
});

test("the dev server: the URL with each base, and the bundle's files served with their types", async () => {
  const g = game();
  for (const base of ["/", "/sub/"]) {
    const s = await serving(g.root, {}, { base, headers: { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" } });
    try {
      const id = s.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"));
      const url = exported(await s.load(id));
      const dirs = fs.readdirSync(path.join(s.config.cacheDir, "music2"));
      assert.equal(dirs.length, 1, "one folder in Vite's cache folder for this server");
      const out = fs.readdirSync(path.join(s.config.cacheDir, "music2", dirs[0])).map((d) => path.join(s.config.cacheDir, "music2", dirs[0], d));
      assert.equal(out.length, 1, "one export");
      assert.equal(url, `${base}@music2/${named("music", out[0])}/`);
      const types = {
        "m2web.json": "application/json",
        "data/arrangement.json": "application/json",
        "packs/%40m2/core/1.0.0/kernels/core.wasm": "application/wasm",
        "music2.toml": "application/toml",
        "music2.lock": "application/toml",
        "assets/kick.wav": "audio/wav",
        "assets/odd.xyz": "application/octet-stream",
      };
      for (const [file, type] of Object.entries(types)) {
        const r = await fetch(`${s.url}${url}${file}`);
        assert.equal(r.status, 200, file);
        assert.equal(r.headers.get("content-type"), type, file);
        assert.equal(r.headers.get("cross-origin-embedder-policy"), "require-corp", `${file}: Vite's server.headers`);
        assert.deepEqual(Buffer.from(await r.arrayBuffer()), fs.readFileSync(path.join(out[0], decodeURIComponent(file))), file);
      }
      const head = await fetch(`${s.url}${url}m2web.json`, { method: "HEAD" });
      assert.equal(head.status, 200);
      assert.equal(Number(head.headers.get("content-length")), fs.statSync(path.join(out[0], "m2web.json")).size);
      for (const bad of ["nothing.json", "../x", "data/../m2web.json", "%2e%2e/m2web.json", "./m2web.json", "data//arrangement.json", ""]) {
        assert.equal(await raw(`${s.url}${url}${bad}`), 404, `${bad}: not a file of the bundle`);
      }
      assert.equal((await fetch(`${s.url}${base}@music2/music-00000000/m2web.json`)).status, 404, "another export's folder");
      assert.equal(await (await fetch(`${s.url}${base}src/main.js`)).text(), "next", "anything else: the next middleware");
      // Watched: the song's folder, wherever it is.
      assert.ok(s.watched.includes(g.song()), "the song's folder is watched");
    } finally {
      await s.close();
    }
    assert.deepEqual(fs.readdirSync(path.join(g.root, "node_modules/.vite/music2")), [], "closed: its folders are gone");
  }
});

test("the dev server: a change exports again once, after 100 ms of quiet, and reloads the page; the hash moves", async () => {
  const g = game();
  const s = await serving(g.root);
  try {
    const id = s.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"));
    const first = exported(await s.load(id));
    assert.equal(g.runs().length, 1, "exported once, as the import loaded");
    // Five changes, 30 ms apart: one export, 100 ms after the last.
    fs.writeFileSync(path.join(g.song(), "song.ts"), "export default song(() => master(mixer({ a: 1 })));\n");
    let last = 0;
    for (let i = 0; i < 5; i++) {
      s.touch(path.join(g.song(), "song.ts"));
      last = Date.now();
      await sleep(30);
    }
    await until(() => s.sent.length > 0, 3000, "the page reloaded");
    await sleep(250);
    const runs = g.runs();
    assert.equal(runs.length, 2, "one export for the five changes");
    assert.ok(runs[1].start - last >= 95, `it waited for 100 ms of quiet: ${runs[1].start - last} ms`);
    assert.deepEqual(s.sent, [{ type: "full-reload", path: "*" }]);
    assert.deepEqual(s.invalidated, [id], "the import's module loads again");
    const second = exported(await s.load(id));
    assert.notEqual(second, first, "the hash moved");
    assert.match(second, /^\/@music2\/music-[0-9a-f]{8}\/$/);
    assert.equal((await fetch(`${s.url}${second}m2web.json`)).status, 200, "the new export is served");
    assert.equal((await fetch(`${s.url}${first}m2web.json`)).status, 404, "the old one isn't");
    assert.equal(g.runs().length, 2, "loading again exports nothing");
  } finally {
    await s.close();
  }
});

test("the dev server: each file of the song counts, but nothing under .music2/ or outside the song", async () => {
  const g = game();
  const s = await serving(g.root);
  try {
    const id = s.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"));
    await s.load(id);
    let n = 1;
    const quiet = [".music2/view.json", ".music2/lock", "AGENTS.md", "notes.txt", "../other/song.ts", "../../src/main.js"];
    for (const f of quiet) s.touch(path.join(g.song(), f));
    await sleep(300);
    assert.equal(g.runs().length, n, "none of them exports");
    const counted = [["song.ts", "change"], ["tracks/bass.ts", "add"], ["lib/x.ts", "unlink"], ["data/kick/hits.json", "change"], ["assets/kick.wav", "add"], ["layout.json", "change"], ["music2.toml", "change"], ["music2.lock", "change"]];
    for (const [f, event] of counted) {
      s.touch(path.join(g.song(), f), event);
      n++;
      await until(() => g.runs().length === n, 3000, `${f} exported again`);
    }
    assert.deepEqual(s.sent, [], "the same bundle each time: no reload");
    assert.deepEqual(s.invalidated, []);
  } finally {
    await s.close();
  }
});

test("the dev server: one export of a song at a time; a change during one makes one more", async () => {
  const g = game();
  const s = await serving(g.root);
  try {
    const id = s.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"));
    await s.load(id);
    process.env.M2_STAND_IN_SLOW = "400";
    s.touch(path.join(g.song(), "song.ts"));
    await sleep(250); // 100 ms of quiet, and the export is under way.
    fs.writeFileSync(path.join(g.song(), "song.ts"), "export default song(() => master(mixer({ b: 2 })));\n");
    s.touch(path.join(g.song(), "song.ts"));
    s.touch(path.join(g.song(), "song.ts"));
    await until(() => g.runs().length === 3, 5000, "two more exports");
    await sleep(600);
    const runs = g.runs();
    assert.equal(runs.length, 3, "two exports after the first, no more");
    assert.ok(runs[2].start >= runs[1].end, "one at a time");
    assert.deepEqual(s.sent, [{ type: "full-reload", path: "*" }], "one reload: the second export's bundle is new");
  } finally {
    process.env.M2_STAND_IN_SLOW = "0";
    await s.close();
  }
});

test("the dev server: an export that fails shows m2's words in the overlay, with the file and line", async () => {
  const g = game();
  const s = await serving(g.root);
  try {
    const id = s.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"));
    const first = exported(await s.load(id));
    fs.writeFileSync(path.join(g.song(), "BROKEN"), "");
    s.touch(path.join(g.song(), "song.ts"));
    await until(() => s.sent.length > 0, 3000, "the overlay");
    const words = "Fix the song in audio/music and save it: the page then reloads. m2 export said:\nerror: song.ts:3:7: nope is not defined [code.build]\nerror: 1 problem found";
    assert.equal(s.sent.length, 1);
    const { type, err } = s.sent[0];
    assert.equal(type, "error");
    assert.equal(err.message, words);
    assert.equal(err.plugin, "music2");
    assert.equal(err.id, path.join(g.song(), "song.ts"));
    assert.deepEqual(err.loc, { file: path.join(g.song(), "song.ts"), line: 3, column: 7 });
    assert.match(err.frame, /^\s*3 \| export default/m);
    assert.equal(err.stack, "", "no stack of the plugin's own");
    assert.ok(s.config.logger.said.error.some((m) => m.includes(words)), "said in the terminal too");
    // The page keeps its song: the old export is still served. A page loaded now gets the error.
    assert.equal((await fetch(`${s.url}${first}m2web.json`)).status, 200);
    assert.deepEqual(s.invalidated, [id]);
    await assert.rejects(s.load(id), (e) => e.message === words && e.loc.line === 3 && !/^\s*at /m.test(e.stack));
    // Fixed, with the bundle it had before: the page reloads, the overlay gone.
    fs.rmSync(path.join(g.song(), "BROKEN"));
    s.touch(path.join(g.song(), "song.ts"));
    await until(() => s.sent.length > 1, 3000, "the reload");
    assert.deepEqual(s.sent[1], { type: "full-reload", path: "*" });
    assert.equal(exported(await s.load(id)), first, "the same bundle as before it broke");
  } finally {
    await s.close();
  }
});

test("the dev server: a song that doesn't build as it first loads is refused in m2's words", async () => {
  const g = game();
  fs.writeFileSync(path.join(g.song(), "BROKEN"), "");
  const s = await serving(g.root);
  try {
    const id = s.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"));
    await assert.rejects(s.load(id), { message: /^Fix the song in audio\/music and save it: the page then reloads\. m2 export said:\nerror: song\.ts:3:7: nope is not defined/ });
    fs.rmSync(path.join(g.song(), "BROKEN"));
    s.touch(path.join(g.song(), "music2.toml"));
    await until(() => s.sent.length > 0, 3000, "the reload");
    assert.deepEqual(s.sent, [{ type: "full-reload", path: "*" }]);
    assert.match(exported(await s.load(id)), /^\/@music2\/music-[0-9a-f]{8}\/$/);
  } finally {
    await s.close();
  }
});

test("an m2 option that doesn't start is refused, the fix first", async () => {
  const g = game();
  const b = building(g.root, { m2: path.join(scratch, "nowhere/m2") });
  await assert.rejects(b.load(b.plugin.resolveId("../audio/music?music2", path.join(g.root, "src/main.js"))), {
    message: `Give music2's m2 option the path of m2, or leave it out to use the m2 that @music2/web installs: ${path.join(scratch, "nowhere/m2")} didn't start (ENOENT).`,
  });
});

test("with no m2 option, the m2 is the launcher's: this computer's platform package, or its words", async () => {
  const mine = packageFor(here());
  assert.ok(mine, "these tests run where music2 is built");
  // A game's node_modules: @music2/web's files, and this computer's package with the stand-in.
  const dir = fs.mkdtempSync(path.join(scratch, "installed-"));
  const w = path.join(dir, "node_modules/@music2/web");
  for (const f of ["package.json", ...web.files.filter((f) => f.startsWith("js/vite") || f.startsWith("bin/"))]) {
    fs.mkdirSync(path.dirname(path.join(w, f)), { recursive: true });
    fs.copyFileSync(path.join(WEB, f), path.join(w, f));
  }
  const installed = (await import(pathToFileURL(path.join(w, "js/vite.mjs")).href)).default;
  const g = game();
  const load = async () => {
    const p = installed();
    p.configResolved(resolved(g.root, { command: "build" }));
    const emitted = [];
    await p.load.call({ emitFile: (f) => emitted.push(f) && "r".repeat(22), addWatchFile() {} }, p.resolveId("../audio/music?music2", path.join(g.root, "src/main.js")));
    return emitted;
  };
  await assert.rejects(load(), { message: missing(mine) }, "not installed: the launcher's words");
  const c = path.join(dir, "node_modules", mine.pkg);
  program(path.join(c, "bin/m2"), STAND_IN);
  fs.writeFileSync(path.join(c, "package.json"), JSON.stringify(manifest(mine, web.version)));
  assert.equal((await load()).length, 8, "installed: its m2 exports the song");
  assert.equal(g.runs().length, 1);
});

test("vite.mjs imports nothing from Vite: Node's own modules and the launcher", () => {
  const text = fs.readFileSync(path.join(WEB, "js/vite.mjs"), "utf8");
  const from = [...text.matchAll(/^\s*import\b[^;]*?from\s+"([^"]+)"/gm), ...text.matchAll(/\bimport\(\s*"([^"]+)"/g)].map((m) => m[1]);
  assert.ok(from.length > 0);
  for (const f of from) assert.ok(f.startsWith("node:") || f === "../bin/launch.mjs", `vite.mjs imports ${f}`);
});

test("the package's exports name ./vite and ./client, and its files each file they name", () => {
  const targets = (v) => (typeof v === "string" ? [v] : Object.values(v).flatMap(targets));
  assert.deepEqual(Object.keys(web.exports), [".", "./vite", "./client"]);
  assert.deepEqual(web.exports["./vite"], { types: "./js/vite.d.ts", default: "./js/vite.mjs" });
  assert.deepEqual(web.exports["./client"], { types: "./client.d.ts" });
  for (const t of targets(web.exports)) {
    const f = t.replace(/^\.\//, "");
    assert.ok(web.files.includes(f), `files names ${f}`);
    assert.ok(fs.existsSync(path.join(WEB, f)), `${f} is there`);
  }
});

test("@music2/web/client declares every *?music2 module, its default export a string", () => {
  const text = fs.readFileSync(path.join(WEB, "client.d.ts"), "utf8");
  assert.match(text, /declare module "\*\?music2" \{\s*(\/\*\*[^]*?\*\/\s*)?const url: string;\s*export default url;\s*\}/);
});
