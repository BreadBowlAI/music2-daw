import { bus } from "@m2/core";
import { reverb, widen } from "@m2/effects";
import { highpass } from "std/filter";

export default bus("hall", { name: "Empty station" }, ({ input }) => {
  return widen(reverb(highpass(input, { cutoff: 320 }), { mix: 1, size: 0.85, damping: 0.4 }), { width: 1.36 });
});
