import { track, hz } from "@m2/core";
import { synth } from "@m2/synths";
import { chorus, delay } from "@m2/effects";

export default track("flare", { name: "Afterimage" }, ({ lane }) => {
  const glass = synth.lead(lane.notes("notes"), {
    shape: "saw", drive: 8, velSens: 0.84, cutoff: lane.control("shine", "hz", hz(2400)), resonance: 0.33,
    attack: 0.008, glide: 0.084, decay: 0.19, sustain: 0.57, vibrato: 0.22, release: 0.11
  });
  const wide = chorus(glass, { rate: 0.47, depth: 0.64, mix: 0.56 });
  return delay(wide, { time: 0.34091, feedback: 0.29, mix: 0.23 });
});
