import { hz, track } from "@m2/core";
import { drive } from "@m2/effects";
import { synth } from "@m2/synths";
import { highpass } from "std/filter";

// The electroclash bass of the chorus: octave eighths on a square whose filter bites on every
// note. Its lows are cut, so the 808 keeps the sub to itself: this is the bounce above it.
export default track("bounce", { name: "Bounce bass" }, ({ lane }) =>
  highpass(
    drive(
      synth.bass(lane.notes("notes"), { shape: "square", cutoff: 380, resonance: 0.35, bite: 3.6, biteDecay: 0.11, glide: 0.02, decay: 0.2, sustain: 0.35, release: 0.05, velSens: 0.6 }),
      7,
    ),
    hz(120),
  ),
);
