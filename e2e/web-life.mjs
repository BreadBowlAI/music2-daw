// A song in a page's life (the games note, section 4, track `web-ground`; WEB-18, WEB-19). On a
// static server of its own (cross-origin isolated), in headless Chrome with the browser's own autoplay rule
// (`--autoplay-policy=user-gesture-required`), on a page with touch, a page opens
// templates/starter through @music2/web's `open`; puppeteer's taps, clicks and keys are real input
// events, and the suite's own scripts run with no user activation (CDP's Runtime.evaluate,
// `userGesture: false`):
//   - play() from a touchstart is refused in words, and from the touchend of the same tap it plays;
//   - where navigator.audioSession is (a stand-in here: Chrome has none), play() sets its type to
//     "playback", and keeps a type the page chose;
//   - a hidden page (Chrome hides it: CDP's freeze, then focus emulation shows it again) suspends
//     the song's context, the worklet reads nothing, and the song goes on where it paused once
//     shown; a song opened with { hidden: "play" } plays on while hidden;
//   - a context suspended from outside while the song plays (as a phone call would) is resumed at
//     the next click, key and touchend, and when the page is shown again; not once the song is
//     stopped, nor after close().
// What Chrome can't show (Safari's "interrupted", an iPhone's silent switch, a real call or lock
// screen) is track `web-browsers`' and the owner's iPhone's.
//
//   node e2e/web-life.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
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
const dir = bundles(CLI, path.join(ROOT, "web-life"), ["templates/starter"]);
const TOUCHSTART = "Sound starts at the end of a tap, a click or a key: call play() from touchend, click or keydown, not touchstart.";
const TYPES = { ".mjs": "text/javascript", ".json": "application/json", ".wasm": "application/wasm" };
// Cross-origin isolated, so the suite reads the worklet's count in the ring (web-rate plays the
// MessagePort path too).
const isolated = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
const PAGE = '<!doctype html><title>m2 web-life</title><div id=pad style="width:300px;height:200px;background:#ccc">pad</div><p id=away>away</p>';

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
/** The page hidden by Chrome itself (visibilityState "hidden"), and shown again. */
const hide = async () => {
  await cdp.send("Emulation.setFocusEmulationEnabled", { enabled: false });
  await cdp.send("Page.setWebLifecycleState", { state: "frozen" });
  await cdp.send("Page.setWebLifecycleState", { state: "active" });
};
const show = () => cdp.send("Emulation.setFocusEmulationEnabled", { enabled: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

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
    globalThis.tap = (song) => song[Symbol.for("@music2/web tap")];
    // The audio session Safari has, stood in for: Chrome has none.
    Object.defineProperty(navigator, "audioSession", { value: { type: "auto" }, configurable: true });
  });
  const opened = await ev(async () => {
    try {
      const { open } = await import("/js/index.mjs");
      globalThis.song = await open("/bundles/templates-starter/");
      globalThis.states = [];
      globalThis.song.on("state", (s) => globalThis.states.push(s));
      // A tap's start and its end, each calling play(): what each said.
      globalThis.taps = [];
      const pad = document.querySelector("#pad");
      for (const type of ["touchstart", "touchend"]) {
        pad.addEventListener(type, () => {
          const said = globalThis.song.play().then(
            () => "",
            (e) => String(e?.message ?? e),
          );
          globalThis.taps.push({ type, said });
        });
      }
      return { session: navigator.audioSession.type, activation: navigator.userActivation.isActive };
    } catch (e) {
      return { error: String(e?.message ?? e) };
    }
  });
  check(!opened.error && opened.session === "auto" && opened.activation === false, `the starter opens, with no user activation yet, the audio session "auto" (${JSON.stringify(opened)})`);

  // WEB-18: a tap's start refuses, its end plays.
  await p.touchscreen.tap(150, 100);
  const tapped = await ev(async () => {
    await globalThis.until(() => globalThis.taps.length === 2);
    const said = await Promise.all(globalThis.taps.map(async (t) => ({ type: t.type, said: await t.said })));
    const play = await globalThis.until(() => globalThis.states.find((s) => s.why === "play"));
    const time = await globalThis.until(() => globalThis.states.find((s) => s.why === "time"));
    return { said, play: !!play, time: !!time, context: globalThis.tap(globalThis.song).context?.state, session: navigator.audioSession.type };
  });
  const start = tapped.said.find((t) => t.type === "touchstart");
  const end = tapped.said.find((t) => t.type === "touchend");
  check(start?.said === TOUCHSTART, `play() from touchstart is refused in words: "${start?.said}"`);
  check(end?.said === "" && tapped.play && tapped.time && tapped.context === "running", `play() from the touchend of the same tap plays: ${JSON.stringify(tapped)}`);
  check(tapped.session === "playback", `play() set the audio session's type to "playback": "${tapped.session}"`);

  // WEB-19: hidden, the context is suspended and the worklet reads nothing; shown, it goes on.
  // A second heard before the hide.
  const before = await ev(async () => {
    const t = globalThis.tap(globalThis.song);
    await globalThis.until(() => t.state()?.read >= t.context.sampleRate, 5000);
    return { read: t.state()?.read, states: globalThis.states.length };
  });
  await hide();
  const hidden = await ev(async () => {
    const ctx = globalThis.tap(globalThis.song).context;
    await globalThis.until(() => ctx.state === "suspended", 3000);
    await new Promise((r) => setTimeout(r, 100));
    const last = globalThis.states.filter((s) => s.why === "time").at(-1);
    const read = globalThis.tap(globalThis.song).state()?.read;
    await new Promise((r) => setTimeout(r, 1000));
    return { visibility: document.visibilityState, context: ctx.state, read, readAfter: globalThis.tap(globalThis.song).state()?.read, last: last?.seconds, times: globalThis.states.filter((s) => s.why === "time").length };
  });
  check(hidden.visibility === "hidden" && hidden.context === "suspended", `hidden, the song's context is suspended: ${hidden.visibility}, ${hidden.context}`);
  check(hidden.read === hidden.readAfter && hidden.read >= before.read && before.read > 0, `and the worklet reads nothing for a second: ${hidden.read} frames read, then ${hidden.readAfter} (${before.read} a moment before the hide)`);
  await show();
  const shown = await ev(async (last) => {
    const ctx = globalThis.tap(globalThis.song).context;
    await globalThis.until(() => ctx.state === "running", 3000);
    const n = globalThis.states.length;
    const next = await globalThis.until(() => globalThis.states.slice(n).find((s) => s.why === "time"), 3000);
    return { visibility: document.visibilityState, context: ctx.state, seconds: next?.seconds, last };
  }, hidden.last);
  // The song goes on from where it paused: the next `time` state is the one after the last before the
  // hide, 0.1 s of song on and a block or two, where the 1.1 s hidden would have moved it on more.
  check(shown.visibility === "visible" && shown.context === "running", `shown again, it runs: ${shown.visibility}, ${shown.context}`);
  check(shown.seconds > shown.last && shown.seconds - shown.last < 0.3, `and the song goes on from where it paused: ${shown.last?.toFixed(3)} s told before the hide, ${shown.seconds?.toFixed(3)} s after it`);

  // { hidden: "play" }: a second song plays on while the page is hidden.
  await ev(async () => {
    const { open } = await import("/js/index.mjs");
    // A type the page chose itself, which play() keeps.
    navigator.audioSession.type = "ambient";
    globalThis.on = await open("/bundles/templates-starter/", { hidden: "play" });
    document.querySelector("#pad").onclick = () => (globalThis.onPlayed = globalThis.on.play());
  });
  await p.click("#away");
  await p.click("#pad");
  const playing = await ev(async () => {
    await globalThis.onPlayed;
    const t = globalThis.tap(globalThis.on);
    const ran = await globalThis.until(() => t.state()?.filled && t.context.state === "running", 5000);
    return { ran: !!ran, session: navigator.audioSession.type };
  });
  check(playing.session === "ambient", `play() keeps a type of the audio session the page chose: "${playing.session}"`);
  await hide();
  const playsOn = await ev(async () => {
    const t = globalThis.tap(globalThis.on);
    const first = globalThis.tap(globalThis.song).context;
    await globalThis.until(() => first.state === "suspended", 3000);
    const read = t.state().read;
    await new Promise((r) => setTimeout(r, 500));
    return { visibility: document.visibilityState, context: t.context.state, moved: t.state().read - read, other: first.state };
  });
  await show();
  check(playing.ran && playsOn.visibility === "hidden" && playsOn.context === "running" && playsOn.moved > 0 && playsOn.other === "suspended", `a song opened with { hidden: "play" } plays on while the page is hidden (its worklet read ${playsOn.moved} frames in 0.5 s; the other song's context is ${playsOn.other})`);
  await ev(async () => {
    await globalThis.on.close();
    document.querySelector("#pad").onclick = null;
  });

  // WEB-19: suspended from outside while it plays, resumed by a click, a key, a touchend, a show.
  const outside = async (how, act) => {
    await ev(async () => {
      const ctx = globalThis.tap(globalThis.song).context;
      await globalThis.until(() => ctx.state === "running", 3000);
      await ctx.suspend();
    });
    const still = await ev(async () => {
      await new Promise((r) => setTimeout(r, 300));
      return globalThis.tap(globalThis.song).context.state;
    });
    await act();
    const after = await ev(async () => {
      const ctx = globalThis.tap(globalThis.song).context;
      await globalThis.until(() => ctx.state === "running", 3000);
      return ctx.state;
    });
    check(still === "suspended" && after === "running", `a context suspended from outside while the song plays stays so (${still}) until ${how}: then ${after}`);
  };
  await outside("a click", () => p.click("#away"));
  await outside("a key", () => p.keyboard.press("KeyA"));
  await outside("a touchend", () => p.touchscreen.tap(600, 500));
  await outside("the page is shown again", async () => {
    await hide();
    await sleep(200);
    await show();
  });

  // Not once the song is stopped: a page's own silence stays.
  const stopped = await ev(async () => {
    const s = globalThis.song;
    const n = globalThis.states.length;
    s.stop();
    await globalThis.until(() => globalThis.states.slice(n).find((x) => x.why === "stop"));
    await globalThis.tap(s).context.suspend();
    return globalThis.tap(s).context.state;
  });
  await p.click("#away");
  const stays = await ev(async () => {
    await new Promise((r) => setTimeout(r, 500));
    return globalThis.tap(globalThis.song).context.state;
  });
  check(stopped === "suspended" && stays === "suspended", `a context suspended while the song is stopped stays so after a click: ${stays}`);

  // A page's own context, after close(): nothing of the song's listens any more.
  const closed = await ev(async () => {
    const { open } = await import("/js/index.mjs");
    const context = new AudioContext();
    globalThis.own = context;
    const s = await open("/bundles/templates-starter/", { context });
    document.querySelector("#pad").onclick = () => (globalThis.ownPlayed = s.play().then(() => s.close()));
    return context.state;
  });
  await p.click("#pad");
  const afterClose = await ev(async () => {
    await globalThis.ownPlayed;
    const ctx = globalThis.own;
    await globalThis.until(() => ctx.state === "running", 3000);
    await ctx.suspend();
    return ctx.state;
  });
  await p.click("#away");
  await hide();
  await show();
  const ownState = await ev(async () => {
    await new Promise((r) => setTimeout(r, 500));
    return globalThis.own.state;
  });
  check(afterClose === "suspended" && ownState === "suspended", `after close(), the page's own context is the page's: suspended by it (${afterClose}; it was ${closed} as made), it stays so through a click, a hide and a show (${ownState})`);
  check(errors.length === 0, `no error on the page or in its Workers${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} finally {
  await browser.close();
  await new Promise((r) => {
    server.close(r);
    server.closeAllConnections();
  });
}
const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
