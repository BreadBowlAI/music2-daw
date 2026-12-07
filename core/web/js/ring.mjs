// In short: the ring between the engine's Worker and the AudioWorklet (WEB-7; the web engine
// note, decision 1 and track `web-chrome`). One SharedArrayBuffer: eight counts, then the frames,
// planar (every left, then every right). The Worker writes the song's frames in; the worklet
// copies them out to the speakers, a block at a time. Frames move only by
// `TypedArray.prototype.set`, never a sample at a time: on the worklet's thread, which flushes
// subnormals, a JavaScript read of one is 0. The counts move by `Atomics`.
//
//   const sab = ring(frames)        a ring of `frames` frames (a power of two, 256 or more)
//   const r = new Ring(sab)         the same ring, on either side
//   r.room()                        frames the writer may write now
//   r.write(left, right)            the writer: Float32Arrays of the same length, at most room()
//   r.read(left, right) → boolean   the reader: fills a block (each array's length) from the ring,
//                                   or silence; false once the ring is stopped
//   r.stop()                        either side: the reader plays silence, the writer stops
//   r.counts()                      { written, read, underruns, filled, stopped, start }: `start`
//                                   the context's frame at which the reader read the ring's
//                                   first frame (null until it has), so frame `n` of the ring
//                                   sounds at the context's frame start + n + 128 × underruns
//                                   (GAME-15)
//
// The ring fills before it plays: until it has first held `frames` frames, the reader plays
// silence and counts nothing. After, a block it needs and the ring doesn't hold is an underrun:
// silence, counted.
//
// A page that isn't cross-origin isolated has no SharedArrayBuffer (WEB-10): the same ring is then
// a MessagePort between the Worker and the worklet. The writer sends each block's frames,
// transferred; the reader holds them, copies them out with `set` as above, and sends back what it
// has read and its underruns, so the writer is never more than `frames` ahead:
//
//   const w = new PortWriter(port, frames)   the Worker's side: room(), write(left, right),
//                                            wait() (until the reader tells more, or a second),
//                                            stop(), counts()
//   const r = new PortReader(port, frames)   the worklet's side: read(left, right) → boolean
//                                            (worklet.mjs's, as Ring is)
//   new Shared(sab)                          the SharedArrayBuffer ring as a writer of the same
//                                            shape: room(), write(), wait(), stop(), counts()

import { reading } from "./worklet.mjs";

// The reading side, and what both sides count by, is the worklet's own code (worklet.mjs): the
// worklet runs it from a Blob, so it lives there whole (WEB-16).
/** The frames of a block of the Web Audio API (a render quantum); the counts, as Int32Array
 * indices: frames written, frames read (each wrapping at 2^32), underruns, and the ring's state. */
export const { BLOCK, WRITTEN, READ, UNDERRUNS, STATE, Ring, PortReader } = reading;
const { HEAD } = reading;

/** A new ring of `frames` frames. */
export function ring(frames) {
  if (!(frames >= 256 && (frames & (frames - 1)) === 0)) throw new Error(`a ring holds a power of two frames, 256 or more, not ${frames}`);
  return new SharedArrayBuffer(HEAD + 8 * frames);
}

/** The writer's side of a ring in a SharedArrayBuffer, in the shape of a PortWriter. */
export class Shared {
  constructor(sab) {
    this.ring = new Ring(sab);
  }

  room() {
    return this.ring.room();
  }

  write(left, right) {
    this.ring.write(left, right);
  }

  /** Until the reader reads (it notifies READ) or the ring is stopped, or a second at most: the
   * limit only looks again, it is no clock of the play. Async, so the Worker hears its messages
   * meanwhile; where Atomics.waitAsync isn't, a millisecond's timer. */
  wait() {
    const c = this.ring.counts32;
    if (typeof Atomics.waitAsync === "function") {
      const w = Atomics.waitAsync(c, READ, Atomics.load(c, READ), 1000);
      return w.async ? w.value : Promise.resolve();
    }
    return new Promise((r) => setTimeout(r, 1));
  }

  stop() {
    this.ring.stop();
  }

  counts() {
    return this.ring.counts();
  }
}

/** The Worker's side of a ring that is a MessagePort. */
export class PortWriter {
  constructor(port, frames) {
    this.port = port;
    this.frames = frames;
    this.written = 0;
    this.read = 0;
    this.underruns = 0;
    this.filled = false;
    this.stopped = false;
    this.start = null;
    this.waiting = [];
    port.onmessage = ({ data }) => {
      this.read = data.read;
      this.underruns = data.underruns;
      this.start = data.start ?? this.start;
      this.wake();
    };
  }

  wake() {
    const w = this.waiting;
    this.waiting = [];
    for (const f of w) f();
  }

  room() {
    return this.frames - (this.written - this.read);
  }

  write(left, right) {
    const l = left.slice();
    const r = right.slice();
    this.port.postMessage({ left: l, right: r }, [l.buffer, r.buffer]);
    this.written += left.length;
    if (this.room() < BLOCK) this.filled = true;
  }

  wait() {
    return new Promise((r) => {
      const t = setTimeout(r, 1000);
      this.waiting.push(() => {
        clearTimeout(t);
        r();
      });
    });
  }

  stop() {
    this.stopped = true;
    this.port.postMessage({ stop: true });
    this.wake();
  }

  counts() {
    return { written: this.written, read: this.read, underruns: this.underruns, filled: this.filled, stopped: this.stopped, start: this.start };
  }
}
