import { poly, track } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";

// Two short square blips, a fifth apart: a retro jump, from std's blocks alone.
export default track("jump", { name: "Jump" }, ({ lane }) =>
  poly(lane.notes("notes"), (n) => vca(osc.square(n.pitch), adsr(n.gate, { attack: 0.001, decay: 0.05, sustain: 0, release: 0.02 })), { voices: 2 }),
);
