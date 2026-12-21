import { bus } from "@m2/core";
import { delay } from "@m2/effects";
import { highpass, lowpass } from "std/filter";

export default bus("echo", { name: "Return" }, ({ input }) => {
  return delay(lowpass(highpass(input, { cutoff: 375 }), { cutoff: 3500 }), { time: 0.340909, feedback: 0.38, mix: 1 });
});
