import { db, secs, track } from "@m2/core";
import { gain } from "std/dsp";
import { compress } from "std/fx";
import { eq } from "@m2/mixing";
import { bassGuitar } from "@m2/basses/instruments";

// Warm finger bass: a little less 250 Hz (room for the guitars), steadied by a compressor. Its "level"
// lane is the fader's ride: 2 dB down in the verses, where little else plays.
export default track("bass", { name: "Bass" }, ({ lane }) =>
  gain(
    compress(
      eq(bassGuitar(lane.notes("notes")), { on1: true, shape1: "low cut", freq1: 32, gain2: 0, freq3: 250, gain3: -3.5, q3: 1.2 }),
      { threshold: db(-22), ratio: 3, attack: secs(0.02), release: secs(0.15) },
    ),
    lane.control("level", "db", db(0)),
  ));
