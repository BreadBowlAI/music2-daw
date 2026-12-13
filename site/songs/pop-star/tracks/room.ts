import { bus, hz } from "@m2/core";
import { reverb } from "@m2/effects";
import { highpass, lowpass } from "std/filter";

// One short, bright room for the clap and the voice: all wet, its lows and fizz cut, no wash.
export default bus("room", { name: "Room" }, ({ input }) =>
  lowpass(highpass(reverb(input, { size: 0.32, damping: 0.55, mix: 1 }), hz(380)), hz(7500)),
);
