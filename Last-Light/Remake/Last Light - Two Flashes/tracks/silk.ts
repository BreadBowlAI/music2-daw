import { track, hz } from "@m2/core";
import { synth } from "@m2/synths";
import { highpass } from "std/filter";
import { chorus, delay } from "@m2/effects";

export default track("silk", { name: "Window strings" }, ({ lane }) => {
  const pad = synth.strings(lane.notes("notes"), {
    attack: 0.27, release: 0.85, cutoff: lane.control("air", "hz", hz(2100)), velSens: 0.9, ensemble: 0.84
  });
  return highpass(pad, { cutoff: 196 });
});
