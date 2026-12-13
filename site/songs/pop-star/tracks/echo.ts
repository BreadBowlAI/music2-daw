import { bus, hz, secs } from "@m2/core";
import { delay } from "@m2/effects";
import { highpass, lowpass } from "std/filter";

// Echoes a dotted eighth apart (0.346 s at 130 BPM), filtered so they sit behind the voice.
export default bus("echo", { name: "Echo" }, ({ input }) =>
  lowpass(highpass(delay(input, { time: secs(0.3462), feedback: 0.3, mix: 1 }), hz(450)), hz(5000)),
);
