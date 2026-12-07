// In short: the AudioWorklet that plays the engine's ring (WEB-7; the web engine note, decision 1),
// and the ring's reading side. It runs no engine: on its thread, which flushes subnormals, it only
// copies each block of frames the engine's Worker wrote into the ring to its output, with
// `TypedArray.prototype.set`. A block the ring doesn't hold, once it has first filled, is an
// underrun: silence, counted in the ring. It notes the context's frame (its `currentFrame`) at
// which it read the ring's first frame, so the Worker knows when each frame sounds (GAME-15). A page that isn't cross-origin isolated gives it a
// MessagePort for its ring instead (WEB-10), through the node's own port, before it plays.
//
// All of it is one function, `worklet`, which imports nothing and uses only what a worklet's scope
// has (WEB-16): the page loads it into a context from a Blob made of its own source, so a bundler
// never has to find this file or follow an import of it (player.mjs). Called where there is no
// `registerProcessor` (the page, the Worker), it registers nothing and gives the ring's reading
// side, which ring.mjs passes on. So no constant or helper may live outside it: a minifier renames
// what is outside, and the Blob would miss it.
//
//   const url = URL.createObjectURL(new Blob([`(${worklet})();`], { type: "text/javascript" }));
//   await context.audioWorklet.addModule(url);    the processor "m2-ring", registered
//   new AudioWorkletNode(context, "m2-ring", { numberOfInputs: 0, outputChannelCount: [2],
//                                             processorOptions: { ring: sab } });
//   new AudioWorkletNode(context, "m2-ring", { …, processorOptions: { frames } })
//     then node.port.postMessage({ port }, [port]): the Worker's end of a MessageChannel
//
// This file loaded as a module of its own (`addModule(new URL("./worklet.mjs", import.meta.url))`)
// registers it too, with no bundler.

/** The worklet, whole: in a worklet's scope it registers "m2-ring"; anywhere it gives the ring's
 * constants, `Ring` (a SharedArrayBuffer ring, either side) and `PortReader` (a MessagePort ring's
 * reading side): ring.mjs says how they are used. */
