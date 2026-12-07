import { hz, poly, secs, track } from "@m2/core";
import { delay } from "@m2/effects";
import { adsr, osc, svf, vca } from "std/dsp";

// A power-up: a fast arpeggio up two octaves of a major chord (its notes are in the clip), each
// note a short square blip, with a quick echo behind it for shine. The last note rings longest.
export default track("powerup", { name: "Power-up" }, ({ lane }) =>
  delay(
    poly(
      lane.notes("notes"),
      (n) => vca(svf.lowpass(osc.square(n.pitch, 0.5), hz(5000)), adsr(n.gate, { attack: 0.001, decay: 0.3, sustain: 0.4, release: 0.06 })),
      { voices: 4 },
    ),
    { time: secs(0.09), feedback: 0.3, mix: 0.25 },
  ),
);
