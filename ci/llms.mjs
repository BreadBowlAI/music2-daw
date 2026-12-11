#!/usr/bin/env node
// ci/llms.mjs: the guide for agents that read Markdown (AGENT-17, WEB-37): each page's Markdown,
// and llms.txt, an index of them laid out as llmstxt.org says (a title, a summary as a quote, then
// parts of links).
//
//   node ci/llms.mjs site <dir>
//       into the site mdBook built in <dir> (ci/guide.sh check: target/guide), each page that
//       docs/guide/SUMMARY.md names as <page>.md, its includes filled in, and llms.txt, linking each
//       by the site's full address; then checks them: a page with no Markdown there, a link to a
//       file that isn't there, or an anchor that isn't a heading of the page it names, each fails
//
// As a module (ci/npm.mjs makes @music2/web's docs/ with it):
//   SITE                              the guide's website
//   guide(dir)                        the guide's pages, in SUMMARY.md's order:
//                                     [{ part, topic, title, short }]
//   markdown(topic, dir)              a page's Markdown, its includes filled in
//   localize(text, shipped)           the text, each link to a page of the guide not in `shipped`
//                                     (topics) made the site's full address
//   index(pages, { href, intro })     llms.txt's text: each page linked by href(topic)
//   problems(dir, { site })           every bad link of the .md files and llms.txt in dir, in words;
//                                     with `site`, a link to the site is looked for in dir
//
// In short: Node's own modules only; it never fetches a page. Exit 0 when good, 1 when not, 2 on a
// usage error.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { blank, ids, linksOf, withoutCode } from "./mdlib.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const GUIDE = path.join(ROOT, "docs/guide");
export const SITE = "https://breadbowlai.github.io/music2-daw/";

/** A line's Markdown made plain words: links and pictures to their text, no emphasis or code marks. */
const plain = (s) =>
  s
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\*\*|__|`/g, "")
    .trim();

/** The first sentence of the page's In short: its first point, or the words after "In short:". */
function shortOf(lines) {
  const at = lines.findIndex((l) => l.startsWith("**In short"));
  if (at < 0) return "";
  const same = /^\*\*In short:?\*\*:?\s*(.+)$/.exec(lines[at]);
  let first;
  if (same) first = same[1];
  else {
    // Its first point, with the lines it wraps onto (indented, or not starting another point).
    const rest = lines.slice(at + 1);
    const start = rest.findIndex((l) => l.trim() !== "");
    const point = [];
    for (const l of rest.slice(start)) {
      if (point.length && (l.trim() === "" || /^\s*([-*]|\d+\.)\s/.test(l) || l.startsWith("#"))) break;
      point.push(l.trim());
    }
    first = point.join(" ").replace(/^[-*]\s+/, "");
  }
  const words = plain(first);
  const end = words.search(/[.!?](\s|$)/);
  return end < 0 ? words : words.slice(0, end + 1);
}

export function guide(dir = GUIDE) {
  const pages = [];
  let part = "";
  for (const l of fs.readFileSync(path.join(dir, "SUMMARY.md"), "utf8").split("\n")) {
    const h = /^#\s+(.+)$/.exec(l);
    if (h && h[1] !== "Summary") part = h[1].trim();
    for (const m of withoutCode(l).matchAll(/\]\(([^)\s]+)\.md\)/g)) {
      const topic = m[1];
      const lines = markdown(topic, dir).split("\n");
      const title = (lines.find((x) => /^# \S/.test(x)) ?? `# ${topic}`).slice(2).trim();
      pages.push({ part, topic, title, short: shortOf(lines) });
    }
  }
  return pages;
}

