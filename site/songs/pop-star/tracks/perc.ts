import { hz, track } from "@m2/core";
import { drums } from "@m2/drums";
import { highpass } from "std/filter";
import { pan } from "std/dsp";
import { sum } from "std/math";

// Ear candy: a rim in the second half of the verse, a cowbell in the last chorus (Y2K), panned
// apart, and a crash on the big downbeats.
export default track("perc", { name: "Perc" }, ({ lane }) => {
  const rim = pan(drums.drum(lane.notes("rim"), { drum: "rim", voices: 2 }), -0.35);
  const bell = pan(drums.drum(lane.notes("cowbell"), { drum: "cowbell", decay: 0.6, voices: 2 }), 0.4);
  const crash = drums.drum(lane.notes("crash"), { drum: "cymbal", decay: 0.8, voices: 2 });
  return highpass(sum(rim, bell, crash), hz(300));
});
