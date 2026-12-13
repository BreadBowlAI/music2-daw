import { db, hz, track } from "@m2/core";
import { gain } from "std/dsp";
import { highpass } from "std/filter";
import { cellosSustain } from "@m2/strings/instruments";

// Cellos: under the choruses, a tenor line answering the melody in verse 2, a swell into chorus 2;
// shaped by the "swell" lane.
export default track("cello", { name: "Cellos" }, ({ lane }) =>
  gain(highpass(cellosSustain(lane.notes("notes")), hz(90)), lane.control("swell", "db", db(-6))));
