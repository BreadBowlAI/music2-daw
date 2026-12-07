// A song through a context at another rate than its own (the games note, section 4, track
// `web-ground`; WEB-17, RENDER-31). On a static server of its own (weblib.mjs), in headless Chrome
// (or Firefox or WebKit, the same file: the `firefox` and `webkit` kinds, track `web-browsers`),
// a page opens templates/starter (48 kHz) through @music2/web's `open`:
//   - with the page's own AudioContext at 44.1 kHz, the frames the Worker writes into the ring are
//     the app's resampler fed the song's live stream: their SHA-256 is e2e/resampled.sha256's, the
//     record the native test `the_web_resample_record_is_the_apps_44_1_khz_play` holds the app's
//     own 44.1 kHz play to; the engine's frames before the resampler are the render's, after the
//     song's latency (RENDER-33); on a cross-origin isolated page (a SharedArrayBuffer ring) and on
//     one that isn't (a MessagePort); and on an isolated page without the SharedArrayBuffer
//     constructor, as WebKitGTK's (a MessagePort, `isolated` false in its states; WEB-10);
//   - at the song's own rate nothing converts: the ring's frames are the engine's, bit for bit;
//   - the ring holds about the same time at any rate: 4,096 frames at 44.1 and 48 kHz, 8,192 at 96;
//   - play() with no context makes one at the device's own rate (44.1 kHz in all three here),
//     and plays: the `time` states say where the worklet is, in the song's seconds; and a set while
//     playing reaches the engine no more ahead of the worklet than the ring, one block and the
//     resampler's look-ahead, counted in that context's frames. It plays from a click on the page.
// Only captured frames and counts are judged, never how fast: a busy machine changes none.
//
//   node e2e/web-rate.mjs <root> <home> <m2 cli> <engine>     (the web kinds)
import fs from "node:fs";
import path from "node:path";
import { REPO, bundles, check, counts, newPage, open, serve } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const dir = bundles(CLI, path.join(ROOT, "web-rate"), ["templates/starter"]);
const RECORD = fs.readFileSync(path.join(REPO, "e2e/resampled.sha256"), "utf8").split(/\s+/)[0];
/** The record's length: 6 s at 44.1 kHz. */
const FRAMES = 6 * 44100;
/** The ring @music2/web plays through at `rate`, in its frames (WEB-17): about 85 ms, the power of
 * two nearest 4,096 at 48 kHz. */
const ringAt = (rate) => 2 ** Math.round(Math.log2((4096 * rate) / 48000));
/** The terms of how far ahead of the worklet the Worker may be (WEB-17), each in the context's
 * frames once scaled: the ring @music2/web plays through (ringAt); one block, which the
 * worklet may read between the page's look at its count and the set reaching the Worker; and, when
 * the rates differ, the resampler's look-ahead: the half of its taps past the frame it makes
 * (HALF in core/runtime/src/resample.rs, in the song's frames) and the rest of the engine block
 * (BLOCK, in the song's frames) it took them from. */
const BLOCK = 128;
const HALF = 16;
const server = await serve({ engine: ENGINE, bundles: dir });
const errors = [];
const { browser, page } = await open(server.url, errors);

/** On page `p`: the starter through the page's own context at `rate`, its first `frames` of the
 * ring and of the engine captured, and the SHA-256 of the ring's, planar f32 little-endian. With
 * `bare`, the page has no SharedArrayBuffer constructor while it opens and plays the song, as a
 * WebKitGTK page has none though it is cross-origin isolated (WEB-10). */
