import { track } from "@m2/core";
import { eq } from "@m2/mixing";
import { steelGuitar } from "@m2/guitars/instruments";

// The steel-string acoustic, fingerpicked: the hook in the intro, the breakdown and the tag, verse 1's
// picking. A small dip at 1.8 kHz leaves room for the piano's melody.
export default track("gtr", { name: "Acoustic (picked)" }, ({ lane }) =>
  eq(steelGuitar(lane.notes("notes")), { on1: true, shape1: "low cut", freq1: 130, gain2: 0, freq3: 230, gain3: -4, q3: 1, freq5: 1800, gain5: -2, q5: 1, freq7: 9000, gain7: 3 }));
