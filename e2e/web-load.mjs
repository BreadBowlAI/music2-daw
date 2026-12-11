// Loading a game's sound from anywhere (the loading note, track `game-load`; GAME-80 to GAME-85).
// Two static servers of its own on this computer, on two ports, so two origins: the game's, which
// serves the page (not cross-origin isolated, the games' normal page; and one that is, at
// /isolated/), @music2/web's files and a WAV of the game's own; and another site, which serves the
// same files and the sound bank fixture (core/session/tests/fixtures/bank, as music and as a sound
// bank), with CORS headers (/cors/) or without (/nocors/), slowly at a set pace (/slow/), holding a
// file for good (/held/), not at all (/missing/), as a web page (/page/), or 404 until the suite
// fixes it (/fix/). It keeps each request it is asked. The audio files are the suite's own: 32-bit
// float WAVs it writes (a float decodes to the same bits in every browser), and
// e2e/fixtures/web-load/tone.mp3 (its README says how it was made). In E2E_BROWSER (weblib.mjs):
// Chrome, Firefox or WebKit, the same file. The checks:
//   - gameAudio takes files: its own level, told to progress, its sound the WAV's bits;
//   - a level from the other site: music (looping, GAME-40), a sound bank and files, `load()`
//     returning at once, all waiting; its sounds, the WAVs' bits, the MP3 decoded; `progress` by
//     bytes, its fraction only growing, 1 only once all is ready;
//   - a plain file plays as a bank's take: the takes drawn from the game's one generator seeded 7,
//     exactly; pitch, volume and 3D on its nodes, into the sound effects' gain, and heard there;
//     12 plays at max 1 in one go heard as one copy (GAME-24); each wait for sound by the
//     context's clock (WEB-21);
//   - without CORS: the file fails in words with the fix, the other file of the level loads and
//     plays, `play()` of the failed one plays nothing and says why once, a name never asked for
//     throws;
//   - a slow server: `progress` at most every 50 ms between changes of state, the file's size known
//     from its Content-Length before its bytes, the fraction only growing, 1 once all is ready;
//   - a 404, a web page, a file longer than maxSeconds, a wrong integrity, one too big: each in its
//     words while the rest load; `retry()` loads again only the one that failed, now fixed;
//   - a pinned file (integrity) is kept by its hash, and loaded again fetches nothing;
//   - abort: the held file and a held song let go, in words; what was ready stays and plays;
//   - free(): the sounds stop (5 ms), the names free, the song's Worker ends; a name loaded twice
//     is refused before any download, and a bank whose name is taken fails in words; a sound still
//     loading plays nothing, saying why once;
//   - each refusal of load() in words; a gameAudio whose file fails rejects and closes its context;
//   - a cross-origin isolated page loads a file from another site under CORS;
//   - track dogfood-5: a sound bank without CORS fails in words that tell a CORS refusal from no
//     answer, and while its level holds it, play() of any name plays nothing, naming the bank; once
//     freed, such a name throws; gameAudio() with nothing; load() before start() on a suspended
//     context, ready("music"), then start() and the level's music played from no event; the
//     refusals of a level's "music";
//   - no other error on the page.
//
//   node e2e/web-load.mjs <root> <home> <m2 cli> <engine>     (the web kinds)
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { BROWSER, REPO, bundles, check, counts, head, launch, newPage } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const BANK = "core/session/tests/fixtures/bank";
const SONG = BANK.replaceAll("/", "-");
const dir = bundles(CLI, path.join(ROOT, "web-load"), [BANK]);
const RATE = 48000;
const TYPES = { ".mjs": "text/javascript", ".json": "application/json", ".wasm": "application/wasm", ".wav": "audio/wav", ".mp3": "audio/mpeg" };
const isolated = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A mono 32-bit float WAV at 48 kHz of `samples` (numbers, made f32). */
function floatWav(samples) {
  const n = samples.length;
  const b = Buffer.alloc(44 + 4 * n);
  b.write("RIFF", 0, "latin1");
  b.writeUInt32LE(36 + 4 * n, 4);
  b.write("WAVEfmt ", 8, "latin1");
  b.writeUInt32LE(16, 16);
  b.writeUInt16LE(3, 20); // IEEE float
  b.writeUInt16LE(1, 22);
  b.writeUInt32LE(RATE, 24);
  b.writeUInt32LE(4 * RATE, 28);
  b.writeUInt16LE(4, 32);
  b.writeUInt16LE(32, 34);
  b.write("data", 36, "latin1");
  b.writeUInt32LE(4 * n, 40);
  samples.forEach((v, i) => b.writeFloatLE(v, 44 + 4 * i));
  return b;
}
/** `seconds` of a sine at `hz`, `amp` high. */
const sine = (hz, seconds, amp = 0.5) => Array.from({ length: Math.round(seconds * RATE) }, (_, i) => Math.fround(amp * Math.sin((2 * Math.PI * hz * i) / RATE)));
const SOUNDS = {
  "a.wav": sine(440, 0.25),
  "b.wav": sine(660, 0.25),
  "c.wav": sine(330, 0.5),
  "long.wav": sine(220, 1.5, 0.25),
  "slow.wav": sine(550, 1, 0.25),
};
const FILES = Object.fromEntries(Object.entries(SOUNDS).map(([k, v]) => [k, floatWav(v)]));
FILES["tone.mp3"] = fs.readFileSync(path.join(REPO, "e2e/fixtures/web-load/tone.mp3"));
/** What a file's `integrity` is: sha256- and its SHA-256 in base64. */
const integrity = (b) => `sha256-${crypto.createHash("sha256").update(b).digest("base64")}`;
/** The f32 bits of a WAV the suite wrote, as base64, to compare with a decoded buffer's. */
const bitsOf = (name) => Buffer.from(Float32Array.from(SOUNDS[name]).buffer).toString("base64");

const PAGE = () => `<!doctype html>${head()}<title>m2 web-load</title><p id=here>here</p>`;

/** The game's own site: the page, @music2/web, and a file of its own at /files/. The cross-origin
 * isolated page loads @music2/web from /isolated/js/, its Workers isolated too; the plain page from
 * /js/, with no COOP or COEP, as a game's site serves it, so its Workers aren't isolated either. */
const game = http.createServer((req, res) => {
  let url = decodeURIComponent(new URL(req.url, "http://x").pathname);
  if (url.split("/").includes("..")) return res.writeHead(400).end();
  if (url === "/") return res.writeHead(200, { "Content-Type": "text/html" }).end(PAGE());
  if (url === "/isolated/") return res.writeHead(200, { ...isolated, "Content-Type": "text/html" }).end(PAGE());
  const iso = url.startsWith("/isolated/js/");
  if (iso) url = url.slice("/isolated".length);
  const headers = iso ? isolated : {};
  let body = null;
  if (url === "/js/engine.wasm") body = fs.readFileSync(ENGINE);
  else if (url.startsWith("/js/")) {
    const f = path.join(REPO, "core/web/js", url.slice(4));
    body = fs.existsSync(f) && fs.statSync(f).isFile() ? fs.readFileSync(f) : null;
  } else if (url.startsWith("/files/")) body = FILES[url.slice(7)] ?? null;
  if (!body) return res.writeHead(404, headers).end();
  res.writeHead(200, { ...headers, "Content-Type": TYPES[path.extname(url)] ?? "application/octet-stream", "Content-Length": body.length }).end(body);
});

