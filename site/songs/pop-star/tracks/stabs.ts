import { hz, track } from "@m2/core";
import { bitcrush, clip } from "@m2/effects";
import { synth } from "@m2/synths";
import { highpass } from "std/filter";

// The abrasive stabs: five detuned saws and pulses, driven, a filter that snaps shut, then a third
// of it bitcrushed and the peaks clipped. The cutoff lane opens it through the pre-chorus.
export default track("stabs", { name: "Stabs" }, ({ lane }) => {
  const raw = synth.custom(lane.notes("notes"), {
    saw: 1,
    square: 0.6,
    width: 0.3,
    unison: 5,
    detune: 0.35,
    spread: 0.8,
    cutoff: lane.control("cutoff", "hz", 2400),
    resonance: 0.3,
    keytrack: 0.3,
    filterEnv: 2.5,
    filterDecay: 0.12,
    attack: 0.001,
    decay: 0.22,
    sustain: 0.15,
    release: 0.09,
    drive: 10,
    voices: 8,
  });
  return clip(highpass(bitcrush(raw, { bits: 10, rate: 16000, mix: 0.35 }), hz(220)), { gain: 2, ceiling: -6 });
});