const resampled = (p, rate, frames, bare = false) =>
  p.evaluate(
    async (rate, frames, bare) => {
      const hex = async (b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map((x) => x.toString(16).padStart(2, "0")).join("");
      const bits = (a) => new Uint32Array(a.buffer, a.byteOffset, a.length);
      const SAB = globalThis.SharedArrayBuffer;
      if (bare) delete globalThis.SharedArrayBuffer;
      try {
        const { open } = await import("/js/index.mjs");
        const context = new AudioContext({ sampleRate: rate });
        await context.resume();
        const song = await open("/bundles/templates-starter/", { context });
        let play = null;
        song.on("state", (s) => (play ??= s.why === "play" ? s : null));
        const tap = song[Symbol.for("@music2/web tap")];
        if (typeof tap.captureOut !== "function") return { error: "the tap has no captureOut: nothing captures the ring's frames apart from the engine's" };
        const late = tap.latency;
        const songFrames = late + Math.ceil((frames * song.sampleRate) / rate);
        const out = tap.captureOut(frames);
        const engine = tap.capture(songFrames);
        await song.play();
        const [l, r, from] = await out;
        const [el, er, efrom] = await engine;
        song.stop();
        const [sl, sr] = await tap.stream({ from: 0, frames: songFrames - late });
        let engineDiffer = -1;
        for (let i = 0; i < songFrames - late && engineDiffer < 0; i++) if (bits(el)[late + i] !== bits(sl)[i] || bits(er)[late + i] !== bits(sr)[i]) engineDiffer = i;
        let same = -1;
        if (rate === song.sampleRate) for (let i = 0; i < frames && same < 0; i++) if (bits(l)[i] !== bits(el)[i] || bits(r)[i] !== bits(er)[i]) same = i;
        const both = new Float32Array(2 * frames);
        both.set(l, 0);
        both.set(r, frames);
        const sha = await hex(both.buffer);
        const peak = l.reduce((m, x) => Math.max(m, Math.abs(x)), 0);
        await song.close();
        await context.close();
        return { sha, from, efrom, late, engineDiffer, same, peak, rate: context.sampleRate, isolated: globalThis.crossOriginIsolated, ring: play?.isolated };
      } catch (e) {
        return { error: String(e?.message ?? e) };
      } finally {
        if (bare) globalThis.SharedArrayBuffer = SAB;
      }
    },
    rate,
    frames,
    bare,
  );

try {
  // WEB-17: a 44.1 kHz context, isolated (a SharedArrayBuffer ring) and not (a MessagePort). Each
  // page in front while it plays: Firefox hides a tab behind another, and a hidden page's song
  // pauses (WEB-19).
  for (const [where, made] of [["isolated", async () => page], ["not isolated", plainPage]]) {
    const p = await made();
    await p.bringToFront();
    const got = await resampled(p, 44100, FRAMES);
    if (got.error) {
      check(false, `${where}: the starter, a 48 kHz song, plays through a 44.1 kHz context: ${got.error}`);
      continue;
    }
    check(got.isolated === (where === "isolated") && got.rate === 44100, `${where}: the page's context runs at ${got.rate} Hz (isolated: ${got.isolated})`);
    check(
      got.from === 0 && got.efrom === 0 && got.engineDiffer === -1 && got.peak > 0.1,
      `${where}: the engine's frames, before the resampler, are the render's after the song's latency (${got.late} frames)${got.engineDiffer === -1 ? "" : `: frame ${got.engineDiffer} differs`}`,
    );
    check(got.sha === RECORD, `${where}: the ring's first ${FRAMES} frames at 44.1 kHz are the app's resampler fed the song's live stream: SHA-256 ${got.sha.slice(0, 16)}…, the record ${RECORD.slice(0, 16)}…`);
  }

  // WEB-10: cross-origin isolated, but no SharedArrayBuffer constructor (WebKitGTK as it ships):
  // a MessagePort, said so, the same frames.
  await page.bringToFront();
  const bare = await resampled(page, 44100, FRAMES, true);
  check(
    !bare.error && bare.isolated === true && bare.ring === false && bare.sha === RECORD,
    `a cross-origin isolated page without the SharedArrayBuffer constructor plays through a MessagePort and says so (isolated: ${bare.ring}), the record's frames${bare.error ? `: ${bare.error}` : bare.sha === RECORD ? "" : `: SHA-256 ${bare.sha?.slice(0, 16)}…`}`,
  );

  // At the song's own rate nothing converts.
  await page.bringToFront();
  const own = await resampled(page, 48000, 2 * 48000);
  check(!own.error && own.same === -1 && own.engineDiffer === -1, `at the song's own rate the ring's frames are the engine's, bit for bit${own.error ? `: ${own.error}` : own.same === -1 ? "" : `: frame ${own.same} differs`}`);

  // The ring's length at each rate: the page's contexts at 44.1, 48 and 96 kHz.
  const rings = await page.evaluate(async () => {
    const { open } = await import("/js/index.mjs");
    const out = {};
    for (const rate of [44100, 48000, 96000]) {
      const context = new AudioContext({ sampleRate: rate });
      await context.resume();
      const song = await open("/bundles/templates-starter/", { context });
      await song.play();
      out[rate] = song[Symbol.for("@music2/web tap")].ring;
      await song.close();
      await context.close();
    }
    return out;
  });
  check(
    [44100, 48000, 96000].every((r) => rings[r] === ringAt(r)),
    `the ring holds about the same time at any rate: ${Object.entries(rings).map(([r, n]) => `${n} frames at ${r} Hz (${((1000 * n) / r).toFixed(0)} ms)`).join(", ")}`,
  );

  // play() with no context: one at the device's rate, the song's time in the song's seconds, and a
  // set's lead over the worklet in that context's frames. It plays from a click on the page, as a
  // game's would: a script's own user activation is the browser's to give (Firefox's BiDi gives
  // none to a tab brought back to the front).
  await page.evaluate(async () => {
    const { open } = await import("/js/index.mjs");
    globalThis.song = await open("/bundles/templates-starter/");
    const go = document.createElement("button");
    go.id = "go";
    go.style.cssText = "position: fixed; inset: 0";
    go.onclick = () => (globalThis.played = globalThis.song.play().then(() => "", (e) => String(e?.message ?? e)));
    document.body.append(go);
    const tap = globalThis.song[Symbol.for("@music2/web tap")];
    globalThis.states = [];
    // Each state with the worklet's count of frames read as it came.
    globalThis.song.on("state", (s) => globalThis.states.push({ ...s, read: tap.state()?.read ?? null }));
  });
  await page.click("#go");
  const made = await page.evaluate(async () => {
    try {
      const device = new AudioContext();
      const rate = device.sampleRate;
      await device.close();
      const song = globalThis.song;
      const tap = song[Symbol.for("@music2/web tap")];
      const states = globalThis.states;
      const said = await globalThis.played;
      if (said) return { error: said };
      const until = async (f, ms) => {
        const t0 = performance.now();
        while (!f() && performance.now() - t0 < ms) await new Promise((r) => setTimeout(r, 10));
        return f();
      };
      await until(() => states.some((s) => s.why === "time" && s.seconds > 4), 20000);
      const time = states.filter((s) => s.why === "time" && s.read !== null).at(-1);
      const context = tap.context;
      const read = tap.state().read;
      song.set("song.ts#1/@db", -3);
      const { at } = await tap.lastSet;
      const result = { device: rate, rate: context.sampleRate, songRate: song.sampleRate, late: tap.latency, time, at, read, play: states.find((s) => s.why === "play") };
      await song.close();
      return result;
    } catch (e) {
      return { error: String(e?.message ?? e) };
    }
  });
  if (made.error) check(false, `play() with no context plays: ${made.error}`);
  else {
    check(made.rate === made.device, `play() makes its context at the device's own rate: ${made.rate} Hz, the device's ${made.device} Hz (the song's ${made.songRate})`);
    check(made.play?.playing === true && made.play.beat === 0, `it plays: ${JSON.stringify(made.play)}`);
    // Where the worklet is, in the song's seconds: its frames read at the context's rate, less the
    // song's latency. A state is told a moment before the page reads the count: at most 0.1 s.
    const heard = made.time && made.time.read / made.rate - made.late / made.songRate;
    const off = made.time ? heard - made.time.seconds : NaN;
    check(made.time && off >= -0.005 && off < 0.1, `the time states say the song's seconds where the worklet is: ${made.time?.seconds.toFixed(3)} s told, ${heard?.toFixed(3)} s read at ${made.rate} Hz (${off.toFixed(3)} s apart)`);
    // The set's block line, in the context's frames, against the worklet's count.
    const scale = made.rate / made.songRate;
    const atHere = made.at * scale;
    const ahead = atHere - made.read;
    const look = made.rate === made.songRate ? 0 : Math.ceil((HALF + BLOCK) * scale);
    const ring = ringAt(made.rate);
    const most = ring + BLOCK + look;
    check(
      ahead > 0 && ahead <= most,
      `measured: the set reached the engine ${ahead.toFixed(0)} of the context's frames ahead of what the worklet was playing (${((1000 * ahead) / made.rate).toFixed(1)} ms): at most the ring (${ring}), one block (${BLOCK}) and the resampler's look-ahead (${look}: ${HALF} + ${BLOCK} of the song's frames), ${most}`,
    );
  }
  check(errors.length === 0, `no error on the page or in its Worker${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} finally {
  await browser.close();
  await server.stop();
}

/** A page of the same server that isn't cross-origin isolated, its errors in `errors`. */
function plainPage() {
  return newPage(browser, `${server.url}/plain/`, errors);
}

const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
