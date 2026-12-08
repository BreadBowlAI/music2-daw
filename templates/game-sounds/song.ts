// A sound bank: the sound effects of a game, one track each. A game plays them by their keys
// (`audio.play("jump")` in a web page: `m2 docs web-page`, "A game's sound").
//
// - Each track is one sound effect, and its key is the name a game plays it by.
// - Each clip on a track is one take: one way the sound goes. A sound a game plays again and again
//   (the footstep, the hit, the coin) has a few, and the game picks one each time, never the same
//   one twice in a row. Add a take by adding a clip; it can play other notes, or the same ones on
//   another instrument setting.
// - A take is its clip played alone, from the clip's start until it falls silent, through this
//   mixer and the master. Start a take's notes at its clip's start, or the take starts with silence.
// - Every sound has a stretch of the timeline of its own, after the sound before (the click and the
//   hover share bar 1; the lose tune ends bar 13), so playing the song plays the whole bank, one
//   sound after another. A new take goes anywhere on its sound's track, as the game plays each take
//   alone: put it where nothing else plays, so the bank still plays one sound at a time and
//   `m2 listen . --bars 14 --tracks coin` measures it alone. Just after the sound's last take is
//   one place, when there is room before the next sound; after the last sound, from bar 14 on, is
//   always free.
//
// Most sounds are made from music2's own instruments and effects: read a track's file to see how.
// The footsteps and the door are short recordings (CC0), since a modelled step or door sounds fake:
// the note beside each in assets/ says where it came from.

import { db, song } from "@m2/core";
import { master, mixer } from "std/mix";
import click from "./tracks/click";
import coin from "./tracks/coin";
import door from "./tracks/door";
import explosion from "./tracks/explosion";
import footstep from "./tracks/footstep";
import hit from "./tracks/hit";
import hover from "./tracks/hover";
import jump from "./tracks/jump";
import laser from "./tracks/laser";
import lose from "./tracks/lose";
import pickup from "./tracks/pickup";
import powerup from "./tracks/powerup";

// The mixer is the bank's balance, and the game plays it as it is: set each sound's level here, not
// in the game. The number after each channel is how loud its sound comes out at its loudest moment
// (in LUFS, over 400 ms: -11 is loud, -27 quiet). The explosion is the loudest, the hover 16 dB
// under it. `m2 listen . --tracks click` measures a track: the loudness of the whole sound, which
// for a long one, such as the explosion, reads lower. The master's limiter stops any peak from
// passing -1 dBFS, so no sound clips; none here reaches it.
export default song(() =>
  master(
    mixer({
      // The interface: quiet, so it never covers the game.
      click: { in: click.out, db: db(-6) }, // -23
      hover: { in: hover.out, db: db(-9) }, // -27, the quietest
      // Rewards: bright, and in the middle.
      coin: { in: coin.out, db: db(-14) }, // -19
      jump: { in: jump.out, db: db(-9) }, // -20
      powerup: { in: powerup.out, db: db(-15) }, // -17
      // Action: the loudest.
      laser: { in: laser.out, db: db(-7) }, // -17
      hit: { in: hit.out, db: db(4) }, // -22: short, so it sounds louder than its number
      explosion: { in: explosion.out, db: db(-3) }, // -11, the loudest
      // The world: footsteps play all the time, so they stay low.
      footstep: { in: footstep.out, db: db(-3) }, // -24
      door: { in: door.out, db: db(-3) }, // -19
      pickup: { in: pickup.out, db: db(-5) }, // -20
      // The end of a game: a short tune, as loud as the action.
      lose: { in: lose.out, db: db(1) }, // -17
    }),
  ),
);
