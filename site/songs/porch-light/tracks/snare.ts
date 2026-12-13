import { db, hz, track } from "@m2/core";
import { highpass } from "std/filter";
import { clip } from "@m2/effects";
import { snare } from "@m2/acoustic-drums/instruments";

// Snare and side stick (37, 38): the hardest hits' first spike clipped a little, so the mix can be loud.
export default track("snare", { name: "Snare" }, ({ lane }) => clip(highpass(snare(lane.notes("notes")), hz(70)), { ceiling: db(-6) }));
