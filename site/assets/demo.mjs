// The front page's demo (SITE-4): the example game's music and sound bank
// (core/web/examples/three-game/audio/), played live by @music2/web from the site's own copy of its
// js/ folder (music2-web/, beside this file), as a page with no build tool loads it, and steered by
// a small game. The songs load after the page's first paint (on a connection that saves data, at
// Play's click); Play's click starts the sound. The game makes the calls a game makes, as the
// example game does, and shows each one as it makes it.
//
// For your browser's console, and for the site's own test (e2e/site.mjs): globalThis.demo.

const W = 640;
const H = 360; // the arena, in its own units, drawn to the canvas's size
const NEAR = 240; // danger is 0 this far away or more, 1 touching: the example's 1 - distance / 12
const BPM = 120;
const SPOTS = [
  [96, 84],
  [300, 292],
  [548, 96],
  [470, 250],
];

const $ = (id) => document.getElementById(id);
const canvas = $("arena");
const g = canvas.getContext("2d");
const play = $("play");
const playWords = $("play-words");
const startNote = $("start-note");
const callsEl = $("calls");
const partEl = $("part");
const barEl = $("bar");
const playhead = $("playhead");
const winClip = $("win-clip");
const mute = $("mute");
const clips = [...document.querySelectorAll(".lane .clip:not(.win)")];
const marks = [...document.querySelectorAll(".marks b")];
const firstTrack = document.querySelector(".lanes .track");
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

const you = { x: 110, y: 290 };
const aim = { x: you.x, y: you.y };
const hunter = { x: 560, y: 70, shown: true, flash: 0 };
const coins = SPOTS.map(([x, y]) => ({ x, y, taken: false }));
let danger = 0;
let part = "explore";
let started = false; // the game runs (from Play)
let sound = false; // and its sound too
let won = 0; // seconds of the win left to show
let hurt = 0;
let held = null; // the test's hold: the hunter kept this far from you
let audio = null;
let ready = null;
let song = null; // the music's last state, and when it came
let muted = false;
const keys = new Set();

const demo = {
  audio: null,
  /** Every call the page made on @music2/web, as it shows them. */
  calls: [],
  /** Each sound effect played, by name. */
  played: [],
  /** Keep the hunter `distance` away from you, each frame; null lets it hunt again. */
  hold(distance) {
    held = distance;
  },
  /** Put you on coin `i` (of all of them, taken or not). */
  take(i) {
    const c = coins[i];
    if (c) [you.x, you.y, aim.x, aim.y] = [c.x, c.y, c.x, c.y];
  },
  /** The coins still to take. */
  coins: () => coins.filter((c) => !c.taken).length,
  state: () => ({ started, sound, danger, part, coins: demo.coins(), won: won > 0 }),
};
globalThis.demo = demo;

// ---------------------------------------------------------------------------- the calls, shown
const shown = [];
/** A call made, shown as code: `parts` are [class, text] pairs. */
function said(parts) {
  const text = parts.map(([, t]) => t).join("");
  demo.calls.push(text);
  if (demo.calls.length > 500) demo.calls.splice(0, 100);
  const line = document.createElement("span");
  line.className = "line";
  for (const [cls, t] of parts) {
    const s = document.createElement("span");
    if (cls) s.className = cls;
    s.textContent = t;
    line.append(s);
  }
  shown.push(line);
  while (shown.length > 4) shown.shift();
  callsEl.replaceChildren(...shown);
}
const str = (s) => ["s", `"${s}"`];
const num = (n) => ["n", String(n)];

function setDanger(value) {
  audio.music.set("danger", value, { over: 0.25 });
  said([["", "audio.music."], ["k", "set"], ["", "("], str("danger"), ["", ", "], num(value.toFixed(2)), ["", ", { over: "], num(0.25), ["", " })"]]);
}
function toPart(name) {
  audio.music.to(name, { at: "bar" });
  said([["", "audio.music."], ["k", "to"], ["", "("], str(name), ["", ", { at: "], str("bar"), ["", " })"]]);
}
function sfx(name) {
  audio.play(name);
  demo.played.push(name);
  said([["", "audio."], ["k", "play"], ["", "("], str(name), ["", ")"]]);
}
function stinger(name) {
  audio.music.stinger(name, { at: "bar" });
  said([["", "audio.music."], ["k", "stinger"], ["", "("], str(name), ["", ", { at: "], str("bar"), ["", " })"]]);
  winClip.style.transition = "none";
  winClip.style.opacity = "1";
  setTimeout(() => {
    winClip.style.transition = "";
    winClip.style.opacity = "";
  }, 2400);
}

