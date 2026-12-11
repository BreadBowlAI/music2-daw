// In short: a game's whole audio, one object (GAME-20 to GAME-25; the games note, sections 1 and
// 2). One AudioContext for everything; the music, a Song on it (index.mjs's `open`); and the sound
// effects of a sound bank, a song whose tracks are sound effects and whose clips are their takes,
// each baked as the game loads by a second engine Worker (worker.mjs, `bake`), kept in Cache
// Storage, and played by the browser's own player at once, in 3D when asked. No three.js import:
// a position, a mesh or a camera is read by the fields three.js keeps.
//
//   import { gameAudio } from "@music2/web";
//   const audio = await gameAudio({ music: "/audio/music/", sounds: "/audio/sounds/" });
//   button.onclick = () => audio.start();       // from a click, a key or a tap's end (else it
//                                                // waits for the player's next one)
//   audio.music.play();
//   audio.play("coin", { pitch: 2, volume: 0.7 });
//   audio.ears(camera);                          // hear from the camera
//   audio.play("hit", { at: enemy });            // from where the enemy is
//   gameAudio({ …, refDistance: 14 })            // a sound 14 units away, or nearer, at its own level
//   audio.setVolume({ music: 0.5, muted: false }) // the options menu's sliders: master, music, sounds
//   gameAudio({ files: { roar: "https://cdn.example.com/roar.mp3" }, progress })  // plain files, a bar
//   const level = audio.load({ music, sounds, files }, { progress, signal })   // GAME-84: a level,
//   await level.ready(); level.free();                                         // load.mjs
//
// index.mjs gives `gameAudio`, made by `game` here with its own `open` and the engine module's
// URL, which index.mjs names (WEB-16). What it and `load` load, load.mjs loads: the loader, its
// items and levels (GAME-80 to GAME-85).
import { follow, gesture, session, waits } from "./life.mjs";
import { MAX_SECONDS, checkItems, checkOptions, listed, loader, shown } from "./load.mjs";
import { mulberry32, take } from "./random.mjs";

/** What the suites reach a game's audio by (music2's own, not the API). */
const TAP = Symbol.for("@music2/web tap");
const fail = (words) => new Error(words);
/** How a sound in 3D gets quieter with distance: its panner's values, in Web Audio's words (GAME-42). */
const DISTANCES = ["distanceModel", "refDistance", "rolloffFactor", "maxDistance"];
const OPTIONS = ["music", "sounds", "files", "context", "hidden", "seed", "cache", "loop", "progress", "signal", "maxSeconds", ...DISTANCES];
const PLAYS = ["pitch", "volume", "vary", "at", "max", ...DISTANCES];
/** GAME-42: unless gameAudio or play says another. Web Audio's, and three.js's, but refDistance:
 * 10, not 1, as a game's camera sits 10 to 20 units from the action. */
const DISTANCE = { distanceModel: "inverse", refDistance: 10, rolloffFactor: 1, maxDistance: 10000 };
const MODELS = ["inverse", "linear", "exponential"];
/** The most copies of one sound at once, unless play() is told another (GAME-24). */
const MAX = 8;
/** How long a copy stopped fades out, in seconds: the engine's own fade (5 ms). */
const FADE = 0.005;
/** GAME-50: the game's volume, what setVolume takes; and the time constant each gain moves by, in
 * seconds: 95% of the way in 60 ms, 60 dB down in 140 ms, so a slider or a mute never clicks. */
const VOLUMES = ["master", "music", "sounds", "muted"];
const SMOOTH = 0.02;

const number = (v) => typeof v === "number" && Number.isFinite(v);


/** GAME-25: what three.js fills when asked where an object is: `getWorldPosition(target)` calls
 * `target.setFromMatrixPosition(matrixWorld)`. */
function vector() {
  return {
    x: 0,
    y: 0,
    z: 0,
    set(x, y, z) {
      [this.x, this.y, this.z] = [x, y, z];
      return this;
    },
    setFromMatrixPosition(m) {
      const e = m.elements;
      return this.set(e[12], e[13], e[14]);
    },
    copy(v) {
      return this.set(v.x, v.y, v.z);
    },
  };
}

