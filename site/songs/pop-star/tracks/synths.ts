import { bus, db, ms } from "@m2/core";
import { widen } from "@m2/effects";
import { follow } from "std/dsp";
import { duck } from "std/fx";
import voice from "./voice";

// The synths' group (stabs, shiny lead, gang): its width lane keeps it narrow in the verse and
// opens it in the chorus. It steps aside while the voice sings (a sidechain from the voice), so
// the stabs hit hardest in the gaps of the hook, answering it.
export default bus("synths", { name: "Synths" }, ({ lane, input }) =>
  duck(widen(input, { width: lane.control("width", "scalar", 1) }), follow(voice.out, { release: ms(120) }), { depth: db(-4) }),
);
