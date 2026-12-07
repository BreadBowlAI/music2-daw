import { hz, poly, track } from "@m2/core";
import { adsr, osc, svf, vca } from "std/dsp";

// The classic coin: two quick notes a fourth apart on a thin square wave (a 25% pulse, as old
// consoles played it), the second left to ring. One note at a time (`mode: "mono"`): the second
// cuts the first, as on a console's single channel. The lowpass takes the square's top edge off,
// so it is bright but never harsh; the highpass takes away the thin pulse's offset from the
// centre line, which would thump. Its two clips are two takes, a semitone apart.
export default track("coin", { name: "Coin" }, ({ lane }) =>
  poly(
    lane.notes("notes"),
    (n) => {
      const tone = svf.highpass(svf.lowpass(osc.square(n.pitch, 0.25), hz(6000)), hz(150));
      // Sustain 0, and a release as long as the decay: it rings out the same however long its note.
      return vca(tone, adsr(n.gate, { attack: 0.001, decay: 0.5, sustain: 0, release: 0.5 }));
    },
    { mode: "mono" },
  ),
);
