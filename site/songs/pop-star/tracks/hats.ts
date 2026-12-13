import { hz, track } from "@m2/core";
import { drums } from "@m2/drums";
import { highpass } from "std/filter";
import { sum } from "std/math";

// Sixteenth closed hats with accents, and in the chorus an open hat on every offbeat, which the
// next closed hat chokes (the disco hat).
export default track("hats", { name: "Hats" }, ({ lane }) => {
  const closed = lane.notes("hats");
  const shut = drums.drum(closed, { drum: "hats", decay: 0.9, voices: 4 });
  const open = drums.drum(lane.notes("open"), closed, { drum: "open hat", decay: 0.7, voices: 2 });
  return highpass(sum(shut, open), hz(450));
});
