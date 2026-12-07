import { poly, track } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";

// A short blip on every beat, silent between: where a page's beat events are heard.
export default track("beat", { name: "Beat" }, ({ lane }) =>
  poly(lane.notes("hits"), (n) => vca(osc.square(n.pitch), adsr(n.gate, { attack: 0.001, decay: 0.08, sustain: 0, release: 0.01 }))),
);
