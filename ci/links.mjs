#!/usr/bin/env node
// ci/links.mjs: the link check of music2's docs. ci/guide.sh check runs it, and so do ci/pr.sh's
// docs and lint steps.
//
//   node ci/links.mjs
//
// In short: it reads every Markdown file git knows (tracked, or new and not ignored), and GitHub's
// issue forms (.github/ISSUE_TEMPLATE/*.yml, for their full URLs alone), and checks
//   - every relative link names a file or folder that is there, and every #anchor in it a heading
//     of that Markdown file (GitHub's ids, which mdBook makes the same for plain headings);
//   - every https://github.com/BreadBowlAI/music2-daw/blob/main/<path> (or /tree/main/) names a
//     path that is there, and its #anchor a heading too;
//   - every link to the guide (ci/llms.mjs's SITE, the website's docs/: <page>.html) names a page
//     of the guide (or <page>.md, its Markdown, or llms.txt or llms-full.txt, which ci/llms.mjs
//     makes there); a link to the website (HOME) names its front page, llms.txt or llms-full.txt,
//     and a guide page at its old address, the website's root, is refused (SITE-1, SITE-2);
//   - no link uses an address from before the repo moved (see OLD);
//   - the site's address is the same in apps/m2/src/docs.rs (what m2 docs prints) and in
//     docs/book.toml's site-url;
//   - the guide (docs/guide/): every page is in SUMMARY.md once, SUMMARY.md names only pages that
//     are there, each page starts with "# Title" (after one comment line, on a page made from code)
//     and then **In short**, a page links out of the
//     guide only by full URL, and each {{#include}} names a file that is there;
//   - templates/song-agents.md (every new song's AGENTS.md) has no relative link and is 80 lines
//     at most;
//   - a file of an Agent Skill (skills/<name>/) links out of its skill's folder only by full URL,
//     as a skill is copied alone (AGENT-35);
//   - each gap the guide's page docs/guide/missing.md names (#39) is a numbered gap of
//     docs/gaps.md, a row of its tables: a gap closed there is taken off the page too.
//   - each `@music2/web@<version>` of the guide and templates/, code included (a CDN's address),
//     is core/web/package.json's version: the site shows a release's own guide (AGENT-45).
// Code blocks and code spans are skipped. It never fetches a web page: the answer is the same on
// any machine, any day. Prints one line per problem, file:line first, then a total. Exit 0 when
// there is none, 1 when there are some, 2 when it couldn't start.

import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { blank, ids, included, linksOf, withoutCode } from "./mdlib.mjs";
// The website and its guide (SITE-2): written once, in ci/llms.mjs.
import { HOME, SITE } from "./llms.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const REPO = "https://github.com/BreadBowlAI/music2-daw/";
// Until 2026-12-05 the org was BreadBowl-AI and the repo music2. GitHub forwards an old repo
// address only until someone takes the old name, and an old site address not at all.
const OLD = /^https?:\/\/(?:github\.com\/(?:BreadBowl-AI\/|BreadBowlAI\/music2(?![\w-]))|breadbowl-ai\.github\.io\/|breadbowlai\.github\.io\/music2(?![\w-]))/i;
// From 0.6.0 the website is at its own address (SITE-2): GitHub forwards the github.io one there,
// but a doc names the site by its address.
const PAGES = /^https?:\/\/breadbowlai\.github\.io\/music2-daw(?:\/|$)/i;
const GUIDE = "docs/guide/";
const AGENTS = "templates/song-agents.md";
const AGENTS_MAX = 80;

let files;
try {
  files = execFileSync("git", ["-c", "core.quotePath=false", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 64 << 20,
  })
    .split("\0")
    .filter((f) => f && fs.existsSync(path.join(ROOT, f)));
} catch (e) {
  console.error(`ci/links.mjs: git ls-files failed: ${e.message}`);
  process.exit(2);
}
const known = new Set(files);
const folders = new Set();
for (const f of files) {
  for (let d = path.posix.dirname(f); d !== "."; d = path.posix.dirname(d)) folders.add(d);
}
const markdown = files.filter((f) => f.endsWith(".md")).sort();
const forms = files.filter((f) => f.startsWith(".github/ISSUE_TEMPLATE/") && f.endsWith(".yml")).sort();

