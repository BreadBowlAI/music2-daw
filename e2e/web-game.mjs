// The example game, and the games guide's examples (the games note, section 7, track `game-docs`;
// WEB-38, WEB-39, WEB-40). In a scratch folder the suite installs core/web/examples/three-game as a
// developer would: @music2/web in its node_modules (core/web's files, the engine module as
// js/engine.wasm), a stand-in for this computer's platform package whose bin/m2 is the m2 this
// checkout built, and three (e2e/node_modules) and Vite (web/node_modules) beside them. Then:
//   - the guide (docs/guide/games.md): each block of a game's TypeScript type-checks against
//     @music2/web's types (tsc from web/node_modules, strict, with @music2/web/client; three taken
//     as it is, its types being a package of their own); each block of a song is the example's
//     file it names, byte for byte; and the example's own src/main.ts type-checks too;
//   - what the guide says of TypeScript and the volume slider (WEB-46, track `dogfood-4`): with no
//     `types`, a song's import type-checks with the reference line and not without it, and an
//     installed @types package's global isn't loaded; the volume example squares and roots;
//   - the guide's table of std's blocks (WEB-40, track `dogfood-docs`): a row for every block the
//     starter and game sounds templates and the example's songs import from std, and each row's
//     example type-checks against std's and @m2/core's types, as the code editor checks a song;
//   - `vite build` of the game, with its own vite.config.ts (the plugin, and m2 found as the
//     launcher finds it), served as it is, without COOP and COEP;
//   - in Chrome (software WebGL), a click on Play: the music plays (its time states move on, and
//     what it plays isn't silent); with the enemy held near the player, the game sets danger and
//     the drums' layer makes the music louder; the move to the fight part lands, and back to
//     explore when the enemy is far; Space plays the jump, a coin picked up the coin, the last coin
//     the stinger win and the explosion, through a 3D panner;
//   - in a page with no AudioWorklet (an old browser's), the game still plays, silent (WEB-41);
//   - no error on the page or in its Workers.
//
//   node e2e/web-game.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { pathToFileURL } from "node:url";
import puppeteer from "puppeteer-core";
import { real } from "./chrome.mjs";
import { viteOf } from "./vitelib.mjs";
import { REPO, check, counts } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const vite = await viteOf();
const THREE = path.join(REPO, "e2e/node_modules/three");
if (!vite || !fs.existsSync(THREE)) {
  check(false, "Vite is in web/node_modules and three in e2e/node_modules: run (cd web && npm ci) and (cd e2e && npm ci)");
  process.exit(1);
}
const TSC = path.join(REPO, "web/node_modules/typescript/bin/tsc");
const EXAMPLE = path.join(REPO, "core/web/examples/three-game");
const GUIDE = path.join(REPO, "docs/guide/games.md");
const HERE = path.join(ROOT, "web-game");
const game = path.join(HERE, "three-game");
const { packageFor, here } = await import(pathToFileURL(path.join(REPO, "core/web/bin/launch.mjs")).href);

