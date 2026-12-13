import { db, hz, track } from "@m2/core";
import { clip } from "@m2/effects";
import { synth } from "@m2/synths";
import { gain } from "std/dsp";
import { bandpass, highpass } from "std/filter";
import { sum } from "std/math";

// The crowd: a gang shouting "hey!", a chord of detuned saws through an "eh" mouth (formants at
// 620 and 2050 Hz), wide. Only in the chorus.
export default track("gang", { name: "Gang hey" }, ({ lane }) => {
  const crowd = synth.custom(lane.notes("notes"), {
    saw: 1,
    square: 0.3,
    unison: 4,
    detune: 0.3,
    spread: 1,
    cutoff: 8000,
    attack: 0.004,
    decay: 0.18,
    sustain: 0.4,
    release: 0.12,
    drive: 4,
    voices: 6,
  });
  const mouth = sum(bandpass(crowd, hz(620), 3), gain(bandpass(crowd, hz(2050), 4), db(-3)), gain(bandpass(crowd, hz(2950), 5), db(-9)));
  return clip(highpass(mouth, hz(250)), { gain: 6, ceiling: -8 });
});
