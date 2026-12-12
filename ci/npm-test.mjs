#!/usr/bin/env node
// ci/npm-test.mjs: the cases of `m2` from npm that need no build (WEB-30, WEB-31, WEB-37):
// @music2/web's fields and its platform packages', the launcher, run from a scratch node_modules
// with a stand-in for m2 (a shell script), and the docs, example game and README @music2/web
// carries. ci/pr.sh lint runs it ("npm launcher"); ci/release.sh check installs the real tarballs
// (ci/npm.mjs check).
//
//   node --test ci/npm-test.mjs
//
// In short: the launcher's words for a computer with no package, a package that isn't installed,
// one of another version, and an m2 that doesn't start; and that the arguments, the exit status
// and the signals pass through, by process.execve and by a child. Node's own modules only.

import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { PLATFORMS, here, packageFor, unsupported } from "../core/web/bin/launch.mjs";
import { privateAddress } from "../core/web/tools/iphone/serve.mjs";
import { DOCS, blockPaths, docs, iphoneCheck, manifest, shipped } from "./npm.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const WEB = path.join(ROOT, "core/web");
const web = JSON.parse(fs.readFileSync(path.join(WEB, "package.json"), "utf8"));
const FIX = "delete node_modules and package-lock.json, then run npm install";
const mine = packageFor(here());

// A stand-in for m2: its arguments, NUL-separated, into $OUT/args, and its M2_LAUNCHER into
// $OUT/launcher ("unset" without one); then what the first asks. `wait`
// waits (30 s at most) for SIGTERM or SIGINT, writes which into $OUT/got, and ends by it.
const STAND_IN = `#!/bin/sh
printf '%s\\0' "$@" > "$OUT/args"
printf '%s' "\${M2_LAUNCHER-unset}" > "$OUT/launcher"
case $1 in
  exit) exit "$2" ;;
  wait)
    for s in TERM INT; do trap "echo $s > \\"\\$OUT/got\\"; kill \\$pid; trap - $s; kill -$s \\$\\$" $s; done
    sleep 30 &
    pid=$!
    echo ready > "$OUT/ready"
    wait $pid ;;
esac
`;

/** A scratch project with @music2/web's launcher in its node_modules, and this computer's platform
 * package when `cli` is given: `{ version, m2 }`, m2 the program's text (none: no bin/m2), `mode`
 * its mode. Also `out`, for what the stand-in writes, and `child.mjs`, which runs the launcher with
 * no process.execve, as an older Node would. */
function project({ cli } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "m2-npm-test-"));
  const w = path.join(dir, "node_modules/@music2/web");
  fs.mkdirSync(path.join(w, "bin"), { recursive: true });
  fs.copyFileSync(path.join(WEB, "package.json"), path.join(w, "package.json"));
  for (const f of web.files.filter((f) => f.startsWith("bin/"))) fs.copyFileSync(path.join(WEB, f), path.join(w, f));
  if (cli) {
    const c = path.join(dir, "node_modules", mine.pkg);
    fs.mkdirSync(path.join(c, "bin"), { recursive: true });
    fs.writeFileSync(path.join(c, "package.json"), JSON.stringify(manifest(mine, cli.version ?? web.version)));
    if (cli.m2 !== undefined) fs.writeFileSync(path.join(c, "bin/m2"), cli.m2, { mode: cli.mode ?? 0o755 });
  }
  fs.mkdirSync(path.join(dir, "out"));
  fs.writeFileSync(
    path.join(dir, "child.mjs"),
    'import { main } from "./node_modules/@music2/web/bin/launch.mjs";\nmain(process.argv.slice(2), { execve: false });\n',
  );
  return dir;
}

/** The node arguments that run the launcher in `dir`: its bin, or child.mjs (no execve). */
const launcher = (dir, execve) => [execve ? path.join(dir, "node_modules/@music2/web/bin/m2.mjs") : path.join(dir, "child.mjs")];

/** The launcher run to its end: { status, signal, stdout, stderr }. */
function launch(dir, args, { execve = true, env = {} } = {}) {
  const r = spawnSync(process.execPath, [...launcher(dir, execve), ...args], {
    cwd: dir,
    env: { ...process.env, OUT: path.join(dir, "out"), ...env },
    encoding: "utf8",
    timeout: 30_000,
  });
  if (r.error) throw r.error;
  return r;
}

