// Music that follows a game in a page (the games note, section 3, track `game-music`; GAME-10 to
// GAME-15). On a static server of its own, a page opens the web bundle of `parts`
// (core/session/tests/fixtures/parts: explore, fight and boss, 8 beats each at 70 BPM, so every
// beat and bar line falls inside a block, and the stinger tracks `win`, one take, and `lose`, three) through @music2/web's
// `open`, in headless Chrome, and:
//   - its parts are the manifest's, its markers' (GAME-10), and `win` is a stinger track;
//   - `to` and `stinger` refuse in words, the fix first, naming the song's parts or stinger tracks;
//     a song without markers or stinger tracks says how to make one;
//   - `to("fight", { at: "bar" })` after play(), `to("boss", { at: "beat" })` and
//     `to("explore", { at: "end" })` playing the fight, and `stinger("win", { at: "beat" })` after
//     play(): the frames the Worker plays from play's first are, bit for bit, the record's
//     (e2e/parts.sha256), which the app's player gives for the same commands, each landing on its
//     line's own frame (core/play/tests/parts.rs); on a cross-origin isolated page (the ring), and
//     two of them on one that isn't (a MessagePort);
//   - the states say the move waits for its line, and where it landed;
//   - a stinger track's clips are its takes (GAME-14): `lose` has three, and twelve stingers on a
//     song opened with seed 7 play them in the order mulberry32 draws them, never one twice in a
//     row, the same on a second song; without a seed, never one twice in a row either; `win`, with
//     one, draws nothing; and the take drawn first is the record's bits;
//   - on a context at the song's rate, each beat, bar and part told is at its line's frame of the
//     play, and its `time` is when the worklet plays that frame: a recorder on the worklet's output
//     hears each beat's blip start there, to the frame (a block later for each underrun between).
// The bits are judged from the frames the Worker plays, never the clock; the times, to the frame.
//
//   node e2e/web-parts.mjs <root> <home> <m2 cli> <engine>     (the `web` kind)
import fs from "node:fs";
import path from "node:path";
import { REPO, bundles, check, counts, open, serve } from "./weblib.mjs";

