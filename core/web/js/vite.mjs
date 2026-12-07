// In short: @music2/web/vite, a Vite plugin (WEB-33 to WEB-35; the games note, section 6). A game
// imports a music2 song's folder with the suffix ?music2 and gets the URL of its web bundle:
//
//   // vite.config.js
//   import music2 from "@music2/web/vite";
//   export default { plugins: [music2()] };
//
//   // the game's code; the song in a folder of its own, beside src/
//   import music from "../audio/music?music2";
//   const audio = await gameAudio({ music });
//
// In `vite` (the dev server) a song is exported by `m2 export <song> --web <folder>` into Vite's
// cache folder when its import first loads, and served at <base>@music2/<name>-<hash>/; its folder
// is watched, and a change exports it again, after 100 ms of quiet, and reloads the page. A song
// that doesn't build shows m2's words in Vite's error overlay. In `vite build` each song is
// exported once, and every file of its bundle emitted under <assetsDir>/<name>-<hash>/. The m2 is
// the one @music2/web's launcher runs (../bin/launch.mjs), or `options.m2`. Types: vite.d.ts, and
// ../client.d.ts for the import. Node's own modules only: nothing from Vite.
//
//   music2({ m2 })    the plugin; `m2`, the path of an m2 to run instead of the installed one

import { execFile } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { find, noStart } from "../bin/launch.mjs";

/** An import the plugin takes ends so; the id it gives one starts so (a module of its own). */
const SUFFIX = "?music2";
const ID = "\0music2:";
/** Where the dev server serves the songs, under its base (WEB-34). */
const ROUTE = "@music2/";
/** How long a song's folder must be quiet before it is exported again, in ms (WEB-34). */
const QUIET = 100;
/** This package: Vite 5 to 7 must not pre-bundle it (WEB-16). */
const PACKAGE = "@music2/web";
/** The type of each file the dev server serves, by its extension (WEB-34). */
const TYPES = { ".json": "application/json", ".wasm": "application/wasm", ".toml": "application/toml", ".lock": "application/toml", ".wav": "audio/wav", ".flac": "audio/flac" };
/** The files at the top of a song's folder that its export reads, beside its code, data/ and assets/. */
const TOP = ["layout.json", "music2.toml", "music2.lock"];
/** Folders of a song's folder that are never the song: the app's own, of this computer; git's. */
const NOT_SONG = [".music2", ".git", "node_modules"];

/** Whether a change to `file` changes the export of the song in `folder` (WEB-34): a .ts file of
 * its code, a file of data/ or assets/, layout.json, music2.toml or music2.lock; nothing under
 * .music2/. */
function counts(folder, file) {
  const r = path.relative(folder, file);
  if (!r || r.startsWith("..") || path.isAbsolute(r)) return false;
  const parts = r.split(path.sep);
  if (parts.some((p) => NOT_SONG.includes(p))) return false;
  if (parts.length === 1 && TOP.includes(parts[0])) return true;
  return parts[0] === "data" || parts[0] === "assets" || r.endsWith(".ts");
}

/** Every file under `dir`, as paths joined by /, sorted; none in a folder NOT_SONG names. */
function walk(dir, at = "") {
  const out = [];
  for (const e of fs.readdirSync(path.join(dir, at), { withFileTypes: true })) {
    const p = at ? `${at}/${e.name}` : e.name;
    if (e.isDirectory() && !NOT_SONG.includes(e.name)) out.push(...walk(dir, p));
    else if (e.isFile()) out.push(p);
  }
  return out.sort();
}

/** A song folder's name as its bundle's folder is named: letters, digits, - and _. */
const plain = (folder) => path.basename(folder).replace(/[^A-Za-z0-9_-]+/g, "-").replace(/^-+|-+$/g, "") || "song";
/** The first 8 hex digits of the SHA-256 of the bundle's manifest, m2web.json. */
const digest = (dir) => crypto.createHash("sha256").update(fs.readFileSync(path.join(dir, "m2web.json"))).digest("hex").slice(0, 8);
const gone = (dir) => fs.rmSync(dir, { recursive: true, force: true });

/** The lines around `line` of `file`, the column marked, as Vite's overlay shows code: "" when the
 * file can't be read or has no such line. */