// ---------------------------------------------------------------------------- loading and Play
const saveData = Boolean(navigator.connection?.saveData);
const here = (p) => new URL(p, import.meta.url).href;

/** The two songs, from gameAudio: once. `context` is the page's own, made in Play's click when
 * the page didn't load them before. */
function load(context) {
  ready ??= import("./music2-web/index.mjs")
    .then(({ gameAudio }) =>
      gameAudio({
        music: here("../demo/music/"),
        sounds: here("../demo/sounds/"),
        ...(context ? { context } : {}),
        progress: (p) => {
          if (!audio) playWords.textContent = `Loading the music… ${Math.round(p.fraction * 100)}%`;
        },
      }),
    )
    .then(
      (a) => {
        audio = a;
        demo.audio = a;
        a.music.on("state", (s) => {
          song = { ...s, at: performance.now() };
        });
        play.disabled = false;
        playWords.textContent = "Play with sound";
        return a;
      },
      (e) => {
        console.warn("The demo plays without sound:", e);
        play.disabled = false;
        playWords.textContent = "Play without sound";
        startNote.textContent = `This browser can't play music2's sound (${e?.message ?? e}). The game plays on without it.`;
        return null;
      },
    );
  return ready;
}

if (saveData) {
  play.disabled = false;
  playWords.textContent = "Play with sound";
  startNote.textContent = "The music loads when you press Play (your browser asks to save data).";
} else if (document.readyState === "complete") {
  idle(() => load());
} else {
  addEventListener("load", () => idle(() => load()), { once: true });
}
function idle(f) {
  if ("requestIdleCallback" in window) requestIdleCallback(f, { timeout: 1500 });
  else setTimeout(f, 200);
}

play.addEventListener("click", async () => {
  play.disabled = true;
  // The sound starts from this click, before anything is awaited: the browser's own rule.
  let starting;
  if (audio) starting = audio.start();
  else if (saveData && !ready) {
    const context = new AudioContext();
    context.resume();
    playWords.textContent = "Loading the music…";
    await load(context);
    starting = audio?.start();
  } else {
    await ready;
  }
  if (audio) {
    await starting;
    said([["", "audio."], ["k", "start"], ["", "()"]]);
    await audio.music.play();
    said([["", "audio.music."], ["k", "play"], ["", "()  "], ["c", "// from its first part, explore"]]);
    sound = true;
    mute.hidden = false;
    playhead.classList.add("on");
  }
  started = true;
  $("start").hidden = true;
  canvas.focus({ preventScroll: true });
});

mute.addEventListener("click", () => {
  if (!audio) return;
  muted = !muted;
  audio.setVolume({ muted });
  mute.setAttribute("aria-pressed", String(muted));
  mute.textContent = muted ? "Muted" : "Mute";
  said([["", "audio."], ["k", "setVolume"], ["", "({ muted: "], ["k", String(muted)], ["", " })"]]);
});

// ---------------------------------------------------------------------------- moving
const toArena = (e) => {
  const r = canvas.getBoundingClientRect();
  return { x: ((e.clientX - r.left) / r.width) * W, y: ((e.clientY - r.top) / r.height) * H };
};
canvas.addEventListener("pointerdown", (e) => {
  canvas.setPointerCapture(e.pointerId);
  Object.assign(aim, toArena(e));
});
canvas.addEventListener("pointermove", (e) => {
  if (e.buttons || e.pointerType !== "mouse") Object.assign(aim, toArena(e));
});
const KEYS = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0], w: [0, -1], s: [0, 1], a: [-1, 0], d: [1, 0] };
canvas.addEventListener("keydown", (e) => {
  if (KEYS[e.key]) {
    keys.add(e.key);
    e.preventDefault();
  }
});
canvas.addEventListener("keyup", (e) => keys.delete(e.key));
addEventListener("blur", () => keys.clear());

// ---------------------------------------------------------------------------- the game
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

