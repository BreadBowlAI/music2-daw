import { track, hz } from "@m2/core";
import { widen } from "@m2/effects";
import { highpass } from "std/filter";

export default track("choir", { name: "Reflections" }, ({ lane }) => {
  return widen(highpass(lane.audio("clips"), { cutoff: 187 }), { width: 1.25 });
});
