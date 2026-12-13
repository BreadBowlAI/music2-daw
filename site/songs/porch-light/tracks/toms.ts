import { hz, track } from "@m2/core";
import { highpass } from "std/filter";
import { toms } from "@m2/acoustic-drums/instruments";

export default track("toms", { name: "Toms" }, ({ lane }) => highpass(toms(lane.notes("notes")), hz(60)));
