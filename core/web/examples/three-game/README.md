# Three game

**In short**
- A small three.js game whose music and sound effects are music2 songs, played by `@music2/web`: the example of [Sound and music for a web game](https://breadbowlai.github.io/music2-daw/docs/games.html).
- Move with the arrow keys or WASD, jump with Space. Pick up the five coins and keep away from the red ball: as it comes near the music grows tense, and close by it moves to its fight part.
- Run it: copy this folder, then in the copy run `npm install` and `npx vite`.

| Path | What it is |
|---|---|
| `src/main.ts` | the game, in one short file |
| `audio/music/` | the music: two parts (explore, fight), a drums layer that follows the game value `danger`, and a stinger `win` |
| `audio/sounds/` | the sound bank: jump, coin (two takes), hit, and an explosion heard in 3D |
| `vite.config.ts` | Vite, with music2's plugin, which builds each song the game imports with `?music2` |

music2's browser suite `web-game` builds this game and plays it (`e2e/web-game.mjs`).
