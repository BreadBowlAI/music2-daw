import music2 from "@music2/web/vite";
import { defineConfig } from "vite";

// music2() lets the game import a song's folder with ?music2: it builds the song's web bundle
// with m2 and gives its address. In `vite` it builds again when you save a change to a song.
// base "./": the built game asks for its files beside its page, so it works from any folder, as a
// GitHub Pages project site (https://<user>.github.io/<repo>/) serves it, and on itch.io.
export default defineConfig({ base: "./", plugins: [music2()] });
