import { track, hz } from "@m2/core";

export default track("platform", { name: "Door and spring" }, ({ lane }) => {
  return lane.audio("clips");
});
