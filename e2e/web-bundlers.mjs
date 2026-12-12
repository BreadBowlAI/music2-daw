// @music2/web in a page built by each build tool, and by none (track `any-bundler`; WEB-16,
// WEB-48, WEB-49, WEB-51, WEB-53). For each setup the suite makes a tiny page in a scratch folder
// as a developer would: @music2/web installed in its node_modules (the files its package.json
// lists, the engine module as js/engine.wasm), the same lines (fixtures/web-bundlers/play.js) that
// open templates/starter's web bundle and play it from a click, and the tool's own build, minified,
// with the tools e2e/package.json pins:
//   - Next.js: `next build` of an App Router page whose client component imports the package
//     (Turbopack, Next's default), output: "export"; no setting for music2. Next must find its
//     packages in the page's own folder: e2e/node_modules is linked into it, file by file;
//   - webpack 5 (its Node API, mode: "production") and Parcel 2 (@parcel/core, from index.html):
//     no setting (Parcel finds the package by its `main`);
//   - Rollup (with @rollup/plugin-node-resolve) and esbuild (bundle, ESM): neither carries the
//     engine's files, so `npx @music2/web copy-engine dist/music2-web` (the installed launcher)
//     copies them, exactly the engine and the Worker's modules, and the page names them with
//     engineFiles("./music2-web/");
//   - no build tool: a plain page on one site imports the package from another, which serves it
//     with CORS as a CDN does (jsDelivr's headers), and names that site's folder with engineFiles:
//     its Worker, on another site, starts from a Blob of the page's own.
// Each page, served as it is without COOP and COEP and with them, plays from a click as web-vite
// judges a play (vitelib's playGame): play() from beat 0, its time states moving on, and the
// Worker's first 2 s the offline render's bits. And:
//   - esbuild's page without engineFiles fails in WEB-48's words, the fix in them;
//   - the guide's table of build tools (web-page.md, `<!-- build-tools -->`) says web-bundlers
//     tries exactly the setups built here;
//   - no error on a page or in its Workers but that one's.
//
//   node e2e/web-bundlers.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";
import puppeteer from "puppeteer-core";
import { real } from "./chrome.mjs";
import { installWeb, playGame } from "./vitelib.mjs";
import { REPO, bundles, check, counts } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const E2E = path.join(REPO, "e2e");
const FIX = path.join(E2E, "fixtures/web-bundlers");
const MODULES = path.join(E2E, "node_modules");
const require = createRequire(import.meta.url);
if (!fs.existsSync(path.join(MODULES, "next"))) {
  check(false, `the build tools are in e2e/node_modules: run (cd e2e && npm ci)`);
  process.exit(1);
}
const HERE = path.join(ROOT, "web-bundlers");
fs.rmSync(HERE, { recursive: true, force: true });
const MUSIC = path.join(bundles(CLI, HERE, ["templates/starter"]), "templates-starter");
const VERSION = JSON.parse(fs.readFileSync(path.join(REPO, "core/web/package.json"), "utf8")).version;

/** A page's folder, `<HERE>/<name>`: @music2/web installed, play.js and `files` from the fixtures. */
function page(name, files = []) {
  const dir = path.join(HERE, name);
  fs.mkdirSync(dir, { recursive: true });
  installWeb(dir, ENGINE);
  fs.writeFileSync(path.join(dir, "package.json"), JSON.stringify({ name, private: true, type: "module" }, null, 2));
  for (const f of ["play.js", ...files]) fs.cpSync(path.join(FIX, f), path.join(dir, f), { recursive: true });
  return dir;
}

/** The song's bundle in `<dist>/music/`, where play.js opens it. */
const music = (dist) => fs.cpSync(MUSIC, path.join(dist, "music"), { recursive: true });

/** The files the engine needs, as a page must serve them (WEB-49): engine.wasm, worker.mjs and each
 * module it imports, and theirs, read from core/web/js. */
