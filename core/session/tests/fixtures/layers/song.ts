// The root module: a pad and a drum layer, mixed. One game value, `danger` (GAME-1), moves both: it
// opens the pad's filter and brings the drums in. A game sets it while the song plays.

import { song } from "@m2/core";
import { mixer } from "std/mix";
import drums from "./tracks/drums";
import pad from "./tracks/pad";

export default song(() => mixer({ pad: pad.out, drums: drums.out }));
