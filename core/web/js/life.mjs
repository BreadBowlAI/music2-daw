// In short: a song's context through the page's life (WEB-10, WEB-18, WEB-19; the games note,
// section 4). Sound starts only from an event the browser counts as the player's: a click, a key or
// a tap's end. Called outside one, `play()` (and a game's `audio.start()`) waits for the player's
// next, says so once in the console, and never refuses; on an iPhone the audio session plays
// through the silent switch; a hidden page pauses the song's context, and shows it again where it
// was; a context the system interrupted (a call, Siri, another app) is resumed when the page is
// shown again or at its next click, key or tap's end. Only the page's own DOM and the context are
// touched; a page with no `document` (a Worker) gets none of it.
//
//   gesture()                        whether the event the page handles now may start sound: not a
//                                    touch's start, and a user activation now where the browser
//                                    tells it (navigator.userActivation)
//   waits(call)                      console.warn, once a page for each `call` ("play()" or
//                                    "audio.start()"), that it waits for the player's next gesture
//   session()                        navigator.audioSession's type set to "playback", where the
//                                    browser has one and the page chose no type itself
//   const l = follow(get, { hidden, playing, make })
//                                    the context `get()` gives (null until one is made) through the
//                                    page's life: suspended while the page is hidden (unless
//                                    `hidden` is "play") and resumed when it is shown; while
//                                    `playing()` says the song plays (or waits to), resumed at the
//                                    next click, keydown or touchend a person makes, or a show; at
//                                    such a gesture with no context yet, `make()` makes it there
//   await l.runs()                   true once the context runs (now, or at its statechange to
//                                    "running"); false when l.cancel() or l.close() ends the wait
//   l.waiting()                      whether this suspended it for a hidden page: play() then
//                                    waits for the show, and asks for no gesture
//   l.cancel()                       every wait of runs() ended, false
//   l.close()                        every listener taken away, every wait ended

/** The events that may start sound on every browser, which a song listens for to start or resume. */
const GESTURES = ["click", "keydown", "touchend"];
/** The calls whose wait the console was told of on this page (WEB-10, GAME-20): once each. */
const told = new Set();

/** WEB-10, WEB-18: whether the event the page handles now may start sound. A touch's start never
 * does: a touch that starts may be a scroll, and an iPhone starts no sound there. Where the
 * browser has no `userActivation` (Safari before 16.4), the call is tried: the next gesture
 * starts it if the browser didn't count this one. */
export function gesture() {
  const e = globalThis.event;
  if (e && (e.type === "touchstart" || (e.type === "pointerdown" && e.pointerType && e.pointerType !== "mouse"))) return false;
  const a = globalThis.navigator?.userActivation;
  return a ? a.isActive === true : true;
}

/** WEB-10, GAME-20: the console told, once a page, that `call` waits for the player's gesture. */
export function waits(call) {
  if (told.has(call)) return;
  told.add(call);
  console.warn(`music2: to start sound at once, call ${call} from a click, a key press or the end of a quick tap. This one waits for the player's next tap, click or key press: browsers start sound only then.`);
}

/** WEB-18: the iPhone's audio session plays, so its silent switch doesn't mute the song. */
export function session() {
  const s = globalThis.navigator?.audioSession;
  if (s && s.type === "auto") s.type = "playback";
}

/** WEB-19: the context `get()` gives through the page's life; WEB-10: made by `make()` at a
 * person's gesture when there is none yet. */
export function follow(get, { hidden = "pause", playing = () => false, make = null } = {}) {
  const doc = globalThis.document;
  const on = globalThis.addEventListener ? globalThis : null;
  let suspended = false;
  let closed = false;
  /** What runs() waits on: each resolved true once the context runs, false when the wait ends. */
  let waiters = [];
  /** The context whose statechange this listens to. */
  let watched = null;
  const visible = () => doc?.visibilityState !== "hidden";
  const end = (ran) => {
    const w = waiters;
    waiters = [];
    for (const f of w) f(ran);
  };
  const changed = () => {
    if (get()?.state === "running") end(true);
  };
  const watch = () => {
    const c = get();
    if (!c || c === watched) return c;
    watched?.removeEventListener("statechange", changed);
    watched = c;
    c.addEventListener("statechange", changed);
    return c;
  };
  /** The context resumed: inside a person's gesture (`person`), made first when there is none. */
  const resume = (person) => {
    if (closed || !visible()) return;
    const c = watch() ?? (person && make ? (make(), watch()) : null);
    if (!c || c.state === "closed") return;
    // A context the browser starts running as it is made says so by no statechange.
    if (c.state === "running") return changed();
    // A resume the browser refuses (no gesture it counts) is left: the next gesture tries again.
    c.resume().catch(() => {});
  };
  const shown = () => {
    if (closed || !visible()) return;
    if (suspended) {
      suspended = false;
      resume(false);
    } else if (playing()) resume(false);
  };
  const away = () => {
    const c = get();
    if (closed || !c || visible() || hidden === "play" || c.state !== "running") return;
    suspended = true;
    c.suspend().catch(() => {});
  };
  const visibility = () => (visible() ? shown() : away());
  // A person's only: no browser starts sound from an event the page dispatches itself.
  const person = (e) => {
    if (e.isTrusted && playing()) resume(true);
  };
  doc?.addEventListener("visibilitychange", visibility);
  on?.addEventListener("pageshow", shown);
  for (const type of GESTURES) on?.addEventListener(type, person, { capture: true, passive: true });
  if (doc && !visible()) away();
  return {
    waiting: () => suspended && !visible(),
    runs() {
      if (closed) return Promise.resolve(false);
      if (watch()?.state === "running") return Promise.resolve(true);
      return new Promise((resolve) => waiters.push(resolve));
    },
    cancel: () => end(false),
    close() {
      closed = true;
      end(false);
      watched?.removeEventListener("statechange", changed);
      doc?.removeEventListener("visibilitychange", visibility);
      on?.removeEventListener("pageshow", shown);
      for (const type of GESTURES) on?.removeEventListener(type, person, { capture: true });
    },
  };
}
