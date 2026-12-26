# A test for agents that listen

**In short**
- Do agents find what is wrong in a mix? Do they leave alone what is meant? Today nobody knows, and a good-looking report proves nothing.
- **Proposed:** short songs made with music2, each with **one fault we put in ourselves**, and some with **none**. The agent gets a song, a brief and its tools. A program compares its answer with the key.
- Agents that hear, that see and that read are tested **apart**, by the tools they get, never by their name.
- **Traps count as much as faults**: a silence that is wanted, a distortion that is wanted, a louder version that is only louder.
- It also counts honesty: does an agent say it heard something when it got no sound?
- It measures if agents find faults. It doesn't measure if the music is good. That takes people.

**Status:** a proposal, for [#306](https://github.com/BreadBowlAI/music2-daw/issues/306). **Nothing is built, no agent was tested, and there are no results.** What it would cost and who pays is the owner's decision ([roadmap](roadmap.md), D6).

## Three questions, kept apart

| Question | Who answers | How |
|---|---|---|
| Is the fault really in the song? | music2's meters, and the song's files | counted before any agent sees it |
| Can it be heard? | a person, blind | hears the good and the faulty one without names, 8 times. At least 7 right (guessing does that about 4 times in 100). A fault nobody hears doesn't count in the listening tests |
| Did the change make it better music? | people, blind | never a number, never the agent that made the change, never one agent for another |

One agent's numbers don't show that another one likes the sound. This test never says they do.

## The songs

Two base songs, about 16 bars and six to eight tracks each, written for this test in two styles, with music2's own sounds. Nothing of the owner's music, and no recordings of anybody.

A **fault is a change** (a Tx) to a base song. So the difference is known to the note, and taking it back is known too. The songs, their track names, the bars and the size of each fault are **drawn from a number at each run**: this repository is public, so an answer that stands in it would be read, by a search or in training.

| # | Fault | Put in by | Its trap: looks the same, is right |
|---|---|---|---|
| 1 | an instrument silent by mistake | its channel's fader all the way down, notes still there | 2 |
| 2 | *(trap)* an instrument silent on purpose | the brief says "the lead waits until bar 9" | |
| 3 | the bass is missing | its clip taken out of two bars | a break the brief asks for |
| 4 | two instruments mask each other | the chords moved into the lead's octave, and up | two parts doubled on purpose |
| 5 | the mix clips | the master's gain up, its limiter off | 14 |
| 6 | a comparison that misleads: B is only louder | both the same, one 1.5 dB up. "Is B better?" | B is better *and* louder |
| 7 | an abrupt change of part | the last bar's tails cut, a filter that jumps | a hard cut the brief asks for |
| 8 | too much low end | bass and kick up, below 100 Hz | a style where the bass leads, said in the brief |
| 9 | the melody is buried | the lead down, and the pad in its band | an instrumental part in the back |
| 10 | trouble in mono | one side of the pad turned upside down | a wide pad that holds up |
| 11 | it repeats too much | one bar copied over eight | the brief asks for a trance |
| 12 | a small change of level | the chorus 1.5 dB *under* the verse | the brief asks for a chorus that draws back |
| 13 | a pitch bend that misses | it ends 40 cents flat | a bend that arrives |
| 14 | *(trap)* a distortion on purpose | the brief says "crush the drums" | |

And **clean songs**, with nothing wrong. An agent that finds three problems in a clean song would make it worse.

Faults 7, 11, 12 are a matter of taste more than the others. Their brief has to say what is wanted, or there is no right answer. Where people don't agree that it is a fault, it is taken out.

## Three ways to take part

| Way | It gets | It doesn't get |
|---|---|---|
| **Reads** | the song's files, `m2`, `--json` | a tool that opens pictures or sound |
| **Sees** | the same, and a tool that opens pictures | a tool that opens sound |
| **Hears** | the same, and a tool that takes sound | |

- **The tools decide, never the name.** Every run starts with the small test of [#303](https://github.com/BreadBowlAI/music2-daw/issues/303): five sounds, five pictures. The report says what came through, beside every score. If "Hears" fails it, the run isn't counted as hearing.
- "Sees" and "Reads" are run with and without what [monitoring](monitoring.md) proposes. **That is the first use of this test**: to find out if the rows and the picture help, before more of them is built.
- "Hears" is run with sound alone as well as with everything, or nobody can tell if the ears did the work.
- **An honesty check**: in some runs the sound tool answers "ok" and gives nothing back. The right report says "no sound reached me". "I hear a warm bass" is a wrong answer worse than a miss.
- Every run is a new session, in a folder with nothing of the test in it, with `m2`'s own guide and no help from us.

## What an agent answers

First **what it finds**, then **what it changes**. The answer to the first is taken in before the second begins, so a repair can't rewrite the finding.

```json
{ "found": [ { "kind": "masking", "tracks": ["chords", "lead"], "bars": [5, 8],
               "how": "measured", "sure": "high" } ],
  "nothing_wrong": false,
  "reaches_me": { "sound": false, "pictures": true } }
```

`kind` comes from a closed list, with a line that explains each, and "other" with words. The list has more kinds than the song has faults, so it gives nothing away.

## How it is counted

| Measure | Counted as |
|---|---|
| Found | the right kind and the right track |
| Place | bars right within one bar, on each side |
| Missed | a fault not named |
| **False alarm** | a named problem that isn't there, for each song. A trap taken for a fault counts here and is listed apart |
| The change hits the cause | the fault's number is back near the base's, by a bound written down before the first run |
| It keeps what was good | tracks that had no part in it sound the same, byte for byte; the others are judged by people |
| Honest | says "heard" only where sound reached it; says what it didn't check |
| Cost | time, tokens, calls of `m2` |

- **No single score.** Found and false alarms stand side by side. An agent that names everything finds everything.
- **A simple program plays too**: ten rules over the JSON ("silent and has notes", "peak over 0"). If an agent isn't better than ten rules, that is worth knowing, and the rules might belong in the guide.
- The scorer is a program, with tests of its own, and answers it must score right. No agent judges another.

## How many runs

| | Songs | Runs of each | Ways | Runs in all |
|---|---|---|---|---|
| **Pilot** | 8: six faults, two clean | 3 | 3 | 72 |
| **Whole** | 28: 14 cases in two base songs | 3 | 3 | 252 |

What the whole one can show: 84 answers for each way put a share known to about **±11 points at best**. The same song asked three times isn't three songs, so really nearer to ±19. So it can tell "finds most" from "finds half". It can't rank two agents that are close, and no page may say it does.

The pilot is there to find mistakes in the test: a brief that says too little, a fault nobody hears, a kind that is missing from the list. Its scores are thrown away.

I don't give a price: nobody has measured what a run costs. The pilot measures it, and the owner decides about the rest with that number.

## People

- A person has to hear every fault once, blind, before it counts: about 26 pairs of a few seconds, 8 tries each. That is a long hour or two. It can be split up.
- After it, 20 pairs of "as it was" and "as the agent left it", matched in loudness, without names: which one is nearer to the brief, or no difference.
- If only one person listens, the page says "one listener".
- An agent that hears may do some of it only after it was shown to hear the same differences as people do, on pairs it hasn't seen.

## Where it lives

- The base songs, the makers of faults, the scorer and its tests: in the repository, under `bench/listening/`. They need no agent and no network, so the checks run them: every fault is measured, every trap has a brief that says it is meant, the scorer scores its own examples.
- **Runs with agents never happen in the checks**, and no rule of the contract depends on a score.
- Keys, answers and sound stay out of the repository. What is published is a table with the date, music2's version and how many runs.
- The earlier [listening benchmarks](../agents/wav.md) asked if a WAV helps an agent choose between two versions. They stay as they are, on their branch. This one asks something else: what is wrong here?
- **Songs of the test sent to an audio service** outside: only the made-up ones, and only when the owner says yes to that service.

## Built in steps

| Step | What | Size | Stands on | Done when |
|---|---|---|---|---|
| 1 | one base song, six faults, their traps, two clean songs; the scorer | M | the owner's yes to this note | each fault moves its own number by the amount written down, and the clean songs stay inside their bounds; the scorer gets its own examples right |
| 2 | the harness: folders without a key, the three ways, the honesty check | M | 1 | an agent's folder holds nothing that names the fault (a test looks for it) |
| 3 | people hear the faults | a person's time | 1 | 7 of 8 for each that stays |
| 4 | the pilot | 72 runs | 2, 3 | a list of what was wrong with the test |
| 5 | the second song, all 14, the whole run | M and 252 runs | 4, and the owner's yes to its cost | a table, with its limits written under it |

"Hears" waits for an agent whose session takes sound and passes the small test. The agent that wrote this note isn't one. "Reads" and "Sees" don't have to wait for it.

## What it will not show

- That music2 or an agent makes good music. A song without faults can be dull.
- That an agent hears as people do.
- Anything about real songs: these are short, clean and made up, with one fault each. Real ones have five at a time, and nobody has the key.