/** Whether `at` is a position play() takes: { x, y, z }, or an object with getWorldPosition. */
const placeable = (at) => at !== null && typeof at === "object" && (typeof at.getWorldPosition === "function" || (number(at.x) && number(at.y) && number(at.z)));
/** GAME-42: the distance values `given` (gameAudio's or play's), over `base`; or a refusal's words. */
function distance(given, base) {
  const d = { ...base };
  for (const k of DISTANCES) if (given[k] !== undefined) d[k] = given[k];
  if (!MODELS.includes(d.distanceModel)) return `distanceModel takes "inverse", "linear" or "exponential": not ${JSON.stringify(d.distanceModel) ?? String(d.distanceModel)}.`;
  if (!(number(d.refDistance) && d.refDistance > 0)) return `refDistance takes a distance above 0, in the scene's units, such as 10: not ${shown(d.refDistance)}.`;
  if (!(number(d.rolloffFactor) && d.rolloffFactor >= 0)) return `rolloffFactor takes a number, 0 or more, such as 1: not ${shown(d.rolloffFactor)}.`;
  if (d.distanceModel === "linear" && d.rolloffFactor > 1) return `rolloffFactor takes a number from 0 to 1 with "linear": not ${shown(d.rolloffFactor)}.`;
  if (!(number(d.maxDistance) && d.maxDistance > d.refDistance)) return `maxDistance takes a distance beyond refDistance (${shown(d.refDistance)}): not ${shown(d.maxDistance)}.`;
  return d;
}

/** Whether `o` has a matrixWorld ears() reads: 16 numbers. */
const viewer = (o) => o !== null && typeof o === "object" && o.matrixWorld?.elements?.length >= 16;

/** Three AudioParams, or the old setter where a browser has none of them (Firefox's listener). */
function write(params, set, x, y, z) {
  if (![x, y, z].every(number)) return;
  if (params[0]) [params[0].value, params[1].value, params[2].value] = [x, y, z];
  else set(x, y, z);
}

/** GAME-20: the game's audio. `open` is index.mjs's, `engine` the engine module's URL. */
export async function game(options = {}, { open, engine }) {
  if (options === null || typeof options !== "object") throw fail(`gameAudio takes its options as { music, sounds }, each the address of a web bundle (m2 export --web): not ${shown(options)}.`);
  for (const k of Object.keys(options)) if (!OPTIONS.includes(k)) throw fail(`gameAudio takes ${listed(OPTIONS, "and")}, not ${k}.`);
  const { music = null, sounds = null, files = null, context: given = null, hidden = "pause", seed, cache = true, loop = true, progress, signal, maxSeconds = MAX_SECONDS } = options;
  if (seed !== undefined && !Number.isSafeInteger(seed)) throw fail(`seed takes a whole number, such as 1: not ${shown(seed)}.`);
  if (hidden !== "pause" && hidden !== "play") throw fail(`hidden takes "pause" or "play": not ${shown(hidden)}.`);
  if (loop !== true && loop !== false) throw fail(`loop takes true or false: not ${shown(loop)}.`);
  // GAME-42: every sound in 3D's distance, unless play says another.
  const far = distance(options, DISTANCE);
  if (typeof far === "string") throw fail(far);
  // GAME-80 to GAME-84: its files and the loader's options, as load() checks them.
  checkOptions(options, "gameAudio");
  const items = checkItems(options, "gameAudio");
  if (given !== null && !(typeof AudioContext === "function" && given instanceof (globalThis.BaseAudioContext ?? AudioContext))) {
    throw fail(`context takes the page's own AudioContext: not ${shown(given)}.`);
  }
  for (const [what, lacks] of [
    ["WebAssembly", typeof WebAssembly !== "object"],
    ["Worker", typeof Worker !== "function"],
    ["AudioContext", typeof AudioContext !== "function"],
  ]) {
    if (lacks) throw fail(`This browser can't play music2 songs: it has no ${what}.`);
  }
  // WEB-17: the device's own rate; "interactive": a sound effect wants the shortest delay.
  const context = given ?? new AudioContext({ latencyHint: "interactive" });
  const made = given === null;
  // GAME-50: the game's own gains: the music's and the sound effects', both into the master's.
  const gains = { master: new GainNode(context), music: new GainNode(context), sounds: new GainNode(context) };
  gains.music.connect(gains.master);
  gains.sounds.connect(gains.master);
  gains.master.connect(context.destination);
  // GAME-85: what it was given is a level of the game's own, its bundles at once, each in its own
  // Worker (GAME-40's loop set as its music opens); one item that fails closes it all.
  const a = audio({ context, made, hidden, seed, far, gains, open, engine, cache, loop, maxSeconds });
  try {
    await a[OWN](items, { progress, signal }).ready();
  } catch (e) {
    await a.close().catch(() => {});
    throw e;
  }
  return a;
}

