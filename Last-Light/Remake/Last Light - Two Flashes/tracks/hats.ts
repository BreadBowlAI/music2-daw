import { track, hz } from "@m2/core";
import { drums } from "@m2/drums";

export default track("hats", { name: "Sparks" }, ({ lane }) => {
  return drums.drum(lane.notes("notes"), { drum: "hats", tune: 3.6, decay: 0.74, punch: 0.22 });
});
