// In short: one loader for a game's sound (GAME-80 to GAME-85; the loading note, track
// `game-load`). A game loads songs, sound banks and plain audio files from any address, in
// **levels**: each address is one **item**, which waits for one of the game's 6 downloads, comes,
// is prepared (a song built, a bank's takes baked, a file decoded) and is ready, or fails in words
// of its own while the rest load. A level tells a loading bar its bytes (`progress`), stops with
// its `signal`, loads again what failed (`retry`) and lets everything go (`free`). game.mjs makes
// the loader for each game; its object's `load` and `gameAudio` itself are its callers.
//
//   const loading = loader(game)     game: { context, gains, engine, open, cache, loop, seed,
//                                    hidden, maxSeconds, sounds, freed, banks, stop(name) }
//   const level = loading.load(items, options)
//                                    items: { music, sounds, files } (checked by `checkItems`),
//                                    options: { progress, signal, cache, loop, maxSeconds } (by
//                                    `checkOptions`); gameAudio's own level is one, which only its
//                                    close() frees, as only it knows the level
//   level.music, level.sounds, level.ready(name), level.progress, level.retry(), level.free()
//   checkItems(items, who), checkOptions(options, who)   the refusals, before anything is fetched
//
// A plain file is fetched as a bundle's file is (NET-7), on the page's thread: the browser fetches
// off it, and decodes off it (`decodeAudioData`), so only its bytes are copied here. A bundle is
// fetched and opened by a Worker of its own (player.mjs), and a bank's takes baked there.
import { CACHE, size, unread } from "./bundle.mjs";
import { player } from "./player.mjs";

/** GAME-81: the longest a plain file may be unless told, in seconds; and the most bytes a second
 * of audio can take: two channels of 32-bit floats at 96 kHz. */
export const MAX_SECONDS = 120;
const BYTES_A_SECOND = 768_000;
/** GAME-82: the most items of a game that download at once: the browser's own limit for a site. */
const AT_ONCE = 6;
/** GAME-83: the least time between two calls of `progress` with no change of state between, in ms. */
const EVERY = 50;
/** EVERY on this page's clock, and one ms more: WebKit and Firefox count `performance.now()` in
 * whole ms on a page that isn't cross-origin isolated, so a bar that reads the clock in its call
 * could see two calls EVERY less one ms apart. */
const GAP = EVERY + 1;
/** GAME-83: the most `fraction` is before every item is ready or failed. */
const ALMOST = 0.99;
const ITEMS = ["music", "sounds", "files"];
export const OPTIONS = ["progress", "signal", "cache", "loop", "maxSeconds"];
const fail = (words) => new Error(words);
/** GAME-85: the words of a sound named music in a level with music: a file's, and a bank's track's. */
const MUSIC_FILE = 'A level with music can\'t have a sound named music: ready("music") waits for its song. Give the sound another name.';
const MUSIC_TRACK = 'The sound bank has a track named music, and its level has music: ready("music") waits for the song. Rename the track, or load the bank in a level without music.';

/** "a, b and c" or "a, b or c". (No `Array.prototype.at`: Safari has it only from 15.4, WEB-41.) */
export const listed = (names, last) => (names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} ${last} ${names[names.length - 1]}`);
/** A value as a refusal shows it. */
export const shown = (v) => (typeof v === "string" ? v : v !== null && typeof v === "object" ? JSON.stringify(v) ?? String(v) : String(v));
/** Seconds as words say them: 1.5, 120, 0.01. */
const secs = (s) => String(Math.round(s * 100) / 100);
/** An address as a refusal shows it: as given, without its query, which may hold a token (NET-6). */
const bare = (address) => address.split(/[?#]/)[0];

/** NET-7, GAME-81: a plain file's address, read against the page's, or the words why not. */
function address(name, given) {
  let u;
  try {
    u = new URL(given, globalThis.location?.href);
  } catch {
    throw fail(`${name}'s address doesn't read as one: ${given}.`);
  }
  if (u.username || u.password) throw fail(`${name}'s address has a name or password in it: music2 sends neither.`);
  const here = ["localhost", "127.0.0.1", "[::1]"].includes(u.hostname);
  if (!(u.protocol === "https:" || (u.protocol === "http:" && here))) throw fail(`${name}'s address: music2 opens files over https only (or http on this computer, for testing).`);
  return u;
}

