import { track, hz } from "@m2/core";
import { wavetable } from "@m2/wavetable";
import { drive } from "@m2/effects";
import { highpass } from "std/filter";

export default track("wire", { name: "Rubber wire" }, ({ lane }) => {
  const bite = wavetable(lane.notes("notes"), {
    tableA: "vowels", positionA: 0.31, tableB: "digital", positionB: 0.74, levelB: 0.33, pitchB: 12,
    lfoRate: 1.1, lfoPosition: 0.27, cutoff: 435, filterEnv: 3.6, filterDecay: 0.155, q: 2.3,
    voices: 1, attack: 0.002, decay: 0.19, sustain: 0.23, release: 0.036, glide: 0.071
  });
  return highpass(drive(bite, { amount: 7 }), { cutoff: 146 });
});
