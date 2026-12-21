import { track, hz } from "@m2/core";
import { epiano } from "@m2/keys";
import { chorus } from "@m2/effects";
import { highpass } from "std/filter";

export default track("keys", { name: "Apartment keys" }, ({ lane }) => {
  const piano = epiano.vintage(lane.notes("notes"), { bell: 0.56, bark: 0.24, decay: 11, tone: 0.61, depth: 0.18, rate: 3.3 });
  return highpass(chorus(piano, { rate: 0.48, depth: 0.29, mix: 0.35 }), { cutoff: 85 });
});
