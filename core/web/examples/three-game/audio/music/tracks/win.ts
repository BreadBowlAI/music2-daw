import { stinger } from "@m2/core";
import { synth } from "@m2/synths";

// A stinger: four notes up, which the game plays over the music with audio.music.stinger("win").
// It is declared with stinger(), not track(), so its clip never plays where it sits.
export default stinger("win", { name: "Win" }, ({ lane }) => synth.pluck(lane.notes("notes")));
