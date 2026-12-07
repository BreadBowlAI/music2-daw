import { hz, poly, track } from "@m2/core";
import { drums } from "@m2/drums";
import { adsr, noise, vca } from "std/dsp";
import { lowpass } from "std/filter";
import { sum } from "std/math";

// A boom and a rumble: a long, low kick under noise through a low filter, fading over a second.
// The game plays it in 3D, from where the enemy is: audio.play("explosion", { at: enemy }).
export default track("explosion", { name: "Explosion" }, ({ lane }) => {
  const boom = drums.drum(lane.notes("hits"), { drum: "kick", decay: 3 });
  const rumble = poly(lane.notes("hits"), (n) => vca(lowpass(noise(3), hz(600)), adsr(n.gate, { attack: 0.005, decay: 1.2, sustain: 0, release: 0.3 })), { voices: 2 });
  return sum(boom, rumble);
});
