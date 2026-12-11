# Docs for agents

**In short**
- Agents use music2 from outside: `m2` and the app's API for songs, `@music2/web` for web pages and
  games. This note makes what they read good enough that a fresh agent needs no guess.
- The owner chose two parts on 2026-12-11: **agent formats** (the docs in the forms agents load) and
  a **full reference** made from the code. API schemas and an MCP server stay later ([gap 38](../../gaps.md)).
- Measured first: a fresh agent that knew nothing of music2, with only the guide and 0.5.0's `m2`,
  made a song and answered a game question. It hit 8 dead ends: one costly, seven minor, none
  blocking. Each is answered below.
- Three tracks: `agent-formats`, `ref-sounds` and `ref-code`. Then the same test again.

## 1. What an agent reads today

| Where it starts | What it finds |
|---|---|
| a song's folder | the song's `AGENTS.md` (`templates/song-agents.md`): the `m2` to use, the commands, the rules |
| a game with `@music2/web` | music2's block in the game's `AGENTS.md` (`m2 agents`), and the package's own `docs/` |
| the website | each page's Markdown and `llms.txt` ([AGENT-17](../../architecture.md#agents)) |
| a terminal | `m2 docs`, `m2 <command> --help`, `m2 routes --json`, `m2 search --json` |
| music2's repo | `AGENTS.md`, which is for changing music2, not using it |

The commands and the API's routes have pages made from the code (`commands.md`, `routes.md`). The
instruments, effects and knobs, the song code's functions and `@music2/web`'s calls don't: they are
explained in prose, by hand, and an agent finds a knob's range only by adding the thing to a song.

## 2. What the cold test found

| # | Dead end | Answered by |
|---|---|---|
| 1 | A sound (preset) from `m2 search` can't be added with `m2`: its id is refused, and its knob values are nowhere (costly) | `ref-sounds` |
| 2 | There's no acoustic piano, and the list of what's missing (`gaps.md`) is only online | `agent-formats` |
| 3 | `listening.md` gives no loudness to aim for (about -14 LUFS is only on the musician's pages) | `agent-formats` |
| 4 | The rule for when a track is heard in the mix is only in the games guide | `agent-formats` |
| 5 | `m2 controls` doesn't name a channel's fader | `ref-sounds` |
| 6 | Every write says "revision 2", and nothing in a song's `AGENTS.md` says why | `agent-formats` |
| 7 | Nothing says to fix `song.ts`'s comments after a change makes them wrong | `agent-formats` |
| 8 | Nothing says how to make drums softer | `ref-sounds` (each knob, said) |

## 3. Agent formats (track `agent-formats`)

- **The start page:** `for-agents.md`, built already. Which page fits the task, where each download's
  `m2` is, a song from nothing to a WAV, a game's four commands, where everything is. The repo's
  `AGENTS.md`, the README, the welcome page and `llms.txt` send an agent that uses music2 there.
- **`llms-full.txt`** (AGENT-34): the whole guide as one Markdown file, beside `llms.txt` on the
  website, so an agent can read it all in one fetch. `@music2/web`'s `docs/` gets one of its pages.
- **An Agent Skill** (AGENT-35): `skills/music2/SKILL.md` in the repo, in the open Agent Skills
  format that Claude Code, Codex, Cursor and Gemini CLI read: a name, and a description that says
  when to load it (making or changing music, a music2 song, sound for a web game). The body is short:
  which task is which, how to get `m2`, the loop (change, `m2 check`, `m2 listen`, render), the rules,
  and `m2 docs <page>` for the rest. Installed with `npx skills add BreadBowlAI/music2-daw`, or copied
  into `.claude/skills/` or `.agents/skills/`. A test keeps it true: its header, its links, and each
  `m2` command it names being a command.
- **The cold test's docs fixes:** a loudness to aim for, and the rule for when a track is heard, in
  `listening.md` (3, 4); in a song's `AGENTS.md`, what a revision is (6) and a rule to keep `song.ts`'s
  comments true (7); and the list of what's missing reachable from `m2 docs` and `llms.txt` (2).

## 4. Full reference

### Sounds (track `ref-sounds`)

- **`sound-reference.md`** (AGENT-36): every instrument, effect and note effect of std and music2's
  own packs. For each: the id `m2 add-track` or `m2 add-effect` takes, what it is (its doc comment),
  each knob (its name, label, unit, default, and range or choices), and each of its sounds (presets)
  with the values it sets. Made from the compiler's own view of each, by `ci/guide.sh gen`, as
  `commands.md` is, and checked to be up to date. `m2 docs sound-reference` prints it.
- **A sound by its search id** (AGENT-37): `m2 add-track . <id>` takes a sound's id from `m2 search`,
  and adds its instrument with the sound's values, as ⌘F does; `m2 add-effect` the same for an
  effect's sound (1).
- **`m2 controls` names every knob** (AGENT-38): a channel's fader and pan say whose they are (5).

### Code (track `ref-code`)

- **`web-reference.md`** (AGENT-39): every export of `@music2/web`, each function, option, method,
  event and error, from `js/index.d.ts` and its doc comments. In the package's `docs/` too.
- **`sdk-reference.md`** (AGENT-40): what a song's code calls: `@m2/core`'s functions (`component`,
  `control`, `kernel`, `poly`…) and std's blocks, from their TypeScript and doc comments.
- Both made by `ci/guide.sh gen`, from the TypeScript itself, and checked to be up to date. No new
  dependency: TypeScript is in the repo already.

## 5. Proof

- Each made page is checked against the code on every pull request, so it can't fall behind.
- After the three tracks, the cold test runs again with the same two requests: no costly dead end,
  and fewer minor ones.

## 6. Later

API schemas and an MCP server (`m2 mcp`), gap 38: each starts with its own note and the owner's yes.
