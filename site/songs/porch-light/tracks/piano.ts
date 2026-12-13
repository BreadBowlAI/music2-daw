import { track } from "@m2/core";
import { widen } from "@m2/effects";
import { eq } from "@m2/mixing";
import { grandPiano } from "@m2/grand-piano/instruments";

// The melody: the grand piano's right hand. Its two spaced microphones barely agree (a phone's mono
// speaker would hear it thin), so it is narrowed toward the middle, as an engineer pans a piano's pair in.
export default track("piano", { name: "Piano (melody)" }, ({ lane }) =>
  widen(
    eq(grandPiano(lane.notes("notes")), { on1: true, shape1: "low cut", freq1: 150, gain2: 0, freq3: 380, gain3: -2, q3: 1, freq5: 3000, gain5: 2.5, freq7: 9000, gain7: 2 }),
    { width: 0.35 },
  ));
