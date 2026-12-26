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
//   - a song with a bend up of 12 (WEB-55, FMT-26): the same song, three of its notes going up an octave.
//     Its bundle keeps more of the recording they play, plays through with no miss, and `render()` is
//     the file `m2 render` writes of it;
//   - a bend that starts a quarter of a sample after its note (WEB-55, RENDER-44), on a sampler that isn't
//     told the bend and so plays the next key's recording: the bundle holds a part of that one and
//     leaves out the two no note plays, plays through with no miss, and `render()` is the app's file;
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
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { bundles, check, counts, open, record, REPO, serve } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const SONG = "core-session-tests-fixtures-pack-cut";
const SHORT = "pack-cut-short";
const BENT = "pack-cut-bent";
const EARLY = "pack-cut-early";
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
const sha256 = (file) => createHash("sha256").update(fs.readFileSync(file)).digest("hex");
// The same song as `change` makes it, exported as the bundle `name` as any bundle is (core/web/bundles.sh's
// way, with a scratch HOME), and rendered by the app: that file's SHA-256.
function made(name, change) {
  const fx = path.join(ROOT, "web-cut", "fx");
  const [song, home, wav] = [path.join(fx, "pack-cut"), path.join(fx, "home"), path.join(fx, "song.wav")];
  if (fs.existsSync(home)) execFileSync("chmod", ["-R", "u+w", home]);
  fs.rmSync(fx, { recursive: true, force: true });
  fs.mkdirSync(home, { recursive: true });
  for (const f of ["pack-cut", "packs/recorded"]) fs.cpSync(path.join(REPO, "core/session/tests/fixtures", f), path.join(fx, f), { recursive: true });
  const file = path.join(song, "data/keys/notes.json");
  const lane = JSON.parse(fs.readFileSync(file, "utf8"));
  change(lane, song);
  fs.writeFileSync(file, JSON.stringify(lane, null, 2));
  const env = { ...process.env, HOME: home, M2_AUDIO: "none", M2_MIDI: "none", M2_STD: path.join(REPO, "std"), M2_PACKS: path.join(REPO, "packs") };
  execFileSync(CLI, ["export", song, "--web", path.join(dir, name)], { env, stdio: ["ignore", "ignore", "inherit"] });
  execFileSync(CLI, ["render", song, wav], { env, stdio: ["ignore", "ignore", "inherit"] });
  // m2 installs the packs music2 ships into the scratch HOME's store, read-only (PACK-6, PACK-16).
  execFileSync("chmod", ["-R", "u+w", home]);
  return sha256(wav);
}
// An octave's bend up on both its C3s, which play the WAV from its root, and on its held C5, which loops.
const bent = made(BENT, (lane) => {
  const up = lane.clips[0].notes.filter((n) => n.pitch === "C3" || n.pitch === "C5");
  if (up.length !== 3) throw new Error("pack-cut's lane has two C3s and a C5");
  for (const n of up) n.bend = [[0, 0], [0.05, 12]];
});
// One C4, a semitone up from 0.24 samples after its start, on the pack's kernel with a recording for C4,
// one for C#4 and one for every key above, each played two octaves below its own pitch, and no `bend`.
const PARTS = ["long-low.wav", "long-high.flac", "long-top.flac"].map((f) => `samples/${f}`);
const early = made(EARLY, (lane, song) => {
  Object.assign(lane.clips[0], { notes: [{ pitch: 60, start: 0, length: 1, velocity: 1, bend: [[0, 0], [0.00001, 1]] }] });
  fs.writeFileSync(
    path.join(song, "tracks/keys.ts"),
    `import { kernel, poly, track } from "@m2/core";
export default track("keys", { name: "Keys" }, ({ lane }) => poly(lane.notes("notes"), (n) =>
  kernel("std:regions", { pitch: n.pitch, gate: n.gate, velocity: n.velocity, count: n.keyCount, mode: 1, tune: 0, release: 0.3 },
    { assets: ${JSON.stringify(PARTS.map((f) => `@test/recorded:${f}`))}, values: [4, 0, 84, 60, 60, 1, 85, 61, 61, 2, 86, 62, 127] })));
`,
  );
});
const want = record();

const server = await serve({ engine: ENGINE, bundles: dir });
const errors = [];
const { browser, page } = await open(server.url, errors);
const ev = (f, ...args) => page.evaluate(f, ...args);
/** Opens the bundle `song` as the page's `song` in a `context` of its own, what it tells kept in `heard`, and plays it from a
 * click. A script's own play() may wait for the player's gesture for good (WEB-10): Firefox counts
 * puppeteer's scripts as one for 5 s only, from the page's first script on. */
