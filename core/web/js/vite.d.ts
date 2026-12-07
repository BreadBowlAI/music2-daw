// In short: the types of @music2/web/vite (vite.mjs), written by hand (WEB-33): the Vite plugin
// that turns a song's folder, imported with ?music2, into the URL of its web bundle. For the
// import's own type, add @music2/web/client to tsconfig.json's "types".

import type { Plugin } from "vite";

export interface Music2Options {
  /** The path of an m2 to run, in place of the one @music2/web installs for this computer. */
  m2?: string;
}

/**
 * The plugin: `plugins: [music2()]` in vite.config. Then `import url from "../audio/music?music2"`
 * gives the URL of that song's web bundle, for `open(url)` or `gameAudio({ music: url })`. The dev
 * server exports the song again and reloads the page when it changes, and shows m2's words when it
 * doesn't build; `vite build` puts its files under assets/<name>-<hash>/.
 */
export function music2(options?: Music2Options): Plugin;
export default music2;
