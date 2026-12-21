import { track, hz } from "@m2/core";
import { fm } from "@m2/synths";
import { delay } from "@m2/effects";

export default track("rim", { name: "Turnstile" }, ({ lane }) => {
  const hit = fm.metal(lane.notes("notes"), { tone: 0.43, feedback: 0.46, drop: 20, decay: 0.16 });
  return delay(hit, { time: 0.1704545, feedback: 0.19, mix: 0.21 });
});
