import { hz, poly, track } from "@m2/core";
import { drive, reverb } from "@m2/effects";
import { adsr, noise, osc, svf, vca } from "std/dsp";
import { add, range, scale, sum, xrange } from "std/math";

// An explosion, in layers:
// - the blast: noise through a lowpass that starts wide open and closes over a second, so the bang
//   turns into a roar;
// - the rumble: noise under 500 Hz, dying away over three seconds: the rolling tail;
// - the boom: a sine dropping from an octave over its note to a fifth under it: the chest thump;
// - the crack: 80 ms of noise around 2.5 kHz at the start;
// then 9 dB of drive for grit, and a large reverb for the echo off hills and walls.
export default track("explosion", { name: "Explosion" }, ({ lane }) =>
  reverb(
    drive(
      poly(
        lane.notes("notes"),
        (n) => {
          const env = (decay: number) => adsr(n.gate, { attack: 0.002, decay, sustain: 0, release: decay });
          const blast = vca(svf.lowpass(noise(21), xrange(env(1.2), hz(150), hz(3000)), 0.7), env(2.2));
          const rumble = vca(svf.lowpass(noise(22), hz(500), 0.7), env(3));
          const boom = vca(osc.sine(add(n.pitch, range(env(0.8), -7, 12))), env(1.2));
          const crack = vca(svf.bandpass(noise(9), hz(2500), 0.8), env(0.08));
          return sum(blast, scale(rumble, 0.9), scale(boom, 0.28), scale(crack, 0.3));
        },
        { voices: 2 },
      ),
      9,
    ),
    { size: 0.85, damping: 0.5, mix: 0.2 },
  ),
);