const [ROOT, , CLI, ENGINE] = process.argv.slice(2);
if (!fs.existsSync(ENGINE ?? "")) {
  check(false, `the engine module is at ${ENGINE}: build it with cargo build --locked --release --target wasm32-unknown-unknown -p m2-web`);
  process.exit(1);
}
const PARTS = "core/session/tests/fixtures/parts";
const STARTER = "templates/starter";
const dir = bundles(CLI, path.join(ROOT, "web-parts"), [PARTS, STARTER]);
const SONG = PARTS.replaceAll("/", "-");
const PLAIN = STARTER.replaceAll("/", "-");
const MANIFEST = JSON.parse(fs.readFileSync(path.join(dir, SONG, "m2web.json")));
const RECORD = new Map(
  fs
    .readFileSync(path.join(REPO, "e2e/parts.sha256"), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((l) => [l.split(/\s+/)[1], l.split(/\s+/)[0]]),
);
const RATE = 48000;
/** Beat `b`'s frame at 70 BPM, by the notes' formula. */
const frame = (b) => Math.round(((b * 60) / 70) * RATE);

const server = await serve({ engine: ENGINE, bundles: dir });
const errors = [];
const { browser, page } = await open(server.url, errors);

/** On page `p`, each scenario at once, a song of its own each: `before` (its commands before
 * play, by name), `after` (after play() resolves), and the first `seconds` of frames the Worker
 * plays from play's first: their SHA-256 (f32s, left then right, little-endian, as the native test
 * hashes them), and the states told. */
function scenarios(p, list) {
  return p.evaluate(
    async (song, list) => {
      const hex = async (b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map((x) => x.toString(16).padStart(2, "0")).join("");
      const tap = (s) => s[Symbol.for("@music2/web tap")];
      const { open } = await import("/js/index.mjs");
      const run = async ({ name, seconds, before, after, options }) => {
        try {
          const s = await open(`/bundles/${song}/`, options);
          const states = [];
          s.on("state", (st) => states.push(st));
          for (const [verb, ...args] of before) s[verb](...args);
          const frames = Math.round(seconds * 48000);
          const live = tap(s).capture(frames);
          await s.play();
          for (const [verb, ...args] of after) s[verb](...args);
          const [left, right, from] = await live;
          s.stop();
          const both = new Float32Array(2 * frames);
          for (let i = 0; i < frames; i++) [both[2 * i], both[2 * i + 1]] = [left[i], right[i]];
          await s.close();
          return { name, from, sha: await hex(both.buffer), states, isolated: globalThis.crossOriginIsolated };
        } catch (e) {
          return { name, error: String(e?.message ?? e) };
        }
      };
      return Promise.all(list.map(run));
    },
    SONG,
    list,
  );
}

const SCENARIOS = [
  { name: "parts-to-fight-at-bar.f32", seconds: 6, before: [], after: [["to", "fight", { at: "bar" }]] },
  { name: "parts-fight-to-boss-at-beat.f32", seconds: 3, before: [["to", "fight"]], after: [["to", "boss", { at: "beat" }]] },
  { name: "parts-fight-to-explore-at-end.f32", seconds: 8, before: [["to", "fight"]], after: [["to", "explore", { at: "end" }]] },
  { name: "parts-stinger-win-at-beat.f32", seconds: 3, before: [], after: [["stinger", "win", { at: "beat" }]] },
  { name: "parts-stinger-lose-seed-7.f32", seconds: 3, before: [], after: [["stinger", "lose"]], options: { seed: 7 } },
];

/** mulberry32 (GAME-14, GAME-24), as a page draws a stinger's take. */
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

/** The takes `count` stingers of a track with `n` takes draw from `random`: the first the ⌊r × n⌋th,
 * then the ⌊r × (n − 1)⌋th, counting past the last one played. */
function draws(random, n, count) {
  const out = [];
  for (let i = 0; i < count; i++) {
    let k = Math.floor(random() * (out.length ? n - 1 : n));
    if (out.length && k >= out.at(-1)) k++;
    out.push(k);
  }
  return out;
}

try {
  // GAME-10, GAME-13: the markers are the parts, in the manifest; win is a stinger track.
  const want = [
    { name: "explore", start: 0, end: 8 },
    { name: "fight", start: 8, end: 16 },
    { name: "boss", start: 16, end: 24 },
  ];
  const listed = (MANIFEST.parts ?? []).map(({ name, start, end }) => ({ name, start, end }));
  check(JSON.stringify(listed) === JSON.stringify(want), `the manifest's parts are the song's markers: ${JSON.stringify(listed)}`);
  const opened = await page.evaluate(
    async (song, plain) => {
      const { open } = await import("/js/index.mjs");
      const said = (f) => {
        try {
          f();
          return "no refusal";
        } catch (e) {
          return String(e?.message ?? e);
        }
      };
      const s = await open(`/bundles/${song}/`);
      const out = {
        parts: s.parts,
        stinger: s.tracks.filter((t) => t.stinger).map((t) => t.key),
        unknown: said(() => s.to("figth")),
        cased: said(() => s.to("FIGHT")),
        at: said(() => s.to("fight", { at: "bars" })),
        options: said(() => s.to("fight", 2)),
        notStinger: said(() => s.stinger("beat")),
        noStinger: said(() => s.stinger("fanfare")),
        stingAt: said(() => s.stinger("win", { at: "end" })),
        stingOptions: said(() => s.stinger("win", "bar")),
        event: said(() => s.on("beats", () => {})),
      };
      await s.close();
      const p = await open(`/bundles/${plain}/`);
      out.noParts = said(() => p.to("verse"));
      out.seed = await open(`/bundles/${song}/`, { seed: 1.5 }).then(
        () => "no refusal",
        (e) => String(e?.message ?? e),
      );
      out.none = said(() => p.stinger("win"));
      out.plainParts = p.parts;
      await p.close();
      return out;
    },
    SONG,
    PLAIN,
  );
  check(JSON.stringify(opened.parts) === JSON.stringify(want) && JSON.stringify(opened.stinger) === '["lose","win"]', `Song.parts are the manifest's, and win is a stinger track: ${JSON.stringify(opened.parts)}, ${JSON.stringify(opened.stinger)}`);
  check(opened.unknown === "Name one of the song's parts: explore, fight or boss. It has no part figth." && opened.cased === "no refusal", `an unknown part is refused naming the song's parts, and a part's name in another case is it: "${opened.unknown}"`);
  check(opened.at === 'at is "now", "beat", "bar" or "end", not "bars".' && opened.options === 'to takes its options as { at }: { at: "bar" }, not 2.', `to's at and options are refused in words: "${opened.at}", "${opened.options}"`);
  check(
    opened.noParts === "Mark the song's parts first: each marker names a part, to the next marker (m2 markers <song> add <name> <bar>, or the app's ruler). This song has none." &&
      JSON.stringify(opened.plainParts) === "[]",
    `a song without markers has no parts, and says how to mark one: "${opened.noParts}"`,
  );
  check(opened.seed === "seed takes a whole number, such as 1: not 1.5.", `a seed that isn't a whole number is refused in words: "${opened.seed}"`);
  check(
    opened.notStinger === 'Declare beat with stinger("beat", …) in the song\'s code, so its clips don\'t also play in the arrangement: a stinger plays a stinger track.' &&
      opened.noStinger === "Name one of the song's stinger tracks: lose or win. It has no stinger track fanfare.",
    `a track that isn't a stinger track is refused, the fix first: "${opened.notStinger}", "${opened.noStinger}"`,
  );
  check(
    opened.none === 'Declare a stinger track in the song\'s code first: stinger("win", fn), whose clips play only as a stinger. This song has none.',
    `a song without stinger tracks says how to make one: "${opened.none}"`,
  );
  check(opened.stingAt === 'at is "beat" or "bar", not "end".' && opened.stingOptions === 'stinger takes its options as { at }: { at: "beat" }, not bar.', `a stinger's at and options are refused in words: "${opened.stingAt}", "${opened.stingOptions}"`);
  check(opened.event === 'A song tells "state", "fault", "beat", "bar" and "part", not "beats".', `on() names what a song tells: "${opened.event}"`);

  // GAME-41: a song's length in music, the manifest's: the parts' 24 beats are 6 bars, the
  // starter's 32 are 8. GAME-40: gameAudio's music loops, its first part, or the whole song
  // without parts, unless loop is false; open's Song sets no loop.
  const looped = await page.evaluate(
    async (song, plain) => {
      const { gameAudio, open } = await import("/js/index.mjs");
      /** The loop and part the first "time" state of a play says, then everything closed. */
      const heard = async (make) => {
        try {
          const a = await make();
          const s = a.music ?? a;
          const first = new Promise((resolve) => s.on("state", (st) => st.why === "time" && resolve(st)));
          await a.start?.();
          await s.play();
          const st = await Promise.race([first, new Promise((r) => setTimeout(() => r(null), 5000))]);
          const out = { length: [s.beats, s.bars], loop: st ? st.loop : "none told", part: st?.part };
          await a.close();
          return out;
        } catch (e) {
          return { error: String(e?.message ?? e) };
        }
      };
      return {
        parts: await heard(() => gameAudio({ music: `/bundles/${song}/` })),
        plain: await heard(() => gameAudio({ music: `/bundles/${plain}/` })),
        once: await heard(() => gameAudio({ music: `/bundles/${song}/`, loop: false })),
        opened: await heard(() => open(`/bundles/${plain}/`)),
        refused: await gameAudio({ music: `/bundles/${song}/`, loop: 1 }).then(
          () => "no refusal",
          (e) => String(e?.message ?? e),
        ),
      };
    },
    SONG,
    PLAIN,
  );
  check(
    JSON.stringify(looped.parts?.length) === "[24,6]" && JSON.stringify(looped.plain?.length) === "[32,8]",
    `Song.beats and Song.bars are the song's length in music, the manifest's: ${JSON.stringify([looped.parts?.length, looped.plain?.length])}`,
  );
  check(
    JSON.stringify(looped.parts?.loop) === '{"start":0,"end":8}' && looped.parts?.part === "explore",
    `gameAudio's music plays its first part, looping it: ${JSON.stringify(looped.parts)}`,
  );
  check(JSON.stringify(looped.plain?.loop) === '{"start":0,"end":32}', `a song without parts loops whole, to the end of its last bar: ${JSON.stringify(looped.plain)}`);
  check(
    looped.once?.loop === null && looped.opened?.loop === null,
    `with loop: false, and from open, the music has no loop: ${JSON.stringify([looped.once, looped.opened])}`,
  );
  check(looped.refused === "loop takes true or false: not 1.", `a loop that isn't true or false is refused in words: "${looped.refused}"`);

  // GAME-12, GAME-14: each move and the stinger, the record's bits from play's first frame.
  const ring = await scenarios(page, SCENARIOS);
  for (const r of ring) {
    check(!r.error && r.isolated && r.from === 0, `isolated: ${r.name} plays from its first frame${r.error ? `: ${r.error}` : ""}`);
    check(r.sha === RECORD.get(r.name), `isolated: ${r.name} is the record's bits (${r.sha?.slice(0, 12)}, the record ${RECORD.get(r.name)?.slice(0, 12)})`);
  }
  // GAME-12: the states say the move waits for its line, and where it landed.
  const bar = ring[0].states ?? [];
  const to = bar.find((s) => s.why === "to");
  const moved = bar.find((s) => s.why === "moved");
  check(
    to?.part === "explore" && to?.waiting?.part === "fight" && to?.waiting?.at === "bar" && to?.waiting?.beat === 4,
    `to("fight", { at: "bar" }) is told waiting for bar line 4: ${JSON.stringify(to && { part: to.part, waiting: to.waiting })}`,
  );
  check(
    moved?.beat === 8 && moved?.part === "fight" && moved?.waiting === null && JSON.stringify(moved?.loop) === '{"start":8,"end":16}',
    `and told where it landed: the fight's start, looping it: ${JSON.stringify(moved && { beat: moved.beat, part: moved.part, loop: moved.loop })}`,
  );
  const stopped = (ring[1].states ?? []).find((s) => s.why === "to");
  check(stopped?.waiting === null && Math.abs(stopped?.beat - 8) < 1e-4 && stopped?.part === "fight", `to("fight") while stopped is at its start at once: ${JSON.stringify(stopped && { beat: stopped.beat, waiting: stopped.waiting })}`);

  // GAME-14: takes, drawn as a sound effect's are.
  const takes = await page.evaluate(async (song) => {
    const tap = (s) => s[Symbol.for("@music2/web tap")];
    const { open } = await import("/js/index.mjs");
    const run = async (options, calls) => {
      const s = await open(`/bundles/${song}/`, options);
      for (const track of calls) s.stinger(track);
      const got = tap(s).takes.map(([t, k]) => `${t}${k}`);
      await s.close();
      return got;
    };
    const twelve = Array(12).fill("lose");
    return {
      seeded: await run({ seed: 7 }, twelve),
      again: await run({ seed: 7 }, twelve),
      win: await run({ seed: 7 }, ["win", ...twelve]),
      unseeded: await run({}, Array(40).fill("lose")),
    };
  }, SONG);
  const want7 = draws(mulberry32(7), 3, 12).map((k) => `lose${k}`);
  check(JSON.stringify(takes.seeded) === JSON.stringify(want7) && JSON.stringify(takes.again) === JSON.stringify(want7), `seed 7: twelve stingers of lose play its takes as mulberry32 draws them, the same each time: ${takes.seeded?.join(" ")}`);
  const repeats = (list) => (list ?? []).some((t, i) => i > 0 && t === list[i - 1]);
  check(!repeats(takes.seeded) && !repeats(takes.unseeded) && new Set(takes.unseeded).size === 3, `never one take twice in a row, seeded or not (${takes.unseeded?.join(" ")})`);
  check(JSON.stringify(takes.win) === JSON.stringify(["win0", ...want7]), `win, with one take, plays it and draws nothing: ${takes.win?.slice(0, 3).join(" ")}…`);

  const port = await plainPage();
  const plain = await scenarios(port, [SCENARIOS[1], SCENARIOS[4]]);
  for (const r of plain) {
    check(!r.error && !r.isolated && r.sha === RECORD.get(r.name), `through a MessagePort: ${r.name} is the record's bits${r.error ? `: ${r.error}` : ` (${r.sha?.slice(0, 12)})`}`);
  }

  // GAME-15: the lines told, and when they sound.
  const heard = await page.evaluate(async (song) => {
    const tap = (s) => s[Symbol.for("@music2/web tap")];
    const { open } = await import("/js/index.mjs");
    try {
      const context = new AudioContext({ sampleRate: 48000 });
      // A recorder on the worklet's output: each blip's first sample, by the context's frame.
      const rec = `registerProcessor("rec", class extends AudioWorkletProcessor {
        constructor() { super(); this.quiet = 0; }
        process([input]) {
          const ch = input[0];
          if (ch) for (let i = 0; i < ch.length; i++) {
            if (Math.abs(ch[i]) > 1e-4) { if (this.quiet >= 2000) this.port.postMessage(currentFrame + i); this.quiet = 0; } else this.quiet++;
          }
          return true;
        }
      });`;
      const url = URL.createObjectURL(new Blob([rec], { type: "text/javascript" }));
      await context.audioWorklet.addModule(url);
      const s = await open(`/bundles/${song}/`, { context });
      const told = { beat: [], bar: [], part: [] };
      for (const kind of Object.keys(told)) s.on(kind, (value, time) => told[kind].push([value, time]));
      const frames = Math.round(5.2 * 48000);
      const live = tap(s).capture(frames);
      await s.play();
      s.to("fight", { at: "bar" });
      const r = new AudioWorkletNode(context, "rec", { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [1] });
      const onsets = [];
      r.port.onmessage = ({ data }) => onsets.push(data);
      const quiet = new GainNode(context, { gain: 0 });
      tap(s).node.connect(r).connect(quiet).connect(context.destination);
      const [left] = await live;
      s.stop();
      const underruns = tap(s).state()?.underruns ?? null;
      const lines = tap(s).lines.map(({ kind, value, frame, time }) => ({ kind, value, frame, time }));
      await s.close();
      await context.close();
      // Each blip's first sample in the frames the Worker played, as the recorder finds it.
      const starts = [];
      let quietFor = 2000;
      for (let i = 0; i < left.length; i++) {
        if (Math.abs(left[i]) > 1e-4) {
          if (quietFor >= 2000) starts.push(i);
          quietFor = 0;
        } else quietFor++;
      }
      return { told, lines, onsets, starts, underruns };
    } catch (e) {
      return { error: String(e?.message ?? e) };
    }
  }, SONG);
  check(!heard.error, `a page at the song's rate plays and tells its lines${heard.error ? `: ${heard.error}` : ""}`);
  // The move lands on bar line 4: beats 0 to 3, then the fight's 8 and 9 from there.
  const at4 = frame(4);
  const wantBeats = [
    [0, 0],
    [1, frame(1)],
    [2, frame(2)],
    [3, frame(3)],
    [8, at4],
    [9, at4 + frame(9) - frame(8)],
  ];
  const beats = (heard.lines ?? []).filter((l) => l.kind === "beat").map((l) => [l.value, l.frame]);
  check(JSON.stringify(beats.slice(0, 6)) === JSON.stringify(wantBeats), `each beat is told at its line's frame of the play, the move's jump on bar line 4 too: ${JSON.stringify(beats.slice(0, 6))}`);
  const bars = (heard.lines ?? []).filter((l) => l.kind === "bar").map((l) => [l.value, l.frame]);
  const parts = (heard.lines ?? []).filter((l) => l.kind === "part").map((l) => [l.value, l.frame]);
  check(JSON.stringify(bars.slice(0, 2)) === JSON.stringify([[1, 0], [3, at4]]) && JSON.stringify(parts.slice(0, 2)) === JSON.stringify([["explore", 0], ["fight", at4]]), `each bar and part too: ${JSON.stringify(bars.slice(0, 2))}, ${JSON.stringify(parts.slice(0, 2))}`);
  const sameTimes = ["beat", "bar", "part"].every((k) => {
    const lines = (heard.lines ?? []).filter((l) => l.kind === k);
    const got = heard.told?.[k] ?? [];
    return got.length === lines.length && got.every(([v, t], i) => v === lines[i].value && t === lines[i].time);
  });
  check(sameTimes && (heard.told?.beat?.length ?? 0) >= 6, `on("beat" | "bar" | "part") hears each, with its value and time (${heard.told?.beat?.length} beats)`);
  // Each blip after the first, up to the move's (the fight's chords sound on after it, so no blip
  // starts in silence), starts in the worklet's output at its line's time, to the frame: the
  // blip's own start past its line, as the Worker's frames have it, after it.
  const late = (heard.underruns ?? 0) * 128;
  const judged = wantBeats.slice(1, 5).map(([beat, f]) => {
    const line = (heard.lines ?? []).find((l) => l.kind === "beat" && l.frame === f);
    const offset = (heard.starts ?? []).find((x) => x >= f && x < f + 1000) - f;
    const want = Math.round(line?.time * 48000) + offset;
    const got = (heard.onsets ?? []).find((x) => x >= want && x <= want + late);
    return { beat, want, got, ok: got !== undefined && (got - want) % 128 === 0 };
  });
  check(
    judged.every((j) => j.ok),
    `each beat's time is when the worklet plays it: its blip starts there in the context, to the frame (${heard.underruns} underruns): ${JSON.stringify(judged.map(({ beat, want, got }) => [beat, want, got]))}`,
  );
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