/** GAME-81: `sha256-<base64>` as hex, or the words why not. */
function pinned(name, integrity) {
  const raw = typeof integrity === "string" && /^sha256-([A-Za-z0-9+/]{43}=)$/.exec(integrity);
  const bytes = raw && Uint8Array.from(atob(raw[1]), (c) => c.charCodeAt(0));
  if (!bytes || bytes.length !== 32) throw fail(`${name}'s integrity is sha256- and the file's SHA-256 in base64: not ${shown(integrity)}.`);
  return [...bytes].map((x) => x.toString(16).padStart(2, "0")).join("");
}

/** GAME-80, GAME-84: what `who` ("load" or "gameAudio") is given to load, checked: { music,
 * sounds, files: [{ name, takes: [{ address, url, hex }] }] }; or the words why not. */
export function checkItems(items, who) {
  if (who === "load") {
    if (items === null || typeof items !== "object" || Array.isArray(items)) throw fail(`load takes what to load as { music, sounds, files }: not ${shown(items)}.`);
    for (const k of Object.keys(items)) if (!ITEMS.includes(k)) throw fail(`load takes ${listed(ITEMS, "and")}, not ${k}.`);
  }
  const { music = null, sounds = null, files = null } = items;
  const out = { music, sounds, files: [] };
  if (files !== null && (typeof files !== "object" || Array.isArray(files))) throw fail(`files takes each sound's name and its address: { roar: "/audio/roar.mp3" }, not ${shown(files)}.`);
  for (const [name, value] of Object.entries(files ?? {})) {
    const wrong = () => fail(`files takes each sound's address, { url, integrity } or a list of them, its takes: not ${shown(value)} for ${name}.`);
    const list = Array.isArray(value) ? value : [value];
    if (name === "" || list.length === 0) throw wrong();
    const takes = list.map((t) => {
      if (typeof t === "string") return { address: t, url: address(name, t), hex: null };
      if (t === null || typeof t !== "object" || typeof t.url !== "string" || Object.keys(t).some((k) => k !== "url" && k !== "integrity")) throw wrong();
      return { address: t.url, url: address(name, t.url), hex: t.integrity === undefined ? null : pinned(name, t.integrity) };
    });
    out.files.push({ name, takes });
  }
  if (who === "load" && music === null && sounds === null && out.files.length === 0) throw fail("load needs something to load: music, sounds or files, each an address.");
  // GAME-85: ready("music") names a level's song, so no sound of such a level is called music.
  if (music !== null && out.files.some((f) => f.name === "music")) throw fail(MUSIC_FILE);
  return out;
}

/** GAME-83, GAME-84: a level's options (`who` "load"; gameAudio checks its own keys), or the words
 * why not. */
export function checkOptions(options, who) {
  if (options === null || typeof options !== "object") throw fail(`load's options are ${listed(OPTIONS, "and")}: not ${shown(options)}.`);
  if (who === "load") for (const k of Object.keys(options)) if (!OPTIONS.includes(k)) throw fail(`load's options are ${listed(OPTIONS, "and")}, not ${k}.`);
  const { progress, signal, cache, loop, maxSeconds } = options;
  if (progress !== undefined && typeof progress !== "function") throw fail(`progress takes a function, which is given how far the loading is: not ${shown(progress)}.`);
  if (signal !== undefined && !(typeof AbortSignal === "function" && signal instanceof AbortSignal)) throw fail(`signal takes an AbortSignal (an AbortController's signal): not ${shown(signal)}.`);
  if (cache !== undefined && cache !== true && cache !== false) throw fail(`cache takes true or false: not ${shown(cache)}.`);
  if (loop !== undefined && loop !== true && loop !== false) throw fail(`loop takes true or false: not ${shown(loop)}.`);
  if (maxSeconds !== undefined && !(typeof maxSeconds === "number" && Number.isFinite(maxSeconds) && maxSeconds > 0)) throw fail(`maxSeconds takes a number of seconds above 0, such as 120: not ${shown(maxSeconds)}.`);
}