/** Resolves once `ok()` is true; rejects after `ms`. */
async function until(ok, ms, what) {
  const end = Date.now() + ms;
  while (!ok()) {
    if (Date.now() > end) throw new Error(`waited ${ms} ms for ${what}`);
    await new Promise((r) => setTimeout(r, 20));
  }
}

/** How `child` ended: [code, signal]; killed (and rejected) if it takes over `ms`. */
function ended(child, ms) {
  return new Promise((resolve, reject) => {
    const t = setTimeout(() => {
      child.kill("SIGKILL");
      reject(new Error(`the launcher didn't end within ${ms} ms`));
    }, ms);
    child.on("exit", (code, signal) => {
      clearTimeout(t);
      resolve([code, signal]);
    });
  });
}

test("this computer has a package of m2 (the tests below need one)", () => {
  assert.ok(mine, `no package of m2 for ${JSON.stringify(here())}: these tests run where music2 is built`);
});

test("the platform packages are a Mac with Apple silicon and Linux on x64 with glibc", () => {
  assert.deepEqual(
    PLATFORMS.map(({ pkg, os, cpu, libc }) => ({ pkg, os, cpu, libc })),
    [
      { pkg: "@music2/cli-darwin-arm64", os: "darwin", cpu: "arm64", libc: undefined },
      { pkg: "@music2/cli-linux-x64-gnu", os: "linux", cpu: "x64", libc: "glibc" },
    ],
  );
});

test("@music2/web lists each platform package in optionalDependencies, at its own version, music2's", () => {
  const music2 = JSON.parse(fs.readFileSync(path.join(ROOT, "web/package.json"), "utf8")).version;
  assert.equal(web.version, music2, "core/web/package.json's version is music2's (web/package.json's)");
  assert.deepEqual(web.optionalDependencies, Object.fromEntries(PLATFORMS.map((p) => [p.pkg, web.version])));
  assert.equal(web.dependencies, undefined, "no other dependency (WEB-9)");
});

