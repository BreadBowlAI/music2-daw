import { track, hz } from "@m2/core";
import { drums } from "@m2/drums";

export default track("snap", { name: "Latch" }, ({ lane }) => {
  return drums.drum(lane.notes("notes"), { drum: "clap", tune: 2.6, decay: 0.81, punch: 0.28, drive: 4 });
});
