import { track, hz } from "@m2/core";

export default track("chrome", { name: "Mercury" }, ({ lane }) => {
  return lane.audio("clips");
});