export function markdown(topic, dir = GUIDE) {
  return fs
    .readFileSync(path.join(dir, `${topic}.md`), "utf8")
    .replace(/^[ \t]*\{\{#include ([^}\s]+)\}\}[ \t]*(\n|$)/gm, (_, file) => fs.readFileSync(path.join(dir, file), "utf8"));
}

export function localize(text, shipped, dir = GUIDE) {
  const lines = text.split("\n");
  const code = blank(lines);
  return lines
    .map((line, i) => {
      if (code[i] === "" && line !== "") return line;
      const shown = withoutCode(line);
      let out = "";
      let from = 0;
      for (const m of shown.matchAll(/\]\(([^)\s#]+)\.md(#[^)\s]*)?\)/g)) {
        const topic = m[1];
        if (shipped.includes(topic) || topic.includes("/") || !fs.existsSync(path.join(dir, `${topic}.md`))) continue;
        out += `${line.slice(from, m.index)}](${SITE}${topic}.html${m[2] ?? ""})`;
        from = m.index + m[0].length;
      }
      return out + line.slice(from);
    })
    .join("\n");
}

export function index(pages, { href, intro }) {
  let out = `# music2\n\n> ${intro.summary}\n\n${intro.more ? `${intro.more}\n\n` : ""}`;
  let part = null;
  for (const p of pages) {
    if (p.part !== part) {
      part = p.part;
      out += `${out.endsWith("\n\n") ? "" : "\n"}## ${part || "Welcome"}\n\n`;
    }
    out += `- [${p.title}](${href(p.topic)})${p.short ? `: ${p.short}` : ""}\n`;
  }
  return out;
}

export function problems(dir, { site = null } = {}) {
  const out = [];
  const files = fs.readdirSync(dir).filter((f) => f.endsWith(".md") || f === "llms.txt");
  const lines = new Map();
  const read = (f) => {
    if (!lines.has(f)) lines.set(f, blank(fs.readFileSync(path.join(dir, f), "utf8").split("\n")));
    return lines.get(f);
  };
  for (const file of files) {
    read(file).forEach((line, i) => {
      for (const link of linksOf(line)) {
        let [target, anchor] = link.split("#");
        if (site && target.startsWith(site)) target = target.slice(site.length);
        else if (/^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith("//")) continue;
        const where = `${file}:${i + 1}: ${link}`;
        const to = target === "" ? file : path.posix.normalize(path.posix.join(path.posix.dirname(file), decodeURIComponent(target)));
        if (to.startsWith("../") || !fs.existsSync(path.join(dir, to))) {
          out.push(`${where}: there's no ${to} here`);
        } else if (anchor && to.endsWith(".md") && !ids(read(to)).has(anchor)) {
          out.push(`${where}: ${to} has no heading #${anchor}`);
        }
      }
    });
  }
  return out;
}

/** The site's Markdown and llms.txt, written into `dir` and checked: the problems, in words. */
export function site(dir, guideDir = GUIDE) {
  const pages = guide(guideDir);
  for (const p of pages) fs.writeFileSync(path.join(dir, `${p.topic}.md`), markdown(p.topic, guideDir));
  const intro = {
    summary:
      "music2 is a music studio where a song is a small TypeScript program: an app, `m2` (its command line, for agents) and `@music2/web` (its songs in a web page or a game). This is its guide, each page as Markdown.",
    more: `An agent starts with [music2 for agents](${SITE}for-agents.md): which page fits its task, and how to get \`m2\`. One working on a song reads [Working on a music2 song](${SITE}agents.md); a game's coding agent, [Sound and music for a web game](${SITE}games.md). \`m2 docs <page>\` prints any page, matched to the \`m2\` you have.`,
  };
  fs.writeFileSync(path.join(dir, "llms.txt"), index(pages, { href: (t) => `${SITE}${t}.md`, intro }));
  const out = pages.filter((p) => !fs.existsSync(path.join(dir, `${p.topic}.md`))).map((p) => `${p.topic}.md: the page ${p.title} has no Markdown here`);
  return [...out, ...problems(dir, { site: SITE })];
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [cmd, dir] = process.argv.slice(2);
  if (cmd !== "site" || !dir || !fs.existsSync(dir)) {
    console.error(fs.readFileSync(fileURLToPath(import.meta.url), "utf8").split("\n").slice(5, 11).map((l) => l.slice(3)).join("\n"));
    process.exit(2);
  }
  const bad = site(dir);
  for (const b of bad) console.log(b);
  const n = guide().length;
  console.log(bad.length ? `ci/llms.mjs: ${bad.length} problem${bad.length === 1 ? "" : "s"} in the site's Markdown or llms.txt` : `ci/llms.mjs: llms.txt and ${n} pages' Markdown in ${dir}, every link good`);
  process.exit(bad.length ? 1 : 0);
}