/** The game's own level, loaded once: what gameAudio was given (GAME-85). */
const OWN = Symbol("own");

/** GAME-20 to GAME-25: the object, its sounds loaded by its levels (load.mjs). */
function audio({ context, made, hidden, seed, far, gains, open, engine, cache, loop, maxSeconds }) {
  /** GAME-82, GAME-85: every sound of the game, by its name: { name, from, kind ("file" or "bank"),
   * level, state ("loading", "ready" or "failed"), takes, none (a bank's track with no clip),
   * error }; the names freed with their level; the banks not opened, whose names aren't known
   * (loading, or failed while their level holds them, GAME-82);
   * and what the console said last of each name, said once. */
  const registry = new Map();
  const freed = new Set();
  const banks = new Set();
  const told = new Map();
  let own = null;
  let closed = false;
  let started = false;
  /** The context through the page's life, from start() (WEB-19). */
  let life = null;
  /** Whether a start() waits for the player's gesture (GAME-20): a sound effect then is dropped. */
  let asleep = false;
  /** GAME-24: one generator for the whole object. */
  const random = mulberry32(seed ?? crypto.getRandomValues(new Uint32Array(1))[0]);
  /** Each sound's copies playing, oldest first; and the take each played last. */
  const playing = new Map();
  const last = new Map();
  /** GAME-25: the copies that follow a position, the object the listener follows, the frame asked. */
  const moving = new Set();
  let ears = null;
  let frame = null;
  const target = vector();
  /** GAME-50: the volume as last set. */
  let volume = Object.freeze({ master: 1, music: 1, sounds: 1, muted: false });
  const live = () => {
    if (closed) throw fail("This game's audio is closed.");
  };
  const where = (at) => (typeof at.getWorldPosition === "function" ? (at.getWorldPosition(target) ?? target) : at);
  const place = (panner, at) => {
    const p = where(at);
    write([panner.positionX, panner.positionY, panner.positionZ], (x, y, z) => panner.setPosition(x, y, z), p.x, p.y, p.z);
  };
  /** The listener where `o` is and as it faces: its translation, its -Z axis and its Y axis. */
  const hear = (o) => {
    const e = o.matrixWorld.elements;
    const l = context.listener;
    const unit = (x, y, z) => {
      const n = Math.hypot(x, y, z) || 1;
      return [x / n, y / n, z / n];
    };
    const [fx, fy, fz] = unit(-e[8], -e[9], -e[10]);
    const [ux, uy, uz] = unit(e[4], e[5], e[6]);
    write([l.positionX, l.positionY, l.positionZ], (x, y, z) => l.setPosition(x, y, z), e[12], e[13], e[14]);
    if (l.forwardX) {
      write([l.forwardX, l.forwardY, l.forwardZ], null, fx, fy, fz);
      write([l.upX, l.upY, l.upZ], null, ux, uy, uz);
    } else if ([fx, fy, fz, ux, uy, uz].every(number)) l.setOrientation(fx, fy, fz, ux, uy, uz);
  };
  /** Each animation frame while something follows an object (GAME-25). */
  const tick = () => {
    frame = null;
    if (closed) return;
    if (ears) hear(ears);
    for (const v of moving) place(v.panner, v.at);
    follow3d();
  };
  const follow3d = () => {
    if (frame === null && (ears || moving.size) && typeof requestAnimationFrame === "function") frame = requestAnimationFrame(tick);
  };
  /** A copy gone: off the lists, its nodes let go. */
  const gone = (v) => {
    const list = playing.get(v.name);
    const i = list?.indexOf(v) ?? -1;
    if (i >= 0) list.splice(i, 1);
    moving.delete(v);
  };
  /** A copy stopped: faded out over 5 ms, then let go; at once while nothing of it is heard, the
   * context's time still its start's, so a burst of plays in one frame isn't heard as all its
   * copies summed (GAME-24). */
  const stop = (v) => {
    if (v.stopped) return;
    v.stopped = true;
    gone(v);
    const t = context.currentTime;
    const heard = t > v.began;
    if (heard) {
      v.amp.gain.setValueAtTime(v.amp.gain.value, t);
      v.amp.gain.linearRampToValueAtTime(0, t + FADE);
    }
    try {
      v.source.stop(heard ? t + FADE : t);
    } catch {
      // It ended already.
    }
  };
  const nothing = { stop() {} };
  /** GAME-82: the console says why a sound plays nothing, once for each name and reason. */
  const quiet = (name, words) => {
    if (told.get(name) === words) return;
    told.set(name, words);
    console.warn(`music2: ${words}`);
  };
  /** The sounds the game can play now, by name, sorted. */
  const ready = () => [...registry.values()].filter((s) => s.state === "ready" && !s.none).map((s) => s.name).sort();
  /** The loader (load.mjs), with what it needs of the game. */
  const loading = loader({
    context,
    gains,
    engine,
    open,
    cache,
    loop,
    seed,
    hidden,
    maxSeconds,
    sounds: registry,
    freed,
    banks,
    told,
    /** A sound freed: each copy playing stopped, faded out over 5 ms (GAME-84). */
    stop(name) {
      for (const v of [...(playing.get(name) ?? [])]) stop(v);
      last.delete(name);
    },
  });
  /** Whether a level ever asked for a sound: a bank or files. */
  let asked = false;
  const load = (items, options) => {
    if (items.sounds !== null || items.files.length) asked = true;
    return loading.load(items, options);
  };

  const a = {
    context,
    /** The music gameAudio was given (GAME-20), once its level is ready. */
    get music() {
      return own?.music ?? null;
    },
    get sounds() {
      return ready();
    },
    /** GAME-84: a level, loaded in the background. */
    load(items, options = {}) {
      live();
      const checked = checkItems(items, "load");
      checkOptions(options, "load");
      return load(checked, options);
    },
    async start() {
      live();
      // WEB-10, GAME-20: the autoplay rule. A context that runs, or one paused for a hidden page
      // (WEB-19), needs no gesture. Else the event that called this resumes it now, when the
      // browser counts it as the player's; otherwise the player's next gesture does (life.mjs's
      // listeners), and the console says so once.
      const running = context.state === "running";
      const away = life?.waiting() ?? false;
      const now = running || away || gesture();
      if (!now) waits("audio.start()");
      session();
      started = true;
      life ??= follow(() => context, { hidden, playing: () => !closed });
      if (running || away) return;
      if (now) context.resume().catch(() => {});
      else asleep = true;
      // Resolved once the context runs: its statechange, never a resume() a browser may leave
      // pending; or at close().
      await life.runs();
      asleep = false;
    },
    play(name, options = {}) {
      live();
      if (options === null || typeof options !== "object") throw fail(`play takes its options as { pitch, volume, vary, at, max }: not ${shown(options)}.`);
      for (const k of Object.keys(options)) if (!PLAYS.includes(k)) throw fail(`play takes ${listed(PLAYS, "and")}, not ${k}.`);
      if (!asked) throw fail(`Load sounds first to play ${shown(name)}: audio.load({ sounds, files }) for a level, or gameAudio({ sounds, files }) for every level.`);
      // GAME-82: a sound loading, failed or freed, and any name while a bank loads, plays nothing;
      // a name no sound has otherwise is a typo, and throws (GAME-24).
      const s = registry.get(name);
      let why = null;
      if (!s) {
        // A bank that hasn't opened may have it (GAME-82): said before a name freed, as a level
        // loaded again (or failing) is the newer news.
        const unopened = loading.unopened(name);
        if (unopened) why = unopened;
        else if (freed.has(name)) why = `${name} plays nothing: its level was freed. Load it again to play it.`;
        else {
          const names = ready();
          const files = [...registry.values()].some((x) => x.kind === "file");
          if (names.length === 0 && !files) throw fail("Put a clip on a track of the sound bank: it has none, so there is nothing to play.");
          if (names.length === 0) throw fail(`No sound is loaded yet, so none is named "${shown(name)}": await a level's ready() first.`);
          throw fail(`Play a sound the ${files ? "game" : "bank"} has: ${listed(names, "or")}. It has no sound named "${shown(name)}".`);
        }
      } else if (s.none) throw fail(`Put a clip on the track ${name} of the sound bank: it has no clip, so there is nothing to play.`);
      else if (s.state === "failed") why = `${name} plays nothing: it didn't load. ${s.error}`;
      else if (s.state !== "ready") why = `${name} plays nothing yet: it is still loading. Await its level's ready("${name}") first.`;
      const takes = s?.takes;
      const { pitch = 0, volume = 1, vary = 0, at = null, max = MAX } = options;
      if (!number(pitch)) throw fail(`pitch takes semitones, a number such as 2 or -12: not ${shown(pitch)}.`);
      if (!(number(volume) && volume >= 0 && volume <= 1)) throw fail(`volume takes a number from 0 to 1: not ${shown(volume)}.`);
      if (!(number(vary) && vary >= 0 && vary <= 1)) throw fail(`vary takes a number from 0 to 1, such as 0.05: not ${shown(vary)}.`);
      if (!(Number.isSafeInteger(max) && max >= 1)) throw fail(`max takes a whole number, 1 or more: not ${shown(max)}.`);
      if (at !== null && !placeable(at)) throw fail(`at takes a position, { x, y, z }, or an object with getWorldPosition, such as a three.js mesh: not ${shown(at)}.`);
      // GAME-42: the distance, for a sound at a position only.
      const flat = at === null && DISTANCES.find((k) => options[k] !== undefined);
      if (flat) throw fail(`${flat} is for a sound played at a position: give at too, or leave ${flat} out.`);
      const d = at === null ? null : distance(options, far);
      if (typeof d === "string") throw fail(d);
      if (!started) throw fail("Call audio.start() first, from a click, a key press or a tap's end: browsers start sound only then.");
      if (why) {
        quiet(name, why);
        return nothing;
      }
      // WEB-19: a hidden page's sound is paused, and GAME-20: a start() waiting for the player's
      // gesture hasn't started it; a sound effect is now or never, unless called from the gesture
      // that starts it.
      if (life?.waiting() || (asleep && !gesture())) return nothing;
      // The take: never the one played last (GAME-24).
      const k = take(random, takes.length, last.get(name));
      last.set(name, k);
      let [rate, gain] = [2 ** (pitch / 12), volume];
      if (vary > 0) {
        rate *= 1 + vary * (2 * random() - 1);
        gain *= 1 + vary * (2 * random() - 1);
      }
      const source = new AudioBufferSourceNode(context, { buffer: takes[k].buffer, playbackRate: rate });
      const amp = new GainNode(context, { gain });
      source.connect(amp);
      let panner = null;
      // Through the sound effects' gain (GAME-50).
      if (at !== null) {
        panner = new PannerNode(context, { panningModel: "HRTF", ...d });
        place(panner, at);
        amp.connect(panner).connect(gains.sounds);
      } else amp.connect(gains.sounds);
      const list = playing.get(name) ?? [];
      playing.set(name, list);
      while (list.length >= max) stop(list[0]);
      const v = { name, take: k, source, amp, panner, at, rate, gain, stopped: false, began: context.currentTime };
      list.push(v);
      source.onended = () => {
        gone(v);
        source.disconnect();
        amp.disconnect();
        panner?.disconnect();
      };
      if (panner) {
        moving.add(v);
        follow3d();
      }
      // At once: the browser plays it from its next block (GAME-24).
      source.start();
      return { stop: () => stop(v) };
    },
    get volume() {
      return volume;
    },
    setVolume(options) {
      live();
      // GAME-50: all checked first, so a refused call changes nothing.
      if (options === null || typeof options !== "object") throw fail(`setVolume takes { master, music, sounds, muted }: not ${shown(options)}.`);
      for (const k of Object.keys(options)) if (!VOLUMES.includes(k)) throw fail(`setVolume takes ${listed(VOLUMES, "and")}, not ${k}.`);
      for (const k of ["master", "music", "sounds"]) {
        const v = options[k];
        if (v !== undefined && !(number(v) && v >= 0 && v <= 1)) throw fail(`${k} takes a number from 0 to 1: not ${shown(v)}.`);
      }
      if (options.muted !== undefined && typeof options.muted !== "boolean") throw fail(`muted takes true or false: not ${shown(options.muted)}.`);
      const was = volume;
      const given = Object.fromEntries(Object.entries(options).filter(([, v]) => v !== undefined));
      volume = Object.freeze({ ...volume, ...given });
      // Each gain that moves glides there from where it is, from now: never a step, so no click.
      const glide = (gain, value) => gain.gain.setTargetAtTime(value, context.currentTime, SMOOTH);
      const master = (v) => (v.muted ? 0 : v.master);
      if (master(volume) !== master(was)) glide(gains.master, master(volume));
      if (volume.music !== was.music) glide(gains.music, volume.music);
      if (volume.sounds !== was.sounds) glide(gains.sounds, volume.sounds);
    },
    ears(object) {
      live();
      if (object === null || object === undefined) {
        ears = null;
        return;
      }
      if (!viewer(object)) throw fail(`ears takes an object with a matrixWorld, such as a three.js camera, or null: not ${shown(object)}.`);
      ears = object;
      hear(object);
      follow3d();
    },
    async close() {
      if (closed) return;
      closed = true;
      if (frame !== null && typeof cancelAnimationFrame === "function") cancelAnimationFrame(frame);
      for (const list of playing.values()) {
        for (const v of [...list]) {
          try {
            v.source.stop();
          } catch {
            // It ended already.
          }
          gone(v);
        }
      }
      life?.close();
      // GAME-84: every level freed, its music closed.
      await Promise.all([...loading.levels].map((l) => l.free()));
      gains.master.disconnect();
      if (made) await context.close();
    },
    /** GAME-85: what gameAudio was given, its own level. */
    [OWN](items, options) {
      own = load(items, options);
      return own;
    },
  };
  Object.defineProperty(a, TAP, {
    value: {
      /** GAME-50: the game's gains: { master, music, sounds }. */
      gains,
      /** GAME-22, GAME-23: how many takes gameAudio's bank baked and read from the cache, and the
       * ms it took. */
      get bake() {
        return own?.[TAP].bake ?? null;
      },
      /** Each sound's takes: a bank's [{ track, lane, clip, start, buffer }], a file's [{ file,
       * buffer }]. */
      takes: (name) => registry.get(name)?.takes ?? [],
      /** A sound's copies playing now, oldest first: [{ take, source, amp, panner, rate, gain }]. */
      playing: (name) => [...(playing.get(name) ?? [])],
      get ears() {
        return ears;
      },
    },
  });
  return a;
}
