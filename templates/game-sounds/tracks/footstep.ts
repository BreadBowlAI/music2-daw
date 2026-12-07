import { track } from "@m2/core";

// Footsteps: four recorded steps, one clip each, so each is a take. A game plays one per step and
// never the same one twice in a row, so a walk doesn't sound like a machine. Recordings, as a
// synthesised step sounds fake: the note beside each in assets/ says where it came from (CC0).
export default track("footstep", { name: "Footstep" }, ({ lane }) => lane.audio("steps"));
