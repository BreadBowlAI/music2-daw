// Porch Light: warm acoustic pop in G major at 100 BPM, played by recorded instruments.
// Intro (2 bars: the hook, fingerpicked) - verse 1 (8: picking, piano melody, side stick) - chorus 1
// (8: strummed steel-string and 12-string, the melody up high, cellos and violas) - verse 2 (8: the
// 12-string's arpeggios, the ride, the cellos answering) - breakdown (4: piano and guitar alone) -
// chorus 2 (8: the fullest, violins too, the melody in octaves) - tag (the hook again, slowing) and a
// last G chord left ringing.

import { db, secs, song } from "@m2/core";
import { compress } from "std/fx";
import { master, mixer } from "std/mix";
import { eq } from "@m2/mixing";
import bass from "./tracks/bass";
import cello from "./tracks/cello";
import cymbals from "./tracks/cymbals";
import drums from "./tracks/drums";
import gtr from "./tracks/gtr";
import hats from "./tracks/hats";
import keys from "./tracks/keys";
import kick from "./tracks/kick";
import piano from "./tracks/piano";
import ride from "./tracks/ride";
import snare from "./tracks/snare";
import strum from "./tracks/strum";
import toms from "./tracks/toms";
import twelve from "./tracks/twelve";
import verb from "./tracks/verb";
import viola from "./tracks/viola";
import violin from "./tracks/violin";

export default song(() => {
  const mix = mixer({
    kick: { in: kick.out, db: db(0), to: "drums" },
    snare: { in: snare.out, db: db(-2), to: "drums", sends: { verb: db(-14) } },
    hats: { in: hats.out, db: db(7), to: "drums" },
    toms: { in: toms.out, db: db(-2), to: "drums", sends: { verb: db(-16) } },
    cymbals: { in: cymbals.out, db: db(-2), to: "drums" },
    ride: { in: ride.out, db: db(8), to: "drums" },
    drums: { in: drums.out, db: db(0), sends: { verb: db(-22) } },
    bass: { in: bass.out, db: db(-1) },
    gtr: { in: gtr.out, db: db(0), pan: -0.45, sends: { verb: db(-16) } },
    strum: { in: strum.out, db: db(-1.5), pan: -0.7, sends: { verb: db(-18) } },
    twelve: { in: twelve.out, db: db(-1.5), pan: 0.7, sends: { verb: db(-18) } },
    piano: { in: piano.out, db: db(2.5), sends: { verb: db(-13) } },
    keys: { in: keys.out, db: db(2), pan: 0.25, sends: { verb: db(-14) } },
    cello: { in: cello.out, db: db(-8), pan: 0.4, sends: { verb: db(-10) } },
    viola: { in: viola.out, db: db(-9), pan: -0.15, sends: { verb: db(-10) } },
    violin: { in: violin.out, db: db(-6), pan: -0.45, sends: { verb: db(-10) } },
    verb: { in: verb.out, db: db(0) },
  });
  // The mix bus: a little less low-mid, a little more presence and air; gentle glue; then the
  // master's limiter, its ceiling at -2 dB so the true peak stays under -1 dBTP.
  const shaped = eq(mix, { gain2: 0, freq3: 300, gain3: -1.5, q3: 0.8, freq5: 3000, gain5: 1, q5: 0.7, freq7: 9000, gain7: 2.5 });
  const glued = compress(shaped, { threshold: db(-18), ratio: 2, attack: secs(0.03), release: secs(0.25) });
  return master(glued, { db: db(7.8), ceiling: db(-2) });
});
