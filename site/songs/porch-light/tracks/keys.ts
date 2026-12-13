import { track } from "@m2/core";
import { widen } from "@m2/effects";
import { eq } from "@m2/mixing";
import { grandPiano } from "@m2/grand-piano/instruments";

// Soft piano chords: the left hand, under the verses and choruses, and alone with the guitar in the
// breakdown. Narrowed like the melody, so it holds up in mono.
export default track("keys", { name: "Piano (chords)" }, ({ lane }) =>
  widen(
    eq(grandPiano(lane.notes("notes")), { on1: true, shape1: "low cut", freq1: 140, gain2: 0, freq3: 260, gain3: -3, q3: 0.9, freq7: 8000, gain7: -2 }),
    { width: 0.5 },
  ));
