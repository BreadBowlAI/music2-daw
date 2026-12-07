import { hz, track } from "@m2/core";
import { synth } from "@m2/synths";

// A bright pluck, two notes up: the classic coin. It has two clips, so two takes.
export default track("coin", { name: "Coin" }, ({ lane }) => synth.pluck(lane.notes("notes"), { brightness: hz(8000) }));
