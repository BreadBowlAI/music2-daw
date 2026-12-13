// In short: @music2/web, a music2 song in a web page (WEB-9 to WEB-14; the web player note,
// sections 1 and 6). `open` fetches a song's web bundle (what `m2 export --web` writes) and starts
// music2's engine in a Worker; the Song it gives plays, stops, seeks, loops, sets a knob and
// renders, and tells what happened; an agent plays a track live through its feeds (feeds.mjs). It
// loads its own files from beside this one, and the bundle from the URL given; nothing else.
// Types: index.d.ts.
//
//   import { open } from "@music2/web";
//   const song = await open("https://example.com/songs/starter/", { integrity: "sha256-…" });
//   button.onclick = () => song.play();
//   song.set("song.ts#1/@db", -6);
//   song.set("danger", 0.8, { over: 2 });   // a game value, by its name, glided over 2 s
//   song.to("fight", { at: "bar" });        // the part marked "fight", from the next bar line
//   song.stinger("win", { at: "beat" });    // the stinger track "win", over the music
//   song.on("beat", (beat, time) => {});    // each beat, with the AudioContext time it sounds at
//
// A game's whole audio, one object (game.mjs, GAME-20 to GAME-25): the music, and the sound
// effects of a sound bank, baked as the game loads and played at once, in 3D when asked.
//
//   const audio = await gameAudio({ music: "/audio/music/", sounds: "/audio/sounds/" });
//   button.onclick = () => audio.start();
//   audio.play("jump");
//
// A build tool that doesn't carry the engine's files (esbuild, Rollup), or a page that loads this
// package from another site, says where they are first (WEB-48; player.mjs):
//
//   engineFiles("/music2-web/");            // what `npx @music2/web copy-engine public/music2-web` copied
//
// It plays through a context at the device's own rate, the Worker converting the song's to it
// (WEB-17); starts sound from a click, a key or a tap's end, and called outside one waits for the
// player's next (WEB-10); plays through an iPhone's silent switch (WEB-18); and pauses while the
// page is hidden, and comes back after an interruption (WEB-19, life.mjs).
import { DOING } from "./engine.mjs";
import { feedsOf } from "./feeds.mjs";
import { game } from "./game.mjs";
import { follow, gesture, session, waits } from "./life.mjs";
import { engineAt, placeFiles, player } from "./player.mjs";
import { mulberry32, take } from "./random.mjs";

/** What the suites reach a song's engine by (music2's own, not the API). */
const TAP = Symbol.for("@music2/web tap");
/** The ring between the Worker and the worklet, in frames at 48 kHz (85 ms): the feeds' lock is
 * two of it (WEB-14). */
const RING = 4096;
/** The ring at a context's `rate`, in its frames: about as long, the power of two nearest (WEB-17:
 * 4,096 at 44.1 and 48 kHz, 8,192 at 96), so 60 to 121 ms, inside the feeds' lock. */
const ringAt = (rate) => 2 ** Math.round(Math.log2((RING * rate) / 48000));
const ENGINE = new URL("./engine.wasm", import.meta.url);
const fail = (words) => new Error(words);
/** What `to` and `stinger` wait for (GAME-11): the next line of each. */
const MOVES = ["now", "beat", "bar", "end"];
const STINGS = ["beat", "bar"];
/** What a song tells (WEB-12, GAME-15). */
const EVENTS = ["state", "fault", "beat", "bar", "part"];
/** `words` in a list: "a", "a or b", "a, b or c". */
// No `Array.prototype.at` or `findLast` here: Safari has them only from 15.4 (WEB-41).
/** The last of `xs` that `f` takes. */
const lastOf = (xs, f) => {
  for (let i = xs.length - 1; i >= 0; i--) if (f(xs[i])) return xs[i];
  return undefined;
};
const either = (words) => (words.length < 2 ? words.join("") : `${words.slice(0, -1).join(", ")} or ${words[words.length - 1]}`);
const shown = (x) => (typeof x === "string" ? `"${x}"` : String(x));


/** WEB-9: what a browser must have to play a song, the first it lacks. */
function lacking() {
  if (typeof WebAssembly !== "object") return "WebAssembly";
  if (typeof Worker !== "function") return "Worker";
  if (typeof AudioWorkletNode !== "function" || typeof AudioContext !== "function") return "AudioWorklet";
  return null;
}

/** A game's whole audio (GAME-20, game.mjs): one context, the music, and a sound bank's sound
 * effects, baked as it loads and played at once. */
