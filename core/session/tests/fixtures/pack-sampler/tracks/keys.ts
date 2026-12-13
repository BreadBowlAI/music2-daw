import { track } from "@m2/core";
import { keys } from "@test/recorded/instruments";

// `@test/recorded`'s Recorded keys (../packs/recorded, made by ../make-pack-sampler.py): the made-up
// instrument of sampler-regions, its five recordings the pack's own files, three of them FLAC. Two
// takes of a soft note in turn (a WAV and a FLAC), a loud note, the click of a key let go, and a
// held tone that loops while the key is down. A web page reads them from the bundle (WEB-54).
export default track("keys", { name: "Keys" }, ({ lane }) => keys(lane.notes("notes")));
