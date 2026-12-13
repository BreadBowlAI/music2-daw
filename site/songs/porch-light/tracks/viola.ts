import { db, hz, track } from "@m2/core";
import { gain } from "std/dsp";
import { highpass } from "std/filter";
import { violasSustain } from "@m2/strings/instruments";

// Violas under both choruses (and the sus4 resolving in bar 30), swelling with the "swell" lane.
export default track("viola", { name: "Violas" }, ({ lane }) =>
  gain(highpass(violasSustain(lane.notes("notes")), hz(160)), lane.control("swell", "db", db(-6))));
