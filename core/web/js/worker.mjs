// In short: the web engine in a dedicated Worker (WEB-7; the web engine note, decision 1 and track
// `web-chrome`). A Worker's floats are WebAssembly's own, so the engine gives the app's bits here,
// where the AudioWorklet's thread would flush subnormals. The song plays as the app plays it, by
// its live engine (WEB-11): transport commands at the next block line, a control's cells written
// as a SetCell (WEB-13). player.mjs starts it and sends it messages, each with an `id` its answer
// carries back ({ id, ... }, or { id, error } in words):
//
//   { op: "load", engine, mark }         the engine module, fetched from its URL; `mark`, the
//                                        watchdog's SharedArrayBuffer (engine.mjs's MARK), in a
//                                        cross-origin isolated page: then a stranger's module may
//                                        run, each call into it marked (WEB-15)
//   { op: "open", bundle, integrity, maxBytes, maxMemory, cache, leftOut, live }
//                                        a web bundle, fetched and checked (bundle.mjs, WEB-8), given
//                                        to the engine and opened, ready to play (built with each
//                                        box of `leftOut` left out; not built when `live` is
//                                        false): answers { song, manifest, controls, latency,
//                                        strangers, stingers }, `stingers` how many takes each
//                                        stinger track has (GAME-14), `latency` how late it plays, in frames
//                                        (RENDER-19; 0 when not built), `strangers` whether the
//                                        watchdog must watch. Meanwhile { id, progress: [done,
//                                        total] }, in bytes, as they come
//   { op: "slow", node, doing }          the words of the call the watchdog stopped into box
//                                        `node` while this Worker's last was `doing` it (WEB-15):
//                                        answers { words }
//   { op: "abort", of }                  stops the open `of`: "Opening the song was stopped."
//   { op: "render", from, seconds }      a WAV, as song.render: answers { wav } (transferred)
//   { op: "stream", from, frames, block } the offline render's stream of `frames` frames from
//                                        `from` s, pulled `block` frames at a time: answers
//                                        { left, right } (transferred; for tests)
//   { op: "play", ring | port, frames, play, seek, from, rate }
//                                        the song as it plays, into the ring (a SharedArrayBuffer,
//                                        ring.mjs) or a MessagePort to the worklet, `frames` long,
//                                        a block at a time, waiting on the worklet while it is
//                                        full, until "end"; at `rate`, the context's: converted
//                                        by the app's resampler when it isn't the song's (WEB-17),
//                                        each engine block it needs made as it needs it, so
//                                        frames and counts of the ring are the context's, and
//                                        every frame told the page is the song's; `seek` (a beat, or `from` seconds) and
//                                        `play` are its first block's commands. Answers { filled } once the ring
//                                        has first filled, then, at the end, { stopped, written,
//                                        busy } (busy: ms spent in the engine)
//   { op: "end" }                        ends the play: the ring stopped
//   { op: "cmd", cmd, beat, start, end, at, part }
//                                        a transport command ("play", "stop", "seek", "loop"; a
//                                        loop without `start` is none; "to", a move to the part
//                                        named `part`, from beat `start` to `end`, at the next
//                                        line of `at`, GAME-12), at the next block line; with no
//                                        play running, applied at once, by a block rendered while
//                                        stopped. Answers {}
//   { op: "stinger", track, take, at }   take `take` of stinger track `track` from the next line
//                                        of `at` (GAME-14), at the next block line (with no play
//                                        running, the play's first). Answers { heard }: false
//                                        when its lane plays nowhere
//   { op: "set", origin, value, over }   a control's cells: answers { at }, the frame of the play
//                                        (the engine's, at the song's rate) whose block line it is
//                                        heard from; with `over` seconds, a game value glides there,
//                                        a step at each block line from that one (GAME-6)
//   { op: "feeds" }                      what a page's feeds need of the song (WEB-14): answers
//                                        { song }: its arrangement, rate and the parts that aren't
//                                        tracks
//   { op: "feed", feed, lane, notes }    a feed's notes (a Float64Array, four numbers a note)
//                                        into its lane's feed half at the next block line (FEED-2,
//                                        WEB-14): answers { heard, silent, at }, `heard` false when
//                                        the lane plays nowhere, `at` as set's
//   { op: "takes" }                      the song's takes, as a sound bank (GAME-21): answers
//                                        { takes: [{ track, lane, clip, start, length }] }
//   { op: "bake", track, lane, clip, cache }
//                                        a take baked (GAME-22), or read from Cache Storage when
//                                        this engine baked it for this bundle before (GAME-23;
//                                        not with `cache` false): answers { left, right, rate,
//                                        baked }, its frames at the song's rate (transferred),
//                                        `baked` false when read from the cache
//   { op: "capture", frames, out }       the next `frames` frames the play makes: the engine's, at
//                                        the song's rate; with `out`, as they go into the ring,
//                                        at the context's. Answers { left, right, from }, `from`
//                                        the play's frame it starts at, counted the same way
//                                        (for tests)
//
// And, unasked: { event: "state", state } for each command applied (`why`: play, stop, seek,
// loop, to), a move that landed (moved, GAME-12), the song's end (ended) and, while it plays, once
// every 100 ms of song heard (time), each saying the part it is in and the move that waits;
// { event: "lines", lines } for the lines each block of a play played (GAME-15): [{ kind, value,
// frame, time }], `kind` "beat", "bar" or "part", `value` the beat, the bar (from 1) or the part's
// name, `frame` the play's frame it sounds at (the engine's, at the song's rate), `time` the
// context's time it sounds at: told once the worklet has started, about a ring ahead;
// { event: "fault", fault } for each sound that stopped (WEB-12); and, while the stream runs, once
// every 50 ms of song the worklet reads, { event: "heard", heard: { beat, playing, loop, cmds } }:
// where it is heard, and how many transport commands were applied by then (WEB-14).
import { CACHE, fetchBundle } from "./bundle.mjs";
import { DOING, MARK, load } from "./engine.mjs";
import { BLOCK, PortWriter, Shared } from "./ring.mjs";