/** GAME-82: `n` slots, given in the order asked; a wait its signal stops is taken back. */
function slots(n) {
  let left = n;
  const queue = [];
  const next = () => {
    while (left > 0 && queue.length) {
      left--;
      const w = queue.shift();
      w.signal.removeEventListener("abort", w.gone);
      let given = true;
      w.resolve(() => {
        if (!given) return;
        given = false;
        left++;
        next();
      });
    }
  };
  return {
    /** A slot: resolves to its release, once one is free; rejects when `signal` aborts first. */
    take(signal) {
      return new Promise((resolve, reject) => {
        if (signal.aborted) return reject(fail("stopped"));
        const w = { signal, resolve };
        w.gone = () => {
          const i = queue.indexOf(w);
          if (i >= 0) queue.splice(i, 1);
          reject(fail("stopped"));
        };
        signal.addEventListener("abort", w.gone, { once: true });
        queue.push(w);
        next();
      });
    },
  };
}

const hex = async (b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map((x) => x.toString(16).padStart(2, "0")).join("");
/** WEB-8's key: a file by its hash alone, at an address never fetched. */
const keyOf = (h) => `https://music2.invalid/sha256/${h}`;
async function store() {
  try {
    return globalThis.caches ? await caches.open(CACHE) : null;
  } catch {
    return null; // No cache here (a private window, a full disk): the file is fetched.
  }
}

/** The file's own name in `url`: its path's last part. */
const fileOf = (url) => {
  try {
    return decodeURIComponent(url.pathname.split("/").pop() || "") || url.host;
  } catch {
    return url.pathname.split("/").pop() || url.host;
  }
};

/** GAME-81: a plain file's bytes, fetched as NET-7 says and checked; `progress(done, total)` as
 * they come (total 0 while unknown). */
async function fetchFile({ name, url, hex: want }, { cache, maxSeconds, signal, progress }) {
  const stopped = () => fail("stopped");
  const host = url.host;
  const file = fileOf(url);
  const kept = want && cache ? await store() : null;
  if (kept) {
    try {
      const answer = await kept.match(keyOf(want));
      if (answer) {
        const b = new Uint8Array(await answer.arrayBuffer());
        if ((await hex(b)) === want) {
          progress(b.length, b.length);
          return b;
        }
        await kept.delete(keyOf(want));
      }
    } catch {
      // A cache that can't be read is passed by.
    }
  }
  if (signal.aborted) throw stopped();
  let answer;
  try {
    answer = await fetch(url, { method: "GET", credentials: "omit", referrerPolicy: "no-referrer", redirect: "manual", signal });
  } catch {
    if (signal.aborted) throw stopped();
    const words = await unread(`Couldn't load ${name} from ${host}`, url, bare(url.href), signal);
    if (signal.aborted) throw stopped();
    throw fail(words);
  }
  if (answer.type === "opaqueredirect" || (answer.status >= 300 && answer.status < 400)) {
    throw fail(`Couldn't load ${name} from ${host}: the server sends it elsewhere (a redirect), and music2 fetches only from the address it is given. Give it the address the server sends it to.`);
  }
  if (!answer.ok) throw fail(`Couldn't load ${name} from ${host}: the server answered ${answer.status}${answer.statusText ? ` ${answer.statusText}` : ""}. Check the address.`);
  // The bar's size, when the page may read it; the limit is held to the bytes as they come (NET-7).
  const said = Number(answer.headers.get("Content-Length"));
  const total = Number.isSafeInteger(said) && said > 0 ? said : 0;
  const limit = Math.floor(maxSeconds * BYTES_A_SECOND);
  progress(0, total);
  const reader = answer.body.getReader();
  const chunks = [];
  let got = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (got + value.length > limit) {
        reader.cancel().catch(() => {});
        throw fail(`${file}, from ${host}, is bigger than a file of ${secs(maxSeconds)} s can be (${size(limit)}): give maxSeconds a larger number, or make it shorter.`);
      }
      chunks.push(value);
      got += value.length;
      progress(got, total);
    }
  } catch (e) {
    if (signal.aborted) throw stopped();
    if (!(e instanceof TypeError)) throw e;
    throw fail(`Couldn't load ${name} from ${host}: the server stopped sending it. Try again: level.retry().`);
  }
  const bytes = new Uint8Array(got);
  let at = 0;
  for (const c of chunks) {
    bytes.set(c, at);
    at += c.length;
  }
  if (want) {
    if ((await hex(bytes)) !== want) throw fail(`${file}, from ${host}, isn't the file this game asked for: its hash differs from its integrity. The file changed, or its integrity is wrong.`);
    if (kept) {
      try {
        await kept.put(keyOf(want), new Response(bytes, { headers: { "Content-Type": "application/octet-stream" } }));
      } catch {
        // A cache that can't be written (a full disk) is passed by.
      }
    }
  }
  return bytes;
}

