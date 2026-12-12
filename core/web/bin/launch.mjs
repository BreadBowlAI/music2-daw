// In short: `m2` from npm (WEB-31). @music2/web's bin finds the package of m2 for this computer,
// one of its optionalDependencies (WEB-30), and runs its bin/m2 with the arguments as given, and
// M2_LAUNCHER=npm in its environment; m2's exit status and the signals sent to the launcher pass
// through. When it can't, it says why in
// plain words, the fix first, and exits 1. Node's own modules only. One command is its own, with
// no m2: `copy-engine <folder>`, which copies the engine's files into a site (WEB-49).
//
//   main(args, { execve })   run m2 with `args`; `execve` false runs it as a child even where
//                            Node has process.execve (the tests try both ways)
//   copyEngine(args)         `copy-engine`'s words after it: the exit status, having said what it did
//   engineFiles(js)          the engine's files in the package's folder `js`: engine.wasm, then
//                            worker.mjs and each module it imports, and theirs
//   find()                   this computer's m2: { bin }, or { words } why there is none (the
//                            Vite plugin runs it too: ../js/vite.mjs)
//   PLATFORMS                the platform packages: their names, and what npm reads (os, cpu, libc)
//   here()                   this computer: { os, cpu, libc }
//   packageFor(at)           the platform package for `at`, or null
//   named(at), unsupported(at), missing(p), another(p, theirs, ours), noStart(bin, error)
//                            the words

import { spawn } from "node:child_process";
import fs from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** The packages of m2, one for each platform music2 builds it on (WEB-30). */
export const PLATFORMS = [
  { pkg: "@music2/cli-darwin-arm64", os: "darwin", cpu: "arm64", words: "a Mac with Apple silicon" },
  { pkg: "@music2/cli-linux-x64-gnu", os: "linux", cpu: "x64", libc: "glibc", words: "Linux on x64 with glibc" },
];

/** What fixes an install that left m2's package out, or put in another version of it. */
const FIX = "delete node_modules and package-lock.json, then run npm install";

/** This computer, as npm tells platforms apart: Node's platform and arch, and on Linux its C
 * library: glibc when Node's report names its version, else musl, as detect-libc does. A runtime
 * whose report can't be read is taken as glibc, the usual one: m2 is tried, not refused. */
export function here() {
  if (process.platform !== "linux") return { os: process.platform, cpu: process.arch };
  let libc = "glibc";
  try {
    // Leave the network out of the report: on some computers it is slow to gather.
    process.report.excludeNetwork = true;
    if (!process.report.getReport().header.glibcVersionRuntime) libc = "musl";
  } catch {
    // No report here.
  }
  return { os: "linux", cpu: process.arch, libc };
}

/** The platform package for the computer `at`, or null. */
export function packageFor(at) {
  return PLATFORMS.find((p) => p.os === at.os && p.cpu === at.cpu && (!p.libc || p.libc === at.libc)) ?? null;
}

const CPUS = { x64: "x64", arm64: "ARM64", ia32: "32-bit x86", arm: "32-bit ARM" };
const SYSTEMS = { win32: "Windows", darwin: "macOS", linux: "Linux", freebsd: "FreeBSD", openbsd: "OpenBSD" };

/** A computer in words: "Windows on x64", "an Intel Mac", "Linux on x64 with musl". */
export function named(at) {
  const p = packageFor(at);
  if (p) return p.words;
  if (at.os === "darwin" && at.cpu === "x64") return "an Intel Mac";
  const words = `${SYSTEMS[at.os] ?? at.os} on ${CPUS[at.cpu] ?? at.cpu}`;
  return at.os === "linux" && at.libc && at.libc !== "glibc" ? `${words} with ${at.libc}` : words;
}

/** The words for a computer with no package of m2. */
export function unsupported(at) {
  const wsl = at.os === "win32" ? " (on Windows, WSL is one)" : "";
  return (
    `m2 doesn't run on ${named(at)} yet: use ${PLATFORMS.map((p) => p.words).join(", or ")}${wsl}. ` +
    "A WebAssembly build of m2, which will run wherever Node runs, is planned."
  );
}

