import { track, hz } from "@m2/core";
import { grains, delay } from "@m2/effects";
import { highpass } from "std/filter";

export default track("ghost", { name: "Broken words" }, ({ lane }) => {
  const flecks = grains(highpass(lane.audio("clips"), { cutoff: 290 }), { pitch: 12, size: 0.064, density: 22, spread: 0.18, mix: 0.24 });
  return delay(flecks, { time: 0.3409091, feedback: 0.34, mix: 0.33 });
});
