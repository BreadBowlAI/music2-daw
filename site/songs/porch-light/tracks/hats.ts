import { hz, track } from "@m2/core";
import { highpass } from "std/filter";
import { hiHat } from "@m2/acoustic-drums/instruments";

export default track("hats", { name: "Hi-hat" }, ({ lane }) => highpass(hiHat(lane.notes("notes")), hz(250)));
