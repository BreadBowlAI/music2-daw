import { bus, db, secs } from "@m2/core";
import { compress } from "std/fx";

// The kit's group: a gentle compressor, so the drummer sits as one.
export default bus("drums", { name: "Drums" }, ({ input }) =>
  compress(input, { threshold: db(-16), ratio: 2.5, attack: secs(0.015), release: secs(0.12) }));
