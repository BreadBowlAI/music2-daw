import { ms, track } from "@m2/core";
import { drums } from "@m2/drums";
import { clip } from "@m2/effects";
import { follow } from "std/dsp";

// The kick: a 909-style kick, driven and tuned down to F, then clipped so it hits like a fist.
// Its env (how loud it is right now) ducks the 808, the bounce bass and the synths.
export default track("kick", { name: "Kick" }, ({ lane }) => {
  const hit = drums.drum(lane.notes("hits"), { drum: "kick", tune: -1.7, decay: 0.75, punch: 0.6, drive: 9, voices: 2 });
  const out = clip(hit, { gain: 5, ceiling: -2 });
  return { out, env: follow(hit, { attack: ms(1), release: ms(110) }) };
});
