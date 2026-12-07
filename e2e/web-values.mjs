// Game values in a page (the games note, section 3, track `game-values`; GAME-5, GAME-6, WEB-13). On
// a static server of its own, a page opens the web bundle of `layers` (core/session/tests/fixtures:
// a pad whose filter opens and a drum layer that comes in as the game value `danger` rises, each
// track reading it from its own call) through @music2/web's `open`, in headless Chrome, and:
//   - its controls list `danger` once, by its name, as controls.json does;
//   - `set` refuses in words: `over` that isn't seconds, options that aren't { over }, and `over`
//     on a control that isn't a game value;
//   - `set("danger", 1)` before play() is WEB-13's set: the live stream's frames from the first are
//     those of the song with 1 written by `m2 set` (both tracks' calls), exported and streamed;
//   - `set("danger", 1, { over: 2 })` before play() glides there, a step at each block line: the
//     first 3 s the Worker plays are, bit for bit, the record's (e2e/values.sha256), which the app's
//     own player gives for the same steps (core/play/tests/values.rs), and neither the song at 0 nor
//     at 1; on a cross-origin isolated page (the ring) and on one that isn't (a MessagePort).
// Only the captured frames are judged, never the clock.
//
//   node e2e/web-values.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { REPO, bundles, check, counts, open, serve } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const LAYERS = "core/session/tests/fixtures/layers";
const dir = bundles(CLI, path.join(ROOT, "web-values"), [LAYERS]);
const SONG = LAYERS.replaceAll("/", "-");
const ONE = "layers-one";

// The app's song with `danger` at 1: a copy of layers, set by its name with `m2 set`, which writes
// both tracks' calls, exported as any bundle is (core/web/bundles.sh's way, with a scratch HOME).
{
  const fx = path.join(ROOT, "web-values", "fx", "layers");
  const home = path.join(ROOT, "web-values", "fx", "home");
  if (fs.existsSync(home)) execFileSync("chmod", ["-R", "u+w", home]);
  fs.rmSync(path.dirname(fx), { recursive: true, force: true });
  fs.mkdirSync(home, { recursive: true });
  fs.cpSync(path.join(REPO, LAYERS), fx, { recursive: true });
  const env = { ...process.env, HOME: home, M2_AUDIO: "none", M2_MIDI: "none", M2_STD: path.join(REPO, "std"), M2_PACKS: path.join(REPO, "packs") };
  execFileSync(CLI, ["set", fx, "danger", "1"], { env, stdio: ["ignore", "ignore", "inherit"] });
  execFileSync(CLI, ["export", fx, "--web", path.join(dir, ONE)], { env, stdio: ["ignore", "ignore", "inherit"] });
  execFileSync("chmod", ["-R", "u+w", home]);
}
const CONTROLS = JSON.parse(fs.readFileSync(path.join(dir, SONG, "controls.json")));
const RECORD = (() => {
  const line = fs.readFileSync(path.join(REPO, "e2e/values.sha256"), "utf8").split("\n").find((l) => l.endsWith("  layers-danger-0-to-1-over-2s.f32"));
  return line?.split(/\s+/)[0];
})();
/** 3 s at the song's rate: the glide's 2 s and a second held. */
const FRAMES = 3 * 48000;

const server = await serve({ engine: ENGINE, bundles: dir });
const errors = [];
const { browser, page } = await open(server.url, errors);

/** On page `p`: `layers` opened, `set(...args)` before play(), and the live stream's first FRAMES
 * frames from play's first: their SHA-256 (f32s, left then right, little-endian, as the native test
 * hashes them), and where they first differ from the song at 0 and from the song at 1. */
