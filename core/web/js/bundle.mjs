// In short: a web bundle fetched and checked (WEB-8, NET-7; the web player note, track `web-net`):
// its manifest, `m2web.json`, then each file it lists, each held to the size and the SHA-256 the
// manifest gives, or refused in plain words that name the file and what was wrong. Runs in a page
// or a Worker (worker.mjs runs it, beside the engine). Each request is a GET with no cookie, no
// referrer and no redirect; a checked file is kept in Cache Storage under its hash, so the next
// open, of this bundle or another on the site, fetches nothing for it.
//
//   const { manifest, files, fetched } = await fetchBundle(url, options)
//     url       the bundle's folder: https://, or http:// to this computer
//     options   reads      { format, ir, abi }: what the engine reads (engine.reads()): every
//                          format from 1 to `format`; required
//               integrity  "sha256-<base64>" of m2web.json, as `m2 export --web` prints it
//               maxBytes   the most bytes the whole bundle may be, as decoded (MAX_BYTES)
//               maxMemory  the most the song's recordings may hold, counted from the manifest
//                          (MAX_MEMORY, WEB-58)
//               cache      false: nothing read from Cache Storage, nothing kept (true)
//               signal     an AbortSignal that stops the downloads
//               progress   (done, total) => …, in bytes, as they come
//     files     [path, Uint8Array] pairs, m2web.json's first; fetched: how many requests it made

/** The most a manifest may be: it has no size known before it comes (the starter's is 5 KB; a
 * recorded song's, a line in files, recordings and credits for each recording, 1.16 MB for 1,406
 * files: WEB-8). */
export const MANIFEST_LIMIT = 8_000_000;
/** The most a whole bundle may be unless the page says otherwise (WEB-8 says why). */
export const MAX_BYTES = 256_000_000;
/** The most a song's recordings may hold unless the page says otherwise (WEB-58 says why). */
export const MAX_MEMORY = 256_000_000;
/** The most files fetched at a time (WEB-8 step 5): a browser fails a request it can't hold under
 * way (Chrome, past about a thousand: net::ERR_INSUFFICIENT_RESOURCES). */
export const AT_ONCE = 32;
/** The Cache Storage that keeps checked files, by hash. */
export const CACHE = "music2-web";
/** A file's place in the cache: its hash alone, at an address that is never fetched. */
const key = (hex) => `https://music2.invalid/sha256/${hex}`;
const MANIFEST = "m2web.json";
const AGAIN = "Export the song again with the music2 that matches this @music2/web, or use the @music2/web that matches the bundle.";

/** How long the request that tells a server's CORS refusal from no answer may take, in ms. */
const PROBE = 10_000;

/** NET-7, GAME-81: why a fetch of `url` failed with nothing the page may read. One request more,
 * whose answer the page can't read (no-cors, as a browser fetches an `<img>`), tells a server that
 * answered without CORS from one that didn't answer; it is stopped as soon as it is answered, or
 * when `signal` aborts. `what` is the words' start ("Couldn't load roar from cdn.example.com"),
 * `asked` the address `check-address` asks (a bundle's folder, a file's address without its
 * query). */
export async function unread(what, url, asked, signal) {
  const origin = globalThis.location?.origin ?? "this page's site";
  const stop = new AbortController();
  const timer = setTimeout(() => stop.abort(), PROBE);
  const gone = () => stop.abort();
  signal?.addEventListener("abort", gone, { once: true });
  let answered = false;
  try {
    await fetch(url, { method: "GET", mode: "no-cors", credentials: "omit", referrerPolicy: "no-referrer", signal: stop.signal });
    answered = true;
  } catch {
    // No answer, or one a cross-origin isolated page refuses too.
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", gone);
    stop.abort();
  }
  if (answered) return `${what}: its server doesn't let this page read it (CORS). Add a CORS rule that allows ${origin}: on R2, in the bucket's Settings ▸ CORS policy.`;
  return `${what}: the server didn't answer, or it doesn't let this page read it (CORS). See which with npx @music2/web check-address ${asked} --from ${origin}.`;
}

/** A size in words, as `m2 export` says it: `393 KB`, `1.8 MB`. */
export function size(b) {
  if (b < 1000) return `${b} bytes`;
  if (b < 1e6) return `${Math.round(b / 1000)} KB`;
  return `${(b / 1e6).toFixed(1).replace(/\.0$/, "")} MB`;
}

const hex = (b) => [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, "0")).join("");
const sha256 = async (b) => hex(await crypto.subtle.digest("SHA-256", b));
const refused = (words) => new Error(words);

/** `f` of each of `items`, AT_ONCE at a time, in order: rejects with the first that rejects; once
 * `signal` is aborted, no other starts. */
