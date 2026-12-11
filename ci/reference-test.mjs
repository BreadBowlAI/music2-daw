#!/usr/bin/env node
// ci/reference-test.mjs: the cases of ci/reference.mjs (AGENT-39, AGENT-40), the reference pages
// made from TypeScript: on a small .d.ts, each export's signature as TypeScript then its doc
// comment, each member of its types the same way, overloads together, nothing @internal, every
// link of the contents a heading of the page; a component's call, id, category and values, each
// declaration as written; an export or a member without a doc comment refused, by its file and
// line; and a committed page that isn't what the code makes, said. ci/pr.sh quick runs it
// ("reference"), after the web build.
//
//   node --test ci/reference-test.mjs
//
// In short: on fixtures in a scratch folder, with the TypeScript of the app's code editor
// (web/node_modules: run the web build first).

import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test, { after } from "node:test";

import { ids } from "./mdlib.mjs";
import { fresh, make, typescript } from "./reference.mjs";

const ts = await typescript();

/** A scratch folder holding `files`, by their paths, taken away when the tests end. */
function scratch(files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "m2-reference-test-"));
  after(() => fs.rmSync(dir, { recursive: true, force: true }));
  for (const [f, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true });
    fs.writeFileSync(path.join(dir, f), text);
  }
  return dir;
}

const PLAYER = `// In short: a player, for the reference's test.

/**
 * Open the song at \`url\`. Rejects in words: a bundle the check refuses.
 * A second line of the same paragraph.
 */
export function open(url: string, options?: OpenOptions): Promise<Song>;

/** What \`open\` takes. */
export interface OpenOptions {
  /** Stops the downloads: open rejects with "Opening the song was stopped." */
  signal?: AbortSignal;
  /** @internal */
  secret?: number;
}

/** A song, opened. */
export interface Song {
  /** Its name. */
  readonly name: string;
  /** Start playing. Resolves once the sound runs. */
  play(): Promise<void>;
  /** Each state the engine tells. */
  on(event: "state", f: (s: string) => void): () => void;
  /** Each beat or bar: \`time\` is when it sounds. */
  on(event: "beat", f: (beat: number, time: number) => void): () => void;
  on(event: "bar", f: (bar: number, time: number) => void): () => void;
}

/** @internal */
export function hidden(): void;
`;

const SPEC = {
  page: "docs/player.md",
  title: "Player reference",
  from: ["player.d.ts"],
  short: ["Every export of the player.", "How to use it: [the player](player-guide.md)."],
  modules: [{ name: "player", file: "player.d.ts" }],
};