function engineFiles() {
  const js = path.join(REPO, "core/web/js");
  const out = new Set(["engine.wasm"]);
  const visit = (f) => {
    if (out.has(f)) return;
    out.add(f);
    for (const m of fs.readFileSync(path.join(js, f), "utf8").matchAll(/^import\s[^;]*?from\s+"\.\/([\w-]+\.mjs)";/gm)) visit(m[1]);
  };
  visit("worker.mjs");
  return [...out].sort();
}

/** `npx @music2/web copy-engine <to>`, as the installed launcher runs it, from the page's folder:
 * whether it copied exactly the engine's files, each the installed package's bytes, and why not. */
function copyEngine(dir, to) {
  const installed = path.join(dir, "node_modules/@music2/web");
  const r = spawnSync(process.execPath, [path.join(installed, "bin/m2.mjs"), "copy-engine", to], { cwd: dir, encoding: "utf8", timeout: 60_000 });
  if (r.status !== 0) return `copy-engine exited ${r.status}: ${(r.stderr || r.stdout || r.error?.message || "").trim()}`;
  const want = engineFiles();
  const got = fs.existsSync(path.join(dir, to)) ? fs.readdirSync(path.join(dir, to)).sort() : [];
  if (got.join() !== want.join()) return `it copied ${got.join(", ") || "nothing"}, not ${want.join(", ")}`;
  const differ = want.find((f) => !fs.readFileSync(path.join(dir, to, f)).equals(fs.readFileSync(path.join(installed, "js", f))));
  return differ ? `${differ} isn't the installed package's` : "";
}

/** Every file of the node_modules folder `from` in `to` too, as npm would have installed it: a hard
 * link (a copy where the two are on different disks), each link as a link; what is in `to` stays. */
function linkTree(from, to) {
  fs.mkdirSync(to, { recursive: true });
  for (const e of fs.readdirSync(from, { withFileTypes: true })) {
    const [a, b] = [path.join(from, e.name), path.join(to, e.name)];
    if (e.isDirectory()) linkTree(a, b);
    else if (fs.existsSync(b)) continue;
    else if (e.isSymbolicLink()) fs.symlinkSync(fs.readlinkSync(a), b);
    else {
      try {
        fs.linkSync(a, b);
      } catch (err) {
        if (!["EXDEV", "EPERM", "EMLINK"].includes(err.code)) throw err;
        fs.copyFileSync(a, b);
      }
    }
  }
}

/** Each setup: the name the guide's table gives it, and its build, which gives the folder a host
 * serves (or throws, in the tool's words). */