async function atOnce(items, f, signal) {
  const out = new Array(items.length);
  let next = 0;
  const run = async () => {
    while (next < items.length && !signal.aborted) {
      const i = next++;
      out[i] = await f(items[i]);
    }
  };
  await Promise.all(Array.from({ length: Math.min(AT_ONCE, items.length) }, run));
  return out;
}

/** NET-7: the bundle's folder, or refused before any request. */
function folder(url) {
  let u;
  try {
    u = new URL(url, globalThis.location?.href);
  } catch {
    throw refused(`The song's address doesn't read as one: ${url}.`);
  }
  if (u.username || u.password) throw refused("The song's address has a name or password in it: music2 sends neither.");
  const here = ["localhost", "127.0.0.1", "[::1]"].includes(u.hostname);
  if (!(u.protocol === "https:" || (u.protocol === "http:" && here))) {
    throw refused("music2 opens songs over https only (or http on this computer, for testing).");
  }
  u.search = "";
  u.hash = "";
  if (!u.pathname.endsWith("/")) u.pathname += "/";
  return u;
}

/** WEB-8 step 3: a path's names, or the words why it is refused. */
function names(path) {
  const parts = path.split("/");
  let depth = 0;
  let leaves = path.startsWith("/");
  let plain = !leaves && !path.includes("\\");
  for (const n of parts) {
    if (n === "" || n === ".") plain = false;
    else if (n === "..") {
      plain = false;
      if (--depth < 0) leaves = true;
    } else depth++;
  }
  if (leaves) throw refused(`The bundle names a file outside its folder (${path}): refused.`);
  if (!plain) throw refused(`The bundle names a file by a path that isn't plain (${path}): refused.`);
  return parts;
}

/** WEB-8 step 2: the manifest's fields, each of its kind, and the versions the engine reads. */
function read(bytes, reads) {
  let m;
  try {
    m = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
  } catch (e) {
    throw refused(`${MANIFEST} doesn't read: it isn't JSON (${e?.message ?? e}).`);
  }
  const bad = (what) => refused(`${MANIFEST} doesn't read: ${what}.`);
  if (m === null || typeof m !== "object" || Array.isArray(m)) throw bad("it isn't an object");
  const who = typeof m.music2 === "string" ? ` (music2 ${m.music2} wrote it)` : "";
  for (const [field, words] of [
    ["format", (got, want) => `This bundle is format ${got}${who}; this @music2/web reads format ${want}.`],
    ["ir", (got, want) => `This bundle's graph is IR version ${got}${who}; this @music2/web reads IR version ${want}.`],
    ["abi", (got, want) => `This bundle's kernels are kernel ABI version ${got}${who}; this @music2/web reads kernel ABI version ${want}.`],
  ]) {
    if (!Number.isSafeInteger(m[field])) throw bad(`its ${field} isn't a whole number`);
    // WEB-8 step 2: every format from 1 to the engine's; the IR and the ABI its own.
    const reads_ = field === "format" ? m.format >= 1 && m.format <= reads.format : m[field] === reads[field];
    if (!reads_) throw refused(`${words(m[field], reads[field])} ${AGAIN}`);
  }
  if (typeof m.music2 !== "string") throw bad("its music2 isn't the version that wrote it");
  const s = m.song;
  if (s === null || typeof s !== "object") throw bad("its song isn't an object");
  if (typeof s.name !== "string") throw bad("its song has no name");
  if (!Number.isSafeInteger(s.sample_rate) || s.sample_rate <= 0) throw bad("its song's sample_rate isn't a whole number above 0");
  if (typeof s.seconds !== "number" || !(s.seconds >= 0)) throw bad("its song's seconds isn't a number of seconds");
  for (const list of ["tracks", "packs", "credits", "files"]) {
    if (!Array.isArray(m[list])) throw bad(`its ${list} isn't a list`);
  }
  // WEB-55: a bundle from before track web-trim has neither.
  for (const list of ["recordings", "limits"]) {
    if (m[list] !== undefined && !Array.isArray(m[list])) throw bad(`its ${list} isn't a list`);
  }
  (m.recordings ?? []).forEach((r, i) => {
    if (r === null || typeof r !== "object" || typeof r.path !== "string") throw bad(`recordings[${i}] has no path`);
    for (const k of ["kept", "channels"]) {
      if (!Number.isSafeInteger(r[k]) || r[k] < 0) throw bad(`the ${k} of ${r.path} isn't a whole number`);
    }
    if (r.bits !== undefined && (!Number.isSafeInteger(r.bits) || r.bits <= 0)) throw bad(`the bits of ${r.path} aren't a whole number`);
  });
  (m.limits ?? []).forEach((l, i) => {
    if (l === null || typeof l !== "object" || typeof l.control !== "string") throw bad(`limits[${i}] names no control`);
    if (typeof l.most !== "number" || typeof l.words !== "string") throw bad(`the limit of ${l.control} has no most and words`);
  });
  m.files.forEach((f, i) => {
    if (f === null || typeof f !== "object" || typeof f.path !== "string") throw bad(`files[${i}] has no path`);
    if (!Number.isSafeInteger(f.size) || f.size < 0) throw bad(`the size of ${f.path} isn't a whole number of bytes`);
    if (typeof f.sha256 !== "string" || !/^sha256:[0-9a-f]{64}$/.test(f.sha256)) throw bad(`the sha256 of ${f.path} isn't "sha256:" and 64 hex digits`);
  });
  return m;
}

