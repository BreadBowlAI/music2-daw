#!/usr/bin/env node
// ci/skill.mjs: the check of music2's Agent Skill (AGENT-35), skills/music2/SKILL.md, in the open
// Agent Skills format (agentskills.io).
//
//   node ci/skill.mjs [<skill folder>…]
//       checks each skill folder (every one under skills/ unless given): SKILL.md starts with its
//       frontmatter, between two lines ---, which YAML reads; its name is its folder's, in
//       lower-case letters, digits and single hyphens; its description is there, 1,024 characters
//       at most; it has 150 lines at most after the frontmatter; each relative link of each
//       Markdown file in the folder names a file in that folder (the skill is copied alone), and
//       each #anchor a heading there; and each `m2 <command>` or `npx @music2/web <command>` it
//       names in code is a command of m2, each `m2 docs <page>` a page of the guide
//
// As a module (ci/skill-test.mjs): DESCRIPTION_MAX, BODY_MAX, commands(), pages(),
// frontmatter(text) and problems(dir).
//
// In short: m2's commands are the headings of docs/guide/commands.md, which m2 docs commands makes
// from the one table (AGENT-12); the guide's pages, docs/guide/SUMMARY.md's. Node's own modules
// only; it reads no YAML library, so it takes one-line values alone. Exit 0 when good, 1 when not.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { blank, ids, linksOf } from "./mdlib.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
/** The Agent Skills format's limit on a description, and music2's on a skill's body. */
export const DESCRIPTION_MAX = 1024;
export const BODY_MAX = 150;
const NAME = /^[a-z0-9]+(-[a-z0-9]+)*$/;

/** m2's commands: the headings `## m2 <command>` of the commands page made from the one table. */
export function commands(root = ROOT) {
  const page = fs.readFileSync(path.join(root, "docs/guide/commands.md"), "utf8");
  return new Set([...page.matchAll(/^## m2 ([a-z][\w-]*)$/gm)].map((m) => m[1]));
}

/** The guide's pages, by the topic `m2 docs` takes, and `all`, which prints every page. */
export function pages(root = ROOT) {
  const summary = fs.readFileSync(path.join(root, "docs/guide/SUMMARY.md"), "utf8");
  return new Set([...[...summary.matchAll(/\]\(([\w-]+)\.md\)/g)].map((m) => m[1]), "all"]);
}

/** A one-line YAML value: [the value, or null, and what is wrong with it, or null]. */
function value(key, v) {
  if (v.startsWith('"')) {
    try {
      return [JSON.parse(v), null];
    } catch {
      return [null, `${key}: a double-quoted value YAML can't read: one line, its quotes and backslashes escaped`];
    }
  }
  if (v.startsWith("'")) {
    if (!/^'(?:[^']|'')*'$/.test(v)) return [null, `${key}: a single-quoted value YAML can't read: one line, each ' inside written ''`];
    return [v.slice(1, -1).replace(/''/g, "'"), null];
  }
  if (/^[>|]/.test(v)) return [null, `${key}: a block value: write it on one line, in double quotes if it needs them`];
  if (/^[[\]{}*&!%@`,?#-]/.test(v)) return [null, `${key}: a plain value starting with ${v[0]}, which YAML reads otherwise: write it in double quotes`];
  if (v.includes(": ")) return [null, `${key}: a plain value with ": " in it, which YAML reads as another key: write it in double quotes`];
  if (v.includes(" #")) return [null, `${key}: a plain value with " #" in it, which YAML reads as a comment: write it in double quotes`];
  return [v, null];
}

export function frontmatter(text) {
  const lines = text.split("\n");
  const fields = {};
  const line = {};
  if (lines[0] !== "---") {
    return { fields, line, body: text, bodyLine: 1, problems: ["SKILL.md:1: no frontmatter: the file starts with a line ---, then name: and description:, then a line ---"] };
  }
  const end = lines.indexOf("---", 1);
  if (end < 0) return { fields, line, body: "", bodyLine: lines.length, problems: ["SKILL.md:1: its frontmatter has no closing line ---"] };
  const problems = [];
  for (let i = 1; i < end; i++) {
    const l = lines[i];
    // A blank line, a comment, or a line of a map under a key (metadata:) is no key of its own.
    if (l.trim() === "" || l.trimStart().startsWith("#") || /^\s/.test(l)) continue;
    const m = /^([A-Za-z][\w-]*):(?:[ \t]+(.*))?$/.exec(l);
    if (!m) {
      problems.push(`SKILL.md:${i + 1}: a line YAML can't read as key: value`);
      continue;
    }
    const raw = (m[2] ?? "").trim();
    if (raw === "") continue; // a map's key (metadata:), its lines below
    const [v, wrong] = value(m[1], raw);
    if (wrong) problems.push(`SKILL.md:${i + 1}: ${wrong}`);
    else {
      fields[m[1]] = v;
      line[m[1]] = i + 1;
    }
  }
  return { fields, line, body: lines.slice(end + 1).join("\n"), bodyLine: end + 2, problems };
}

/** Every Markdown file under `dir`, by its path relative to it, `/`-separated. */
function markdownFiles(dir, under = dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) return markdownFiles(p, under);
    return e.name.endsWith(".md") ? [path.relative(under, p).split(path.sep).join("/")] : [];
  });
}

