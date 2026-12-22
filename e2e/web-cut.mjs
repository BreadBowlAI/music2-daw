// A web bundle that keeps of each recording only what the song's notes reach (the web packs note,
// track `web-trim`; WEB-55 to WEB-57). On a static server of its own, a page imports
// core/web/js/index.mjs and opens core/session/tests/fixtures/pack-cut's web bundle, which holds the
// first part of two of the test pack's recordings and leaves a third out, in headless Chrome:
//   - its credits (WEB-59): the test pack's line, CC BY 4.0, asks for a credit and says it was cut;
//     std's asks for none;
//   - its track says `cut`, and the page refuses what could read past the cut, at the call, in
//     WEB-57's words: a feed's open (`song.feed` and the relay's `open`), and a `set` that raises the
//     sampler's release or tune; one that lowers them, or keeps them, is taken;
//   - the song as written plays to the record's bits (the web suites hold that; here `render()`);
//   - a miss made on purpose (the same bundle, its WAV cut to 1,000 frames where the notes read
//     19,386, its manifest and hashes made to match) is told once, as `asset.cut` in words that name
//     the track and say how to export it whole, while the song plays on; and `render()` fails in
//     those words;
//   - the memory its recordings will hold (WEB-58), counted from the manifest, which says format 2
//     and each recording's bits: over the page's `maxMemory`, it is refused in words before any of
//     its files but the manifest is fetched; at it, it opens;
//   - no error on the page or in its Worker.
//
//   node e2e/web-cut.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { bundles, check, counts, open, record, serve } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const SONG = "core-session-tests-fixtures-pack-cut";
const SHORT = "pack-cut-short";
const WAV = "packs/@test/recorded/0.1.0/samples/long-low.wav";
const RELEASE = "tracks/keys.ts#1/@release";
const TUNE = "tracks/keys.ts#1/@tune";
const RAISE = "in this bundle, and its recordings are cut to fit it: it can go lower, not higher. Export with --whole keys to raise it.";
const FEED =
  "Keys play recordings this bundle holds only in part: the notes the song plays. A feed could play others, so it can't open on Keys here. Export with --whole keys to feed it any note.";
const MISSED =
  "Keys read a recording past the part this bundle holds of it (@test/recorded:samples/long-low.wav), so it was silent there. That is a bug in music2's export: please report it. Export with --whole keys to keep its recordings whole.";

const dir = bundles(CLI, path.join(ROOT, "web-cut"), ["core/session/tests/fixtures/pack-cut"]);
// A miss made on purpose: the same bundle, its WAV cut to its first 1,000 frames, as an export
// whose reach was wrong would cut it, its manifest saying so and naming the bytes by their hash.
{
  fs.cpSync(path.join(dir, SONG), path.join(dir, SHORT), { recursive: true });
  const file = path.join(dir, SHORT, WAV);
  const bytes = fs.readFileSync(file).subarray(0, 44 + 2 * 1000);
  fs.writeFileSync(file, bytes);
  const m = JSON.parse(fs.readFileSync(path.join(dir, SHORT, "m2web.json"), "utf8"));
  m.recordings.find((r) => r.path === WAV).kept = 1000;
  Object.assign(m.files.find((f) => f.path === WAV), { size: bytes.length, sha256: `sha256:${createHash("sha256").update(bytes).digest("hex")}` });
  fs.writeFileSync(path.join(dir, SHORT, "m2web.json"), JSON.stringify(m, null, 2));
}
const want = record();

