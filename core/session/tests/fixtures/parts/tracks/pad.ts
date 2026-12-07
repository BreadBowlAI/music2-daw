import { poly, track } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";

// Chords held through the fight and the boss: a move ends them where it jumps, and their tails
// ring through.
export default track("pad", { name: "Pad" }, ({ lane }) =>
  poly(lane.notes("chords"), (n) => vca(osc.saw(n.pitch), adsr(n.gate, { attack: 0.02, release: 0.4 }))),
);