test("@music2/web's bin m2 is the launcher, shipped, with no script, and public from 0.5.0", () => {
  assert.deepEqual(web.bin, { m2: "bin/m2.mjs" });
  for (const f of ["bin/m2.mjs", "bin/launch.mjs", "js/engine.wasm", "LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY-NOTICES.txt"]) {
    assert.ok(web.files.includes(f), `files names ${f}`);
  }
  assert.equal(web.scripts, undefined);
  // The owner made it public for 0.5.0 (WEB-9): "private": true would stop npm publishing it,
  // and the release workflow's npm job would never run (WEB-47).
  assert.equal(web.private, undefined, "@music2/web is public: core/web/package.json says nothing of private");
  assert.match(fs.readFileSync(path.join(WEB, "bin/m2.mjs"), "utf8"), /^#!\/usr\/bin\/env node\n/);
});

test("each platform package's fields: os, cpu, libc on Linux, no script, no bin, kept unplugged", () => {
  for (const p of PLATFORMS) {
    const m = manifest(p, "1.2.3");
    assert.equal(m.name, p.pkg);
    assert.equal(m.version, "1.2.3");
    assert.deepEqual(m.os, [p.os]);
    assert.deepEqual(m.cpu, [p.cpu]);
    assert.deepEqual(m.libc, p.os === "linux" ? ["glibc"] : undefined, `${p.pkg}'s libc`);
    assert.equal(m.scripts, undefined, `${p.pkg} has no script`);
    assert.equal(m.bin, undefined, `${p.pkg} has no bin of its own`);
    assert.equal(m.preferUnplugged, true);
    assert.equal(m.license, "MIT OR Apache-2.0");
  }
});

test("each computer finds its package, or none", () => {
  const find = (os, cpu, libc) => packageFor({ os, cpu, libc })?.pkg ?? null;
  assert.equal(find("darwin", "arm64"), "@music2/cli-darwin-arm64");
  assert.equal(find("linux", "x64", "glibc"), "@music2/cli-linux-x64-gnu");
  assert.equal(find("linux", "x64", "musl"), null);
  assert.equal(find("linux", "arm64", "glibc"), null);
  assert.equal(find("darwin", "x64"), null);
  assert.equal(find("win32", "x64"), null);
});

test("words: no package for this computer", () => {
  const plan = "A WebAssembly build of m2, which will run wherever Node runs, is planned.";
  const use = "use a Mac with Apple silicon, or Linux on x64 with glibc";
  assert.equal(unsupported({ os: "win32", cpu: "x64" }), `m2 doesn't run on Windows on x64 yet: ${use} (on Windows, WSL is one). ${plan}`);
  assert.equal(unsupported({ os: "darwin", cpu: "x64" }), `m2 doesn't run on an Intel Mac yet: ${use}. ${plan}`);
  assert.equal(unsupported({ os: "linux", cpu: "x64", libc: "musl" }), `m2 doesn't run on Linux on x64 with musl yet: ${use}. ${plan}`);
  assert.equal(unsupported({ os: "linux", cpu: "arm64", libc: "glibc" }), `m2 doesn't run on Linux on ARM64 yet: ${use}. ${plan}`);
});

test("words: its package isn't installed (a lockfile from another computer, --omit=optional)", () => {
  for (const execve of [true, false]) {
    const r = launch(project(), ["--version"], { execve });
    assert.equal(r.status, 1, r.stderr);
    assert.equal(r.stdout, "");
    const [first, ...rest] = r.stderr.split("\n");
    assert.equal(first, `m2 isn't installed for this computer: ${FIX}, without --omit=optional.`);
    const why = rest.join("\n");
    for (const words of [mine.pkg, mine.words, "another kind of computer", "--omit=optional", "--no-optional", "copied from another computer"]) {
      assert.ok(why.includes(words), `the words name ${words}:\n${r.stderr}`);
    }
  }
});

test("words: another version", () => {
  const r = launch(project({ cli: { version: "0.0.1", m2: STAND_IN } }), ["--version"]);
  assert.equal(r.status, 1, r.stderr);
  assert.equal(r.stderr.split("\n")[0], `m2 is 0.0.1 and @music2/web is ${web.version}, and they must be one version: ${FIX}.`);
  assert.equal(r.stdout, "");
});

test("words: an m2 that doesn't start (none there, or not a program)", () => {
  for (const cli of [{}, { m2: STAND_IN, mode: 0o644 }]) {
    for (const execve of [true, false]) {
      const r = launch(project({ cli }), ["--version"], { execve });
      assert.equal(r.status, 1, r.stderr);
      assert.match(r.stderr.split("\n")[0], new RegExp(`^m2 didn't start \\(.+\\): ${FIX}\\.$`));
    }
  }
});

test("the arguments and the exit status pass through", () => {
  const args = ["exit", "7", "b c", "", "--flag=1", "é", "$HOME", "*"];
  for (const execve of [true, false]) {
    const dir = project({ cli: { m2: STAND_IN } });
    const r = launch(dir, args, { execve });
    assert.equal(r.status, 7, `${execve ? "execve" : "child"}: ${r.stderr}`);
    assert.deepEqual(fs.readFileSync(path.join(dir, "out/args"), "utf8").split("\0").slice(0, -1), args);
  }
});

test("m2 runs with M2_LAUNCHER=npm, so a song it makes names npx @music2/web (FMT-23)", () => {
  for (const execve of [true, false]) {
    for (const env of [{}, { M2_LAUNCHER: "yarn" }]) {
      const dir = project({ cli: { m2: STAND_IN } });
      const r = launch(dir, ["exit", "0"], { execve, env });
      assert.equal(r.status, 0, r.stderr);
      assert.equal(fs.readFileSync(path.join(dir, "out/launcher"), "utf8"), "npm", `${execve ? "execve" : "child"}, ${JSON.stringify(env)}`);
    }
  }
});

test("a signal sent to the launcher reaches m2, and the launcher ends by it", async () => {
  for (const execve of [true, false]) {
    for (const sig of ["SIGTERM", "SIGINT"]) {
      const dir = project({ cli: { m2: STAND_IN } });
      const child = spawn(process.execPath, [...launcher(dir, execve), "wait"], {
        cwd: dir,
        env: { ...process.env, OUT: path.join(dir, "out") },
        stdio: "ignore",
      });
      const end = ended(child, 15_000);
      await until(() => fs.existsSync(path.join(dir, "out/ready")), 15_000, "m2 to start");
      child.kill(sig);
      assert.deepEqual(await end, [null, sig], `${execve ? "execve" : "child"}, ${sig}`);
      assert.equal(fs.readFileSync(path.join(dir, "out/got"), "utf8"), `${sig.slice(3)}\n`, "m2 got the signal");
    }
  }
});

/** A scratch project with @music2/web installed as npm installs it, its js/ too (a stand-in for the
 * engine module, js/engine.wasm), and no package of m2: its folder. */
function withJs() {
  const dir = project();
  const w = path.join(dir, "node_modules/@music2/web");
  for (const f of web.files.filter((f) => f.startsWith("js/"))) {
    fs.mkdirSync(path.dirname(path.join(w, f)), { recursive: true });
    if (f === "js/engine.wasm") fs.writeFileSync(path.join(w, f), Buffer.from([0, 97, 115, 109, 1, 0, 0, 0, 1, 2, 3]));
    else fs.copyFileSync(path.join(WEB, f), path.join(w, f));
  }
  return dir;
}

/** Each module `file` (in folder `js`) imports by `./<name>.mjs`. */
const importsOf = (js, file) => [...fs.readFileSync(path.join(js, file), "utf8").matchAll(/^\s*import\s[^;]*?from\s+"\.\/([\w-]+\.mjs)"\s*;/gm)].map((m) => m[1]);

test("copy-engine copies the engine and its Worker with every module the Worker needs, and nothing else (WEB-49)", () => {
  for (const execve of [true, false]) {
    const dir = withJs();
    const r = launch(dir, ["copy-engine", "public/music2-web"], { execve });
    assert.equal(r.status, 0, r.stderr);
    const to = path.join(dir, "public/music2-web");
    const got = fs.readdirSync(to).sort();
    assert.ok(got.includes("engine.wasm") && got.includes("worker.mjs"), `the engine and its Worker: ${got}`);
    // Closed: each module copied imports only modules copied. And each is needed: reached from the Worker.
    const reached = new Set();
    const visit = (f) => !reached.has(f) && (reached.add(f), importsOf(to, f).forEach(visit));
    visit("worker.mjs");
    for (const f of got.filter((f) => f.endsWith(".mjs"))) for (const i of importsOf(to, f)) assert.ok(got.includes(i), `${f} imports ${i}, which was copied`);
    assert.deepEqual(got, ["engine.wasm", ...[...reached].sort()].sort(), "nothing but the engine and what the Worker reaches");
    assert.ok(!got.includes("index.mjs") && !got.includes("player.mjs"), "not the page's own modules");
    for (const f of got) assert.ok(fs.readFileSync(path.join(to, f)).equals(fs.readFileSync(path.join(dir, "node_modules/@music2/web/js", f))), `${f} as the package has it`);
    assert.match(r.stdout, /copied @music2\/web \S+'s engine into public\/music2-web: engine\.wasm, worker\.mjs/);
    assert.match(r.stdout, /engineFiles\("\/music2-web\/"\)/, "it says the call, with the folder's address when it can tell it");
  }
});

test("copy-engine runs without a package of m2, and changes no other file of the folder (WEB-49)", () => {
  const dir = withJs();
  fs.mkdirSync(path.join(dir, "dist"));
  fs.writeFileSync(path.join(dir, "dist/worker.mjs"), "old");
  fs.writeFileSync(path.join(dir, "dist/mine.js"), "mine");
  const r = launch(dir, ["copy-engine", "dist"]);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(fs.readFileSync(path.join(dir, "dist/mine.js"), "utf8"), "mine");
  assert.notEqual(fs.readFileSync(path.join(dir, "dist/worker.mjs"), "utf8"), "old", "an older copy replaced");
});

test("copy-engine refuses in words, copying nothing: no folder, two, a file; --help says how (WEB-49)", () => {
  const dir = withJs();
  const usage = "Name the folder to copy the engine into, such as public/music2-web: npx @music2/web copy-engine <folder>.";
  for (const args of [["copy-engine"], ["copy-engine", "a", "b"], ["copy-engine", "--to", "a"]]) {
    const r = launch(dir, args);
    assert.equal(r.status, 2, JSON.stringify(args));
    assert.equal(r.stderr.split("\n")[0], usage, JSON.stringify(args));
  }
  fs.writeFileSync(path.join(dir, "taken"), "");
  const f = launch(dir, ["copy-engine", "taken"]);
  assert.equal(f.status, 1);
  assert.equal(f.stderr.trim(), "taken is a file: name a folder to copy the engine into.");
  assert.ok(!fs.existsSync(path.join(dir, "a")) && !fs.existsSync(path.join(dir, "b")), "nothing made");
  const h = launch(dir, ["copy-engine", "--help"]);
  assert.equal(h.status, 0);
  assert.match(h.stdout, /^usage: npx @music2\/web copy-engine <folder>\n/);
});

/** @music2/web laid out in a scratch folder as `ci/npm.mjs pack` lays it out, from the source tree:
 * each file of `files` that core/web holds (not the engine, the licences: a release's), and docs/
 * made. Its folder. */
function packageOf() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "m2-npm-docs-"));
  for (const f of web.files) {
    if (f === "docs/") docs(path.join(dir, "docs"), web.version);
    else if (fs.existsSync(path.join(WEB, f))) fs.cpSync(path.join(WEB, f), path.join(dir, f), { recursive: true, filter: (src) => !/[/\\](node_modules|dist)$/.test(src) });
  }
  return dir;
}

