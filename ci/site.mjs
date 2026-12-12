#!/usr/bin/env node
// ci/site.mjs: music2's website (SITE-1), put together in <out> once ci/guide.sh check has built the
// guide into target/guide. ci/site.sh build runs it.
//
//   node ci/site.mjs <out> <m2> <web>
//       <out>, made new: the front page and its files from site/ (index.html and 404.html with the
//       site's address, ci/llms.mjs's HOME, filled in: SITE-2); the guide into docs/; its llms.txt
//       and llms-full.txt at the root too; the demo's two songs (core/web/examples/three-game/
//       audio/music and sounds) exported by <m2> into demo/; @music2/web's js/ from <web> (an
//       installed package's folder) into assets/music2-web/ (SITE-4); a forward at each old
//       address of a guide page (<page>.html at the root) to docs/<page>.html, its #heading kept;
//       sitemap.xml and robots.txt. Then every link, script, style, picture and font that an HTML
//       page or a stylesheet of the site names is looked for: one that isn't there fails it.
//
// In short: Node's own modules only; it fetches nothing. <m2> runs with no sound, no MIDI and no
// registry, on copies of the songs (an export may leave a cache beside a song). Exit 0 when the
// site is whole, 1 when not, 2 on a usage error.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { HOME, SITE, guide } from "./llms.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const BASE = new URL(HOME).pathname;
const SONGS = "core/web/examples/three-game/audio";

/** Fill a template's {{HOME}} and {{BASE}}. */
const fill = (text) => text.replaceAll("{{HOME}}", HOME).replaceAll("{{BASE}}", BASE);
const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function build(out, m2, web) {
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });

  // The front page, 404.html and their files. tools/ (what makes the card and the studio's
  // pictures) and README.md stay in the repo.
  const site = path.join(ROOT, "site");
  for (const name of fs.readdirSync(site)) {
    if (name === "tools" || name === "README.md") continue;
    const from = path.join(site, name);
    if (name.endsWith(".html")) fs.writeFileSync(path.join(out, name), fill(fs.readFileSync(from, "utf8")));
    else fs.cpSync(from, path.join(out, name), { recursive: true });
  }

  // The guide, as ci/guide.sh check built it, under docs/; its two indexes at the root as well.
  const built = path.join(ROOT, "target/guide");
  if (!fs.existsSync(path.join(built, "llms.txt"))) throw new Error(`no guide in ${built}: run ci/guide.sh check first`);
  fs.cpSync(built, path.join(out, "docs"), { recursive: true });
  for (const f of ["llms.txt", "llms-full.txt"]) fs.copyFileSync(path.join(built, f), path.join(out, f));

  // The demo's songs, exported by the m2 given (a release's, from npm: SITE-5), from copies.
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "m2-site-"));
  try {
    for (const song of ["music", "sounds"]) {
      const copy = path.join(scratch, song);
      fs.cpSync(path.join(ROOT, SONGS, song), copy, { recursive: true, filter: (src) => !/[/\\](\.music2|node_modules)$/.test(src) });
      fs.mkdirSync(path.join(out, "demo"), { recursive: true });
      execFileSync(m2, ["export", copy, "--web", path.join(out, "demo", song)], {
        env: { ...process.env, M2_AUDIO: "none", M2_MIDI: "none", M2_REGISTRY: "none" },
        stdio: ["ignore", "ignore", "inherit"],
      });
    }
  } finally {
    fs.rmSync(scratch, { recursive: true, force: true });
  }

  // The player, as a page with no build tool serves it: its modules and its engine, side by side.
  const js = path.join(web, "js");
  if (!fs.existsSync(path.join(js, "engine.wasm"))) throw new Error(`${js} has no engine.wasm: give an installed @music2/web`);
  const player = path.join(out, "assets/music2-web");
  fs.mkdirSync(player, { recursive: true });
  for (const f of fs.readdirSync(js)) if (f.endsWith(".mjs") || f === "engine.wasm") fs.copyFileSync(path.join(js, f), path.join(player, f));

  // The old addresses: each guide page was at the root until the front page came (SITE-1).
  const pages = guide();
  for (const p of pages) {
    const to = `docs/${p.topic}.html`;
    const title = escape(p.title);
    fs.writeFileSync(
      path.join(out, `${p.topic}.html`),
      `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>${title} · music2</title>
<meta name="robots" content="noindex">
<link rel="canonical" href="${SITE}${p.topic}.html">
<script>location.replace(${JSON.stringify(to)} + location.hash);</script>
<meta http-equiv="refresh" content="0; url=${to}">
</head>
<body>
<p>The guide moved under docs/: <a href="${to}">${title}</a>.</p>
</body>
</html>
`,
    );
  }

  // For search engines.
  const urls = [HOME, ...pages.map((p) => `${SITE}${p.topic}.html`)];
  fs.writeFileSync(
    path.join(out, "sitemap.xml"),
    `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.map((u) => `  <url><loc>${escape(u)}</loc></url>`).join("\n")}\n</urlset>\n`,
  );
  fs.writeFileSync(path.join(out, "robots.txt"), `User-agent: *\nAllow: /\n\nSitemap: ${HOME}sitemap.xml\n`);
  return pages.length;
}

