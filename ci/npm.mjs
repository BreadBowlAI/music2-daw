#!/usr/bin/env node
// ci/npm.mjs: the npm tarballs of m2 and @music2/web, made and checked (WEB-30 to WEB-32).
// ci/release.sh runs it: build packs, check checks.
//
//   node ci/npm.mjs pack <out> <prefix> <engine.wasm> [<needs>]
//       this computer's platform package of m2 (WEB-30), from <prefix>, laid out as m2's .tar.gz
//       is (bin/m2, lib/music2/, LICENSE-MIT, LICENSE-APACHE, THIRD-PARTY-NOTICES.txt), with
//       <needs> (what m2 needs to run, in words) in its README; and @music2/web's own: core/web's
//       files, with <engine.wasm> as js/engine.wasm, the same licences and notices, and docs/, the
//       guide's pages a game needs, llms.txt and llms-full.txt, from docs/guide/ (WEB-37). Each by
//       `npm pack` into <out>, and each must hold exactly the files put in it
//   node ci/npm.mjs check <out>
//       the tarballs in <out>: each one's files and fields, and @music2/web's docs, example game
//       and README (every link of the docs good); then both installed with npm into a scratch
//       project from the tarballs alone (offline, an empty cache: no registry is asked), under a
//       scratch HOME, and through the launcher `npx @music2/web --version`, `npx @music2/web new` (its song's
//       AGENTS.md naming npx @music2/web), `npx @music2/web export --web`, the bundle accepted by the installed
//       @music2/web's own loader and rendered by its engine, and `npx @music2/web agents`, every path its
//       block names in the installed package; and the launcher's words in a project installed
//       without its platform package. Prints each tarball's size
//
// As a module (ci/npm-test.mjs): manifest(p, version), DOCS, docs(into, version), shipped(root)
// and blockPaths(block).
//
// In short: the version is core/web/package.json's, which ci/release.sh version holds to music2's.
// Scratch files in M2_NPM_SCRATCH (default <tmp>/m2-npm), replaced at each run. Node's own modules,
// npm and tar.

import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { PLATFORMS, here, named, packageFor } from "../core/web/bin/launch.mjs";
import { guide, index, localize, markdown, problems, whole } from "./llms.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const WEB = path.join(ROOT, "core/web");
const REPO = "git+https://github.com/BreadBowlAI/music2-daw.git";
/** Beside every package's own files: music2's licences, and the notices of what others wrote. */
const LICENCES = ["LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY-NOTICES.txt"];

/** A platform package's package.json (WEB-30): npm installs it only where os, cpu and libc match. */
export function manifest(p, version) {
  return {
    name: p.pkg,
    version,
    description: `m2, music2's command line, for ${p.words}. @music2/web installs it: install that, and run npx @music2/web.`,
    license: "MIT OR Apache-2.0",
    repository: { type: "git", url: REPO },
    os: [p.os],
    cpu: [p.cpu],
    ...(p.libc ? { libc: [p.libc] } : {}),
    preferUnplugged: true,
  };
}

/** A size in words, as the loader says it: `393 KB`, `1.8 MB`. */
const size = (b) => (b < 1000 ? `${b} bytes` : b < 1e6 ? `${Math.round(b / 1000)} KB` : `${(b / 1e6).toFixed(1)} MB`);
const say = (words) => console.log(`npm.mjs: ${words}`);
class Failed extends Error {}
const fail = (words) => {
  throw new Failed(words);
};
const json = (file) => JSON.parse(fs.readFileSync(file, "utf8"));

/** Every file under `dir`, by its path relative to it, `/`-separated. */
function walk(dir, under = dir, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, under, out);
    else out.push(path.relative(under, p).split(path.sep).join("/"));
  }
  return out.sort();
}

/** The scratch folder `name`, empty. A pack m2 installed in a scratch HOME is read-only (PACK-6). */
function fresh(name) {
  const dir = path.join(process.env.M2_NPM_SCRATCH || path.join(os.tmpdir(), "m2-npm"), name);
  if (fs.existsSync(dir)) {
    execFileSync("chmod", ["-R", "u+w", dir]);
    fs.rmSync(dir, { recursive: true, force: true });
  }
  fs.mkdirSync(dir, { recursive: true });
  return dir;
}

