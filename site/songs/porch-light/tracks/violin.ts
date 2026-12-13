import { db, hz, track } from "@m2/core";
import { gain } from "std/dsp";
import { widen } from "@m2/effects";
import { highpass } from "std/filter";
import { violinsSustain } from "@m2/strings/instruments";

// Violins, the last chorus only: the violas' line an octave up, swelling with the "swell" lane. The
// recording's two sides cancel in mono, so it is narrowed.
export default track("violin", { name: "Violins" }, ({ lane }) =>
  widen(gain(highpass(violinsSustain(lane.notes("notes")), hz(250)), lane.control("swell", "db", db(-6))), { width: 0.4 }));
