import { track, hz } from "@m2/core";
import { synth } from "@m2/synths";
import { highpass } from "std/filter";
import { chorus, delay } from "@m2/effects";

export default track("drops", { name: "Porcelain" }, ({ lane }) => {
  const pluck = synth.pluck(lane.notes("notes"), {
    shape: "square", brightness: 4900, decay: 0.33, attack: 0.002, release: 0.18, spread: 0.93, velSens: 0.92
  });
  const sound = chorus(highpass(pluck, { cutoff: 390 }), { rate: 0.38, depth: 0.32, mix: 0.42 });
  return delay(sound, { time: 0.227273, feedback: 0.25, mix: 0.23 });
});