/** The words for a platform package that isn't installed. */
export function missing(p) {
  return [
    `m2 isn't installed for this computer: ${FIX}, without --omit=optional.`,
    `@music2/web runs m2 from ${p.pkg}, its package for ${p.words}, one of its optional packages, and it isn't in node_modules. An install leaves it out when:`,
    "- package-lock.json was made on another kind of computer, and npm kept only that computer's package;",
    "- optional packages are left out: npm install --omit=optional or --no-optional, or omit=optional in .npmrc;",
    "- node_modules was copied from another computer.",
    "With pnpm, Yarn or Bun: delete node_modules and the lockfile, and install again.",
  ].join("\n");
}

/** The words for a platform package of another version than @music2/web's. */
export function another(p, theirs, ours) {
  return `m2 is ${theirs} and @music2/web is ${ours}, and they must be one version: ${FIX}.\n(m2 is ${p.pkg} ${theirs}.)`;
}

/** The words for an m2 that didn't start. */
export function noStart(bin, error) {
  return `m2 didn't start (${error.code ?? error.message}: ${bin}): ${FIX}.`;
}

/** Said on stderr; the launcher then ends with status 1, once stderr is written. */
function refuse(words) {
  process.stderr.write(`${words}\n`);
  process.exitCode = 1;
}

/** The signals a child m2 is given when the launcher gets them. */
const SIGNALS = ["SIGINT", "SIGTERM", "SIGHUP", "SIGQUIT"];

/** Runs `bin` with `args`: in place of the launcher where Node can (process.execve), so its exit
 * and its signals are m2's own; else as a child, passing on each signal and ending as it ended.
 * Either way with M2_LAUNCHER=npm, so m2 knows it was started as `npx @music2/web`: a song it makes names
 * that in its AGENTS.md, not a path inside node_modules (FMT-23). */
function run(bin, args, execve) {
  const env = { ...process.env, M2_LAUNCHER: "npm" };
  if (execve) {
    // process.execve doesn't throw when it fails: Node aborts. So what can fail is asked first.
    try {
      fs.accessSync(bin, fs.constants.X_OK);
    } catch (e) {
      return refuse(noStart(bin, e));
    }
    process.execve(bin, [bin, ...args], env);
  }
  const child = spawn(bin, args, { stdio: "inherit", env });
  const pass = (signal) => child.kill(signal);
  for (const s of SIGNALS) process.on(s, pass);
  child.on("error", (e) => {
    for (const s of SIGNALS) process.off(s, pass);
    refuse(noStart(bin, e));
  });
  child.on("exit", (code, signal) => {
    for (const s of SIGNALS) process.off(s, pass);
    if (signal) {
      // Ended by a signal: so does the launcher, as a shell would see m2 end; where Node keeps
      // that signal from ending it, the shell's number for it.
      process.kill(process.pid, signal);
      process.exit(128 + (os.constants.signals[signal] ?? 0));
    }
    process.exit(code ?? 1);
  });
}

/** This computer's m2: `{ bin }`, the program of its platform package, or `{ words }`, why there
 * is none, the fix first. The launcher runs it, and so does the Vite plugin (WEB-33). */
export function find() {
  const at = here();
  const p = packageFor(at);
  if (!p) return { words: unsupported(at) };
  // Found as Node finds a dependency of @music2/web: from where this file is installed.
  let dir;
  try {
    dir = path.dirname(createRequire(import.meta.url).resolve(`${p.pkg}/package.json`));
  } catch {
    return { words: missing(p) };
  }
  const read = (file) => JSON.parse(fs.readFileSync(file, "utf8")).version;
  const ours = read(fileURLToPath(new URL("../package.json", import.meta.url)));
  const theirs = read(path.join(dir, "package.json"));
  if (theirs !== ours) return { words: another(p, theirs, ours) };
  return { bin: path.join(dir, "bin", "m2") };
}

/** WEB-49: the engine's files, by their names in the package's folder `js`: engine.wasm, then
 * worker.mjs and each module it imports by `./<name>.mjs`, and theirs, read from their imports. */
