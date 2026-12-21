import { track, hz } from "@m2/core";
import { fm } from "@m2/synths";
import { delay, chorus } from "@m2/effects";

export default track("blink", { name: "Two flashes" }, ({ lane }) => {
  const bulb = fm.bell(lane.notes("notes"), { tone: 0.45, decay: 1.6, release: 0.38, velSens: 0.84 });
  return chorus(delay(bulb, { time: 0.340909, feedback: 0.32, mix: 0.24 }), { rate: 0.65, depth: 0.41, mix: 0.36 });
});
