// A sound bank (GAME-21): each track is one sound effect a game plays, named by its key; each of
// its clips is one take. The mixer is for listening in the app: a take is its track's own sound.

import { db, song } from "@m2/core";
import { mixer } from "std/mix";
import coin from "./tracks/coin";
import hit from "./tracks/hit";
import jump from "./tracks/jump";

export default song(() => mixer({ jump: jump.out, coin: { in: coin.out, db: db(-6) }, hit: hit.out }));
