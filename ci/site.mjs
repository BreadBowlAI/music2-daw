#!/usr/bin/env node
// ci/site.mjs: music2's website (SITE-1), put together in <out> once ci/guide.sh check has built the
// guide into target/guide. ci/site.sh build runs it.
//
//   node ci/site.mjs <out> <m2> <web>
//       <out>, made new: the front page and its files from site/ (index.html and 404.html with the
//       site's address, ci/llms.mjs's HOME, filled in: SITE-2); the guide into docs/; its llms.txt
//       and llms-full.txt at the root too; the demo's two songs (core/web/examples/three-game/
//       audio/music and sounds) exported by <m2> into demo/; the front page's song, the one folder
//       in site/songs/, exported into music/song/, its title, tracks, length, size and tracks'
//       order filled into index.html's {{SONG}}, {{SONG_ABOUT}}, {{SONG_LENGTH}}, {{SONG_SIZE}} and
//       {{SONG_ORDER}} (SITE-7);
//       @music2/web's js/ from <web> (an installed package's folder) into assets/music2-web/
//       (SITE-4); a forward at each old address of a guide page (<page>.html at the root) to
//       docs/<page>.html, its #heading kept; sitemap.xml and robots.txt. Then every link, script,
//       style, picture and font that an HTML page or a stylesheet of the site names is looked
//       for: one that isn't there fails it.
//
// In short: Node's own modules only; it fetches nothing. <m2> runs with no sound, no MIDI, no
// registry and a HOME of its own (made here, then taken away), on copies of the songs (an export
// may leave a cache beside a song). Exit 0 when the site is whole, 1 when not, 2 on a usage error.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { HOME, SITE, guide } from "./llms.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const BASE = new URL(HOME).pathname;
const SONGS = "core/web/examples/three-game/audio";
/** SITE-7: the folder that holds the front page's song, the one folder in it. */
const SONG_DIR = "site/songs";

/** The repo's folder `from` copied to `to`, but a song's cache and a node_modules. */
const copy = (from, to) => fs.cpSync(path.join(ROOT, from), to, { recursive: true, filter: (src) => !/[/\\](\.music2|node_modules)$/.test(src) });
/** Fill a template's {{HOME}} and {{BASE}}, and the front page's song's words (SITE-7). */
const fill = (text, song) => Object.entries(song).reduce((t, [k, v]) => t.replaceAll(`{{${k}}}`, escape(v)), text.replaceAll("{{HOME}}", HOME).replaceAll("{{BASE}}", BASE));
const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function build(out, m2, web) {
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });

  // The front page's files. tools/ (what makes the card and the studio's pictures), songs/ and
  // README.md stay in the repo; the HTML pages are written once the song is exported, below.
  const site = path.join(ROOT, "site");
  for (const name of fs.readdirSync(site)) {
    if (name === "tools" || name === "songs" || name === "README.md" || name.endsWith(".html")) continue;
    fs.cpSync(path.join(site, name), path.join(out, name), { recursive: true });
  }

  // The guide, as ci/guide.sh check built it, under docs/; its two indexes at the root as well.
  const built = path.join(ROOT, "target/guide");
  if (!fs.existsSync(path.join(built, "llms.txt"))) throw new Error(`no guide in ${built}: run ci/guide.sh check first`);
  fs.cpSync(built, path.join(out, "docs"), { recursive: true });
  for (const f of ["llms.txt", "llms-full.txt"]) fs.copyFileSync(path.join(built, f), path.join(out, f));

  // The songs, exported by the m2 given (a release's, from npm: SITE-5), from copies, with a HOME
  // of their own: m2 keeps its packs there, and the ones it installs are read-only (PACK-6).
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "m2-site-"));
  let song;
  const env = { ...process.env, HOME: path.join(scratch, "home"), M2_AUDIO: "none", M2_MIDI: "none", M2_REGISTRY: "none" };
  fs.mkdirSync(env.HOME);
  try {
    for (const song of ["music", "sounds"]) {
      copy(path.join(SONGS, song), path.join(scratch, song));
      fs.mkdirSync(path.join(out, "demo"), { recursive: true });
      execFileSync(m2, ["export", path.join(scratch, song), "--web", path.join(out, "demo", song)], { env, stdio: ["ignore", "ignore", "inherit"] });
    }
    song = front(m2, scratch, path.join(out, "music/song"), env);
  } finally {
    writable(scratch);
    fs.rmSync(scratch, { recursive: true, force: true });
  }
  for (const name of fs.readdirSync(site)) {
    if (name.endsWith(".html")) fs.writeFileSync(path.join(out, name), fill(fs.readFileSync(path.join(site, name), "utf8"), song));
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

/** SITE-7: the front page's song, the one folder in site/songs/, exported into `to` by `m2` from a
 * copy in `scratch`. Its words for the page: {{SONG}}, {{SONG_ABOUT}}, {{SONG_LENGTH}} and
 * {{SONG_SIZE}}, from the bundle made; and {{SONG_ORDER}}, its layout.json's order of tracks. */
function front(m2, scratch, to, env) {
  const folders = fs.readdirSync(path.join(ROOT, SONG_DIR), { withFileTypes: true }).filter((e) => e.isDirectory());
  if (folders.length !== 1) throw new Error(`${SONG_DIR}/ holds the front page's song, one folder: it holds ${folders.length} (${folders.map((e) => e.name).join(", ") || "none"})`);
  const song = path.join(scratch, folders[0].name);
  copy(path.posix.join(SONG_DIR, folders[0].name), song);
  fs.mkdirSync(path.dirname(to), { recursive: true });
  execFileSync(m2, ["export", song, "--web", to], { env, stdio: ["ignore", "ignore", "inherit"] });
  const m = JSON.parse(fs.readFileSync(path.join(to, "m2web.json"), "utf8"));
  const tracks = m.tracks.filter((t) => t.lanes.some((l) => l.kind === "notes") && t.stinger !== true).length;
  const length = `${Math.floor(m.song.seconds / 60)}:${String(Math.floor(m.song.seconds % 60)).padStart(2, "0")}`;
  const bytes = fs.statSync(path.join(to, "m2web.json")).size + m.files.reduce((a, f) => a + f.size, 0);
  const size = bytes < 1e6 ? `${Math.max(1, Math.round(bytes / 1000))} KB` : `${(bytes / 1e6).toFixed(1).replace(/\.0$/, "")} MB`;
  // The tracks' order as the studio shows them (WEB-1 leaves layout.json out of the bundle).
  let order = [];
  try {
    order = JSON.parse(fs.readFileSync(path.join(song, "layout.json"), "utf8")).order ?? [];
  } catch {}
  return {
    SONG: m.song.name,
    SONG_ABOUT: `${tracks} ${tracks === 1 ? "track" : "tracks"} · ${length}`,
    SONG_LENGTH: length,
    SONG_SIZE: size,
    SONG_ORDER: order.filter((k) => typeof k === "string").join(" "),
  };
}

/** Every folder and file under `dir` made writable, so it can be taken away. */
function writable(dir) {
  if (!fs.existsSync(dir)) return;
  fs.chmodSync(dir, 0o755);
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const at = path.join(dir, e.name);
    if (e.isDirectory()) writable(at);
    else if (!e.isSymbolicLink()) fs.chmodSync(at, 0o644);
  }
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
  const [out, m2, web, ...rest] = process.argv.slice(2);
  if (!out || !m2 || !web || rest.length) {
    console.error(fs.readFileSync(fileURLToPath(import.meta.url), "utf8").split("\n").slice(4, 16).map((l) => l.slice(3)).join("\n"));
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
