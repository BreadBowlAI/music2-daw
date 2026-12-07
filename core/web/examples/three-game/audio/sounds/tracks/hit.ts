import { hz, poly, track } from "@m2/core";
import { drums } from "@m2/drums";
import { adsr, noise, svf, vca } from "std/dsp";
import { sum } from "std/math";

// A thud and a crack: a short kick under a burst of noise through a band-pass filter.
export default track("hit", { name: "Hit" }, ({ lane }) => {
  const thud = drums.drum(lane.notes("hits"), { drum: "kick", decay: 0.5 });
  const crack = poly(lane.notes("hits"), (n) => vca(svf.bandpass(noise(7), hz(2500), 1.5), adsr(n.gate, { attack: 0.001, decay: 0.08, sustain: 0, release: 0.03 })), { voices: 2 });
  return sum(thud, crack);
});
