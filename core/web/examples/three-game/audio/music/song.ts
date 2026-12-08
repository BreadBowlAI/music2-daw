// The game's music. It has two parts, each a marker in layout.json: explore (bars 1 to 4) and
// fight (bars 5 to 8). The game moves between them with audio.music.to("fight"). The game value
// "danger" brings the drums in (tracks/drums.ts), and "win" is a stinger the game plays over the
// music (tracks/win.ts).

import { db, hz, song, value } from "@m2/core";
import { vca } from "std/dsp";
import { lowpass } from "std/filter";
import { range, xrange } from "std/math";
import { master, mixer } from "std/mix";
import bass from "./tracks/bass";
import drums from "./tracks/drums";
import pad from "./tracks/pad";
import win from "./tracks/win";

// A function with a body, { … return …; }, so the mix can read a game value: danger, here read by
// two channels at once. As it rises, the pad opens up (its lowpass from 800 Hz to 8 kHz) and the
// bass comes up 6 dB. The drums read it too, in their own file, with the same default and range.
export default song(() => {
  const danger = value("danger", 0, { range: [0, 1] });
  return master(
    mixer({
      pad: { in: lowpass(pad.out, xrange(danger, hz(800), hz(8000))), db: db(-10) },
      bass: { in: vca(bass.out, range(danger, 0.5, 1)), db: db(-8) },
      drums: drums.out,
      win: { in: win.out, db: db(-4) },
    }),
  );
});
