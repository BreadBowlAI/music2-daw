// ci/mdlib.mjs: what the docs' checks read of Markdown, shared by ci/links.mjs (every link of the
// repo's docs), ci/llms.mjs (the guide's Markdown and llms.txt, AGENT-17) and ci/npm.mjs (the docs
// inside @music2/web, WEB-37).
//
//   blank(lines)            the lines, each of a fenced code block made "" (so line numbers hold)
//   withoutCode(line)       the line, its code spans made spaces
//   slug(heading)           GitHub's id for a heading's text (mdBook makes the same for plain ones)
//   ids(lines)              the ids a Markdown file's headings and <a name|id> give, as a Set
//   linksOf(line)           every link of a line: inline links and pictures, reference
//                           definitions, autolinks, and HTML's href and src
//   included(file, read)    a guide page's lines, each whole-line {{#include <path>}} filled in, as
//                           mdBook and m2 docs show it; `read(path)` gives a file's text or null
//
// In short: plain functions of text, Node's own modules only; no file is read here but by `read`.

import path from "node:path";

export function blank(lines) {
  let fence = null;
  return lines.map((l) => {
    const m = /^ {0,3}(`{3,}|~{3,})/.exec(l);
    if (fence) {
      if (m && m[1][0] === fence[0] && m[1].length >= fence.length && /^ {0,3}[`~]+\s*$/.test(l)) fence = null;
      return "";
    }
    if (m) {
      fence = m[1];
      return "";
    }
    return l;
  });
}

export function withoutCode(line) {
  return line.replace(/(`+)(?:(?!\1)[\s\S])*?\1/g, (m) => " ".repeat(m.length));
}

// Its text as shown, in lower case, without punctuation but - and _, spaces as -.
export function slug(heading) {
  const shown = heading
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/<[^>]+>/g, "")
    .replace(/`/g, "")
    .replace(/(\*\*|__|\*|_(?=\S)|(?<=\S)_)/g, (m) => (m === "_" ? "_" : ""))
    .trim()
    .toLowerCase();
  return shown.replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, "").replace(/ /g, "-");
}

// A second heading with the same id gets -1, a third -2. `lines` are a file's, code blanked.
export function ids(lines) {
  const seen = new Map();
  const out = new Set();
  for (const l of lines) {
    const h = /^ {0,3}#{1,6}\s+(.*?)\s*#*\s*$/.exec(l);
    if (h) {
      const base = slug(h[1]);
      const n = seen.get(base) ?? 0;
      seen.set(base, n + 1);
      out.add(n === 0 ? base : `${base}-${n}`);
    }
    for (const m of l.matchAll(/<a\s+(?:name|id)="([^"]+)"/g)) out.add(m[1]);
  }
  return out;
}

export function linksOf(line) {
  const out = [];
  const l = withoutCode(line);
  for (const m of l.matchAll(/\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)/g)) out.push(m[1]);
  const def = /^ {0,3}\[[^\]]+\]:\s+<?(\S+?)>?(\s|$)/.exec(l);
  if (def) out.push(def[1]);
  for (const m of l.matchAll(/<(https?:\/\/[^>\s]+)>/g)) out.push(m[1]);
  for (const m of l.matchAll(/\b(?:href|src)="([^"]+)"/g)) out.push(m[1]);
  return out;
}

export function included(file, read) {
  return (read(file) ?? "").split("\n").flatMap((l) => {
    const m = /^\s*\{\{#include ([^}\s]+)\}\}\s*$/.exec(l);
    if (!m) return [l];
    const text = read(path.join(path.dirname(file), m[1]));
    return text === null ? [l] : text.split("\n");
  });
}
