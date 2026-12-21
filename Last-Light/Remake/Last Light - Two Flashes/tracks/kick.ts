import { track } from "@m2/core";
import { drums } from "@m2/drums";
import { follow } from "std/dsp";

export default track("kick", { name: "Axle kick" }, ({ lane }) => {
  const out = drums.drum(lane.notes("notes"), { drum: "kick 2", drive: 4, punch: 0.32, tune: -2, decay: 0.82 });
  return { out, env: follow(out, { release: 0.127 }) };
});
