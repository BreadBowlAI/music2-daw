import { bus, hz, secs } from "@m2/core";
import { delay, reverb } from "@m2/effects";
import { highpass, lowpass } from "std/filter";

// One shared room: 20 ms of pre-delay, low end and top cut, so it adds air and no mud.
export default bus("verb", { name: "Room" }, ({ input }) =>
  lowpass(reverb(delay(highpass(input, hz(280)), { time: secs(0.02), feedback: 0, mix: 1 }), { size: 0.5, damping: 0.6, mix: 1 }), hz(7500)));