/** What differs between two sorted lists of files, in words, or "". */
function differ(want, got) {
  const lost = want.filter((f) => !got.includes(f));
  const more = got.filter((f) => !want.includes(f));
  return [lost.length ? `missing ${lost.join(", ")}` : "", more.length ? `more: ${more.join(", ")}` : ""].filter(Boolean).join("; ");
}

/** A program run to its end, as spawnSync gives it, failing when it can't start or takes 10 min. */
function run(cmd, args, opts) {
  const r = spawnSync(cmd, args, { encoding: "utf8", timeout: 600_000, ...opts });
  if (r.error) fail(`${cmd} ${args.join(" ")}: ${r.error.message}`);
  return r;
}

// pack <out> <prefix> <engine.wasm> [<needs>] ------------------------------------------------------

/** `from` copied to `to`, its mode kept; a folder whole, but for each `.gitignore` in it. npm never
 * packs one (it reads it as .npmignore), and `m2 new` writes a song's own (FMT-20). Nor a
 * `node_modules/` or `dist/` folder: git ignores them, and a game's are made by its install and
 * its build (the example game, WEB-37). */
function copy(from, to) {
  if (fs.statSync(from).isDirectory()) {
    fs.mkdirSync(to, { recursive: true });
    for (const name of fs.readdirSync(from)) if (![".gitignore", "node_modules", "dist"].includes(name)) copy(path.join(from, name), path.join(to, name));
  } else {
    fs.mkdirSync(path.dirname(to), { recursive: true });
    fs.copyFileSync(from, to);
    fs.chmodSync(to, fs.statSync(from).mode & 0o777);
  }
}

/** `npm pack` of `dir` into `out`, which must hold exactly the files in `dir`: npm leaves some
 * names out without a word (.gitignore, .npmrc, node_modules, package-lock.json, ...). */
function packed(dir, out) {
  const r = run("npm", ["pack", "--json", "--ignore-scripts", "--pack-destination", out], { cwd: dir });
  if (r.status !== 0) fail(`npm pack in ${dir} failed:\n${r.stderr}`);
  const [t] = JSON.parse(r.stdout);
  const d = differ(walk(dir), t.files.map((f) => f.path).sort());
  if (d) fail(`${t.filename} doesn't hold exactly what was put in it: ${d}`);
  say(`${t.filename}: ${size(t.size)}, ${size(t.unpackedSize)} unpacked, ${t.entryCount} files`);
}

/** The README of the platform package `p`. */
function readme(p, version, needs) {
  return `# ${p.pkg}

m2, the command line of [music2](https://github.com/BreadBowlAI/music2-daw), version ${version}, for ${p.words}.

Don't install this package yourself. Install \`@music2/web\`: it installs the package of m2 for your computer and runs it as \`npx @music2/web\`.

It holds \`bin/m2\` and what m2 finds beside it in \`lib/music2\`: std, music2's own packs, the song templates and the examples.${needs ? ` m2 needs ${needs}.` : ""}

music2 is MIT OR Apache-2.0 (\`LICENSE-MIT\`, \`LICENSE-APACHE\`). \`THIRD-PARTY-NOTICES.txt\` holds the licences of the code inside m2 that others wrote.
`;
}

/** The guide's pages @music2/web carries in its docs/ (WEB-37): a game's, those music2's block
 * names (AGENT-16), and listening.md, where the games guide sends a game's agent for when a track
 * is heard. */
export const DOCS = ["games", "web-page", "web-reference", "code", "sounds", "listening", "commands"];

/** @music2/web's docs/, made in `into` for `version` (WEB-37): each of DOCS as the site's Markdown,
 * its links to pages it doesn't carry made the site's, the pictures they show, llms.txt, and
 * llms-full.txt, the same pages in one file (AGENT-34). */
