import { hz, secs, track } from "@m2/core";
import { synth } from "@m2/synths";

// Game over: "wah, wah, wah, waaah". Four notes stepping down a semitone at a time on @m2/synths'
// Lead, a brassy saw whose filter opens at each note (the "wah"); the last is held, and the Lead's
// vibrato fades in on it, as a sad trombone's does.
export default track("lose", { name: "Lose" }, ({ lane }) =>
  synth.lead(lane.notes("notes"), { shape: "saw", cutoff: hz(1400), resonance: 0.35, vibrato: 0.4, attack: secs(0.03), release: secs(0.3) }),
);