test("@music2/web's files name its README, its docs and the example game (WEB-37)", () => {
  for (const f of ["README.md", "docs/", "examples/three-game/"]) assert.ok(web.files.includes(f), `files names ${f}`);
  assert.ok(!fs.existsSync(path.join(WEB, "docs")), "core/web has no docs/: ci/npm.mjs pack makes it from docs/guide/");
});

test("@music2/web carries CHANGELOG.md, its first part this version's (WEB-37)", () => {
  assert.ok(web.files.includes("CHANGELOG.md"), "files names CHANGELOG.md");
  const dir = packageOf();
  assert.deepEqual(shipped(dir, web.version), []);
  // A changelog whose first part is another version's, and none, are each said.
  fs.writeFileSync(path.join(dir, "CHANGELOG.md"), "# What changed\n\n## 0.0.1\n\n- Something old.\n");
  const said = shipped(dir, web.version).join("\n");
  assert.ok(said.includes(`CHANGELOG.md's first part is 0.0.1, not this version, ${web.version}: write what changed in it first`), said);
  fs.rmSync(path.join(dir, "CHANGELOG.md"));
  assert.ok(shipped(dir, web.version).includes("there's no CHANGELOG.md"), shipped(dir, web.version).join("\n"));
  fs.rmSync(dir, { recursive: true, force: true });
});

