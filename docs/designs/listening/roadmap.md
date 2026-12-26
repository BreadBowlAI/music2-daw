# Listening agents: what to build, in which order, and what needs a yes

**In short**
- Three notes, one plan: [numbers and a picture by the bar](monitoring.md), [the review folder](review-folder.md), [the test](evaluation.md).
- **I'd build the numbers by the bar first.** Every agent can read them, they cost the least, and everything else stands on them.
- **Then test before building more.** If the picture doesn't help an agent that sees, its later panels aren't worth it.
- The owner has nine decisions to make. The first four are enough to start.

**Status:** a proposal, for [#306](https://github.com/BreadBowlAI/music2-daw/issues/306). Nothing of it is built. How an agent works with what music2 has **today** is [#303](https://github.com/BreadBowlAI/music2-daw/issues/303), which needs none of this.

## The order

**S** is a pull request under about 400 lines with its tests, **M** about 800 to 1,200, **L** several pull requests. Every one also takes a full check, about 25 minutes on the project's Linux server.

| # | What | Size | Stands on | Why here |
|---|---|---|---|---|
| 1 | The song's hash and music2's version in every `m2 listen --json` ([monitoring, step 1](monitoring.md#built-in-steps-and-how-each-is-checked)) | S | nothing | two reports can be known to be of the same song. Useful alone |
| 2 | `--per bar`, `beat`, `part` | M | 1 | finds holes, entries and flat choruses for every agent |
| 3 | The test's first base song, six faults, the scorer ([evaluation, step 1](evaluation.md#built-in-steps)) | M | nothing | so that 4 is judged by a test and not by how nice it looks |
| 4 | The picture with loudness and tracks | M | 2 | the two panels that show the most |
| 5 | The harness, people hear the faults, the pilot: "Reads" and "Sees", with and without 2 and 4 | M, 72 runs or fewer | 3, 4 | **stop here and look.** Does it help? |
| 6 | The picture's other panels | M | 4, 5 | only those the pilot gives a reason for |
| 7 | `m2 review` and `--check` | M | 2, 4 | when two agents work on one song |
| 8 | `m2 compare` by the bar, and its picture | M | 6 | |
| 9 | Stems and a change in the review folder | M | 7, 8 | |
| 10 | The whole test, and "Hears" | L | 5, an agent that hears | the only one that says something about ears |

1 and 3 can start at once, side by side. 1 to 5 are the part I'm sure about. What 5 says decides about 6 to 10.

## What needs a yes

| | Decision | What I'd do | What the other way costs |
|---|---|---|---|
| **D1** | Two new fields in every `m2 listen --json`: the song's hash and music2's version | yes | without them no report can be tied to its song |
| **D2** | A new public format: `per` in the JSON, with rows cut at the bar lines | yes, as written, and free to change before 1.0 | agents run one listen for each bar, and pay a run-up each time |
| **D3** | A new flag, `--overview`, and `--png` as it is | yes. One picture for reading, one for detail | changing `--png` breaks what agents and the guide use now |
| **D4** | A small bitmap font of our own in the code | yes | a font library: a dependency, for labels |
| **D5** | A new command, `m2 review`, and its format `review/1` | yes, but after the pilot | loose files, as today |
| **D6** | A test for agents in the repository, runs outside the checks. Who pays for the runs, with which agents, and may its made-up songs go to an audio service? | yes to the songs and the scorer now; the rest when the pilot's price is known | we go on guessing if any of this helps |
| **D7** | What "up to date" means: the song's hash, and "can't tell" for a pack from a folder | as [written](review-folder.md#is-it-still-true) | a looser check says "up to date" when it isn't |
| **D8** | Left out for now: a waveform panel, a detector for attacks, a second "detailed" report, a view in the app | leave out | each is more to keep right, for something the rows show already |
| **D9** | A listener's time to hear about 26 short pairs | the owner's, or somebody they name | without ears the test can only count what numbers can show |

## What could go wrong

| Risk | What is done about it |
|---|---|
| Agents chase the numbers, and songs get flat and safe | the page of [#303](https://github.com/BreadBowlAI/music2-daw/issues/303) warns of it; no number gets a "good" range; the test counts false alarms, and has traps |
| A picture looks exact and is read wrongly | the same scales always; silence apart from very quiet; the numbers beside it; the test says if it helps |
| A second way to measure creeps in | everything out of the one meter and the one render. A test holds the rows' sum against the range's own number |
| It makes every listen slower | rows only when asked for; about 3 % in the trial. A Mac is still to be measured |
| It grows into a program inside music2 that judges | music2 measures and draws. No model, no network, no verdict: [goals](../../goals.md) |

## Not decided here

- How fast a listen is on a Mac. It runs on the slow cores there, and [#305](https://github.com/BreadBowlAI/music2-daw/issues/305) found the timing of a neighbour (V's measurement) too good to be true.
- MP3 or AAC for smaller files: [gap #36](../../gaps.md).
- A reference track to compare a mix with: [gap #60](../../gaps.md).
