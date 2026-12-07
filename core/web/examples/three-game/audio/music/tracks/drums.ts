import { track, value } from "@m2/core";
import { drums } from "@m2/drums";
import { vca } from "std/dsp";
import { scale, sum } from "std/math";

// A kick and hats: the layer that the game's danger brings in. "danger" is a game value, a number
// from 0 to 1 that the game sets: audio.music.set("danger", 0.8, { over: 0.25 }). The drums' level
// is danger times danger: silent at 0, a quarter (-12 dB) at 0.5, full at 1.
export default track("drums", { name: "Drums" }, ({ lane }) => {
  const danger = value("danger", 0, { range: [0, 1] });
  const kick = drums.drum(lane.notes("kick"));
  const hats = drums.drum(lane.notes("hats"), { drum: "hats" });
  return vca(sum(kick, hats), scale(danger, danger));
});