/** The page's `integrity` as hex, or refused. */
function pinned(integrity) {
  const raw = /^sha256-([A-Za-z0-9+/]{43}=)$/.exec(String(integrity));
  const bytes = raw && Uint8Array.from(atob(raw[1]), (c) => c.charCodeAt(0));
  if (!bytes || bytes.length !== 32) {
    throw refused("The page's integrity isn't one music2 reads: it is sha256- and m2web.json's SHA-256 in base64, as m2 export --web prints it.");
  }
  return hex(bytes);
}

/** WEB-58: what a song's recordings will hold, from its manifest alone: each one's frames kept ×
 * its channels (two at most) × 2 bytes for a file of 16 bits or fewer, held as its numbers, else 4. */
export function memory(manifest) {
  return (manifest.recordings ?? []).reduce((a, r) => a + r.kept * Math.min(r.channels, 2) * (r.bits <= 16 ? 2 : 4), 0);
}

export async function fetchBundle(url, { reads, integrity, maxBytes = MAX_BYTES, maxMemory = MAX_MEMORY, cache = true, signal, progress } = {}) {
  if (!reads) throw new Error("fetchBundle needs `reads`, what the engine reads (engine.reads())");
  if (!globalThis.crypto?.subtle) {
    throw refused("This page isn't a secure context (https), so the browser gives it no SHA-256 to check the song's files with.");
  }
  const base = folder(url);
  const host = base.host;
  const want = integrity === undefined || integrity === null ? null : pinned(integrity);
  if (!Number.isSafeInteger(maxBytes) || maxBytes <= 0) throw refused("maxBytes is the most bytes the page allows the bundle: a whole number above 0.");
  if (!Number.isSafeInteger(maxMemory) || maxMemory <= 0) {
    throw refused("maxMemory is the most bytes of memory the page allows the song's recordings: a whole number above 0.");
  }
  const stop = new AbortController();
  const stopped = () => refused("Opening the song was stopped.");
  if (signal?.aborted) throw stopped();
  const abort = () => stop.abort();
  signal?.addEventListener("abort", abort, { once: true });
  try {
    return await fetchAll({ base, host, want, maxBytes, maxMemory, cache, reads, signal, progress, stop, stopped });
  } finally {
    signal?.removeEventListener("abort", abort);
  }
}

