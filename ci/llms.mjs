#!/usr/bin/env node
// ci/llms.mjs: the guide for agents that read Markdown (AGENT-17, AGENT-34, WEB-37): each page's
// Markdown; llms.txt, an index of them laid out as llmstxt.org says (a title, a summary as a quote,
// then parts of links); and llms-full.txt, every page in one file.
//
//   node ci/llms.mjs site <dir>
//       into the site mdBook built in <dir> (ci/guide.sh check: target/guide), each page that
//       docs/guide/SUMMARY.md names as <page>.md, its includes filled in; llms.txt, linking each by
//       the site's full address; and llms-full.txt, every page in SUMMARY.md's order, each link made
//       the site's full address. Then checks them: a page with no Markdown there, a link to a file
//       that isn't there, an anchor that isn't a heading of the page it names, or a relative link
//       in llms-full.txt, each fails
//
// As a module (ci/npm.mjs makes @music2/web's docs/ with it):
//   HOME                              the website's address (SITE-2)
//   SITE                              the guide's: HOME and docs/
//   guide(dir)                        the guide's pages, in SUMMARY.md's order:
//                                     [{ part, topic, title, short }]
//   markdown(topic, dir)              a page's Markdown, its includes filled in
//   localize(text, shipped)           the text, each link to a page of the guide not in `shipped`
//                                     (topics) made the site's full address
//   addressed(text, topic, { keep })  page `topic`'s text, each relative link to a page of the
//                                     guide, a heading of its own or a picture made the site's full
//                                     address, but a path keep(path) keeps (`games.md#x`,
//                                     `images/x.png`), written so
//   index(pages, { href, intro })     llms.txt's text: each page linked by href(topic)
//   whole(pages, { intro, keep })     llms-full.txt's text: the intro, then each page after a line
//                                     naming its address, its links addressed
//   problems(dir, { site })           every bad link of the .md files, llms.txt and llms-full.txt in
//                                     dir, in words; with `site`, a link to the site is looked for in
//                                     dir, and llms-full.txt may have no relative link
//
// In short: Node's own modules only; it never fetches a page. Exit 0 when good, 1 when not, 2 on a
// usage error.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { blank, ids, linksOf, withoutCode } from "./mdlib.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const GUIDE = path.join(ROOT, "docs/guide");
// The website's address, written here alone (SITE-2): ci/links.mjs and ci/site.mjs read it. The
// guide is under docs/ (SITE-1).
export const HOME = "https://breadbowlai.github.io/music2-daw/";
export const SITE = `${HOME}docs/`;
/** A link with a scheme (https:, mailto:) or to another host: a full address. */
const full = (link) => /^[a-z][a-z0-9+.-]*:/i.test(link) || link.startsWith("//");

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

/** The text, each inline link's target outside code given to `to(target)`, and replaced by what it
 * returns, unless that is null. Lines of a fenced code block and code spans are left as they are. */
function relinked(text, to) {
  const lines = text.split("\n");
  const code = blank(lines);
  return lines
    .map((line, i) => {
      if (code[i] === "" && line !== "") return line;
      const shown = withoutCode(line);
      let out = "";
      let from = 0;
      for (const m of shown.matchAll(/\]\(([^)\s]+)\)/g)) {
        const target = to(m[1]);
        if (target === null) continue;
        out += `${line.slice(from, m.index)}](${target})`;
        from = m.index + m[0].length;
      }
      return out + line.slice(from);
    })
    .join("\n");
}