export function engineFiles(js) {
  const reached = new Set();
  const visit = (f) => {
    if (reached.has(f)) return;
    reached.add(f);
    const text = fs.readFileSync(path.join(js, f), "utf8");
    for (const m of text.matchAll(/^\s*import\s[^;]*?from\s+"\.\/([\w-]+\.mjs)"\s*;/gm)) visit(m[1]);
    for (const m of text.matchAll(/^\s*import\s+"\.\/([\w-]+\.mjs)"\s*;/gm)) visit(m[1]);
  };
  visit("worker.mjs");
  return ["engine.wasm", ...[...reached].sort((a, b) => (a === "worker.mjs" ? -1 : b === "worker.mjs" ? 1 : a.localeCompare(b)))];
}

const COPY_USAGE = `usage: npx @music2/web copy-engine <folder>

Copies @music2/web's engine into <folder> (made if it isn't there): engine.wasm, and its Worker,
worker.mjs, with the modules it imports. For a build tool that doesn't carry them (esbuild, Rollup),
or a site that serves them itself. Then, before open() or gameAudio(), tell the page where they are:
engineFiles("<the folder's address on your site>"). Copy them again after each update of
@music2/web: the page's script and its engine must be one version.
`;

/** The site's address of `folder`, when its path says it: the part after a folder a site is served
 * from (public, dist, static, www, build, out), as "/<rest>/"; else null. */
function siteAddress(folder) {
  const parts = folder.split(/[\\/]+/).filter((p) => p && p !== ".");
  const top = parts.findLastIndex((p) => ["public", "dist", "static", "www", "build", "out"].includes(p));
  return top < 0 ? null : `/${parts.slice(top + 1).map((p) => `${p}/`).join("")}`;
}

/** WEB-49: `npx @music2/web copy-engine <folder>`, with `args` the words after copy-engine: the
 * engine's files copied into <folder>, said, and the exit status (0; 1 when it couldn't; 2 for
 * words it doesn't take). */
export function copyEngine(args) {
  if (args.length === 1 && ["--help", "-h", "help"].includes(args[0])) {
    process.stdout.write(COPY_USAGE);
    return 0;
  }
  if (args.length !== 1 || args[0].startsWith("-")) {
    process.stderr.write(`Name the folder to copy the engine into, such as public/music2-web: npx @music2/web copy-engine <folder>.\n`);
    return 2;
  }
  const [folder] = args;
  if (fs.existsSync(folder) && !fs.statSync(folder).isDirectory()) {
    process.stderr.write(`${folder} is a file: name a folder to copy the engine into.\n`);
    return 1;
  }
  const js = fileURLToPath(new URL("../js/", import.meta.url));
  const version = JSON.parse(fs.readFileSync(fileURLToPath(new URL("../package.json", import.meta.url)), "utf8")).version;
  let bytes = 0;
  let files;
  try {
    files = engineFiles(js);
    fs.mkdirSync(folder, { recursive: true });
    for (const f of files) {
      fs.copyFileSync(path.join(js, f), path.join(folder, f));
      bytes += fs.statSync(path.join(folder, f)).size;
    }
  } catch (e) {
    process.stderr.write(`Couldn't copy @music2/web's engine into ${folder}: ${e.message}\n`);
    return 1;
  }
  const at = siteAddress(folder);
  process.stdout.write(
    `copied @music2/web ${version}'s engine into ${folder}: ${files.join(", ")} (${(bytes / 1e6).toFixed(1)} MB)\n` +
      `Before open() or gameAudio(), tell the page where they are: engineFiles("${at ?? "<the folder's address on your site>"}")` +
      `${at ? `, if ${folder.split(/[\\/]/).filter(Boolean).slice(0, -at.split("/").filter(Boolean).length).join("/") || "."} is your site's top` : ""}.\n` +
      "Copy them again after each update of @music2/web: the page's script and its engine must be one version.\n",
  );
  return 0;
}

export function main(args, { execve = typeof process.execve === "function" } = {}) {
  // WEB-49: the launcher's own command, which needs no m2.
  if (args[0] === "copy-engine") {
    process.exitCode = copyEngine(args.slice(1));
    return;
  }
  const found = find();
  if (found.words) return refuse(found.words);
  run(found.bin, args, execve);
}
