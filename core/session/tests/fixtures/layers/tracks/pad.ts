import { hz, poly, track, value } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";
import { lowpass } from "std/filter";
import { xrange } from "std/math";

// Chords on a saw, their filter opening as `danger` rises: 400 Hz at 0, 4 kHz at 1.
export default track("pad", { name: "Pad" }, ({ lane }) => {
  const danger = value("danger", 0, { range: [0, 1] });
  const chords = poly(lane.notes("chords"), (n) => vca(osc.saw(n.pitch), adsr(n.gate, { attack: 0.05, release: 0.3 })));
  return lowpass(chords, xrange(danger, hz(400), hz(4000)));
});