/** Every file of `dir`, as paths from it. */
function walk(dir, under = "", out = []) {
  for (const e of fs.readdirSync(path.join(dir, under), { withFileTypes: true })) {
    const rel = path.posix.join(under, e.name);
    if (e.isDirectory()) walk(dir, rel, out);
    else out.push(rel);
  }
  return out;
}

/** What each HTML page and stylesheet of the site in `out` names that isn't there, in words. */
export function missing(out) {
  const files = walk(out);
  const have = new Set(files);
  const bad = [];
  for (const file of files) {
    const html = file.endsWith(".html");
    if (!html && !file.endsWith(".css")) continue;
    const text = fs.readFileSync(path.join(out, file), "utf8");
    // A page with <base href> (the site's 404.html, mdBook's) is read from it; the rest from where
    // they are.
    const base = html && /<base\s+href="([^"]*)"/.exec(text);
    const baseAt = base && (base[1].startsWith(HOME) ? `${BASE}${base[1].slice(HOME.length)}` : base[1]);
    const from = base ? baseAt : path.posix.join(BASE, path.posix.dirname(file));
    const refs = html
      ? [...text.matchAll(/\s(?:href|src)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)].map((m) => m[1] ?? m[2])
      : [...text.matchAll(/url\(\s*(?:"([^"]*)"|'([^']*)'|([^)'"\s]+))\s*\)/g)].map((m) => m[1] ?? m[2] ?? m[3]);
    for (const ref of refs) {
      if (!ref || ref.startsWith("#") || /^(mailto|tel|javascript|data|blob):/i.test(ref) || ref.startsWith("//")) continue;
      let at;
      if (/^https?:/i.test(ref)) {
        if (!ref.startsWith(HOME)) continue; // another site: not fetched
        at = `${BASE}${ref.slice(HOME.length)}`;
      } else if (base && file.endsWith(".html") && ref === base[1]) {
        continue;
      } else {
        at = ref.startsWith("/") ? ref : path.posix.join(from, ref);
      }
      let rel = decodeURI(at.split(/[?#]/)[0]);
      if (!rel.startsWith(BASE)) {
        bad.push(`${file}: ${ref} is outside the site (${BASE})`);
        continue;
      }
      rel = rel.slice(BASE.length);
      if (rel === "" || rel.endsWith("/")) rel += "index.html";
      if (!have.has(rel)) bad.push(`${file}: ${ref} isn't there (${rel})`);
    }
  }
  return { bad, pages: files.filter((f) => f.endsWith(".html")).length };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [out, m2, web] = process.argv.slice(2);
  if (!out || !m2 || !web) {
    console.error(fs.readFileSync(fileURLToPath(import.meta.url), "utf8").split("\n").slice(4, 14).map((l) => l.slice(3)).join("\n"));
    process.exit(2);
  }
  let guidePages;
  try {
    guidePages = build(path.resolve(out), path.resolve(m2), path.resolve(web));
  } catch (e) {
    console.error(`ci/site.mjs: ${e.message}`);
    process.exit(1);
  }
  const { bad, pages } = missing(path.resolve(out));
  for (const b of bad) console.log(b);
  console.log(
    bad.length
      ? `ci/site.mjs: ${bad.length} link${bad.length === 1 ? "" : "s"} or file${bad.length === 1 ? "" : "s"} missing in ${out}`
      : `ci/site.mjs: the site is in ${out}: the front page, ${guidePages} guide pages and their forwards, ${pages} HTML pages in all, every link and file there`,
  );
  process.exit(bad.length ? 1 : 0);
}
