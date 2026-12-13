import { track } from "@m2/core";
import { eq } from "@m2/mixing";
import { twelveStringGuitar } from "@m2/guitars/instruments";

// A 12-string in the choruses (and its arpeggios in verse 2), panned right, opposite the strum.
export default track("twelve", { name: "12-string" }, ({ lane }) =>
  eq(twelveStringGuitar(lane.notes("notes")), { on1: true, shape1: "low cut", freq1: 170, gain2: 0, freq3: 260, gain3: -6.5, q3: 0.9, freq7: 9000, gain7: 3 }));