const server = await serve({ engine: ENGINE, bundles: dir });
const errors = [];
const { browser, page } = await open(server.url, errors);
const ev = (f, ...args) => page.evaluate(f, ...args);
try {
  // 1. What a page refuses on a cut track, and what it takes.
  const got = await ev(
    async (song, release, tune) => {
      const { open } = await import("/js/index.mjs");
      const s = await open(`/bundles/${song}/`, { cache: false });
      const said = (f) => {
        try {
          f();
          return "taken";
        } catch (e) {
          return String(e?.message ?? e);
        }
      };
      const out = { tracks: s.tracks, credits: s.credits };
      out.feed = await s.feed("keys").then(() => "opened", (e) => String(e?.message ?? e));
      out.relay = await s.feeds.handle("open", { track: "keys", as: "Claude" });
      out.status = await s.feeds.handle("status", {});
      out.release = [said(() => s.set(release, 0.5)), said(() => s.set(release, 0.3)), said(() => s.set(release, 0.1))];
      out.tune = [said(() => s.set(tune, 1)), said(() => s.set(tune, 0)), said(() => s.set(tune, -2))];
      const r = await s.render();
      const wav = new Uint8Array(await r.wav().arrayBuffer());
      out.render = Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", wav)), (b) => b.toString(16).padStart(2, "0")).join("");
      await s.close();
      return out;
    },
    SONG,
    RELEASE,
    TUNE,
  );
  check(got.tracks?.[0]?.cut === true, `the song's track says cut: ${JSON.stringify(got.tracks)}`);
  // WEB-59: a line per pack it gives out, from the manifest: the test pack (CC BY 4.0, cut) asks for
  // a credit; std, whose code alone it carries, doesn't, and has no authors on record.
  const std = JSON.parse(fs.readFileSync(path.join(dir, SONG, "m2web.json"), "utf8")).packs.find((p) => p.name === "std");
  const credits = [
    { name: "@test/recorded", version: "0.1.0", authors: "music2", license: "CC-BY-4.0", credit: true, cut: true },
    { name: "std", version: std?.version, authors: null, license: "MIT OR Apache-2.0", credit: false, cut: false },
  ];
  check(JSON.stringify(got.credits) === JSON.stringify(credits), `song.credits is a line per pack, the CC BY one asking for a credit: ${JSON.stringify(got.credits)}`);
  check(got.feed === FEED, `song.feed("keys") is refused in WEB-57's words: "${got.feed}"`);
  check(got.relay?.error === FEED && JSON.stringify(got.status?.feeds) === "[]", `the relay's open is refused so too, and no feed opens: ${JSON.stringify(got.relay)}`);
  check(
    JSON.stringify(got.release) === JSON.stringify([`Keys's release is 0.3 s ${RAISE}`, "taken", "taken"]),
    `release raised to 0.5 s is refused in words, 0.3 and 0.1 are taken: ${JSON.stringify(got.release)}`,
  );
  check(
    JSON.stringify(got.tune) === JSON.stringify([`Keys's tune is 0 semitones ${RAISE}`, "taken", "taken"]),
    `tune raised to 1 is refused in words, 0 and -2 are taken: ${JSON.stringify(got.tune)}`,
  );
  check(got.render === want.get(`${SONG}.wav`), `render() of the cut bundle is the record's file (${got.render?.slice(0, 12)})`);

  // 2. A miss made on purpose: told once while the song plays on, and render() fails in its words.
  const missed = await ev(async (song) => {
    const { open } = await import("/js/index.mjs");
    const context = new AudioContext();
    const s = await open(`/bundles/${song}/`, { cache: false, context });
    const faults = [];
    let times = 0;
    s.on("fault", (f) => faults.push(f));
    s.on("state", (st) => {
      if (st.why === "time") times++;
    });
    await s.play();
    // Seconds of the context's own time (WEB-21: a stand-in device needn't keep the wall clock's
    // pace; on GitHub's Mac, Firefox's ran 3.5 times slower), or 30 s of the wall's.
    const later = async (seconds, done = () => false) => {
      const [t0, end] = [performance.now(), context.currentTime + seconds];
      while (performance.now() - t0 < 30_000 && context.currentTime < end && !done()) await new Promise((r) => setTimeout(r, 20));
    };
    await later(4, () => faults.length && times > 20);
    // Past the first note, which misses, the rest plays on: more of its notes read past the part.
    await later(1.5);
    s.stop();
    const after = times;
    const render = await s.render().then(() => "rendered", (e) => String(e?.message ?? e));
    await s.close();
    await context.close();
    return { faults, times: after, render };
  }, SHORT);
  check(
    missed.faults.length === 1 && missed.faults[0].code === "asset.cut" && missed.faults[0].words === MISSED,
    `a read past the part the bundle holds is told once, as asset.cut, in words: ${JSON.stringify(missed.faults)}`,
  );
  check(missed.times > 20, `the song plays on after it (${missed.times} time states)`);
  check(missed.render === MISSED, `render() fails in those words: "${missed.render}"`);

  // 3. WEB-58: what its recordings will hold, counted from the manifest before any fetch.
  const m = JSON.parse(fs.readFileSync(path.join(dir, SONG, "m2web.json"), "utf8"));
  check(m.format === 2 && m.recordings.length === 3 && m.recordings.every((r) => r.bits === 16), `the manifest says format 2 and each recording's bits: ${m.format}, ${JSON.stringify(m.recordings.map((r) => r.bits))}`);
  const need = m.recordings.reduce((a, r) => a + r.kept * Math.min(r.channels, 2) * (r.bits <= 16 ? 2 : 4), 0);
  const words = (b) => (b < 1000 ? `${b} bytes` : b < 1e6 ? `${Math.round(b / 1000)} KB` : `${(b / 1e6).toFixed(1).replace(/\.0$/, "")} MB`);
  const opening = (most) =>
    ev(async (song, most) => {
      const { open } = await import("/js/index.mjs");
      return open(`/bundles/${song}/`, { cache: false, maxMemory: most }).then(
        async (s) => (await s.close(), "opened"),
        (e) => String(e?.message ?? e),
      );
    }, SONG, most);
  server.served.length = 0;
  const half = Math.floor(need / 2);
  const over = await opening(half);
  const fetched = server.served.filter((u) => u.startsWith(`/bundles/${SONG}/`) && u !== `/bundles/${SONG}/m2web.json`);
  check(over === `This song needs ${words(need)} of memory to play; this page allows ${words(half)}.`, `over maxMemory, refused in words: "${over}"`);
  check(fetched.length === 0, `before any file but the manifest is fetched: ${fetched.length ? fetched.join(", ") : "none"}`);
  check((await opening(need)) === "opened", `at maxMemory (${need} bytes) it opens`);
  check(errors.length === 0, `no error on the page or in its Worker${errors.length ? `: ${errors.join(" | ")}` : ""}`);
} finally {
  await browser.close();
  await server.stop();
}
const { pass, fail } = counts();
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