test("the docs it carries: each page a game needs, as the site's Markdown, llms.txt and llms-full.txt; every link good", () => {
  const dir = packageOf();
  assert.deepEqual(shipped(dir, web.version), []);
  // listening.md since track agent-formats: the games guide sends a game's agent there (WEB-37).
  assert.ok(DOCS.includes("listening"), "@music2/web carries listening.md");
  assert.deepEqual(fs.readdirSync(path.join(dir, "docs")).sort(), [...DOCS.map((t) => `${t}.md`), "llms.txt", "llms-full.txt"].sort());
  const llms = fs.readFileSync(path.join(dir, "docs/llms.txt"), "utf8");
  assert.match(llms, new RegExp(`^# music2\n\n> The docs of @music2/web ${web.version.replace(/\./g, "\\.")}: `));
  for (const t of DOCS) assert.match(llms, new RegExp(`\\]\\(${t}\\.md\\)`), `llms.txt links ${t}.md`);
  assert.ok(llms.includes("](llms-full.txt)"), "llms.txt names llms-full.txt");
  // A link to a page it doesn't carry is the site's.
  const page = fs.readFileSync(path.join(dir, "docs/web-page.md"), "utf8");
  assert.ok(page.includes("](https://breadbowlai.github.io/music2-daw/docs/songs.html#export-for-a-web-page)"), "web-page.md's link to songs.md");
});

