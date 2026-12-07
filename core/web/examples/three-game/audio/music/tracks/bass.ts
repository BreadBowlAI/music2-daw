import { track } from "@m2/core";
import { synth } from "@m2/synths";

// Long notes in the explore part; fast eighth notes in the fight part.
export default track("bass", { name: "Bass" }, ({ lane }) => synth.bass(lane.notes("notes")));
