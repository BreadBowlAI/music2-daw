// How long a sound bank takes to bake as a game loads (the games note, section 2: "the cost: the
// CPU to bake at load"; track `game-sfx`, GAME-22, GAME-23). A bank of 12 short sound effects,
// made from the fixture core/session/tests/fixtures/bank (four jumps, four coins of two takes each
// and four hits: 16 takes), exported, and opened by `gameAudio` in headless Chrome: the first
// open bakes every take in its second Worker, the second reads them all from Cache Storage. It
// prints both times and judges them against bounds: it judges speed, so it runs nightly.
//
//   node e2e/web-sfx-bake.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { REPO, check, counts, open, serve } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
/** The bounds, in ms: a game's first load, and every load after it. */
const COLD = 3000;
const WARM = 1500;
const BANK = path.join(REPO, "core/session/tests/fixtures/bank");
const out = path.join(ROOT, "web-sfx-bake");
const song = path.join(out, "bank12");
const home = path.join(out, "home");
const bundles = path.join(out, "bundles");
if (fs.existsSync(home)) execFileSync("chmod", ["-R", "u+w", home]);
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(home, { recursive: true });

// Twelve tracks: each of the fixture's three, four times over, by keys of their own.
fs.cpSync(BANK, song, { recursive: true });
const imports = [];
const mixed = [];
for (const sound of ["jump", "coin", "hit"]) {
  const code = fs.readFileSync(path.join(BANK, "tracks", `${sound}.ts`), "utf8");
  const name = sound[0].toUpperCase() + sound.slice(1);
  for (let n = 1; n <= 4; n++) {
    const key = `${sound}${n}`;
    const made = code.replace(`track("${sound}", { name: "${name}" }`, `track("${key}", { name: "${name} ${n}" }`);
    if (made === code) throw new Error(`tracks/${sound}.ts no longer reads track("${sound}", { name: "${name}" }`);
    fs.writeFileSync(path.join(song, "tracks", `${key}.ts`), made);
    fs.cpSync(path.join(BANK, "data", sound), path.join(song, "data", key), { recursive: true });
    imports.push(`import ${key} from "./tracks/${key}";`);
    mixed.push(`${key}: ${key}.out`);
  }
  fs.rmSync(path.join(song, "tracks", `${sound}.ts`));
  fs.rmSync(path.join(song, "data", sound), { recursive: true });
}
fs.writeFileSync(
  path.join(song, "song.ts"),
  `import { song } from "@m2/core";\nimport { mixer } from "std/mix";\n${imports.join("\n")}\n\nexport default song(() => mixer({ ${mixed.join(", ")} }));\n`,
);
const env = { ...process.env, HOME: home, M2_AUDIO: "none", M2_MIDI: "none", M2_REGISTRY: "none", M2_STD: path.join(REPO, "std"), M2_PACKS: path.join(REPO, "packs") };
execFileSync(CLI, ["export", song, "--web", path.join(bundles, "bank12")], { env, stdio: ["ignore", "ignore", "inherit"] });
execFileSync("chmod", ["-R", "u+w", home]);

const server = await serve({ engine: ENGINE, bundles });
const errors = [];
const { browser, page } = await open(server.url, errors);
try {
  const times = await page.evaluate(async () => {
    try {
      const { gameAudio } = await import("/js/index.mjs");
      const tap = (a) => a[Symbol.for("@music2/web tap")];
      const run = async () => {
        const t0 = performance.now();
        const a = await gameAudio({ sounds: "/bundles/bank12/" });
        const ms = performance.now() - t0;
        const takes = a.sounds.reduce((n, s) => n + tap(a).takes(s).length, 0);
        const r = { sounds: a.sounds.length, takes, ms, bake: tap(a).bake };
        await a.close();
        return r;
      };
      return { cold: await run(), warm: await run() };
    } catch (e) {
      return { error: String(e?.message ?? e) };
    }
  });
  const { cold, warm } = times;
  console.log(`bank of 12 sound effects, 16 takes: first open ${cold?.ms.toFixed(0)} ms (the second Worker's ${cold?.bake.ms.toFixed(0)} ms), the next ${warm?.ms.toFixed(0)} ms (${warm?.bake.ms.toFixed(0)} ms)`);
  check(!times.error && cold.sounds === 12 && cold.takes === 16 && cold.bake.baked === 16, `the first open bakes all 16 takes of the 12 sound effects${times.error ? `: ${times.error}` : `: ${JSON.stringify(cold.bake)}`}`);
  check(cold?.ms < COLD, `in under ${COLD} ms, from gameAudio() to its object: ${cold?.ms.toFixed(0)} ms`);
  check(warm?.bake.baked === 0 && warm?.bake.kept === 16, `the next open bakes none: all 16 from Cache Storage (${JSON.stringify(warm?.bake)})`);
  check(warm?.ms < WARM, `in under ${WARM} ms: ${warm?.ms.toFixed(0)} ms`);
  check(errors.length === 0, `no error on the page or in its Workers${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} finally {
  await browser.close();
  await server.stop();
}

const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
