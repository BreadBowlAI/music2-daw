// The root module: sampler-regions' notes, played by a pack's recorded instrument.

import { db, song } from "@m2/core";
import { master, mixer } from "std/mix";
import keys from "./tracks/keys";

export default song(() => master(mixer({ keys: { in: keys.out, db: db(-3) } })));
