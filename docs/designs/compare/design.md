# A fair before and after: matched loudness, then blind

**In short**
- Louder almost always sounds better for a second. So a change that only made the song louder can win when you press V, even if it made the music worse.
- **Matched levels:** V stays one key and as quick as today. music2 measures both sides and turns the louder one down, so you judge the music and not the volume.
- **A blind compare:** the same two sides with their names hidden. It asks one of two questions: "which do you like?" or "can you hear a difference at all?". It never says which side is better.
- **On the command line:** `m2 compare` measures the same way, and can write two matched files. It plays nothing.
- Matching is a turn of your **monitor**, like the volume knob on your speakers. It is never in the song, an export, a bounce or an ordinary `m2 listen`.
- When a fair match isn't possible (silence, a sound too short), music2 says so and plays the sides as they are.
- One shared engine does the measuring and matching, for the app and for `m2`. No AI is in it, nothing is uploaded, nothing plays by itself.
- Status: proposed, 2026-12-22: nothing is built; the owner reviews it first. Built, it comes in four steps; the first is matched levels on V, alone.

Code is cited at main `fe740e51` (0.6.1). Rule ids are [the contract's](../../architecture.md). **Nobody has judged any of this by ear**, and the agent that wrote this note can't hear. It claims no sound is better than another.

## What you can do with it

The examples use bars 25 to 32 of a test song, *Last Light*. An agent put a busier metal part in the break.

1. **Judge a busier part fairly.** Today V plays the busier break 1.1 dB louder than the old one, so it has an advantage before you listen. With match on, both play equally loud. Now the question is only: is the busy part good?
2. **Find out if you really hear it.** An agent says it "cleaned up the low end". You can't tell if you hear it or want to hear it. Press ⇧V and pick **Can I hear it?** After 8 tries it says "7 of 8 right. Guessing gets this far about 4 times in 100".
3. **Choose between two mixes you exported.** Yesterday's file is louder than today's. `m2 compare yesterday.wav today.wav --wav pair.wav` writes two new files at the same loudness, for any player you like.

### The worked example, in numbers

Measured again for this note with 0.6.1: `m2 listen --bars 25-32 --with` the change.

| | Before | After (busier) |
|---|---|---|
| Loudness (LUFS: how loud it feels, by the meter streaming services use; nearer 0 is louder) | −13.8 | −12.7 |
| Highest peak (dBTP) | −1.7 | −1.4 |
| **V, matched: monitor gain** | **0.0 dB** | **−1.1 dB** |
| What you then hear | −13.8 LUFS | −13.8 LUFS |
| With the earlier −15 target: gain | −1.2 dB | −2.3 dB |

The pill would read `Before: Claude: busier break · Matched`, then after V, `After: Claude: busier break · Matched −1.1 dB`. After matching, the two sides are still very different: what is left when one is taken from the other is only 8 dB under the song. So this is a real musical change, not just volume. The agent's report already said where: +3.5 dB around 250 Hz.

## What exists today

| Piece | What it does | Where |
|---|---|---|
| V, the Compare pill | Flips the newest outside change: Before (built in memory, never written) or After | AGENT-3; `crates/server/src/graph/compare.rs:128-160`; `core/session/src/session.rs:1025` |
| How V plays | It settles the live song on the other side, at the playhead, by the same path as an edit. Not two recordings | `compare.rs:86-102`; `crates/server/src/graph/actor.rs:731,1067` |
| Who may press it | The musician. Agents get 403, and their edits wait while the pill is open | AGENT-3, AGENT-11; `crates/server/src/graph/busy.rs:118` |
| What it tells | Every window and agent hears which side plays (`after`) | `compare.rs:69-83`; `crates/server/src/graph.rs:900`; `graph/focus.rs:157` |
| The loudness meter | One meter for everything: LUFS with its gates, true peak, clipping, silence | `crates/editor/src/listen.rs:57-66,93,358` |
| A range measured offline | `hear` renders some bars, with 2 bars of run-up, and measures them | RENDER-4, RENDER-5; `crates/editor/src/listen/hear.rs:222-233` |
| The two sides, from the command line | `m2 listen <song> --with tx.json --wav out.wav` measures both and writes both, as they are | AGENT-7, AGENT-46; `apps/m2/src/listen.rs:437-463` |
| Safe outputs | New files only, never through a link, removed on failure | AGENT-47; `apps/m2/src/listen.rs:563-612` |
| A render beside playback | A song without plugins can render on slow, low-priority threads while it plays | RENDER-1; `crates/editor/src/render.rs:49-50`; `crates/server/src/export.rs:521-528` |
| Playing ready-made sound | The engine can play finished frames over the song (a game's sound effects) | GAME-63; `core/runtime/src/take.rs:118-153` |

**What is missing.** Nothing matches loudness. The player has **no monitor volume at all** (I searched `core/play`, `core/runtime` and `crates/server`). Nothing is blind. Two finished files can't be compared in one step. A reference track ([gap #60](../../gaps.md)) is related, and this note doesn't close it.

## The design

### One shared engine, and what stays where

| Part | Where it lives | Why there |
|---|---|---|
| **The match**: two measured sides in, two gains or a reason out. No audio in it | new `crates/editor/src/compare.rs`, beside `listen` | The server and `m2` both use this crate already |
| **The pair**: renders both sides of the same bars, measures them, hands over the sound if asked | the same file, through `hear_with_mix` | One way to render a range, one meter |
| **The trial**: hidden order, answers, chance | the same file, no I/O | Tests can run it with a known order |
| **The monitor gain** | `core/runtime/src/engine.rs` and `core/play` | Only the engine can turn it click-free |
| **The pair player** (step 3) | `core/runtime`, beside `take.rs` | One clock for both sides |
| The pill, its rules, who may press it | stay in `crates/server/src/graph/compare.rs` | They are about the song, not about sound |
| Safe outputs (`Inputs`, `Place`, `NewWav`) | move from `apps/m2/src/listen.rs` to a file both commands use, unchanged | One safety rule, one code |

**Input:** two sides and one range. A side is a revision (one built state of the song) or an audio file. That covers every case: Before and After; a song and a Tx; two versions of a clip or two recorded takes (each is a revision with another one playing); two WAVs.

**Output:**

```json
{"bars": [25, 32],
 "a": {"lufs": -13.8, "true_peak": -1.7}, "b": {"lufs": -12.7, "true_peak": -1.4},
 "match": {"target": -13.8, "gains": [0.0, -1.1]},
 "left_over": -8.3, "approximate": "it played from bar 23…", "moved": null}
```

When it can't match, `match` is null and `why` says it in words. When asked, the pair also comes as sound: in memory for the app, as new files for `m2`.

### The matching rule: what I checked and what I'd change

The earlier proposal was: `T = min(−15, L_A, L_B, L_A + C − P_A, L_B + C − P_B)`. `L` is each side's loudness, `P` its true peak, `C` a ceiling of −1 dBTP. Each side's gain is `T − L`.

**It is right.** The target is never above either side, so no gain is ever positive, so matching can't make anything clip. I applied it to the real pair and measured the files again: −15.0 and −15.0 LUFS.

**But it does more than V needs.** The −15 turns *both* sides down, so opening V would make your song quieter than when you just press play. For V, I recommend `T = min(L_A, L_B)`: the quieter side plays exactly as in the song, and only the louder one is turned down. The two sides end up equally matched either way. On the real pair: −13.8 and −13.8 LUFS.

The ceiling and the −15 are useful for *files* that leave music2 (many pairs at one level, room for an MP3's peaks). So the shared function takes both as options, `target` and `ceiling`, both off unless asked.

| Case | What happens | Why |
|---|---|---|
| One side is silent, under 0.4 s, or all under −70 LUFS | No gain. "Not matched: Before is silent here" | The meter gives no number (`Measures.lufs` is `None`). A gain made from nothing could be huge |
| A range under 3 s | Matched, and says "short: a rough match" | One loud hit decides it. In the test song the difference was 1.2 dB over bar 25 alone and 0.6 dB over bar 29 |
| Any other range | Matched over exactly those bars, and says which | The answer depends on the bars: 0.5 dB over bars 17–32, 1.5 dB over bars 25–28. **No one number is right for the whole song** |
| Loud parts and quiet parts | Matched by the loud parts | The meter leaves out what is 10 dB quieter than the rest. If the change is *only* in a quiet bar, loop that bar |
| Under 0.2 dB apart | No gain. "Same loudness" | Too small to change a choice |
| The change is itself only volume | Matched, and says **"Only louder: 2.0 dB"** | Matching removes the whole change, so V would seem broken. Found by taking one matched side from the other: almost nothing is left (under −40 dB) |
| One track turned up | Matched as a whole mix | You then hear the new *balance*, which is the real question |
| The tempo or meter changed (`moved`) | V matches as usual. The blind compare plays one after the other, never "the same place" | The same bars are at other seconds |
| Clipped sound, or a broken number in it | Says so. A broken number: not matched | A gain can't repair it |

A meter is not an ear. Two sides at the same LUFS can still *feel* different in loudness, most of all when one has much more bass. The UI says "Matched", never "equal".

### V in the app (step 1)

**V flips at once, always.** It never waits for a measurement.

1. You press V. Before plays, as today.
2. Meanwhile music2 renders both sides of the range offline, one after the other, on low-priority threads. The pill says **Matching…**
3. When done, the gain is set. If the quieter side is playing, nothing changes. If the louder one is, it glides down over half a second and the pill turns to **Matched**. From then on each flip carries its gain, over 10 ms, so there is no click.

| Question | Answer |
|---|---|
| Which bars? | The loop, when it is on. Else 8 bars from the bar you're in when you press V. Kept while the pill is open, and measured again if you move the loop. A loop over 3 minutes isn't matched, and says so |
| With what muted? | Your mute and solo, as you hear it (as `--as-heard`). M and S close the pill already (`web/src/lib/compare.ts:169`), so they can't change under it |
| Can I turn it off? | Yes: click **Matched** in the pill. It is remembered on this computer for every song (`~/.music2/settings.json`). Off, the pill still tells you "1.1 dB louder" |
| What does it cost? | Both sides of these 8 bars took 6 to 11 s here (a debug build on a Linux server, measuring every track; V needs only the mix). **Not timed on a Mac yet**: step 1 does that. Memory: one more engine for that time, 195 MB for our biggest test song on Linux ([measured](../step7/build-notes.md)) |
| If I press V again on the same change? | The numbers are kept in memory while the song is open, by both sides, the range, and the mutes. No second wait |
| If I close the pill first? | The measuring stops |
| A song with plugins? | **Step 1 doesn't match it, and says so.** An in-app render would pause playback to borrow your plugins (RENDER-1). Step 2 runs `m2 compare` as its own process instead; the app already ships `m2` (`apps/music2-desktop/tauri.conf.json:79`) |

**Where the gain sits.** After the song's block and before the metronome (`core/runtime/src/engine.rs:782`). So the click isn't turned down. Every meter keeps showing the song's true level, as they read the song's own output, before this gain (TAP-5, TAP-6). At 0 dB it copies the sound bit for bit, as a mute's gain does today. It goes back to 0 dB when the pill closes, however it closes. An offline render has no such message to receive.

`POST /api/graph/compare` takes an optional `match` (true or false). The `compare` event and the open song's `comparing` gain `match`: its state, bars, both measurements and gains. Agents can read these, as every read.

### The blind compare (step 3)

⇧V opens a small card, **Blind compare**, with the pair the pill would play. The song stops; the card plays.

**It can't be done by flipping the live song.** A live flip has small signs of its own: a tail that rings over, a held note that doesn't start again (RENDER-26a), a meter that jumps. So the card renders the pair first, holds both sides in memory, and plays them on **one clock**. V moves between them at the same place in the loop, with a 10 ms crossfade. The wait is honest: "Getting both sides ready…".

| | **Which do you like?** | **Can I hear it?** (sound engineers call it ABX) |
|---|---|---|
| You hear | 1 and 2, order drawn again each try | 1, 2 and X. X is one of them, drawn again each try |
| You answer | 1, 2, or **No preference** | "X is 1" or "X is 2". Not sure? Guess: that is what the numbers expect |
| Tries | 4 | 8, set before you start |
| At the end | "You chose After 3 times of 4, once no preference" | "7 of 8 right. Guessing gets 7 or more about 4 times in 100" |
| It never says | that After is better | that there is no difference |

**Honest chances for "Can I hear it?"**

| Right | Guessing does this well or better | If you truly hear it 9 times in 10, you pass |
|---|---|---|
| 5 of 5 | 3.1% | 59% |
| **7 of 8 or more** (the pass mark) | **3.5%** | **81%** |
| 9 of 10 or more | 1.1% | 74% |
| 12 of 16 or more | 3.8% | 98% |

- **Below 7 of 8** the card says: "This doesn't show that you heard it. It doesn't show that you can't." Someone who hears it 3 times in 4 passes only 37% of the time.
- **Stopping early.** The test ends by itself once the result can't change: the 7th right answer, or the 2nd wrong one. You can stop at any time; the result is then "not finished", with no claim. It never offers "a few more tries" after a miss: trying until you pass always works in the end.
- **Liking has a chance too.** The same side 4 times out of 4 happens 1 time in 8 by guessing. The card says so. It is a small nudge, not a proof.
- **Doing it again** is fine, and the card says "third time for this pair".
- The card can't hide a change you *recognise*. If you know the After has more metal and you hear metal, you know. That is why the first question is about liking, not proof.
- An unmatched pair can't be blind: the volume would give it away. The card says why, and offers "Can I hear it?" at the true levels, saying so in the result.

**Keeping the secret.** The server draws the order from the operating system's random source (`getrandom`, which the desktop app uses already). It keeps it in memory only, until the last answer. Until then:

| Place | What it shows |
|---|---|
| The card and its page code | 1, 2, X, the try number. No name, no side, no waveform. The page never receives the mapping |
| Every event, and every read, an agent's too | `comparing: {"blind": true, "try": 3, "of": 8}` |
| The pill | Closed. Its `after` isn't told |
| Meters, loudness, scopes, pictures | Silent: the pair doesn't go through the song |
| The gains and the loudness of each side | Hidden till the end. They would tell which side was louder |
| Undo's label | "Undo Claude: busier break", as it always is: it says nothing about 1 and 2 |
| Logs, file names, files on disk | Nothing written before the end |
| How long an answer takes | The same for both: both sides are loaded |

This protects a person from their own expectations. It is **not** a lock: a program with full control of your computer could record the output and work it out.

**What is kept.** One small file for each finished test, in the song's `.music2/compare/`. That folder is this computer's only, and git ignores it (FMT-20). It holds the song's two states by hash, the bars, the levels and gains, the kind of test, the order, your answers, the date, and a note if you write one. No sound. It is never uploaded and is no part of the song. **Forget** deletes it.

### Agents

An agent may prepare, never answer.

| An agent may | An agent may not |
|---|---|
| Run `m2 compare` on a Tx, two versions, two files | Press V, open the blind card, or answer (403, AGENT-11) |
| Ask: `m2 compare <song> ask like "is the busy break better?"`. A card shows **Open** and **Not now**, as `m2 point`'s note does (AGENT-6). It never plays by itself | Read the order before the end |
| Read finished results: `m2 compare <song> results --json` | Write or change a result, or turn it into an edit by itself |

The result changes nothing in the song. The musician still keeps or undoes. Agents' edits don't have to wait during a blind test, since both sides are already rendered.

### The command line (step 2)

```
m2 compare <project> --with <tx.json | -> [--bars 25-32] [--as-heard] [--wav out.wav] [--target -15] [--ceiling -1] [--json]
m2 compare <a.wav> <b.wav> [--wav out.wav] [--target -15] [--ceiling -1] [--json]
```

Step 3 adds `ask` and `results`. Step 4 adds `--clip <clip> --versions <a>,<b>`, and `--blind` to the forms above.

```
$ m2 compare last-light --with more-metal.json --bars 25-32 --wav break.wav
bars 25-32, 14.5 s
before  -13.8 LUFS, peak -1.7 dBTP   gain  0.0 dB   break.before.wav
after   -12.7 LUFS, peak -1.4 dBTP   gain -1.1 dB   break.after.wav
matched at -13.8 LUFS. Approximate: it played from bar 23.
Nothing was played, and the song is as it was.
```

| Topic | Rule |
|---|---|
| Files written | `out.before.wav` and `out.after.wav`; from two files, `out.a.wav` and `out.b.wav`. New 24-bit files, every AGENT-47 check, none inside the song. Without `--wav`, none |
| `m2 listen` | Doesn't change. Its files stay unmatched, bit for bit. Whoever wants the true levels uses it |
| `--blind` (step 4) | Writes `out.1.wav`, `out.2.wav` and `out.key.json`. The report leaves out each side's numbers and says "don't open the key until you have answered". Who prepares it can cheat; that can't be prevented |
| Two files | Each measured whole. Another sample rate is fine: each keeps its own |
| Cost | Its own process at low priority, in the same one-at-a-time queue as `m2 listen` (AGENT-7) |

| Exit | When |
|---|---|
| 0 | Done. Also when only measuring, and no match is possible: the report says why |
| 1 | It failed, or `--wav` was asked and no match is possible. No file is left |
| 2 | A word it doesn't take (AGENT-41). Nothing written |

It never exits 3 (busy): it writes nothing into the song, so it waits for no one but another listen.

### What it doesn't touch

The song's format: no new field, no new file in the song. Exports. The web: `@music2/web` plays finished songs and has nothing to compare. Plugins: nothing new is asked of one.

## Foundation and options

| Piece | | Why | Step |
|---|---|---|---|
| The match function | Foundation | Everything else reads its answer | 1 |
| The monitor gain in the engine | Foundation | V needs it. A reference track would too | 1 |
| Matched levels on V, songs without plugins | Foundation | The whole point, in the smallest form | 1 |
| `m2 compare` with a Tx or two files | Foundation | The same answer for agents; owner's decision | 2 |
| Matched V for songs with plugins | Foundation | Else V is fair only for some songs | 2 |
| Measuring as soon as an agent's change lands, so V is ready | Optional | Faster, but renders for changes you never compare. Decide after step 1 is timed on a Mac | after 1 |
| The blind card, both questions | Optional | Useful alone; V works without it | 3 |
| An agent's `ask`, `results` | Optional | The card works without agents | 3 |
| Versions, takes, a Tx not yet landed, two files in the card | Optional | More ways in, no new engine | 4 |
| `--blind` files | Optional | For a listener without music2 | 4 |

## Alternatives

| Instead | Why not |
|---|---|
| A separate listening player outside music2 | The first proposal. You'd leave the song, export, and come back. The owner chose one engine for both |
| Turn the quieter side **up** | It could clip, and V would be louder than your song |
| Always −15 LUFS on V | Your song would drop each time you open V. Kept as an option for files |
| Match by the live meter as you listen | Free, and works with plugins. But it knows nothing until you've heard a whole loop of each side, and the first flip is the one that decides. It could be a fallback if step 2's own process is too slow |
| Match moment by moment, like a compressor | It would flatten the very dynamics the change made |
| Put a gain in the master for the compare | It writes into the song. V must never do that (AGENT-3) |
| Add `--match` to `m2 listen` | `m2 listen` has one input and one meaning: the true sound. Two files don't fit it, and a matched file could be taken for a real one |
| A blind test by live flips | Tails and held notes give the side away |
| Only the ABX test | It answers "can I hear it", which is rarely the question in music |
| An online listening test with other people | Uploads sound, and needs a server. Not for music2 |

## Phases

Each is one pull request, useful alone. In each, the rule comes first, then the tests, which must fail, then the code.

**1. Matched levels on V.** The match function; the engine's monitor gain; the measuring beside playback; the pill's word and its click; the setting. Songs without plugins.
Tests first: every row of the matching table, by number; gain 0 changes no bit; every way the pill closes puts the gain back; a flip while measuring is as quick as today; a browser suite for the pill; timing on a Mac.

**2. `m2 compare`, and V for songs with plugins.** The command, matched files, the moved output code; the app runs its own `m2` for a song with plugins.
Tests first: the outputs' safety tests of `m2 listen` run on it too; the files measured again; exit codes; `m2 listen`'s files unchanged.

**3. The blind card.** The pair player; both questions; hidden order; the local record; `ask` and `results`.
Tests first: the mirror test (below); the chances against the exact formula; no answer by an agent; one clock.

**4. More pairs.** Two versions of a clip from the Playground (VER-6), two takes (VOX-1), a Tx an agent prepared, two files; `--blind` files.
Tests first: each makes the pair that playing it for real makes, bit for bit.

### Rules the pull requests would add

Drafts only; `docs/architecture.md` is not edited by this note. The ids are the next free ones today.

| Id | Draft | Step |
|---|---|---|
| MON-16 | The engine MAY turn its output down by a monitor gain, never up. It MUST come after every tap and before the click, change no bit at 0 dB, and never reach an offline render. | 1 |
| AGENT-48 | While the Compare pill is open, the louder side MUST play turned down to the quieter one's measured loudness over the range told, unless the musician turned match off. A flip MUST NOT wait for it. Where no fair match exists, it MUST say why and turn nothing down. | 1 |
| AGENT-49 | `m2 compare` MUST measure two sides over the same bars, and with `--wav` write them matched, under AGENT-47. It MUST play nothing and leave `m2 listen`'s files as they are. | 2 |
| AGENT-50 | Until a blind test ends, no route, event, log, meter, title or file MAY tell which side is which. | 3 |
| AGENT-51 | A blind test's result MUST say the question, the tries and the chance of guessing it, and MUST NOT say that a side is better. A test stopped early claims nothing. | 3 |
| AGENT-52 | Results MUST stay in `.music2/compare/`: never in the song, never sent. Only the musician answers; agents read finished ones. | 3 |

AGENT-3 and AGENT-11 get a sentence each: what the pill tells, and that a blind answer is the musician's. TB rows for the pill and the card go into [taste.md](../step8/taste.md).

## Dependencies

- **Inside music2:** nothing has to be built first. It uses V (AGENT-3), the listen meter (AGENT-7) and the render beside playback (RENDER-1), all in 0.6.1.
- **Outside programs:** none new. Plugins are measured with the ones you have.
- **The other three notes** (a note's own pitch, outside vocals, sampling and slices): it needs none of them, and none needs it. If outside vocals come first, step 4's "two takes" uses their takes list instead of the comp's. If a note's own pitch or slices come first, nothing changes: a side is a built song, whatever is in it.
- **The listening study with agents** stays apart. It needs the unmatched files of `m2 listen`, which don't change.

## Risks

| Risk | What we'd do |
|---|---|
| Measuring takes too long on a Mac, and you've decided before it is ready | Time it in step 1, on the owner's Mac, on three songs. If it is over about 5 s for 8 bars: measure when an agent's change lands |
| It disturbs playback | Low-priority threads, as a bounce beside playback today. The existing playback gates run with a compare going |
| The offline number isn't what plays: at a loop's start, live has the tail of the loop's end | A test compares both on every example song. Over 0.3 LU on one: render the loop twice and measure the second time round |
| "Matched" is read as "equally loud to me" | The pill's hover says "by the meter". The guide says it too |
| You flip before it is matched, and judge | The pill says Matching… until it is. A turn of the louder side is always shown, never silent |
| The gain stays on after a crash of the page | It lives with the pill in the server, and the pill closes with its window's socket (AGENT-3) |
| A leak in the blind test | The mirror test. It covers new routes and events by itself, as it reads everything sent |
| People treat 7 of 8 as proof | The words say the chance, each time. "Guessing" is named first |
| It becomes a study tool and grows | The card has two questions and no settings but the bars |

## Acceptance tests

| Done | Must happen | Checked by | Who |
|---|---|---|---|
| A song and the same song | Both sides the same bits; gain 0.0; "Same loudness" | `cargo test`, `m2 compare` | machine |
| The Last Light pair's numbers (as numbers, not audio) | Gains 0.0 and −1.1 dB; with `--target -15 --ceiling -1`, −1.2 and −2.3 dB | unit test of the match | machine |
| Matched files measured again | Within 0.2 LU of each other, no peak above the original's | `m2 listen <file>` in a test | machine |
| A side is silent, 0.3 s long, or has a broken number | No gain; the reason in words; exit 1 with `--wav`, no file left | tests | machine |
| A change that only turns the master up 2 dB | "Only louder: 2.0 dB"; almost nothing left over | test | machine |
| V pressed while it measures | As quick as V today, on the same machine | the server gates | machine |
| Playback while it measures | No more late blocks than without | `m2-gates`, on a Mac | machine |
| Gain at 0 dB; pill closed in all of its ways | Live equals the export, bit for bit (RENDER-33) | bit identity tests | machine |
| Every old song and fixture | Renders the same bits as before the change | the existing render tests, unchanged | machine |
| Export, bounce, `m2 render`, `m2 listen` with the pill open and matched | The same bits as with it closed | test | machine |
| The metronome during a turned-down side | Its level doesn't change | engine test | machine |
| Offline loudness against live, on every example | Within 0.3 LU | test with the live tap | machine |
| **The mirror test**: one scripted blind test, run twice with opposite orders | Every event, answer, log line and file name is the same until the end, but for times | server test | machine |
| An agent opens, answers or reads the order | 403, or `blind: true` alone | routes test | machine |
| An impulse at a known frame, 10 flips, one loop | Both sides on the same frame each time; the loop never restarts | engine test | machine |
| Chances shown | Equal to the exact formula for every score of 8 | unit test | machine |
| `--wav` names an input, a link or a file that is there; the change doesn't build | Exit 1, no file replaced, none left behind | AGENT-47's tests, run on `m2 compare` | machine |
| The change moves the tempo | The report says `moved`; the blind card plays one side after the other | tests | machine |
| No network, no file in the song, nothing plays unasked | True for the app and `m2 compare` | tests with a scratch home | machine |
| Flip V on the real pair, match on and off | No click; it feels as quick as today; the glide isn't annoying | the owner | **ears** |
| Three real changes, matched | "Matched" feels fair, bass-heavy ones too | the owner | **ears** |
| One full blind test of each kind | You can't tell the sides by anything but the music. The words are clear | the owner | **ears** |

## Effort

The lines are guesses from what is there: today's pill is about 465 lines of code (server, page and button) and 329 of server tests; `m2 listen` is 1,412 and 1,328.

| Step | Code | Tests | An agent's time | The owner's time |
|---|---|---|---|---|
| 1. Matched V | ~750 | ~750 | 2½ to 3½ hours | ~30 min: try the build on your Mac, listen, say if it feels right |
| 2. `m2 compare`, plugins | ~650 | ~700 | 2 to 3 hours | ~10 min: one song with plugins |
| 3. The blind card | ~1,500 | ~1,300 | 4 to 6 hours | ~45 min: one test of each kind, and the words |
| 4. More pairs | ~600 | ~600 | 2 to 3 hours | ~20 min |

**How the agent's time was got.** Writing is the small part: step 1 is about 20,000 tokens of code, tests and docs, about 80,000 with reading and rewriting, so about 10 minutes. The rest is waiting: `ci/check.sh --pr` takes 20 to 23 minutes here and step 1 needs about three, plus about 45 minutes of smaller builds and tests, plus 16 minutes in the merge queue. Step 3 is more: it adds a screen, so about five full checks and the browser suites.

**What makes it unsure.** The Mac timing in step 1 (a slow result adds the "measure when it lands" work, about an hour). Plugins in their own process in step 2. How many times you want the card's look changed in step 3. Your listening sets the date, not the building.

## What it doesn't do

- It doesn't judge. It never says a side is better, and never picks one.
- It doesn't change what V compares: still only the newest change, made outside the app (gaps.md:499). It doesn't show Before in the views (gaps.md:498).
- It doesn't load a reference song (gap #60). The monitor gain is half of what that needs.
- It doesn't master or normalise anything.
- It doesn't run the agents' listening study, and it puts no AI in the app.
- It doesn't send, share or publish a result.

## Questions for the owner

1. **Is matching on when you first press V?** I recommend **yes**, with one click to turn it off, remembered. A fair compare should be what you get without knowing about it.
2. **Is V allowed to be unmatched for songs with plugins until step 2?** I recommend **yes**, with the pill saying so. Waiting would make step 1 about twice as big.
3. **Do we build the blind card (step 3) after steps 1 and 2, or decide later?** I recommend **decide after you've used matched V for a week**. Matching may be all you need.
4. **May an agent put a "blind compare?" card on your screen?** I recommend **yes**: small, never plays, with Not now, as pointers work today.