const SETUPS = [
  {
    name: "Next.js",
    async build() {
      const dir = page("next", ["next"]);
      fs.cpSync(path.join(dir, "next"), dir, { recursive: true });
      fs.rmSync(path.join(dir, "next"), { recursive: true });
      linkTree(MODULES, path.join(dir, "node_modules"));
      music(path.join(dir, "public"));
      const r = spawnSync(process.execPath, [path.join(dir, "node_modules/next/dist/bin/next"), "build"], {
        cwd: dir,
        encoding: "utf8",
        timeout: 300_000,
        env: { ...process.env, NEXT_TELEMETRY_DISABLED: "1" },
      });
      if (r.status !== 0) throw new Error(`next build exited ${r.status ?? r.signal}: ${`${r.stdout}\n${r.stderr}`.trim().split("\n").slice(-15).join("\n")}`);
      return path.join(dir, "out");
    },
  },
  {
    name: "webpack 5",
    async build() {
      const dir = page("webpack", ["main.js"]);
      const webpack = require("webpack");
      const dist = path.join(dir, "dist");
      const stats = await new Promise((resolve, reject) =>
        webpack({ mode: "production", context: dir, entry: "./main.js", output: { path: dist }, performance: { hints: false } }, (e, s) => (e ? reject(e) : resolve(s))),
      );
      if (stats.hasErrors()) throw new Error(stats.toString("errors-only"));
      fs.writeFileSync(path.join(dist, "index.html"), fs.readFileSync(path.join(FIX, "index.html"), "utf8").replace('type="module" ', ""));
      music(dist);
      return dist;
    },
  },
  {
    name: "Parcel 2",
    async build() {
      const dir = page("parcel", ["main.js", "index.html"]);
      const { Parcel } = await import("@parcel/core");
      const dist = path.join(dir, "dist");
      // Run in the page's folder, as `npx parcel build index.html` is: Parcel takes its project
      // from where it runs.
      const was = process.cwd();
      process.chdir(dir);
      try {
        const parcel = new Parcel({
          entries: path.join(dir, "index.html"),
          defaultConfig: require.resolve("@parcel/config-default"),
          mode: "production",
          shouldAutoInstall: false,
          shouldDisableCache: true,
          cacheDir: path.join(dir, ".parcel-cache"),
          defaultTargetOptions: { distDir: dist, publicUrl: "./" },
          logLevel: "warn",
        });
        await parcel.run();
      } finally {
        process.chdir(was);
      }
      music(dist);
      return dist;
    },
  },
  {
    name: "Rollup",
    hatch: true,
    async build() {
      const dir = page("rollup", ["hatch.js", "index.html"]);
      const { rollup } = await import("rollup");
      const { nodeResolve } = await import("@rollup/plugin-node-resolve");
      const dist = path.join(dir, "dist");
      const b = await rollup({ input: path.join(dir, "hatch.js"), plugins: [nodeResolve({ browser: true })], onwarn: () => {} });
      await b.write({ dir: dist, format: "es", entryFileNames: "main.js" });
      await b.close();
      fs.copyFileSync(path.join(dir, "index.html"), path.join(dist, "index.html"));
      const copied = copyEngine(dir, "dist/music2-web");
      if (copied) throw new Error(`npx @music2/web copy-engine dist/music2-web: ${copied}`);
      music(dist);
      return dist;
    },
  },
  {
    name: "esbuild",
    hatch: true,
    async build() {
      const dir = page("esbuild", ["hatch.js", "main.js", "index.html"]);
      const esbuild = await import("esbuild");
      const dist = path.join(dir, "dist");
      await esbuild.build({ entryPoints: { main: path.join(dir, "hatch.js") }, bundle: true, format: "esm", minify: true, outdir: dist, logLevel: "silent" });
      fs.copyFileSync(path.join(dir, "index.html"), path.join(dist, "index.html"));
      const copied = copyEngine(dir, "dist/music2-web");
      if (copied) throw new Error(`npx @music2/web copy-engine dist/music2-web: ${copied}`);
      music(dist);
      // The same page without engineFiles, beside it: what a developer meets first.
      const bare = path.join(dir, "bare");
      await esbuild.build({ entryPoints: { main: path.join(dir, "main.js") }, bundle: true, format: "esm", minify: true, outdir: bare, logLevel: "silent" });
      fs.copyFileSync(path.join(dir, "index.html"), path.join(bare, "index.html"));
      music(bare);
      return dist;
    },
  },
  {
    name: "No build tool",
    cdn: true,
    async build(cdn) {
      const dir = page("cdn", ["cdn.html"]);
      const dist = path.join(dir, "site");
      fs.mkdirSync(dist);
      fs.copyFileSync(path.join(dir, "play.js"), path.join(dist, "play.js"));
      fs.writeFileSync(path.join(dist, "index.html"), fs.readFileSync(path.join(dir, "cdn.html"), "utf8").replaceAll("CDN/", `${cdn.url}/npm/@music2/web@${VERSION}/js/`));
      music(dist);
      return dist;
    },
  },
];

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".wasm": "application/wasm", ".css": "text/css", ".txt": "text/plain", ".svg": "image/svg+xml", ".ico": "image/x-icon" };
const ISOLATED = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };

