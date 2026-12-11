#!/usr/bin/env node
// ci/llms-test.mjs: the cases of ci/llms.mjs (AGENT-17, AGENT-34, WEB-37): the guide's site gets
// each page's Markdown, llms.txt and llms-full.txt (the whole guide in one file, every link the
// site's full address), every link of them good; a page with no Markdown, a link to no file, an
// anchor that isn't a heading and a relative link in llms-full.txt are each said; a link to a page
// a package doesn't carry becomes the site's full address, and none in code. ci/pr.sh lint runs it
// ("llms.txt").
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

import { blank, linksOf } from "./mdlib.mjs";
import { SITE, addressed, guide, index, localize, markdown, problems, site, whole } from "./llms.mjs";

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

/** The text with each link's target taken out, `[text]()`: what is left of a page but its links. */
const unlinked = (text) => text.replace(/\]\([^)\s]*\)/g, "]()");

test("site: llms-full.txt, the whole guide in SUMMARY.md's order, each page its Markdown, every link the site's full address (AGENT-34)", () => {
  const dir = scratch();
  assert.deepEqual(site(dir), []);
  const full = fs.readFileSync(path.join(dir, "llms-full.txt"), "utf8");
  assert.match(full, /^# music2\n\n> \S/);
  // llms.txt names it, by its full address.
  assert.ok(fs.readFileSync(path.join(dir, "llms.txt"), "utf8").includes(`](${SITE}llms-full.txt)`), "llms.txt names llms-full.txt");
  // Each page after a line naming its address, in SUMMARY.md's order.
  const marks = [...full.matchAll(/^<!-- page: (\S+) -->$/gm)];
  assert.deepEqual(
    marks.map((m) => m[1]),
    guide().map((p) => `${SITE}${p.topic}.html`),
  );
  // Each page as its own Markdown is, its includes filled in, but for its links' targets.
  marks.forEach((m, i) => {
    const topic = guide()[i].topic;
    const body = full.slice(m.index + m[0].length + 1, i + 1 < marks.length ? marks[i + 1].index : full.length).replace(/\n+$/, "");
    assert.equal(unlinked(body), unlinked(markdown(topic)).replace(/\n+$/, ""), `${topic}: its Markdown, but for its links`);
  });
  // Every link outside code is a full address: a page's, a heading's, a picture's.
  const relative = blank(full.split("\n")).flatMap((l, i) => linksOf(l).filter((k) => !/^[a-z][a-z0-9+.-]*:/i.test(k)).map((k) => `${i + 1}: ${k}`));
  assert.deepEqual(relative, [], "a relative link in llms-full.txt");
  for (const link of [`${SITE}images/screenshot.png`, `${SITE}for-agents.html#make-a-song`, `${SITE}games.html#music-parts-and-to`]) {
    assert.ok(full.includes(`](${link})`), `llms-full.txt links ${link}`);
  }
});

test("problems: in llms-full.txt, a relative link, a page that isn't there and a heading a page hasn't got are each said", () => {
  const dir = scratch();
  site(dir);
  fs.appendFileSync(path.join(dir, "llms-full.txt"), `\n[a](games.md) [b](${SITE}nowhere.html) [c](${SITE}games.html#no-such-heading) [d](#here) \`[e](games.md)\`\n`);
  const said = problems(dir, { site: SITE });
  for (const words of [
    "llms-full.txt:",
    "games.md: a relative link, and every link of llms-full.txt is the site's full address",
    `${SITE}nowhere.html: there's no nowhere.html here`,
    `${SITE}games.html#no-such-heading: games.md has no heading #no-such-heading`,
    "#here: a relative link",
  ]) {
    assert.ok(said.some((s) => s.includes(words)), `${words} in:\n${said.join("\n")}`);
  }
  assert.equal(said.filter((s) => s.startsWith("llms-full.txt:")).length, 4, `the link in code is no link:\n${said.join("\n")}`);
});

test("addressed: a page's links to pages, to its own headings and to pictures made the site's full address, or kept beside it; code left", () => {
  const text = [
    "See [Packs](packs.md), [a part](web-page.md#a-page), [here](#here) and ![a picture](images/screenshot.png).",
    "Not [out](https://example.com/x.md), [nowhere](nowhere.md) or `[code](packs.md)`.",
    "```",
    "[block](packs.md)",
    "```",
    "",
  ].join("\n");
  assert.equal(
    addressed(text, "games"),
    [
      `See [Packs](${SITE}packs.html), [a part](${SITE}web-page.html#a-page), [here](${SITE}games.html#here) and ![a picture](${SITE}images/screenshot.png).`,
      "Not [out](https://example.com/x.md), [nowhere](nowhere.md) or `[code](packs.md)`.",
      "```",
      "[block](packs.md)",
      "```",
      "",
    ].join("\n"),
  );
  // A package keeps what it carries beside it: its pages, its own headings as its page's, its pictures.
  const keep = (p) => p.startsWith("images/") || ["games", "web-page"].includes(p.replace(/\.md(#.*)?$/, ""));
  assert.equal(
    addressed(text, "games", { keep }).split("\n")[0],
    `See [Packs](${SITE}packs.html), [a part](web-page.md#a-page), [here](games.md#here) and ![a picture](images/screenshot.png).`,
  );
});

test("whole: the intro, then each page after its address, its links addressed", () => {
  const pages = guide().filter((p) => ["welcome", "for-agents"].includes(p.topic));
  const text = whole(pages, { intro: { summary: "A summary.", more: "More." } });
  assert.ok(text.startsWith(`# music2\n\n> A summary.\n\nMore.\n\n<!-- page: ${SITE}welcome.html -->\n# Welcome to music2\n`), text.slice(0, 200));
  assert.ok(text.includes(`\n\n<!-- page: ${SITE}for-agents.html -->\n# music2 for agents\n`));
  assert.ok(text.endsWith("\n") && !text.endsWith("\n\n"), "one newline at its end");
  const kept = whole(pages, { intro: { summary: "A summary." }, keep: (p) => p.startsWith("for-agents.md") });
  assert.ok(kept.includes("\n<!-- page: for-agents.md -->\n") && kept.includes("](for-agents.md#make-a-song)"), "a kept page is named by its file");
});
