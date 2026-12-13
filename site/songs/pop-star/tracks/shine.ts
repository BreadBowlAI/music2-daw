import { hz, track } from "@m2/core";
import { chorus } from "@m2/effects";
import { synth } from "@m2/synths";
import { highpass, lowpass } from "std/filter";

// The shiny lead of the chorus: seven detuned saws an octave over the voice. The first time it
// only shines on the long notes (STAR, KNOW); the second time it doubles the whole hook.
export default track("shine", { name: "Shiny lead" }, ({ lane }) =>
  chorus(
    lowpass(
      highpass(
        synth.supersaw(lane.notes("notes"), { detune: 0.45, spread: 1, attack: 0.004, decay: 0.3, sustain: 0.7, release: 0.12, velSens: 0.3, voices: 4 }),
        hz(500),
      ),
      hz(9500),
    ),
    { rate: 0.6, depth: 0.35, mix: 0.3 },
  ),
);