export function docs(into, version) {
  fs.mkdirSync(into, { recursive: true });
  const pages = guide().filter((p) => DOCS.includes(p.topic));
  if (pages.length !== DOCS.length) fail(`docs/guide/SUMMARY.md doesn't name every page @music2/web carries: ${DOCS.filter((t) => !pages.some((p) => p.topic === t)).join(", ")}`);
  for (const p of pages) {
    const text = localize(markdown(p.topic), DOCS);
    fs.writeFileSync(path.join(into, `${p.topic}.md`), text);
    for (const m of text.matchAll(/\]\((images\/[^)\s#]+)\)/g)) copy(path.join(ROOT, "docs/guide", m[1]), path.join(into, m[1]));
  }
  const summary = `The docs of @music2/web ${version}: music and sound effects for a web game, made as music2 songs in the game's repo and played live. music2 is a music studio where a song is a small TypeScript program.`;
  const intro = {
    summary,
    more: "Start with games.md. The pages below, in one file: [llms-full.txt](llms-full.txt). Every other page of music2's guide, matched to this version, is in the m2 this package installs: `npx @music2/web docs <page>` prints one, and `npx @music2/web docs` lists them. A whole small three.js game to copy from is in ../examples/three-game/.",
  };
  fs.writeFileSync(path.join(into, "llms.txt"), index(pages, { href: (t) => `${t}.md`, intro }));
  // In one file, a link to a page here, or to a picture, still names its file beside it, as the
  // pages' own links do: this version's, not the site's (AGENT-34).
  const here = (at) => at.startsWith("images/") || DOCS.includes(at.replace(/\.md(#.*)?$/, ""));
  const fullIntro = {
    summary,
    more: "Each page of [llms.txt](llms.txt) follows, in its order, after a line `<!-- page: <its file> -->`. A link to one of them names its file beside this one (games.md); any other, the guide's website. `npx @music2/web docs <page>` prints every other page.",
  };
  fs.writeFileSync(path.join(into, "llms-full.txt"), whole(pages, { intro: fullIntro, keep: here }));
}

/** What is wrong with the docs, example game, README and changelog of the package at `root`, at
 * `version` (WEB-37), in words: a file missing, a link of the docs to no file there, an anchor that
 * isn't a heading, a changelog whose first part isn't this version's. */
export function shipped(root, version) {
  const out = [];
  const docsDir = path.join(root, "docs");
  for (const f of [...DOCS.map((t) => `docs/${t}.md`), "docs/llms.txt", "docs/llms-full.txt", "README.md", "CHANGELOG.md", "examples/three-game/package.json", "examples/three-game/audio/music/music2.toml", "examples/three-game/audio/sounds/music2.toml", ...IPHONE]) {
    if (!fs.existsSync(path.join(root, f))) out.push(`there's no ${f}`);
  }
  // What changed, version by version, newest first: its first part this version's.
  const changelog = path.join(root, "CHANGELOG.md");
  if (fs.existsSync(changelog)) {
    const first = /^## (\S+)/m.exec(fs.readFileSync(changelog, "utf8"))?.[1] ?? "none";
    if (first !== version) out.push(`CHANGELOG.md's first part is ${first}, not this version, ${version}: write what changed in it first`);
  }
  if (fs.existsSync(docsDir)) out.push(...problems(docsDir).map((p) => `docs/${p}`));
  for (const f of ["node_modules", "dist"]) if (fs.existsSync(path.join(root, "examples/three-game", f))) out.push(`examples/three-game/${f} is in it`);
  return out;
}

/** The iPhone check's files in @music2/web (WEB-45). */
const IPHONE = ["tools/iphone/index.html", "tools/iphone/check.mjs", "tools/iphone/serve.mjs"];

/** The iPhone check of the package at `root`, served with the web bundle `bundle` (WEB-45): its
 * server's own `router` and `PAGE`, loaded from the package, asked for each path the page loads
 * (the page, its logic, each module of js/ that js/index.mjs reaches by an import or a
 * `new URL("./…", import.meta.url)`, the engine, and each file the bundle's manifest lists).
 * `{ found, missing }`, the paths it finds a file for and those it doesn't. */
export async function iphoneCheck(root, bundle) {
  const tools = path.join(root, "tools/iphone");
  const { PAGE, router } = await import(pathToFileURL(path.join(tools, "serve.mjs")).href);
  const route = router({ page: path.join(tools, "index.html"), check: path.join(tools, "check.mjs"), js: path.join(root, "js"), engine: path.join(root, "js/engine.wasm"), bundle });
  const urls = new Set(PAGE);
  const queue = ["index.mjs"];
  for (const seen = new Set(queue); queue.length; ) {
    const file = path.join(root, "js", queue.shift());
    if (!fs.existsSync(file)) continue;
    const text = fs.readFileSync(file, "utf8");
    for (const [, name] of text.matchAll(/(?:from |new URL\()"\.\/([\w.-]+)"/g)) {
      urls.add(`/js/${name}`);
      if (name.endsWith(".mjs") && !seen.has(name)) seen.add(name) && queue.push(name);
    }
  }
  const listed = fs.existsSync(path.join(bundle, "m2web.json")) ? json(path.join(bundle, "m2web.json")).files ?? [] : [];
  for (const f of listed) urls.add(`/bundle/${f.path}`);
  const all = [...urls].sort();
  return { found: all.filter((u) => route(u)), missing: all.filter((u) => !route(u)) };
}

/** The paths music2's block names under node_modules/@music2/web/ (AGENT-16), as written. */
export function blockPaths(block) {
  return [...new Set([...block.matchAll(/node_modules\/@music2\/web\/([\w./-]*[\w/])/g)].map((m) => m[1]))];
}

function pack(out, prefix, engine, needs) {
  out = path.resolve(out);
  fs.mkdirSync(out, { recursive: true });
  const web = json(path.join(WEB, "package.json"));
  const at = here();
  const p = packageFor(at);
  if (!p) fail(`music2 makes no package of m2 for ${named(at)}`);
  for (const f of ["bin/m2", "lib/music2", ...LICENCES]) if (!fs.existsSync(path.join(prefix, f))) fail(`nothing at ${path.join(prefix, f)}`);

  // The platform package: m2's .tar.gz laid out the same, so m2 finds lib/music2 (PLAT-8).
  const cli = fresh("cli");
  copy(path.join(prefix, "bin/m2"), path.join(cli, "bin/m2"));
  copy(path.join(prefix, "lib/music2"), path.join(cli, "lib/music2"));
  for (const f of LICENCES) copy(path.join(prefix, f), path.join(cli, f));
  fs.writeFileSync(path.join(cli, "package.json"), `${JSON.stringify(manifest(p, web.version), null, 2)}\n`);
  fs.writeFileSync(path.join(cli, "README.md"), readme(p, web.version, needs));
  packed(cli, out);

  // @music2/web: its files, the engine built for it, and the same licences and notices (they name
  // every crate the engine is built from: it is built from m2's).
  const w = fresh("web");
  const from = (f) => (f === "js/engine.wasm" ? engine : LICENCES.includes(f) ? path.join(prefix, f) : path.join(WEB, f));
  copy(path.join(WEB, "package.json"), path.join(w, "package.json"));
  for (const f of web.files) {
    if (f === "docs/") docs(path.join(w, "docs"), web.version);
    else copy(from(f), path.join(w, f));
  }
  const bad = shipped(w, web.version);
  if (bad.length) fail(`@music2/web's docs, example or README aren't right:\n${bad.join("\n")}`);
  packed(w, out);
}

// check <out> ------------------------------------------------------------------------------------

/** No script npm would run as it installs, packs or publishes. */
function scriptless(m, name) {
  if (m.scripts && Object.keys(m.scripts).length) fail(`${name} has scripts (${Object.keys(m.scripts).join(", ")}), and it may have none`);
  if (m.gypfile) fail(`${name} has a gypfile, which npm builds as it installs`);
}

/** The tarball `file` unpacked into `dir`: its root, its package.json, and its files. */
function unpack(file, dir) {
  run("tar", ["-xzf", file, "-C", dir]);
  const root = path.join(dir, "package");
  if (!fs.existsSync(path.join(root, "package.json"))) fail(`${path.basename(file)} holds no package/package.json`);
  return { root, m: json(path.join(root, "package.json")), files: walk(root) };
}

/** The tarballs' files and fields: { web, clis }, each { file, root, m }. */
function fields(out, version) {
  const scratch = fresh("unpacked");
  const tarballs = fs.readdirSync(out).filter((f) => f.endsWith(".tgz")).sort();
  if (!tarballs.length) fail(`no npm tarballs (.tgz) in ${out}`);
  let web = null;
  const clis = [];
  for (const name of tarballs) {
    const file = path.join(out, name);
    const into = path.join(scratch, name);
    fs.mkdirSync(into);
    const { root, m, files } = unpack(file, into);
    if (m.version !== version) fail(`${name} is ${m.name} ${m.version}, not ${version}, music2's version`);
    scriptless(m, name);
    if (m.name === "@music2/web") {
      if (web) fail(`two tarballs of @music2/web: ${web.file} and ${name}`);
      // Public since 0.5.0, the owner's call (WEB-9): npm refuses to publish a private package, so
      // the release workflow's npm job would fail on it (WEB-47).
      if (m.private !== undefined) fail(`${name}: @music2/web says "private": ${JSON.stringify(m.private)}, and npm won't publish it: take it out of core/web/package.json (it is public since 0.5.0)`);
      if (m.bin?.m2 !== "bin/m2.mjs" || Object.keys(m.bin).length !== 1) fail(`${name}: its bin isn't { m2: bin/m2.mjs }, the launcher`);
      const want = Object.fromEntries(PLATFORMS.map((p) => [p.pkg, version]));
      if (JSON.stringify(m.optionalDependencies) !== JSON.stringify(want)) {
        fail(`${name}: its optionalDependencies are ${JSON.stringify(m.optionalDependencies)}, not ${JSON.stringify(want)}`);
      }
      if (m.dependencies) fail(`${name} has dependencies, and @music2/web has none but its platform packages (WEB-9)`);
      for (const f of [...LICENCES, "README.md", "CHANGELOG.md", "docs/", "examples/three-game/", ...IPHONE]) if (!m.files.includes(f)) fail(`${name}: its files don't name ${f}`);
      // A folder of `files` (written with its last /) stands for every file under it, at least one.
      const listed = m.files.flatMap((f) => {
        if (!f.endsWith("/")) return [f];
        const under = files.filter((g) => g.startsWith(f));
        if (!under.length) fail(`${name}: its files name the folder ${f}, which holds nothing`);
        return under;
      });
      const d = differ([...listed, "package.json"].sort(), files);
      if (d) fail(`${name} doesn't hold exactly its package.json's files: ${d}`);
      const bad = shipped(root, m.version);
      if (bad.length) fail(`${name}: its docs, example or README aren't right (WEB-37):\n${bad.join("\n")}`);
      web = { file, root, m };
    } else {
      const p = PLATFORMS.find((p) => p.pkg === m.name);
      if (!p) fail(`${name} is ${m.name}, which is neither @music2/web nor one of its platform packages`);
      const want = manifest(p, version);
      for (const k of ["os", "cpu", "libc", "preferUnplugged"]) {
        if (JSON.stringify(m[k]) !== JSON.stringify(want[k])) fail(`${name}: its ${k} is ${JSON.stringify(m[k])}, not ${JSON.stringify(want[k])}`);
      }
      if (m.bin) fail(`${name} has a bin of its own: the launcher, @music2/web's, runs its m2`);
      const m2 = path.join(root, "bin/m2");
      if (!fs.existsSync(m2) || !(fs.statSync(m2).mode & 0o100)) fail(`${name}: bin/m2 isn't there, or isn't a program`);
      for (const f of [...LICENCES, "lib/music2/std/m2pkg.toml", "lib/music2/templates/starter/music2.toml"]) {
        if (!files.includes(f)) fail(`${name} has no ${f}`);
      }
      clis.push({ file, root, m });
    }
    const unpacked = files.reduce((n, f) => n + fs.statSync(path.join(root, f)).size, 0);
    say(`${name}: ${size(fs.statSync(file).size)}, ${size(unpacked)} unpacked, ${files.length} files`);
  }
  if (!web) fail(`no tarball of @music2/web in ${out}`);
  if (!clis.length) fail(`no platform package of m2 in ${out}`);
  say(`the files and fields of ${tarballs.length} tarballs: as WEB-30 says`);
  return { web, clis };
}

/** The environment m2 and npm run in: a scratch HOME, an empty npm cache, offline, no sound, and
 * nothing else from this one but PATH, so no M2_STD or the like reaches m2. */
function env(home) {
  return {
    PATH: process.env.PATH,
    HOME: home,
    npm_config_cache: path.join(home, "npm-cache"),
    npm_config_offline: "true",
    npm_config_yes: "false",
    npm_config_audit: "false",
    npm_config_fund: "false",
    npm_config_update_notifier: "false",
    M2_AUDIO: "none",
    M2_MIDI: "none",
    M2_REGISTRY: "none",
  };
}

/** A scratch project with `tarballs` installed by npm from their files: its folder. */
function installed(name, tarballs, e, extra = []) {
  const dir = fresh(name);
  fs.writeFileSync(path.join(dir, "package.json"), `${JSON.stringify({ name: "m2-npm-check", private: true, type: "module" }, null, 2)}\n`);
  const r = run("npm", ["install", "--no-save", ...extra, ...tarballs], { cwd: dir, env: e });
  if (r.status !== 0) fail(`npm install of ${tarballs.map((t) => path.basename(t)).join(", ")} failed:\n${r.stdout}${r.stderr}`);
  return dir;
}

/** `npx @music2/web <args>` in `dir`, as a user types it: the installed package's one bin, the
 * launcher, never a package npx would fetch (env's npm_config_yes is false, and npm is offline). */
const npx = (dir, e, args) => run("npx", ["@music2/web", ...args], { cwd: dir, env: e });

/** A folder served over http on this computer, as a page would fetch a bundle: its URL and stop. */
async function serve(dir) {
  const server = http.createServer((req, res) => {
    const rel = decodeURIComponent(new URL(req.url, "http://x").pathname).slice(1);
    const file = path.join(dir, rel);
    if (rel.split("/").includes("..") || !fs.existsSync(file) || !fs.statSync(file).isFile()) return res.writeHead(404).end();
    res.writeHead(200, { "Content-Type": "application/octet-stream" }).end(fs.readFileSync(file));
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { url: `http://127.0.0.1:${server.address().port}/`, stop: () => new Promise((r) => server.close(r)) };
}

/** The bundle at `bundle`, by the installed @music2/web's own loader and engine: fetched and
 * checked against its manifest and `integrity` (WEB-8), opened, and a second rendered. */
async function played(game, bundle, integrity) {
  const pkg = path.join(game, "node_modules/@music2/web/js");
  const { load } = await import(pathToFileURL(path.join(pkg, "engine.mjs")).href);
  const { fetchBundle } = await import(pathToFileURL(path.join(pkg, "bundle.mjs")).href);
  const engine = await load(fs.readFileSync(path.join(pkg, "engine.wasm")));
  const { url, stop } = await serve(bundle);
  let got;
  try {
    got = await fetchBundle(url, { reads: engine.reads(), integrity, cache: false });
  } catch (e) {
    fail(`the installed @music2/web's loader refused the bundle: ${e.message}`);
  } finally {
    await stop();
  }
  for (const [p, bytes] of got.files) engine.give(`/song/${p}`, bytes);
  const song = engine.open("/song");
  const wav = song.render({ seconds: 1 });
  const rate = got.manifest.song.sample_rate;
  if (Buffer.from(wav.subarray(0, 4)).toString("latin1") !== "RIFF" || wav.length < rate * 6) fail(`the engine's render of the bundle isn't a second of WAV (${wav.length} bytes)`);
  return { manifest: got.manifest, files: got.files.length, bytes: wav.length };
}

async function check(out) {
  out = path.resolve(out);
  const version = json(path.join(WEB, "package.json")).version;
  const { web, clis } = fields(out, version);
  const at = here();
  const p = packageFor(at);
  if (!p) fail(`music2 makes no package of m2 for ${named(at)}, so none can be installed here`);
  const cli = clis.find((c) => c.m.name === p.pkg);
  if (!cli) fail(`no tarball of ${p.pkg} in ${out}, the package of m2 for this computer`);

  // As a game's build would: @music2/web, and npm finds its platform package (here, the tarball's).
  const home = fresh("home");
  const e = env(home);
  const game = installed("game", [web.file, cli.file], e);
  // As `npm install @music2/web` leaves a game: its package.json names @music2/web, which makes the
  // folder a game (AGENT-22). --no-save kept the tarballs' paths out of it; the line goes in after.
  const manifest = path.join(game, "package.json");
  fs.writeFileSync(manifest, `${JSON.stringify({ ...json(manifest), dependencies: { "@music2/web": `^${version}` } }, null, 2)}\n`);
  const v = npx(game, e, ["--version"]);
  if (v.status !== 0 || v.stdout.trim() !== `m2 ${version}`) fail(`npx @music2/web --version said "${v.stdout.trim()}" (${v.status}), not "m2 ${version}":\n${v.stderr}`);
  say(`npx @music2/web --version: ${v.stdout.trim()}`);
  const made = npx(game, e, ["new", "music/theme"]);
  if (made.status !== 0) fail(`npx @music2/web new music/theme failed:\n${made.stdout}${made.stderr}`);
  const song = path.join(game, "music/theme");
  for (const f of ["music2.toml", ".gitignore", "AGENTS.md"]) if (!fs.existsSync(path.join(song, f))) fail(`npx @music2/web new made no ${f}`);
  // FMT-23, AGENT-22: a song made through the launcher (WEB-31) gets a game's own AGENTS.md, the platform
  // package's templates/game-song-agents.md as it is, which names m2 as npx @music2/web, never by its path in
  // node_modules, which a reinstall moves.
  const agents = fs.readFileSync(path.join(song, "AGENTS.md"), "utf8");
  const gameAgents = fs.readFileSync(path.join(game, "node_modules", ...p.pkg.split("/"), "lib/music2/templates/game-song-agents.md"), "utf8");
  if (agents !== gameAgents) fail(`the new song's AGENTS.md isn't the game's own (templates/game-song-agents.md):\n${agents}`);
  // It points at the docs in node_modules/@music2/web; m2 itself is never named by a path there.
  if (!agents.includes("`npx @music2/web") || /node_modules\/@music2\/cli-/.test(agents)) fail(`the new song's AGENTS.md doesn't name m2 as npx @music2/web:\n${agents}`);
  // Its one m2 line (FMT-23) names npx @music2/web, never a path in node_modules.
  const named = agents.split("\n").find((l) => l.startsWith("m2 for this song: ")) ?? "";
  if (!named.startsWith("m2 for this song: `npx @music2/web`") || named.includes("node_modules")) fail(`the new song's AGENTS.md doesn't name npx @music2/web in its m2 line:\n${agents}`);
  say("npx @music2/web new music/theme: a song, its .gitignore and the game's own AGENTS.md, which names npx @music2/web");
  const exported = npx(game, e, ["export", "music/theme", "--web", "public/music/theme"]);
  if (exported.status !== 0) fail(`npx @music2/web export music/theme --web public/music/theme failed:\n${exported.stdout}${exported.stderr}`);
  const integrity = /sha256-[A-Za-z0-9+/]{43}=/.exec(exported.stdout)?.[0];
  if (!integrity) fail(`npx @music2/web export printed no integrity:\n${exported.stdout}`);
  const heard = await played(game, path.join(game, "public/music/theme"), integrity);
  say(`npx @music2/web export --web: ${heard.files} files, format ${heard.manifest.format}, IR ${heard.manifest.ir}, ABI ${heard.manifest.abi}, accepted by the installed @music2/web's loader with its integrity; its engine rendered a second (${size(heard.bytes)})`);

  // WEB-45: the iPhone check, as installed: its server makes the song's bundle with the installed
  // m2 (the launcher's find), and finds every file its page asks for.
  const installedWeb = path.join(game, "node_modules/@music2/web");
  const { find } = await import(pathToFileURL(path.join(installedWeb, "bin/launch.mjs")).href);
  const { bundleOf } = await import(pathToFileURL(path.join(installedWeb, "tools/iphone/serve.mjs")).href);
  let served;
  try {
    served = bundleOf(song, find().bin, e);
  } catch (err) {
    fail(`the iPhone check's server couldn't make the song's bundle with the installed m2: ${err.message}`);
  }
  const page = await iphoneCheck(installedWeb, served);
  if (page.missing.length) fail(`the iPhone check's server, installed, finds no file for ${page.missing.join(", ")}`);
  fs.rmSync(path.dirname(served), { recursive: true, force: true });
  say(`the iPhone check, installed: its server made the song's bundle with the installed m2, and finds each of the ${page.found.length} files its page asks for`);

  // AGENT-15, AGENT-16, WEB-37: music2's block, written by the installed m2, names only what the
  // installed package holds.
  const wrote = npx(game, e, ["agents"]);
  const block = fs.existsSync(path.join(game, "AGENTS.md")) ? fs.readFileSync(path.join(game, "AGENTS.md"), "utf8") : "";
  if (wrote.status !== 0 || !block.startsWith("<!-- BEGIN:music2 -->\n")) fail(`npx @music2/web agents made no AGENTS.md with music2's block (${wrote.status}):\n${wrote.stdout}${wrote.stderr}`);
  if (wrote.stderr.includes("npm install")) fail(`npx @music2/web agents didn't find the installed docs:\n${wrote.stderr}`);
  const paths = blockPaths(block);
  const gone = paths.filter((p) => !fs.existsSync(path.join(game, "node_modules/@music2/web", p)));
  if (!paths.length || gone.length) fail(`music2's block names ${gone.join(", ") || "nothing"} in node_modules/@music2/web/, which isn't there`);
  say(`npx @music2/web agents: AGENTS.md with music2's block (${size(block.length)}), its ${paths.length} paths in the installed package`);

  // Without the platform package: the launcher's words (WEB-31).
  const be = env(fresh("home-bare"));
  const bare = installed("bare", [web.file], be, ["--omit=optional"]);
  const missing = npx(bare, be, ["--version"]);
  const first = `m2 isn't installed for this computer: delete node_modules and package-lock.json, then run npm install, without --omit=optional.`;
  if (missing.status !== 1 || missing.stderr.split("\n")[0] !== first || !missing.stderr.includes(p.pkg)) {
    fail(`without ${p.pkg}, npx @music2/web --version exited ${missing.status} and said:\n${missing.stderr}`);
  }
  say(`without ${p.pkg}: exit 1, "${first}"`);
  say(`PASS: ${[web, ...clis].map((t) => path.basename(t.file)).join(", ")}`);
}

// main -------------------------------------------------------------------------------------------

async function main([cmd, ...args]) {
  if (cmd === "pack" && (args.length === 3 || args.length === 4)) return pack(...args);
  if (cmd === "check" && args.length === 1) return check(args[0]);
  console.error(fs.readFileSync(fileURLToPath(import.meta.url), "utf8").split("\n").slice(4, 17).map((l) => l.slice(3)).join("\n"));
  process.exitCode = 2;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch((e) => {
    console.error(e instanceof Failed ? `npm.mjs: ${e.message}` : e);
    process.exitCode = 1;
  });
}
