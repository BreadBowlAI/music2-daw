// In short: the type of a music2 song imported by a game built with Vite (WEB-36). Add
// "@music2/web/client" to tsconfig.json's "types", or write
// /// <reference types="@music2/web/client" /> in a .d.ts file of the game.

declare module "*?music2" {
  /** The URL of the song's web bundle, a folder: give it to open() or gameAudio(). */
  const url: string;
  export default url;
}
