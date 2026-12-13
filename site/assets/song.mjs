// The front page's song (SITE-7): the one song folder in site/songs/, exported by ci/site.mjs into
// music/song/ and played live by @music2/web from the site's own copy of its js/ folder
// (music2-web/, beside this file). Nothing here names the song: its title, tracks and length are
// filled into the page as it is built, and the rest comes from its bundle, so a song of recorded
// packs and one of synths alone play the same way. It opens once its player comes into view (on a
// connection that asks to save data, at Play's click, which makes the context), with a bar of the
// bytes as they come. A lane for each track that plays notes, its notes drawn, with Mute and Solo
// (the mixer's levels the song's code gives); a playhead, the part and the time; and the credits
// its packs' licences ask for, from song.credits (WEB-59). One sound at a time: its Play mutes the
// game demo's (demo.mjs), and the demo's Play or Unmute pauses it.
//
// For your browser's console, and for the site's own test (e2e/site.mjs): globalThis.player.

const SONG = new URL("../music/song/", import.meta.url).href;
/** A muted track's level, and its sends': the bottom of the mixer's range. */
const QUIET = -60;
/** What a credited pack's recordings are, and where they came from, by the pack's name (not the
 * song's): a song that plays one of these credits the work by its title. Any other is credited by
 * what song.credits says alone. */
const WORKS = {
  "@m2/acoustic-drums": ["Naked Drums", "https://github.com/sfzinstruments/WilkinsonAudio.NakedDrums"],
  "@m2/grand-piano": ["Salamander Grand Piano V3", "https://archive.org/details/SalamanderGrandPianoV3"],
};

const $ = (id) => document.getElementById(id);
const box = $("song");
const play = $("song-play");
const bar = $("song-load");
const status = $("song-status");
const arrange = $("song-arrange");
const marksEl = $("song-marks");
const lanesEl = $("song-lanes");
const partEl = $("song-part");
const timeEl = $("song-time");
const creditsEl = $("song-credits");
const title = $("song-title").textContent.trim();

const player = {
  /** waiting (not yet seen), loading, ready, or failed. */
  state: "waiting",
  song: null,
  /** open()'s words when it refused. */
  error: null,
  /** The bytes fetched, as open's progress tells them. */
  progress: null,
  /** Every state the song told. */
  states: [],
};
globalThis.player = player;

let song = null;
let manifest = null;
let playing = false;
let seen = { beat: 0, seconds: 0, at: 0, rate: 0 };
const lanes = []; // { key, row, notes }
const muted = new Set();
const soloed = new Set();
const levels = new Map(); // a track's key: its level controls, each { id, value }

