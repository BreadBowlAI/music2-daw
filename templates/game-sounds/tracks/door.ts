import { track } from "@m2/core";

// A door opening: its handle, then the swing. A recording (CC0), as a modelled door sounds fake:
// its note in assets/ says where it came from.
export default track("door", { name: "Door" }, ({ lane }) => lane.audio("clips"));
