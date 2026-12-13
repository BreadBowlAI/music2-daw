import { track } from "@m2/core";
import { long } from "@test/recorded/instruments";

// `@test/recorded`'s Long keys (../packs/recorded, made by ../make-pack-sampler.py): three long
// tones, gated, with a release of 0.3 s. The notes are short but for one held high note, which
// loops: a web bundle keeps the first part of the WAV and of the looped FLAC, and leaves out the
// top keys' FLAC, which no note plays (WEB-55).
export default track("keys", { name: "Keys" }, ({ lane }) => long(lane.notes("notes")));