const problems = [];
const say = (file, line, words) => problems.push(`${file}:${line}: ${words}`);

// The text of a Markdown file with its fenced code blocks blanked (lines kept, so numbers hold).
const texts = new Map();
function text(file) {
  if (!texts.has(file)) texts.set(file, blank(fs.readFileSync(path.join(ROOT, file), "utf8").split("\n")));
  return texts.get(file);
}

const anchorsOf = new Map();
function anchors(file) {
  if (!anchorsOf.has(file)) anchorsOf.set(file, ids(text(file)));
  return anchorsOf.get(file);
}

// check <file> <line> <path in the repo> <anchor or null> <what the link said>: a link to a
// path in the tree, and its anchor when it names a Markdown file.
function checkTarget(file, n, target, anchor, link) {
  target = target.replace(/\/+$/, "");
  if (target === "" || target === ".") {
    if (anchor) say(file, n, `${link}: an anchor on the repo's top folder`);
    return;
  }
  if (known.has(target)) {
    if (anchor && target.endsWith(".md") && !/^L\d+(-L\d+)?$/.test(anchor) && !anchors(target).has(anchor)) {
      say(file, n, `${link}: ${target} has no heading #${anchor}`);
    }
    return;
  }
  if (folders.has(target)) {
    if (anchor) say(file, n, `${link}: #${anchor} on a folder`);
    return;
  }
  say(file, n, `${link}: there's no ${target}`);
}

// The guide's pages, by their path under docs/guide/, as SUMMARY.md lists them.
const guidePages = markdown.filter((f) => f.startsWith(GUIDE) && f !== `${GUIDE}SUMMARY.md`);
const summary = [];
if (known.has(`${GUIDE}SUMMARY.md`)) {
  text(`${GUIDE}SUMMARY.md`).forEach((l, i) => {
    for (const m of withoutCode(l).matchAll(/\]\(([^)\s]+)\)/g)) summary.push({ page: m[1], line: i + 1 });
  });
}
// The site's files: each page's HTML and its Markdown, and the two indexes ci/llms.mjs makes.
const sitePages = new Set([...summary.flatMap((s) => [s.page.replace(/\.md$/, ".html"), s.page]), "llms.txt", "llms-full.txt"]);
const SKILLS = "skills/";