// The game, installed as a developer would have it.
fs.rmSync(HERE, { recursive: true, force: true });
fs.cpSync(EXAMPLE, game, { recursive: true, filter: (src) => !/[/\\](node_modules|dist|\.music2)$/.test(src) });
const pkg = JSON.parse(fs.readFileSync(path.join(REPO, "core/web/package.json"), "utf8"));
const modules = path.join(game, "node_modules");
const installed = path.join(modules, "@music2/web");
fs.mkdirSync(installed, { recursive: true });
fs.copyFileSync(path.join(REPO, "core/web/package.json"), path.join(installed, "package.json"));
for (const file of pkg.files) {
  // What only ci/npm.mjs pack puts in (the docs, the licences) and the example itself: no build reads them.
  if (/^(LICENSE|THIRD-PARTY|docs\/|examples\/|README)/.test(file)) continue;
  fs.mkdirSync(path.dirname(path.join(installed, file)), { recursive: true });
  fs.copyFileSync(file === "js/engine.wasm" ? ENGINE : path.join(REPO, "core/web", file), path.join(installed, file));
}
// This computer's platform package (WEB-30), its m2 the one this checkout built: the plugin finds
// it as the launcher does, so the game's vite.config.ts runs as written.
const platform = packageFor(here());
const cli = path.join(modules, platform.pkg);
fs.mkdirSync(path.join(cli, "bin"), { recursive: true });
fs.writeFileSync(path.join(cli, "package.json"), JSON.stringify({ name: platform.pkg, version: pkg.version }));
fs.symlinkSync(path.resolve(CLI), path.join(cli, "bin/m2"));
fs.symlinkSync(THREE, path.join(modules, "three"));
fs.symlinkSync(path.join(REPO, "web/node_modules/vite"), path.join(modules, "vite"));

/** What tsc says of `files` in the game, with `types` and three taken as it is: { status, out }. */
function tsc(files, more = {}) {
  fs.writeFileSync(path.join(game, "three.d.ts"), 'declare module "three";\n');
  const config = {
    compilerOptions: { target: "es2022", module: "esnext", moduleResolution: "bundler", lib: ["es2022", "dom"], strict: true, noEmit: true, skipLibCheck: true, types: ["@music2/web/client"], ...more },
    files: ["three.d.ts", ...files],
  };
  fs.writeFileSync(path.join(game, "tsconfig.check.json"), JSON.stringify(config));
  const r = spawnSync(process.execPath, [TSC, "-p", path.join(game, "tsconfig.check.json")], { encoding: "utf8", timeout: 120_000 });
  return { status: r.status, out: `${r.stdout}${r.stderr}`.trim() };
}

/** The guide's code blocks: { lang, text, file (a comment above names the example's), line }. */
function blocks(text) {
  const out = [];
  const lines = text.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const open = /^```(\w*)\s*$/.exec(lines[i]);
    if (!open) continue;
    const end = lines.findIndex((l, j) => j > i && /^```\s*$/.test(l));
    const named = /^<!-- three-game: (\S+) -->$/.exec(lines[i - 1] ?? "");
    out.push({ lang: open[1], text: `${lines.slice(i + 1, end).join("\n")}\n`, file: named?.[1] ?? null, line: i + 1 });
    i = end;
  }
  return out;
}

/** The rows of the guide's table of std's blocks, the table under `<!-- std-blocks -->` (WEB-40):
 * { block, from, example, line }, each cell's code, or null where a cell isn't one piece of code. */
