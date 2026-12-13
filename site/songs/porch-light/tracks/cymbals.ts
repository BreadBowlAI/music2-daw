import { hz, track } from "@m2/core";
import { highpass } from "std/filter";
import { cymbals } from "@m2/acoustic-drums/instruments";

export default track("cymbals", { name: "Cymbals" }, ({ lane }) => highpass(cymbals(lane.notes("notes")), hz(300)));