function update(dt) {
  if (!started) return;
  // You: by the keys, else toward where you point.
  let kx = 0;
  let ky = 0;
  for (const k of keys) [kx, ky] = [kx + KEYS[k][0], ky + KEYS[k][1]];
  if (kx || ky) {
    const l = Math.hypot(kx, ky);
    you.x += (kx / l) * 220 * dt;
    you.y += (ky / l) * 220 * dt;
    [aim.x, aim.y] = [you.x, you.y];
  } else {
    const dx = aim.x - you.x;
    const dy = aim.y - you.y;
    const l = Math.hypot(dx, dy);
    if (l > 1) {
      const step = Math.min(l, 280 * dt);
      you.x += (dx / l) * step;
      you.y += (dy / l) * step;
    }
  }
  you.x = clamp(you.x, 14, W - 14);
  you.y = clamp(you.y, 14, H - 14);

  // The hunter: after you, until you win.
  if (held !== null) {
    hunter.x = you.x + held <= W - 14 ? you.x + held : you.x - held;
    hunter.y = you.y;
  } else if (hunter.shown) {
    const dx = you.x - hunter.x;
    const dy = you.y - hunter.y;
    const l = Math.hypot(dx, dy) || 1;
    const wobble = Math.sin(performance.now() / 500) * 0.45;
    hunter.x += ((dx / l) * Math.cos(wobble) - (dy / l) * Math.sin(wobble)) * 78 * dt;
    hunter.y += ((dy / l) * Math.cos(wobble) + (dx / l) * Math.sin(wobble)) * 78 * dt;
  }
  hunter.flash = Math.max(0, hunter.flash - dt * 2.5);
  const distance = Math.hypot(you.x - hunter.x, you.y - hunter.y);

  // Danger, from how near the hunter is; the music follows it over a quarter of a second.
  const now = won > 0 || !hunter.shown ? 0 : clamp(1 - distance / NEAR, 0, 1);
  if (Math.abs(now - danger) > 0.02 || (now === 0 && danger !== 0)) {
    danger = Math.round(now * 100) / 100;
    if (sound) setDanger(danger);
  }
  // Close by, the fight part; far away, explore. Each move waits for the next bar line.
  const next = danger > 0.6 ? "fight" : "explore";
  if (next !== part) {
    part = next;
    if (sound) toPart(part);
  }

  // Caught: a thud, and you're knocked away.
  hurt -= dt;
  if (hunter.shown && held === null && distance < 24 && hurt <= 0) {
    if (sound) sfx("hit");
    const l = distance || 1;
    you.x = clamp(you.x + ((you.x - hunter.x) / l) * 90, 14, W - 14);
    you.y = clamp(you.y + ((you.y - hunter.y) / l) * 90, 14, H - 14);
    [aim.x, aim.y] = [you.x, you.y];
    hunter.flash = 1;
    hurt = 1;
  }

  // Coins: each one a coin sound; the last one wins.
  for (const c of coins) {
    if (c.taken || Math.hypot(c.x - you.x, c.y - you.y) > 22) continue;
    c.taken = true;
    if (sound) sfx("coin");
    if (coins.every((x) => x.taken)) win();
  }
  if (won > 0) {
    won -= dt;
    if (won <= 0) again();
  }
}

function win() {
  won = 4;
  if (sound) {
    stinger("win");
    sfx("explosion");
  }
  hunter.shown = false;
  hunter.flash = 1;
}
function again() {
  for (const c of coins) c.taken = false;
  [hunter.x, hunter.y] = you.x < W / 2 ? [W - 40, 40] : [40, H - 40];
  hunter.shown = true;
}

// ---------------------------------------------------------------------------- drawing
// The page's own colours, light or dark as the system is set or the visitor picked: read again
// when it changes (theme.js says so).
const C = {};
function colours() {
  const css = getComputedStyle(document.documentElement);
  for (const k of ["bg", "fg", "fg-2", "line"]) C[k] = css.getPropertyValue(`--${k}`).trim();
}
colours();
addEventListener("m2-theme", colours);

function fit() {
  const r = canvas.getBoundingClientRect();
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const w = Math.max(1, Math.round(r.width * dpr));
  const h = Math.max(1, Math.round(r.height * dpr));
  if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
  g.setTransform(w / W, 0, 0, h / H, 0, 0);
}

