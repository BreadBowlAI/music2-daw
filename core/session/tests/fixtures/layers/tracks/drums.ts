import { poly, track, value } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";
import { scale } from "std/math";

// A thump on every beat: the layer `danger` brings in. Its level is danger squared, a curve that is
// silent at 0, a quarter (-12 dB) at 0.5 and full at 1.
export default track("drums", { name: "Drums" }, ({ lane }) => {
  const danger = value("danger", 0, { range: [0, 1] });
  const beat = poly(lane.notes("hits"), (n) => vca(osc.sine(n.pitch), adsr(n.gate, { attack: 0.001, decay: 0.12, sustain: 0, release: 0.05 })));
  return vca(beat, scale(danger, danger));
});
