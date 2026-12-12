# The website: a front page, and the guide behind it

**In short**
- **The aim.** music2's website gets a front page that shows what music2 is in five seconds: a small game you play, whose music follows it, live. The owner asked on 2026-12-12 for a website with the download and the docs, to "really make it look professional"; they approved a mock-up of it the same day.
- **Who it's for, first:** people who make web games with a coding agent. The page leads with them (the game, the prompt to paste into an agent), and the studio comes second. It says plainly that music2 is an alpha, and that Windows isn't there yet.
- **One site, two parts:** the front page at https://breadbowlai.github.io/music2-daw/, and the guide at `docs/` under it. `llms.txt` and `llms-full.txt` are at the site's root too, where agents look first.
- **Built from the release**, as the guide already is ([AGENT-45](../../architecture.md#agents)): the front page, its demo and the guide all come from the newest release's tag. The demo's songs are exported, and the player's files copied, by that release's own `@music2/web` from npm: the page plays what `npm install` gives.
- **Plain files, no framework:** HTML, CSS and one small module. Fonts served by the site itself, no analytics, no request to any other site.
- **The address is written once in each tool**, and every page links to the others by relative links. A later move to `music2.breadbowl.ai` is one line in each of four places, and a forward.
- **Rules:** SITE-1 to SITE-6 in [the contract](../../architecture.md#the-website). **Test:** the browser suite `site`.

## Words used here

| Word | Meaning |
|---|---|
| front page | the site's first page, `index.html` at its root: what music2 is, the demo, the prompt, the downloads |
| the guide | `docs/guide/`, built by mdBook into the site's `docs/` |
| the demo | the small game on the front page, whose music is the example game's (`core/web/examples/three-game`) |
| card | the picture a link to the site shows in a chat or a post (Open Graph, Twitter), 1200 by 630 pixels |
| forward | a small page at an old address that sends the browser on to the new one |

## 1. What is there today

- The guide's website, built by mdBook from `docs/guide/` at the newest release's tag, at https://breadbowlai.github.io/music2-daw/ (`.github/workflows/pages.yml`, AGENT-45). Its first page is the guide's welcome page.
- No front page. A visitor lands in the guide's welcome page, written for musicians and agents.
- The example game, a three.js game whose music has two parts (explore, fight), a game value (`danger`) that brings its drums in, and a stinger (`win`); and a sound bank (jump, coin, hit, explosion). The browser suite `web-game` plays it.

## 2. The site

| Address (under https://breadbowlai.github.io/music2-daw/) | What |
|---|---|
| `/` | the front page |
| `/docs/` | the guide, each page's Markdown beside its HTML (AGENT-17, AGENT-34) |
| `/llms.txt`, `/llms-full.txt` | the guide's, also at the site's root, where agents look first |
| `/<page>.html` (the guide's old addresses) | a forward to `docs/<page>.html`, its `#heading` kept: `m2` 0.5.x and the npm packages before this name the old ones |
| `/404.html` | a page in the site's look, with links to the front page and the guide |
| `/sitemap.xml`, `/robots.txt` | for search engines: the front page and every guide page |
| `/assets/` | the front page's styles, script, fonts, pictures and card |
| `/assets/music2-web/` | `@music2/web`'s `js/` folder, as a page with no build tool serves it |
| `/demo/music/`, `/demo/sounds/` | the example game's two songs, exported (`m2 export --web`) |

## 3. The front page

Sections, top to bottom, as the mock-up the owner approved:

1. **The top:** "Music that plays along with your game." What a music2 song is in one sentence, two buttons (copy the prompt; download the studio), and the demo beside it.
2. **The demo:** drag the blue dot, the red one hunts you. As it comes near, the game sets `danger` and the drums come in; close by, the music moves to its fight part on the next bar line. Pick up the coins: each plays the coin sound, and the last plays the `win` stinger. Under the game, the song's tracks as the studio draws them, and the calls the game makes, as it makes them.
3. **Tell your agent:** one prompt to paste into Claude Code, Cursor or Codex, and what the agent does next.
4. **A song is a small program, and a real studio:** the demo's drums as code, beside the studio showing the same song.
5. **Four calls run the whole soundtrack:** `set`, `to`, `stinger`, `play`.
6. **Get it:** `npm install @music2/web` for a game; the studio for Mac and Linux; Windows next. MIT or Apache-2.0; an alpha.

The look is the owner's (2026-12-12): "more minimalistic and modern. Thin font like San Francisco … Bright and dark modes, but plain: pure white, pure black, or a darker gray. Really speaks elegance." So: centred, with a lot of space; the system's own face (SF Pro on Apple devices; Inter elsewhere, the font the app ships, served by the site under the SIL Open Font License), big and light for headings; monochrome, white in light and black in dark as the system is set, ink, one grey and hairlines; buttons as pills, the first one ink. The demo is monochrome too: you a dot, the hunter a ring, the coins small grey rings, the song's tracks grey bars as loud as they play. Its first version, in the studio's colours and three typefaces, was the mock-up the owner approved; they changed it on seeing it built.

**Loading.** The page draws with no script. After its first paint, the module asks `gameAudio` for the two songs in the background (not on a phone that saves data: there the click loads them). Play stays "Loading…" until they are ready; its click starts the sound, as the example game does. A browser that can't play music2 keeps the game, without sound, and says so.

## 4. The guide's look

mdBook keeps building the guide. A small stylesheet (`docs/theme/site.css`, the book's `additional-css`) gives it the front page's type, a white ground (its light theme) and a black one (its coal theme, which a dark system gets), ink links, and the header a link back to the front page. The words don't change.

## 5. How it's built

`ci/site.sh build <out> <m2> <@music2/web folder>`:

1. `ci/guide.sh check`: the guide, with its Markdown, `llms.txt` and `llms-full.txt`, every link checked.
2. `node ci/site.mjs`: the front page from `site/`, the guide into `docs/`, the two `llms` files at the root too, the demo's songs exported by `<m2>`, the player's `js/` copied from the package, the forwards, `404.html`, `sitemap.xml`, `robots.txt`. Then every link and file each HTML page names is looked for; one missing fails it.

**In CI:** `pages.yml` checks out the newest release's tag. If that tag has `ci/site.sh`, it installs that release's `@music2/web` from npm (its `m2` for Linux comes with it) and builds the site with them. A tag from before has none: it builds the guide alone, as before.

**In the tests:** the browser suite `site` builds the same site from the tree, with the `m2` and the engine the checkout built, and checks it in Chrome: no error on any page; the demo plays from a click and follows the game; at a phone's width nothing scrolls sideways; every link and file is there; an old address forwards. It runs every night, and in the merge queue when a change touches the site.

## 6. The address, written once in each tool

| Where | What it holds |
|---|---|
| `ci/llms.mjs`, `HOME` | the site's address; `SITE`, the guide's, is `HOME` and `docs/`. `ci/links.mjs` and `ci/site.mjs` read them |
| `apps/m2/src/docs.rs`, `SITE` | the guide's address, which `m2 docs` prints |
| `docs/book.toml`, `site-url` | the guide's path on the site, for mdBook's own 404 page |
| `.github/workflows/pages.yml` | none: GitHub serves the site where its settings say |

`ci/links.mjs` fails when they disagree. Every page of the site links to the others by relative links; the canonical address, the sitemap and the card's address are made from `HOME` when the site is built. To move to `music2.breadbowl.ai` later: those lines, then the repo's Pages setting, which makes GitHub forward the old addresses.

## 7. Left for later

- The guide's own pages as Markdown at their old addresses (`/<page>.md`): an agent with an old `llms.txt` finds nothing there. `m2 docs` prints every page offline, matched to its version.
- A gallery of games made with music2.
- A short video of an agent adding music to a game.
