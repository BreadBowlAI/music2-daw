// In short: a song's context through the page's life (WEB-18, WEB-19; the games note, section 4).
// Sound starts only from an event every browser lets start it; on an iPhone the audio session
// plays through the silent switch; a hidden page pauses the song's context, and shows it again
// where it was; a context the system interrupted (a call, Siri, another app) is resumed when the
// page is shown again or at its next click, key or tap's end. Only the page's own DOM and the
// context are touched; a page with no `document` (a Worker) gets none of it.
//
//   wrongEvent(call)                 the words why `call` ("play()" unless given) can't start sound
//                                    from the event the page is handling now (a touch's start), or null
//   session()                        navigator.audioSession's type set to "playback", where the
//                                    browser has one and the page chose no type itself
//   const l = follow(context, { hidden, playing })
//                                    `context` through the page's life: suspended while the page is
//                                    hidden (unless `hidden` is "play") and resumed when it is
//                                    shown; resumed after an interruption while `playing()` says
//                                    the song plays, at the next click, keydown or touchend or a show
//   l.waiting()                      whether this suspended it for a hidden page: play() then
//                                    waits for the show, and asks for no gesture
//   l.close()                        every listener taken away

/** WEB-18's words, for the call that starts sound: `play()`, or a game's `audio.start()`. */
const touchstart = (call) => `Sound starts at the end of a tap, a click or a key: call ${call} from touchend, click or keydown, not touchstart.`;
/** The events that may start sound on every browser, which a song listens for to resume. */
const GESTURES = ["click", "keydown", "touchend"];

/** WEB-18: the words why `call` can't start sound from the event the page handles now. */
export function wrongEvent(call = "play()") {
  const e = globalThis.event;
  if (!e) return null;
  if (e.type === "touchstart" || (e.type === "pointerdown" && e.pointerType && e.pointerType !== "mouse")) return touchstart(call);
  return null;
}

/** WEB-18: the iPhone's audio session plays, so its silent switch doesn't mute the song. */
export function session() {
  const s = globalThis.navigator?.audioSession;
  if (s && s.type === "auto") s.type = "playback";
}

/** WEB-19: `context` through the page's life. */
export function follow(context, { hidden = "pause", playing = () => false } = {}) {
  const doc = globalThis.document;
  const on = globalThis.addEventListener ? globalThis : null;
  let suspended = false;
  let closed = false;
  const visible = () => doc?.visibilityState !== "hidden";
  const resume = () => {
    if (closed || !visible() || context.state === "closed" || context.state === "running") return;
    // A gesture's resume may still be refused where the browser wants one: the next will try again.
    context.resume().catch(() => {});
  };
  const shown = () => {
    if (closed || !visible()) return;
    if (suspended) {
      suspended = false;
      resume();
    } else if (playing()) resume();
  };
  const away = () => {
    if (closed || visible() || hidden === "play" || context.state !== "running") return;
    suspended = true;
    context.suspend().catch(() => {});
  };
  const changed = () => (visible() ? shown() : away());
  const gesture = () => {
    if (playing()) resume();
  };
  doc?.addEventListener("visibilitychange", changed);
  on?.addEventListener("pageshow", shown);
  for (const type of GESTURES) on?.addEventListener(type, gesture, { capture: true, passive: true });
  if (doc && !visible()) away();
  return {
    waiting: () => suspended && !visible(),
    close() {
      closed = true;
      doc?.removeEventListener("visibilitychange", changed);
      on?.removeEventListener("pageshow", shown);
      for (const type of GESTURES) on?.removeEventListener(type, gesture, { capture: true });
    },
  };
}