function frame(file, line, column) {
  let lines;
  try {
    lines = fs.readFileSync(file, "utf8").split(/\r?\n/);
  } catch {
    return "";
  }
  if (line < 1 || line > lines.length) return "";
  const [from, to] = [Math.max(1, line - 2), Math.min(lines.length, line + 2)];
  const w = String(to).length;
  const out = [];
  for (let n = from; n <= to; n++) {
    out.push(`${String(n).padStart(w)} | ${lines[n - 1]}`);
    if (n === line) out.push(`${" ".repeat(w)} | ${" ".repeat(Math.max(0, column - 1))}^`);
  }
  return out.join("\n");
}

/** An error to show: `message`, and what Vite's overlay and terminal show of where. Its stack is
 * its first line alone, no line of the plugin's code: the words are m2's. (Vite's overlay shows a
 * stack's `at` lines only; Rolldown takes that first line out, as it says the message itself.) */
function shown(message, { id, loc, frame: f } = {}) {
  const e = new Error(message);
  e.stack = `Error: ${message}`;
  e.plugin = "music2";
  if (id) e.id = id;
  if (loc) e.loc = { ...loc };
  if (f) e.frame = f;
  return e;
}

/** A song that didn't export: `first`, then m2's words, `said`; with the file of the song its
 * first error names, and its line and column where it names them (WEB-34). Not a warning's: m2
 * says what needs attention before the errors. */
function failed(folder, first, said) {
  const m = /^error: ([^\s:][^:\n]*?)(?::(\d+):(\d+))?: /m.exec(said);
  const file = m && path.resolve(folder, m[1]);
  const at = { id: folder };
  if (file && counts(folder, file) && fs.existsSync(file)) {
    at.id = file;
    if (m[2]) {
      at.loc = { file, line: Number(m[2]), column: Number(m[3]) };
      at.frame = frame(file, at.loc.line, at.loc.column);
    }
  }
  return shown(`${first}\n${said}`, at);
}

/** The m2 to run (WEB-33): the one `given` names, else this computer's platform package's, as the
 * launcher finds it; refused in the launcher's words when there is none. */
function program(given) {
  if (given !== undefined && given !== null) return { bin: path.resolve(String(given)), given: true };
  const found = find();
  if (found.words) throw shown(found.words);
  return { bin: found.bin, given: false };
}

/** `m2 export <folder> --web <out>`: resolves to what m2 said on stderr as it exported (each
 * sample's licence, WEB-6). Rejects with `said`, m2's words, when the song doesn't export, and in
 * words of its own when m2 didn't start. */
function exporting(m2, folder, out) {
  return new Promise((resolve, reject) => {
    execFile(m2.bin, ["export", folder, "--web", out], { maxBuffer: 64 << 20 }, (e, stdout, stderr) => {
      if (!e) return resolve(String(stderr).trim());
      if (typeof e.code === "string") {
        const words = m2.given ? `Give music2's m2 option the path of m2, or leave it out to use the m2 that @music2/web installs: ${m2.bin} didn't start (${e.code}).` : noStart(m2.bin, e);
        return reject(shown(words));
      }
      const said = String(stderr).trim() || String(stdout).trim() || `m2 export ended ${e.signal ? `by ${e.signal}` : `with status ${e.code}`}.`;
      reject(Object.assign(shown(said), { said }));
    });
  });
}

/** The plugin (WEB-33). `options.m2`: the path of an m2 to run, in place of the one @music2/web
 * installs (music2's own tests run the m2 they built). */
