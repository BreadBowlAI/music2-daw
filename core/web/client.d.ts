// In short: the type of a music2 song imported by a game built with Vite (WEB-36). Add
// `"@music2/web/client"` to `tsconfig.json`'s `types`, or write
// `/// <reference types="@music2/web/client" />` in a `.d.ts` file of the game.

/**
 * A song's folder imported with `?music2` at its end, through the Vite plugin
 * (`@music2/web/vite`): `import music from "../audio/music?music2"`. For TypeScript to know it,
 * add `"@music2/web/client"` to `types` in `tsconfig.json`'s `compilerOptions`, beside what is
 * there.
 */
declare module "*?music2" {
  /** The URL of the song's web bundle, a folder: give it to open() or gameAudio(). */
  const url: string;
  export default url;
}
