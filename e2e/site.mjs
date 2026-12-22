// The website (track `site`; SITE-1 to SITE-6): the front page and the guide under docs/, built
// from the tree as a release builds it from npm. @music2/web is installed in a scratch folder as
// npm would (core/web's files, the engine module as js/engine.wasm), and `ci/site.sh build` makes
// the site with it and the m2 this checkout built. It is served at its root, /, as GitHub
// Pages serves it (a folder's index.html; 404.html, with status 404, for what isn't there), and:
//   - the front page: its title, description, canonical address and card (Open Graph and
//     Twitter, the card a 1200 by 630 PNG); every link and file it names is there; its type is the
//     system's face, and Inter from the site itself where there's none; no request leaves the site;
//   - its demo (SITE-4): the songs load in the background; Play starts the sound from a click (the
//     browser's own rule), its context running and its time moving in the explore part; the hunter
//     held near sets danger and moves the music to its fight part, held far moves it back; a coin
//     plays its sound, and the last coin the stinger win; each call is the page's own;
//   - its song (SITE-7), the one in site/songs/: nothing of it is fetched before its player is in
//     view; in view it opens, its bar filling to the end, its title the song's; its lanes are its
//     tracks; it owes no credit and shows none; Play from a click plays it, the Worker's first 2 s
//     the offline render's, bit for bit; Mute sets a track's level to the mixer's bottom and back;
//     Play again pauses it. On a connection that asks to save data nothing of it is fetched, in
//     view, before Play, which opens and plays it; a browser with no AudioWorklet is told so in
//     words; and with the fixture pack-cut (on the test pack, CC BY 4.0) put in its place, the
//     credit song.credits asks for is shown, linked to its licence, and no other;
//   - at 390 pixels wide, as a phone, the front page, the guide and 404.html don't scroll sideways;
//   - the guide's start page: no error, the site's type, a link back to the front page;
//   - with the system set light the front page and the guide are white, and set dark, black;
//   - the front page's light/dark button turns it the other way from the system, a reload keeps
//     that, the guide follows (its own theme menu keeps the same choice), and turning it back to
//     the system's own forgets the choice;
//   - an old address (games.html#…) forwards to docs/games.html with its #heading, and links there
//     with no script; llms.txt is at the root; a missing page is 404.html, status 404;
//   - no error on any page or in its Workers.
//
//   node e2e/site.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import puppeteer from "puppeteer-core";
import { ids } from "../ci/mdlib.mjs";
import { real } from "./chrome.mjs";
import { installWeb } from "./vitelib.mjs";
import { REPO, bundles, check, counts } from "./weblib.mjs";