for (const file of [...markdown, ...forms]) {
  const inGuide = file.startsWith(GUIDE);
  const isForm = !file.endsWith(".md");
  text(file).forEach((line, i) => {
    const n = i + 1;
    for (const link of linksOf(line)) {
      if (OLD.test(link)) {
        say(file, n, `${link}: an address from before the repo moved (the repo is ${REPO}, the guide ${SITE})`);
        continue;
      }
      if (PAGES.test(link)) {
        say(file, n, `${link}: the website's address is ${HOME} now (SITE-2)`);
        continue;
      }
      if (link.startsWith(SITE)) {
        const [page, anchor] = link.slice(SITE.length).split("#");
        if (page !== "" && page !== "index.html" && !sitePages.has(page)) {
          say(file, n, `${link}: the guide has no page ${page} (docs/guide/SUMMARY.md)`);
        } else if (anchor && page !== "" && page !== "index.html") {
          const md = `${GUIDE}${page.replace(/\.(html|md)$/, ".md")}`;
          if (known.has(md) && !anchors(md).has(anchor)) say(file, n, `${link}: ${md} has no heading #${anchor}`);
        }
        continue;
      }
      if (link.startsWith(HOME)) {
        const [page] = link.slice(HOME.length).split("#");
        if (sitePages.has(page) && page !== "llms.txt" && page !== "llms-full.txt") {
          say(file, n, `${link}: the guide is under docs/ now: ${SITE}${link.slice(HOME.length)} (SITE-1)`);
        } else if (!["", "index.html", "llms.txt", "llms-full.txt"].includes(page)) {
          say(file, n, `${link}: the website has no ${page} (its front page, llms.txt, llms-full.txt, and the guide under ${SITE})`);
        }
        continue;
      }
      const repo = link.startsWith(REPO) && /^(?:blob|tree)\/main\/([^?#]*)(?:#(.*))?$/.exec(link.slice(REPO.length));
      if (repo) {
        checkTarget(file, n, decodeURIComponent(repo[1]), repo[2] ?? null, link);
        continue;
      }
      if (/^[a-z][a-z0-9+.-]*:/i.test(link)) continue; // https:, mailto: and the like: not fetched
      if (link.startsWith("//") || isForm) continue;
      const [p, anchor] = link.split("#");
      if (p === "") {
        if (anchor && !anchors(file).has(anchor)) say(file, n, `${link}: no heading #${anchor} here`);
        continue;
      }
      if (file === AGENTS) say(file, n, `${link}: a relative link, which a song's folder can't follow (use a full URL)`);
      let target;
      try {
        target = p.startsWith("/") ? p.slice(1) : path.posix.join(path.posix.dirname(file), decodeURIComponent(p));
      } catch {
        say(file, n, `${link}: not a path`);
        continue;
      }
      target = path.posix.normalize(target);
      if (target.startsWith("../")) {
        say(file, n, `${link}: outside the repo`);
        continue;
      }
      if (inGuide && !target.startsWith(GUIDE)) {
        say(file, n, `${link}: a guide page links out of docs/guide/ only by full URL (${REPO}blob/main/${target}), as the site holds the guide alone`);
        continue;
      }
      // A skill's own folder: skills/<name>/.
      const skill = file.startsWith(SKILLS) ? file.split("/").slice(0, 2).join("/") + "/" : null;
      if (skill && !target.startsWith(skill)) {
        say(file, n, `${link}: a skill links out of its folder (${skill}) only by full URL, as it is copied alone (AGENT-35)`);
        continue;
      }
      checkTarget(file, n, target, anchor ?? null, link);
    }
    // A guide page's includes: a whole line, naming a file that is there.
    if (inGuide) {
      for (const m of line.matchAll(/\{\{#(\w+)\s*([^}]*)\}\}/g)) {
        if (m[1] !== "include" || !/^\s*\{\{#include [^}\s]+\}\}\s*$/.test(line)) {
          say(file, n, `${m[0]}: the guide takes only {{#include <path>}}, alone on its line (m2 docs fills in nothing else)`);
          continue;
        }
        const target = path.posix.normalize(path.posix.join(path.posix.dirname(file), m[2].trim()));
        if (!known.has(target)) say(file, n, `${m[0]}: there's no ${target}`);
      }
    }
  });
}

// The guide: each page once in SUMMARY.md, each starting with its title and In short.
if (guidePages.length > 0 || summary.length > 0) {
  if (!known.has(`${GUIDE}SUMMARY.md`)) say(`${GUIDE}SUMMARY.md`, 1, "the guide has no SUMMARY.md");
  const listed = new Map();
  for (const s of summary) {
    const target = path.posix.normalize(path.posix.join(GUIDE, s.page));
    if (!known.has(target)) say(`${GUIDE}SUMMARY.md`, s.line, `${s.page}: there's no ${target}`);
    if (listed.has(target)) say(`${GUIDE}SUMMARY.md`, s.line, `${s.page} is listed twice (first on line ${listed.get(target)})`);
    else listed.set(target, s.line);
    if (path.posix.dirname(target) !== GUIDE.slice(0, -1)) {
      say(`${GUIDE}SUMMARY.md`, s.line, `${s.page}: the guide is flat, every page in docs/guide/ (m2 docs names a page by its file name)`);
    }
  }
  for (const page of guidePages) {
    if (!listed.has(page)) say(page, 1, "not in docs/guide/SUMMARY.md: every page of the guide is listed there once");
    const lines = expanded(page);
    // A page made from code says so on its first line, in a comment the site doesn't show.
    const title = lines.findIndex((l) => l.trim() !== "" && !/^<!--.*-->\s*$/.test(l));
    if (title < 0 || !/^# \S/.test(lines[title])) {
      say(page, 1, 'a guide page starts with its title, "# Title"');
      continue;
    }
    const next = lines.slice(title + 1).find((l) => l.trim() !== "");
    if (!next || !next.startsWith("**In short**")) say(page, title + 2, "after its title, a guide page says **In short** (AGENTS.md, rule 10)");
  }
}

// The lines of a guide page with each whole-line {{#include}} filled in, as mdBook and m2 docs
// show it.
function expanded(page) {
  return included(path.join(ROOT, page), (f) => (fs.existsSync(f) ? fs.readFileSync(f, "utf8") : null));
}

// Every new song's AGENTS.md: short, and read where no relative link leads.
if (known.has(AGENTS)) {
  const lines = fs.readFileSync(path.join(ROOT, AGENTS), "utf8").replace(/\n$/, "").split("\n");
  if (lines.length > AGENTS_MAX) say(AGENTS, AGENTS_MAX + 1, `${lines.length} lines: every new song gets this page, so it is ${AGENTS_MAX} lines at most`);
}

// The guide's short list of what music2 can't do yet names only gaps open in the full list: a
// row `| 39 | …` of one of docs/gaps.md's tables.
const MISSING = `${GUIDE}missing.md`;
const GAPS = "docs/gaps.md";
if (known.has(MISSING) && known.has(GAPS)) {
  const open = new Set([...fs.readFileSync(path.join(ROOT, GAPS), "utf8").matchAll(/^\| (\d+) \|/gm)].map((m) => m[1]));
  text(MISSING).forEach((line, i) => {
    for (const m of withoutCode(line).matchAll(/(?<![\w#&])#(\d+)\b/g)) {
      if (!open.has(m[1])) say(MISSING, i + 1, `#${m[1]}: ${GAPS} has no open gap #${m[1]} (a row of its tables): take it off this page, or say what replaced it`);
    }
  });
}

// A page names the package's own version wherever it pins one, code included (a CDN's address): the
// site shows a release's guide (AGENT-45), so a pin of another version loads code without what the
// page shows. The release's pull request moves the version and every pin together.
const WEB = "core/web/package.json";
if (known.has(WEB)) {
  const version = JSON.parse(fs.readFileSync(path.join(ROOT, WEB), "utf8")).version;
  for (const file of markdown.filter((f) => f.startsWith(GUIDE) || f.startsWith("templates/"))) {
    fs.readFileSync(path.join(ROOT, file), "utf8").split("\n").forEach((line, i) => {
      for (const m of line.matchAll(/@music2\/web@([^\s/"'`)]+)/g)) {
        if (m[1] !== version) say(file, i + 1, `@music2/web@${m[1]}: the package is ${version} (${WEB}), so write @music2/web@${version}: the site shows each release's own guide, and its code loads that release (AGENT-45)`);
      }
    });
  }
}

// The site's address in the two other places that write it: what m2 docs prints, and the path
// mdBook builds the site for (its 404 page's links).
for (const [file, re, ok] of [
  ["apps/m2/src/docs.rs", /^pub const SITE: &str = "(.*)";$/m, (v) => v === SITE],
  ["docs/book.toml", /^site-url = "(.*)"$/m, (v) => SITE.endsWith(v)],
]) {
  if (!known.has(file)) continue;
  const src = fs.readFileSync(path.join(ROOT, file), "utf8");
  const m = re.exec(src);
  const line = m ? src.slice(0, m.index).split("\n").length : 1;
  if (!m || !ok(m[1])) say(file, line, `${m ? m[1] : "no site address"}: the site is ${SITE} (ci/links.mjs)`);
}

for (const p of problems) console.log(p);
console.log(`${markdown.length} Markdown files and ${forms.length} issue forms, ${problems.length === 0 ? "every link good" : `${problems.length} problem${problems.length === 1 ? "" : "s"}`}`);
process.exit(problems.length === 0 ? 0 : 1);
