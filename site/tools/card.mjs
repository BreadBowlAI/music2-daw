// site/tools/card.mjs: the site's card, site/assets/card.png (SITE-3), drawn from
// site/tools/card.html by headless Chrome at 1200 by 630: what a link to the front page shows in a
// chat or a post (Open Graph, Twitter).
//
//   node site/tools/card.mjs
//
// In short: run it again after changing card.html, and commit the picture. Chrome is E2E_CHROME,
// else puppeteer's, as the browser suites find it (e2e/chrome.mjs).
import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const require = createRequire(path.join(REPO, "e2e/package.json"));
const puppeteer = require("puppeteer-core");
const { real } = await import(path.join(REPO, "e2e/chrome.mjs"));

const browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--allow-file-access-from-files"] });
try {
  const page = await browser.newPage();
  await page.setViewport({ width: 1200, height: 630, deviceScaleFactor: 1 });
  await page.goto(pathToFileURL(path.join(REPO, "site/tools/card.html")).href, { waitUntil: "load" });
  await page.evaluate(() => document.fonts.ready);
  const out = path.join(REPO, "site/assets/card.png");
  await page.screenshot({ path: out, type: "png" });
  console.log(`site/tools/card.mjs: ${path.relative(REPO, out)}, ${Math.round(fs.statSync(out).size / 1000)} KB`);
} finally {
  await browser.close();
}