test("a function and the members of each type: TypeScript, then its doc comment; nothing @internal", () => {
  const root = scratch({ "player.d.ts": PLAYER });
  const page = make(SPEC, ts, root);
  const lines = page.split("\n");
  assert.match(lines[0], /^<!-- Made by ci\/reference\.mjs from player\.d\.ts: .*ci\/guide\.sh gen\. -->$/);
  assert.equal(lines[1], "# Player reference");
  assert.ok(page.includes("**In short**\n- Every export of the player.\n- How to use it: [the player](player-guide.md).\n- This page is made from"), page);
  assert.ok(
    page.includes(
      "### open()\n\n```ts\nfunction open(url: string, options?: OpenOptions): Promise<Song>;\n```\n\n" +
        "Open the song at `url`. Rejects in words: a bundle the check refuses. A second line of the same paragraph.\n",
    ),
    page,
  );
  assert.ok(page.includes("### OpenOptions\n\n```ts\ninterface OpenOptions\n```\n\nWhat `open` takes.\n"), page);
  assert.ok(page.includes('#### OpenOptions.signal\n\n```ts\nsignal?: AbortSignal;\n```\n\nStops the downloads: open rejects with "Opening the song was stopped."\n'), page);
  assert.ok(page.includes("#### Song.name\n\n```ts\nreadonly name: string;\n```\n\nIts name.\n"), page);
  assert.ok(page.includes("#### Song.play()\n\n```ts\nplay(): Promise<void>;\n```\n\nStart playing. Resolves once the sound runs.\n"), page);
  // Overloads under one heading, each doc comment after the signatures it covers.
  assert.ok(
    page.includes(
      '#### Song.on()\n\n```ts\non(event: "state", f: (s: string) => void): () => void;\n```\n\nEach state the engine tells.\n\n' +
        '```ts\non(event: "beat", f: (beat: number, time: number) => void): () => void;\non(event: "bar", f: (bar: number, time: number) => void): () => void;\n```\n\n' +
        "Each beat or bar: `time` is when it sounds.\n",
    ),
    page,
  );
  assert.ok(!page.includes("secret") && !page.includes("hidden"), "nothing @internal");
  assert.equal(page.match(/^#### Song\.on\(\)$/gm).length, 1, "one heading for the overloads");
  // In the file's order, and every link of the contents a heading of the page.
  const order = ["### open()", "### OpenOptions", "### Song"].map((h) => page.indexOf(`\n${h}\n`));
  assert.deepEqual([...order].sort((a, b) => a - b), order);
  const have = ids(lines);
  const links = [...page.matchAll(/\]\(#([^)]+)\)/g)].map((m) => m[1]);
  assert.ok(links.includes("open") && links.includes("song") && have.has("songon"), links.join(" "));
  for (const l of links) assert.ok(have.has(l), `#${l} is a heading`);
});

test("a module in groups: its own heading and words, a heading for each group, what no group names last", () => {
  const root = scratch({ "player.d.ts": PLAYER });
  const spec = { ...SPEC, modules: [{ name: "player", file: "player.d.ts", groups: [{ title: "songs", names: ["Song", "open"] }] }] };
  const page = make(spec, ts, root);
  const lines = page.split("\n");
  const heads = lines.filter((l) => /^##? /.test(l));
  assert.deepEqual(heads, ["# Player reference", "## Contents", "## player", "## Songs (player)", "## More of player"]);
  assert.ok(page.indexOf("### Song\n") < page.indexOf("### open()\n") && page.indexOf("### open()\n") < page.indexOf("### OpenOptions\n"), page);
  assert.ok(page.includes("## player\n\nA player, for the reference's test.\n"), "the file's words, under the module's heading");
  const have = ids(lines);
  const contents = lines.filter((l) => l.startsWith("- ["));
  assert.equal(contents.length, 2);
  for (const m of contents.join(" ").matchAll(/\]\(#([^)]+)\)/g)) assert.ok(have.has(m[1]), `#${m[1]} is a heading`);
  assert.throws(() => make({ ...spec, modules: [{ ...spec.modules[0], groups: [{ title: "x", names: ["Nothing"] }] }] }, ts, root), /names Nothing, which player\.d\.ts doesn't export/);
});

test("a doc comment's list and table keep their lines; its other lines are joined", () => {
  const doc = `/**
 * How it plays:
 * - \`fast\`: soon,
 *   very soon.
 * - \`slow\`: later.
 *
 * | Name | Means |
 * |---|---|
 * | a | one |
 */
export type Speed = "fast" | "slow";
`;
  const page = make(SPEC, ts, scratch({ "player.d.ts": `${PLAYER}\n${doc}` }));
  assert.ok(page.includes("How it plays:\n\n- `fast`: soon, very soon.\n- `slow`: later.\n\n| Name | Means |\n|---|---|\n| a | one |\n"), page);
});

test("an export or a member without a doc comment is refused, by its file and line", () => {
  const root = scratch({ "player.d.ts": `${PLAYER}\nexport interface Volume {\n  /** Everything. */\n  master: number;\n  muted: boolean;\n}\n` });
  const at = PLAYER.split("\n").length;
  assert.throws(
    () => make(SPEC, ts, root),
    (e) => {
      assert.match(e.message, new RegExp(`player\\.d\\.ts:${at + 1}: Volume has no doc comment`));
      assert.match(e.message, new RegExp(`player\\.d\\.ts:${at + 4}: Volume\\.muted has no doc comment`));
      assert.doesNotMatch(e.message, /master/);
      return true;
    },
  );
});

test("words a page would read as HTML (`<song>` outside backticks) are refused", () => {
  const root = scratch({ "player.d.ts": PLAYER.replace("Open the song at `url`.", "Open the song m2 export <song> --web wrote.") });
  assert.throws(() => make(SPEC, ts, root), /as HTML: write it in backticks.*\nOpen the song m2 export <song> --web wrote\./s);
});

// A component of a package, as std's: its call, id, category and values.
const CORE = `export declare class Signal { private kind: unknown }
export type Audio = Signal & { readonly audio: true };
export type Value = Signal | number;
export declare function component(desc: object, body: (...args: any[]) => unknown): any;
export declare function signature<F>(): { f?: F };
export declare function kernel(id: string, inputs: object): Audio;
export declare const control: any;
export declare const port: any;
export declare const setting: any;
`;
const FX = `import { component, control, kernel, port, setting, signature, type Audio, type Value } from "@m2/core";

// Read every sample.
const CUTOFF = control.hz(1000)
  .range(20, 20000)
  .log();

/** Darker: removes the highs above \`cutoff\`. */
export const lowpass = component(
  {
    id: "lowpass",
    signature: signature<(x: Audio, cutoff?: Value) => Audio>(),
    inputs: { in: port.audio() },
    controls: { cutoff: CUTOFF },
    settings: { mode: setting.choice(["a", "b"], "a") },
    output: port.audio(),
    positional: ["cutoff"],
    editor: { category: "Filter", description: "Darker: removes the highs" },
  },
  (x: Audio) => kernel("std:svf", { in: x }),
);
`;

test("a component: its call, its id and category, and each value as declared", () => {
  const root = scratch({ "core.d.ts": CORE, "fx.ts": FX });
  const spec = {
    page: "docs/fx.md",
    title: "Effects reference",
    from: ["fx.ts"],
    short: ["Every effect."],
    compilerOptions: { paths: { "@m2/core": ["./core.d.ts"] } },
    modules: [{ name: "std/fx", file: "fx.ts", package: "std" }],
  };
  const page = make(spec, ts, root);
  assert.ok(page.includes("### lowpass()\n\n```ts\nlowpass(x: Audio, cutoff?: Value): Audio\n```\n\nDarker: removes the highs above `cutoff`.\n"), page);
  assert.ok(page.includes("Its id is `std:lowpass`. The editor lists it as an effect, under Filter: \"Darker: removes the highs\"."), page);
  assert.ok(page.includes("A call may end with an options object of any of `cutoff`, `mode` and `bypass` (`true` turns it off)."), page);
  assert.ok(
    page.includes(
      "| Name | Is | Declared as |\n|---|---|---|\n" +
        "| `in` | input | `port.audio()` |\n" +
        "| `cutoff` | control | `control.hz(1000).range(20, 20000).log()` |\n" +
        '| `mode` | setting | `setting.choice(["a", "b"], "a")` |\n',
    ),
    page,
  );
});

test("fresh: a committed page that isn't what the code makes is said, with how to make it again", () => {
  const root = scratch({ "player.d.ts": PLAYER });
  assert.deepEqual(fresh([SPEC], ts, root), ["docs/player.md isn't there: run ci/guide.sh gen, and commit it"]);
  fs.mkdirSync(path.join(root, "docs"));
  fs.writeFileSync(path.join(root, "docs/player.md"), make(SPEC, ts, root));
  assert.deepEqual(fresh([SPEC], ts, root), []);
  fs.appendFileSync(path.join(root, "docs/player.md"), "by hand\n");
  assert.deepEqual(fresh([SPEC], ts, root), ["docs/player.md isn't what ci/reference.mjs makes from player.d.ts now: run ci/guide.sh gen, and commit it"]);
});
