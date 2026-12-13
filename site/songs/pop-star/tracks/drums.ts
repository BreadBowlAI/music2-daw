import { bus, db } from "@m2/core";
import { clip } from "@m2/effects";
import { compress } from "std/fx";

// The drums' group: glued with a quick compressor, then their peaks clipped.
export default bus("drums", { name: "Drums" }, ({ input }) =>
  clip(compress(input, { threshold: db(-14), ratio: 3, attack: 0.008, release: 0.12, makeup: db(2) }), { gain: 2, ceiling: -1.5 }),
);