/** Every request the other site was asked: { path, origin, method }. */
const asked = [];
/** The held requests, by path: whether the browser let each go. */
const held = [];
/** The files /fix/ serves: 404 until the suite puts one here. */
const fixed = new Set();
/** The other site: the files and the bundle, in the ways the header says. */
const other = http.createServer((req, res) => {
  const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
  asked.push({ path: url, origin: req.headers.origin ?? null, method: req.method });
  if (url.split("/").includes("..")) return res.writeHead(400).end();
  const [, way, ...rest] = url.split("/");
  const name = rest.join("/");
  const cors = way === "nocors" ? {} : { "Access-Control-Allow-Origin": "*" };
  const body = name.startsWith("bank/") ? (fs.existsSync(path.join(dir, SONG, name.slice(5))) ? fs.readFileSync(path.join(dir, SONG, name.slice(5))) : null) : (FILES[name] ?? null);
  const type = { "Content-Type": TYPES[path.extname(name)] ?? "application/octet-stream" };
  if (way === "page") return res.writeHead(200, { ...cors, "Content-Type": "text/html" }).end("<!doctype html><title>Not found</title><p>This page isn't here.");
  if (way === "missing" || (way === "fix" && !fixed.has(name)) || !body) return res.writeHead(404, { ...cors, "Content-Type": "text/plain" }).end("no such file");
  if (way === "held" && (!name.startsWith("bank/") || name.endsWith("/ir.json"))) {
    // Its head and its first bytes, then nothing, until the browser lets it go.
    const h = { path: url, closed: false };
    held.push(h);
    res.on("close", () => (h.closed = true));
    res.writeHead(200, { ...cors, ...type, "Content-Length": body.length });
    res.write(body.subarray(0, Math.min(1024, body.length - 1)));
    return;
  }
  if (way === "slow") {
    // 8 KB each 50 ms.
    res.writeHead(200, { ...cors, ...type, "Content-Length": body.length });
    let at = 0;
    const next = () => {
      if (res.destroyed) return;
      const end = Math.min(body.length, at + 8192);
      res.write(body.subarray(at, end));
      at = end;
      if (at < body.length) setTimeout(next, 50);
      else res.end();
    };
    return next();
  }
  res.writeHead(200, { ...cors, ...type, "Content-Length": body.length }).end(body);
});
await new Promise((r) => game.listen(0, "127.0.0.1", r));
await new Promise((r) => other.listen(0, "127.0.0.1", r));
const BASE = `http://127.0.0.1:${game.address().port}`;
const HOST = `127.0.0.1:${other.address().port}`;
const O = `http://${HOST}`;
/** How many times the other site was asked for `p` so far. */
const times = (p) => asked.filter((a) => a.path === p && a.method === "GET").length;

const errors = [];
const browser = await launch();
const p = await newPage(browser, `${BASE}/`, errors);
const ev = (f, ...args) => p.evaluate(f, ...args);

/** mulberry32, as GAME-24 names it, and the take it draws: what a seeded game plays. */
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
const draw = (random, n, last) => {
  if (n < 2) return 0;
  if (last === undefined) return Math.floor(random() * n);
  const k = Math.floor(random() * (n - 1));
  return k >= last ? k + 1 : k;
};

/** Whether a progress's calls are as GAME-83 says: the fraction never goes down, is 1 only at the
 * last call, which has every item ready or failed; and calls with no change of state between them
 * at least 50 ms apart. Its words when not, else null. */
function bar(calls) {
  if (!calls?.length) return "no call";
  for (let i = 1; i < calls.length; i++) {
    if (calls[i].fraction < calls[i - 1].fraction) return `the fraction went down at call ${i}: ${calls[i - 1].fraction} then ${calls[i].fraction}`;
    const same = JSON.stringify(calls[i].items.map((x) => x.state)) === JSON.stringify(calls[i - 1].items.map((x) => x.state));
    if (same && calls[i].t - calls[i - 1].t < 50) return `calls ${i - 1} and ${i}, with no change of state between, came ${(calls[i].t - calls[i - 1].t).toFixed(1)} ms apart`;
  }
  const last = calls[calls.length - 1];
  if (last.fraction !== 1) return `the last fraction is ${last.fraction}`;
  if (!last.items.every((x) => x.state === "ready" || x.state === "failed")) return `the last call has items not done: ${JSON.stringify(last.items.map((x) => x.state))}`;
  const early = calls.findIndex((c) => c.fraction >= 1);
  if (early !== calls.length - 1) return `the fraction was 1 at call ${early} of ${calls.length}`;
  if (calls.some((c) => c.fraction < 1 && c.fraction > 0.99)) return "a fraction was above 0.99 before the end";
  return null;
}