/** The root every bundle's files are given under. */
const ROOT = "/song";
const CMDS = { play: 0, stop: 1, seek: 2, loop: 3 };
let engine = null;
let song = null;
let live = null;
let rate = 48000;
/** The rate the play running plays at: its context's (WEB-17). */
let outRate = 48000;
/** The opens under way, by id: what stops each. */
const opening = new Map();
/** The play running: its ring's writer. */
let playing = null;
/** Frames the play running has made: the engine's, and the ring's (at the context's rate); and
 * the commands given since the last block. */
let made = 0;
let out = 0;
let given = [];
/** The last blocks made, [end, heard after it, playing, loop, applied], to place what the worklet
 * reads. */
const history = [];
let told = 0;
/** Where the worklet was when its place was last told to the page's feeds (WEB-14). */
let toldFeeds = 0;
/** The transport commands applied so far, the song's end's Stop among them: the page's feeds pass
 * over a place told from before the last command they sent (WEB-14). */
let applied = 0;
let underruns = 0;
let capture = null;
let captureOut = null;
/** The song's parts (the manifest's, GAME-10); the last move asked for, which the states say while
 * it waits (GAME-12); the beat of a waiting move's line, after the last block; and how late the
 * song plays, in frames (RENDER-19). */
let parts = [];
let asked = null;
let waiting = null;
let late = 0;
/** The lines a play's blocks played, waiting for the worklet's start to place them (GAME-15). */
let lines = [];
/** The watchdog's mark (WEB-15), when the page shares one; and the page's transport commands
 * applied so far. */
