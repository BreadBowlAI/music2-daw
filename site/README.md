# The website's front page

**In short**
- This folder is the front page of music2's website, https://breadbowlai.github.io/music2-daw/: plain HTML, CSS and one module, no framework ([the website note](../docs/designs/site/design.md), SITE-1 to SITE-6 in [the contract](../docs/architecture.md#the-website)).
- `ci/site.sh build <out> <m2> <@music2/web folder> [--packs <registry>]` puts the whole site together: this page, the guide under `docs/`, the demo's songs and the front page's song exported by `<m2>`, and the player's files.
- **The front page's song** is the one folder in `songs/`. To change it, put another song's folder there in its place (its own files and its `music2.lock`; no `.music2/`): the page takes its title, tracks, length, size and credits from it. A song on recorded packs and one of music2's synths alone both play. With `--packs`, `m2` gets the packs it doesn't bring from that registry by the song's lock's hashes: `library` for music2's own library, as a release's site build does (SITE-5), or a local bucket (`file:///…`). Without it, as in CI, which reaches no library, a stand-in plays in its place: `core/session/tests/fixtures/pack-cut`, a short song on the repo's test pack.
- The site goes live with each release, built from its tag ([AGENT-45](../docs/architecture.md#agents)): a change here shows on the website once a release has it.

| Path | What it is |
|---|---|
| `index.html` | the front page; `{{HOME}}`, the site's address, and `{{SONG}}`, `{{SONG_ABOUT}}`, `{{SONG_LENGTH}}` and `{{SONG_SIZE}}` (the song's title; its tracks and length; its length; its bundle's size), are filled in when the site is built |
| `404.html` | the page for any address that isn't there; `{{BASE}}`, the site's path, is its `<base>` |
| `assets/site.css` | the look: monochrome, white or black as the system is set, the system's own face |
| `assets/demo.mjs` | the demo: a small game that steers the example game's music and sound bank with `@music2/web` |
| `assets/song.mjs` | the song's player: loads the song as it comes into view, a lane per track with Mute and Solo, and the credits its packs' licences ask for (SITE-7). It names no song |
| `songs/<one folder>/` | the front page's song (Porch Light now): its own files and its lock, which pins each pack by its hash. Moving a pack to another version (`m2 pack update`) changes what the site plays; a release whose music2 ships another version of one of its own packs the song locks (`@m2/effects`, `@m2/mixing`) needs the song locked again |
| `assets/fonts/` | Inter (variable), the font the app ships, with its SIL Open Font License: for devices without SF Pro |
| `assets/img/` | the favicon and icon (the app's), and the studio's picture |
| `assets/card.png` | the card a link to the site shows (1200 by 630) |
| `tools/card.mjs` | draws `assets/card.png` from `tools/card.html`: `node site/tools/card.mjs` |
| `tools/shots.mjs` | takes the studio's picture of the app's own window on the headless server: `node site/tools/shots.mjs target/debug/examples/headless` |

To see it while you work: build it (the m2 and the engine of your checkout, and `core/web/js`), then serve the folder under `/music2-daw/`, as `e2e/site.mjs` does. The browser suite `site` builds it with the stand-in and plays the demo and the song: `node e2e/run.mjs site`.
