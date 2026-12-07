import { hz, poly, track } from "@m2/core";
import { adsr, osc, svf, vca } from "std/dsp";
import { add, range } from "std/math";

// A jump: a thin square wave whose pitch slides up a minor tenth in 180 ms, the platformer's
// "bwoop". The slide is an envelope's attack (a straight line from 0 to 1, then held at 1) mapped
// onto 0 to 15 semitones and added to the note's pitch.
export default track("jump", { name: "Jump" }, ({ lane }) =>
  poly(
    lane.notes("notes"),
    (n) => {
      const slide = adsr(n.gate, { attack: 0.18, decay: 1, sustain: 1, release: 10 });
      const tone = svf.highpass(svf.lowpass(osc.square(add(n.pitch, range(slide, 0, 15)), 0.25), hz(4000)), hz(150));
      return vca(tone, adsr(n.gate, { attack: 0.002, decay: 0.35, sustain: 0, release: 0.35 }));
    },
    { voices: 2 },
  ),
);
