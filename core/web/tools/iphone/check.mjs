// In short: the iPhone check's page logic (index.html; WEB-45, the games guide's "The iPhone check"). It opens
// the song serve.mjs gives (`bundle/`) through @music2/web, times how fast the engine renders it,
// plays it from a touch, and writes down everything a person can't see: what play() did at a
// touch's start and end (plays, or waits for the next tap, WEB-10) and when the context started
// running, the audio session's type, each state the AudioContext goes through ("interrupted" in
// Safari), the page hidden and shown, each burst of underruns as it comes, each stall of the main
// thread over 50 ms, the context's baseLatency and outputLatency, and where the song was each
// time. Your answers go next to them, and Copy report puts the lot on the clipboard. Nothing is
// sent anywhere.
import { open } from "./js/index.mjs";

const $ = (s) => document.querySelector(s);
const t0 = performance.now();
const lines = [];
const answers = {};
/** One line of what the page saw, with the seconds since it loaded. */
const log = (what) => {
  const line = `${((performance.now() - t0) / 1000).toFixed(1).padStart(6)} s  ${what}`;
  lines.push(line);
  // Also to the console: Safari's Web Inspector on a Mac shows it, with the phone on a cable.
  console.log(`m2 check: ${line}`);
  $("#log").textContent = lines.join("\n");
  report();
};
const report = () => {
  $("#report").value = [
    `music2 iPhone check, ${new Date().toISOString()}`,
    `browser: ${navigator.userAgent}`,
    `page: ${location.href}, cross-origin isolated: ${globalThis.crossOriginIsolated === true}, SharedArrayBuffer: ${typeof SharedArrayBuffer === "function"}`,
    "",
    "answers:",
    ...Object.entries(answers).map(([q, a]) => `  ${q}: ${a}`),
    "",
    "seen:",
    ...lines,
  ].join("\n");
};

let song = null;
let tap = null;
/** Whether the engine's timing is done, so a touch plays. */
let ready = false;
let last = null;
const states = [];
const now = () => {
  const c = tap?.context;
  $("#now").textContent =
    `song: ${song ? `${song.name}, ${song.sampleRate} Hz` : "not open"}\n` +
    `context: ${c ? `${c.state}, ${c.sampleRate} Hz` : "none yet (made at the tap that starts the music)"}\n` +
    `audio session: ${navigator.audioSession ? navigator.audioSession.type : "none in this browser"}\n` +
    `page: ${document.visibilityState}; isolated: ${globalThis.crossOriginIsolated === true}\n` +
    `heard: ${last ? `${last.seconds.toFixed(1)} s into the song` : "nothing yet"}${last?.underruns ? `, ${last.underruns} underruns` : ""}`;
  $("#session").textContent = navigator.audioSession ? navigator.audioSession.type : "none in this browser";
  if (c) $("#rate").textContent = String(c.sampleRate);
};

for (const b of document.querySelectorAll("[data-answer]")) {
  b.addEventListener("click", () => {
    answers[b.dataset.answer] = b.dataset.value;
    for (const o of document.querySelectorAll(`[data-answer="${b.dataset.answer}"]`)) o.className = o === b ? "chosen" : "";
    log(`you: ${b.dataset.answer}: ${b.dataset.value}`);
  });
}
// Copy report: the button itself says what happened, for 2 seconds.
let copied = null;
$("#copy").addEventListener("click", async () => {
  report();
  const button = $("#copy");
  const say = (words) => {
    button.textContent = words;
    clearTimeout(copied);
    copied = setTimeout(() => (button.textContent = "Copy report"), 2000);
  };
  try {
    await navigator.clipboard.writeText($("#report").value);
    say("Copied");
    log("the report is on the clipboard");
  } catch (e) {
    $("#report").select();
    say("The clipboard refused: copy it from the box below");
    log(`the clipboard refused (${e?.message ?? e}): the report is selected below; copy it by hand`);
  }
});
// The second run is the same page cross-origin isolated, at /isolated/ (serve.mjs).
if (location.pathname.endsWith("/isolated/")) {
  $("#again").textContent = "This is the second run, on the page with shared memory (/isolated/). Copy this report too, and send both reports back.";
} else $("#isolated").href = new URL("isolated/", location.href).href;
$("#stop").addEventListener("click", () => {
  song?.stop();
  log("stopped by you");
});

// The context's life, as the browser tells it: Safari says "interrupted" for a call or Siri. The
// context is made by @music2/web inside the tap that starts the music, before the pad hears it.
let watched = null;
const watch = () => {
  const c = tap?.context;
  if (!c || c === watched) return;
  watched = c;
  log(`context made at ${c.sampleRate} Hz, ${c.state}`);
  c.addEventListener("statechange", () => {
    states.push(c.state);
    $("#states").textContent = ["made", ...states].join(" → ");
    log(`context: ${c.state}${last ? ` (the song at ${last.seconds.toFixed(1)} s)` : ""}`);
  });
};
setInterval(() => {
  watch();
  now();
}, 250);

// The context's delays, when it starts and whenever they change (read each second): baseLatency
// is the browser's own buffering, outputLatency the device's after it (Bluetooth adds much).
let latencies = null;
const ms = (s) => (typeof s === "number" ? `${(s * 1000).toFixed(1)} ms` : "not given by this browser");
setInterval(() => {
  const c = tap?.context;
  if (!c || c.state !== "running") return;
  const values = `baseLatency ${ms(c.baseLatency)}, outputLatency ${ms(c.outputLatency)}`;
  if (values === latencies) return;
  log(`context: ${values}${latencies === null ? "" : ` (was ${latencies})`}`);
  latencies = values;
}, 1000);

