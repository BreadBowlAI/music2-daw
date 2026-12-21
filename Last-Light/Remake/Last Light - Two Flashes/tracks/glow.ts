import { track, hz } from "@m2/core";
import { synth } from "@m2/synths";
import { pump } from "@m2/mixing";
import { highpass } from "std/filter";

export default track("glow", { name: "Sodium" }, ({ lane }) => {
  const light = synth.supersaw(lane.notes("notes"), {
    cutoff: lane.control("light", "hz", hz(800)), detune: 0.29, spread: 0.97,
    attack: 0.028, decay: 0.42, sustain: 0.74, release: 0.28, velSens: 0.95
  });
  return pump(highpass(light, { cutoff: 195 }), { depth: -7.5, shape: 0.31 });
});
