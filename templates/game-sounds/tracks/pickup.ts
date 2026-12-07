import { poly, track } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";
import { add, range, scale, sum } from "std/math";

// Picking up an item: a round "bloop" that rises an octave and a fifth in 80 ms, a triangle wave
// with a quiet sine an octave above for sparkle. A rising pitch reads as "good" to players.
export default track("pickup", { name: "Pickup" }, ({ lane }) =>
  poly(
    lane.notes("notes"),
    (n) => {
      const rise = adsr(n.gate, { attack: 0.08, decay: 1, sustain: 1, release: 10 });
      const pitch = add(n.pitch, range(rise, 0, 19));
      const tone = sum(osc.tri(pitch), scale(osc.sine(add(pitch, 12)), 0.3));
      return vca(tone, adsr(n.gate, { attack: 0.002, decay: 0.25, sustain: 0, release: 0.25 }));
    },
    { voices: 2 },
  ),
);
