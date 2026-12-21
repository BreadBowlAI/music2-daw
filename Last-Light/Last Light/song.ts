// Last Light · 132 BPM in F sharp minor. A train ride and a reply in two flashes.
import { db, song } from "@m2/core";
import { duck, compress } from "std/fx";
import { master, mixer } from "std/mix";
import signal from "./tracks/signal";
import choir from "./tracks/choir";
import ghost from "./tracks/ghost";
import kick from "./tracks/kick";
import snap from "./tracks/snap";
import hats from "./tracks/hats";
import open from "./tracks/open";
import rim from "./tracks/rim";
import platform from "./tracks/platform";
import rails from "./tracks/rails";
import bass from "./tracks/bass";
import wire from "./tracks/wire";
import keys from "./tracks/keys";
import glow from "./tracks/glow";
import blink from "./tracks/blink";
import flare from "./tracks/flare";
import hall from "./tracks/hall";
import echo from "./tracks/echo";

export default song(() =>
  master(
    compress(mixer({
      signal: { in: signal.out, db: db(-7.6), sends: { hall: db(-15), echo: db(-15) } },
      choir: { in: choir.out, db: db(-20.6), sends: { hall: db(-13) } },
      ghost: { in: ghost.out, db: db(-10), pan: 0.1, sends: { hall: db(-13) } },
      kick: { in: kick.out, db: db(-3) },
      snap: { in: snap.out, db: db(-5), sends: { hall: db(-18) } },
      hats: { in: hats.out, db: db(1), pan: 0.24 },
      open: { in: open.out, db: db(-2), pan: -0.35, sends: { hall: db(-18) } },
      rim: { in: rim.out, db: db(-2), pan: -0.26, sends: { hall: db(-13) } },
      platform: { in: platform.out, db: db(-11.8), sends: { hall: db(-17) } },
      rails: { in: rails.out, db: db(-14), sends: { hall: db(-14) } },
      bass: { in: duck(bass.out, kick.env, { depth: db(-11) }), db: db(-4.6) },
      wire: { in: duck(wire.out, kick.env, { depth: db(-6) }), db: db(-9), pan: 0.07, sends: { hall: db(-18) } },
      keys: { in: keys.out, db: db(-4), pan: -0.12, sends: { hall: db(-12) } },
      glow: { in: duck(glow.out, kick.env, { depth: db(-4) }), db: db(-2.3), sends: { hall: db(-16) } },
      blink: { in: blink.out, db: db(3), pan: 0.19, sends: { hall: db(-11) } },
      flare: { in: duck(flare.out, kick.env, { depth: db(-4) }), db: db(4.8), pan: -0.12, sends: { hall: db(-13) } },
      hall: { in: hall.out, db: db(-3) },
      echo: { in: echo.out, db: db(-1), pan: -0.22, sends: { hall: db(-12) } },
    }), { threshold: -11, ratio: 2.1, attack: 0.019, release: 0.125, makeup: 1 }),
    { db: 2.2, ceiling: -1.85 },
  ),
);