/** A static server of `dir` at its top, on a port of its own: one site. `headers` go on each answer. */
async function serveDir(dir, headers = {}, prefix = "/") {
  const server = http.createServer((req, res) => {
    const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
    if (!url.startsWith(prefix) || url.split("/").includes("..")) return res.writeHead(404, headers).end();
    let file = path.join(dir, url.slice(prefix.length));
    if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, "index.html");
    // Next's static export names a page's file without .html.
    if (!fs.existsSync(file) && fs.existsSync(`${file}.html`)) file = `${file}.html`;
    if (!fs.existsSync(file)) return res.writeHead(404, headers).end();
    const body = fs.readFileSync(file);
    res.writeHead(200, { ...headers, "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return {
    url: `http://127.0.0.1:${server.address().port}`,
    stop: () =>
      new Promise((r) => {
        server.close(r);
        server.closeAllConnections();
      }),
  };
}

/** One play, judged as web-vite judges it. */
function judge(got, where, isolated) {
  if (got.error) return check(false, `${where}: the page plays: ${got.error}`);
  const moved = got.times.length >= 10 && got.times.every((b, i) => i === 0 || b > got.times[i - 1]);
  const bits = got.from === 0 && got.differ === -1;
  check(
    got.said === "" && got.play?.playing === true && got.play.beat === 0 && moved && got.isolated === isolated && got.crossOriginIsolated === isolated && bits,
    `${where}: play() from a click plays from beat 0${got.said ? ` (it said ${got.said})` : ""}, its time states move on (${got.times.length}, to beat ${got.times.at(-1)?.toFixed(2)}; isolated: ${got.isolated}), and the Worker's first 2 s are the render's bits${bits ? "" : got.differ === -2 ? ": nothing was captured" : `: frame ${got.differ} differs`}`,
  );
}

/** The guide's table of build tools (web-page.md, the line `<!-- build-tools -->` above it): each
 * row's first and second cells. */
function guideTable() {
  const text = fs.readFileSync(path.join(REPO, "docs/guide/web-page.md"), "utf8").split("\n");
  const at = text.indexOf("<!-- build-tools -->");
  if (at < 0) return null;
  const rows = [];
  for (const line of text.slice(at + 3)) {
    if (!line.startsWith("|")) break;
    const cells = line.split("|").slice(1, -1).map((c) => c.trim());
    rows.push({ tool: cells[0], tried: cells[1] });
  }
  return rows;
}

const errors = [];
const cdn = await serveDir(path.join(HERE, "cdn-host"), { "Access-Control-Allow-Origin": "*", "Cross-Origin-Resource-Policy": "cross-origin" }, `/npm/@music2/web@${VERSION}/`);
const browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--autoplay-policy=user-gesture-required"] });
try {
  // The CDN's copy of the package: what npm installed, as jsDelivr serves an npm package's files.
  installWeb(path.join(HERE, "cdn-pkg"), ENGINE);
  fs.cpSync(path.join(HERE, "cdn-pkg/node_modules/@music2/web"), path.join(HERE, "cdn-host"), { recursive: true });
  for (const s of SETUPS) {
    const t0 = Date.now();
    let dist;
    try {
      dist = await s.build(cdn);
    } catch (e) {
      check(false, `${s.name}: the page builds: ${e?.message ?? e}`);
      continue;
    }
    const took = ((Date.now() - t0) / 1000).toFixed(1);
    if (!s.cdn) check(true, `${s.name}: the page builds, minified (${took} s)${s.hatch ? ", and npx @music2/web copy-engine copies exactly engine.wasm, worker.mjs and the modules it imports" : ", with no setting for music2"}`);
    const plain = await serveDir(dist);
    const iso = await serveDir(dist, ISOLATED);
    try {
      for (const [host, isolated] of [
        [plain, false],
        [iso, true],
      ]) {
        const where = `${s.name}, ${isolated ? "isolated" : "not isolated"}`;
        judge(await playGame(browser, `${host.url}/`, { errors, where }), where, isolated);
      }
    } finally {
      await plain.stop();
      await iso.stop();
    }
  }

  // esbuild's page without engineFiles: the Worker isn't there, and the words say the fix.
  const bare = path.join(HERE, "esbuild/bare");
  if (fs.existsSync(bare)) {
    const host = await serveDir(bare);
    try {
      const got = await playGame(browser, `${host.url}/`, { errors: [], where: "esbuild without engineFiles" });
      const words = got.error ?? "";
      check(
        /^The engine's Worker didn't start/.test(words) && words.includes("npx @music2/web copy-engine") && words.includes("engineFiles("),
        `esbuild without engineFiles: open() fails in words that give the fix: ${words || JSON.stringify(got).slice(0, 200)}`,
      );
    } finally {
      await host.stop();
    }
  } else check(false, "esbuild without engineFiles: its page was built");

  // engineFiles itself (WEB-48), on the page with no build tool: what it refuses, what it takes,
  // and the words of a Worker that doesn't start.
  const site = path.join(HERE, "cdn/site");
  if (fs.existsSync(site)) {
    const host = await serveDir(site);
    const p = await browser.newPage();
    try {
      await p.goto(`${host.url}/`);
      const js = `${cdn.url}/npm/@music2/web@${VERSION}/js/`;
      const got = await p.evaluate(async (js) => {
        const { engineFiles, open } = await import(`${js}index.mjs`);
        const tries = async () => {
          try {
            (await open(new URL("./music/", location.href).href)).close();
            return "";
          } catch (e) {
            return String(e?.message ?? e);
          }
        };
        const refused = [];
        for (const x of [42, "", "  ", undefined, {}, { folder: "/x/" }, [1], "http://[", { engine: 7 }]) {
          try {
            engineFiles(x);
            refused.push(null);
          } catch (e) {
            refused.push(String(e?.message ?? e));
          }
        }
        const kept = await tries();
        const taken = [];
        for (const x of [new URL(js), js.slice(0, -1), { engine: `${js}engine.wasm`, worker: `${js}worker.mjs` }, { worker: `${js}worker.mjs` }]) {
          engineFiles(x);
          taken.push(await tries());
        }
        engineFiles("/nowhere/");
        const nowhere = await tries();
        engineFiles(null);
        const own = await tries();
        return { refused, kept, taken, nowhere, own };
      }, js);
      const start = "engineFiles takes the address of the folder you copied @music2/web's engine into (npx @music2/web copy-engine <folder>), such as \"/music2-web/\", or { engine, worker }: not ";
      check(
        got.refused.every((w) => w?.startsWith(start)) && got.refused[0] === `${start}42.` && got.kept === "",
        `engineFiles refuses 42, "", "  ", undefined, {}, { folder }, a list, an address that isn't one and { engine: 7 }, each in words, and keeps what it was given: a song opens after them${got.kept ? `: ${got.kept}` : ""} (${got.refused.map((w) => w?.slice(start.length) ?? "taken").join(" | ")})`,
      );
      check(got.taken.every((w) => w === ""), `engineFiles takes a URL, a folder without its last /, { engine, worker } and { worker } alone: a song opens after each${got.taken.some(Boolean) ? `: ${got.taken.join(" | ")}` : ""}`);
      check(
        got.nowhere === `The engine's Worker didn't start from ${host.url}/nowhere/worker.mjs, where engineFiles says it is: copy @music2/web's engine there with npx @music2/web copy-engine <folder>, and serve its .mjs files as text/javascript.` &&
          /^The engine's Worker didn't start: it is on another site than the page \(.+\), and a browser starts a Worker only from the page's own\. Call engineFiles\("<the address of @music2\/web's js\/ folder>"\) before open\(\) or gameAudio\(\): the Worker then starts from the page's site\.$/.test(got.own),
        `a Worker engineFiles names that isn't there, and the package's own on another site (engineFiles(null)), each fail in WEB-48's words, the browser's in brackets where it gave some: ${got.nowhere} | ${got.own}`,
      );
    } finally {
      await p.close();
      await host.stop();
    }
  } else check(false, "engineFiles itself: the page with no build tool was made");

  const rows = guideTable();
  const tried = (rows ?? []).filter((r) => /web-bundlers/.test(r.tried)).map((r) => r.tool);
  const built = SETUPS.map((s) => s.name);
  check(
    rows !== null && tried.length === built.length && built.every((n) => tried.includes(n)),
    `the guide's table of build tools (web-page.md) says web-bundlers tries exactly what it builds: ${rows === null ? "it has no <!-- build-tools --> table" : `it names ${tried.join(", ") || "none"}; built ${built.join(", ")}`}`,
  );
  check(errors.length === 0, `no error on a page or in its Workers${errors.length ? `: ${errors.slice(0, 8).join(" | ")}` : ""}`);
} finally {
  await browser.close();
  await cdn.stop();
}
const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