let marks = null;
let beats = null;
let taken = 0;
/** The engine module's bytes and the bundle's manifest, whose hashes key a baked take (GAME-23). */
let engineBytes = null;
let manifestBytes = null;
const hex = async (b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map((x) => x.toString(16).padStart(2, "0")).join("");
/** GAME-23: where a take is kept, by the engine's hash, the bundle's, and the take's names. */
async function takeKey({ track, lane, clip }) {
  const parts = [await hex(engineBytes), await hex(manifestBytes), track, lane, clip];
  return `https://music2.invalid/take/${parts.map(encodeURIComponent).join("/")}`;
}
/** Cache Storage's store of checked files and takes, or null where there is none (WEB-8). */
async function store() {
  try {
    return globalThis.caches ? await caches.open(CACHE) : null;
  } catch {
    return null;
  }
}

/** What this Worker does now, where the watchdog reads it. */
const doing = (what) => marks && Atomics.store(marks, MARK.DOING, what);

/** A state, as WEB-12 says it, at transport frame `frame`. */
function state(why, frame, s) {
  const { beat, bar, seconds } = live.at(frame);
  const at = waiting === null || !asked ? null : { part: asked.part, at: asked.at, beat: waiting };
  return { why, playing: s.playing, beat, bar, seconds, loop: s.loop, part: partAt(beat), waiting: at, underruns };
}

/** The name of the part `beat` is in (GAME-10), or null. */
function partAt(beat) {
  return parts.find((p) => p.start <= beat && beat < p.end)?.name ?? null;
}

/** The lines told so far placed in the context's time and sent (GAME-15): frame `n` of the ring
 * sounds at the context's frame `start + n + 128 × underruns`, the ring's frames at the context's
 * rate. Nothing until the worklet has read its first frame. */
function placeLines({ start, underruns: u }) {
  if (start === null || start === undefined || lines.length === 0) return;
  const told = lines.map(({ kind, value, frame }) => {
    const n = (frame * outRate) / rate;
    return { kind, value, frame, time: (start + n + BLOCK * u) / outRate };
  });
  lines = [];
  postMessage({ event: "lines", lines: told });
}

/** The next block of the ring: as many of the song's blocks as it takes, at the context's rate
 * (WEB-17); with no play running, one of the song's, which goes nowhere. */
function block(writer) {
  if (!writer) return stepped(live.step(), false);
  const f = live.fill(BLOCK);
  // Into the ring first: the frames are over the engine's memory, which a later call may move.
  writer.write(f.left, f.right);
  if (captureOut) captureOut = into(captureOut, f.left, f.right);
  out += BLOCK;
  const was = made;
  // The lines each block played, at the play's frame they sound at: L frames after their own.
  f.blocks.forEach((b, i) => {
    for (const { off, kind, value } of b.lines) {
      lines.push({ kind, value: kind === "part" ? (parts[value]?.name ?? null) : value, frame: was + BLOCK * i + off + late });
    }
  });
  for (const s of f.blocks) stepped(s, true);
  // The sounds that stopped, looked at once every 16 of the song's blocks.
  const every = 16 * BLOCK;
  if (Math.floor(made / every) > Math.floor(was / every)) for (const fault of live.faults()) postMessage({ event: "fault", fault });
}

/** `frames` into a capture, sent once it is full: the capture, or null once sent. */
function into(c, left, right) {
  const n = Math.min(left.length, c.left.length - c.at);
  c.left.set(left.subarray(0, n), c.at);
  c.right.set(right.subarray(0, n), c.at);
  c.at += n;
  if (c.at < c.left.length) return c;
  postMessage({ id: c.id, left: c.left, right: c.right, from: c.from }, [c.left.buffer, c.right.buffer]);
  return null;
}

/** One of the song's blocks made: the states it gives, and, in a play, where it is heard. */
function stepped(s, playing) {
  // Its frames first, while they are where the engine left them.
  if (playing && capture) capture = into(capture, s.left, s.right);
  waiting = s.waiting;
  for (const why of given) postMessage({ event: "state", state: state(why, s.line, s) });
  if (s.landed) {
    // Where it landed: the part's start, as its marker says it (GAME-12).
    const moved = state("moved", s.landed.frame, s);
    const p = parts.find((x) => x.name === asked?.part);
    if (p) [moved.beat, moved.part] = [p.start, p.name];
    postMessage({ event: "state", state: moved });
  }
  applied += given.length;
  taken += given.length;
  given = [];
  if (marks) {
    // Where the transport is after this block, for a Worker that takes the song on (WEB-15).
    let beat = live.at(s.playing ? s.line + BLOCK : s.line).beat;
    if (s.loop && beat >= s.loop.end && s.loop.end > s.loop.start) beat = s.loop.start + (beat - s.loop.end);
    beats[MARK.BEAT] = beat;
    Atomics.store(marks, MARK.PLAYING, s.playing && !s.ended ? 1 : 0);
    Atomics.store(marks, MARK.TAKEN, taken);
  }
  if (s.ended) {
    applied += 1;
    postMessage({ event: "state", state: state("ended", s.line, s) });
  }
  // A block rendered while no play runs goes nowhere, and counts as no frame of a play.
  if (!playing) return;
  made += BLOCK;
  history.push([made, s.heard, s.playing, s.loop, applied]);
  if (history.length > 1024) history.splice(0, history.length - 1024);
}

/** While it plays, where the worklet is: a `time` state once every 100 ms of song it has read;
 * and, for the page's feeds, once every 50 ms, stopped or not (WEB-14). `count` is the frames it
 * has read, at the context's rate: where that is in the song's frames, the history's (WEB-17). */
function look(count) {
  const read = outRate === rate ? count : (count * rate) / outRate;
  if (read - toldFeeds >= rate / 20) {
    toldFeeds = read;
    const h = history.find(([end]) => end > read);
    if (h) {
      const [end, heard, playing, loop, cmds] = h;
      const frame = playing ? Math.max(0, heard - (end - read)) : heard;
      postMessage({ event: "heard", heard: { beat: live.at(frame).beat, playing, loop, cmds } });
    }
  }
  if (read - told < rate / 10) return;
  told = read;
  const h = history.find(([end]) => end > read);
  if (!h || !h[2]) return;
  const [end, heard, , loop] = h;
  postMessage({ event: "state", state: state("time", Math.max(0, heard - (end - read)), { playing: true, loop }) });
}

/** A transport command for the next block line, told once applied. */
function command({ cmd, beat, start, end, at, part }) {
  if (cmd === "to") {
    live.to(start, end, at);
    asked = { part, at };
  } else if (cmd === "loop" && start === undefined) live.cmd(4);
  else live.cmd(CMDS[cmd], cmd === "seek" ? beat : start, end);
  given.push(cmd);
}

function opened() {
  if (!song) throw new Error("No song is open");
  return song;
}

const ops = {
  async load({ engine: url, mark }) {
    const answer = await fetch(url);
    if (!answer.ok) throw new Error(`Couldn't fetch the engine, ${url}: ${answer.status} ${answer.statusText}`);
    if (mark) [marks, beats] = [new Int32Array(mark, 0, 6), new Float64Array(mark, 0, MARK.BYTES / 8)];
    engineBytes = await answer.arrayBuffer();
    engine = await load(engineBytes, { mark });
    return {};
  },
  async open({ id, bundle, integrity, maxBytes, maxMemory, cache, leftOut = [], live: build = true }) {
    if (playing) throw new Error("A song is playing: end it first");
    song = null;
    live = null;
    const stop = new AbortController();
    opening.set(id, stop);
    try {
      const progress = (done, total) => postMessage({ id, progress: [done, total] });
      const { manifest, files } = await fetchBundle(bundle, { reads: engine.reads(), integrity, maxBytes, maxMemory, cache, signal: stop.signal, progress });
      engine.forget();
      manifestBytes = files[0][1];
      for (const [path, bytes] of files) engine.give(`${ROOT}/${path}`, bytes);
      doing(DOING.OPEN);
      song = engine.open(ROOT);
      live = build ? song.live(leftOut) : null;
      rate = manifest.song.sample_rate;
      [parts, asked, waiting, lines] = [manifest.parts ?? [], null, null, []];
      late = live ? live.latency() : 0;
      [made, out, given, told, toldFeeds, applied, underruns, capture, captureOut, taken] = [0, 0, [], 0, 0, 0, 0, null, null, 0];
      history.length = 0;
      const controls = files.find(([p]) => p === "controls.json")?.[1];
      return {
        song: manifest.song,
        manifest,
        controls: controls ? JSON.parse(new TextDecoder().decode(controls)) : { controls: [] },
        latency: live ? live.latency() : 0,
        strangers: engine.strangers(),
        stingers: song.stingers(),
      };
    } finally {
      opening.delete(id);
      doing(DOING.PLAY);
    }
  },
  slow({ node, doing: what }) {
    return { words: opened().slow(node, what) };
  },
  abort({ of }) {
    opening.get(of)?.abort();
    return {};
  },
  render({ from, seconds }) {
    doing(DOING.RENDER);
    try {
      const wav = opened().render({ from, seconds });
      return [{ wav }, [wav.buffer]];
    } finally {
      doing(DOING.PLAY);
    }
  },
  stream({ from, frames, block: size }) {
    doing(DOING.RENDER);
    const s = opened().play({ from });
    const left = new Float32Array(frames);
    const right = new Float32Array(frames);
    for (let at = 0; at < frames; at += size) {
      const [l, r] = s.next(Math.min(size, frames - at));
      left.set(l, at);
      right.set(r, at);
    }
    doing(DOING.PLAY);
    return [{ left, right }, [left.buffer, right.buffer]];
  },
  async play({ id, ring, port, frames, play, seek, from, rate: at = rate }) {
    opened();
    if (playing) throw new Error("The song is playing already");
    live.output(at);
    outRate = at;
    const writer = ring ? new Shared(ring) : new PortWriter(port, frames);
    playing = writer;
    [made, out, told, toldFeeds, lines] = [0, 0, 0, 0, []];
    history.length = 0;
    if (capture?.at === 0) capture.from = 0;
    if (captureOut?.at === 0) captureOut.from = 0;
    if (Number.isFinite(from) && from > 0) seek = live.at(Math.round(from * rate)).beat;
    if (Number.isFinite(seek)) command({ cmd: "seek", beat: seek });
    if (play) command({ cmd: "play" });
    let busy = 0;
    let filled = false;
    try {
      for (;;) {
        const now = writer.counts();
        if (now.stopped) break;
        underruns = now.underruns;
        placeLines(now);
        look(now.read);
        if (now.filled && !filled) {
          filled = true;
          postMessage({ id, filled: true });
        }
        if (writer.room() < BLOCK) {
          // Full: wait for the worklet to read, or to be stopped. Messages are heard meanwhile.
          await writer.wait();
          continue;
        }
        const t0 = performance.now();
        block(writer);
        busy += performance.now() - t0;
      }
    } catch (e) {
      // The worklet plays silence from here, and counts nothing.
      writer.stop();
      throw e;
    } finally {
      playing = null;
    }
    return { stopped: true, written: writer.counts().written, busy };
  },
  end() {
    playing?.stop();
    return {};
  },
  cmd(m) {
    opened();
    command(m);
    // No play running: the engine runs a block while stopped, so the command is applied now.
    if (!playing) block(null);
    return {};
  },
  stinger({ track, take, at }) {
    opened();
    // Before the first play, it waits in the engine's inbox for the stream's first block.
    return { heard: live.stinger(track, take, at).heard };
  },
  feeds() {
    return { song: opened().forFeeds() };
  },
  feed({ feed, lane, notes }) {
    opened();
    return { ...live.feed(feed, lane, notes), at: made };
  },
  set({ origin, value, over = 0 }) {
    opened();
    live.set(origin, value, over);
    return { at: made };
  },
  takes() {
    return { takes: opened().takes() };
  },
  async bake({ track, lane, clip, cache = true }) {
    const song = opened();
    const take = { track, lane, clip };
    const kept = cache ? await store() : null;
    const key = kept ? await takeKey(take) : null;
    const answer = (left, right, baked) => [{ left, right, rate, baked }, [left.buffer, right.buffer]];
    if (kept) {
      // A take kept is held to its size; one that isn't is dropped and baked again.
      try {
        const got = await kept.match(key);
        if (got) {
          const frames = Number(got.headers.get("x-m2-frames"));
          const bytes = await got.arrayBuffer();
          if (Number.isSafeInteger(frames) && frames > 0 && Number(got.headers.get("x-m2-rate")) === rate && bytes.byteLength === 8 * frames) {
            return answer(new Float32Array(bytes.slice(0, 4 * frames)), new Float32Array(bytes.slice(4 * frames)), false);
          }
          await kept.delete(key);
        }
      } catch {
        // A cache that can't be read is passed by.
      }
    }
    doing(DOING.RENDER);
    let left;
    let right;
    try {
      [left, right] = song.bake(take);
    } finally {
      doing(DOING.PLAY);
    }
    if (kept) {
      try {
        const body = new Uint8Array(8 * left.length);
        body.set(new Uint8Array(left.buffer, left.byteOffset, left.byteLength), 0);
        body.set(new Uint8Array(right.buffer, right.byteOffset, right.byteLength), 4 * left.length);
        const headers = { "Content-Type": "application/octet-stream", "x-m2-frames": String(left.length), "x-m2-rate": String(rate) };
        await kept.put(key, new Response(body, { headers }));
      } catch {
        // A cache that can't be written (a full disk) is passed by.
      }
    }
    return answer(left, right, true);
  },
  capture({ id, frames, out: ring = false }) {
    opened();
    const c = { id, left: new Float32Array(frames), right: new Float32Array(frames), at: 0, from: ring ? out : made };
    if (ring) captureOut = c;
    else capture = c;
    return null;
  },
};

onmessage = async ({ data }) => {
  const { id, op } = data;
  try {
    if (!ops[op]) throw new Error(`no such message: ${op}`);
    if (op !== "load" && !engine) throw new Error("The engine isn't loaded");
    const got = await ops[op](data);
    // A capture answers once it is full.
    if (got === null) return;
    const [answer, transfer] = Array.isArray(got) ? got : [got, []];
    postMessage({ id, ...answer }, transfer);
  } catch (e) {
    postMessage({ id, error: String(e?.message ?? e) });
  }
};