/** Where the music is: its beat now, from its last state and the time since. */
function beatNow() {
  if (!song) return null;
  let beat = song.beat;
  if (song.playing) beat += ((performance.now() - song.at) / 1000) * (BPM / 60);
  const loop = song.loop;
  if (loop && beat >= loop.end) beat = loop.start + ((beat - loop.start) % (loop.end - loop.start));
  return beat;
}

const ring = (x, y, r, width) => {
  g.lineWidth = width;
  g.beginPath();
  g.arc(x, y, r, 0, Math.PI * 2);
  g.stroke();
};
const dot = (x, y, r) => {
  g.beginPath();
  g.arc(x, y, r, 0, Math.PI * 2);
  g.fill();
};

function draw(t) {
  fit();
  g.fillStyle = C.bg;
  g.fillRect(0, 0, W, H);
  // The floor: a faint grid, a little clearer as the danger grows.
  g.strokeStyle = C.line;
  g.lineWidth = 1;
  g.globalAlpha = 0.45 + danger * 0.4;
  g.beginPath();
  for (let x = 40; x < W; x += 40) {
    g.moveTo(x, 0);
    g.lineTo(x, H);
  }
  for (let y = 40; y < H; y += 40) {
    g.moveTo(0, y);
    g.lineTo(W, y);
  }
  g.stroke();
  g.globalAlpha = 1;

  const beat = sound ? beatNow() : null;
  const pulse = beat === null || reduced ? 0 : 1 - (beat % 1);
  // Coins: small grey rings.
  g.strokeStyle = C["fg-2"];
  for (const c of coins) {
    if (c.taken) continue;
    const bob = reduced ? 0 : Math.sin(t / 320 + c.x) * 1.5;
    ring(c.x, c.y + bob, 6.5, 1.5);
  }
  // The danger around you.
  g.strokeStyle = C.fg;
  if (danger > 0) {
    g.globalAlpha = danger * 0.45;
    ring(you.x, you.y, 24 + (1 - danger) * 60, 1);
    g.globalAlpha = 1;
  }
  // You: a dot, which breathes on the beat.
  g.fillStyle = C.fg;
  g.globalAlpha = 0.07;
  dot(you.x, you.y, 18 + pulse * 6);
  g.globalAlpha = 1;
  dot(you.x, you.y, 9);
  // The hunter: a ring.
  if (hunter.shown || hunter.flash > 0) {
    g.globalAlpha = hunter.shown ? 1 : hunter.flash;
    ring(hunter.x, hunter.y, 11 + hunter.flash * 16, 1.75);
    g.globalAlpha = 1;
  }
  if (won > 0) {
    g.fillStyle = C.fg;
    g.font = '300 40px -apple-system, BlinkMacSystemFont, "SF Pro Display", "Inter", system-ui, sans-serif';
    g.textAlign = "center";
    g.fillText("You win.", W / 2, H / 2 + 12);
  }

// The song's tracks under the game: each as loud as its track plays, the playhead on its beat.
  const level = { pad: 0.55 + 0.45 * danger, bass: 0.5 + 0.5 * danger, drums: danger * danger };
  const inFight = (song?.part ?? part) === "fight";
  for (const c of clips) {
    const kind = c.classList[1];
    const inThisPart = c.style.gridColumn.startsWith("5") === inFight;
    c.style.opacity = (sound ? (inThisPart ? 0.15 + 0.85 * level[kind] : 0.08) : 0.18).toFixed(2);
  }
  marks.forEach((m, i) => m.classList.toggle("on", sound && (i === 1) === inFight));
  // The song is 8 bars, 32 beats: the lanes draw all of it.
  if (beat !== null) playhead.style.transform = `translateX(${(firstTrack.offsetLeft + (beat / 32) * firstTrack.offsetWidth).toFixed(1)}px)`;
  const shownPart = song?.part ?? "explore";
  partEl.textContent = song?.waiting ? `${shownPart} → ${song.waiting.part}` : shownPart;
  barEl.textContent = String(song?.bar ?? 1);
}

let last = performance.now();
function frame(t) {
  const dt = Math.min(0.05, (t - last) / 1000);
  last = t;
  update(dt);
  draw(t);
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
