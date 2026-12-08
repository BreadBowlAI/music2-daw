// In short: the iPhone check's page logic (index.html; WEB-45, the games guide's "The iPhone check"). It opens
// the song serve.mjs gives (`bundle/`) through @music2/web, plays it from the end of a touch, and
// writes down everything a person can't see: what play() said at a touch's start and end, the
// audio session's type, each state the AudioContext goes through ("interrupted" in Safari), the
// page hidden and shown, and where the song was each time. Your answers go next to them, and
// Copy report puts the lot on the clipboard. Nothing is sent anywhere.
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
let last = null;
const states = [];
const now = () => {
  const c = tap?.context;
  $("#now").textContent =
    `song: ${song ? `${song.name}, ${song.sampleRate} Hz` : "not open"}\n` +
    `context: ${c ? `${c.state}, ${c.sampleRate} Hz` : "none yet (made at the first play)"}\n` +
    `audio session: ${navigator.audioSession ? navigator.audioSession.type : "none in this browser"}\n` +
    `page: ${document.visibilityState}; isolated: ${globalThis.crossOriginIsolated === true}\n` +
    `heard: ${last ? `${last.seconds.toFixed(1)} s into the song` : "nothing yet"}`;
  $("#session").textContent = navigator.audioSession ? navigator.audioSession.type : "none in this browser";
  if (c) $("#rate").textContent = String(c.sampleRate);
};
setInterval(now, 250);

for (const b of document.querySelectorAll("[data-answer]")) {
  b.addEventListener("click", () => {
    answers[b.dataset.answer] = b.dataset.value;
    for (const o of document.querySelectorAll(`[data-answer="${b.dataset.answer}"]`)) o.className = o === b ? (b.dataset.value === "no" || b.dataset.value === "stopped" ? "no" : "yes") : "";
    log(`you: ${b.dataset.answer}: ${b.dataset.value}`);
  });
}
$("#copy").addEventListener("click", async () => {
  report();
  try {
    await navigator.clipboard.writeText($("#report").value);
    log("the report is on the clipboard");
  } catch (e) {
    $("#report").select();
    log(`the clipboard refused (${e?.message ?? e}): the report is selected below; copy it by hand`);
  }
});
$("#stop").addEventListener("click", () => {
  song?.stop();
  log("stopped by you");
});

// The context's life, as the browser tells it: Safari says "interrupted" for a call or Siri.
let watched = null;
const watch = () => {
  const c = tap?.context;
  if (!c || c === watched) return;
  watched = c;
  log(`context made at ${c.sampleRate} Hz, ${c.state}`);
  c.addEventListener("statechange", () => {
    states.push(c.state);
    $("#states").textContent = ["running", ...states].join(" → ");
    log(`context: ${c.state}${last ? ` (the song at ${last.seconds.toFixed(1)} s)` : ""}`);
  });
};
document.addEventListener("visibilitychange", () => {
  log(`page ${document.visibilityState}${last ? ` (the song at ${last.seconds.toFixed(1)} s)` : ""}`);
  $("#locked").textContent = lines.filter((l) => /page (hidden|visible)|context: /.test(l)).map((l) => l.trim()).slice(-4).join("; ");
});
addEventListener("pagehide", () => log("pagehide"));
addEventListener("pageshow", () => log("pageshow"));
navigator.audioSession?.addEventListener?.("statechange", () => log(`audio session: ${navigator.audioSession.state}`));

// Step 1: play() from the touch's start (refused in words) and from its end (plays).
const pad = $("#pad");
for (const type of ["touchstart", "touchend"]) {
  pad.addEventListener(type, (e) => {
    e.preventDefault();
    if (!song) return;
    const at = document.querySelector(`[data-said="${type}"]`);
    song.play().then(
      () => {
        at.textContent = "it plays";
        log(`play() from ${type}: plays`);
        watch();
      },
      (err) => {
        at.textContent = `refused: "${err?.message ?? err}"`;
        log(`play() from ${type}: refused: ${err?.message ?? err}`);
      },
    );
  });
}

try {
  song = await open("./bundle/");
  tap = song[Symbol.for("@music2/web tap")];
  song.on("state", (s) => {
    if (s.why === "time") last = s;
    else log(`song: ${s.why} at beat ${s.beat.toFixed(2)}${s.underruns ? `, ${s.underruns} underruns` : ""}`);
    // Music through every step: at its end it starts again (its context runs, so no tap is needed).
    if (s.why === "ended") song.play().catch((e) => log(`play() again: ${e?.message ?? e}`));
  });
  song.on("fault", (f) => log(`fault: ${f.words}`));
  log(`opened ${song.name} (${song.seconds.toFixed(1)} s, ${song.sampleRate} Hz)`);
  now();
} catch (e) {
  $("#now").textContent = `The song didn't open: ${e?.message ?? e}`;
  log(`open failed: ${e?.message ?? e}`);
}
