import { track } from "@m2/core";
import { kick } from "@m2/acoustic-drums/instruments";

export default track("kick", { name: "Kick" }, ({ lane }) => kick(lane.notes("notes")));
