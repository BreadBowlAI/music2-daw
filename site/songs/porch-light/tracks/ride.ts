import { hz, track } from "@m2/core";
import { highpass } from "std/filter";
import { cymbals } from "@m2/acoustic-drums/instruments";

// The ride (51), verse 2's timekeeper, on a channel of its own so it can sit louder than the crashes.
export default track("ride", { name: "Ride" }, ({ lane }) => highpass(cymbals(lane.notes("notes")), hz(300)));