export function gameAudio(options) {
  return game(options, { open: opening, engine: engineAt(ENGINE) });
}

/** WEB-48: where @music2/web's engine is, for a build tool that doesn't carry its files (esbuild,
 * Rollup) or a page that loads the package from another site: the folder they were copied into
 * (`npx @music2/web copy-engine <folder>`), `{ engine, worker }`, each file's own address, or null
 * for the package's own. For every Worker started after it. */
export function engineFiles(where) {
  placeFiles(filesOf(where));
}

/** `where`, as engineFiles takes it, as `{ engine, worker }`: each an absolute address, read from
 * the page's as open's is, or null (the package's own). Refused in words. */
function filesOf(where) {
  if (where === null) return { engine: null, worker: null };
  const words = () => {
    const was = typeof where === "object" && !(where instanceof URL) ? JSON.stringify(where) : shown(where instanceof URL ? where.href : where);
    return fail(`engineFiles takes the address of the folder you copied @music2/web's engine into (npx @music2/web copy-engine <folder>), such as "/music2-web/", or { engine, worker }: not ${was}.`);
  };
  const address = (x) => {
    if (!(x instanceof URL) && !(typeof x === "string" && x.trim())) throw words();
    try {
      return new URL(String(x), globalThis.location?.href);
    } catch {
      throw words();
    }
  };
  if (typeof where === "string" || where instanceof URL) {
    const folder = address(where);
    if (!folder.pathname.endsWith("/")) folder.pathname += "/";
    return { engine: new URL("engine.wasm", folder).href, worker: new URL("worker.mjs", folder).href };
  }
  const keys = where && typeof where === "object" ? Object.keys(where) : [];
  if (!keys.length || keys.some((k) => k !== "engine" && k !== "worker")) throw words();
  const one = (x) => (x === undefined ? null : address(x).href);
  return { engine: one(where.engine), worker: one(where.worker) };
}

/** The song at `url`, a web bundle's folder, opened and ready to play. */
export function open(url, options) {
  return opening(url, options, null);
}

/** `open`, the song playing into `output`, an AudioNode of its context (a game's music gain,
 * GAME-50); its context's output when null. */
async function opening(url, { integrity, maxBytes, maxMemory, cache, context, signal, progress, hidden = "pause", seed } = {}, output = null) {
  const missing = lacking();
  if (missing) throw fail(`This browser can't play music2 songs: it has no ${missing}.`);
  // GAME-14: what a stinger's take is drawn from.
  if (seed !== undefined && !Number.isSafeInteger(seed)) throw fail(`seed takes a whole number, such as 1: not ${shown(seed)}.`);
  if (signal?.aborted) throw fail("Opening the song was stopped.");
  const p = await player({ engine: engineAt(ENGINE) });
  try {
    await p.open(url, { integrity, maxBytes, maxMemory, cache, signal, progress });
  } catch (e) {
    // WEB-15: a sound too slow to get ready, which the watchdog stopped: said by a new Worker,
    // which opens the song without building it.
    const words = e.stuck ? await p.restart({ live: false }).then(() => p.slow(e.stuck.box, DOING.OPEN)).catch(() => null) : null;
    p.close();
    throw words ? fail(words) : e;
  }
  return song(p, context ?? null, hidden, seed ?? crypto.getRandomValues(new Uint32Array(1))[0], output);
}

/** The Song of player `p`, which has a bundle open; `hidden`, what it does while the page is
 * hidden (WEB-19); `seed`, its stingers' takes' (GAME-14); `output`, the node it plays into (a
 * game's music gain, GAME-50), else its context's output. */
