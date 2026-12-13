import { hz, track } from "@m2/core";
import { drums } from "@m2/drums";
import { clip } from "@m2/effects";
import { highpass } from "std/filter";
import { sum } from "std/math";

// The backbeat: a fat, driven clap on 2 and 4, and in the chorus a snare under it for crack.
// The rolls into the chorus are on the clap lane too.
export default track("clap", { name: "Clap" }, ({ lane }) => {
  const clap = drums.drum(lane.notes("clap"), { drum: "clap", decay: 1.1, punch: 0.4, drive: 6, voices: 4 });
  const snare = drums.drum(lane.notes("snare"), { drum: "snare 2", tune: 1, decay: 0.9, punch: 0.5, drive: 8, voices: 2 });
  return clip(highpass(sum(clap, snare), hz(160)), { gain: 3, ceiling: -4 });
});