function glide(p, args) {
  return p.evaluate(
    async (song, one, frames, args) => {
      const hex = async (b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map((x) => x.toString(16).padStart(2, "0")).join("");
      const tap = (s) => s[Symbol.for("@music2/web tap")];
      const differ = (a, b) => {
        for (let i = 0; i < frames; i++) if (!Object.is(a[0][i], b[0][i]) || !Object.is(a[1][i], b[1][i])) return i;
        return -1;
      };
      const { open } = await import("/js/index.mjs");
      try {
        const at1 = await open(`/bundles/${one}/`);
        const one1 = await tap(at1).stream({ from: 0, frames });
        await at1.close();
        const s = await open(`/bundles/${song}/`);
        const zero = await tap(s).stream({ from: 0, frames });
        const late = tap(s).latency;
        s.set(...args);
        const live = tap(s).capture(frames);
        await s.play();
        const [left, right, from] = await live;
        s.stop();
        const both = new Float32Array(2 * frames);
        for (let i = 0; i < frames; i++) [both[2 * i], both[2 * i + 1]] = [left[i], right[i]];
        const value = s.controls.find((c) => c.id === "danger")?.value;
        await s.close();
        return {
          isolated: globalThis.crossOriginIsolated,
          late,
          from,
          sha: await hex(both.buffer),
          zero: differ([left, right], zero),
          one: differ([left, right], one1),
          value,
        };
      } catch (e) {
        return { error: String(e?.message ?? e) };
      }
    },
    SONG,
    ONE,
    FRAMES,
    args,
  );
}

try {
  // GAME-5: one control by its name, as controls.json lists it.
  const listed = CONTROLS.controls.filter((c) => c.origin?.value === "danger");
  check(
    listed.length === 1 && listed[0].id === "danger" && listed[0].label === "danger" && JSON.stringify(listed[0].range) === "[0,1]" && listed[0].default === 0,
    `controls.json lists the game value once, by its name: ${JSON.stringify(listed.map(({ id, label, range, default: d }) => ({ id, label, range, d })))}`,
  );
  const opened = await page.evaluate(async (song) => {
    const { open } = await import("/js/index.mjs");
    const s = await open(`/bundles/${song}/`);
    const said = (f) => {
      try {
        f();
        return "no refusal";
      } catch (e) {
        return String(e?.message ?? e);
      }
    };
    const other = s.controls.find((c) => c.id !== "danger").id;
    const out = {
      controls: s.controls.filter((c) => c.id === "danger"),
      other,
      negative: said(() => s.set("danger", 1, { over: -1 })),
      nan: said(() => s.set("danger", 1, { over: Number.NaN })),
      bare: said(() => s.set("danger", 1, 2)),
      knob: said(() => s.set(other, 0, { over: 1 })),
      zero: said(() => s.set(other, 0, { over: 0 })),
      unknown: said(() => s.set("dangr", 1, { over: 1 })),
    };
    await s.close();
    return out;
  }, SONG);
  const c = opened.controls?.[0];
  check(opened.controls?.length === 1 && c.value === 0 && c.default === 0 && JSON.stringify(c.range) === "[0,1]", `the song's controls have danger once, by its name: ${JSON.stringify(opened.controls)}`);
  check(opened.negative === "over takes seconds: a number, 0 or more, not -1." && opened.nan === "over takes seconds: a number, 0 or more, not NaN.", `over that isn't seconds is refused in words: "${opened.negative}", "${opened.nan}"`);
  check(opened.bare === "set takes its options as { over }, in seconds: { over: 2 }, not 2.", `options that aren't { over } are refused in words: "${opened.bare}"`);
  check(opened.knob === `Set ${opened.other} without over: only a game value glides.` && opened.zero === "no refusal", `over on a control that isn't a game value is refused in words, and over 0 is a set: "${opened.knob}"`);
  check(opened.unknown === "This song has no control dangr.", `a name the song hasn't is refused as WEB-13 says: "${opened.unknown}"`);

  // WEB-13: a set without over is a step at the next block line, the song with it written by m2 set.
  const step = await glide(page, ["danger", 1]);
  check(!step.error && step.late === 0 && step.from === 0, `the layers song plays from its first frame, not late${step.error ? `: ${step.error}` : ""}`);
  check(step.one === -1 && step.zero >= 0 && step.value === 1, `set("danger", 1) before play() is the song with 1 written in both tracks by m2 set, from the first frame (and not the song at 0, from frame ${step.zero}); its value is 1`);

  // GAME-6: a glide over 2 s, from the first block line: the record's bits, ring and MessagePort.
  for (const [p, where] of [
    [page, "isolated"],
    [await plainPage(), "through a MessagePort"],
  ]) {
    const g = await glide(p, ["danger", 1, { over: 2 }]);
    check(!g.error && g.isolated === (where === "isolated"), `${where}: the page plays the glide${g.error ? `: ${g.error}` : ""}`);
    check(g.sha === RECORD, `${where}: set("danger", 1, { over: 2 }) before play() glides a step a block: the first 3 s are the record's bits, which the app's player gives (${g.sha?.slice(0, 12)}, the record ${RECORD?.slice(0, 12)})`);
    check(g.zero >= 0 && g.one >= 0 && g.value === 1, `${where}: it is neither the song at 0 (frame ${g.zero}) nor the song at 1 (frame ${g.one}), and its value is the one set`);
  }
  check(errors.length === 0, `no error on the pages or in their Workers${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} finally {
  await browser.close();
  await server.stop();
}

/** A page that isn't cross-origin isolated: it plays through a MessagePort (WEB-10). */
async function plainPage() {
  const plain = await browser.newPage();
  plain.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  plain.on("pageerror", (e) => errors.push(String(e)));
  plain.on("workercreated", (w) => w.on("console", (m) => m.type() === "error" && errors.push(`Worker: ${m.text()}`)));
  await plain.goto(`${server.url}/plain/`);
  return plain;
}

const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
