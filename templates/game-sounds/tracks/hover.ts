import { poly, track } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";
import { add, range } from "std/math";

// The pointer over a button: the click's softer cousin. A high sine blip, shorter and with only a
// small drop, so it never tires the ear. It is the quietest sound in the bank (song.ts).
export default track("hover", { name: "Hover" }, ({ lane }) =>
  poly(
    lane.notes("notes"),
    (n) => {
      const env = (decay: number) => adsr(n.gate, { attack: 0.002, decay, sustain: 0, release: decay });
      return vca(osc.sine(add(n.pitch, range(env(0.015), 0, 5))), env(0.04));
    },
    { voices: 2 },
  ),
);