function stdRows(text) {
  const lines = text.split("\n");
  const at = lines.indexOf("<!-- std-blocks -->");
  if (at < 0) return [];
  const code = (cell) => /^`([^`]+)`$/.exec(cell ?? "")?.[1] ?? null;
  const rows = [];
  // The header and its line of dashes, then a row a line, to the table's end.
  for (let i = at + 3; i < lines.length && lines[i].startsWith("|"); i++) {
    const cells = lines[i].split("|").slice(1, -1).map((c) => c.trim());
    rows.push({ block: code(cells[0]), from: code(cells[1]), example: code(cells.at(-1)), line: i + 1 });
  }
  return rows;
}

/** Each block the songs a game starts from import from std, as "vca from std/dsp": the starter and
 * game sounds templates' songs, and the example game's; `osc` and `svf` by each member called. */
function stdImports() {
  const out = new Set();
  for (const dir of ["templates/starter", "templates/game-sounds", "core/web/examples/three-game/audio"]) {
    for (const f of fs.readdirSync(path.join(REPO, dir), { recursive: true })) {
      if (!f.endsWith(".ts")) continue;
      const text = fs.readFileSync(path.join(REPO, dir, f), "utf8");
      for (const [, names, from] of text.matchAll(/import \{([^}]*)\} from "(std\/\w+)"/g)) {
        for (const name of names.split(",").map((n) => n.trim()).filter((n) => n && !n.startsWith("type "))) {
          if (name !== "osc" && name !== "svf") out.add(`${name} from ${from}`);
          else for (const [, member] of text.matchAll(new RegExp(`\\b${name}\\.(\\w+)`, "g"))) out.add(`${name}.${member} from ${from}`);
        }
      }
    }
  }
  return out;
}

/** What tsc says of the table's examples, one file checked as the code editor checks a song (it
 * extends core/script/sdk/check's tsconfig: strict, against the SDK, std and the packs' sources):
 * each block imported from its row's module, the names the table says its examples use declared. */
function stdCheck(rows) {
  const dir = path.join(HERE, "std-blocks");
  fs.mkdirSync(dir, { recursive: true });
  const from = new Map();
  for (const r of rows) from.set(r.from, new Set([...(from.get(r.from) ?? []), r.block.split(".")[0]]));
  const text = [
    'import { db, hz, khz, ms, secs, semis, value, type Audio, type Note } from "@m2/core";',
    ...[...from].map(([m, names]) => `import { ${[...names].join(", ")} } from "${m}";`),
    "",
    "declare const sound: Audio, kick: Audio, n: Note;",
    'const danger = value("danger", 0, { range: [0, 1] });',
    ...rows.map((r) => `export const line${r.line} = ${r.example};`),
    "",
  ].join("\n");
  fs.writeFileSync(path.join(dir, "blocks.ts"), text);
  fs.writeFileSync(path.join(dir, "tsconfig.json"), JSON.stringify({ extends: path.join(REPO, "core/script/sdk/check/tsconfig.json"), files: ["blocks.ts"] }));
  const r = spawnSync(process.execPath, [TSC, "-p", dir], { encoding: "utf8", timeout: 120_000 });
  return { status: r.status, out: `${r.stdout}${r.stderr}`.trim() };
}

const errors = [];
let browser = null;
try {
  // The guide's examples (WEB-39).
  const all = blocks(fs.readFileSync(GUIDE, "utf8"));
  const named = all.filter((b) => b.file);
  const differ = named.filter((b) => !fs.existsSync(path.join(EXAMPLE, b.file)) || fs.readFileSync(path.join(EXAMPLE, b.file), "utf8") !== b.text);
  check(named.length >= 5 && differ.length === 0, `the guide's ${named.length} blocks of the example's files are those files, byte for byte${differ.length ? `: not ${differ.map((b) => `${b.file} (line ${b.line})`).join(", ")}` : ""}`);
  const song = all.filter((b) => !b.file && (b.lang === "json" || (b.lang === "ts" && /from "@m2\/core"/.test(b.text))));
  check(song.length === 0, `every block of a song's code or JSON names the example's file it is${song.length ? `: not those on lines ${song.map((b) => b.line).join(", ")}` : ""}`);
  const own = all.filter((b) => !b.file && b.lang === "ts");
  fs.mkdirSync(path.join(game, "guide"));
  const files = own.map((b) => {
    const f = `guide/line-${b.line}.ts`;
    fs.writeFileSync(path.join(game, f), b.text.includes("from \"vite\"") ? b.text : `${b.text}export {};\n`);
    return f;
  });
  const typed = tsc(files, { paths: { vite: [path.join(REPO, "web/node_modules/vite/dist/node/index.d.ts")] } });
  check(own.length >= 8 && typed.status === 0, `the guide's ${own.length} blocks of a game's TypeScript type-check against @music2/web's types${typed.out ? `:\n${typed.out}` : ""}`);
  const main = tsc(["src/main.ts"]);
  check(main.status === 0, `the example's src/main.ts type-checks${main.out ? `:\n${main.out}` : ""}`);

  // WEB-46: what the guide says of a tsconfig.json with no `types`. TypeScript 6 and later then load
  // no package's types for the whole game: a song's import is known with the guide's reference line
  // and isn't without it, and a global of an installed @types package isn't loaded either (it is
  // when `types` names it, so the package is a good one).
  fs.writeFileSync(path.join(game, "guide/song.ts"), 'import music from "../audio/music?music2";\nexport const url: string = music;\n');
  fs.writeFileSync(path.join(game, "guide/music2.d.ts"), '/// <reference types="@music2/web/client" />\n');
  fs.writeFileSync(path.join(game, "guide/global.ts"), "export const n: number = m2GlobalProbe;\n");
  const probe = path.join(modules, "@types/m2-global-probe");
  fs.mkdirSync(probe, { recursive: true });
  fs.writeFileSync(path.join(probe, "package.json"), JSON.stringify({ name: "@types/m2-global-probe", version: "1.0.0", types: "index.d.ts" }));
  fs.writeFileSync(path.join(probe, "index.d.ts"), "declare const m2GlobalProbe: number;\n");
  const none = { types: undefined };
  const lined = tsc(["guide/song.ts", "guide/music2.d.ts"], none);
  const unlined = tsc(["guide/song.ts"], none);
  const global = tsc(["guide/global.ts"], none);
  const probed = tsc(["guide/global.ts"], { types: ["m2-global-probe"] });
  check(
    lined.status === 0 && unlined.status !== 0 && /TS2307/.test(unlined.out) && /TS2304/.test(global.out) && probed.status === 0,
    `with no types in tsconfig.json, a song's import type-checks with the guide's reference line (${lined.status}${lined.out ? `: ${lined.out}` : ""}) and not without it (${unlined.out.split("\n")[0] || unlined.status}), and an installed @types package's global isn't loaded (${global.out.split("\n")[0] || global.status}; named in types: ${probed.status})`,
  );
  fs.rmSync(path.join(modules, "@types"), { recursive: true });

  // WEB-46: the volume example squares the slider into setVolume and takes the square root back.
  const volume = own.find((b) => b.text.includes("setVolume({ [name]:"));
  check(
    volume && volume.text.includes("setVolume({ [name]: Number(slider.value) ** 2 })") && volume.text.includes("slider.value = String(Math.sqrt(audio.volume[name]))"),
    `the guide's volume example squares the slider's value into setVolume and puts a kept volume back with its square root${volume ? "" : ": no block calls setVolume({ [name]: … })"}`,
  );
  fs.rmSync(path.join(game, "guide"), { recursive: true });
  for (const f of ["three.d.ts", "tsconfig.check.json"]) fs.rmSync(path.join(game, f));

  // The guide's table of std's blocks (WEB-40).
  const rows = stdRows(fs.readFileSync(GUIDE, "utf8"));
  const unwritten = rows.filter((r) => !(r.block && r.from && r.example));
  const missing = [...stdImports()].filter((k) => !rows.some((r) => `${r.block} from ${r.from}` === k));
  check(
    rows.length >= 20 && unwritten.length === 0 && missing.length === 0,
    `the guide's table of std's blocks has ${rows.length} rows, each its block, module and example written as code, and one for every block the starter and game sounds templates and the example's songs import from std${unwritten.length ? `: not the rows on lines ${unwritten.map((r) => r.line).join(", ")}` : ""}${missing.length ? `; no row for ${missing.join(", ")}` : ""}`,
  );
  const std = stdCheck(rows.filter((r) => r.block && r.from && r.example));
  check(rows.length >= 20 && std.status === 0, `the table's ${rows.length} examples type-check against std's and @m2/core's types, as the code editor checks a song${std.out ? `:\n${std.out}` : ""}`);

  // vite build, with the game's own config (WEB-38).
  const dist = path.join(HERE, "dist");
  const built = await vite.build({ root: game, configFile: path.join(game, "vite.config.ts"), logLevel: "error", build: { outDir: dist, emptyOutDir: true } }).then(
    () => "",
    (e) => String(e?.message ?? e),
  );
  const assets = built ? [] : fs.readdirSync(path.join(dist, "assets"));
  const songs = assets.filter((f) => /^(music|sounds)-[0-9a-f]{8}$/.test(f)).sort();
  check(!built && songs.length === 2, `vite build of the game, with its vite.config.ts: each song's bundle in assets/ (${built || songs.join(", ")})`);
  if (built) throw new Error("the game didn't build");

  // The built game, in Chrome, without COOP and COEP.
  const host = await serve(dist);
  browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--autoplay-policy=user-gesture-required", "--enable-unsafe-swiftshader"] });
  const p = await browser.newPage();
  p.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  p.on("pageerror", (e) => errors.push(String(e)));
  p.on("workercreated", (w) => w.on("console", (m) => m.type() === "error" && errors.push(`Worker: ${m.text()}`)));
  await p.setViewport({ width: 800, height: 600 });
  await p.goto(`${host.url}/`);
  const ready = await p.waitForFunction(() => globalThis.game?.audio, { timeout: 60_000 }).then(
    () => "",
    (e) => `the game didn't load in 60 s (${e.message}): ${errors.join(" | ")}`,
  );
  check(!ready, `the built game loads: its songs open and its sound effects are baked (${ready || "Play shows"})`);
  if (ready) throw new Error(ready);
  const first = await p.evaluate(() => {
    const g = globalThis.game;
    g.states = [];
    g.parts = [];
    g.audio.music.on("state", (s) => g.states.push(s));
    g.audio.music.on("part", (name) => g.parts.push(name));
    return { sounds: g.audio.sounds, parts: g.audio.music.parts.map((x) => x.name), isolated: globalThis.crossOriginIsolated };
  });
  check(
    JSON.stringify(first.sounds) === JSON.stringify(["coin", "explosion", "hit", "jump"]) && JSON.stringify(first.parts) === JSON.stringify(["explore", "fight"]) && !first.isolated,
    `the game has its sound bank's four sounds and the music's two parts, on a page that isn't cross-origin isolated (${first.sounds}; ${first.parts})`,
  );

  // Play, from a click (the browser's own rule: sound only from a gesture). The enemy is held 20
  // away from the player (each frame), so danger stays 0 until the suite brings it near.
  await p.evaluate(() => {
    const g = globalThis.game;
    g.hold = (away) => {
      const tick = () => {
        if (g.held !== tick) return;
        g.enemy.position.set(g.player.position.x + away, 0.6, g.player.position.z);
        requestAnimationFrame(tick);
      };
      g.held = tick;
      requestAnimationFrame(tick);
    };
    g.hold(20);
  });
  await p.click("#start");
  const music = await p.evaluate(async () => {
    const g = globalThis.game;
    const until = async (f, ms) => {
      const t0 = performance.now();
      while (!f() && performance.now() - t0 < ms) await new Promise((r) => setTimeout(r, 20));
      return f();
    };
    await until(() => g.states.filter((s) => s.why === "time").length >= 5, 20_000);
    const times = g.states.filter((s) => s.why === "time").map((s) => s.beat);
    const tap = g.audio.music[Symbol.for("@music2/web tap")];
    const [left] = await Promise.race([tap.captureOut(tap.context.sampleRate), new Promise((r) => setTimeout(() => r([null]), 20_000))]);
    const rms = left ? Math.sqrt(left.reduce((a, x) => a + x * x, 0) / left.length) : 0;
    return { times, rms, part: g.states.at(-1)?.part, loop: g.states.at(-1)?.loop };
  });
  // GAME-40: the game only calls play(); gameAudio's music loops its first part by itself.
  check(JSON.stringify(music.loop) === '{"start":0,"end":16}', `the music loops its first part, explore, by itself: ${JSON.stringify(music.loop)}`);
  const moved = music.times.length >= 5 && music.times.every((b, i) => i === 0 || b > music.times[i - 1]);
  check(moved && music.rms > 0.005 && music.part === "explore", `from a click on Play the music plays, in its explore part (time states to beat ${music.times.at(-1)?.toFixed(2)}, ${music.times.length} of them; RMS ${music.rms.toFixed(4)} over a second)`);

  // Danger: the enemy held 3 away from the player, so the game sets danger to 0.75 and moves the
  // music to fight; then held 20 away again, so it sets 0 and moves back to explore.
  const near = await p.evaluate(async () => {
    const g = globalThis.game;
    const until = async (f, ms) => {
      const t0 = performance.now();
      while (!f() && performance.now() - t0 < ms) await new Promise((r) => setTimeout(r, 20));
      return f();
    };
    const hold = g.hold;
    const tap = g.audio.music[Symbol.for("@music2/web tap")];
    const loudness = async () => {
      const [left] = await Promise.race([tap.captureOut(4 * tap.context.sampleRate), new Promise((r) => setTimeout(() => r([null]), 20_000))]);
      return left ? Math.sqrt(left.reduce((a, x) => a + x * x, 0) / left.length) : 0;
    };
    const danger = () => g.audio.music.controls.find((c) => c.id === "danger")?.value;
    const quiet = await loudness();
    hold(3);
    await until(() => Math.abs(danger() - 0.75) < 0.03, 5000);
    const set = danger();
    const fight = await until(() => g.states.some((s) => s.why === "moved" && s.part === "fight"), 10_000);
    const loud = await loudness();
    const landed = g.states.find((s) => s.why === "moved" && s.part === "fight");
    hold(20);
    const back = await until(() => g.states.some((s) => s.why === "moved" && s.part === "explore"), 10_000);
    const calm = danger();
    return { quiet, loud, set, fight: fight && { beat: landed.beat, loop: landed.loop }, back, calm, told: g.parts };
  });
  check(Math.abs(near.set - 0.75) < 0.03 && near.loud > 1.5 * near.quiet, `the enemy near: the game sets danger (${near.set?.toFixed(2)}), and the drums' layer makes the music louder (RMS ${near.quiet.toFixed(4)} to ${near.loud.toFixed(4)} over 4 s)`);
  check(near.fight?.beat === 16 && near.fight.loop?.start === 16 && near.fight.loop?.end === 32, `the move to the fight part lands, on its marker, looping it (${JSON.stringify(near.fight)})`);
  check(near.back && near.calm === 0 && near.told.includes("fight") && near.told.at(-1) === "explore", `the enemy far: danger 0, and the music moves back to explore (${near.calm}; parts told ${near.told.join(", ")})`);

  // Sound effects: Space jumps; a coin picked up; the last coin wins.
  await p.keyboard.press("Space");
  const sfx = await p.evaluate(async () => {
    const g = globalThis.game;
    const until = async (f, ms) => {
      const t0 = performance.now();
      while (!f() && performance.now() - t0 < ms) await new Promise((r) => setTimeout(r, 20));
      return f();
    };
    const tap = g.audio[Symbol.for("@music2/web tap")];
    const jump = tap.playing("jump").length;
    g.held = null;
    g.enemy.position.set(g.player.position.x + 30, 0.6, g.player.position.z);
    const takes = [];
    for (const coin of g.coins) {
      g.player.position.set(coin.position.x, 0.5, coin.position.z);
      await until(() => !coin.visible, 5000);
      const copies = tap.playing("coin");
      takes.push(copies.at(-1)?.take);
    }
    const won = await until(() => tap.playing("explosion").length > 0, 5000);
    const boom = tap.playing("explosion")[0];
    const music = g.audio.music[Symbol.for("@music2/web tap")];
    await until(() => music.takes.some(([track]) => track === "win"), 5000);
    // GAME-42: a sound in 3D at the player, where the camera looks, plays at its own level.
    const near = { ref: boom?.panner?.refDistance, camera: g.camera.position.distanceTo(g.player.position) };
    return { jump, takes, won, near, panned: Boolean(boom?.panner), win: music.takes.filter(([track]) => track === "win").length };
  });
  check(sfx.jump === 1, `Space plays the jump (${sfx.jump} playing)`);
  const alternate = sfx.takes.length === 5 && sfx.takes.every((t, i) => t !== undefined && (i === 0 || t !== sfx.takes[i - 1]));
  check(alternate, `each coin picked up plays the coin, its two takes in turn, never one twice running (${sfx.takes.map((t) => (typeof t === "object" ? t?.clip : t)).join(", ")})`);
  check(sfx.won && sfx.panned && sfx.win === 1, `the last coin plays the stinger win over the music, and the explosion through a 3D panner (${sfx.win} stinger, panner ${sfx.panned})`);
  check(
    sfx.near?.ref >= sfx.near?.camera && sfx.near?.camera > 10,
    `a sound in 3D as far from the camera as the player is plays at its own level: refDistance ${sfx.near?.ref}, the camera ${sfx.near?.camera?.toFixed(1)} away`,
  );

  // WEB-41: a browser that can't play music2 (here one with no AudioWorklet, as an old iPhone's)
  // still plays the game, silent: Play is enabled once gameAudio refuses, and a click starts the
  // game.
  const old = await browser.newPage();
  const oldErrors = [];
  old.on("pageerror", (e) => oldErrors.push(String(e)));
  old.on("console", (m) => m.type() === "error" && oldErrors.push(m.text()));
  await old.evaluateOnNewDocument(() => {
    delete globalThis.AudioWorkletNode;
  });
  await old.setViewport({ width: 800, height: 600 });
  await old.goto(`${host.url}/`);
  const playable = await old.waitForFunction(() => globalThis.game && document.querySelector("#start")?.disabled === false, { timeout: 60_000 }).then(
    () => "",
    (e) => `Play wasn't enabled in 60 s (${e.message})`,
  );
  let silent = { playable };
  if (!playable) {
    await old.click("#start");
    await old.keyboard.down("KeyD");
    await new Promise((r) => setTimeout(r, 400));
    await old.keyboard.up("KeyD");
    silent = await old.evaluate(() => ({ audio: globalThis.game.audio, x: globalThis.game.player.position.x, button: Boolean(document.querySelector("#start")) }));
  }
  await old.close();
  check(
    !playable && silent.audio === null && silent.x > 0.5 && !silent.button && oldErrors.length === 0,
    `in a browser with no AudioWorklet the game still plays, silent: Play enabled, a click starts it, the player moves (${JSON.stringify(silent)}${oldErrors.length ? `; ${oldErrors.join(" | ")}` : ""})`,
  );

  await host.stop();
  check(errors.length === 0, `no error on the page or in its Workers${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} catch (e) {
  check(false, `the game plays: ${e?.stack ?? e}`);
} finally {
  await browser?.close();
}

/** The built game at `dist`, served as it is at /, without COOP and COEP. */
async function serve(dist) {
  const types = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".wasm": "application/wasm" };
  const host = http.createServer((req, res) => {
    const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
    if (url.split("/").includes("..")) return res.writeHead(404).end();
    let file = path.join(dist, url);
    if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, "index.html");
    if (!fs.existsSync(file)) return res.writeHead(404).end();
    const body = fs.readFileSync(file);
    res.writeHead(200, { "Content-Type": types[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
  });
  await new Promise((r) => host.listen(0, "127.0.0.1", r));
  return {
    url: `http://127.0.0.1:${host.address().port}`,
    stop: () =>
      new Promise((r) => {
        host.close(r);
        host.closeAllConnections();
      }),
  };
}

const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
