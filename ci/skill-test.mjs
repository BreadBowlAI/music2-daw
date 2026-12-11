#!/usr/bin/env node
// ci/skill-test.mjs: the cases of ci/skill.mjs (AGENT-35): the repo's Agent Skill,
// skills/music2/SKILL.md, has its frontmatter (name: music2, a description of 1,024 characters at
// most that YAML reads), a body of 150 lines at most, a relative link only to a file in its own
// folder, and names in code only commands m2 has and pages the guide has; and each way one of those
// can go wrong is said. ci/pr.sh lint runs it ("skill").
//
//   node --test ci/skill-test.mjs
//
// In short: on the repo's own skill, and on scratch copies of it. Node's own modules only.

import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { BODY_MAX, DESCRIPTION_MAX, commands, frontmatter, pages, problems } from "./skill.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const SKILL = path.join(ROOT, "skills/music2");

/** A scratch copy of the skill, in a folder named music2 as the skill's own is: its folder. */
function copy() {
  const dir = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "m2-skill-test-")), "music2");
  fs.cpSync(SKILL, dir, { recursive: true });
  return dir;
}

const read = (dir) => fs.readFileSync(path.join(dir, "SKILL.md"), "utf8");
const write = (dir, text) => fs.writeFileSync(path.join(dir, "SKILL.md"), text);

test("the repo's skill: named music2, said when to load, short, every link, command and page good (AGENT-35)", () => {
  assert.deepEqual(problems(SKILL), []);
  const { fields, body } = frontmatter(read(SKILL));
  assert.equal(fields.name, "music2");
  assert.ok(fields.description.length <= DESCRIPTION_MAX, `${fields.description.length} characters`);
  // When to load it: music or sound, a song's folder, m2, a web page or a game with @music2/web.
  for (const words of ["music", "sound", "music2.toml", "m2", "@music2/web", "web game"]) {
    assert.ok(fields.description.includes(words), `the description says ${words}`);
  }
  // What the body says: the loop, the rules, a game's way in, and m2 docs for the rest.
  for (const words of ["m2 check", "m2 listen", "m2 render", "--as", "npx @music2/web agents", "docs/games.md", "m2 docs <page>", "npx skills add BreadBowlAI/music2-daw"]) {
    assert.ok(body.includes(words), `the body says ${words}`);
  }
});

test("commands and pages: m2's commands from docs/guide/commands.md's headings, the guide's pages from SUMMARY.md", () => {
  const known = commands();
  for (const name of ["new", "check", "listen", "render", "docs", "agents", "add-track", "clips"]) assert.ok(known.has(name), name);
  assert.ok(!known.has("frob") && !known.has("How"), "only the headings ## m2 <command>");
  const guide = pages();
  for (const topic of ["for-agents", "agents", "listening", "games", "commands"]) assert.ok(guide.has(topic), topic);
  assert.ok(guide.has("all"), "m2 docs all prints every page");
});

test("frontmatter: YAML's plain and quoted values, and what isn't frontmatter", () => {
  assert.deepEqual(frontmatter("---\nname: music2\ndescription: \"Say: this\"\nlicense: 'MIT'\n---\n# Body\n"), {
    fields: { name: "music2", description: "Say: this", license: "MIT" },
    line: { name: 2, description: 3, license: 4 },
    body: "# Body\n",
    bodyLine: 6,
    problems: [],
  });
  assert.deepEqual(frontmatter("# No frontmatter\n").problems, ["SKILL.md:1: no frontmatter: the file starts with a line ---, then name: and description:, then a line ---"]);
  assert.deepEqual(frontmatter("---\nname: music2\n").problems, ["SKILL.md:1: its frontmatter has no closing line ---"]);
  const said = frontmatter("---\nname: music2\ndescription: Load it when: music\nnote: a # comment\n---\n").problems.join("\n");
  assert.ok(said.includes('SKILL.md:3: description: a plain value with ": " in it, which YAML reads as another key: write it in double quotes'), said);
  assert.ok(said.includes('SKILL.md:4: note: a plain value with " #" in it, which YAML reads as a comment: write it in double quotes'), said);
});

test("each way the skill can go wrong is said", () => {
  const cases = [
    // [what is done to SKILL.md, the words said]
    [(t) => t.replace(/^---\n[\s\S]*?\n---\n/, ""), "SKILL.md:1: no frontmatter"],
    [(t) => t.replace(/^name: music2$/m, "name: music3"), "name is music3, not music2, the skill's folder's name"],
    [(t) => t.replace(/^name: music2$/m, "name: Music_2"), "name is Music_2: lower-case letters, digits and single hyphens, 64 at most"],
    [(t) => t.replace(/^description: .*$/m, ""), "SKILL.md:1: no description: say what the skill is for and when an agent should load it"],
    [(t) => t.replace(/^description: .*$/m, `description: ${"a".repeat(DESCRIPTION_MAX + 1)}`), `description is ${DESCRIPTION_MAX + 1} characters: ${DESCRIPTION_MAX} at most`],
    [(t) => `${t}\nSee [more](references/nope.md).\n`, "references/nope.md: there's no references/nope.md in the skill's folder"],
    [(t) => `${t}\nSee [the guide](../../docs/guide/games.md).\n`, "../../docs/guide/games.md: a relative link out of the skill's folder, which is copied alone: use the full address"],
    [(t) => `${t}\nRun \`m2 frob .\`.\n`, "`m2 frob`, which is no command of m2 (docs/guide/commands.md)"],
    [(t) => `${t}\n\`\`\`bash\nnpx @music2/web frob audio/music\n\`\`\`\n`, "`npx @music2/web frob`, which is no command of m2 (docs/guide/commands.md)"],
    [(t) => `${t}\nRead \`m2 docs nopage\`.\n`, "`m2 docs nopage`, which is no page of the guide (docs/guide/SUMMARY.md)"],
    [(t) => `${t}${"\nmore".repeat(BODY_MAX)}\n`, `lines after its frontmatter: ${BODY_MAX} at most`],
  ];
  for (const [change, words] of cases) {
    const dir = copy();
    write(dir, change(read(dir)));
    const said = problems(dir);
    assert.ok(said.some((s) => s.includes(words)), `${words}\nin:\n${said.join("\n")}`);
  }
  // A command named in plain words, outside code, and a link in code are left alone.
  const dir = copy();
  write(dir, `${read(dir)}\nThe word m2 frob, and \`[x](../nowhere.md)\`.\n`);
  assert.deepEqual(problems(dir), []);
  // A link to a file in its folder is good.
  fs.mkdirSync(path.join(dir, "references"));
  fs.writeFileSync(path.join(dir, "references/more.md"), "# More\n");
  write(dir, `${read(dir)}\nSee [more](references/more.md).\n`);
  assert.deepEqual(problems(dir), []);
});
