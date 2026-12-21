import { track, hz } from "@m2/core";
import { drums } from "@m2/drums";
import { gain } from "std/dsp";

export default track("open", { name: "Air brake" }, ({ lane }) => {
  return gain(drums.drum(lane.notes("notes"), { drum: "open hat", tune: -1, decay: 0.62 }), 0);
});