try {
  // The page's helpers and watches: the Workers made and ended, each source started and stopped,
  // each connection, what the console warns, and the contexts made.
  await ev(() => {
    globalThis.until = async (f, ms = 10000) => {
      const t0 = performance.now();
      for (;;) {
        const got = await f();
        if (got) return got;
        if (performance.now() - t0 > ms) return null;
        await new Promise((r) => setTimeout(r, 10));
      }
    };
    // `s` seconds of `context`'s own time (WEB-21: a stand-in device needn't keep the wall clock's
    // pace; on GitHub's Mac, Firefox's ran 3.5 times slower), or null after 30 s of the wall's.
    globalThis.later = (context, s) => {
      const end = context.currentTime + s;
      return globalThis.until(() => context.currentTime >= end, 30000);
    };
    /** The highest sample an AnalyserNode holds now. */
    globalThis.peak = (an) => {
      const x = new Float32Array(an.fftSize);
      an.getFloatTimeDomainData(x);
      let m = 0;
      for (const v of x) m = Math.max(m, Math.abs(v));
      return m;
    };
    globalThis.said = (f) => {
      try {
        f();
        return "no refusal";
      } catch (e) {
        return String(e?.message ?? e);
      }
    };
    globalThis.rejected = (promise) => promise.then(() => "no refusal", (e) => String(e?.message ?? e));
    globalThis.tap = (x) => x[Symbol.for("@music2/web tap")];
    globalThis.bits = (buffer, ch = 0) => {
      const b = new Uint8Array(buffer.getChannelData(ch).buffer.slice(0));
      let s = "";
      for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
      return btoa(s);
    };
    globalThis.workers = [];
    const W = globalThis.Worker;
    globalThis.Worker = class extends W {
      constructor(...args) {
        super(...args);
        globalThis.workers.push({ worker: this, ended: false });
      }
      terminate() {
        const w = globalThis.workers.find((x) => x.worker === this);
        if (w) {
          w.ended = true;
          // Who ended it, said when a count is off: the player's close() or its watchdog (WEB-15).
          w.by = (new Error().stack ?? "").split("\n").slice(1, 4).map((l) => l.trim().replace(/^at /, "").split(/[ @(]/)[0] || "?").join(" < ");
        }
        return super.terminate();
      }
    };
    globalThis.contexts = [];
    const C = globalThis.AudioContext;
    globalThis.AudioContext = class extends C {
      constructor(...args) {
        super(...args);
        globalThis.contexts.push(this);
      }
    };
    globalThis.calls = { start: [], stop: [], connect: [] };
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      globalThis.calls.start.push({ source: this, args });
      return start.apply(this, args);
    };
    const stop = AudioScheduledSourceNode.prototype.stop;
    AudioScheduledSourceNode.prototype.stop = function (...args) {
      globalThis.calls.stop.push({ source: this, args, now: this.context.currentTime });
      return stop.apply(this, args);
    };
    const connect = AudioNode.prototype.connect;
    AudioNode.prototype.connect = function (to, ...more) {
      globalThis.calls.connect.push({ from: this, to });
      return connect.call(this, to, ...more);
    };
    globalThis.warned = [];
    const warn = console.warn;
    console.warn = (...args) => {
      globalThis.warned.push(args.map(String).join(" "));
      return warn.apply(console, args);
    };
    // Each progress's calls, by name: when, and a copy of what it was given.
    globalThis.bars = {};
    globalThis.rec = (name) => {
      globalThis.bars[name] = [];
      return (q) => globalThis.bars[name].push({ t: performance.now(), fraction: q.fraction, done: q.done, total: q.total, items: q.items.map((x) => ({ ...x })) });
    };
  });

  // GAME-80, GAME-85: gameAudio takes files, its own level, told to progress.
  const first = await ev(async () => {
    const { gameAudio } = await import("/js/index.mjs");
    const context = new AudioContext({ sampleRate: 48000 });
    await context.resume();
    try {
      const a = await gameAudio({ files: { menu: "/files/a.wav" }, context, seed: 7, progress: globalThis.rec("game") });
      globalThis.audio = a;
      await a.start();
      const t = globalThis.tap(a).takes("menu");
      return { sounds: a.sounds, music: a.music, bits: t.map((x) => globalThis.bits(x.buffer)), rate: t[0]?.buffer.sampleRate, bar: globalThis.bars.game };
    } catch (e) {
      return { error: String(e?.message ?? e) };
    }
  });
  const menuItem = first.bar?.at(-1)?.items?.[0];
  check(
    !first.error && JSON.stringify(first.sounds) === '["menu"]' && first.music === null && first.bits?.[0] === bitsOf("a.wav") && first.rate === RATE,
    `gameAudio takes files: its sound "menu" is the WAV's bits, at the context's rate (${first.error ?? JSON.stringify({ sounds: first.sounds, rate: first.rate, same: first.bits?.[0] === bitsOf("a.wav") })})`,
  );
  check(
    bar(first.bar) === null && menuItem?.name === "menu" && menuItem.kind === "file" && menuItem.address === "/files/a.wav" && menuItem.done === FILES["a.wav"].length && menuItem.total === FILES["a.wav"].length && menuItem.error === null,
    `its progress ends at 1 with its file ready, by bytes: ${bar(first.bar) ?? JSON.stringify(menuItem)}`,
  );
  if (first.error) throw new Error(first.error);

  // GAME-84: a level from another site: music, a sound bank and files, under CORS.
  const level = await ev(async (O) => {
    const a = globalThis.audio;
    const l = a.load(
      { music: `${O}/cors/bank/`, sounds: `${O}/cors/bank/`, files: { step: [`${O}/cors/a.wav`, `${O}/cors/b.wav`, `${O}/cors/tone.mp3`], boom: `${O}/cors/c.wav` } },
      { progress: globalThis.rec("l1") },
    );
    const thenable = "then" in l;
    const waiting = l.progress.items.map((x) => `${x.name}:${x.state}`);
    const before = { music: l.music, sounds: [...l.sounds], fraction: l.progress.fraction };
    globalThis.l1 = l;
    const said = await globalThis.rejected(l.ready());
    const takes = (n) => globalThis.tap(a).takes(n).map((x) => ({ bits: globalThis.bits(x.buffer), frames: x.buffer.length, rate: x.buffer.sampleRate, channels: x.buffer.numberOfChannels }));
    const mp3 = globalThis.tap(a).takes("step")[2]?.buffer;
    let rms = null;
    if (mp3) {
      const x = mp3.getChannelData(0);
      let s = 0;
      for (const v of x) s += v * v;
      rms = Math.sqrt(s / x.length);
    }
    return { thenable, waiting, before, said, sounds: l.sounds, all: a.sounds, music: l.music?.name ?? null, step: takes("step"), boom: takes("boom"), rms, progress: l.progress.fraction };
  }, O);
  check(
    !level.thenable && level.waiting.join(" ") === "music:waiting sounds:waiting step:waiting step:waiting step:waiting boom:waiting" && level.before.music === null && level.before.fraction === 0,
    `load() returns a level at once, not a promise, every item waiting: ${level.waiting.join(" ")}`,
  );
  check(
    level.said === "no refusal" && JSON.stringify(level.sounds) === '["boom","coin","hit","jump","step"]' && JSON.stringify(level.all) === '["boom","coin","hit","jump","menu","step"]' && level.music === "bank" && level.progress === 1,
    `its ready() resolves: its sounds the files' and the bank's, the game's all of them, its music the song (${level.said}; ${JSON.stringify({ sounds: level.sounds, all: level.all, music: level.music })})`,
  );
  check(
    level.step[0]?.bits === bitsOf("a.wav") && level.step[1]?.bits === bitsOf("b.wav") && level.boom[0]?.bits === bitsOf("c.wav") && [level.step[0], level.step[1], level.boom[0]].every((t) => t.rate === RATE),
    "the WAVs from the other site are their bits: step's two takes and boom",
  );
  const mp3 = level.step[2];
  // tone.mp3 is 24,000 frames (0.5 s at 48 kHz) of a sine 0.5 high: RMS 0.354, 0.336 through LAME's
  // 64 kbit/s. A decoder that keeps the encoder's delay or padding is a frame (1,152) off.
  check(
    mp3 && Math.abs(mp3.frames - 24000) <= 1152 && mp3.rate === RATE && level.rms > 0.3 && level.rms < 0.37,
    `the MP3 is decoded: ${mp3?.frames} frames at ${mp3?.rate} Hz, RMS ${level.rms?.toFixed(3)}`,
  );
  const l1 = await ev(() => globalThis.bars.l1);
  const kinds = l1.at(-1)?.items.map((x) => `${x.name}:${x.kind}:${x.state}`).join(" ");
  const sized = l1.at(-1)?.items.every((x) => x.done > 0 && x.done === x.total && x.error === null);
  check(
    bar(l1) === null && kinds === "music:music:ready sounds:sounds:ready step:file:ready step:file:ready step:file:ready boom:file:ready" && sized,
    `its progress by bytes, each item's done its total, the fraction only growing, 1 once all is ready (${l1.length} calls): ${bar(l1) ?? kinds}`,
  );
  // GAME-40: its music loops, as gameAudio's would.
  const looped = await ev(async () => {
    const m = globalThis.l1.music;
    const states = [];
    m.on("state", (s) => states.push(s));
    await m.play();
    await globalThis.until(() => states.some((s) => s.why === "play"), 5000);
    m.stop();
    const s = states.find((x) => x.why === "play");
    return { loop: s?.loop ?? null, beats: m.beats };
  });
  check(looped.loop?.start === 0 && looped.loop?.end === looped.beats, `its music loops, the whole song with no parts, as GAME-40 says: ${JSON.stringify(looped)}`);

  // GAME-80: a plain file plays as a bank's take: the takes drawn from the game's one generator,
  // pitch, volume and 3D, into the sound effects' gain.
  const plays = await ev(() => {
    const a = globalThis.audio;
    const takes = [];
    for (let i = 0; i < 12; i++) {
      a.play("step", { max: 1 });
      takes.push(globalThis.tap(a).playing("step").at(-1).take);
    }
    const n = globalThis.calls.connect.length;
    const from = globalThis.calls.start.length;
    a.play("boom", { pitch: 12, volume: 0.5, at: { x: 3, y: 0, z: -4 } });
    const v = globalThis.tap(a).playing("boom").at(-1);
    const g = globalThis.tap(a).gains;
    const edges = globalThis.calls.connect.slice(n);
    const to = (x) => edges.filter((e) => e.from === x).map((e) => (e.to === g.sounds ? "sounds" : e.to === v.amp ? "amp" : e.to === v.panner ? "panner" : "another"));
    return {
      takes,
      started: globalThis.calls.start.length - from,
      rate: v.source.playbackRate.value,
      gain: v.amp.gain.value,
      model: v.panner?.panningModel,
      at: v.panner && [v.panner.positionX?.value, v.panner.positionY?.value, v.panner.positionZ?.value],
      wiring: { source: to(v.source), amp: to(v.amp), panner: to(v.panner) },
    };
  });
  const random = mulberry32(7);
  const want = [];
  for (let i = 0, last; i < 12; i++) want.push((last = draw(random, 3, last)));
  check(JSON.stringify(plays.takes) === JSON.stringify(want), `12 plays of step draw its three takes (two WAVs and the MP3) from the game's generator seeded 7, never one twice in a row: ${plays.takes.join(" ")}`);
  check(
    plays.started === 1 && plays.rate === 2 && plays.gain === 0.5 && plays.model === "HRTF" && (plays.at?.[0] === undefined || JSON.stringify(plays.at) === "[3,0,-4]") &&
      JSON.stringify(plays.wiring) === '{"source":["amp"],"amp":["panner"],"panner":["sounds"]}',
    `boom at pitch 12, volume 0.5, in 3D: a rate of 2, a gain of 0.5, an HRTF panner where it was put, into the sound effects' gain (${JSON.stringify(plays)})`,
  );
  // Heard on the sound effects' gain's output: the WAV's and the MP3's. The game's generator goes
  // on from the 12 draws above (boom has one take: no draw): the MP3 is played once the plays at
  // volume 0 (silent, drawing all the same) leave it next.
  let zeros = 0;
  for (let last = want[11]; ; zeros++) {
    const k = draw(random, 3, last);
    if (k === 2) break;
    last = k;
  }
  const heard = await ev(async (zeros) => {
    const a = globalThis.audio;
    const g = globalThis.tap(a).gains.sounds;
    const an = new AnalyserNode(a.context, { fftSize: 32768 });
    g.connect(an);
    // Each wait by the context's clock (WEB-21), the analyser's 0.68 s silent after 1.5 s.
    await globalThis.later(a.context, 1.5);
    const quiet = globalThis.peak(an);
    a.play("boom");
    await globalThis.later(a.context, 0.3);
    const wav = globalThis.peak(an);
    for (let i = 0; i < zeros; i++) a.play("step", { max: 1, volume: 0 });
    await globalThis.later(a.context, 1.5);
    const between = globalThis.peak(an);
    a.play("step", { max: 1 });
    const take = globalThis.tap(a).playing("step").at(-1).take;
    await globalThis.later(a.context, 0.3);
    const mp3 = globalThis.peak(an);
    g.disconnect(an);
    return { quiet, wav, between, mp3, take };
  }, zeros);
  check(
    heard.quiet < 1e-4 && heard.wav > 0.1 && heard.between < 1e-4 && heard.take === 2 && heard.mp3 > 0.1,
    `the WAV and the MP3 are heard on the sound effects' gain's output (peaks: silent ${heard.quiet}, boom ${heard.wav.toFixed(3)}, silent ${heard.between}, the MP3 ${heard.mp3.toFixed(3)})`,
  );
  // GAME-24: 12 plays of step at max 1 in one go are heard as one copy: the 11 that max stops before
  // they are heard play nothing (each faded over 5 ms from the same moment, they summed to 5.2 times
  // one take). The newest, and at most a copy fading beside it should the context's time move
  // between two plays: up to twice one take's peak, never 12 times.
  const burst = await ev(async () => {
    const a = globalThis.audio;
    let one = 0;
    for (const t of globalThis.tap(a).takes("step")) for (const v of t.buffer.getChannelData(0)) one = Math.max(one, Math.abs(v));
    const g = globalThis.tap(a).gains.sounds;
    const an = new AnalyserNode(a.context, { fftSize: 32768 });
    g.connect(an);
    await globalThis.later(a.context, 1);
    const before = globalThis.peak(an);
    for (let i = 0; i < 12; i++) a.play("step", { max: 1 });
    await globalThis.later(a.context, 0.3);
    const after = globalThis.peak(an);
    g.disconnect(an);
    return { one, before, after };
  });
  check(
    burst.before < 1e-4 && burst.after > 0.1 && burst.after <= 2 * burst.one + 1e-3,
    `12 plays of step at max 1 in one go sound as one copy, not 12 summed (peaks: silent ${burst.before}, then ${burst.after.toFixed(3)}; one take's ${burst.one.toFixed(3)})`,
  );

  // GAME-81, GAME-82: a file whose server sends no CORS fails in words; the rest of its level loads.
  const nocors = await ev(async (O) => {
    const a = globalThis.audio;
    const l = a.load({ files: { roar: `${O}/nocors/c.wav`, rain: `${O}/cors/b.wav` } });
    let error = null;
    try {
      await l.ready();
    } catch (e) {
      error = { message: e.message, failed: e.failed?.map((x) => ({ name: x.name, state: x.state, error: x.error })) };
    }
    const rain = await globalThis.rejected(l.ready("rain"));
    const roar = await globalThis.rejected(l.ready("roar"));
    globalThis.warned.length = 0;
    const n = globalThis.calls.start.length;
    const once = globalThis.said(() => a.play("roar"));
    const twice = globalThis.said(() => a.play("roar"));
    const quiet = globalThis.calls.start.length - n;
    const played = globalThis.said(() => a.play("rain"));
    return { error, rain, roar, once, twice, quiet, played, sources: globalThis.calls.start.length - n, warned: [...globalThis.warned], typo: globalThis.said(() => a.play("rorr")), sounds: a.sounds };
  }, O);
  const CORS = `Couldn't load roar from ${HOST}: its server doesn't let this page read it (CORS). Add a CORS rule that allows ${BASE}: on R2, in the bucket's Settings ▸ CORS policy.`;
  check(
    nocors.error?.message === CORS && JSON.stringify(nocors.error.failed) === JSON.stringify([{ name: "roar", state: "failed", error: CORS }]) && nocors.roar === CORS,
    `a file whose server sends no CORS header fails in words, the fix in them: "${nocors.error?.message}"; error.failed ${JSON.stringify(nocors.error?.failed)}`,
  );
  check(nocors.rain === "no refusal" && nocors.played === "no refusal" && nocors.sources === 1, `the other file of its level loads, and plays (${nocors.rain}, ${nocors.sources} source)`);
  check(
    nocors.once === "no refusal" && nocors.twice === "no refusal" && nocors.quiet === 0 && JSON.stringify(nocors.warned) === JSON.stringify([`music2: roar plays nothing: it didn't load. ${CORS}`]),
    `play() of the sound that failed plays nothing, and the console says why, once: ${JSON.stringify(nocors.warned)}`,
  );
  check(
    nocors.typo === `Play a sound the game has: ${nocors.sounds.join(", ").replace(/, (\w+)$/, " or $1")}. It has no sound named "rorr".`,
    `a name the game never asked for throws, as a typo: "${nocors.typo}"`,
  );

  // GAME-83: a slow server, 8 KB each 50 ms: the bar by bytes, its size known first, at most every
  // 50 ms between changes of state, only growing, 1 once all is ready.
  const slow = await ev(async (O) => {
    const l = globalThis.audio.load({ files: { slow: `${O}/slow/slow.wav`, quick: `${O}/cors/a.wav` } }, { progress: globalThis.rec("slow") });
    const said = await globalThis.rejected(l.ready());
    await l.free();
    return { said, calls: globalThis.bars.slow };
  }, O);
  const SLOW = FILES["slow.wav"].length;
  const midway = slow.calls.filter((c) => c.items[0].state === "downloading" && c.items[0].done > 0 && c.items[0].done < SLOW);
  check(slow.said === "no refusal" && bar(slow.calls) === null && midway.length >= 5, `a slow file: ${slow.calls.length} calls, ${midway.length} of them while it came; ${bar(slow.calls) ?? "the fraction only grows, 1 once all is ready, at most every 50 ms between changes of state"}`);
  check(
    midway.length > 0 && midway.every((c) => c.items[0].total === SLOW && c.fraction > 0 && c.fraction < 1),
    `while it comes, its size is known from its Content-Length (${midway[0]?.items[0].total} of ${SLOW}), and the fraction is between 0 and 1`,
  );

  // GAME-81: a 404, a web page, a file longer than maxSeconds and a wrong integrity, each in its
  // words, while the rest load; one too big for its maxSeconds.
  const WRONG = integrity(Buffer.from("not the file"));
  const bad = await ev(
    async (O, WRONG) => {
      const l = globalThis.audio.load(
        { files: { gone: `${O}/missing/gone.wav`, page: `${O}/page/roar.html`, long: `${O}/cors/long.wav`, pinned: { url: `${O}/cors/a.wav`, integrity: WRONG }, fine: `${O}/cors/b.wav` } },
        { maxSeconds: 1 },
      );
      let error = null;
      try {
        await l.ready();
      } catch (e) {
        error = { message: e.message, failed: e.failed?.map((x) => x.name) };
      }
      const items = Object.fromEntries(l.progress.items.map((x) => [x.name, x.error ?? x.state]));
      await l.free();
      const tiny = globalThis.audio.load({ files: { tiny: `${O}/cors/c.wav` } }, { maxSeconds: 0.01 });
      const big = await globalThis.rejected(tiny.ready());
      await tiny.free();
      return { error, items, big };
    },
    O,
    WRONG,
  );
  const WORDS = {
    gone: `Couldn't load gone from ${HOST}: the server answered 404 Not Found. Check the address.`,
    page: `roar.html, from ${HOST}, isn't audio this browser can play: it is a web page (HTML). Check the address; a sound plays as an MP3, M4A or WAV file.`,
    long: `long.wav, from ${HOST}, is 1.5 s long: a file may be 1 s at most here (maxSeconds). Give maxSeconds a larger number, or cut the file.`,
    pinned: `a.wav, from ${HOST}, isn't the file this game asked for: its hash differs from its integrity. The file changed, or its integrity is wrong.`,
    fine: "ready",
  };
  const wrong = Object.entries(WORDS).filter(([k, w]) => bad.items?.[k] !== w);
  check(wrong.length === 0, `each file that fails says why in words, the fix in them, while the rest load${wrong.length ? `: ${wrong.map(([k]) => `${k}: "${bad.items?.[k]}"`).join("; ")}` : ""}`);
  check(
    bad.error?.message === `Some of this level didn't load (4 of 5):\n${[WORDS.gone, WORDS.page, WORDS.long, WORDS.pinned].join("\n")}` && JSON.stringify(bad.error.failed) === '["gone","page","long","pinned"]',
    `its ready() names each that failed, a line each, and error.failed lists them: ${JSON.stringify(bad.error)}`,
  );
  check(
    bad.big === `c.wav, from ${HOST}, is bigger than a file of 0.01 s can be (8 KB): give maxSeconds a larger number, or make it shorter.`,
    `a file bigger than its maxSeconds allows is stopped, in words: "${bad.big}"`,
  );

  // GAME-84: retry() loads again only what failed, once it is fixed.
  const fix = await ev(async (O) => {
    const l = globalThis.audio.load({ files: { fixme: `${O}/fix/c.wav`, ok: `${O}/cors/b.wav` } });
    globalThis.l6 = l;
    return globalThis.rejected(l.ready());
  }, O);
  const [fixBefore, okBefore] = [times("/fix/c.wav"), times("/cors/b.wav")];
  fixed.add("c.wav");
  const retried = await ev(async () => {
    const l = globalThis.l6;
    const back = l.retry();
    const state = l.progress.items.map((x) => `${x.name}:${x.state}`).join(" ");
    const said = await globalThis.rejected(l.ready());
    const played = globalThis.said(() => globalThis.audio.play("fixme"));
    await l.free();
    return { back: back === undefined ? "undefined" : typeof back, state, said, played };
  });
  check(fix === `Couldn't load fixme from ${HOST}: the server answered 404 Not Found. Check the address.`, `a file the server hasn't yet fails: "${fix}"`);
  check(
    retried.said === "no refusal" && retried.played === "no refusal" && retried.state === "fixme:waiting ok:ready" && times("/fix/c.wav") === fixBefore + 1 && times("/cors/b.wav") === okBefore,
    `retry() loads again only the file that failed, now there, and it plays (${retried.state}; asked for it ${times("/fix/c.wav") - fixBefore} more time, the other ${times("/cors/b.wav") - okBefore})`,
  );

  // GAME-81: a pinned file is kept by its hash: loaded again, nothing is fetched.
  const RIGHT = integrity(FILES["c.wav"]);
  const pinned = await ev(async (O, RIGHT) => {
    const l = globalThis.audio.load({ files: { pinned: { url: `${O}/cors/c.wav`, integrity: RIGHT } } });
    const said = await globalThis.rejected(l.ready());
    await l.free();
    return said;
  }, O, RIGHT);
  const pinnedAsked = times("/cors/c.wav");
  const again = await ev(async (O, RIGHT) => {
    const l = globalThis.audio.load({ files: { pinned: { url: `${O}/cors/c.wav`, integrity: RIGHT } } });
    const said = await globalThis.rejected(l.ready());
    const bits = globalThis.bits(globalThis.tap(globalThis.audio).takes("pinned")[0].buffer);
    await l.free();
    return { said, bits };
  }, O, RIGHT);
  check(pinned === "no refusal" && again.said === "no refusal" && again.bits === bitsOf("c.wav") && times("/cors/c.wav") === pinnedAsked, `a file pinned by its integrity loads, and loaded again comes from Cache Storage: nothing fetched (${times("/cors/c.wav") - pinnedAsked} requests), the same bits`);

  // GAME-83: abort stops a file and a song held halfway, in words; what was ready stays and plays.
  const workersBefore = await ev(() => globalThis.workers.length);
  const aborted = await ev(async (O) => {
    const stop = new AbortController();
    // Without the cache, or the bank's files would come from it, the one held too (WEB-8).
    const l = globalThis.audio.load({ music: `${O}/held/bank/`, files: { held: `${O}/held/a.wav`, ok: `${O}/cors/b.wav` } }, { signal: stop.signal, cache: false });
    globalThis.l9 = l;
    globalThis.stop9 = stop;
    const ok = await globalThis.rejected(l.ready("ok"));
    const going = await globalThis.until(() => l.progress.items.filter((x) => x.state === "downloading").length === 2, 10000);
    return { ok, going: Boolean(going) };
  }, O);
  for (let i = 0; i < 400 && held.length < 2; i++) await sleep(25);
  const heldOnes = held.map((h) => h.path).sort();
  const stopped = await ev(async () => {
    const l = globalThis.l9;
    const n = globalThis.calls.start.length;
    globalThis.stop9.abort();
    let error = null;
    try {
      await l.ready();
    } catch (e) {
      error = e.message;
    }
    const played = globalThis.said(() => globalThis.audio.play("ok"));
    const retry = globalThis.said(() => l.retry());
    return { error, played, sources: globalThis.calls.start.length - n, retry, music: l.music };
  });
  const letGo = await (async () => {
    for (let i = 0; i < 200 && !held.every((h) => h.closed); i++) await sleep(25);
    return held.every((h) => h.closed);
  })();
  const ended = await ev((n) => globalThis.workers.slice(n).map((w) => w.ended), workersBefore);
  check(aborted.ok === "no refusal" && aborted.going && JSON.stringify(heldOnes) === JSON.stringify(["/held/a.wav", "/held/bank/ir.json"]), `a level with a file and a song held halfway: ${JSON.stringify(heldOnes)}, its other file ready`);
  check(
    stopped.error === "Some of this level didn't load (2 of 3):\nLoading the music was stopped.\nLoading held was stopped." && letGo && ended.length > 0 && ended.every(Boolean),
    `its signal's abort stops both, in words, the requests let go (${letGo}), the song's Worker ended (${JSON.stringify(ended)}): "${stopped.error}"`,
  );
  check(
    stopped.played === "no refusal" && stopped.sources === 1 && stopped.music === null && stopped.retry === "This level was stopped by its signal: load it again, with a new signal.",
    `what was ready stays and plays (${stopped.sources} source); retry() is refused: "${stopped.retry}"`,
  );

  // GAME-85: a name loaded twice is refused before any download; a bank whose name is taken fails.
  const asked0 = asked.length;
  const twice = await ev(async (O) => {
    const a = globalThis.audio;
    const file = globalThis.said(() => a.load({ files: { menu: `${O}/cors/never.wav` } }));
    const bank = a.load({ sounds: `${O}/cors/bank/` });
    const said = await globalThis.rejected(bank.ready());
    await bank.free();
    return { file, said, sounds: a.sounds };
  }, O);
  check(
    twice.file === "A sound named menu is loaded already, from /files/a.wav. Free that level first, or give this one another name." && !asked.slice(asked0).some((x) => x.path === "/cors/never.wav"),
    `a file named as a sound loaded is refused before anything is fetched: "${twice.file}"`,
  );
  check(
    twice.said === `A sound named coin is loaded already, from ${O}/cors/bank/. Free that level first, or give this one another name.` && twice.sounds.includes("coin"),
    `a sound bank with a name taken fails, in the same words: "${twice.said}"`,
  );

  // GAME-82: a sound still loading, or any name while a bank loads, plays nothing and says why once.
  const loading = await ev(async (O) => {
    const a = globalThis.audio;
    const l = a.load({ files: { later: `${O}/held/c.wav` } });
    const b = a.load({ sounds: `${O}/held/bank/` }, { cache: false });
    await globalThis.until(() => l.progress.items[0].state === "downloading");
    globalThis.warned.length = 0;
    const n = globalThis.calls.start.length;
    const later = [globalThis.said(() => a.play("later")), globalThis.said(() => a.play("later"))];
    const unknown = globalThis.said(() => a.play("zap"));
    const sources = globalThis.calls.start.length - n;
    const warned = [...globalThis.warned];
    await l.free();
    await b.free();
    const after = globalThis.said(() => a.play("zap"));
    return { later, unknown, sources, warned, after };
  }, O);
  check(
    loading.later.every((x) => x === "no refusal") && loading.unknown === "no refusal" && loading.sources === 0 &&
      JSON.stringify(loading.warned) ===
        JSON.stringify([
          'music2: later plays nothing yet: it is still loading. Await its level\'s ready("later") first.',
          "music2: zap plays nothing: no sound of that name is loaded, and a sound bank is still loading. Await its level's ready() first.",
        ]),
    `a sound still loading plays nothing, and any name while a bank loads, each saying why once: ${JSON.stringify(loading.warned)}`,
  );
  check(loading.after.startsWith('Play a sound the game has: ') && loading.after.endsWith('It has no sound named "zap".'), `once no bank loads, that name throws: "${loading.after}"`);

  // GAME-84: ready(name) of a name the level hasn't.
  const noName = await ev(() => globalThis.rejected(globalThis.l1.ready("rorr")));
  check(noName === "This level has no sound named rorr: its sounds are boom, coin, hit, jump and step.", `ready() of a name the level hasn't rejects in words: "${noName}"`);

  // GAME-84: free() stops its sounds (5 ms), frees its names, ends its song's Worker.
  const freed = await ev(async () => {
    const a = globalThis.audio;
    const l = globalThis.l1;
    const m = l.music;
    a.play("boom");
    a.play("jump");
    const copies = [...globalThis.tap(a).playing("boom"), ...globalThis.tap(a).playing("jump")];
    // Heard first, so they fade (GAME-24: a copy not heard yet stops at once); the Workers counted
    // after, as one another level let go may end meanwhile.
    await globalThis.later(a.context, 0.02);
    const alive = globalThis.workers.filter((w) => !w.ended);
    const made = globalThis.workers.length;
    const n = globalThis.calls.stop.length;
    const back = l.free();
    const promise = back instanceof Promise;
    await back;
    const stops = globalThis.calls.stop.slice(n).filter((c) => copies.some((v) => v.source === c.source)).map((c) => Math.round((c.args[0] - c.now) * 1e4) / 1e4);
    globalThis.warned.length = 0;
    const s = globalThis.calls.start.length;
    const play = globalThis.said(() => a.play("boom"));
    return {
      promise,
      stops,
      copies: copies.length,
      sounds: a.sounds,
      play,
      sources: globalThis.calls.start.length - s,
      warned: [...globalThis.warned],
      music: await globalThis.rejected(m.play()),
      gone: l.music,
      workers: alive.filter((w) => w.ended).length,
      by: alive.filter((w) => w.ended).map((w) => w.by),
      made: globalThis.workers.length - made,
      ready: await globalThis.rejected(l.ready()),
      retry: globalThis.said(() => l.retry()),
      again: await globalThis.rejected(l.free()),
    };
  });
  check(
    freed.promise && freed.copies === 2 && freed.stops.length === 2 && freed.stops.every((x) => x === 0.005) && !freed.sounds.some((x) => ["boom", "coin", "hit", "jump", "step"].includes(x)),
    `free() stops its sounds playing, each faded over 5 ms (${JSON.stringify(freed.stops)}), and frees its names: ${JSON.stringify(freed.sounds)}`,
  );
  check(
    freed.play === "no refusal" && freed.sources === 0 && JSON.stringify(freed.warned) === JSON.stringify(["music2: boom plays nothing: its level was freed. Load it again to play it."]) &&
      freed.music === "This song is closed." && freed.gone === null && freed.workers === 1,
    `a freed sound plays nothing, saying why (${JSON.stringify(freed.warned)}); its song is closed ("${freed.music}"), level.music null, and its Worker ended (${freed.workers}, by ${JSON.stringify(freed.by)}; ${freed.made} made meanwhile)`,
  );
  check(freed.ready === "This level is freed." && freed.retry === "This level is freed." && freed.again === "no refusal", `after free(), ready() and retry() say so, and free() again does nothing: ${JSON.stringify({ ready: freed.ready, retry: freed.retry, again: freed.again })}`);

  // GAME-82, NET-7 (track dogfood-5): a sound bank that failed, here as its server sends no CORS
  // header: its bundle's words tell that from no answer, as a plain file's do; while its level
  // holds it, play() of any name the game hasn't plays nothing, naming the bank once for each name;
  // once it is freed, such a name throws.
  const failedBank = await ev(async (O) => {
    const a = globalThis.audio;
    const l = a.load({ sounds: `${O}/nocors/bank/` }, { cache: false });
    const said = await globalThis.rejected(l.ready());
    globalThis.warned.length = 0;
    const n = globalThis.calls.start.length;
    const plays = [globalThis.said(() => a.play("coin")), globalThis.said(() => a.play("coin")), globalThis.said(() => a.play("zap"))];
    const sources = globalThis.calls.start.length - n;
    const warned = [...globalThis.warned];
    await l.free();
    const after = globalThis.said(() => a.play("zap"));
    return { said, plays, sources, warned, after };
  }, O);
  const bankWords = `The sound bank didn't open: Couldn't fetch m2web.json from ${HOST}: its server doesn't let this page read it (CORS). Add a CORS rule that allows ${BASE}: on R2, in the bucket's Settings ▸ CORS policy.`;
  check(failedBank.said === bankWords, `a sound bank whose server sends no CORS header fails in words with the fix, as a plain file does: "${failedBank.said}"`);
  check(
    failedBank.plays.every((x) => x === "no refusal") && failedBank.sources === 0 &&
      JSON.stringify(failedBank.warned) ===
        JSON.stringify([`coin`, `zap`].map((x) => `music2: ${x} plays nothing: no sound of that name is loaded, and the sound bank ${O}/nocors/bank/ didn't load. ${bankWords}`)),
    `while it is held, a name of its, or any, plays nothing, naming the bank once for each name: ${JSON.stringify(failedBank.warned)}`,
  );
  check(failedBank.after.startsWith("Play a sound the game has: ") && failedBank.after.endsWith('It has no sound named "zap".'), `once its level is freed, that name throws: "${failedBank.after}"`);

  // GAME-20, GAME-84, GAME-85 (track dogfood-5): gameAudio with nothing; load() before start(), on
  // a context not running; ready("music"); then start(), and the level's music plays at once from
  // no event, the context running.
  const nothing = await ev(async (O) => {
    const { gameAudio } = await import("/js/index.mjs");
    const n = globalThis.contexts.length;
    const bare = await gameAudio().then(
      async (a) => {
        const got = { sounds: a.sounds, music: a.music, made: globalThis.contexts.length - n };
        await a.close();
        return got;
      },
      (e) => String(e?.message ?? e),
    );
    const context = new AudioContext({ sampleRate: 48000 });
    await context.suspend();
    let a;
    try {
      a = await gameAudio({ context, seed: 3 });
    } catch (e) {
      return { bare, error: String(e?.message ?? e) };
    }
    const empty = { sounds: a.sounds, music: a.music, volume: globalThis.said(() => a.setVolume({ music: 0.5 })), ears: globalThis.said(() => a.ears(null)) };
    const l = a.load({ music: `${O}/cors/bank/`, sounds: `${O}/cors/bank/`, files: { far: `${O}/cors/b.wav` } });
    const music = await globalThis.rejected(l.ready("music"));
    const song = l.music?.name ?? null;
    const ready = await globalThis.rejected(l.ready());
    const loaded = { state: context.state, sounds: a.sounds, level: l.sounds };
    await context.resume();
    const started = await globalThis.rejected(a.start());
    const s = globalThis.calls.start.length;
    const far = globalThis.said(() => a.play("far"));
    const sources = globalThis.calls.start.length - s;
    const states = [];
    l.music?.on("state", (x) => states.push(x.why));
    const playing = l.music ? await Promise.race([globalThis.rejected(l.music.play()), new Promise((r) => setTimeout(() => r("still waiting after 3 s"), 3000))]) : "no music";
    await globalThis.until(() => states.includes("play"), 3000);
    l.music?.stop();
    // ready("music") of a level without music, and of one whose music failed; a file named music
    // in a level with music, refused before anything is fetched, by load() and by gameAudio().
    const files = a.load({ files: { near: `${O}/cors/a.wav` } });
    const noMusic = await globalThis.rejected(files.ready("music"));
    const gone = a.load({ music: `${O}/missing/bank/` });
    const goneMusic = await globalThis.rejected(gone.ready("music"));
    const named = globalThis.said(() => a.load({ music: `${O}/cors/bank/`, files: { music: `${O}/cors/never-music.wav` } }));
    const own = await globalThis.rejected(gameAudio({ music: `${O}/cors/bank/`, files: { music: `${O}/cors/never-music.wav` }, context }));
    await a.close();
    return { bare, empty, music, song, ready, loaded, started, far, sources, playing, states, noMusic, goneMusic, named, own };
  }, O);
  check(
    JSON.stringify(nothing.bare) === '{"sounds":[],"music":null,"made":1}' && JSON.stringify(nothing.empty) === '{"sounds":[],"music":null,"volume":"no refusal","ears":"no refusal"}',
    `gameAudio() and gameAudio({ context }) resolve with nothing loaded, setVolume and ears working: ${JSON.stringify({ bare: nothing.bare, empty: nothing.empty, error: nothing.error })}`,
  );
  check(
    nothing.music === "no refusal" && nothing.song === "bank" && nothing.ready === "no refusal" && nothing.loaded?.state === "suspended" &&
      JSON.stringify(nothing.loaded.sounds) === '["coin","far","hit","jump"]' && JSON.stringify(nothing.loaded.level) === '["coin","far","hit","jump"]',
    `load() before start(), the context suspended: ready("music") gives its song, ready() all of it, nothing waiting for a gesture (${JSON.stringify({ music: nothing.music, song: nothing.song, ready: nothing.ready, loaded: nothing.loaded })})`,
  );
  check(
    nothing.started === "no refusal" && nothing.far === "no refusal" && nothing.sources === 1 && nothing.playing === "no refusal" && nothing.states?.includes("play"),
    `then start(): its file plays, and the level's music, played from no event, plays at once, the context running (${JSON.stringify({ far: nothing.far, sources: nothing.sources, playing: nothing.playing, states: nothing.states })})`,
  );
  check(
    nothing.noMusic === "This level has no music, nor a sound named music: its sounds are near." &&
      nothing.goneMusic === `The music didn't open: Couldn't fetch m2web.json from ${HOST}: the server answered 404 Not Found.` &&
      nothing.named === 'A level with music can\'t have a sound named music: ready("music") waits for its song. Give the sound another name.' &&
      nothing.own === nothing.named && !asked.some((x) => x.path === "/cors/never-music.wav"),
    `ready("music") of a level without music, and of one whose music failed, reject in words; a file named music beside music is refused by load() and gameAudio(), fetching nothing: ${JSON.stringify({ noMusic: nothing.noMusic, goneMusic: nothing.goneMusic, named: nothing.named, own: nothing.own })}`,
  );

  // GAME-84: load() refuses in words, fetching nothing.
  const asked1 = asked.length;
  const refused = await ev((O) => {
    const a = globalThis.audio;
    const out = {
      items: globalThis.said(() => a.load(5)),
      key: globalThis.said(() => a.load({ musc: "/x/" })),
      none: globalThis.said(() => a.load({})),
      option: globalThis.said(() => a.load({ files: { x: `${O}/cors/a.wav` } }, { progres: () => {} })),
      files: globalThis.said(() => a.load({ files: [`${O}/cors/a.wav`] })),
      file: globalThis.said(() => a.load({ files: { roar: 5 } })),
      empty: globalThis.said(() => a.load({ files: { roar: [] } })),
      integrity: globalThis.said(() => a.load({ files: { roar: { url: `${O}/cors/a.wav`, integrity: "md5-x" } } })),
      http: globalThis.said(() => a.load({ files: { roar: "http://example.com/roar.mp3" } })),
      login: globalThis.said(() => a.load({ files: { roar: "https://me:pw@example.com/roar.mp3" } })),
      progress: globalThis.said(() => a.load({ files: { x: `${O}/cors/a.wav` } }, { progress: 5 })),
      signal: globalThis.said(() => a.load({ files: { x: `${O}/cors/a.wav` } }, { signal: {} })),
      seconds: globalThis.said(() => a.load({ files: { x: `${O}/cors/a.wav` } }, { maxSeconds: 0 })),
    };
    return out;
  }, O);
  const REFUSED = {
    items: "load takes what to load as { music, sounds, files }: not 5.",
    key: "load takes music, sounds and files, not musc.",
    none: "load needs something to load: music, sounds or files, each an address.",
    option: "load's options are progress, signal, cache, loop and maxSeconds, not progres.",
    files: `files takes each sound's name and its address: { roar: "/audio/roar.mp3" }, not ["${O}/cors/a.wav"].`,
    file: "files takes each sound's address, { url, integrity } or a list of them, its takes: not 5 for roar.",
    empty: "files takes each sound's address, { url, integrity } or a list of them, its takes: not [] for roar.",
    integrity: "roar's integrity is sha256- and the file's SHA-256 in base64: not md5-x.",
    http: "roar's address: music2 opens files over https only (or http on this computer, for testing).",
    login: "roar's address has a name or password in it: music2 sends neither.",
    progress: "progress takes a function, which is given how far the loading is: not 5.",
    signal: "signal takes an AbortSignal (an AbortController's signal): not {}.",
    seconds: "maxSeconds takes a number of seconds above 0, such as 120: not 0.",
  };
  const off = Object.entries(REFUSED).filter(([k, w]) => refused[k] !== w);
  check(off.length === 0 && asked.length === asked1, `load() refuses each mistake in words, the fix first, fetching nothing${off.length ? `: ${off.map(([k]) => `${k}: "${refused[k]}"`).join("; ")}` : ""}`);

  // GAME-85, GAME-20: a gameAudio whose own file fails rejects, in its words, and closes its context.
  const own = await ev(async (O) => {
    const { gameAudio } = await import("/js/index.mjs");
    const n = globalThis.contexts.length;
    const said = await globalThis.rejected(gameAudio({ files: { x: `${O}/missing/x.wav` } }));
    const made = globalThis.contexts.slice(n);
    await globalThis.until(() => made.every((c) => c.state === "closed"), 2000);
    return { said, made: made.length, states: made.map((c) => c.state) };
  }, O);
  check(
    own.said === `Couldn't load x from ${HOST}: the server answered 404 Not Found. Check the address.` && own.made === 1 && own.states[0] === "closed",
    `a gameAudio whose file fails rejects in its words, and closes the context it made: "${own.said}" (${JSON.stringify(own.states)})`,
  );

  // close() frees every level, and load() after it is refused.
  const closed = await ev(async () => {
    const a = globalThis.audio;
    await a.close();
    return { load: globalThis.said(() => a.load({ files: { x: "/files/a.wav" } })), sounds: a.sounds };
  });
  check(closed.load === "This game's audio is closed.", `after close(), load() is refused: "${closed.load}"`);

  // A cross-origin isolated page (WEB-10's ring) loads a file from another site under CORS.
  const iso = await newPage(browser, `${BASE}/isolated/`, errors);
  const isolatedLoad = await iso.evaluate(async (O) => {
    try {
      const { gameAudio } = await import("/isolated/js/index.mjs");
      const a = await gameAudio({ files: { far: `${O}/cors/b.wav` }, context: new AudioContext({ sampleRate: 48000 }) });
      const frames = a[Symbol.for("@music2/web tap")].takes("far")[0].buffer.length;
      await a.close();
      return { isolated: globalThis.crossOriginIsolated, frames };
    } catch (e) {
      return { error: String(e?.message ?? e), isolated: globalThis.crossOriginIsolated };
    }
  }, O);
  check(isolatedLoad.isolated === true && isolatedLoad.frames === SOUNDS["b.wav"].length, `a cross-origin isolated page loads a file from another site under CORS: ${JSON.stringify(isolatedLoad)}`);

  // Every request to the other site was a GET, as a page's fetch is (no preflight).
  const methods = [...new Set(asked.map((x) => x.method))];
  check(JSON.stringify(methods) === '["GET"]', `every request to the other site was a GET, none a preflight: ${JSON.stringify(methods)}`);
  // The browser's own console errors for what failed (a 404, the file without CORS); nothing else.
  const other_ = errors.filter((e) => !/blocked by CORS policy|Cross-Origin Request Blocked|due to access control checks|Failed to load resource/.test(e));
  check(other_.length === 0, `no other error on the page or in its Workers${other_.length ? `: ${other_.join(" | ")}` : ""}`);
} finally {
  await browser.close();
  await new Promise((r) => {
    game.close(r);
    game.closeAllConnections();
  });
  await new Promise((r) => {
    other.close(r);
    other.closeAllConnections();
  });
}

const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed (${BROWSER})`);
process.exit(fail ? 1 : 0);
