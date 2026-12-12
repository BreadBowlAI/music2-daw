// site/tools/shots.mjs: the studio's picture on the front page, site/assets/img/studio.webp (SITE-3),
// taken of the app's own window as the headless server serves it (web/dist, built), in headless
// Chrome as a Mac shows it, never on a real screen: the example game's music, the demo's song,
// open, its bass clip in the piano roll.
//
//   node site/tools/shots.mjs <headless>      (target/debug/examples/headless; a scratch HOME)
//
// In short: run it again when the window's look changes, and commit the picture. It copies the
// song to a scratch folder, so the repo is left as it was.
import { spawn } from "node:child_process";
import fs from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const require = createRequire(path.join(REPO, "e2e/package.json"));
const puppeteer = require("puppeteer-core");
const { exe } = await import(path.join(REPO, "e2e/chrome.mjs"));

const headless = process.argv[2];
if (!headless || !fs.existsSync(headless)) {
  console.error("usage: node site/tools/shots.mjs <headless>   (cargo build --locked -p m2-server --example headless)");
  process.exit(2);
}
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "m2-shots-"));
const home = path.join(scratch, "home");
fs.mkdirSync(path.join(home, ".music2"), { recursive: true });
const song = path.join(scratch, "music");
fs.cpSync(path.join(REPO, "core/web/examples/three-game/audio/music"), song, { recursive: true, filter: (s) => !/[/\\]\.music2$/.test(s) });
const session = path.join(home, ".music2/session.json");
const server = spawn(headless, [song, session, `shots${Date.now()}`], {
  env: { ...process.env, HOME: home, M2_AUDIO: "none", M2_MIDI: "none", M2_REGISTRY: "none" },
  stdio: "ignore",
});
const until = async (f, ms) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await f()) return true;
    await new Promise((r) => setTimeout(r, 100));
  }
  return false;
};
let browser;
try {
  if (!(await until(() => fs.existsSync(session), 30_000))) throw new Error("the headless server didn't start in 30 s");
  const sess = JSON.parse(fs.readFileSync(session, "utf8"));
  browser = await puppeteer.launch({ executablePath: exe, args: ["--no-sandbox"] });
  const page = await browser.newPage();
  await page.setViewport({ width: 1440, height: 900, deviceScaleFactor: 2 });
  await page.evaluateOnNewDocument((token) => {
    window.__M2__ = { native: false, token, platform: "macos" };
  }, sess.page_token);
  await page.goto(sess.url, { waitUntil: "domcontentloaded" });
  await page.waitForSelector('[data-lane="bass.notes"] [data-clip]', { timeout: 30_000 });
  await page.click('[data-lane="bass.notes"] [data-clip]');
  await new Promise((r) => setTimeout(r, 1500));
  const out = path.join(REPO, "site/assets/img/studio.webp");
  await page.screenshot({ path: out, type: "webp", quality: 88 });
  console.log(`site/tools/shots.mjs: ${path.relative(REPO, out)}, ${Math.round(fs.statSync(out).size / 1000)} KB`);
} finally {
  await browser?.close();
  const gone = new Promise((r) => server.once("exit", r));
  server.kill();
  await gone;
  // The packs' store keeps its files read-only (PACK-6): writable again, then gone.
  const writable = (p) => {
    fs.chmodSync(p, 0o755);
    if (fs.statSync(p).isDirectory()) for (const e of fs.readdirSync(p)) if (!fs.lstatSync(path.join(p, e)).isSymbolicLink()) writable(path.join(p, e));
  };
  writable(scratch);
  fs.rmSync(scratch, { recursive: true, force: true });
}
