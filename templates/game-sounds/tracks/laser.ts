import { hz, poly, track } from "@m2/core";
import { adsr, osc, svf, vca } from "std/dsp";
import { add, range } from "std/math";

// A laser: "pew". A square wave starts three octaves over its note and falls onto it, fast at
// first and slower after: an envelope's decay, mapped onto 0 to 36 semitones, drives the fall.
// Short (a quarter of a second), so a game can fire it often.
export default track("laser", { name: "Laser" }, ({ lane }) =>
  poly(
    lane.notes("notes"),
    (n) => {
      const fall = adsr(n.gate, { attack: 0.001, decay: 0.4, sustain: 0, release: 0.4 });
      const tone = svf.lowpass(osc.square(add(n.pitch, range(fall, 0, 36))), hz(5000));
      return vca(tone, adsr(n.gate, { attack: 0.001, decay: 0.3, sustain: 0, release: 0.3 }));
    },
    { voices: 4 },
  ),
);
