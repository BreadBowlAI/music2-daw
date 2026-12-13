import { track } from "@m2/core";
import { eq } from "@m2/mixing";
import { steelGuitar } from "@m2/guitars/instruments";

// The same steel-string, strummed in the choruses and lightly in verse 2: panned left. Its body
// (250 Hz) is cut deeper, out of the bass's way.
export default track("strum", { name: "Acoustic (strum)" }, ({ lane }) =>
  eq(steelGuitar(lane.notes("notes")), { on1: true, shape1: "low cut", freq1: 165, gain2: 0, freq3: 240, gain3: -7.5, q3: 0.9, freq7: 8000, gain7: 3.5 }));
