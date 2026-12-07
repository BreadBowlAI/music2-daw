import { hz, track } from "@m2/core";
import { pluck } from "@m2/synths";

// A bright pluck: two notes up, the classic coin. Its two clips are two takes.
export default track("coin", { name: "Coin" }, ({ lane }) => pluck(lane.notes("notes"), { brightness: hz(8000) }));
