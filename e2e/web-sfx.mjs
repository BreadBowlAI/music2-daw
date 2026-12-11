// A game's sound effects in a page (the games note, sections 1 and 2, track `game-sfx`; GAME-20 to
// GAME-25). On a static server of its own (cross-origin isolated), in headless Chrome with the
// browser's own autoplay rule, a page makes `gameAudio` of the sound bank fixture
// core/session/tests/fixtures/bank (jump, a coin with two takes and a hit, from std and music2's
// own packs), and:
//   - its sounds are the bank's tracks, each with its takes, baked by a second Worker as
//     stereo AudioBuffers at the song's rate; each take's frames are, bit for bit, what
//     `m2 bounce <song> <name> --from <the clip's start> --seconds <its length>` renders of a copy
//     of the song with that clip alone: the whole song, through its mixer (GAME-22);
//   - start() outside a click doesn't refuse: it waits, saying so once in the console, and a sound
//     effect played meanwhile starts no source; from a touchend the page dispatches itself (an
//     iPhone's held touch) it waits on; a click elsewhere on the page starts the context, and a
//     sound effect then plays; from a touchstart it waits for the same tap's end, the context
//     resumed in that event (track `iphone-start`); the music shares the context;
//   - play() starts an AudioBufferSourceNode during the call, with no time given: no queue of
//     music2's (GAME-24); pitch, volume and vary by a seeded mulberry32, exactly; the takes never
//     repeat; max holds, the oldest stopped;
//   - a sound `at` a moving object, and the listener `ears` on a moving camera, follow them each
//     animation frame, through an HRTF panner, their values set and never ramped (GAME-25);
//   - a second gameAudio of the same bank bakes nothing: each take from Cache Storage, the same
//     bits; with cache: false it bakes them all again (GAME-23);
//   - the game's volume (GAME-50): the music and the sound effects each through a gain of the
//     game's own, both through the master's; setVolume glides each by setTargetAtTime, never a
//     step; muted is the master at 0; a sound with its gain at 0 reaches no output; refusals;
//   - every refusal in words, the fix first; close() lets it all go.
// Only frames, calls and values are judged, never the clock (web-sfx-bake times the bake, nightly).
//
//   node e2e/web-sfx.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import puppeteer from "puppeteer-core";
import { real } from "./chrome.mjs";
import { REPO, bundles, check, counts } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const BANK = "core/session/tests/fixtures/bank";
const SONG = BANK.replaceAll("/", "-");
const dir = bundles(CLI, path.join(ROOT, "web-sfx"), [BANK]);
const RATE = 48000;
/** The fixture's tempo: 120 bpm, so a beat is half a second. */
const SECONDS_PER_BEAT = 0.5;
const TYPES = { ".mjs": "text/javascript", ".json": "application/json", ".wasm": "application/wasm" };
const isolated = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
const PAGE = '<!doctype html><title>m2 web-sfx</title><button id=go>go</button><div id=pad style="width:300px;height:200px;background:#ccc">pad</div><p id=away>away</p><p id=stick>stick</p>';
/** What the console says, once a page, when start() waits for the player's gesture (GAME-20). */
const WAITS = "music2: to start sound at once, call audio.start() from a click, a key press or the end of a quick tap. This one waits for the player's next tap, click or key press: browsers start sound only then.";

