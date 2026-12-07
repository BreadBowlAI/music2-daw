import { hz, poly, track } from "@m2/core";
import { adsr, noise, osc, svf, vca } from "std/dsp";
import { add, mtof, range, scale, sum } from "std/math";

// A punch landing, in four layers, each noise or a tone with its own envelope:
// - the smack: a burst of noise through a wide bandpass near 1.8 kHz, gone in 70 ms: skin on skin;
// - the body: quieter noise around 1.5 kHz that dies away over half a second: the flesh;
// - the thud: a sine falling an octave onto its note: the weight behind it;
// - the click: 10 ms of bright noise: the very first touch.
// The note sets the thud's pitch and moves the smack's band with it. Its three clips are three
// takes on three notes, so a fight never sounds like one sample played again and again.
export default track("hit", { name: "Hit" }, ({ lane }) =>
  poly(
    lane.notes("notes"),
    (n) => {
      // Sustain 0 and a release as long as the decay: each layer plays out the same however long its note.
      const env = (decay: number) => adsr(n.gate, { attack: 0.001, decay, sustain: 0, release: decay });
      const smack = vca(svf.bandpass(noise(11), mtof(add(n.pitch, 45)), 1), env(0.07));
      const body = vca(svf.bandpass(noise(12), hz(1500), 1), env(0.6));
      const thud = vca(osc.sine(add(n.pitch, range(env(0.05), 0, 12))), env(0.15));
      const click = vca(svf.highpass(noise(5), hz(6000)), env(0.01));
      return sum(smack, scale(body, 0.3), scale(thud, 0.035), scale(click, 0.05));
    },
    { voices: 3 },
  ),
);
