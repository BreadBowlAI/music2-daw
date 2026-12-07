// The game's music. It has two parts, each a marker in layout.json: explore (bars 1 to 4) and
// fight (bars 5 to 8). The game moves between them with audio.music.to("fight"). The game value
// "danger" brings the drums in (tracks/drums.ts), and "win" is a stinger the game plays over the
// music (tracks/win.ts).

import { db, song } from "@m2/core";
import { master, mixer } from "std/mix";
import bass from "./tracks/bass";
import drums from "./tracks/drums";
import pad from "./tracks/pad";
import win from "./tracks/win";

export default song(() =>
  master(
    mixer({
      pad: { in: pad.out, db: db(-10) },
      bass: { in: bass.out, db: db(-8) },
      drums: drums.out,
      win: { in: win.out, db: db(-4) },
    }),
  ),
);