const [ROOT, HOME, CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const HERE = path.join(ROOT, "site");
const OUT = path.join(HERE, "out");
fs.rmSync(HERE, { recursive: true, force: true });
fs.mkdirSync(HERE, { recursive: true });
const { HOME: SITE_HOME } = await import("../ci/llms.mjs");
const BASE = new URL(SITE_HOME).pathname; // "/"

// ------------------------------------------------------------------------------------------ build
const web = installWeb(HERE, ENGINE);
const t0 = Date.now();
const built = spawnSync("bash", [path.join(REPO, "ci/site.sh"), "build", OUT, CLI, web], {
  cwd: REPO,
  env: { ...process.env, HOME },
  encoding: "utf8",
  maxBuffer: 64 << 20,
});
const said = `${built.stdout ?? ""}${built.stderr ?? ""}`;
fs.writeFileSync(path.join(HERE, "build.log"), said);
check(built.status === 0 && /every link and file there/.test(said), `ci/site.sh build makes the site, every link and file of its pages there, in ${((Date.now() - t0) / 1000).toFixed(0)} s (${built.status === 0 ? said.trim().split("\n").at(-1) : `exit ${built.status}: ${said.trim().split("\n").slice(-6).join(" | ")}`})`);
if (built.status !== 0) {
  console.log(`\n${counts().pass} passed, ${counts().fail} failed`);
  process.exit(1);
}

// ------------------------------------------------------------------------------------------ serve
const TYPES = { ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".wasm": "application/wasm", ".png": "image/png", ".svg": "image/svg+xml", ".ico": "image/x-icon", ".woff2": "font/woff2", ".txt": "text/plain; charset=utf-8", ".md": "text/markdown; charset=utf-8", ".xml": "application/xml", ".wav": "audio/wav", ".webp": "image/webp" };
/** The built site at BASE, as GitHub Pages serves it: a folder's index.html, and 404.html with
 * status 404 for anything that isn't there. */
/** Every path the server was asked for, in order. */
const served = [];
const server = http.createServer((req, res) => {
  const url = decodeURIComponent(new URL(req.url, "http://x").pathname);
  served.push(url);
  const notFound = () => res.writeHead(404, { "Content-Type": TYPES[".html"] }).end(fs.readFileSync(path.join(OUT, "404.html")));
  if (!url.startsWith(BASE) || url.split("/").includes("..")) return notFound();
  let file = path.join(OUT, url.slice(BASE.length));
  if (fs.existsSync(file) && fs.statSync(file).isDirectory()) {
    if (!url.endsWith("/")) return res.writeHead(301, { Location: `${url}/` }).end();
    file = path.join(file, "index.html");
  }
  if (!fs.existsSync(file) || !fs.statSync(file).isFile()) return notFound();
  const body = fs.readFileSync(file);
  res.writeHead(200, { "Content-Type": TYPES[path.extname(file)] ?? "application/octet-stream", "Content-Length": body.length });
  res.end(body);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const ORIGIN = `http://127.0.0.1:${server.address().port}`;
const AT = `${ORIGIN}${BASE}`;

const browser = await puppeteer.launch({ executablePath: real, args: ["--no-sandbox", "--autoplay-policy=user-gesture-required"] });
const errors = [];
const outside = [];
/** A page whose errors (and its Workers') go to `errors`, and each request that leaves the site to
 * `outside`. */
async function page({ phone = false } = {}) {
  const p = await browser.newPage();
  if (phone) await p.setViewport({ width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
  else await p.setViewport({ width: 1440, height: 900 });
  p.on("console", (m) => m.type() === "error" && errors.push(`${p.url()}: ${m.text()}`));
  p.on("pageerror", (e) => errors.push(`${p.url()}: ${e}`));
  p.on("workercreated", (w) => w.on("console", (m) => m.type() === "error" && errors.push(`Worker: ${m.text()}`)));
  p.on("request", (r) => {
    const u = r.url();
    if (!u.startsWith(ORIGIN) && !u.startsWith("data:") && !u.startsWith("blob:")) outside.push(u);
  });
  return p;
}
/** Each link and file of the page's own site that `p` names, and the status each answers. */
async function named(p) {
  const urls = await p.evaluate(() =>
    [...document.querySelectorAll("a[href], link[href], script[src], img[src], source[src]")]
      .map((e) => e.href || e.src)
      .filter((u) => u.startsWith(location.origin))
      .map((u) => u.split("#")[0]),
  );
  const out = [];
  for (const u of [...new Set(urls)]) out.push({ u, status: (await fetch(u)).status });
  return out;
}
const sideways = (p) => p.evaluate(() => ({ wide: Math.max(document.documentElement.scrollWidth, document.body.scrollWidth), view: window.innerWidth }));
const until = async (f, ms) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await f()) return true;
    await new Promise((r) => setTimeout(r, 50));
  }
  return f();
};

try {
  // ------------------------------------------------------------------------------- the front page
  const front = await page();
  await front.goto(AT, { waitUntil: "load" });
  const meta = await front.evaluate(() => {
    const m = (sel) => document.querySelector(sel)?.getAttribute("content") ?? null;
    return {
      title: document.title,
      description: m('meta[name="description"]'),
      canonical: document.querySelector('link[rel="canonical"]')?.href ?? null,
      ogTitle: m('meta[property="og:title"]'),
      ogImage: m('meta[property="og:image"]'),
      ogUrl: m('meta[property="og:url"]'),
      twitter: m('meta[name="twitter:card"]'),
      twitterImage: m('meta[name="twitter:image"]'),
      icon: document.querySelector('link[rel="icon"]')?.href ?? null,
    };
  });
  const card = `${SITE_HOME}assets/card.png`;
  check(
    /music2/.test(meta.title) && (meta.description ?? "").length >= 50 && meta.canonical === SITE_HOME && meta.ogUrl === SITE_HOME && meta.ogTitle && meta.ogImage === card && meta.twitter === "summary_large_image" && meta.twitterImage === card && meta.icon,
    `the front page has its title, description, canonical address and card (${JSON.stringify(meta)})`,
  );
  const png = fs.readFileSync(path.join(OUT, "assets/card.png"));
  check(png.readUInt32BE(16) === 1200 && png.readUInt32BE(20) === 630, `the card is a 1200 by 630 PNG (${png.readUInt32BE(16)} by ${png.readUInt32BE(20)})`);
  const frontFiles = await named(front);
  const missing = frontFiles.filter((f) => f.status !== 200);
  check(frontFiles.length >= 10 && missing.length === 0, `every link and file of the front page is there: ${frontFiles.length}${missing.length ? `, missing ${missing.map((f) => `${f.u} (${f.status})`).join(", ")}` : ""}`);
  // SITE-3: the system's own face on an Apple device, where Inter isn't fetched; Inter elsewhere.
  // Chrome on a Mac says BlinkMacSystemFont's name as "system-ui".
  const mac = process.platform === "darwin";
  const face = mac ? /^-apple-system, (BlinkMacSystemFont|"?system-ui"?)/ : /^-apple-system, BlinkMacSystemFont/;
  const fonts = await front.evaluate(async () => {
    await document.fonts.ready;
    return { faces: [...document.fonts].map((f) => `${f.family.replace(/"/g, "")} ${f.status}`), family: getComputedStyle(document.body).fontFamily };
  });
  check(
    face.test(fonts.family) && fonts.faces.length > 0 && fonts.faces.every((f) => (mac ? f === "Inter unloaded" : f.startsWith("Inter "))) && (mac || fonts.faces.includes("Inter loaded")),
    `its type is the system's face, ${mac ? "as here, and Inter isn't fetched" : "and Inter from the site itself where there's none, as here"} (${fonts.faces.join(", ")}; ${fonts.family})`,
  );

  // --------------------------------------------------------------------------------- the demo
  const loaded = await front.waitForFunction(() => globalThis.demo?.audio, { timeout: 60_000 }).then(
    () => "",
    (e) => `not in 60 s (${e.message}): ${errors.join(" | ")}`,
  );
  // Nothing plays before Play: the page makes no call, and the music tells no playing state.
  const before = await front.evaluate(async () => {
    const d = globalThis.demo;
    d.states = [];
    d.audio.music.on("state", (s) => d.states.push(s));
    d.hold(400);
    await new Promise((r) => setTimeout(r, 600));
    return { calls: d.calls.length, playing: d.states.filter((s) => s.playing).length, sounds: d.audio.sounds, parts: d.audio.music.parts.map((p) => p.name), button: document.querySelector("#play")?.textContent.trim() };
  }).catch((e) => ({ error: String(e) }));
  check(!loaded && before.calls === 0 && before.playing === 0 && JSON.stringify(before.sounds) === JSON.stringify(["coin", "explosion", "hit", "jump"]) && JSON.stringify(before.parts) === JSON.stringify(["explore", "fight"]), `the demo's songs load in the background, and nothing plays before Play (${before.calls} calls, ${before.playing} playing states in 0.6 s): its sounds ${before.sounds}, its parts ${before.parts}, Play says "${before.button}"${loaded ? `: ${loaded}` : ""}`);
  if (loaded) throw new Error(loaded);
  await front.click("#play");
  const playing = await front.evaluate(async () => {
    const d = globalThis.demo;
    const until = async (f, ms) => {
      const end = performance.now() + ms;
      while (!f() && performance.now() < end) await new Promise((r) => setTimeout(r, 20));
      return f();
    };
    await until(() => d.states.filter((s) => s.why === "time").length >= 5, 20_000);
    const times = d.states.filter((s) => s.why === "time").map((s) => s.beat);
    return { running: d.audio.context.state, times, part: d.states.at(-1)?.part, calls: d.calls.slice() };
  });
  const moving = playing.times.length >= 5 && playing.times.every((b, i) => i === 0 || b > playing.times[i - 1]);
  check(playing.running === "running" && moving && playing.part === "explore" && playing.calls.some((c) => c.startsWith("audio.music.play(")), `Play starts the sound from a click: the context ${playing.running}, ${playing.times.length} time states to beat ${playing.times.at(-1)?.toFixed(2)}, in its explore part (${playing.calls.at(-1)})`);

  const near = await front.evaluate(async () => {
    const d = globalThis.demo;
    const until = async (f, ms) => {
      const end = performance.now() + ms;
      while (!f() && performance.now() < end) await new Promise((r) => setTimeout(r, 20));
      return f();
    };
    const danger = () => d.audio.music.controls.find((c) => c.id === "danger")?.value;
    d.hold(60);
    await until(() => danger() > 0.7, 5000);
    const set = danger();
    const fight = await until(() => d.states.some((s) => s.why === "moved" && s.part === "fight"), 10_000);
    const landed = d.states.find((s) => s.why === "moved" && s.part === "fight");
    d.hold(400);
    const back = await until(() => d.states.some((s) => s.why === "moved" && s.part === "explore"), 10_000);
    await until(() => danger() === 0, 5000);
    return { set, fight: fight && { beat: landed.beat, loop: landed.loop }, back, calm: danger(), calls: d.calls.slice() };
  });
  check(near.set > 0.7 && near.calls.some((c) => /^audio\.music\.set\("danger", 0\.[7-9]\d*/.test(c)), `the hunter near: the page sets danger (${near.set?.toFixed(2)}), and shows the call`);
  check(near.fight?.loop?.start === 16 && near.fight.loop.end === 32 && near.calls.includes('audio.music.to("fight", { at: "bar" })'), `the music moves to its fight part, on its marker, looping it (${JSON.stringify(near.fight)})`);
  check(near.back && near.calm === 0 && near.calls.includes('audio.music.to("explore", { at: "bar" })'), `the hunter far: danger ${near.calm}, and the music moves back to explore`);

  const coins = await front.evaluate(async () => {
    const d = globalThis.demo;
    const n = d.coins();
    const from = d.calls.length;
    for (let i = 0; i < n; i++) {
      d.take(i);
      await new Promise((r) => setTimeout(r, 120));
    }
    await new Promise((r) => setTimeout(r, 200));
    return { n, calls: d.calls.slice(from), played: d.played.slice() };
  });
  const coinCalls = coins.calls.filter((c) => c === 'audio.play("coin")').length;
  check(coins.n >= 3 && coinCalls === coins.n && coins.played.filter((x) => x === "coin").length === coins.n, `each coin plays the coin sound (${coins.n} coins, ${coinCalls} calls)`);
  check(coins.calls.includes('audio.music.stinger("win", { at: "bar" })') && coins.calls.includes('audio.play("explosion")'), `the last coin plays the stinger win and the explosion (${coins.calls.slice(-3).join("; ")})`);
  // ------------------------------------------------------------------------------ the song
  // SITE-7: the one song in site/songs/, as ci/site.sh exported it.
  const SONG = `${BASE}music/song/`;
  const MADE = JSON.parse(fs.readFileSync(path.join(OUT, "music/song/m2web.json"), "utf8"));
  const sorted = (xs) => JSON.stringify([...xs].sort());
  const TRACKS = MADE.tracks.filter((t) => t.lanes.some((l) => l.kind === "notes") && !t.stinger).map((t) => t.label);
  const fetched = () => served.filter((u) => u.startsWith(SONG));
  const unseen = await front.evaluate(() => ({ state: globalThis.player?.state, top: document.querySelector("#song").getBoundingClientRect().top, view: innerHeight }));
  check(unseen.top > unseen.view && unseen.state === "waiting" && fetched().length === 0, `the song's player is below the first screen (${Math.round(unseen.top)} px, the view ${unseen.view}), and nothing of the song is fetched before it is seen (${fetched().length} files; ${unseen.state})`);
  await front.evaluate(() => document.querySelector("#song").scrollIntoView({ block: "center" }));
  const opened = await front.waitForFunction(() => globalThis.player?.song || globalThis.player?.error, { timeout: 60_000 }).then(
    () => front.evaluate(() => globalThis.player.error ?? ""),
    (e) => `not in 60 s (${e.message})`,
  );
  const shown = await front.evaluate(() => {
    const p = globalThis.player;
    const bar = document.querySelector("#song-load");
    return {
      name: p.song?.name,
      title: document.querySelector("#song-title")?.textContent,
      progress: p.progress,
      bar: bar?.getAttribute("aria-valuenow"),
      fill: bar ? getComputedStyle(bar).getPropertyValue("--done").trim() : null,
      lanes: [...document.querySelectorAll("#song-lanes .row .label")].map((e) => e.textContent),
      credits: p.song?.credits ?? [],
      shown: !document.querySelector("#song-credits")?.hidden,
      button: document.querySelector("#song-play")?.disabled,
    };
  });
  const files = fetched();
  check(!opened && shown.name === MADE.song.name && shown.title === MADE.song.name && files.includes(`${SONG}m2web.json`) && files.length >= MADE.files.length + 1, `in view, the song opens, its title the song's: ${opened || `"${shown.name}", ${files.length} files fetched`}`);
  check(shown.progress?.total > 0 && shown.progress.done === shown.progress.total && shown.bar === "100" && shown.fill === "1", `its bar fills to the end as its bytes come (${JSON.stringify(shown.progress)}, aria-valuenow ${shown.bar}, --done ${shown.fill})`);
  check(shown.lanes.length === TRACKS.length && sorted(shown.lanes) === sorted(TRACKS) && shown.button === false, `a lane for each of its tracks, by its name: ${shown.lanes.join(", ")}; Play ready`);
  check(shown.credits.length > 0 && shown.credits.every((c) => !c.credit) && !shown.shown, `it owes no credit, and shows none (${shown.credits.map((c) => `${c.name} ${c.license}`).join("; ")})`);

  const frames = 2 * 48000;
  await front.evaluate((frames) => {
    const p = globalThis.player;
    const tap = p.song[Symbol.for("@music2/web tap")];
    p.states.length = 0;
    globalThis.capture = tap.capture(tap.latency + frames);
  }, frames);
  await front.click("#song-play");
  const heard = await front.evaluate(async (frames) => {
    const p = globalThis.player;
    const tap = p.song[Symbol.for("@music2/web tap")];
    const until = async (f, ms) => {
      const end = performance.now() + ms;
      while (!f() && performance.now() < end) await new Promise((r) => setTimeout(r, 20));
      return f();
    };
    await until(() => p.states.filter((s) => s.why === "time").length >= 5, 20_000);
    const [left, right, from] = await Promise.race([globalThis.capture, new Promise((r) => setTimeout(() => r([null, null, null]), 20_000))]);
    let differ = left ? -1 : -2;
    if (left) {
      const [sl, sr] = await tap.stream({ from: 0, frames });
      const bits = (a) => new Uint32Array(a.buffer, a.byteOffset, a.length);
      const [ll, lr, el, er] = [bits(left), bits(right), bits(sl), bits(sr)];
      for (let i = 0; i < frames && differ < 0; i++) if (ll[tap.latency + i] !== el[i] || lr[tap.latency + i] !== er[i]) differ = i;
    }
    const times = p.states.filter((s) => s.why === "time").map((s) => s.beat);
    return { running: tap.context?.state, from, differ, times, pressed: document.querySelector("#song-play").getAttribute("aria-pressed") };
  }, frames);
  const on = heard.times.length >= 5 && heard.times.every((b, i) => i === 0 || b > heard.times[i - 1]);
  check(heard.running === "running" && on && heard.pressed === "true" && heard.from === 0 && heard.differ === -1, `Play plays it from a click: the context ${heard.running}, ${heard.times.length} time states to beat ${heard.times.at(-1)?.toFixed(2)}, and the Worker's first 2 s are the render's bits${heard.differ === -1 ? "" : heard.differ === -2 ? ": nothing was captured" : `: frame ${heard.differ} differs`}`);

  const muting = await front.evaluate(async () => {
    const p = globalThis.player;
    const key = document.querySelector("#song-lanes .row").dataset.key;
    const level = () => p.song.controls.find((c) => c.label === `${key}.db`)?.value;
    const was = level();
    document.querySelector("#song-lanes .row [data-do=mute]").click();
    const muted = level();
    document.querySelector("#song-lanes .row [data-do=mute]").click();
    return { key, was, muted, back: level() };
  });
  check(typeof muting.was === "number" && muting.was > -60 && muting.muted === -60 && muting.back === muting.was, `Mute sets the track's level to the mixer's bottom and back: ${JSON.stringify(muting)}`);
  const stopped = await front.evaluate(async () => {
    const p = globalThis.player;
    document.querySelector("#song-play").click();
    const end = performance.now() + 5000;
    while (!p.states.some((s) => s.why === "stop") && performance.now() < end) await new Promise((r) => setTimeout(r, 20));
    return { stop: p.states.some((s) => s.why === "stop" && !s.playing), pressed: document.querySelector("#song-play").getAttribute("aria-pressed") };
  });
  check(stopped.stop && stopped.pressed === "false", `Play again pauses it (${JSON.stringify(stopped)})`);
  check(outside.length === 0, `no request leaves the site${outside.length ? `: ${outside.slice(0, 5).join(", ")}` : ""}`);
  await front.close();

  // A connection that asks to save data: nothing of the song until Play, which opens and plays it.
  {
    const p = await page();
    await p.evaluateOnNewDocument(() => Object.defineProperty(navigator, "connection", { value: { saveData: true } }));
    await p.goto(AT, { waitUntil: "load" });
    served.length = 0;
    await p.evaluate(() => document.querySelector("#song").scrollIntoView({ block: "center" }));
    await new Promise((r) => setTimeout(r, 1500));
    const before = { files: fetched().length, said: await p.evaluate(() => document.querySelector("#song-status").textContent) };
    await p.click("#song-play");
    const after = await p.waitForFunction(() => globalThis.player?.states?.some((s) => s.playing) || globalThis.player?.error, { timeout: 60_000 }).then(
      () => p.evaluate(() => globalThis.player.error ?? ""),
      (e) => `not in 60 s (${e.message})`,
    );
    check(before.files === 0 && /save data/.test(before.said) && !after && fetched().length > 0, `asked to save data, nothing of the song is fetched, in view, before Play (${before.files} files: "${before.said}"); Play opens and plays it${after ? `: ${after}` : ""}`);
    await p.close();
  }
  // A browser that can't play music2 is told so, in words.
  {
    const p = await page();
    await p.evaluateOnNewDocument(() => delete window.AudioWorkletNode);
    await p.goto(AT, { waitUntil: "load" });
    await p.evaluate(() => document.querySelector("#song").scrollIntoView({ block: "center" }));
    const said = await p.waitForFunction(() => globalThis.player?.error, { timeout: 30_000 }).then(
      () => p.evaluate(() => document.querySelector("#song-status").textContent),
      () => "",
    );
    check(said.includes("This browser can't play music2 songs: it has no AudioWorklet."), `a browser with no AudioWorklet is told so, in words: "${said}"`);
    await p.close();
  }
  // A song on a recorded pack whose licence asks for a credit, the fixture pack-cut, in its place:
  // the same page shows that credit, linked to its licence, and no other.
  {
    const made = bundles(CLI, path.join(HERE, "credited"), ["core/session/tests/fixtures/pack-cut"]);
    fs.renameSync(path.join(OUT, "music/song"), path.join(OUT, "music/the-song"));
    fs.cpSync(path.join(made, "core-session-tests-fixtures-pack-cut"), path.join(OUT, "music/song"), { recursive: true });
    const p = await page();
    await p.goto(AT, { waitUntil: "load" });
    await p.evaluate(() => document.querySelector("#song").scrollIntoView({ block: "center" }));
    const opened = await p.waitForFunction(() => globalThis.player?.song || globalThis.player?.error, { timeout: 60_000 }).then(
      () => p.evaluate(() => globalThis.player.error ?? ""),
      (e) => `not in 60 s (${e.message})`,
    );
    const got = await p.evaluate(() => ({
      credits: globalThis.player.song?.credits ?? [],
      said: document.querySelector("#song-credits").textContent.replace(/\s+/g, " ").trim(),
      shown: !document.querySelector("#song-credits").hidden,
      links: [...document.querySelectorAll("#song-credits a")].map((a) => a.href),
    }));
    const owed = got.credits.filter((c) => c.credit);
    const named = owed.every((c) => [c.name, c.version, c.authors, c.license.replace(/-/g, " ")].every((w) => got.said.includes(w)) && got.said.includes("cut by music2") === c.cut);
    check(
      !opened && got.shown && owed.length === 1 && owed[0].name === "@test/recorded" && named && !/\bstd\b/.test(got.said) && got.links.includes("https://creativecommons.org/licenses/by/4.0/"),
      `a song on a pack that asks for a credit (pack-cut) in its place: that credit is shown near the player, linked to its licence, and no other: "${got.said}"${opened ? `: ${opened}` : ""}`,
    );
    await p.close();
  }

  // ---------------------------------------------------------------------------- as a phone
  for (const [name, url] of [["the front page", AT], ["the guide's start page", `${AT}docs/`], ["404.html", `${AT}docs/no-such-page.html`]]) {
    const p = await page({ phone: true });
    await p.goto(url, { waitUntil: "load" });
    await new Promise((r) => setTimeout(r, 300));
    const w = await sideways(p);
    check(w.wide <= w.view, `${name} at 390 pixels wide scrolls only down (${w.wide} wide in ${w.view})`);
    await p.close();
  }

  // ---------------------------------------------------------------------------- the guide
  const guide = await page();
  await guide.goto(`${AT}docs/`, { waitUntil: "load" });
  const docs = await guide.evaluate(async () => {
    await document.fonts.ready;
    const home = [...document.querySelectorAll("a[href]")].find((a) => a.href === new URL("..", location.href).href);
    return { title: document.title, home: Boolean(home), font: getComputedStyle(document.body).fontFamily };
  });
  check(docs.home && face.test(docs.font) && /Inter/.test(docs.font), `the guide's start page has the site's type and a link back to the front page (${docs.title}; ${docs.font})`);
  const guideFiles = await named(guide);
  const guideMissing = guideFiles.filter((f) => f.status !== 200);
  check(guideMissing.length === 0, `every link and file of the guide's start page is there: ${guideFiles.length}${guideMissing.length ? `, missing ${guideMissing.map((f) => `${f.u} (${f.status})`).join(", ")}` : ""}`);
  await guide.close();

  // ------------------------------------------------------------------------- light and dark
  const grounds = [];
  for (const scheme of ["light", "dark"]) {
    for (const url of [AT, `${AT}docs/`]) {
      const p = await page();
      await p.emulateMediaFeatures([{ name: "prefers-color-scheme", value: scheme }]);
      await p.goto(url, { waitUntil: "load" });
      grounds.push(`${scheme} ${url.endsWith("docs/") ? "guide" : "front"} ${await p.evaluate(() => {
        const bg = (e) => getComputedStyle(e).backgroundColor;
        return bg(document.body) === "rgba(0, 0, 0, 0)" ? bg(document.documentElement) : bg(document.body);
      })}`);
      await p.close();
    }
  }
  check(
    JSON.stringify(grounds) === JSON.stringify(["light front rgb(255, 255, 255)", "light guide rgb(255, 255, 255)", "dark front rgb(0, 0, 0)", "dark guide rgb(0, 0, 0)"]),
    `with the system set light the front page and the guide are white, and set dark, black (${grounds.join("; ")})`,
  );

  const flips = [];
  for (const scheme of ["light", "dark"]) {
    const p = await page();
    await p.emulateMediaFeatures([{ name: "prefers-color-scheme", value: scheme }]);
    const ground = () => p.evaluate(() => {
      const bg = (e) => getComputedStyle(e).backgroundColor;
      return bg(document.body) === "rgba(0, 0, 0, 0)" ? bg(document.documentElement) : bg(document.body);
    });
    await p.goto(AT, { waitUntil: "load" });
    const button = await p.evaluate(() => {
      const b = document.querySelector("#theme");
      return b && !b.hidden && b.getBoundingClientRect().width > 0 ? `${b.getAttribute("aria-label")} ${b.getAttribute("aria-pressed")}` : "none";
    });
    if (button === "none") { flips.push(`${scheme}: no button`); await p.close(); continue; }
    await p.click("#theme");
    const turned = await ground();
    await p.reload({ waitUntil: "load" });
    const kept = await ground();
    await p.goto(`${AT}docs/`, { waitUntil: "load" });
    const guide = await ground();
    await p.goto(AT, { waitUntil: "load" });
    await p.click("#theme");
    const back = await ground();
    const left = await p.evaluate(() => localStorage.getItem("mdbook-theme"));
    await p.evaluate(() => localStorage.clear());
    flips.push(`${scheme}: ${button}, turned ${turned}, kept ${kept}, guide ${guide}, back ${back}, stored ${left}`);
    await p.close();
  }
  check(
    JSON.stringify(flips) === JSON.stringify([
      "light: Dark mode false, turned rgb(0, 0, 0), kept rgb(0, 0, 0), guide rgb(0, 0, 0), back rgb(255, 255, 255), stored null",
      "dark: Dark mode true, turned rgb(255, 255, 255), kept rgb(255, 255, 255), guide rgb(255, 255, 255), back rgb(0, 0, 0), stored null",
    ]),
    `the light/dark button turns the front page the other way from the system, a reload keeps it, the guide follows, and turning it back forgets the choice (${flips.join("; ")})`,
  );

  // ---------------------------------------------------------------------- old addresses, 404
  const heading = [...ids(fs.readFileSync(path.join(REPO, "docs/guide/games.md"), "utf8").split("\n"))][1];
  const old = await page();
  await old.goto(`${AT}games.html#${heading}`, { waitUntil: "load" });
  const went = await until(async () => old.url() === `${AT}docs/games.html#${heading}`, 5000);
  check(went, `an old address, games.html#${heading}, forwards to docs/games.html#${heading} (${old.url()})`);
  await old.close();
  const stub = fs.readFileSync(path.join(OUT, "games.html"), "utf8");
  check(/<a href="docs\/games\.html">/.test(stub) && /http-equiv="refresh"/.test(stub), "and it links there, and refreshes there, with no script");
  const llms = await fetch(`${AT}llms.txt`);
  const llmsText = await llms.text();
  check(llms.status === 200 && llmsText === fs.readFileSync(path.join(OUT, "docs/llms.txt"), "utf8") && llmsText.includes(`${SITE_HOME}docs/games.md`), `llms.txt is at the site's root, the guide's own, naming its pages under docs/`);
  const lost = await fetch(`${AT}no/such/page`);
  const lostText = await lost.text();
  const four = await page();
  await four.goto(`${AT}no/such/page`, { waitUntil: "load" });
  const fourFiles = await named(four);
  await four.close();
  check(lost.status === 404 && /music2/.test(lostText) && fourFiles.length > 0 && fourFiles.every((f) => f.status === 200), `a missing page is 404.html, status ${lost.status}, its links and files there from any depth (${fourFiles.length})`);

  // A missing page is a 404 the browser itself reports: that one line isn't the page's error.
  const bad = errors.filter((e) => !/no\/such\/page|no-such-page/.test(e) || !/status of 404/.test(e));
  check(bad.length === 0, `no error on any page or in its Workers${bad.length ? `: ${bad.slice(0, 5).join(" | ")}` : ""}`);
} finally {
  await browser.close();
  server.close();
  server.closeAllConnections();
}
const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