const server = http.createServer((req, res) => {
  const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
  if (url.split("/").includes("..")) return res.writeHead(400).end();
  if (url === "/") return res.writeHead(200, { ...isolated, "Content-Type": "text/html" }).end(PAGE);
  let file = null;
  if (url === "/js/engine.wasm") file = ENGINE;
  else if (url.startsWith("/js/")) file = path.join(REPO, "core/web/js", url.slice(4));
  else if (url.startsWith("/bundles/")) file = path.join(dir, url.slice(9));
  if (!file || !fs.existsSync(file) || !fs.statSync(file).isFile()) return res.writeHead(404, isolated).end();
  const body = fs.readFileSync(file);
  res.writeHead(200, { ...isolated, "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;

const errors = [];
const browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--autoplay-policy=user-gesture-required"] });
const p = await browser.newPage();
p.on("console", (m) => m.type() === "error" && errors.push(m.text()));
p.on("pageerror", (e) => errors.push(String(e)));
p.on("workercreated", (w) => w.on("console", (m) => m.type() === "error" && errors.push(`Worker: ${m.text()}`)));
await p.setViewport({ width: 800, height: 600, hasTouch: true });
await p.goto(`${base}/`);
const cdp = await p.createCDPSession();
/** `f(...args)` run in the page, with no user activation, as a script of the page's own runs. */
async function ev(f, ...args) {
  const expression = `(${f.toString()})(...${JSON.stringify(args)})`;
  const r = await cdp.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: false });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
}

/** mulberry32, as GAME-24 names it: what a seeded gameAudio draws. */
function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The interleaved f32 frames of a 32-bit float stereo WAV (what m2 bounce writes), as bytes. */
function floatWav(file) {
  const b = fs.readFileSync(file);
  let at = 12;
  let fmt = null;
  while (at + 8 <= b.length) {
    const tag = b.toString("latin1", at, at + 4);
    const size = b.readUInt32LE(at + 4);
    if (tag === "fmt ") fmt = { format: b.readUInt16LE(at + 8), channels: b.readUInt16LE(at + 10), rate: b.readUInt32LE(at + 12), bits: b.readUInt16LE(at + 22) };
    if (tag === "data") return { fmt, data: b.subarray(at + 8, at + 8 + size) };
    at += 8 + size + (size & 1);
  }
  throw new Error(`${file} has no data`);
}

/** `m2 bounce` of take `t` alone: a copy of the bank whose lanes hold that clip and no other, the
 * whole song bounced from the clip's start for `frames` frames. Its interleaved f32 bytes. */
function bounced(t, frames, n) {
  const home = path.join(ROOT, "web-sfx", "bounce-home");
  const song = path.join(ROOT, "web-sfx", `bounce-${n}`);
  if (fs.existsSync(home)) execFileSync("chmod", ["-R", "u+w", home]);
  fs.rmSync(song, { recursive: true, force: true });
  fs.mkdirSync(home, { recursive: true });
  fs.cpSync(path.join(REPO, BANK), song, { recursive: true });
  for (const track of fs.readdirSync(path.join(song, "data"))) {
    const folder = path.join(song, "data", track);
    if (!fs.statSync(folder).isDirectory()) continue;
    for (const lane of fs.readdirSync(folder)) {
      const file = path.join(folder, lane);
      const json = JSON.parse(fs.readFileSync(file, "utf8"));
      json.clips = json.clips.filter((c) => track === t.track && lane === `${t.lane}.json` && c.id === t.clip);
      fs.writeFileSync(file, `${JSON.stringify(json, null, 2)}\n`);
    }
  }
  const env = { ...process.env, HOME: home, M2_AUDIO: "none", M2_MIDI: "none", M2_REGISTRY: "none", M2_STD: path.join(REPO, "std"), M2_PACKS: path.join(REPO, "packs") };
  const from = String(t.start * SECONDS_PER_BEAT);
  const seconds = String(frames / RATE);
  execFileSync(CLI, ["bounce", song, "take", "--from", from, "--seconds", seconds], { env, stdio: ["ignore", "ignore", "inherit"] });
  execFileSync("chmod", ["-R", "u+w", home]);
  const { fmt, data } = floatWav(path.join(song, "assets", "take.wav"));
  return { fmt, data };
}

try {
  await ev(() => {
    globalThis.until = async (f, ms = 5000) => {
      const t0 = performance.now();
      for (;;) {
        const got = f();
        if (got) return got;
        if (performance.now() - t0 > ms) return null;
        await new Promise((r) => setTimeout(r, 10));
      }
    };
    // `s` seconds of `context`'s own time, which needn't keep the wall clock's pace (WEB-21).
    globalThis.later = (context, s) => {
      const end = context.currentTime + s;
      return globalThis.until(() => context.currentTime >= end, 30000);
    };
    globalThis.tap = (a) => a[Symbol.for("@music2/web tap")];
    globalThis.said = (f) => {
      try {
        f();
        return "no refusal";
      } catch (e) {
        return String(e?.message ?? e);
      }
    };
    globalThis.rejected = (p) =>
      p.then(
        () => "no refusal",
        (e) => String(e?.message ?? e),
      );
    // A promise's answer within `ms`, else "still waiting".
    globalThis.within = (p, ms) => Promise.race([p, new Promise((r) => setTimeout(() => r("still waiting"), ms))]);
    // What the page says with console.warn, as it says it (GAME-20's words once a page).
    globalThis.warned = [];
    const warn = console.warn;
    console.warn = (...args) => {
      globalThis.warned.push(args.map(String).join(" "));
      return warn.apply(console, args);
    };
    globalThis.frames = (n = 2) => new Promise((r) => {
      const step = (k) => (k === 0 ? r() : requestAnimationFrame(() => step(k - 1)));
      step(n);
    });
    /** Each take's bits: the AudioBuffer's channels interleaved as a WAV holds them, in base64. */
    globalThis.bits = (buffer) => {
      const [l, r] = [buffer.getChannelData(0), buffer.getChannelData(1)];
      const both = new Float32Array(2 * buffer.length);
      for (let i = 0; i < buffer.length; i++) [both[2 * i], both[2 * i + 1]] = [l[i], r[i]];
      const b = new Uint8Array(both.buffer);
      let s = "";
      for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
      return btoa(s);
    };
    // What the page's sources, params and panners are asked: GAME-24's start, GAME-25's values.
    globalThis.calls = { start: [], stop: [], ramps: [], connect: [], resume: [] };
    // WEB-10: the event each resume() of a context is called in (null outside one).
    const resume = AudioContext.prototype.resume;
    AudioContext.prototype.resume = function (...args) {
      globalThis.calls.resume.push(globalThis.event?.type ?? null);
      return resume.apply(this, args);
    };
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      globalThis.calls.start.push({ source: this, args, now: this.context.currentTime, during: globalThis.playing === true });
      return start.apply(this, args);
    };
    const stop = AudioScheduledSourceNode.prototype.stop;
    AudioScheduledSourceNode.prototype.stop = function (...args) {
      globalThis.calls.stop.push({ source: this, args, now: this.context.currentTime });
      return stop.apply(this, args);
    };
    for (const name of ["setValueAtTime", "linearRampToValueAtTime", "exponentialRampToValueAtTime", "setTargetAtTime", "setValueCurveAtTime"]) {
      const f = AudioParam.prototype[name];
      AudioParam.prototype[name] = function (...args) {
        // Every context of the suite is the first gameAudio's.
        globalThis.calls.ramps.push({ param: this, name, args, now: globalThis.audio?.context.currentTime });
        return f.apply(this, args);
      };
    }
    // GAME-50: where each node's sound goes.
    const connect = AudioNode.prototype.connect;
    AudioNode.prototype.connect = function (to, ...more) {
      globalThis.calls.connect.push({ from: this, to });
      return connect.call(this, to, ...more);
    };
  });

  // GAME-20, GAME-21, GAME-22: the bank, opened with no gesture, its takes baked.
  const opened = await ev(async (song) => {
    try {
      const { gameAudio } = await import("/js/index.mjs");
      const a = await gameAudio({ sounds: `/bundles/${song}/`, seed: 7 });
      globalThis.audio = a;
      const takes = {};
      for (const name of a.sounds) {
        takes[name] = globalThis.tap(a).takes(name).map((t) => ({
          track: t.track,
          lane: t.lane,
          clip: t.clip,
          start: t.start,
          frames: t.buffer.length,
          rate: t.buffer.sampleRate,
          channels: t.buffer.numberOfChannels,
          bits: globalThis.bits(t.buffer),
        }));
      }
      return { sounds: a.sounds, music: a.music, takes, bake: globalThis.tap(a).bake, state: a.context.state, rate: a.context.sampleRate };
    } catch (e) {
      return { error: String(e?.message ?? e) };
    }
  }, SONG);
  check(!opened.error && JSON.stringify(opened.sounds) === '["coin","hit","jump"]' && opened.music === null, `the bank's sounds are its tracks, and there's no music: ${opened.error ?? JSON.stringify({ sounds: opened.sounds, music: opened.music })}`);
  const all = Object.values(opened.takes ?? {}).flat();
  check(
    JSON.stringify(Object.fromEntries(Object.entries(opened.takes ?? {}).map(([k, v]) => [k, v.map((t) => t.clip)]))) === '{"coin":["coin0001","coin0002"],"hit":["hit00001"],"jump":["jump0001"]}' &&
      all.every((t) => t.rate === RATE && t.channels === 2 && t.frames > 0 && t.frames % 128 === 0),
    `each clip is a take, baked as a stereo AudioBuffer at the song's rate, in whole blocks: ${JSON.stringify(all.map(({ track, clip, frames, rate }) => ({ track, clip, frames, rate })))}`,
  );
  check(opened.bake?.baked === 4 && opened.bake?.kept === 0, `a second Worker baked all 4 takes, none from the cache yet: ${JSON.stringify(opened.bake)}`);
  // GAME-22: each take is m2 bounce's render of the whole song with its clip alone, bit for bit.
  all.forEach((t, n) => {
    const { fmt, data } = bounced(t, t.frames, n);
    const page = Buffer.from(t.bits, "base64");
    // IEEE float (3), or the extensible form of it (0xfffe), as hound writes 32-bit float.
    const same = [3, 0xfffe].includes(fmt.format) && fmt.bits === 32 && fmt.channels === 2 && fmt.rate === RATE && Buffer.compare(page, data) === 0;
    const sha = (b) => crypto.createHash("sha256").update(b).digest("hex").slice(0, 12);
    check(same, `${t.track}'s take ${t.clip} (${t.frames} frames) is, bit for bit, m2 bounce --from ${t.start * SECONDS_PER_BEAT} of the whole song with that clip alone, through its mixer (${sha(page)}, m2 bounce's ${sha(data)}, ${data.length / 8} frames)`);
  });

  // GAME-20: start() outside a gesture doesn't refuse: it waits for the player's next one, and a
  // sound effect meanwhile is dropped. Suspended, as a browser that applies its autoplay rule makes
  // a context before a click (headless Chrome starts it running, and resumes one from a script).
  const before = await ev(async () => {
    await globalThis.audio.context.suspend();
    return { play: globalThis.said(() => globalThis.audio.play("jump")), state: globalThis.audio.context.state };
  });
  const outside = await ev(async () => {
    const a = globalThis.audio;
    globalThis.calls.resume.length = 0;
    globalThis.waits = [globalThis.rejected(a.start())];
    const said = await globalThis.within(globalThis.waits[0], 500);
    // A sound effect while start() waits: now or never.
    const n = globalThis.calls.start.length;
    let played = null;
    const refusal = globalThis.said(() => (played = a.play("jump")));
    const sources = globalThis.calls.start.length - n;
    // An iPhone's held touch, whose end it doesn't count: a touchend the page dispatches itself.
    const stick = document.querySelector("#stick");
    stick.addEventListener("touchend", () => globalThis.waits.push(globalThis.rejected(a.start())), { once: true });
    stick.dispatchEvent(new TouchEvent("touchend", { bubbles: true, cancelable: true }));
    const held = await globalThis.within(globalThis.waits[1] ?? Promise.resolve("not called"), 500);
    return { said, held, state: a.context.state, sources, refusal, played: typeof played?.stop, resumes: [...globalThis.calls.resume], warned: [...globalThis.warned] };
  });
  check(
    before.play === "Call audio.start() first, from a click, a key press or a tap's end: browsers start sound only then." && outside.said === "still waiting" && outside.state === "suspended",
    `before start(), play() is refused in words ("${before.play}"); start() with no gesture doesn't refuse: it waits ("${outside.said}" after 0.5 s), the context ${outside.state}`,
  );
  check(outside.refusal === "no refusal" && outside.sources === 0 && outside.played === "function", `a sound effect played while start() waits starts no source (${outside.sources}; ${outside.refusal}): now or never`);
  check(outside.warned.length === 1 && outside.warned[0] === WAITS, `the console says so, in words: ${JSON.stringify(outside.warned)}`);
  check(
    outside.held === "still waiting" && outside.resumes.length === 0,
    `start() from a touchend the browser doesn't count (the page's own, as an iPhone's held touch) waits on: "${outside.held}", no resume() asked (${JSON.stringify(outside.resumes)})`,
  );
  await p.click("#away");
  const woke = await ev(async () => {
    const a = globalThis.audio;
    const said = await Promise.all(globalThis.waits.map((x) => globalThis.within(x, 5000)));
    const n = globalThis.calls.start.length;
    const refusal = globalThis.said(() => a.play("jump"));
    return { said, state: a.context.state, sources: globalThis.calls.start.length - n, refusal, resumes: [...globalThis.calls.resume] };
  });
  check(
    woke.said.length === 2 && woke.said.every((x) => x === "no refusal") && woke.state === "running" && woke.resumes.includes("click") && woke.refusal === "no refusal" && woke.sources === 1,
    `a click elsewhere on the page starts it, the context resumed in the click (${JSON.stringify(woke.resumes)}): both start() calls resolve (${JSON.stringify(woke.said)}), the context ${woke.state}, and a sound effect then plays (${woke.sources} source; ${woke.refusal})`,
  );

  // A touch's start waits too, and the same tap's end starts it; from a click start() resolves.
  // The context suspended again, as an interruption would leave it.
  await ev(async () => {
    await globalThis.audio.context.suspend();
    globalThis.calls.resume.length = 0;
    globalThis.started = [];
    const pad = document.querySelector("#pad");
    pad.addEventListener("touchstart", () => {
      const t = { done: null };
      t.said = globalThis.rejected(globalThis.audio.start()).then((x) => {
        t.done = performance.now();
        return x;
      });
      globalThis.started.push(t);
    });
    pad.addEventListener("touchend", () => (globalThis.tapEnded = performance.now()));
    document.querySelector("#go").onclick = () => globalThis.started.push({ said: globalThis.rejected(globalThis.audio.start()) });
  });
  await p.touchscreen.tap(150, 120);
  await p.click("#go");
  const started = await ev(async () => {
    await globalThis.until(() => globalThis.started.length === 2);
    const said = await Promise.all(globalThis.started.map((t) => globalThis.within(t.said, 5000)));
    return { said, done: globalThis.started[0].done, ended: globalThis.tapEnded, resumes: [...globalThis.calls.resume], state: globalThis.audio.context.state, warned: globalThis.warned.length };
  });
  check(
    started.said[0] === "no refusal" && started.done >= started.ended && started.resumes[0] === "touchend" && started.said[1] === "no refusal" && started.state === "running",
    `start() from a touchstart waits, and resolves once the same tap's end has come (${started.done === null ? "never" : `${Math.round(started.done - started.ended)} ms after it`}), the context resumed in it (${JSON.stringify(started.resumes)}); from a click it resolves, the context ${started.state}: ${JSON.stringify(started.said)}`,
  );
  check(started.warned === 1, `the console said it once a page: the touch's start that waited said nothing more (${started.warned} in all)`);

  // GAME-24: play() starts its source during the call, with no time given; pitch and volume.
  const now = await ev(() => {
    const a = globalThis.audio;
    globalThis.calls.start.length = 0;
    globalThis.playing = true;
    const played = a.play("jump", { pitch: 12, volume: 0.5 });
    globalThis.playing = false;
    const [c] = globalThis.calls.start;
    const v = globalThis.tap(a).playing("jump").at(-1);
    return {
      calls: globalThis.calls.start.length,
      args: c?.args.length,
      during: c?.during,
      same: c?.source === v?.source,
      rate: v?.source.playbackRate.value,
      gain: v?.amp.gain.value,
      stop: typeof played.stop,
    };
  });
  check(now.calls === 1 && now.args === 0 && now.during && now.same && now.stop === "function", `play() starts its AudioBufferSourceNode during the call, with no time: the browser's next block, no queue of music2's (${JSON.stringify(now)})`);
  check(now.rate === 2 && now.gain === 0.5, `pitch 12 is twice the speed, volume 0.5 its gain: ${now.rate}, ${now.gain}`);

  // GAME-24: the takes never repeat, as the seeded generator draws them; vary, exactly.
  const drawn = await ev(async (song) => {
    const { gameAudio } = await import("/js/index.mjs");
    const run = async () => {
      const a = await gameAudio({ sounds: `/bundles/${song}/`, seed: 7, context: globalThis.audio.context });
      // A gesture is on from the click above, and the context runs: start() needs none then.
      await a.start();
      const coins = [];
      for (let i = 0; i < 12; i++) {
        a.play("coin");
        coins.push(globalThis.tap(a).playing("coin").at(-1).take);
      }
      const varied = [];
      for (let i = 0; i < 3; i++) {
        a.play("jump", { vary: 0.1 });
        const v = globalThis.tap(a).playing("jump").at(-1);
        varied.push([v.source.playbackRate.value, v.amp.gain.value]);
      }
      await a.close();
      return { coins, varied };
    };
    return [await run(), await run()];
  }, SONG);
  const r = mulberry32(7);
  const want = [];
  for (let i = 0, last; i < 12; i++) {
    let k;
    if (last === undefined) k = Math.floor(r() * 2);
    else {
      k = Math.floor(r() * 1);
      if (k >= last) k++;
    }
    want.push((last = k));
  }
  const wantVaried = [0, 1, 2].map(() => [Math.fround(1 + 0.1 * (2 * r() - 1)), Math.fround(1 + 0.1 * (2 * r() - 1))]);
  const coins = drawn[0].coins;
  check(
    coins.every((k, i) => i === 0 || k !== coins[i - 1]) && new Set(coins).size === 2 && JSON.stringify(coins) === JSON.stringify(want),
    `the coin's takes never repeat, both play, as mulberry32 seeded 7 draws them: ${JSON.stringify(coins)} (drawn ${JSON.stringify(want)})`,
  );
  check(
    JSON.stringify(drawn[0].varied) === JSON.stringify(wantVaried) && JSON.stringify(drawn[1]) === JSON.stringify(drawn[0]),
    `vary 0.1 moves each play's speed and gain by the generator's next numbers, the same each run of one seed: ${JSON.stringify(drawn[0].varied)}`,
  );

  // GAME-24: max holds; one more stops the oldest: at once while nothing of it is heard (the
  // context's time still its start's), else faded out over 5 ms.
  const held = await ev(async () => {
    const a = globalThis.audio;
    globalThis.calls.stop.length = 0;
    const sources = [];
    const most = [];
    for (let i = 0; i < 12; i++) {
      a.play("hit", { max: 3 });
      const list = globalThis.tap(a).playing("hit");
      sources.push(list.at(-1).source);
      most.push(list.length);
    }
    const began = (x) => globalThis.calls.start.find((s) => s.source === x).now;
    const unheard = (s) => s.now <= began(s.source);
    // At once: at the time stop() read, or before. Faded: at the next 5 ms, from the time play()
    // read: at most a block before the stop's own reading.
    const once = (s) => s.args.length === 1 && s.args[0] <= s.now;
    const fade = (s) => s.args.length === 1 && Math.abs(s.args[0] - s.now - 0.005) <= 128 / a.context.sampleRate;
    const stops = globalThis.calls.stop.filter((s) => sources.includes(s.source));
    const right = stops.every((s) => (unheard(s) ? once(s) : fade(s)));
    const left = globalThis.tap(a).playing("hit").map((v) => sources.indexOf(v.source));
    // Heard: once the context's time has moved, one more play stops the oldest left, faded.
    await globalThis.later(a.context, 0.01);
    const n = globalThis.calls.stop.length;
    a.play("hit", { max: 3 });
    const heard = globalThis.calls.stop.slice(n).filter((s) => sources.includes(s.source));
    return {
      most: Math.max(...most),
      stopped: stops.map((s) => sources.indexOf(s.source)),
      right,
      unheard: stops.filter(unheard).length,
      left,
      heard: heard.map((s) => ({ copy: sources.indexOf(s.source), fade: fade(s) })),
    };
  });
  check(
    held.most === 3 && JSON.stringify(held.stopped) === "[0,1,2,3,4,5,6,7,8]" && held.right && JSON.stringify(held.left) === "[9,10,11]" && JSON.stringify(held.heard) === '[{"copy":9,"fade":true}]',
    `max 3 holds: 12 plays of the hit in one go stop the oldest 9, in order, each at once while nothing of it is heard (${held.unheard} of them), else faded over 5 ms; the newest 3 play; once heard, the oldest left fades over 5 ms (${JSON.stringify(held)})`,
  );

  // GAME-25: a sound at a moving object, and the listener on a moving camera, followed each
  // animation frame through an HRTF panner, their values set and never ramped.
  const moved = await ev(async () => {
    const a = globalThis.audio;
    // As three.js's Object3D does it: getWorldPosition fills the target from matrixWorld.
    const mesh = {
      matrixWorld: { elements: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 2, 3, 1] },
      getWorldPosition(target) {
        return target.setFromMatrixPosition(this.matrixWorld);
      },
    };
    const point = { x: -4, y: 0, z: 0 };
    const camera = { matrixWorld: { elements: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 2, 10, 1] } };
    globalThis.calls.ramps.length = 0;
    a.ears(camera);
    a.play("coin", { at: mesh, max: 8 });
    a.play("hit", { at: point, max: 8 });
    const [coin, hit] = [globalThis.tap(a).playing("coin").at(-1), globalThis.tap(a).playing("hit").at(-1)];
    const at = (n) => [n.positionX.value, n.positionY.value, n.positionZ.value];
    const l = a.context.listener;
    const first = { coin: at(coin.panner), hit: at(hit.panner), ears: [...at(l), l.forwardX.value, l.forwardY.value, l.forwardZ.value], model: coin.panner.panningModel };
    // They move; the camera turns to look along -X (its Z axis now +X).
    mesh.matrixWorld.elements.splice(12, 3, 5, 6, 7);
    Object.assign(point, { x: 0, y: 0, z: -9 });
    camera.matrixWorld.elements = [0, 0, -1, 0, 0, 1, 0, 0, 1, 0, 0, 0, 3, 2, 1, 1];
    await globalThis.frames(3);
    const then = { coin: at(coin.panner), hit: at(hit.panner), ears: [...at(l), l.forwardX.value, l.forwardY.value, l.forwardZ.value, l.upX.value, l.upY.value, l.upZ.value] };
    const params = [coin.panner, hit.panner].flatMap((n) => [n.positionX, n.positionY, n.positionZ]).concat([l.positionX, l.positionY, l.positionZ, l.forwardX, l.forwardY, l.forwardZ, l.upX, l.upY, l.upZ]);
    const ramped = globalThis.calls.ramps.filter((c) => params.includes(c.param)).length;
    a.ears(null);
    return { first, then, ramped };
  });
  check(
    moved.first.model === "HRTF" && JSON.stringify(moved.first.coin) === "[1,2,3]" && JSON.stringify(moved.first.hit) === "[-4,0,0]" && JSON.stringify(moved.first.ears) === "[0,2,10,0,0,-1]",
    `a sound at a mesh and at a point starts there, through an HRTF panner; the listener where the camera is, facing its -Z: ${JSON.stringify(moved.first)}`,
  );
  check(
    JSON.stringify(moved.then.coin) === "[5,6,7]" && JSON.stringify(moved.then.hit) === "[0,0,-9]" && JSON.stringify(moved.then.ears) === "[3,2,1,-1,0,0,0,1,0]" && moved.ramped === 0,
    `each animation frame they follow: the sounds where their things moved, the listener turned with the camera; no value ramped (${JSON.stringify(moved)})`,
  );

  // GAME-42: how a sound in 3D gets quieter with distance, its panner's four values: Web Audio's
  // own, inverse from 10 units unless gameAudio or play says another; play's over gameAudio's.
  const far = await ev(async (song) => {
    const { gameAudio } = await import("/js/index.mjs");
    const a = globalThis.audio;
    const at = { x: 0, y: 0, z: -5 };
    const values = (g, name) => {
      const n = globalThis.tap(g).playing(name).at(-1).panner;
      return [n.distanceModel, n.refDistance, n.rolloffFactor, n.maxDistance];
    };
    a.play("coin", { at });
    const plain = values(a, "coin");
    a.play("coin", { at, distanceModel: "exponential", refDistance: 3, rolloffFactor: 2, maxDistance: 50 });
    const own = values(a, "coin");
    const b = await gameAudio({ sounds: `/bundles/${song}/`, context: a.context, distanceModel: "linear", refDistance: 14, rolloffFactor: 0.5, maxDistance: 60 });
    await b.start();
    b.play("hit", { at });
    const game = values(b, "hit");
    b.play("hit", { at, refDistance: 20 });
    const over = values(b, "hit");
    await b.close();
    return { plain, own, game, over };
  }, SONG);
  check(JSON.stringify(far.plain) === '["inverse",10,1,10000]', `a sound in 3D is inverse from 10 units unless told: ${JSON.stringify(far.plain)}`);
  check(JSON.stringify(far.own) === '["exponential",3,2,50]', `play() sets its own panner's distance, in Web Audio's words: ${JSON.stringify(far.own)}`);
  check(
    JSON.stringify(far.game) === '["linear",14,0.5,60]' && JSON.stringify(far.over) === '["linear",20,0.5,60]',
    `gameAudio's are every sound's, and play's go over them: ${JSON.stringify([far.game, far.over])}`,
  );

  // GAME-23: a second open of the bank bakes nothing; cache: false bakes them all again.
  const again = await ev(async (song) => {
    const { gameAudio } = await import("/js/index.mjs");
    const kept = await gameAudio({ sounds: `/bundles/${song}/`, context: globalThis.audio.context });
    const fresh = await gameAudio({ sounds: `/bundles/${song}/`, context: globalThis.audio.context, cache: false });
    const same = (b) => b.sounds.every((n) => globalThis.tap(b).takes(n).every((t, i) => globalThis.bits(t.buffer) === globalThis.bits(globalThis.tap(globalThis.audio).takes(n)[i].buffer)));
    const out = { kept: globalThis.tap(kept).bake, fresh: globalThis.tap(fresh).bake, sameKept: same(kept), sameFresh: same(fresh) };
    await kept.close();
    await fresh.close();
    return out;
  }, SONG);
  check(again.kept.baked === 0 && again.kept.kept === 4 && again.sameKept, `a second gameAudio of the bank bakes nothing: its 4 takes come from Cache Storage, the same bits (${JSON.stringify(again.kept)})`);
  check(again.fresh.baked === 4 && again.fresh.kept === 0 && again.sameFresh, `with cache: false it bakes all 4 again, the same bits (${JSON.stringify(again.fresh)})`);

  // GAME-20: the music on the shared context.
  const shared = await ev(async (song) => {
    const { gameAudio } = await import("/js/index.mjs");
    const a = await gameAudio({ music: `/bundles/${song}/`, sounds: `/bundles/${song}/`, context: globalThis.audio.context });
    await a.start();
    await a.music.play();
    const out = { name: a.music.name, same: globalThis.tap(a.music).context === a.context, given: a.context === globalThis.audio.context };
    await a.close();
    return out;
  }, SONG);
  check(shared.name === "bank" && shared.same && shared.given, `music is the Song open gives, playing on the game's one context: ${JSON.stringify(shared)}`);

  // GAME-50: the game's volume. Every sound goes through the game's own gains: the music's node
  // through the music's, each sound effect through the sound effects', both through the master's,
  // to the output (each connection watched); a change moves a gain by setTargetAtTime, from the
  // context's time then, 20 ms, never in a step; muted is the master at 0.
  const volume = await ev(async (song) => {
    const { gameAudio } = await import("/js/index.mjs");
    const ctx = globalThis.audio.context;
    const from = globalThis.calls.connect.length;
    const a = await gameAudio({ music: `/bundles/${song}/`, sounds: `/bundles/${song}/`, context: ctx });
    const first = a.volume;
    a.setVolume({ music: 0.5 }); // before start() too
    await a.start();
    await a.music.play();
    a.play("jump");
    const g = globalThis.tap(a).gains;
    const node = globalThis.tap(a.music).node;
    const amp = globalThis.tap(a).playing("jump").at(-1).amp;
    const edges = globalThis.calls.connect.slice(from);
    const name = (n) => (n === g.master ? "master" : n === g.music ? "music" : n === g.sounds ? "sounds" : n === ctx.destination ? "output" : "another");
    const to = (x) => edges.filter((e) => e.from === x).map((e) => name(e.to));
    const wiring = { music: to(node), sound: to(amp), gains: { music: to(g.music), sounds: to(g.sounds), master: to(g.master) } };
    const gains = [g.master.gain, g.music.gain, g.sounds.gain];
    globalThis.calls.ramps.length = 0;
    const before = g.master.gain.value;
    a.setVolume({ master: 0.25, sounds: 0.8 });
    const after = g.master.gain.value;
    const asked = globalThis.calls.ramps.filter((c) => gains.includes(c.param)).map((c) => ({ gain: ["master", "music", "sounds"][gains.indexOf(c.param)], name: c.name, value: c.args[0], from: c.args[1] - c.now, constant: c.args[2] }));
    await new Promise((r) => setTimeout(r, 400));
    const settled = gains.map((p) => p.value);
    const frozen = Object.isFrozen(a.volume);
    a.setVolume({ muted: true });
    await new Promise((r) => setTimeout(r, 400));
    const muted = { volume: a.volume, master: g.master.gain.value };
    a.setVolume({ muted: false });
    await new Promise((r) => setTimeout(r, 400));
    const back = g.master.gain.value;
    await a.close();
    return { first, wiring, before, after, asked, settled, frozen, muted, back };
  }, SONG);
  check(
    JSON.stringify(volume.first) === '{"master":1,"music":1,"sounds":1,"muted":false}' &&
      JSON.stringify(volume.wiring) === '{"music":["music"],"sound":["sounds"],"gains":{"music":["master"],"sounds":["master"],"master":["output"]}}',
    `the music goes through the music's gain, a sound effect through the sound effects', both through the master's to the output: ${JSON.stringify(volume.wiring)}; at first ${JSON.stringify(volume.first)}`,
  );
  const glide = (c, gain, value) => c?.gain === gain && c.name === "setTargetAtTime" && Math.abs(c.value - value) < 1e-6 && Math.abs(c.from) <= 128 / RATE && c.constant === 0.02;
  check(
    volume.asked.length === 2 && glide(volume.asked[0], "master", 0.25) && glide(volume.asked[1], "sounds", 0.8) && volume.after === volume.before &&
      [0.25, 0.5, 0.8].every((v, i) => Math.abs(volume.settled[i] - v) < 1e-3) && volume.frozen,
    `setVolume moves each gain it names by setTargetAtTime, from now, 20 ms, never in a step, and there it settles (${JSON.stringify(volume.asked)}; ${volume.before} then ${volume.after} in the same task; settled ${JSON.stringify(volume.settled)})`,
  );
  check(
    volume.muted.volume.muted === true && volume.muted.volume.master === 0.25 && volume.muted.master < 1e-4 && Math.abs(volume.back - 0.25) < 1e-3,
    `muted is the master at 0, its own volume kept; unmuted it goes back (${JSON.stringify(volume.muted)}, then ${volume.back})`,
  );
  // What reaches the output: a sound effect with the sound effects at 0, or muted, isn't heard
  // there, though it plays; at 1 it is.
  const reach = await ev(async (song) => {
    const { gameAudio } = await import("/js/index.mjs");
    const ctx = globalThis.audio.context;
    const a = await gameAudio({ sounds: `/bundles/${song}/`, context: ctx });
    await a.start();
    const out = new AnalyserNode(ctx, { fftSize: 32768 });
    globalThis.tap(a).gains.master.connect(out);
    const peak = (an) => {
      const x = new Float32Array(an.fftSize);
      an.getFloatTimeDomainData(x);
      let m = 0;
      for (const v of x) m = Math.max(m, Math.abs(v));
      return m;
    };
    const once = async (v) => {
      a.setVolume(v);
      await new Promise((r) => setTimeout(r, 400));
      a.play("jump");
      const own = new AnalyserNode(ctx, { fftSize: 32768 });
      globalThis.tap(a).playing("jump").at(-1).amp.connect(own);
      await new Promise((r) => setTimeout(r, 500));
      return { own: peak(own), out: peak(out) };
    };
    const quiet = await once({ sounds: 0 });
    const loud = await once({ sounds: 1 });
    const muted = await once({ muted: true });
    await a.close();
    return { quiet, loud, muted };
  }, SONG);
  check(
    reach.quiet.own > 0.01 && reach.quiet.out < 1e-4 && reach.loud.out > 0.01 && reach.muted.own > 0.01 && reach.muted.out < 1e-4,
    `a jump plays, and reaches the output only with the sound effects up and not muted (peaks ${JSON.stringify(reach)})`,
  );
  const volumeRefused = await ev(async (song) => {
    const { gameAudio } = await import("/js/index.mjs");
    const a = await gameAudio({ sounds: `/bundles/${song}/`, context: globalThis.audio.context });
    const out = {
      object: globalThis.said(() => a.setVolume(0.5)),
      key: globalThis.said(() => a.setVolume({ musik: 1 })),
      range: globalThis.said(() => a.setVolume({ master: 0.5, music: 2 })),
      muted: globalThis.said(() => a.setVolume({ muted: 1 })),
      kept: a.volume,
    };
    await a.close();
    out.closed = globalThis.said(() => a.setVolume({ music: 1 }));
    return out;
  }, SONG);
  check(
    volumeRefused.object === "setVolume takes { master, music, sounds, muted }: not 0.5." &&
      volumeRefused.key === "setVolume takes master, music, sounds and muted, not musik." &&
      volumeRefused.range === "music takes a number from 0 to 1: not 2." &&
      volumeRefused.muted === "muted takes true or false: not 1." &&
      volumeRefused.closed === "This game's audio is closed." &&
      JSON.stringify(volumeRefused.kept) === '{"master":1,"music":1,"sounds":1,"muted":false}',
    `setVolume refuses in words, the fix first, and a refused call changes nothing: ${JSON.stringify(volumeRefused)}`,
  );

  // Every refusal in words, the fix first.
  const refused = await ev(async (song) => {
    const { gameAudio } = await import("/js/index.mjs");
    const a = globalThis.audio;
    const music = await gameAudio({ music: `/bundles/${song}/`, context: a.context });
    await music.start();
    const out = {
      name: globalThis.said(() => a.play("jmp")),
      option: globalThis.said(() => a.play("jump", { volum: 1 })),
      volume: globalThis.said(() => a.play("jump", { volume: 2 })),
      vary: globalThis.said(() => a.play("jump", { vary: -1 })),
      pitch: globalThis.said(() => a.play("jump", { pitch: "up" })),
      max: globalThis.said(() => a.play("jump", { max: 0 })),
      at: globalThis.said(() => a.play("jump", { at: 5 })),
      model: globalThis.said(() => a.play("jump", { at: { x: 0, y: 0, z: 1 }, distanceModel: "log" })),
      ref: globalThis.said(() => a.play("jump", { at: { x: 0, y: 0, z: 1 }, refDistance: 0 })),
      rolloff: globalThis.said(() => a.play("jump", { at: { x: 0, y: 0, z: 1 }, rolloffFactor: -1 })),
      linear: globalThis.said(() => a.play("jump", { at: { x: 0, y: 0, z: 1 }, distanceModel: "linear", rolloffFactor: 2 })),
      maxDistance: globalThis.said(() => a.play("jump", { at: { x: 0, y: 0, z: 1 }, maxDistance: 5 })),
      flat: globalThis.said(() => a.play("jump", { refDistance: 5 })),
      gameRef: await globalThis.rejected(gameAudio({ sounds: `/bundles/${song}/`, refDistance: -1 })),
      ears: globalThis.said(() => a.ears({})),
      none: globalThis.said(() => music.play("jump")),
      // GAME-20 (track dogfood-5): with nothing to load, it resolves; every level from load().
      empty: await gameAudio({ context: a.context }).then(
        async (x) => {
          const got = JSON.stringify({ sounds: x.sounds, music: x.music });
          await x.close();
          return got;
        },
        (e) => String(e?.message ?? e),
      ),
      typo: await globalThis.rejected(gameAudio({ musc: "/x/" })),
      seed: await globalThis.rejected(gameAudio({ sounds: `/bundles/${song}/`, seed: 1.5 })),
      missing: await globalThis.rejected(gameAudio({ sounds: "/bundles/nothing/", context: a.context })),
    };
    await music.close();
    await a.close();
    out.closed = globalThis.said(() => a.play("jump"));
    out.state = a.context.state;
    return out;
  }, SONG);
  const words = {
    name: 'Play a sound the bank has: coin, hit or jump. It has no sound named "jmp".',
    option: "play takes pitch, volume, vary, at, max, distanceModel, refDistance, rolloffFactor and maxDistance, not volum.",
    volume: "volume takes a number from 0 to 1: not 2.",
    vary: "vary takes a number from 0 to 1, such as 0.05: not -1.",
    pitch: "pitch takes semitones, a number such as 2 or -12: not up.",
    max: "max takes a whole number, 1 or more: not 0.",
    at: "at takes a position, { x, y, z }, or an object with getWorldPosition, such as a three.js mesh: not 5.",
    model: 'distanceModel takes "inverse", "linear" or "exponential": not "log".',
    ref: "refDistance takes a distance above 0, in the scene's units, such as 10: not 0.",
    rolloff: "rolloffFactor takes a number, 0 or more, such as 1: not -1.",
    linear: 'rolloffFactor takes a number from 0 to 1 with "linear": not 2.',
    maxDistance: "maxDistance takes a distance beyond refDistance (10): not 5.",
    flat: "refDistance is for a sound played at a position: give at too, or leave refDistance out.",
    gameRef: "refDistance takes a distance above 0, in the scene's units, such as 10: not -1.",
    ears: "ears takes an object with a matrixWorld, such as a three.js camera, or null: not {}.",
    none: "Load sounds first to play jump: audio.load({ sounds, files }) for a level, or gameAudio({ sounds, files }) for every level.",
    empty: '{"sounds":[],"music":null}',
    typo: "gameAudio takes music, sounds, files, context, hidden, seed, cache, loop, progress, signal, maxSeconds, distanceModel, refDistance, rolloffFactor and maxDistance, not musc.",
    seed: "seed takes a whole number, such as 1: not 1.5.",
    closed: "This game's audio is closed.",
  };
  const wrong = Object.entries(words).filter(([k, w]) => refused[k] !== w);
  check(wrong.length === 0, `each mistake is refused in words, the fix first, and gameAudio({}) resolves with nothing loaded${wrong.length ? `: ${wrong.map(([k]) => `${k}: "${refused[k]}"`).join("; ")}` : ""}`);
  check(
    refused.missing?.startsWith("The sound bank didn't open: Couldn't fetch m2web.json from 127.0.0.1:") && refused.state === "closed",
    `a sound bank that isn't there is refused, saying which bundle: "${refused.missing}"; close() closes the context gameAudio made (${refused.state})`,
  );
  // The bundle that isn't there is the browser's console error ("Failed to load resource"); nothing else is.
  const other = errors.filter((e) => !/Failed to load resource/.test(e));
  check(other.length === 0, `no other error on the page or in its Workers${other.length ? `: ${other.join(" | ")}` : ""}`);
} finally {
  await browser.close();
  await new Promise((r) => server.close(r));
}

const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
