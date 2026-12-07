// The root module: music in three parts (the markers explore, fight and boss, in layout.json) and a
// stinger, `win`, that a game plays over it (GAME-10 to GAME-15). At 70 BPM a beat is 41,142.86
// frames, so beat and bar lines fall inside the engine's blocks of 128 frames. A second stinger,
// `lose`, has three takes.

import { song } from "@m2/core";
import { mixer } from "std/mix";
import beat from "./tracks/beat";
import lose from "./tracks/lose";
import pad from "./tracks/pad";
import win from "./tracks/win";

export default song(() => mixer({ beat: beat.out, pad: pad.out, win: win.out, lose: lose.out }));