// Each stall of the page's main thread over 50 ms, by a 10 ms timer (Safari has no long-task
// observer). Without shared memory (not cross-origin isolated) the song's sound passes through
// this thread in WebKit, so a stall longer than the ring (about 85 ms) is heard as a dropout. A
// hidden page's timers are slowed by the browser: those gaps aren't stalls.
let tick = performance.now();
let shown = document.visibilityState === "visible";
setInterval(() => {
  const t = performance.now();
  const late = t - tick - 10;
  const visible = document.visibilityState === "visible";
  if (late > 50 && visible && shown) log(`main thread stalled ${Math.round(late)} ms (from ${((tick - t0) / 1000).toFixed(1)} s)`);
  tick = t;
  shown = visible;
}, 10);
document.addEventListener("visibilitychange", () => {
  log(`page ${document.visibilityState}${last ? ` (the song at ${last.seconds.toFixed(1)} s)` : ""}`);
  $("#locked").textContent = lines.filter((l) => /page (hidden|visible)|context: /.test(l)).map((l) => l.trim()).slice(-4).join("; ");
});
addEventListener("pagehide", () => log("pagehide"));
addEventListener("pageshow", () => log("pageshow"));
navigator.audioSession?.addEventListener?.("statechange", () => log(`audio session: ${navigator.audioSession.state}`));

// Step 1: play() from each touch's start and end. A touch's start always waits for its end; an end
// the iPhone doesn't count as a tap (a touch held a moment) waits for the next tap; a quick tap's
// end starts the music. navigator.userActivation says whether the browser counted the event, as
// @music2/web reads it.
const pad = $("#pad");
const said = $("#said");
let down = null;
let pending = 0;
for (const type of ["touchstart", "touchend"]) {
  pad.addEventListener(type, (e) => {
    e.preventDefault();
    if (!ready) return;
    if (type === "touchstart") down = performance.now();
    const held = type === "touchend" && down !== null ? ((performance.now() - down) / 1000).toFixed(1) : null;
    const running = tap.context?.state === "running";
    const counted = navigator.userActivation ? navigator.userActivation.isActive : null;
    const what = running
      ? "plays (the context runs already)"
      : type === "touchstart"
        ? "waits: a touch's start never starts sound"
        : counted === false
          ? "waits: the iPhone didn't count this touch's end as a tap"
          : "plays: the iPhone counted it as a tap";
    const from = `play() from ${type}${held === null ? "" : ` after a ${held} s touch`}`;
    const asked = performance.now();
    pending++;
    if (!running) said.textContent = what.startsWith("waits") ? "waiting for your next tap" : "starting…";
    log(`${from}: ${what}`);
    watch();
    song.play().then(
      () => {
        pending--;
        log(`${from}: done after ${((performance.now() - asked) / 1000).toFixed(2)} s, the context ${tap.context?.state}`);
        if (!pending) said.textContent = "playing";
        watch();
      },
      (err) => {
        pending--;
        said.textContent = `refused: "${err?.message ?? err}"`;
        log(`${from}: refused: ${err?.message ?? err}`);
      },
    );
  });
}

/** Whether how the song plays (the shared ring or a MessagePort) and the ring's length were said. */
let told = false;
/** The underruns the last state counted. */
let underruns = 0;
try {
  song = await open("./bundle/");
  tap = song[Symbol.for("@music2/web tap")];
  song.on("state", (s) => {
    if (s.why === "time") last = s;
    else log(`song: ${s.why} at beat ${s.beat.toFixed(2)}${s.underruns ? `, ${s.underruns} underruns` : ""}`);
    if (s.why === "time" && !told) {
      told = true;
      const rate = tap.context?.sampleRate;
      log(`plays through ${s.isolated ? "the shared ring (cross-origin isolated)" : "a MessagePort (not cross-origin isolated)"}; the ring holds ${tap.ring} frames (${rate ? Math.round((tap.ring / rate) * 1000) : "?"} ms)`);
    }
    // Each burst of underruns as it comes: the ring ran dry, and a block played silence.
    if (s.why === "time" && s.underruns > underruns) {
      log(`underruns: ${s.underruns - underruns} more, ${s.underruns} in all, the song at ${s.seconds.toFixed(1)} s, the page ${document.visibilityState}, the context ${tap.context?.state}`);
    }
    if (Number.isInteger(s.underruns)) underruns = s.underruns;
    // Music through every step: at its end it starts again (its context runs, so no tap is needed).
    if (s.why === "ended") song.play().catch((e) => log(`play() again: ${e?.message ?? e}`));
  });
  song.on("fault", (f) => log(`fault: ${f.words}`));
  log(`opened ${song.name} (${song.seconds.toFixed(1)} s, ${song.sampleRate} Hz)`);
  // How fast this phone's engine is: 10 s of the song rendered offline, before anything plays.
  said.textContent = "wait: timing the engine";
  const r0 = performance.now();
  const r = await song.render({ seconds: 10 });
  const took = (performance.now() - r0) / 1000;
  const made = r.left.length / song.sampleRate;
  log(`the engine made ${made.toFixed(1)} s of the song in ${took.toFixed(2)} s (${(made / took).toFixed(1)}× faster than it plays)`);
  ready = true;
  said.textContent = "ready: touch the pad";
  now();
} catch (e) {
  $("#now").textContent = `The song didn't open: ${e?.message ?? e}`;
  log(`open failed: ${e?.message ?? e}`);
}