export function worklet() {
  /** The frames of a block of the Web Audio API (a render quantum). */
  const BLOCK = 128;
  /** The counts, as Int32Array indices: frames written, frames read (each wrapping at 2^32),
   * underruns, and the ring's state. */
  const WRITTEN = 0;
  const READ = 1;
  const UNDERRUNS = 2;
  const STATE = 3;
  /** The context's frame at which the ring's first frame was read, in two halves, and whether it
   * is (GAME-15). */
  const START_LO = 4;
  const START_HI = 5;
  const STARTED = 6;
  const FILLING = 0;
  const PLAYING = 1;
  const STOPPED = 2;
  /** The counts' bytes, before the frames. */
  const HEAD = 32;
  const HALF = 2 ** 32;

  /** `from` into the ring `to` at count `at`: one or two copies, as it wraps. */
  function put(to, from, at, frames) {
    const i = at % frames;
    const first = Math.min(from.length, frames - i);
    to.set(first === from.length ? from : from.subarray(0, first), i);
    if (first < from.length) to.set(from.subarray(first), 0);
  }

  /** The ring `from`'s frames at count `at` into `to`: one or two copies, as it wraps. */
  function take(to, from, at, frames) {
    const i = at % frames;
    const first = Math.min(to.length, frames - i);
    to.set(from.subarray(i, i + first), 0);
    if (first < to.length) to.set(from.subarray(0, to.length - first), first);
  }

  class Ring {
    constructor(sab) {
      this.counts32 = new Int32Array(sab, 0, 8);
      this.frames = (sab.byteLength - HEAD) / 8;
      this.left = new Float32Array(sab, HEAD, this.frames);
      this.right = new Float32Array(sab, HEAD + 4 * this.frames, this.frames);
    }

    /** Frames the ring holds now. */
    held() {
      return (Atomics.load(this.counts32, WRITTEN) - Atomics.load(this.counts32, READ)) >>> 0;
    }

    room() {
      return this.frames - this.held();
    }

    write(left, right) {
      const c = this.counts32;
      const n = left.length;
      const w = Atomics.load(c, WRITTEN);
      put(this.left, left, w >>> 0, this.frames);
      put(this.right, right, w >>> 0, this.frames);
      Atomics.store(c, WRITTEN, (w + n) | 0);
      if (Atomics.load(c, STATE) === FILLING && this.room() === 0) Atomics.compareExchange(c, STATE, FILLING, PLAYING);
    }

    /** A block from the ring into `left` and `right`, at the context's frame `at`. */
    read(left, right, at = 0) {
      const c = this.counts32;
      const state = Atomics.load(c, STATE);
      const n = left.length;
      if (state !== PLAYING || this.held() < n) {
        left.fill(0);
        right.fill(0);
        if (state === PLAYING) Atomics.add(c, UNDERRUNS, 1);
        return state !== STOPPED;
      }
      const r = Atomics.load(c, READ);
      take(left, this.left, r >>> 0, this.frames);
      take(right, this.right, r >>> 0, this.frames);
      if (Atomics.load(c, STARTED) === 0) {
        Atomics.store(c, START_LO, at % HALF | 0);
        Atomics.store(c, START_HI, Math.floor(at / HALF));
        Atomics.store(c, STARTED, 1);
      }
      Atomics.store(c, READ, (r + n) | 0);
      Atomics.notify(c, READ);
      return true;
    }

    stop() {
      Atomics.store(this.counts32, STATE, STOPPED);
      Atomics.notify(this.counts32, READ);
    }

    counts() {
      const c = this.counts32;
      const state = Atomics.load(c, STATE);
      return {
        written: Atomics.load(c, WRITTEN) >>> 0,
        read: Atomics.load(c, READ) >>> 0,
        underruns: Atomics.load(c, UNDERRUNS),
        filled: state !== FILLING,
        stopped: state === STOPPED,
        start: Atomics.load(c, STARTED) === 1 ? (Atomics.load(c, START_HI) >>> 0) * HALF + (Atomics.load(c, START_LO) >>> 0) : null,
      };
    }
  }

  /** The worklet's side of a ring that is a MessagePort. */
  class PortReader {
    constructor(port, frames) {
      this.port = port;
      this.frames = frames;
      /** The blocks given, each [left, right], and how far into the first one has been read. */
      this.blocks = [];
      this.into = 0;
      this.held = 0;
      this.state = FILLING;
      this.done = 0;
      this.underruns = 0;
      /** The context's frame at which the first frame given was read (GAME-15). */
      this.start = null;
      port.onmessage = ({ data }) => {
        if (data.stop) {
          this.state = STOPPED;
          return;
        }
        this.blocks.push([data.left, data.right]);
        this.held += data.left.length;
        if (this.state === FILLING && this.held >= this.frames) this.state = PLAYING;
      };
    }

    read(left, right, frame = 0) {
      const n = left.length;
      if (this.state !== PLAYING || this.held < n) {
        left.fill(0);
        right.fill(0);
        if (this.state === PLAYING) {
          this.underruns++;
          this.port.postMessage({ read: this.done, underruns: this.underruns, start: this.start });
        }
        return this.state !== STOPPED;
      }
      let at = 0;
      while (at < n) {
        const [l, r] = this.blocks[0];
        const take = Math.min(n - at, l.length - this.into);
        left.set(l.subarray(this.into, this.into + take), at);
        right.set(r.subarray(this.into, this.into + take), at);
        at += take;
        this.into += take;
        if (this.into === l.length) {
          this.blocks.shift();
          this.into = 0;
        }
      }
      this.held -= n;
      this.start ??= frame;
      this.done += n;
      this.port.postMessage({ read: this.done, underruns: this.underruns, start: this.start });
      return true;
    }
  }

  // Once in a worklet's scope: this file and its Blob may both be added to one context.
  const once = Symbol.for("@music2/web m2-ring");
  if (typeof registerProcessor === "function" && typeof AudioWorkletProcessor === "function" && !globalThis[once]) {
    globalThis[once] = true;
    class Copy extends AudioWorkletProcessor {
      constructor(options) {
        super();
        const { ring, frames } = options.processorOptions;
        this.ring = ring ? new Ring(ring) : null;
        if (!ring) this.port.onmessage = ({ data }) => (this.ring = new PortReader(data.port, frames));
      }

      process(_inputs, [out]) {
        if (!this.ring) {
          out[0].fill(0);
          out[1].fill(0);
          return true;
        }
        return this.ring.read(out[0], out[1], globalThis.currentFrame);
      }
    }
    registerProcessor("m2-ring", Copy);
  }
  return { BLOCK, WRITTEN, READ, UNDERRUNS, STATE, HEAD, Ring, PortReader };
}

/** The ring's reading side, for ring.mjs; in a worklet's scope this registers "m2-ring". */
export const reading = worklet();