test("llms-full.txt: the pages it carries in one file, in SUMMARY.md's order; a link to one of them its file beside it, any other the site's (AGENT-34)", () => {
  const dir = packageOf();
  const full = fs.readFileSync(path.join(dir, "docs/llms-full.txt"), "utf8");
  assert.match(full, new RegExp(`^# music2\n\n> The docs of @music2/web ${web.version.replace(/\./g, "\\.")}: `));
  const order = fs.readFileSync(path.join(ROOT, "docs/guide/SUMMARY.md"), "utf8").match(/\]\([^)]+\.md\)/g).map((l) => l.slice(2, -4));
  assert.deepEqual(
    [...full.matchAll(/^<!-- page: (\S+) -->$/gm)].map((m) => m[1]),
    order.filter((t) => DOCS.includes(t)).map((t) => `${t}.md`),
  );
  // games.md's link to listening.md stays beside it, matched to this version; one to songs.md is the site's.
  assert.match(full, /\]\(listening\.md#[\w-]+\)/, "a link to listening.md, a page it carries");
  assert.ok(full.includes("](https://breadbowlai.github.io/music2-daw/docs/songs.html#export-for-a-web-page)"), "a link to songs.md, the site's");
  assert.ok(!/\]\(#/.test(full), "a heading of a page is named with its page's file: games.md#…");
  assert.deepEqual(shipped(dir, web.version), []);
  fs.rmSync(path.join(dir, "docs/llms-full.txt"));
  assert.ok(shipped(dir, web.version).includes("there's no docs/llms-full.txt"), shipped(dir, web.version).join("\n"));
  fs.rmSync(dir, { recursive: true, force: true });
});

test("a page missing, a link to no file and an anchor that isn't a heading are each said", () => {
  const dir = packageOf();
  fs.rmSync(path.join(dir, "docs/code.md"));
  fs.appendFileSync(path.join(dir, "docs/games.md"), "\n[gone](gone.md) [here](#not-a-heading)\n");
  fs.appendFileSync(path.join(dir, "docs/llms-full.txt"), "\n[far](games.md#not-there-either)\n");
  fs.mkdirSync(path.join(dir, "examples/three-game/node_modules"));
  const said = shipped(dir, web.version).join("\n");
  for (const words of [
    "there's no docs/code.md",
    "docs/games.md",
    "gone.md: there's no gone.md here",
    "#not-a-heading: games.md has no heading #not-a-heading",
    "docs/llms-full.txt:",
    "games.md#not-there-either: games.md has no heading #not-there-either",
    "examples/three-game/node_modules is in it",
  ]) {
    assert.ok(said.includes(words), `${words}:\n${said}`);
  }
});

test("every path music2's block names under node_modules/@music2/web/ is in the package (AGENT-16)", () => {
  const block = fs.readFileSync(path.join(ROOT, "templates/game-agents.md"), "utf8");
  const paths = blockPaths(block);
  for (const p of ["docs/games.md", "examples/three-game/", "js/index.d.ts"]) assert.ok(paths.includes(p), `the block names ${p}: ${paths}`);
  const dir = packageOf();
  for (const p of paths) {
    assert.ok(fs.existsSync(path.join(dir, p)), `the package has ${p}`);
    assert.ok(web.files.some((f) => f === p || (f.endsWith("/") && p.startsWith(f))), `files covers ${p}`);
  }
});

test("every path a game's song's AGENTS.md names under node_modules/@music2/web/ is in the package (AGENT-22)", () => {
  const page = fs.readFileSync(path.join(ROOT, "templates/game-song-agents.md"), "utf8");
  const paths = blockPaths(page);
  for (const p of ["docs/games.md", "docs/listening.md"]) assert.ok(paths.includes(p), `the page names ${p}: ${paths}`);
  const dir = packageOf();
  for (const p of paths) assert.ok(fs.existsSync(path.join(dir, p)), `the package has ${p}`);
});

test("the example game asks for @music2/web at its own version, so a copy installs the one it was written for", () => {
  const example = JSON.parse(fs.readFileSync(path.join(WEB, "examples/three-game/package.json"), "utf8"));
  assert.equal(example.dependencies["@music2/web"], `^${web.version}`, "core/web/examples/three-game/package.json follows core/web/package.json's version");
});