export function localize(text, shipped, dir = GUIDE) {
  return relinked(text, (link) => {
    const m = /^([^#]+)\.md(#.*)?$/.exec(link);
    if (!m || full(link)) return null;
    const topic = m[1];
    if (shipped.includes(topic) || topic.includes("/") || !fs.existsSync(path.join(dir, `${topic}.md`))) return null;
    return `${SITE}${topic}.html${m[2] ?? ""}`;
  });
}

export function addressed(text, topic, { keep = () => false, dir = GUIDE } = {}) {
  return relinked(text, (link) => {
    if (full(link)) return null;
    let at;
    if (link.startsWith("#")) at = `${topic}.md${link}`;
    else if (/^images\/[^#]+$/.test(link) && fs.existsSync(path.join(dir, link))) at = link;
    else {
      const m = /^([\w-]+)\.md(#.*)?$/.exec(link);
      if (!m || !fs.existsSync(path.join(dir, `${m[1]}.md`))) return null;
      at = link;
    }
    return keep(at) ? at : `${SITE}${at.replace(/\.md(#|$)/, ".html$1")}`;
  });
}

/** llms.txt's and llms-full.txt's start: the title, the summary as a quote, then more words. */
const head = (intro) => `# music2\n\n> ${intro.summary}\n\n${intro.more ? `${intro.more}\n\n` : ""}`;

export function index(pages, { href, intro }) {
  let out = head(intro);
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

export function whole(pages, { intro, keep = () => false, dir = GUIDE }) {
  const href = (topic) => (keep(`${topic}.md`) ? `${topic}.md` : `${SITE}${topic}.html`);
  const each = pages.map((p) => `<!-- page: ${href(p.topic)} -->\n${addressed(markdown(p.topic, dir), p.topic, { keep, dir }).replace(/\n+$/, "")}\n`);
  return head(intro) + each.join("\n");
}

export function problems(dir, { site = null } = {}) {
  const out = [];
  const files = fs.readdirSync(dir).filter((f) => f.endsWith(".md") || f === "llms.txt" || f === "llms-full.txt");
  const lines = new Map();
  const read = (f) => {
    if (!lines.has(f)) lines.set(f, blank(fs.readFileSync(path.join(dir, f), "utf8").split("\n")));
    return lines.get(f);
  };
  for (const file of files) {
    read(file).forEach((line, i) => {
      for (const link of linksOf(line)) {
        const where = `${file}:${i + 1}: ${link}`;
        let [target, anchor] = link.split("#");
        if (site && target.startsWith(site)) target = target.slice(site.length);
        else if (full(target)) continue;
        else if (site && file === "llms-full.txt") {
          out.push(`${where}: a relative link, and every link of llms-full.txt is the site's full address (AGENT-34)`);
          continue;
        }
        const to = target === "" ? file : path.posix.normalize(path.posix.join(path.posix.dirname(file), decodeURIComponent(target)));
        // A page of the site is its HTML; its headings are its Markdown's, beside it.
        const md = to.endsWith(".html") ? to.replace(/\.html$/, ".md") : to;
        if (to.startsWith("../") || !fs.existsSync(path.join(dir, to))) {
          out.push(`${where}: there's no ${to} here`);
        } else if (anchor && md.endsWith(".md") && fs.existsSync(path.join(dir, md)) && !ids(read(md)).has(anchor)) {
          out.push(`${where}: ${md} has no heading #${anchor}`);
        }
      }
    });
  }
  return out;
}

/** The site's Markdown, llms.txt and llms-full.txt, written into `dir` and checked: the problems,
 * in words. */
export function site(dir, guideDir = GUIDE) {
  const pages = guide(guideDir);
  for (const p of pages) fs.writeFileSync(path.join(dir, `${p.topic}.md`), markdown(p.topic, guideDir));
  const summary =
    "music2 is a music studio where a song is a small TypeScript program: an app, `m2` (its command line, for agents) and `@music2/web` (its songs in a web page or a game).";
  const intro = {
    summary: `${summary} This is its guide, each page as Markdown.`,
    more: `An agent starts with [music2 for agents](${SITE}for-agents.md): which page fits its task, and how to get \`m2\`. One working on a song reads [Working on a music2 song](${SITE}agents.md); a game's coding agent, [Sound and music for a web game](${SITE}games.md). The whole guide in one file, to read or search at once: [llms-full.txt](${SITE}llms-full.txt). \`m2 docs <page>\` prints any page, matched to the \`m2\` you have.`,
  };
  fs.writeFileSync(path.join(dir, "llms.txt"), index(pages, { href: (t) => `${SITE}${t}.md`, intro }));
  const fullIntro = {
    summary: `${summary} This is its whole guide in one file.`,
    more: `Each page of [llms.txt](${SITE}llms.txt) follows, in its order, as its own Markdown is on the site, after a line \`<!-- page: <its address> -->\`. Every link is the site's full address: a page's own headings too. It is the guide of music2's newest release; \`m2 docs <page>\` prints a page matched to the \`m2\` you have.`,
  };
  fs.writeFileSync(path.join(dir, "llms-full.txt"), whole(pages, { intro: fullIntro, dir: guideDir }));
  const out = pages.filter((p) => !fs.existsSync(path.join(dir, `${p.topic}.md`))).map((p) => `${p.topic}.md: the page ${p.title} has no Markdown here`);
  return [...out, ...problems(dir, { site: SITE })];
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [cmd, dir] = process.argv.slice(2);
  if (cmd !== "site" || !dir || !fs.existsSync(dir)) {
    console.error(fs.readFileSync(fileURLToPath(import.meta.url), "utf8").split("\n").slice(5, 13).map((l) => l.slice(3)).join("\n"));
    process.exit(2);
  }
  const bad = site(dir);
  for (const b of bad) console.log(b);
  const n = guide().length;
  const size = Math.round(fs.statSync(path.join(dir, "llms-full.txt")).size / 1000);
  console.log(
    bad.length
      ? `ci/llms.mjs: ${bad.length} problem${bad.length === 1 ? "" : "s"} in the site's Markdown, llms.txt or llms-full.txt`
      : `ci/llms.mjs: llms.txt, llms-full.txt (${size} KB) and ${n} pages' Markdown in ${dir}, every link good`,
  );
  process.exit(bad.length ? 1 : 0);
}
