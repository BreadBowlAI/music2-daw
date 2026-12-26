# A review folder: one version of a song, handed over whole

**In short**
- One agent works on a song, and another, or a person, checks it. What passes between them today is loose files: a WAV, some JSON, a picture. Nobody can tell if they are of the same version, or if the song has moved on.
- **Proposed:** `m2 review` writes them as **one folder from one render**, with a list of what is in it and a hash of each file.
- **`m2 review --check`** then says: still true, out of date (and what changed), or not whole.
- It sends nothing anywhere. It holds no opinion: music2 writes what it measured, and the listener writes what they heard.
- It is a thin layer over `m2 listen` and `m2 compare`. It measures nothing of its own.

**Status:** a proposal, for [#306](https://github.com/BreadBowlAI/music2-daw/issues/306). **Nothing is built, and nothing may be before the owner says yes.** It comes after [numbers and pictures by the bar](monitoring.md); the [roadmap](roadmap.md) has the order and the decisions.

## What you could do with it

1. **Hand over.** An agent that only reads has an idea for the bass. It writes a review folder with the change in it. An agent that hears takes the folder and answers one question. It needs no music2, no song and no explanation in a chat.
2. **Come back tomorrow.** The review said "bar 9 is too full". You have changed the song since. `m2 review ../review --check` says: "Out of date: `data/tracks/hook.json` changed." So you don't repair what is already repaired.
3. **Keep a mark.** One folder for the version you liked, to compare the next one with.

## What is there today, and what is missing

| Wanted | Today | Missing |
|---|---|---|
| The sound, from music2's own render | `m2 listen --wav` (AGENT-46) | |
| Short pieces that join up | `--every 4` (AGENT-54) | |
| Which song it is of | the song's hash and music2's version, with `--every` only | in every listen: step 1 of [monitoring](monitoring.md) |
| Bars, frames, rate, format | with `--every`, for each file | |
| Numbers | `--json` | by the bar: monitoring, step 2 |
| Pictures | `--png` | with words: monitoring, step 3 |
| Tracks by themselves | `--tracks bass --wav`, a render for each | from the one render |
| Before and after, matched and raw | `m2 compare --levels both` (AGENT-48) | |
| Which is which, hidden | `--blind --key` (AGENT-49): the key can't go into the pair's folder | |
| **All of it as one, with a hash for each file** | | **the list** |
| **Is it still true?** | | **the check** |

So music2 can make every part. What is new is the list, the check, and named tracks out of one render.

## The command

```bash
m2 review . --bars 1-8 --to ../review                          # the bars as they are
m2 review . --bars 1-8 --every 4 --stems bass,chords --to ../review
m2 review . --bars 1-8 --with ../edit.json --to ../review      # with a change, never made
m2 review ../review --check --song .                           # is it still true?
```

```text
review/
  review.md              what this is, for a reader: written from the facts below, no judgment
  manifest.json          the list: what each file is, its hash, and what it is of
  numbers.json           m2 listen's JSON, by the bar
  overview.png           the picture
  mix.wav                or with --every 4: mix.01-04.wav, mix.05-08.wav
  stems/bass.wav         only the tracks named, as they reach the mix
  change/                only with --with
    change.json          the change itself
    before.wav  after.wav            matched in loudness
    before.raw.wav  after.raw.wav    as they are
    numbers.json  overview.png       before, after, the difference
```

- **One render for each version of the song.** The mix, the stems, the numbers and the picture come out of it together, so they can't disagree. A side of a change is a second version and has its own.
- **`--stems` is off unless you name tracks.** A WAV is about 290 KB a second. Three minutes of mix are 52 MB; with 16 stems, 880 MB. music2 writes no smaller format yet ([gap #36](../../gaps.md)).
- **Everything of [AGENT-47](../../architecture.md#agents) holds**: outside the song, never over something that is there, nothing left when it fails. The folder is made under a hidden name beside its place and renamed at the end, so a half-written one is never seen under its name.
- **A song with a part left out**: the folder is written, `manifest.json` has `"whole": false` and what is missing, and `review.md` begins with it. With `--strict` there is no folder. An agent should use `--strict`; the page for agents says so.

## The list

`manifest.json`, shortened. The values are made up.

```json
{
  "format": "review/1",
  "music2": "0.6.2",
  "song": { "name": "Starter song", "hash": "sha256:34f0861f…", "packs": { "@m2/drums": "0.4.0" },
            "unpinned": [] },
  "whole": true,
  "left_out": [],
  "render": { "bars": [1, 8], "beats": [0, 32], "seconds": [0, 16.552], "frames": [0, 794483],
              "run_up_bars": 2, "rate": 48000, "bits": 24, "channels": 2,
              "exact": true, "reproducible": true },
  "files": [
    { "path": "mix.wav", "is": "mix", "bars": [1, 8], "frames": [0, 794483], "sha256": "…" },
    { "path": "stems/bass.wav", "is": "stem", "track": "bass", "at": "as heard, before the master", "sha256": "…" }
  ],
  "change": { "tx": "sha256:…", "song_after": "sha256:…", "matched": true, "gain_db": [0, -1.1] }
}
```

- **Paths inside the folder only.** Never the song's own path, a user's name or a computer's.
- Bars count from 1, as in the app. Frames count from the song's first; an end frame is where the next thing starts, as AGENT-54 says.
- `exact` and `reproducible` are the listen's own words ([RENDER-5](../../architecture.md#range-render)).
- The hash is the one `m2 listen --every` gives: the song's list, its packs' lock, code, data, saved plugin states, and each recording that plays.

## Is it still true?

`--check` reads the folder, hashes each file again, and builds the song named with `--song`. It renders nothing.

| It says | When | Exit |
|---|---|---|
| **up to date** | every file is as listed, and the song has the same hash | 0 |
| **the change is in** | the song now has the hash the change would give it | 0 |
| **out of date** | the song has another hash. It names music2's version too, when that is another | 1 |
| **not whole** | a file is missing or changed, or a part of the song was left out when it was made | 1 |
| **can't tell** | the song uses a pack from a folder (its code isn't in the hash), or a plugin's window has unsaved changes | 1 |

To say *what* changed ("`data/tracks/hook.json`"), the list needs a hash for each file of the song. That is about 100 bytes a file, and gives away the files' names. I'd put it in.

"Up to date" means that the folder is of this song. It doesn't mean that the song is good, or that anybody has listened.

## A blind pair is another folder

It stays what `m2 compare --blind` makes: two files with no names, and the key somewhere else. **A review folder never holds one**: its numbers and its picture would say which is which. So `m2 review` has no `--blind`. For a blind question, hand over the pair alone, with the bars and the question.

## What `review.md` says

Only what is in the list, in sentences: the song, the bars, how it was rendered, each file and what it is, how to check it. Then three empty headings for whoever listens: **Heard**, **Saw**, **Measured**, as [the guide's report](https://github.com/BreadBowlAI/music2-daw/issues/303) has them. music2 fills none of them in. A program that writes "sounds great" into a review hasn't listened.

The listener's answer goes into a file of their own, `heard.md`, beside the list and not in it. So a check doesn't call the folder damaged because somebody answered.

## Private stays private

- music2 sends the folder nowhere. No address, no account, no service in the code.
- **The folder is the music.** Who has it can play it. The command says so once, in a line, and the page for agents says: a service on the internet needs the musician's yes.
- A `.gitignore` with one `*` lies in it, so that it doesn't end up in a repository by accident.
- The numbers and the names of tracks and files tell about a song too. A folder for a stranger should be the pair alone.

## What it costs

| | |
|---|---|
| Time | one listen; with a change, two and a compare. The hashes add under a second for a 3-minute mix, I expect; not measured |
| Disk | 52 MB for 3 minutes of mix, and as much again for each stem and each of a change's four files |
| Memory | what a listen takes. Stems go to disk as they are rendered |

## What I'd leave out

- **A ZIP file, links, uploads.** A folder is enough, and every tool can read it.
- **A history of reviews in the song.** The song's undo is there, and git for who uses it.
- **A page to look at it** (`review.html`). Tempting, and a second place to draw what the picture draws.
- **A view in the app.** It would be a change of the app's looks, with a note of its own.

## Built in steps

| Step | What | Size | Stands on | Done when |
|---|---|---|---|---|
| 1 | `m2 review` for bars as they are, `--every`, `--strict`; the list; `--check` | M | monitoring 1 to 3 | every file's hash is right; a changed note, a changed file, a missing file and a pack from a folder each get their own answer; the mix is the same bytes `m2 listen --wav` writes; a run stopped in the middle leaves no folder; no path of this computer in any file |
| 2 | `--stems`, out of the one render | S to M | 1 | the stems add up to the mix before the master, sample by sample, within rounding |
| 3 | `--with`: the change, both sides, matched and raw | M | 1, monitoring 5 | the raw files are the same bytes `m2 compare --levels raw` writes; "the change is in" after the change is made |

**Is it worth it?** Steps 1 to 3 of [monitoring](monitoring.md) help every agent, also one that works alone. This helps when two work on one song. So it comes second, and step 1 alone may be enough.