test("the web page guide's copy line takes every module index.mjs loads, so a site copied by hand plays", () => {
  const line = fs.readFileSync(path.join(ROOT, "docs/guide/web-page.md"), "utf8").match(/^cp core\/web\/js\/\{([^}]+)\} /m);
  assert.ok(line, "docs/guide/web-page.md copies core/web/js/{…}");
  const copied = line[1].split(",");
  // What index.mjs imports, and what those import, and the Worker and the worklet each loads by its URL.
  const reached = new Set();
  const visit = (f) => {
    if (reached.has(f)) return;
    reached.add(f);
    for (const m of fs.readFileSync(path.join(WEB, "js", f), "utf8").matchAll(/(?:from |new URL\()"\.\/([\w-]+\.mjs)"/g)) visit(m[1]);
  };
  visit("index.mjs");
  assert.deepEqual([...reached].filter((f) => !copied.includes(f)).sort(), [], "docs/guide/web-page.md's cp line leaves out a module the page loads");
  for (const f of copied) assert.ok(fs.existsSync(path.join(WEB, "js", f)), `core/web/js/${f}, which the guide copies, is there`);
  assert.ok(copied.includes("index.d.ts"), "the guide copies the types");
});

test("@music2/web carries the iPhone check: its page, its logic and its server (WEB-45)", async () => {
  for (const f of ["tools/iphone/index.html", "tools/iphone/check.mjs", "tools/iphone/serve.mjs"]) assert.ok(web.files.includes(f), `files names ${f}`);
  const dir = packageOf();
  assert.deepEqual(shipped(dir, web.version), []);
  // Laid out as npm installs it, with an engine and a web bundle standing in: each file the page
  // asks the server for is found, every module of js/ it loads among them.
  fs.writeFileSync(path.join(dir, "js/engine.wasm"), "");
  const bundle = path.join(dir, "..", `${path.basename(dir)}-bundle`);
  fs.mkdirSync(path.join(bundle, "data"), { recursive: true });
  fs.writeFileSync(path.join(bundle, "m2web.json"), JSON.stringify({ files: [{ path: "ir.json" }, { path: "data/arrangement.json" }] }));
  for (const f of ["ir.json", "data/arrangement.json"]) fs.writeFileSync(path.join(bundle, f), "{}");
  const { found, missing } = await iphoneCheck(dir, bundle);
  assert.deepEqual(missing, []);
  for (const url of ["/", "/check.mjs", "/js/index.mjs", "/js/worker.mjs", "/js/worklet.mjs", "/js/engine.wasm", "/bundle/m2web.json", "/bundle/data/arrangement.json"]) {
    assert.ok(found.includes(url), `the page asks for ${url}: ${found}`);
  }
  // A file it asks for that isn't there is said.
  fs.rmSync(path.join(dir, "js/worklet.mjs"));
  assert.deepEqual((await iphoneCheck(dir, bundle)).missing, ["/js/worklet.mjs"]);
  fs.rmSync(path.join(dir, "tools/iphone/check.mjs"));
  assert.ok(shipped(dir, web.version).includes("there's no tools/iphone/check.mjs"), shipped(dir, web.version).join("\n"));
  for (const d of [dir, bundle]) fs.rmSync(d, { recursive: true, force: true });
});

test("the iPhone check listens only on this computer's private address, never a public one (WEB-45)", () => {
  const nic = (address, internal = false) => ({ address, family: "IPv4", internal });
  assert.equal(privateAddress({ lo: [nic("127.0.0.1", true)], eth0: [nic("203.0.113.7")] }), null, "a server on the internet");
  assert.equal(privateAddress({ eth0: [nic("8.8.8.8"), nic("172.32.0.1"), nic("192.169.1.1"), nic("11.0.0.1")] }), null, "public, however near");
  assert.equal(privateAddress({ eth0: [nic("203.0.113.7")], wlan0: [nic("192.168.1.20")] }), "192.168.1.20", "the Wi-Fi's, not the public one");
  for (const a of ["10.0.0.5", "172.16.3.4", "172.31.255.1", "192.168.0.2"]) assert.equal(privateAddress({ en0: [nic(a)] }), a);
  assert.equal(privateAddress({ en0: [{ address: "fd00::1", family: "IPv6", internal: false }] }), null, "IPv4 only");
});
