import { track, hz } from "@m2/core";
import { highpass } from "std/filter";

export default track("rails", { name: "Windows" }, ({ lane }) => {
  return highpass(lane.audio("clips"), { cutoff: 215 });
});
