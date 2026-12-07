// The game's sound bank. Each track is one sound effect, named by its key ("jump"), which the game
// plays with audio.play("jump"). Each clip on a track is one take: play() picks one, never the
// one it played last. Each sound's level is set here, in the mixer.

import { db, song } from "@m2/core";
import { mixer } from "std/mix";
import coin from "./tracks/coin";
import explosion from "./tracks/explosion";
import hit from "./tracks/hit";
import jump from "./tracks/jump";

export default song(() =>
  mixer({
    jump: { in: jump.out, db: db(-6) },
    coin: { in: coin.out, db: db(-4) },
    hit: hit.out,
    explosion: explosion.out,
  }),
);