function song(p, given, hidden, seed, output) {
  const m = p.manifest;
  const listed = p.controls.controls ?? [];
  const controls = listed.map(({ id, label, unit, value, range, log, default: d }) => ({ id, label, unit, value, range, log, default: d }));
  const origins = new Map(listed.map((c, i) => [c.id, { origin: c.origin, shown: controls[i] }]));
  const settings = new Map((p.controls.settings ?? []).map((s) => [s.id, s]));
  // WEB-57: a cut sampler's tune and release, which can go lower, not higher.
  const limits = new Map((m.limits ?? []).map((l) => [l.control, l]));
  const listeners = Object.fromEntries(EVENTS.map((e) => [e, new Set()]));
  // GAME-10: the song's parts, by its markers; GAME-13: its stinger tracks.
  const parts = (m.parts ?? []).map(({ name, start, end }) => ({ name, start, end }));
  const stingers = m.tracks.filter((t) => t.stinger === true).map((t) => t.key);
  /** A move asked for that hasn't landed (GAME-12): a new Worker is sent it again (WEB-15). */
  let moving = null;
  /** Every line told, for the suites (GAME-15). */
  const told = [];
  /** GAME-14: the stingers' generator, the take each track played last, and every take drawn. */
  const random = mulberry32(seed);
  const last = new Map();
  const drawn = [];
  let context = given;
  let made = false;
  /** WEB-17: the device's own rate. Made only inside the event that starts sound (WEB-10). */
  const fresh = () => {
    context = new AudioContext({ latencyHint: "playback" });
    made = true;
    return context;
  };
  let closed = false;
  /** The context through the page's life, from the first play() (WEB-19); and whether the song
   * plays, as the page last moved it. */
  let life = null;
  let sounding = false;
  /** The song ended, and no seek since: the next play() is from beat 0 (WEB-11). */
  let ended = false;
  let lastSet = null;
  /** The stream's start, while it starts: a second play() waits for it. */
  let starting = null;
  const sampleRate = m.song.sample_rate;
  // A stinger track says so (GAME-13), and a cut track (WEB-57); no other track has the field.
  const tracks = m.tracks.map(({ key, label, lanes, feed, stinger, cut }) => ({
    key,
    label,
    lanes,
    feed,
    ...(stinger === true ? { stinger } : {}),
    ...(cut === true ? { cut } : {}),
  }));
  // WEB-14: the song's feeds, on this thread.
  const feeds = feedsOf({ player: p, engine: engineAt(ENGINE), tracks, ring: RING / 48000 });
  // WEB-15: what a new Worker is given when the watchdog stopped one: each control's value set,
  // the loop sent, and the boxes left out.
  const sets = new Map();
  let looped = null;
  const leftOut = [];
  /** While a new Worker takes the song on: what the page's calls wait for. */
  let recovering = null;
  /** The suites' capture of the next new Worker's stream, from its first frame. */
  let armed = null;
  p.onStuck((info) => {
    const r = recover(info).finally(() => {
      if (recovering === r) recovering = null;
    });
    recovering = r;
    r.catch(() => {});
  });
  /** A new Worker after the watchdog stopped one (WEB-15): the song as it was, the sound left out. */
  async function recover(info) {
    if (info.doing === DOING.OPEN) {
      // A new Worker's sandbox took too long to be born: the song can't be built again here, so
      // it stops, and says why (ABI-7: at a birth, the plan isn't made).
      await p.restart({ live: false });
      const words = await p.slow(info.box, DOING.OPEN);
      for (const f of listeners.fault) f({ code: "sound.too-slow", words });
      return;
    }
    const live = info.doing !== DOING.RENDER;
    if (live && info.box >= 0 && !leftOut.includes(info.box)) leftOut.push(info.box);
    await p.restart({ leftOut });
    if (closed) return;
    info.words = await p.slow(info.box, live ? DOING.PLAY : DOING.RENDER);
    if (live) for (const f of listeners.fault) f({ code: "sound.too-slow", words: info.words });
    // Where the song was: a seek the old Worker hadn't applied, else where its last block left it;
    // and Play or Stop the same.
    const unapplied = info.sent.slice(info.taken);
    const seek = lastOf(unapplied, (c) => c.cmd === "seek" && c.beat !== undefined);
    const moved = lastOf(unapplied, (c) => c.cmd === "play" || c.cmd === "stop");
    const playing = moved ? moved.cmd === "play" : info.playing && !ended;
    for (const { origin, value } of sets.values()) await p.set(origin, value);
    let sent = 0;
    if (looped) {
      await p.cmd("loop", looped);
      sent++;
    }
    await p.cmd("seek", { beat: seek ? seek.beat : info.beat });
    sent++;
    // The feeds go on: each sent to the new Worker, as the app sends a feed to a new plan.
    feeds.restarted(sent + (info.streaming && playing ? 1 : 0));
    await feeds.resend();
    if (info.streaming && !closed) {
      if (armed) {
        p.capture(armed.frames).then(armed.resolve, armed.reject);
        armed = null;
      }
      await p.start({ context, frames: ringAt(context.sampleRate), play: playing, out: output });
      // A move that waited waits again for its line, the song playing (GAME-12): sent once the
      // new Worker has taken the song on.
      if (moving && playing) move("to", moving);
    }
    info.resumed = performance.now();
  }
  /** `f` once no new Worker is being made. */
  const after = (f) => (recovering ? recovering.then(f, f) : f());

  p.on(({ event, state, fault, heard, lines }) => {
    if (event === "heard") return feeds.heard(heard);
    if (event === "lines") {
      for (const l of lines) {
        told.push(l);
        for (const f of listeners[l.kind]) f(l.value, l.time);
      }
      return;
    }
    if (event === "state") {
      if (state.why === "moved" || (state.why === "to" && state.waiting === null)) {
        moving = null;
        looped = state.loop;
      }
      if (state.why === "ended") {
        ended = true;
        sounding = false;
        feeds.moved("ended");
      }
      const s = { ...state, isolated: p.isolated };
      for (const f of listeners.state) f(s);
    } else if (event === "fault") for (const f of listeners.fault) f(fault);
  });
  const open = () => {
    if (closed) throw fail("This song is closed.");
  };
  // Once a song is open, its Worker refuses neither: it fails only when it has stopped, which
  // `play` and `render` say.
  const cmd = (c, args) => after(() => p.cmd(c, args)).catch(() => {});
  /** A transport command, told to the feeds as it is sent (WEB-14). */
  const move = (c, args = {}) => {
    if (c === "loop") looped = args.start === undefined ? null : { start: args.start, end: args.end };
    // A seek, a stop or a loop takes a waiting move away (GAME-12).
    if (c !== "play") moving = c === "to" ? args : null;
    feeds.moved(c, { beat: args.beat, loop: c === "loop" ? (args.start === undefined ? null : args) : undefined });
    cmd(c, args);
  };

  const s = {
    name: m.song.name,
    sampleRate,
    seconds: m.song.seconds,
    // GAME-41: its length in music, to the end of its last bar.
    beats: m.song.beats,
    bars: m.song.bars,
    tracks,
    controls,
    parts,
    credits: creditsOf(m),

    async play() {
      open();
      // WEB-10, WEB-18: the autoplay rule. A context that runs, or one paused for a hidden page
      // (WEB-19), needs no gesture. Else the event that called this starts it, made or resumed now,
      // when the browser counts it as the player's; otherwise the player's next gesture does
      // (life.mjs's listeners), and the console says so once.
      const running = context?.state === "running";
      const away = life?.waiting() ?? false;
      const now = running || away || gesture();
      if (!now) waits("play()");
      session();
      if (now && !context) fresh();
      life ??= follow(() => context, { hidden, playing: () => sounding && !closed, make: fresh });
      sounding = true;
      if (now && !running && !away) context.resume().catch(() => {});
      // Waiting for the gesture, nothing moves the transport until the context runs; a stop() or
      // close() meanwhile ends the wait, and nothing plays.
      if (!now && !(await life.runs())) return;
      if (closed || !sounding) return;
      await recovering?.catch(() => {});
      const fromStart = ended;
      ended = false;
      if (p.streaming || starting) {
        // The stream runs, or is starting: its next block line plays.
        await starting;
        if (fromStart) move("seek", { beat: 0 });
        move("play");
      } else {
        if (fromStart) feeds.moved("seek", { beat: 0 });
        feeds.moved("play");
        starting = p.start({ context, frames: ringAt(context.sampleRate), play: true, seek: fromStart ? 0 : undefined, out: output });
        try {
          await starting;
        } catch (e) {
          // The watchdog stopped the Worker as the stream started: the new one plays it (WEB-15).
          if (!e.stuck) throw e;
          await recovering;
        } finally {
          starting = null;
        }
      }
      // Resolved once the context runs: its statechange, never a resume() a browser may leave
      // pending. A hidden page's song resolves now, and sounds at the show.
      if (!away) await life.runs();
    },
    stop() {
      open();
      sounding = false;
      // A play() that waits for the player's gesture is taken back (WEB-10).
      life?.cancel();
      move("stop");
    },
    seek(beat) {
      open();
      if (typeof beat !== "number" || !Number.isFinite(beat) || beat < 0) throw fail(`seek takes a beat: a number, 0 or more, not ${String(beat)}.`);
      ended = false;
      move("seek", { beat });
    },
    loop(range) {
      open();
      if (range === null) return move("loop");
      const { start, end } = range ?? {};
      const beat = (b) => typeof b === "number" && Number.isFinite(b) && b >= 0;
      if (!beat(start) || !beat(end) || !(start < end)) throw fail("A loop is { start, end } in beats, 0 or more, with start before end; or null for none.");
      move("loop", { start, end });
    },
    /** GAME-12: move to `part` at the next line of `at`, and loop it. */
    to(part, options) {
      open();
      if (parts.length === 0) {
        throw fail("Mark the song's parts first: each marker names a part, to the next marker (m2 markers <song> add <name> <bar>, or the app's ruler). This song has none.");
      }
      const p = typeof part === "string" ? (parts.find((x) => x.name === part) ?? parts.find((x) => x.name.toLowerCase() === part.toLowerCase())) : null;
      if (!p) throw fail(`Name one of the song's parts: ${either(parts.map((x) => x.name))}. It has no part ${String(part)}.`);
      if (options !== undefined && (options === null || typeof options !== "object")) {
        throw fail(`to takes its options as { at }: { at: "bar" }, not ${String(options)}.`);
      }
      const at = options?.at ?? "bar";
      if (!MOVES.includes(at)) throw fail(`at is "now", "beat", "bar" or "end", not ${shown(at)}.`);
      ended = false;
      move("to", { part: p.name, start: p.start, end: p.end, at });
    },
    /** GAME-14: play the stinger track `track` over the music from the next line of `at`. */
    stinger(track, options) {
      open();
      if (stingers.length === 0) {
        throw fail('Declare a stinger track in the song\'s code first: stinger("win", fn), whose clips play only as a stinger. This song has none.');
      }
      if (!stingers.includes(track)) {
        if (tracks.some((t) => t.key === track)) {
          throw fail(`Declare ${track} with stinger("${track}", …) in the song's code, so its clips don't also play in the arrangement: a stinger plays a stinger track.`);
        }
        throw fail(`Name one of the song's stinger tracks: ${either(stingers)}. It has no stinger track ${String(track)}.`);
      }
      if (options !== undefined && (options === null || typeof options !== "object")) {
        throw fail(`stinger takes its options as { at }: { at: "beat" }, not ${String(options)}.`);
      }
      const at = options?.at ?? "beat";
      if (!STINGS.includes(at)) throw fail(`at is "beat" or "bar", not ${shown(at)}.`);
      // The take: never the one played last, drawn as a sound effect's is (GAME-14, GAME-24).
      const n = p.stingers?.[track] ?? 0;
      if (n === 0) return;
      const k = take(random, n, last.get(track));
      last.set(track, k);
      drawn.push([track, k]);
      after(() => p.stinger(track, k, at)).catch(() => {});
    },
    set(control, value, options) {
      open();
      const c = origins.get(control);
      if (!c) {
        const setting = settings.get(control);
        if (setting) throw fail(`\`${setting.slot}\` decides what is built, so changing it needs the song's code, which a web bundle doesn't carry.`);
        throw fail(`This song has no control ${control}.`);
      }
      if (typeof value !== "number" || !Number.isFinite(value)) throw fail(`${control} takes a number, not ${String(value)}.`);
      // GAME-6: a game value, by its name, glides there over `over` seconds.
      if (options !== undefined && (options === null || typeof options !== "object")) {
        throw fail(`set takes its options as { over }, in seconds: { over: 2 }, not ${String(options)}.`);
      }
      const over = options?.over ?? 0;
      if (typeof over !== "number" || !Number.isFinite(over) || over < 0) throw fail(`over takes seconds: a number, 0 or more, not ${String(over)}.`);
      if (over > 0 && c.origin?.value === undefined) throw fail(`Set ${control} without over: only a game value glides.`);
      // WEB-57: past what a cut sampler's recordings were kept for, it would read what isn't there.
      const limit = limits.get(control);
      if (limit && value > limit.most) throw fail(limit.words);
      c.shown.value = value;
      // A new Worker (WEB-15) is sent where a glide was going, as a step.
      sets.set(control, { origin: c.origin, value });
      lastSet = after(() => p.set(c.origin, value, over));
      lastSet.catch(() => {});
    },
    async render({ from = 0, seconds } = {}) {
      open();
      await recovering?.catch(() => {});
      let bytes;
      try {
        bytes = await p.render({ from, seconds });
      } catch (e) {
        if (!e.stuck) throw e;
        // WEB-15: the watchdog stopped it; the new Worker says why, in ABI-7's words.
        await recovering;
        throw fail(e.stuck.words);
      }
      const [left, right] = samples(bytes);
      return { left, right, wav: () => new Blob([bytes], { type: "audio/wav" }) };
    },
    /** WEB-14: a feed on `track`, opened by the page: a Feed. */
    feed(track, options) {
      if (closed) return Promise.reject(fail("This song is closed."));
      return feeds.feed(track, options);
    },
    /** WEB-14: feed/1 for a relay. */
    feeds: feeds.relay,
    on(event, f) {
      open();
      const set = listeners[event];
      if (!set) throw fail(`A song tells "state", "fault", "beat", "bar" and "part", not "${event}".`);
      set.add(f);
      return () => set.delete(f);
    },
    async close() {
      if (closed) return;
      closed = true;
      life?.close();
      feeds.close();
      await recovering?.catch(() => {});
      await starting?.catch(() => {});
      if (p.streaming) await p.stop();
      p.close();
      if (made) await context.close();
    },
  };
  Object.defineProperty(s, TAP, {
    value: {
      stream: (o) => p.stream(o),
      capture: (frames) => p.capture(frames),
      /** WEB-17: the next frames as they go into the ring, at the context's rate. */
      captureOut: (frames) => p.capture(frames, { out: true }),
      state: () => p.state(),
      /** WEB-17: the ring's length, in the context's frames, once a play has started. */
      get ring() {
        return context ? ringAt(context.sampleRate) : null;
      },
      /** How late the song plays, in frames: live from beat 0, its first `latency` frames are
       * silence, and the render's follow (RENDER-19, RENDER-33). */
      latency: p.latency,
      get lastSet() {
        return lastSet;
      },
      get context() {
        return context;
      },
      /** The play's AudioWorkletNode, once a play has started. */
      get node() {
        return p.node;
      },
      /** GAME-15: every line told so far, { kind, value, frame, time }. */
      lines: told,
      /** GAME-14: every take a stinger drew, [track, take]. */
      takes: drawn,
      /** WEB-15: each stop of the watchdog's, with its times. */
      get stops() {
        return p.stops;
      },
      /** WEB-15: the next new Worker's stream, `frames` from its first. */
      captureRestart(frames) {
        return new Promise((resolve, reject) => (armed = { frames, resolve, reject }));
      },
      get recovering() {
        return recovering;
      },
    },
  });
  return s;
}

