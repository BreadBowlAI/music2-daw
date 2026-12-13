// Club: a club-pop sketch in F minor at 130 BPM, brat-era Charli XCX meets Slayyyter.
// intro (bars 1-4) - verse (5-12) - pre-chorus (13-16, a stop at its end) - chorus (17-24) - the
// last hit (25), ringing out.
//
// The kick is king: its env ducks the 808, the bounce bass and the synths, so the low end slams
// instead of fighting. The synths share a group whose width opens in the chorus.

import { db, hz, ms, song } from "@m2/core";
import { clip } from "@m2/effects";
import { highpass } from "std/filter";
import { compress, duck, eq3 } from "std/fx";
import { master, mixer } from "std/mix";
import bounce from "./tracks/bounce";
import clap from "./tracks/clap";
import drums from "./tracks/drums";
import echo from "./tracks/echo";
import gang from "./tracks/gang";
import hats from "./tracks/hats";
import kick from "./tracks/kick";
import perc from "./tracks/perc";
import room from "./tracks/room";
import shine from "./tracks/shine";
import stabs from "./tracks/stabs";
import sub from "./tracks/sub";
import synths from "./tracks/synths";
import voice from "./tracks/voice";

export default song(() => {
  const mix = mixer({
    kick: { in: kick.out, db: db(-2.5), to: "drums" },
    clap: { in: clap.out, db: db(-1), to: "drums", sends: { room: db(-14) } },
    hats: { in: hats.out, db: db(7), pan: 0.15, to: "drums" },
    perc: { in: perc.out, db: db(4), to: "drums", sends: { room: db(-16) } },
    drums: { in: drums.out, db: db(0) },
    sub: { in: duck(sub.out, kick.env, { depth: db(-9) }), db: db(-2.5) },
    bounce: { in: duck(bounce.out, kick.env, { depth: db(-10) }), db: db(3) },
    stabs: { in: duck(stabs.out, kick.env, { depth: db(-7) }), db: db(5), to: "synths", sends: { room: db(-18) } },
    shine: { in: duck(shine.out, kick.env, { depth: db(-4) }), db: db(5), to: "synths", sends: { echo: db(-16) } },
    gang: { in: gang.out, db: db(-7), to: "synths", sends: { room: db(-10) } },
    synths: { in: synths.out, db: db(0) },
    voice: { in: voice.out, db: db(1.5), sends: { echo: db(-14), room: db(-16) } },
    room: { in: room.out, db: db(0) },
    echo: { in: echo.out, db: db(0) },
  });
  // The mix bus: glue, the lows under 30 Hz cut, air on top and a dip in the mud, then a clipper
  // shaves the peaks before the master's limiter (ceiling -2 dB, so the true peak stays under -1).
  const glued = compress(mix, { threshold: db(-16), ratio: 2, attack: ms(20), release: ms(150) });
  const tone = eq3(highpass(glued, hz(30)), { low: 0, mid: -1.5, midFreq: hz(320), high: 2.5, highFreq: hz(9000) });
  return master(clip(tone, { gain: 5.5, ceiling: -2 }), { db: db(0), ceiling: db(-2) });
});