/** What a file's first bytes say it is, when they say it: words for a refusal. */
function sniff(b) {
  let i = 0;
  if (b[0] === 0xef && b[1] === 0xbb && b[2] === 0xbf) i = 3;
  while (i < b.length && i < 64 && (b[i] === 0x20 || b[i] === 0x09 || b[i] === 0x0a || b[i] === 0x0d)) i++;
  if (b[i] === 0x3c) return ": it is a web page (HTML). Check the address; a sound plays as an MP3, M4A or WAV file.";
  if (b[0] === 0x4f && b[1] === 0x67 && b[2] === 0x67 && b[3] === 0x53) return ": it is Ogg, which not every browser plays (an iPhone may not). Make it an MP3, M4A or WAV file.";
  return ". Make it an MP3, M4A or WAV file.";
}

/** GAME-80, GAME-81: a file's bytes decoded by the game's context, at most `maxSeconds` long. */
async function decode(context, bytes, { url }, maxSeconds) {
  const file = fileOf(url);
  const words = sniff(bytes.subarray(0, 64));
  let buffer;
  try {
    buffer = await context.decodeAudioData(bytes.byteOffset === 0 && bytes.byteLength === bytes.buffer.byteLength ? bytes.buffer : bytes.slice().buffer);
  } catch {
    throw fail(`${file}, from ${url.host}, isn't audio this browser can play${words}`);
  }
  if (buffer.duration > maxSeconds) {
    throw fail(`${file}, from ${url.host}, is ${secs(buffer.duration)} s long: a file may be ${secs(maxSeconds)} s at most here (maxSeconds). Give maxSeconds a larger number, or cut the file.`);
  }
  return buffer;
}

/** GAME-22, GAME-23: the sound bank at `url`, each take baked (or read from the cache) by a Worker
 * of its own: its takes by sound, the tracks without one, and what it cost. `progress(done,
 * total)` as its bytes come; `signal` stops it, the Worker ended. */
async function bank(url, { engine, cache, context, signal, progress }) {
  const t0 = performance.now();
  const p = await player({ engine });
  let gone = null;
  const stopped = new Promise((_, reject) => {
    gone = () => {
      p.close();
      reject(fail("stopped"));
    };
  });
  stopped.catch(() => {});
  signal.addEventListener("abort", gone, { once: true });
  const or = (x) => Promise.race([x, stopped]);
  try {
    if (signal.aborted) throw fail("stopped");
    await or(p.open(url, { cache, live: false, signal, progress }));
    const sounds = new Map();
    let [baked, kept] = [0, 0];
    for (const t of await or(p.takes())) {
      const { left, right, rate, baked: made } = await or(p.bake(t, { cache }));
      made ? baked++ : kept++;
      const buffer = context.createBuffer(2, left.length, rate);
      buffer.copyToChannel(left, 0);
      buffer.copyToChannel(right, 1);
      if (!sounds.has(t.track)) sounds.set(t.track, []);
      sounds.get(t.track).push({ ...t, buffer });
    }
    const none = p.manifest.tracks.map((t) => t.key).filter((k) => !sounds.has(k));
    return { sounds, none, baked, kept, ms: performance.now() - t0 };
  } finally {
    signal.removeEventListener("abort", gone);
    p.close();
  }
}