const play = async (song) => {
  await ev(async (song) => {
    const { open } = await import("/js/index.mjs");
    const context = new AudioContext();
    const s = await open(`/bundles/${song}/`, { cache: false, context });
    const heard = { faults: [], times: 0, beat: 0 };
    s.on("fault", (f) => heard.faults.push(f));
    s.on("state", (st) => {
      if (st.why === "time") heard.times++;
      heard.beat = Math.max(heard.beat, st.beat ?? 0);
    });
    // Seconds of the context's own time (WEB-21: a stand-in device needn't keep the wall clock's
    // pace; on GitHub's Mac, Firefox's ran 3.5 times slower), or 30 s of the wall's.
    const later = async (seconds, done = () => false) => {
      const [t0, end] = [performance.now(), context.currentTime + seconds];
      while (performance.now() - t0 < 30_000 && context.currentTime < end && !done()) await new Promise((r) => setTimeout(r, 20));
    };
    const go = document.createElement("button");
    go.id = "go";
    go.style.cssText = "position: fixed; inset: 0";
    document.body.append(go);
    const played = new Promise((r) => (go.onclick = () => (go.remove(), r(s.play()))));
    Object.assign(globalThis, { song: s, context, heard, later, played });
  }, song);
  await page.click("#go");
  await ev(() => globalThis.played);
};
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
  await play(SHORT);
  const missed = await ev(async () => {
    const { song: s, context, heard, later } = globalThis;
    await later(4, () => heard.faults.length && heard.times > 20);
    // Past the first note, which misses, the rest plays on: more of its notes read past the part.
    await later(1.5);
    s.stop();
    const { faults, times } = heard;
    const render = await s.render().then(() => "rendered", (e) => String(e?.message ?? e));
    await s.close();
    await context.close();
    return { faults, times, render };
  });
  check(
    missed.faults.length === 1 && missed.faults[0].code === "asset.cut" && missed.faults[0].words === MISSED,
    `a read past the part the bundle holds is told once, as asset.cut, in words: ${JSON.stringify(missed.faults)}`,
  );
  check(missed.times > 20, `the song plays on after it (${missed.times} time states)`);
  check(missed.render === MISSED, `render() fails in those words: "${missed.render}"`);

  // 3. A bend up of 12: more of the WAV kept, no miss as it plays, and the app's own bits.
  const recordings = (song) => JSON.parse(fs.readFileSync(path.join(dir, song, "m2web.json"), "utf8")).recordings;
  const kept = (song) => recordings(song).find((r) => r.path === WAV);
  const [flat, high] = [kept(SONG), kept(BENT)];
  check(high.kept > flat.kept && high.kept < high.frames, `bent up an octave, more of the WAV is kept, not all: ${flat.kept}, then ${high.kept} of ${high.frames} frames`);
  // What the bundle of `song` does played past `until`, and its render.
  const through = async (song, until) => {
    await play(song);
    return ev(async (until) => {
      const { song: s, context, heard, later } = globalThis;
      await later(15, () => heard.beat > until || heard.faults.length);
      s.stop();
      const r = await s.render().then((r) => r.wav().arrayBuffer(), (e) => String(e?.message ?? e));
      const render = typeof r === "string" ? r : Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", r)), (b) => b.toString(16).padStart(2, "0")).join("");
      await s.close();
      await context.close();
      return { faults: heard.faults.map((f) => f.code), beat: heard.beat, render };
    }, until);
  };
  // Past the last bent note, on beat 9.
  const up = await through(BENT, 9.5);
  check(up.beat > 9.5 && !up.faults.includes("asset.cut"), `it plays to beat ${up.beat.toFixed(1)} and reads nothing past the part it holds: ${JSON.stringify(up.faults)}`);
  check(up.render === bent, `render() of it is the file m2 render writes (${up.render.slice(0, 40)})`);

  // 4. A bend a quarter of a sample after its note's start: the recording the engine plays is there.
  const parts = PARTS.map((f) => recordings(EARLY).find((r) => r.path.endsWith(f)));
  const [low, next, top] = parts;
  check(
    next.kept > 0 && next.kept < next.frames && low.kept === 0 && top.kept === 0,
    `bent a semitone from its first sample on, C#4's recording is kept in part and the two no note plays are left out: ${JSON.stringify(parts.map((r) => [r.path.split("/").pop(), r.kept, r.frames]))}`,
  );
  const soon = await through(EARLY, 2);
  check(soon.beat > 2 && !soon.faults.includes("asset.cut"), `it plays to beat ${soon.beat.toFixed(1)} and reads nothing past the part it holds: ${JSON.stringify(soon.faults)}`);
  check(soon.render === early, `render() of it is the file m2 render writes (${soon.render.slice(0, 40)})`);

  // 5. WEB-58: what its recordings will hold, counted from the manifest before any fetch.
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
