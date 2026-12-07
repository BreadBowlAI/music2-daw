// In short: a game's random numbers, and how a take is drawn with them (GAME-14, GAME-24): one
// generator, mulberry32, from a 32-bit seed, so a game's sound effects and stingers, and its tests,
// are the same each run with the same seed; and one rule for which take a track with several
// plays next, never the one it played last. index.mjs (a song's stingers) and game.mjs (a game's
// sound effects) both draw so.
//
//   const random = mulberry32(seed)   a number in [0, 1) each call
//   const k = take(random, n, last)   the take to play of `n`, after `last` (undefined the first
//                                     time): with two or more, one draw, the ⌊r × n⌋th the first
//                                     time, after that the ⌊r × (n − 1)⌋th, counting past `last`;
//                                     with one or none, 0, and no draw

/** mulberry32: a number in [0, 1) each call, from a 32-bit seed. */
export function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The take to play of `n`, never `last` (the one played last, undefined for none) when there are
 * two or more: one draw from `random`. */
export function take(random, n, last) {
  if (n < 2) return 0;
  if (last === undefined) return Math.floor(random() * n);
  const k = Math.floor(random() * (n - 1));
  return k >= last ? k + 1 : k;
}
