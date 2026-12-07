#!/usr/bin/env node
// ci/llms-test.mjs: the cases of ci/llms.mjs (AGENT-17, WEB-37): the guide's site gets each page's
// Markdown and llms.txt, every link of them good; a page with no Markdown, a link to no file and an
// anchor that isn't a heading are each said; a link to a page a package doesn't carry becomes the
// site's full address, and none in code. ci/pr.sh lint runs it ("llms.txt").
//
//   node --test ci/llms-test.mjs
//
// In short: on the repo's own guide, in a scratch folder. Node's own modules only.

import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { SITE, guide, index, localize, markdown, problems, site } from "./llms.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const GUIDE = path.join(ROOT, "docs/guide");
/** A scratch folder laid out as mdBook builds the site: each page's HTML and the pictures. */
function scratch() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "m2-llms-test-"));
  for (const p of guide()) fs.writeFileSync(path.join(dir, `${p.topic}.html`), "<!doctype html>");
  fs.cpSync(path.join(GUIDE, "images"), path.join(dir, "images"), { recursive: true });
  return dir;
}

test("the guide's pages, in SUMMARY.md's order, each with its title and the first line of its In short", () => {
  const pages = guide();
  const listed = [...fs.readFileSync(path.join(GUIDE, "SUMMARY.md"), "utf8").matchAll(/\]\(([^)]+)\.md\)/g)].map((m) => m[1]);
  assert.deepEqual(
    pages.map((p) => p.topic),
    listed,
  );
  const web = pages.find((p) => p.topic === "web-page");
  assert.equal(web.title, "A song in your web page");
  assert.equal(web.part, "The manual");
  assert.ok(web.short.startsWith("@music2/web plays a music2 song in a web page you write") && !web.short.includes("`"), web.short);
  assert.ok(pages.every((p) => p.short !== ""), `every page has an In short: ${pages.filter((p) => !p.short).map((p) => p.topic)}`);
});

test("site: each page's Markdown, its includes filled in, and llms.txt, every link good", () => {
  const dir = scratch();
  assert.deepEqual(site(dir), []);
  for (const p of guide()) assert.ok(fs.existsSync(path.join(dir, `${p.topic}.md`)), p.topic);
  // agents.md is templates/song-agents.md, included.
  assert.equal(fs.readFileSync(path.join(dir, "agents.md"), "utf8"), fs.readFileSync(path.join(ROOT, "templates/song-agents.md"), "utf8"));
  assert.equal(markdown("agents"), fs.readFileSync(path.join(dir, "agents.md"), "utf8"));
  const llms = fs.readFileSync(path.join(dir, "llms.txt"), "utf8");
  assert.match(llms, /^# music2\n\n> \S/);
  const parts = [...llms.matchAll(/^## (.+)$/gm)].map((m) => m[1]);
  assert.deepEqual(parts, ["Welcome", "Getting started", "The manual", "Working on a song as an agent", "Reference"]);
  assert.ok(llms.includes(`- [A song in your web page](${SITE}web-page.md): `), llms);
  assert.equal([...llms.matchAll(/^- \[/gm)].length, guide().length, "one line a page");
});

test("problems: a page with no Markdown, a link to no file, an anchor that isn't a heading", () => {
  const dir = scratch();
  site(dir);
  fs.rmSync(path.join(dir, "songs.md"));
  fs.appendFileSync(path.join(dir, "games.md"), "\n[nowhere](nowhere.md) [here](#no-such-heading) [there](web-page.md#nope) `[code](skipped.md)`\n");
  const said = problems(dir, { site: SITE });
  for (const words of [
    "llms.txt:",
    `${SITE}songs.md: there's no songs.md here`,
    "nowhere.md: there's no nowhere.md here",
    "#no-such-heading: games.md has no heading #no-such-heading",
    "web-page.md#nope: web-page.md has no heading #nope",
  ]) {
    assert.ok(said.some((s) => s.includes(words)), `${words} in:\n${said.join("\n")}`);
  }
  assert.ok(!said.some((s) => s.includes("skipped.md")), "a link in code is no link");
  assert.deepEqual(site(dir), [], "site() writes each page again, whole");
});

test("localize: a link to a page a package doesn't carry becomes the site's, its anchor kept; code is left", () => {
  const text = "See [Packs](packs.md) and [the page](web-page.md#a-page), and `[x](packs.md)`.\n```\n[y](packs.md)\n```\n[z](nowhere.md)\n";
  assert.equal(
    localize(text, ["web-page"]),
    `See [Packs](${SITE}packs.html) and [the page](web-page.md#a-page), and \`[x](packs.md)\`.\n\`\`\`\n[y](packs.md)\n\`\`\`\n[z](nowhere.md)\n`,
  );
});

test("index: llmstxt.org's layout, each page linked by href", () => {
  const pages = [
    { part: "", topic: "welcome", title: "Welcome", short: "Hello." },
    { part: "Games", topic: "games", title: "Games", short: "" },
  ];
  assert.equal(
    index(pages, { href: (t) => `${t}.md`, intro: { summary: "A summary.", more: "More." } }),
    "# music2\n\n> A summary.\n\nMore.\n\n## Welcome\n\n- [Welcome](welcome.md): Hello.\n\n## Games\n\n- [Games](games.md)\n",
  );
});
