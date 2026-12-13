import { db, hz, track, type Audio } from "@m2/core";
import { drive } from "@m2/effects";
import { synth } from "@m2/synths";
import { gain } from "std/dsp";
import { bandpass, highpass, lowpass } from "std/filter";
import { compress } from "std/fx";
import { sum } from "std/math";

// The singer: there is no voice here, so a synth sings the topline. A buzzy saw and pulse, one
// note at a time (sliding where notes overlap, with a vibrato that grows on long notes), through a
// mouth: three resonant bands at a voice's formants. The f1 and f2 lanes move the first two per
// syllable, so each note says a vowel (ah, eh, ee, oh, oo) and opens into it like a consonant.
// The breath lane puffs noise in on the h's and s's. The low and high lanes squeeze it into a
// phone in the intro.
export default track("voice", { name: "Voice" }, ({ lane }) => {
  const f1 = lane.control("f1", "hz", 700);
  const f2 = lane.control("f2", "hz", 1500);
  const low = lane.control("low", "hz", 140);
  const high = lane.control("high", "hz", 16000);
  const mouth = (x: Audio): Audio =>
    sum(
      bandpass(x, f1, 3.5),
      gain(bandpass(x, f2, 5), db(-3)),
      gain(bandpass(x, hz(2950), 6), db(-9)),
      gain(lowpass(x, hz(700)), db(-12)),
    );
  const phone = (x: Audio): Audio => lowpass(highpass(x, low), high);
  const lead = synth.custom(lane.notes("notes"), {
    saw: 1,
    square: 0.4,
    noise: lane.control("breath", "unit01", 0),
    width: 0.38,
    unison: 2,
    detune: 0.05,
    spread: 0.1,
    cutoff: 9000,
    resonance: 0,
    keytrack: 0,
    attack: 0.006,
    decay: 0.25,
    sustain: 0.85,
    release: 0.07,
    vibrato: 0.22,
    drive: 3,
    glide: 0.05,
    velSens: 0.35,
    voices: 1,
  });
  const sung = phone(compress(drive(mouth(highpass(lead, hz(110))), 5), { threshold: db(-22), ratio: 4, attack: 0.003, release: 0.08, makeup: db(6) }));
  return sung;
});
