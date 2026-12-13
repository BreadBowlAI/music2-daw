// The root module: short notes on long recordings, which a web bundle cuts (WEB-55).

import { db, song } from "@m2/core";
import { master, mixer } from "std/mix";
import keys from "./tracks/keys";

export default song(() => master(mixer({ keys: { in: keys.out, db: db(-3) } })));