/** The code of a line: the whole line in a fenced block, else its code spans; [text…]. */
function codeOf(lines) {
  const code = blank(lines);
  return lines.map((l, i) => (code[i] === "" && l !== "" && !/^ {0,3}(`{3,}|~{3,})/.test(l) ? [l] : [...l.matchAll(/(`+)((?:(?!\1)[\s\S])*?)\1/g)].map((m) => m[2])));
}

export function problems(dir, { root = ROOT } = {}) {
  const file = path.join(dir, "SKILL.md");
  if (!fs.existsSync(file)) return [`${dir}: there's no SKILL.md`];
  const text = fs.readFileSync(file, "utf8");
  const fm = frontmatter(text);
  const out = [...fm.problems];
  const folder = path.basename(dir);
  if (fm.problems[0]?.includes("no frontmatter") || fm.problems[0]?.includes("no closing line")) {
    // Nothing more to read of it.
  } else {
    const { name, description } = fm.fields;
    if (name === undefined) out.push("SKILL.md:1: no name: the skill's folder's name");
    else if (!NAME.test(name) || name.length > 64) out.push(`SKILL.md:${fm.line.name}: name is ${name}: lower-case letters, digits and single hyphens, 64 at most`);
    else if (name !== folder) out.push(`SKILL.md:${fm.line.name}: name is ${name}, not ${folder}, the skill's folder's name`);
    if (description === undefined || description.trim() === "") out.push("SKILL.md:1: no description: say what the skill is for and when an agent should load it");
    else if (description.length > DESCRIPTION_MAX) out.push(`SKILL.md:${fm.line.description}: description is ${description.length} characters: ${DESCRIPTION_MAX} at most`);
  }
  const body = fm.body.replace(/\n$/, "").split("\n").length;
  if (body > BODY_MAX) out.push(`SKILL.md:${fm.bodyLine + BODY_MAX}: ${body} lines after its frontmatter: ${BODY_MAX} at most`);

  // Links: each relative one to a file in the folder, and its anchor to a heading of it.
  for (const md of markdownFiles(dir)) {
    const lines = blank(fs.readFileSync(path.join(dir, md), "utf8").split("\n"));
    lines.forEach((l, i) => {
      for (const link of linksOf(l)) {
        if (/^[a-z][a-z0-9+.-]*:/i.test(link) || link.startsWith("//")) continue;
        const where = `${md}:${i + 1}: ${link}`;
        const [p, anchor] = link.split("#");
        const to = p === "" ? md : path.posix.normalize(path.posix.join(path.posix.dirname(md), decodeURIComponent(p)));
        if (to.startsWith("../") || path.posix.isAbsolute(to)) out.push(`${where}: a relative link out of the skill's folder, which is copied alone: use the full address`);
        else if (!fs.existsSync(path.join(dir, to))) out.push(`${where}: there's no ${to} in the skill's folder`);
        else if (anchor && to.endsWith(".md") && !ids(blank(fs.readFileSync(path.join(dir, to), "utf8").split("\n"))).has(anchor)) out.push(`${where}: ${to} has no heading #${anchor}`);
      }
    });
  }

  // m2's commands and the guide's pages it names in code.
  const known = commands(root);
  const guide = pages(root);
  codeOf(text.split("\n")).forEach((spans, i) => {
    for (const span of spans) {
      const w = span.split(/\s+/).filter(Boolean);
      for (let j = 0; j < w.length; j++) {
        let at = -1;
        if (w[j].split("/").pop() === "m2") at = j + 1;
        else if (w[j] === "npx" && w[j + 1] === "@music2/web") at = j + 2;
        const cmd = w[at];
        if (at < 0 || !cmd || !/^[a-z]/.test(cmd)) continue;
        const said = at === j + 1 ? `m2 ${cmd}` : `npx @music2/web ${cmd}`;
        if (!known.has(cmd)) out.push(`SKILL.md:${i + 1}: \`${said}\`, which is no command of m2 (docs/guide/commands.md)`);
        else if (cmd === "docs" && /^[a-z]/.test(w[at + 1] ?? "") && !guide.has(w[at + 1].replace(/\.md$/, ""))) {
          out.push(`SKILL.md:${i + 1}: \`${said} ${w[at + 1]}\`, which is no page of the guide (docs/guide/SUMMARY.md)`);
        }
      }
    }
  });
  return out;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const given = process.argv.slice(2);
  const skills = path.join(ROOT, "skills");
  const dirs = given.length ? given : fs.existsSync(skills) ? fs.readdirSync(skills).map((d) => path.join(skills, d)).filter((d) => fs.statSync(d).isDirectory()) : [];
  const bad = dirs.flatMap((d) => problems(d).map((p) => `${path.relative(ROOT, d) || d}/${p}`));
  for (const b of bad) console.log(b);
  console.log(bad.length ? `ci/skill.mjs: ${bad.length} problem${bad.length === 1 ? "" : "s"}` : `ci/skill.mjs: ${dirs.length} skill${dirs.length === 1 ? "" : "s"}, every field, link, command and page good`);
  process.exit(bad.length ? 1 : 0);
}
