import { track } from "@m2/core";
import { synth } from "@m2/synths";

// Soft chords under everything: four in the explore part, four darker ones in the fight part.
export default track("pad", { name: "Pad" }, ({ lane }) => synth.pad(lane.notes("notes")));
