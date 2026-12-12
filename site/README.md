# The website's front page

**In short**
- This folder is the front page of music2's website, https://breadbowlai.github.io/music2-daw/: plain HTML, CSS and one module, no framework ([the website note](../docs/designs/site/design.md), SITE-1 to SITE-6 in [the contract](../docs/architecture.md#the-website)).
- `ci/site.sh build <out> <m2> <@music2/web folder>` puts the whole site together: this page, the guide under `docs/`, the demo's songs exported by `<m2>`, and the player's files.
- The site goes live with each release, built from its tag ([AGENT-45](../docs/architecture.md#agents)): a change here shows on the website once a release has it.

| Path | What it is |
|---|---|
| `index.html` | the front page; `{{HOME}}`, the site's address, is filled in when the site is built |
| `404.html` | the page for any address that isn't there; `{{BASE}}`, the site's path, is its `<base>` |
| `assets/site.css` | the look: the studio's greys, its ink blue and its clip colours, light only |
| `assets/demo.mjs` | the demo: a small game that steers the example game's music and sound bank with `@music2/web` |
| `assets/fonts/` | Bricolage Grotesque, Atkinson Hyperlegible Next and Atkinson Hyperlegible Mono (Latin), each with its SIL Open Font License |
| `assets/img/` | the favicon and icon (the app's), and the studio's picture |
| `assets/card.png` | the card a link to the site shows (1200 by 630) |
| `tools/card.mjs` | draws `assets/card.png` from `tools/card.html`: `node site/tools/card.mjs` |
| `tools/shots.mjs` | takes the studio's picture of the app's own window on the headless server: `node site/tools/shots.mjs target/debug/examples/headless` |

To see it while you work: build it (the m2 and the engine of your checkout, and `core/web/js`), then serve the folder under `/music2-daw/`, as `e2e/site.mjs` does. The browser suite `site` builds it and plays the demo: `node e2e/run.mjs site`.
