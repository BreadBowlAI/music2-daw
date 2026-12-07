import { poly, stinger } from "@m2/core";
import { adsr, osc, vca } from "std/dsp";

// The stinger a game plays when the player wins: three notes up, over the music. Its clip plays
// only as a stinger, never where it sits (GAME-13).
export default stinger("win", { name: "Win" }, ({ lane }) =>
  poly(lane.notes("notes"), (n) => vca(osc.sine(n.pitch), adsr(n.gate, { attack: 0.002, release: 0.2 }))),
);