/** Steps 2 to 6, once the address is checked: the downloads `stop` stops. */
async function fetchAll({ base, host, want, maxBytes, maxMemory, cache, reads, signal, progress, stop, stopped }) {

  let store = null;
  if (cache && globalThis.caches) {
    try {
      store = await caches.open(CACHE);
    } catch {
      store = null; // No cache here (a private window, a full disk): every file is fetched.
    }
  }
  /** The file kept under `hex`, checked again (by its size too, unless null): its bytes, or null. */
  const kept = async (hex, bytes) => {
    if (!store) return null;
    try {
      const answer = await store.match(key(hex));
      if (!answer) return null;
      const b = new Uint8Array(await answer.arrayBuffer());
      if ((bytes === null || b.length === bytes) && (await sha256(b)) === hex) return b;
      await store.delete(key(hex));
    } catch {
      // A cache that can't be read is passed by.
    }
    return null;
  };
  const keep = async (hex, b) => {
    if (!store) return;
    try {
      await store.put(key(hex), new Response(b, { headers: { "Content-Type": "application/octet-stream" } }));
    } catch {
      // A cache that can't be written (a full disk) is passed by.
    }
  };

  let done = 0;
  let total = 0;
  let fetched = 0;
  /** `name`, at `at`, as its decoded bytes: `exact` of them, or at most `limit` when that's null. */
  const get = async (name, at, { exact = null, limit = exact, fresh = false } = {}) => {
    let answer;
    try {
      fetched++;
      answer = await fetch(at, {
        method: "GET",
        credentials: "omit",
        referrerPolicy: "no-referrer",
        redirect: "manual",
        cache: fresh ? "no-cache" : "default",
        signal: stop.signal,
      });
    } catch (e) {
      if (signal?.aborted) throw stopped();
      if (stop.signal.aborted) throw e;
      // NET-7: a CORS refusal told from no answer, as a plain file's is (GAME-81).
      const words = await unread(`Couldn't fetch ${name} from ${host}`, at, base.href, stop.signal);
      if (signal?.aborted) throw stopped();
      if (stop.signal.aborted) throw e;
      throw refused(words);
    }
    if (answer.type === "opaqueredirect" || (answer.status >= 300 && answer.status < 400)) {
      throw refused(`Couldn't fetch ${name} from ${host}: the server sends it elsewhere (a redirect), and music2 fetches only from the bundle's own address.`);
    }
    if (!answer.ok) throw refused(`Couldn't fetch ${name} from ${host}: the server answered ${answer.status}${answer.statusText ? ` ${answer.statusText}` : ""}.`);
    // NET-7: counted on the decoded bytes, as they come, and stopped as soon as it is over.
    const reader = answer.body.getReader();
    const chunks = [];
    let got = 0;
    const out = exact === null ? null : new Uint8Array(exact);
    try {
      for (;;) {
        const { done: end, value } = await reader.read();
        if (end) break;
        if (got + value.length > limit) {
          reader.cancel().catch(() => {});
          throw refused(exact === null ? `${name} is bigger than a manifest may be (${size(limit)}).` : `${name} is bigger than the bundle says.`);
        }
        if (out) out.set(value, got);
        else chunks.push(value);
        got += value.length;
        done += value.length;
        progress?.(done, total);
      }
    } catch (e) {
      if (signal?.aborted) throw stopped();
      if (stop.signal.aborted || !(e instanceof TypeError)) throw e;
      throw refused(`Couldn't fetch ${name} from ${host}: the server stopped sending it.`);
    }
    if (out) {
      if (got < exact) throw refused(`${name} is smaller than the bundle says: the host cut it short, or a copy is half written. Export it again.`);
      return out;
    }
    const all = new Uint8Array(got);
    let o = 0;
    for (const c of chunks) {
      all.set(c, o);
      o += c.length;
    }
    return all;
  };

  // Step 2: the manifest, from the cache when the page pinned it, else asked again.
  let bytes = want ? await kept(want, null) : null;
  if (!bytes) {
    bytes = await get(MANIFEST, new URL(MANIFEST, base), { limit: MANIFEST_LIMIT, fresh: true });
    const hash = await sha256(bytes);
    if (want && hash !== want) throw refused(`${MANIFEST} isn't the file this page asked for: its hash differs.`);
    await keep(hash, bytes);
  }
  const manifest = read(bytes, reads);

  // Step 3: the paths, each name encoded, all before any file is fetched. An `@` (every scoped
  // pack's folder) stays as it is: a path may hold it, and Vite's dev server finds no file of a
  // game's public/ folder by `%40` (it decodes with decodeURI, which keeps it).
  const encode = (name) => encodeURIComponent(name).replaceAll("%40", "@");
  const seen = new Set([MANIFEST]);
  const wanted = manifest.files.map((f) => {
    const parts = names(f.path);
    if (seen.has(f.path)) throw refused(`The bundle names ${f.path} twice: refused.`);
    seen.add(f.path);
    const at = new URL(parts.map(encode).join("/"), base);
    if (at.origin !== base.origin || !at.pathname.startsWith(base.pathname) || at.search || at.hash) {
      throw refused(`The bundle names a file outside its folder (${f.path}): refused.`);
    }
    return { ...f, at, hex: f.sha256.slice(7) };
  });

  // Step 4: the limits: the bundle's bytes, then what its recordings will hold (WEB-58).
  total = bytes.length + wanted.reduce((a, f) => a + f.size, 0);
  if (total > maxBytes) throw refused(`The bundle is ${size(total)}; this page allows ${size(maxBytes)}.`);
  const holds = memory(manifest);
  if (holds > maxMemory) throw refused(`This song needs ${size(holds)} of memory to play; this page allows ${size(maxMemory)}.`);
  done = bytes.length;
  progress?.(done, total);

  // Steps 5 and 6: each file, from the cache or fetched, its hash checked, then kept, AT_ONCE at a
  // time. The first refusal stops the others.
  const files = await atOnce(
    wanted,
    async (f) => {
      try {
        const cached = await kept(f.hex, f.size);
        if (cached) {
          done += f.size;
          progress?.(done, total);
          return [f.path, cached];
        }
        const b = await get(f.path, f.at, { exact: f.size });
        if ((await sha256(b)) !== f.hex) {
          throw refused(`${f.path} isn't the file the bundle names: its hash differs. The host changed it, or a copy is half written. Export it again.`);
        }
        await keep(f.hex, b);
        return [f.path, b];
      } catch (e) {
        stop.abort();
        throw e;
      }
    },
    stop.signal,
  );
  return { manifest, files: [[MANIFEST, bytes], ...files], fetched };
}
