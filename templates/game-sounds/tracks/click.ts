import { hz, poly, track } from "@m2/core";
import { adsr, noise, osc, svf, vca } from "std/dsp";
import { add, range, scale, sum } from "std/math";

// A button's click: a sine blip that drops an octave onto its note in a few milliseconds (the drop
// makes it a "tock", not a beep), with a tick of noise on top for the press. About 40 ms in all.
export default track("click", { name: "Click" }, ({ lane }) =>
  poly(
    lane.notes("notes"),
    (n) => {
      // Sustain 0 and a release as long as the decay: it plays out the same however long its note.
      const env = (decay: number) => adsr(n.gate, { attack: 0.001, decay, sustain: 0, release: decay });
      const blip = vca(osc.sine(add(n.pitch, range(env(0.02), 0, 12))), env(0.06));
      const tick = vca(svf.bandpass(noise(3), hz(4500), 1.5), env(0.012));
      return sum(blip, scale(tick, 0.6));
    },
    { voices: 2 },
  ),
);