const fmt = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
const say = (words) => (status.textContent = words);
/** "C#4" or 61: a MIDI note number. */
function midi(p) {
  if (typeof p === "number") return p;
  const m = /^([A-Ga-g])([#b]?)(-?\d+)$/.exec(String(p));
  if (!m) return 60;
  return 12 * (Number(m[3]) + 1) + { c: 0, d: 2, e: 4, f: 5, g: 7, a: 9, b: 11 }[m[1].toLowerCase()] + (m[2] === "#" ? 1 : m[2] === "b" ? -1 : 0);
}

// ------------------------------------------------------------------------------- the lanes
/** The song's shape, from its bundle: its parts, and each track's notes from its lane files. */
async function shape() {
  manifest = await (await fetch(`${SONG}m2web.json`)).json();
  for (const t of manifest.tracks.filter((t) => t.lanes.some((l) => l.kind === "notes") && t.stinger !== true)) {
    const row = document.createElement("div");
    row.className = "row";
    row.innerHTML = `<div class="ctl"><span class="label"></span><button class="ms" type="button" data-do="mute" aria-pressed="false">M</button><button class="ms" type="button" data-do="solo" aria-pressed="false">S</button></div><div class="roll"><canvas class="dim"></canvas><canvas class="lit"></canvas></div>`;
    row.querySelector(".label").textContent = t.label;
    for (const b of row.querySelectorAll(".ms")) b.setAttribute("aria-label", `${b.dataset.do === "mute" ? "Mute" : "Solo"} ${t.label}`);
    lanesEl.append(row);
    lanes.push({ key: t.key, lanes: t.lanes.filter((l) => l.kind === "notes").map((l) => l.key), row, notes: [] });
  }
  for (const p of manifest.parts) {
    const b = document.createElement("b");
    b.textContent = p.name;
    b.style.left = `${(p.start / manifest.song.beats) * 100}%`;
    b.style.width = `${((p.end - p.start) / manifest.song.beats) * 100}%`;
    b.dataset.part = p.name;
    marksEl.append(b);
  }
  await Promise.all(
    lanes.flatMap((lane) =>
      lane.lanes.map(async (l) => {
        const r = await fetch(`${SONG}data/${lane.key}/${l}.json`);
        if (!r.ok) return;
        for (const c of (await r.json()).clips) {
          for (const n of c.notes) if (n.start < c.length) lane.notes.push({ at: c.start + n.start, len: n.length, pitch: midi(n.pitch), vel: n.velocity ?? 0.8 });
        }
      }),
    ),
  );
}

/** The lanes in the order the song's code writes its mixer's channels, as the studio shows them
 * (std's mixer names each level `<key>.db`; its call's place in the code is its id's number); a
 * track with no such level after them, as the bundle lists it. Then shown. */
function order() {
  const place = (key) => {
    const c = song.controls.find((c) => c.label === `${key}.db`);
    const n = c && /#(\d+)\//.exec(c.id);
    return n ? Number(n[1]) : Infinity;
  };
  lanes.sort((a, b) => place(a.key) - place(b.key));
  lanesEl.append(...lanes.map((l) => l.row));
  arrange.hidden = lanes.length === 0;
  draw();
  paint();
}

function draw() {
  if (!manifest) return;
  const beats = manifest.song.beats;
  const ratio = Math.min(2, devicePixelRatio || 1);
  const ink = getComputedStyle(box).color;
  const grey = getComputedStyle(document.documentElement).getPropertyValue("--fg-2").trim() || "#888";
  for (const lane of lanes) {
    const [dim, lit] = lane.row.querySelectorAll("canvas");
    const w = Math.round(dim.clientWidth * ratio);
    const h = Math.round(dim.clientHeight * ratio);
    if (!w || !h) continue;
    const pitches = lane.notes.map((n) => n.pitch);
    const lo = Math.min(...pitches);
    const hi = Math.max(...pitches);
    const pad = 3 * ratio;
    // A note a line as thick as the lane gives each pitch, from one to three pixels; a track of one
    // pitch (a drum) a bar through its middle.
    const nh = Math.max(ratio, Math.min(3 * ratio, (h - 2 * pad) / Math.max(8, hi - lo + 1)));
    for (const [c, colour] of [
      [dim, grey],
      [lit, ink],
    ]) {
      c.width = w;
      c.height = h;
      const g = c.getContext("2d");
      g.fillStyle = colour;
      for (const n of lane.notes) {
        const x = (n.at / beats) * w;
        const y = hi === lo ? (h - nh) / 2 : pad + (1 - (n.pitch - lo) / (hi - lo)) * (h - 2 * pad - nh);
        g.globalAlpha = 0.5 + 0.5 * n.vel;
        g.fillRect(x, y, Math.max(ratio, (n.len / beats) * w - 0.5 * ratio), nh);
      }
    }
  }
}
let width = 0;
new ResizeObserver(() => {
  if (arrange.clientWidth !== width) {
    width = arrange.clientWidth;
    draw();
  }
}).observe(arrange);
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", draw);

// ------------------------------------------------------------------------- mute and solo
const audible = (lane) => (soloed.size ? soloed.has(lane) : !muted.has(lane));
lanesEl.addEventListener("click", (e) => {
  const b = e.target.closest(".ms");
  if (!b) return;
  const lane = lanes.find((l) => l.row.contains(b));
  const set = b.dataset.do === "mute" ? muted : soloed;
  set.has(lane) ? set.delete(lane) : set.add(lane);
  b.setAttribute("aria-pressed", String(set.has(lane)));
  mix();
});
/** Each track at the levels its code gives, or at the mixer's bottom when it isn't heard. */
function mix() {
  for (const lane of lanes) {
    const on = audible(lane);
    lane.row.classList.toggle("off", !on);
    if (!song) continue;
    for (const c of levels.get(lane.key) ?? []) song.set(c.id, on ? c.value : QUIET);
  }
}
/** A track's level controls, as std's mixer names them: its own (`<key>.db`) and its sends'
 * (`<key>.sends.<bus>.db`), each with the value the song's code gives. */
function findLevels() {
  for (const { key } of lanes) {
    const own = song.controls.filter((c) => c.unit === "db" && (c.label === `${key}.db` || (c.label?.startsWith(`${key}.sends.`) && c.label.endsWith(".db"))));
    levels.set(
      key,
      own.map((c) => ({ id: c.id, value: c.value })),
    );
  }
}

// ------------------------------------------------------------------------ the playhead
function now() {
  if (!playing || !seen.at) return seen.beat;
  return Math.min(manifest?.song.beats ?? Infinity, seen.beat + ((performance.now() - seen.at) / 1000) * seen.rate);
}
let shownPart = null;
let looping = 0;
/** Each frame while it plays, the playhead moved on from where the song was last heard. */
function loop() {
  if (looping) return;
  const step = () => {
    paint();
    looping = playing ? requestAnimationFrame(step) : 0;
  };
  looping = requestAnimationFrame(step);
}
function paint() {
  if (!manifest) return;
  const b = now();
  const seconds = playing && seen.at ? seen.seconds + (performance.now() - seen.at) / 1000 : seen.seconds;
  arrange.style.setProperty("--p", String(Math.min(1, b / manifest.song.beats)));
  timeEl.textContent = fmt(Math.min(seconds, manifest.song.seconds));
  const p = manifest.parts.find((x) => b >= x.start && b < x.end) ?? null;
  if (p?.name !== shownPart) {
    shownPart = p?.name ?? null;
    partEl.textContent = shownPart ?? "";
    for (const m of marksEl.children) m.classList.toggle("on", m.dataset.part === shownPart);
  }
}
function heard(s) {
  player.states.push(s);
  if (player.states.length > 2000) player.states.splice(0, 1000);
  // Beats a second, from the last two places heard: a song's tempo may change.
  const rate = s.why === "time" && seen.at && s.beat > seen.beat ? (s.beat - seen.beat) / ((performance.now() - seen.at) / 1000) : seen.rate || 2;
  seen = { beat: s.beat, seconds: s.seconds, at: performance.now(), rate: Math.min(8, rate) };
  if (s.why === "ended") {
    seen = { beat: 0, seconds: 0, at: 0, rate: 0 };
    paused();
    say("Press Play to hear it again.");
  }
  paint();
}
/** A click on the ruler or a lane's notes: play from that bar (four beats). */
function from(e) {
  if (!song || !manifest) return;
  const r = marksEl.getBoundingClientRect();
  const f = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  const to = Math.max(0, Math.min(Math.floor((f * manifest.song.beats) / 4) * 4, manifest.song.beats - 4));
  song.seek(to);
  seen = { ...seen, beat: to, at: 0 };
  if (!playing) start();
  else paint();
}
marksEl.addEventListener("click", from);
lanesEl.addEventListener("click", (e) => {
  if (e.target.closest(".roll")) from(e);
});

// ----------------------------------------------------------------------- loading and Play
const saveData = Boolean(navigator.connection?.saveData);
let ready = null;

/** The song, from open(): once. `context`, the page's, made in Play's click when it opens there. */
function load(context) {
  ready ??= Promise.all([
    import("./music2-web/index.mjs").then(({ open }) => {
      player.state = "loading";
      return open(SONG, {
        ...(context ? { context } : {}),
        progress: (done, total) => {
          player.progress = { done, total };
          const f = total ? done / total : 0;
          bar.style.setProperty("--done", String(f));
          bar.setAttribute("aria-valuenow", String(Math.round(100 * f)));
          if (!song) say(done < total ? `Loading the song… ${Math.round(100 * f)}%` : "Getting its sounds ready…");
        },
      });
    }),
    shape().catch((e) => console.warn("The song's lanes:", e)),
  ]).then(
    ([s]) => {
      song = s;
      player.song = s;
      player.state = "ready";
      order();
      findLevels();
      mix();
      s.on("state", heard);
      credit(s.credits);
      bar.classList.add("done");
      play.disabled = false;
      say("Press Play, or click the song where you want it to start.");
      return s;
    },
    (e) => {
      player.state = "failed";
      player.error = String(e?.message ?? e);
      play.disabled = true;
      arrange.hidden = true;
      say(player.error);
      return null;
    },
  );
  return ready;
}

/** The credits the packs' licences ask for (WEB-59), a line each; none for a song that owes none. */
function credit(credits) {
  const owed = credits.filter((c) => c.credit);
  creditsEl.replaceChildren();
  creditsEl.hidden = owed.length === 0;
  if (!owed.length) return;
  creditsEl.append("Credits: ");
  owed.forEach((c, i) => {
    const pack = `${c.name}${c.version ? ` ${c.version}` : ""}`;
    const work = WORKS[c.name];
    if (work) {
      const a = document.createElement("a");
      a.href = work[1];
      a.textContent = work[0];
      creditsEl.append(a, ` (${pack})`);
    } else creditsEl.append(pack);
    if (c.authors) creditsEl.append(` by ${c.authors}`);
    creditsEl.append(", ");
    const licence = c.license.replace(/-/g, " ");
    const deed = /^CC-(BY(?:-[A-Z]+)*)-(\d\.\d)$/i.exec(c.license);
    if (deed) {
      const a = document.createElement("a");
      a.href = `https://creativecommons.org/licenses/${deed[1].toLowerCase()}/${deed[2]}/`;
      a.textContent = licence;
      creditsEl.append(a);
    } else creditsEl.append(licence);
    creditsEl.append(c.cut ? ", cut by music2" : "", i === owed.length - 1 ? "." : "; ");
  });
}

if (saveData) {
  play.disabled = false;
  say(`Your browser asks to save data, so the song loads when you press Play (${box.dataset.size}).`);
} else {
  new IntersectionObserver((entries, watcher) => {
    if (!entries.some((e) => e.isIntersecting)) return;
    watcher.disconnect();
    load();
  }).observe(box);
}

function paused() {
  playing = false;
  play.setAttribute("aria-pressed", "false");
  play.setAttribute("aria-label", `Play ${title}`);
}

/** Play: in Play's click, so the browser lets sound start (WEB-10). */
async function start() {
  muteDemo();
  if (!song) {
    // Asked to save data: the page's context, made and started in this click, then the song.
    const context = new AudioContext({ latencyHint: "playback" });
    context.resume();
    play.disabled = true;
    await load(context);
    if (!song) return;
  }
  playing = true;
  play.setAttribute("aria-pressed", "true");
  play.setAttribute("aria-label", `Pause ${title}`);
  say("Playing live in this page.");
  const going = song.play();
  loop();
  await going;
}
play.addEventListener("click", () => {
  if (!playing) return start();
  song.stop();
  paused();
  say("Paused. Press Play to go on from here.");
});

// ------------------------------------------------------------------- one sound at a time
/** The game demo's sound, muted by its own Mute, so its button says so. */
function muteDemo() {
  const mute = $("mute");
  if (globalThis.demo?.state?.().sound && mute && !mute.hidden && mute.getAttribute("aria-pressed") !== "true") mute.click();
}
/** The song paused, as the game demo's sound starts or comes back. */
function yieldTo() {
  if (!playing) return;
  song.stop();
  paused();
  say("Paused for the game's sound. Press Play to go on from here.");
}
// Each after the demo's own handler (demo.mjs): its Play starts the game; its Mute, pressed again,
// brings its sound back.
$("play")?.addEventListener("click", () => setTimeout(yieldTo));
$("mute")?.addEventListener("click", () => setTimeout(() => $("mute").getAttribute("aria-pressed") === "false" && yieldTo()));
