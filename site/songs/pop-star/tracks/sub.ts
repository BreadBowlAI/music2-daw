import { hz, track } from "@m2/core";
import { clip, drive } from "@m2/effects";
import { synth } from "@m2/synths";
import { lowpass } from "std/filter";

// The 808: a sine that drops into each note and slides between overlapping ones, driven into
// distortion so it growls on a phone, then clipped flat. Mono, locked to the kick.
export default track("sub", { name: "808" }, ({ lane }) =>
  clip(
    lowpass(drive(synth.sub(lane.notes("notes"), { drop: 5, drive: 24, glide: 0.09, decay: 2.2, release: 0.07, velSens: 0.5 }), 9), hz(3200)),
    { gain: 3, ceiling: -3 },
  ),
);
