import { poly, stinger } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";

// The stinger a game plays when the player loses: three takes, one clip each, a note falling from
// each. A stinger plays one, never the one it played last (GAME-14).
export default stinger("lose", { name: "Lose" }, ({ lane }) =>
  poly(lane.notes("notes"), (n) => vca(osc.tri(n.pitch), adsr(n.gate, { attack: 0.002, release: 0.2 }))),
);