export function music2(options = {}) {
  /** Vite's resolved config. */
  let config = null;
  /** The dev server, and the folder its exports go in (made at the first). */
  let server = null;
  let dev = null;
  let closed = false;
  /** The songs imported, by folder: in the dev server, each one's latest export and its state. */
  const songs = new Map();
  /** A file of the game, as Vite's terminal shows it: from its root when inside it. */
  const named = (file) => {
    const r = path.relative(config.root, file);
    return r && !r.startsWith("..") && !path.isAbsolute(r) ? r.split(path.sep).join("/") : file;
  };
  /** What m2 said as it exported `s`, said again in Vite's terminal, once until it changes. */
  const warn = (s, said) => {
    if (said && said !== s.warned) config.logger.warn(`${named(s.folder)}: ${said}`, { timestamp: true });
    s.warned = said;
  };
  const song = (folder, id) => {
    let s = songs.get(folder);
    if (!s) {
      s = { folder, id, name: plain(folder), dir: null, hash: null, files: new Set(), error: null, started: false, done: 0, running: null, again: false, timer: null, warned: "" };
      songs.set(folder, s);
      server?.watcher.add(folder);
    }
    return s;
  };

  // The dev server (WEB-34) ---------------------------------------------------------------------

  /** The folder this server's exports go in, under Vite's cache folder. */
  const devFolder = () => {
    if (!dev) {
      fs.mkdirSync(path.join(config.cacheDir, "music2"), { recursive: true });
      dev = fs.mkdtempSync(path.join(config.cacheDir, "music2", "dev-"));
    }
    return dev;
  };
  /** The import's module loads again, in each of the server's environments. */
  const invalidate = (s) => {
    const graphs = server.environments ? Object.values(server.environments).map((e) => e.moduleGraph) : [server.moduleGraph];
    for (const g of graphs) {
      const m = g?.getModuleById(s.id);
      if (m) g.invalidateModule(m);
    }
  };
  /** An export that failed, in Vite's terminal and its error overlay. */
  const show = (e) => {
    const where = e.loc ? `\n  File: ${e.loc.file}:${e.loc.line}:${e.loc.column}` : e.id ? `\n  File: ${e.id}` : "";
    config.logger.error(`[music2] ${e.message}${where}${e.frame ? `\n${e.frame.replace(/^/gm, "  ")}` : ""}`, { timestamp: true });
    server.ws.send({ type: "error", err: { message: e.message, stack: "", id: e.id, frame: e.frame ?? "", plugin: "music2", loc: e.loc } });
  };
  /** One export of `s`. After the first, which its import's load waits for, the page is told: it
   * reloads when the bundle is new or the song was broken, and shows the overlay when it fails. */
  const once = async (s) => {
    const before = { hash: s.hash, error: s.error };
    const first = s.done === 0;
    let out = null;
    try {
      const m2 = program(options.m2);
      out = fs.mkdtempSync(path.join(devFolder(), `${s.name}-`));
      const said = await exporting(m2, s.folder, out).catch((e) => {
        throw e.said === undefined ? e : failed(s.folder, `Fix the song in ${named(s.folder)} and save it: the page then reloads. m2 export said:`, e.said);
      });
      if (closed) return;
      const hash = digest(out);
      if (hash === s.hash && s.dir) gone(out);
      else {
        const old = s.dir;
        [s.dir, s.hash, s.files] = [out, hash, new Set(walk(out))];
        if (old) gone(old);
      }
      out = null;
      s.error = null;
      warn(s, said);
    } catch (e) {
      s.error = e;
    } finally {
      if (out) gone(out);
      s.done++;
    }
    if (first || closed) return;
    if (s.error) {
      invalidate(s);
      show(s.error);
    } else if (before.error || s.hash !== before.hash) {
      invalidate(s);
      server.ws.send({ type: "full-reload", path: "*" });
    }
  };
  /** Exports `s`, one export of a song at a time: asked while one runs, one more after it. */
  const exportSong = (s) => {
    if (s.running) {
      s.again = true;
      return s.running;
    }
    s.running = (async () => {
      do {
        s.again = false;
        await once(s);
      } while (s.again && !closed);
      s.running = null;
    })();
    return s.running;
  };
  /** A file of the game added, changed or deleted: each song it is part of exports again once its
   * folder has been quiet for QUIET ms. */
  const changed = (file) => {
    if (closed) return;
    for (const s of songs.values()) {
      if (!s.started || !counts(s.folder, file)) continue;
      clearTimeout(s.timer);
      s.timer = setTimeout(() => {
        s.timer = null;
        exportSong(s);
      }, QUIET);
    }
  };
  /** A file of a bundle, served (GET and HEAD); any other URL under the route is not found. */
  const serve = (req, res, next) => {
    const prefix = `${config.base}${ROUTE}`;
    const url = req.url ?? "";
    if (!url.startsWith(prefix) || (req.method !== "GET" && req.method !== "HEAD")) return next();
    const missing = () => {
      res.statusCode = 404;
      res.end();
    };
    let parts;
    try {
      parts = url.slice(prefix.length).split(/[?#]/)[0].split("/").map(decodeURIComponent);
    } catch {
      return missing();
    }
    const [key, ...rest] = parts;
    if (!rest.length || rest.some((p) => p === "" || p === "." || p === ".." || /[\\/]/.test(p))) return missing();
    const file = rest.join("/");
    const s = [...songs.values()].find((s) => s.dir && `${s.name}-${s.hash}` === key);
    if (!s || !s.files.has(file)) return missing();
    fs.readFile(path.join(s.dir, file), (e, body) => {
      if (e) return missing();
      for (const [k, v] of Object.entries(config.server?.headers ?? {})) if (v !== undefined) res.setHeader(k, v);
      res.setHeader("Content-Type", TYPES[path.extname(file)] ?? "application/octet-stream");
      res.setHeader("Content-Length", body.length);
      res.setHeader("Cache-Control", "no-cache");
      res.statusCode = 200;
      res.end(req.method === "HEAD" ? undefined : body);
    });
  };

  // vite build (WEB-35) -------------------------------------------------------------------------

  /** `s` exported once, each file of its bundle emitted by `ctx` under one folder: the module that
   * gives the folder's URL, which Vite makes from the manifest's. */
  const build = async (ctx, s) => {
    const m2 = program(options.m2);
    fs.mkdirSync(path.join(config.cacheDir, "music2"), { recursive: true });
    const out = fs.mkdtempSync(path.join(config.cacheDir, "music2", "build-"));
    try {
      const said = await exporting(m2, s.folder, out).catch((e) => {
        throw e.said === undefined ? e : failed(s.folder, `Fix the song in ${named(s.folder)} and build again. m2 export said:`, e.said);
      });
      warn(s, said);
      const folder = path.posix.join(config.build?.assetsDir ?? "assets", `${s.name}-${digest(out)}`);
      let manifest = null;
      for (const f of walk(out)) {
        const ref = ctx.emitFile({ type: "asset", fileName: `${folder}/${f}`, source: fs.readFileSync(path.join(out, f)) });
        if (f === "m2web.json") manifest = ref;
      }
      // `vite build --watch` builds again when the song changes.
      for (const f of walk(s.folder)) if (counts(s.folder, path.join(s.folder, f))) ctx.addWatchFile?.(path.join(s.folder, f));
      // Vite writes the manifest's URL in place of its reference: from the base, or, with the
      // relative base, from the URL of the chunk that imports it.
      return `const manifest = "__VITE_ASSET__${manifest}__";\nexport default manifest.slice(0, manifest.lastIndexOf("/") + 1);\n`;
    } finally {
      gone(out);
    }
  };

  return {
    name: "music2",
    enforce: "pre",
    config(user) {
      // WEB-16: Vite 5 to 7 move a pre-bundled package's code away from its files.
      if (user?.optimizeDeps?.exclude?.includes(PACKAGE)) return null;
      return { optimizeDeps: { exclude: [PACKAGE] } };
    },
    configResolved(resolved) {
      config = resolved;
    },
    configureServer(s) {
      server = s;
      server.middlewares.use(serve);
      for (const event of ["add", "change", "unlink"]) server.watcher.on(event, changed);
    },
    resolveId(source, importer) {
      if (typeof source !== "string" || !source.endsWith(SUFFIX)) return null;
      const bare = source.slice(0, -SUFFIX.length);
      const from = importer && !importer.startsWith("\0") ? importer.split("?")[0] : null;
      let folder;
      if (path.isAbsolute(bare)) {
        // From / : Vite's root, as Vite takes such an import; else the path as it is.
        const rooted = path.join(config.root, bare);
        folder = bare.startsWith("/") && fs.existsSync(rooted) ? rooted : bare;
      } else folder = path.resolve(from ? path.dirname(from) : config.root, bare);
      folder = path.resolve(folder);
      if (!fs.existsSync(path.join(folder, "music2.toml"))) {
        throw shown(`Give the import the folder of a music2 song: ${named(folder)} has no music2.toml (imported by ${from ? named(from) : "the game"}).`);
      }
      return ID + folder;
    },
    async load(id) {
      if (!id.startsWith(ID)) return null;
      const s = song(id.slice(ID.length), id);
      if (config.command === "build") return build(this, s);
      if (!s.started) {
        s.started = true;
        await exportSong(s);
      } else if (s.running) await s.running;
      // A song that doesn't build: a page that loads it shows m2's words.
      if (s.error) throw shown(s.error.message, s.error);
      return `export default ${JSON.stringify(`${config.base}${ROUTE}${s.name}-${s.hash}/`)};\n`;
    },
    closeBundle() {
      // The dev server closed: its exports go. (A build keeps none.)
      if (config?.command !== "serve") return;
      closed = true;
      for (const s of songs.values()) clearTimeout(s.timer);
      if (dev) gone(dev);
      dev = null;
    },
  };
}

export default music2;
