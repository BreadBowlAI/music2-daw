import { track, hz } from "@m2/core";
import { eq, deesser } from "@m2/mixing";
import { compress } from "std/fx";

export default track("signal", { name: "Last light" }, ({ lane }) => {
  const clean = eq(lane.audio("clips"), {
    on1: true, freq1: 136,
    on3: true, shape3: "bell", freq3: 780, gain3: -3.8, q3: 0.88,
    on5: true, shape5: "bell", freq5: 2800, gain5: 0.7, q5: 1.2
  });
  return compress(deesser(clean, { freq: 6900, threshold: -26, amount: 6 }), { threshold: -21, ratio: 2.7, attack: 0.003, release: 0.069, makeup: 3 });
});
