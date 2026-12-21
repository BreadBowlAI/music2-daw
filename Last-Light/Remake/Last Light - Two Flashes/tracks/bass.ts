import { track, hz } from "@m2/core";
import { synth } from "@m2/synths";

export default track("bass", { name: "Current" }, ({ lane }) => {
  return synth.sub(lane.notes("notes"), { drop: 1.4, drive: 13, glide: 0.07, attack: 0.005, decay: 2.8, sustain: 0.5, release: 0.067 });
});
