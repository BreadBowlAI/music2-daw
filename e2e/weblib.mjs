// What the web engine's suites share (web-renders, web-play, web-bits; the web engine note, track
// `web-chrome`): the songs' web bundles, made by core/web/bundles.sh; a static server on this
// computer, cross-origin isolated (COOP and COEP), serving the glue (core/web/js), the engine
// module and the bundles; and a browser on a blank page of it: headless Chrome, or what
// E2E_BROWSER names (track `web-browsers`): `firefox`, puppeteer's Firefox over WebDriver BiDi, or
// `webkit`, WebKitGTK's MiniBrowser (webkit/minibrowser.mjs). run.mjs sets it for the `firefox`
// and `webkit` kinds, which run the same suite files. Node's own modules and puppeteer-core only.
//
//   /                  a blank page
//   /plain/            a blank page that isn't cross-origin isolated (no COOP, no COEP)
//   /js/<file>         core/web/js
//   /engine.wasm       the engine module (m2-web built for wasm32-unknown-unknown); also at
//                      /js/engine.wasm, beside the glue, where @music2/web's index.mjs loads it
//   /bundles/<name>/   a bundle
//   /changed/<name>/   the same bundle, the first byte of its ir.json changed (a file that isn't
//                      the one its manifest lists)
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";
import { firefox, real } from "./chrome.mjs";
import { launch as webkit } from "./webkit/minibrowser.mjs";

/** This checkout: the glue served is the one the engine was built with. */
export const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** The browser the suite drives: "chrome" (the default), "firefox" or "webkit". */
export const BROWSER = process.env.E2E_BROWSER ?? "chrome";
if (!["chrome", "firefox", "webkit"].includes(BROWSER)) throw new Error(`E2E_BROWSER is chrome, firefox or webkit, not ${BROWSER}`);
/** The MiniBrowsers of this suite, whose driver each page served here starts with. */
let minibrowser = null;
/** What a page served here starts with: the WebKit driver's script, or nothing. */
export const head = () => minibrowser?.tag() ?? "";

let pass = 0;
let fail = 0;
/** One PASS or FAIL line, as run.mjs counts them. */
export const check = (ok, what) => {
  console.log(`${ok ? "PASS" : "FAIL"}  ${what}`);
  ok ? pass++ : fail++;
  return ok;
};
export const counts = () => ({ pass, fail });

/** The bundles of `songs` (paths in this checkout; all 15 of the record without), in `<out>/bundles`. */
export function bundles(cli, out, songs = []) {
  execFileSync("bash", [path.join(REPO, "core/web/bundles.sh"), out, ...songs], {
    env: { ...process.env, M2: cli },
    stdio: ["ignore", "inherit", "inherit"],
  });
  return path.join(out, "bundles");
}

const TYPES = { ".mjs": "text/javascript", ".js": "text/javascript", ".json": "application/json", ".wasm": "application/wasm" };

/** The server: its base URL, `stop`, and `served`: the path of each request, in order. */
export async function serve({ engine, bundles: dir }) {
  const isolated = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
  const served = [];
  const server = http.createServer((req, res) => {
    const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
    served.push(url);
    if (url.split("/").includes("..")) return res.writeHead(400, isolated).end();
    if (url === "/") return res.writeHead(200, { ...isolated, "Content-Type": "text/html" }).end(`<!doctype html>${head()}<title>m2 web</title>`);
    if (url === "/plain/") return res.writeHead(200, { "Content-Type": "text/html" }).end(`<!doctype html>${head()}<title>m2 web</title>`);
    let file = null;
    let changed = false;
    if (url.startsWith("/js/")) file = path.join(REPO, "core/web/js", url.slice(4));
    else if (url === "/engine.wasm") file = engine;
    // Where @music2/web's index.mjs loads it from: beside itself (WEB-9).
    if (url === "/js/engine.wasm") file = engine;
    else if (url.startsWith("/bundles/")) file = path.join(dir, url.slice(9));
    else if (url.startsWith("/changed/")) [file, changed] = [path.join(dir, url.slice(9)), url.endsWith("/ir.json")];
    if (!file || !fs.existsSync(file) || !fs.statSync(file).isFile()) return res.writeHead(404, isolated).end();
    const body = fs.readFileSync(file);
    if (changed) body[0] ^= 1;
    res.writeHead(200, { ...isolated, "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length });
    res.end(body);
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const stop = () =>
    new Promise((r) => {
      server.close(r);
      server.closeAllConnections();
    });
  return { url: `http://127.0.0.1:${server.address().port}`, stop, served };
}

/** BROWSER, sound allowed without a click unless `gesture` (then the browser's own rule: sound
 * starts only from a person's click or key). WebKit's pages and logs go in `dir` (default: the
 * suite's <root>, as run.mjs gives every web kind, then `browser`). */
export async function launch({ gesture = false, shared = true, dir = path.join(process.argv[2] ?? os.tmpdir(), "browser") } = {}) {
  if (BROWSER === "webkit") {
    minibrowser = await webkit({ dir, autoplay: gesture ? "allow-without-sound" : "allow", shared });
    return minibrowser;
  }
  if (BROWSER === "firefox") {
    // Sound with no click (or the browser's own rule). With no sound card a context never runs
    // (resume() never settles); `media.cubeb.force_mock_context` gives its audio a stand-in device
    // that keeps to the clock, and a computer with speakers plays nothing either.
    const prefs = {
      "media.cubeb.force_mock_context": true,
      // Touch events, which Firefox gives a page only with a touch screen otherwise.
      "dom.w3c_touch_events.enabled": 1,
      ...(gesture ? { "media.autoplay.default": 1, "media.autoplay.block-webaudio": true } : { "media.autoplay.default": 0, "media.autoplay.block-webaudio": false }),
    };
    return puppeteer.launch({ browser: "firefox", executablePath: firefox, extraPrefsFirefox: prefs });
  }
  return puppeteer.launch({ executablePath: real, args: ["--no-sandbox", `--autoplay-policy=${gesture ? "user-gesture-required" : "no-user-gesture-required"}`] });
}

/** A new page of `browser`, its console's errors (and its Workers', where the browser tells them)
 * into `errors`, at `url` (when given). */
export async function newPage(browser, url, errors = []) {
  const page = await browser.newPage();
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  if (BROWSER === "chrome") page.on("workercreated", (w) => w.on("console", (m) => m.type() === "error" && errors.push(`Worker: ${m.text()}`)));
  if (url) await page.goto(url);
  return page;
}

/** BROWSER on the server's blank page, sound allowed without a click. Its console's errors go to
 * `errors`. */
export async function open(base, errors = []) {
  const browser = await launch();
  const page = await newPage(browser, `${base}/`, errors);
  return { browser, page };
}

/** The record's SHA-256 of each render, by its file name. */
export function record() {
  const out = new Map();
  for (const line of fs.readFileSync(path.join(REPO, "e2e/renders.sha256"), "utf8").split("\n")) {
    const at = line.indexOf("  ");
    if (at > 0) out.set(line.slice(at + 2).trim(), line.slice(0, at));
  }
  return out;
}