/** WEB-59: a line per pack the bundle gives out, from its manifest as it is: each of its `packs`,
 * in order, then each other pack a note of the song's own recordings names, in the order `credits`
 * first names it. Authors (and a licence `packs` lacks) come from the credits; `cut` from
 * `recordings`. `m2 export` prints the same lines for the packs that ask (web::credits). */
function creditsOf(m) {
  const text = (v) => (typeof v === "string" ? v : null);
  const lines = (m.packs ?? [])
    .filter((p) => typeof p?.name === "string")
    .map((p) => ({ name: p.name, version: text(p.version), authors: null, license: text(p.license), credit: false, cut: false }));
  for (const c of m.credits ?? []) {
    const from = c?.from;
    if (from === null || typeof from !== "object" || typeof from.pack !== "string") continue;
    const version = text(from.version);
    let line = lines.find((l) => l.name === from.pack && l.version === version);
    if (!line) {
      line = { name: from.pack, version, authors: null, license: null, credit: false, cut: false };
      lines.push(line);
    }
    line.authors ??= text(from.author);
    line.license ??= text(from.license);
  }
  for (const r of m.recordings ?? []) {
    if (!(r.kept > 0 && r.kept < r.frames)) continue;
    for (const l of lines) if (l.version !== null && r.path.startsWith(`packs/${l.name}/${l.version}/`)) l.cut = true;
  }
  // A Creative Commons licence with attribution, any version or kind, asks for a credit.
  for (const l of lines) l.credit = l.license !== null && /CC-BY/i.test(l.license);
  return lines;
}

/** A 24-bit stereo WAV's samples, as numbers from -1 to 1: one Float32Array a channel. */
function samples(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 12;
  const tag = (o) => String.fromCharCode(bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]);
  while (at + 8 <= view.byteLength && tag(at) !== "data") at += 8 + view.getUint32(at + 4, true);
  const start = at + 8;
  const frames = Math.floor(Math.min(view.getUint32(at + 4, true), view.byteLength - start) / 6);
  const left = new Float32Array(frames);
  const right = new Float32Array(frames);
  const int24 = (o) => view.getUint8(o) | (view.getUint8(o + 1) << 8) | (view.getInt8(o + 2) << 16);
  for (let i = 0; i < frames; i++) {
    left[i] = int24(start + 6 * i) / 8388607;
    right[i] = int24(start + 6 * i + 3) / 8388607;
  }
  return [left, right];
}