/** GAME-82 to GAME-85: the loader of game `g` (game.mjs's). */
export function loader(g) {
  const queue = slots(AT_ONCE);
  const levels = new Set();

  /** GAME-85: the words of a name taken. */
  const taken = (name, from) => fail(`A sound named ${name} is loaded already, from ${from}. Free that level first, or give this one another name.`);

  /** GAME-84: a level of `items` (checked), loaded in the background. */
  function load(items, { progress, signal, cache = g.cache, loop = g.loop, maxSeconds = g.maxSeconds } = {}) {
    // GAME-85: a file's name taken is refused before anything is fetched.
    const names = new Set();
    for (const f of items.files) {
      const had = g.sounds.get(f.name);
      if (had) throw taken(f.name, had.from);
      names.add(f.name);
    }
    const stop = new AbortController();
    let freed = false;
    let aborted = false;
    let freeing = null;
    const list = [];
    const item = (kind, name, address, more = {}) => {
      const x = { kind, name, address, state: "waiting", done: 0, total: 0, error: null, ...more };
      list.push(x);
      return x;
    };
    if (items.music !== null) item("music", "music", items.music);
    if (items.sounds !== null) item("sounds", "sounds", items.sounds);
    const files = items.files.map((f) => ({ name: f.name, from: bare(f.takes[0].address), items: f.takes.map((t) => item("file", f.name, t.address, { url: t.url, hex: t.hex })) }));
    /** The level's song, once ready; the bank's sounds' names, once it has opened. */
    let song = null;
    let bankNames = [];
    let bankStats = null;
    const waiters = [];
    const bankItem = list.find((x) => x.kind === "sounds") ?? null;
    const musicItem = list.find((x) => x.kind === "music") ?? null;

    // GAME-83: the bar. The last `p` given, the fraction it said, and its clock.
    let last = -Infinity;
    let timer = null;
    let shownFraction = 0;
    let p = null;
    const snapshot = () => {
      const settled = list.every((x) => x.state === "ready" || x.state === "failed");
      const known = list.filter((x) => x.total > 0 && x.state !== "failed");
      const mean = known.length ? known.reduce((a, x) => a + x.total, 0) / known.length : 0;
      let done = 0;
      let total = 0;
      for (const x of list) {
        done += x.done;
        total += x.state === "failed" ? x.done : x.total > 0 ? Math.max(x.total, x.done) : x.state === "ready" ? x.done : Math.max(mean, x.done);
      }
      const raw = total > 0 ? done / total : 0;
      shownFraction = settled ? 1 : Math.min(ALMOST, Math.max(shownFraction, raw));
      return {
        fraction: shownFraction,
        done,
        total: Math.round(total),
        items: list.map(({ name, kind, address, state, done: d, total: t, error }) => ({ name, kind, address, state, done: d, total: t, error })),
      };
    };
    p = snapshot();
    const emit = () => {
      if (timer !== null) clearTimeout(timer);
      timer = null;
      p = snapshot();
      // The time of the call itself, after the snapshot, which takes a while with many items.
      last = performance.now();
      if (!progress) return;
      try {
        progress(p);
      } catch (e) {
        // A bar that throws stops no loading: said as an uncaught error is.
        if (typeof reportError === "function") reportError(e);
        else setTimeout(() => Promise.reject(e));
      }
    };
    const tick = () => {
      timer = null;
      const wait = GAP - (performance.now() - last);
      if (wait > 0) timer = setTimeout(tick, wait);
      else emit();
    };
    /** Bytes came: told at most every EVERY ms (GAP on the page's clock). */
    const moved = () => {
      if (timer !== null) return;
      const wait = GAP - (performance.now() - last);
      if (wait <= 0) emit();
      else timer = setTimeout(tick, wait);
    };

    /** The error of `failed`, items that failed: the one's words, or each, a line each. */
    const errorOf = (failed, of = list.length) => {
      const e = fail(failed.length === 1 ? failed[0].error : `Some of this level didn't load (${failed.length} of ${of}):\n${failed.map((x) => x.error).join("\n")}`);
      e.failed = failed.map(({ name, kind, address, state, done, total, error }) => ({ name, kind, address, state, done, total, error }));
      return e;
    };
    const sounds = () => [...new Set([...files.map((f) => f.name), ...bankNames])].sort();
    const noName = (name) => {
      const have = sounds();
      const none = name === "music" ? "This level has no music, nor a sound named music" : `This level has no sound named ${name}`;
      return fail(`${none}: ${have.length ? `its sounds are ${listed(have, "and")}` : "it has none"}.`);
    };
    /** Each ready() waiting, answered once it can be. */
    const settle = () => {
      for (const w of [...waiters]) {
        let answer;
        if (w.name === undefined) {
          if (list.every((x) => x.state === "ready" || x.state === "failed")) {
            const failed = list.filter((x) => x.state === "failed");
            answer = failed.length ? ["reject", errorOf(failed)] : ["resolve"];
          }
        } else if (w.name === "music" && musicItem) {
          // GAME-84: the level's song alone.
          if (musicItem.state === "ready") answer = ["resolve"];
          else if (musicItem.state === "failed") answer = ["reject", errorOf([musicItem], 1)];
        } else {
          const f = files.find((x) => x.name === w.name);
          if (f) {
            const failed = f.items.filter((x) => x.state === "failed");
            if (failed.length) answer = ["reject", errorOf(failed, f.items.length)];
            else if (f.items.every((x) => x.state === "ready")) answer = ["resolve"];
          } else if (bankItem && bankItem.state === "failed") answer = ["reject", errorOf([bankItem], 1)];
          else if (bankItem && bankItem.state !== "ready") answer = null;
          else answer = bankNames.includes(w.name) ? ["resolve"] : ["reject", noName(w.name)];
        }
        if (!answer) continue;
        waiters.splice(waiters.indexOf(w), 1);
        answer[0] === "resolve" ? w.resolve() : w.reject(answer[1]);
      }
    };
    /** A file sound's state, from its items' (GAME-82). */
    const fileSound = (f) => {
      const s = g.sounds.get(f.name);
      if (!s || s.level !== lvl) return;
      const failed = f.items.find((x) => x.state === "failed");
      if (failed) [s.state, s.error, s.takes] = ["failed", failed.error, []];
      else if (f.items.every((x) => x.state === "ready")) [s.state, s.error, s.takes] = ["ready", null, f.items.map((x) => ({ file: x.address, buffer: x.buffer }))];
      else [s.state, s.error] = ["loading", null];
      if (s.state !== "failed") g.told.delete(f.name);
    };
    /** An item's change of state: told now, and to whatever waits on it. */
    const set = (x, state) => {
      x.state = state;
      if (x.kind === "file") {
        const f = files.find((y) => y.items.includes(x));
        if (!freed) fileSound(f);
      }
      // GAME-82: a bank whose names aren't known: loading, or failed while its level holds it.
      if (x === bankItem && state === "ready") g.banks.delete(bankItem);
      if (freed) return;
      emit();
      settle();
    };
    const stoppedWords = (x) => (x.kind === "music" ? "Loading the music was stopped." : x.kind === "sounds" ? "Loading the sound bank was stopped." : `Loading ${x.name} was stopped.`);

    /** One item's load, from waiting to ready or failed. */
    async function run(x) {
      let release = null;
      const done = () => {
        release?.();
        release = null;
      };
      const bytes = (d, t) => {
        x.done = d;
        if (t > 0) x.total = t;
        // A bundle's bytes all in: it is prepared (built, or baked) from here.
        if (x.kind !== "file" && x.total > 0 && x.done >= x.total && x.state === "downloading") {
          done();
          set(x, "preparing");
        } else moved();
      };
      try {
        release = await queue.take(stop.signal);
        set(x, "downloading");
        if (x.kind === "file") {
          const b = await fetchFile(x, { cache, maxSeconds, signal: stop.signal, progress: bytes });
          if (x.total < x.done) x.total = x.done;
          done();
          set(x, "preparing");
          x.buffer = await decode(g.context, b, x, maxSeconds);
          if (stop.signal.aborted) throw fail("stopped");
        } else if (x.kind === "music") {
          let m;
          try {
            m = await g.open(x.address, { context: g.context, hidden: g.hidden, cache, seed: g.seed, signal: stop.signal, progress: bytes }, g.gains.music);
          } catch (e) {
            if (stop.signal.aborted) throw e;
            throw fail(`The music didn't open: ${e?.message ?? e}`);
          }
          if (stop.signal.aborted) {
            await m.close().catch(() => {});
            throw fail("stopped");
          }
          // GAME-40: a game's music loops, waiting at its start: its first part, else the whole song.
          if (loop) {
            if (m.parts.length) m.to(m.parts[0].name, { at: "now" });
            else m.loop({ start: 0, end: m.beats });
          }
          song = m;
        } else {
          let b;
          try {
            b = await bank(x.address, { engine: g.engine, cache, context: g.context, signal: stop.signal, progress: bytes });
          } catch (e) {
            if (stop.signal.aborted) throw e;
            throw fail(`The sound bank didn't open: ${e?.message ?? e}`);
          }
          if (stop.signal.aborted) throw fail("stopped");
          // GAME-85: a bank's names, once known, are the game's only when none is taken.
          const all = [...b.sounds.keys(), ...b.none];
          for (const name of [...all].sort()) {
            const had = g.sounds.get(name);
            if (had && had.level !== lvl) throw taken(name, had.from);
            if (files.some((f) => f.name === name)) throw taken(name, files.find((f) => f.name === name).from);
          }
          if (musicItem && all.includes("music")) throw fail(MUSIC_TRACK);
          for (const name of all) {
            g.freed.delete(name);
            g.told.delete(name);
            g.sounds.set(name, { name, from: bare(x.address), kind: "bank", level: lvl, state: "ready", takes: b.sounds.get(name) ?? [], none: !b.sounds.has(name), error: null });
          }
          bankNames = all.filter((n) => b.sounds.has(n));
          bankStats = { baked: b.baked, kept: b.kept, ms: b.ms };
        }
        if (x.total < x.done) x.total = x.done;
        done();
        set(x, "ready");
      } catch (e) {
        done();
        x.error = stop.signal.aborted ? stoppedWords(x) : String(e?.message ?? e);
        set(x, "failed");
      }
    }

    const lvl = {
      get music() {
        return freed ? null : song;
      },
      get sounds() {
        return sounds();
      },
      get progress() {
        return p;
      },
      ready(name) {
        if (freed) return Promise.reject(fail("This level is freed."));
        return new Promise((resolve, reject) => {
          waiters.push({ name, resolve, reject });
          settle();
        });
      },
      retry() {
        if (freed) throw fail("This level is freed.");
        if (aborted) throw fail("This level was stopped by its signal: load it again, with a new signal.");
        const again = list.filter((x) => x.state === "failed");
        if (!again.length) return;
        for (const x of again) [x.state, x.done, x.total, x.error] = ["waiting", 0, 0, null];
        if (again.includes(bankItem)) g.banks.add(bankItem);
        for (const f of files) fileSound(f);
        // The bar starts again.
        shownFraction = 0;
        emit();
        for (const x of again) run(x);
      },
      free() {
        if (freeing) return freeing;
        freed = true;
        stop.abort();
        // GAME-84: its sounds stop, and its names are free.
        for (const [name, s] of [...g.sounds]) {
          if (s.level !== lvl) continue;
          g.stop(name);
          g.sounds.delete(name);
          g.freed.add(name);
          g.told.delete(name);
        }
        g.banks.delete(bankItem);
        for (const w of waiters.splice(0)) w.reject(fail("This level is freed."));
        for (const x of list) x.buffer = null;
        levels.delete(lvl);
        const m = song;
        song = null;
        freeing = m ? m.close().catch(() => {}) : Promise.resolve();
        return freeing;
      },
    };
    Object.defineProperty(lvl, Symbol.for("@music2/web tap"), {
      value: {
        /** GAME-22, GAME-23: its bank's takes baked and read from the cache, and the ms it took. */
        get bake() {
          return bankStats;
        },
        items: list,
      },
    });
    levels.add(lvl);
    // GAME-85: the files' names, the game's from now; a bank loading, whose names aren't known yet.
    for (const f of files) {
      g.freed.delete(f.name);
      g.told.delete(f.name);
      g.sounds.set(f.name, { name: f.name, from: f.from, kind: "file", level: lvl, state: "loading", takes: [], error: null });
    }
    if (bankItem) g.banks.add(bankItem);
    if (signal) {
      const abort = () => {
        aborted = true;
        stop.abort();
      };
      if (signal.aborted) abort();
      else signal.addEventListener("abort", abort, { once: true });
    }
    // Each item from the next turn: load() returns with every item waiting.
    for (const x of list) run(x);
    return lvl;
  }

  /** GAME-82: why `name`, which no sound has, plays nothing while a sound bank of the game hasn't
   * opened, whose names aren't known: one failed (the first, while its level holds it), or one
   * loading; null when every bank has opened, and the name is a typo. */
  const unopened = (name) => {
    const all = [...g.banks];
    const failed = all.find((x) => x.state === "failed");
    if (failed) return `${shown(name)} plays nothing: no sound of that name is loaded, and the sound bank ${bare(failed.address)} didn't load. ${failed.error}`;
    if (all.length) return `${shown(name)} plays nothing: no sound of that name is loaded, and a sound bank is still loading. Await its level's ready() first.`;
    return null;
  };

  return {
    load,
    unopened,
    /** Every level, to free at close(). */
    levels,
  };
}
