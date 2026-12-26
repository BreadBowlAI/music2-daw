# A fair before and after: matched loudness, then blind

**In short**
- Louder almost always sounds better for a second. So a change that only made the song louder can win when you press V, even if it made the music worse.
- **Matched levels:** V stays one key and as quick as today. music2 measures both sides and turns the louder one down, so you judge the music and not the volume.
- **On the command line, for agents:** `m2 compare` measures the same way. It can write both sides matched, as they are, or both, and says every gain. It can also write them with no names, in random order, for a listener outside music2. It plays nothing.
- **Later:** a blind compare in the app, the same two sides with their names hidden. It waits until matched V has been used for a while.
- Matching is a turn of your **monitor**, like the volume knob on your speakers. It is never in the song, an export, a bounce or an ordinary `m2 listen`.
- When a fair match isn't possible (silence, a sound too short), music2 says so and plays the sides as they are.
- One shared engine does the measuring and matching, for the app and for `m2`. No AI is in it, nothing is uploaded, nothing plays by itself.

**Status:** the owner accepted the direction on 2026-12-22, with four answers and seven more demands ([at the end](#the-owners-decisions)). This page has them all. **Steps 1 to 3 may be built:** the shared match, `m2 compare`, matched V. Each is its own pull request. The blind card waits. Nothing is built yet.

Code is cited at main `fe740e51` (0.6.1). Rule ids are [the contract's](../../architecture.md). **Nobody has judged any of this by ear**, and the agent that wrote this note can't hear. It claims no sound is better than another.

## What you can do with it

The examples use bars 25 to 32 of a test song, *Last Light*. An agent put a busier metal part in the break.

1. **Judge a busier part fairly.** Today V plays the busier break 1.1 dB louder than the old one, so it has an advantage before you listen. With match on, both play equally loud. Now the question is only: is the busy part good?
2. **Let an agent check its own work.** Before it changes your song, it runs `m2 compare` on its idea: is it really different, or only louder? It can hand two files without names to another agent that can hear, and read the answer without having told which is which.
3. **Choose between two mixes you exported.** Yesterday's file is louder than today's. `m2 compare yesterday.wav today.wav --wav pair.wav` writes two new files at the same loudness, for any player you like.
4. **Later: find out if you really hear it.** An agent says it "cleaned up the low end". You can't tell if you hear it or want to hear it. Press ⇧V and pick **Can I hear it?** After 8 tries it says "7 of 8 right. Guessing gets this far about 4 times in 100".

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
| **The order**: which side is 1 and which is 2, drawn at random | the same file, no I/O | Tests can run it with a known order. The blind card uses it later |
| **The monitor gain** | `core/runtime/src/engine.rs` and `core/play` | Only the engine can turn it click-free |
| **The pair player** (with the blind card, later) | `core/runtime`, beside `take.rs` | One clock for both sides |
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

Each gain is also given beside the side it belongs to, never folded into its numbers: `lufs` and `true_peak` are always the song's own.

When it can't match, `match` is null and `why` says it in words. When asked, the pair also comes as sound: in memory for the app, as new files for `m2`.

### The matching rule: what I checked and what I'd change

The earlier proposal was: `T = min(−15, L_A, L_B, L_A + C − P_A, L_B + C − P_B)`. `L` is each side's loudness, `P` its true peak, `C` a ceiling of −1 dBTP. Each side's gain is `T − L`.

**It is right.** The target is never above either side, so no gain is ever positive, so matching can't make anything clip. I applied it to the real pair and measured the files again: −15.0 and −15.0 LUFS. (A side that is over 0 dBFS *by itself* is another matter: see the table.)

**But it does more than V needs.** The −15 turns *both* sides down, so opening V would make your song quieter than when you just press play. For V, I recommend `T = min(L_A, L_B)`: the quieter side plays exactly as in the song, and only the louder one is turned down. The two sides end up equally matched either way. On the real pair: −13.8 and −13.8 LUFS.

The ceiling and the −15 are useful for *files* that leave music2 (many pairs at one level, room for an MP3's peaks). So the shared function takes both as options, `target` and `ceiling`, both off unless asked.

| Case | What happens | Why |
|---|---|---|
| One side is silent, under 0.4 s, or all under −70 LUFS | No gain. "Not matched: Before is silent here" | The meter gives no number (`Measures.lufs` is `None`). A gain made from nothing could be huge |
| A side with quiet parts is turned far down | Its gain is found by asking the meter what it reads at that gain, not by a subtraction | The meter leaves out what is under −70 LUFS. Quiet parts turned under that no longer count, so the side reads louder than its loudness plus the gain: 2.2 LU louder in one test |
| A side is all under −70 LUFS once turned down (the other side is that quiet, or a very low `target` or `ceiling` was asked) | No gain. "Not matched: After is too quiet to measure once it is turned down" | The meter gives no number to match by |
| A range under 3 s | Matched, and says "short: a rough match" | One loud hit decides it. In the test song the difference was 1.2 dB over bar 25 alone and 0.6 dB over bar 29 |
| Any other range | Matched over exactly those bars, and says which | The answer depends on the bars: 0.5 dB over bars 17–32, 1.5 dB over bars 25–28. **No one number is right for the whole song** |
| Loud parts and quiet parts | Matched by the loud parts | The meter leaves out what is 10 dB quieter than the rest. If the change is *only* in a quiet bar, loop that bar |
| Under 0.2 dB apart | No gain. "Same loudness". With a `target` or a `ceiling` that one of them is over, both are matched as any two are | Too small to change a choice. What is asked for is a limit |
| The change is itself only volume | Matched, and says **"Only louder: 2.0 dB"** | Matching removes the whole change, so V would seem broken. Found by taking one matched side from the other: almost nothing is left (under −40 dB) |
| One track turned up | Matched as a whole mix | You then hear the new *balance*, which is the real question |
| The tempo or meter changed (`moved`) | V matches as usual. The blind compare plays one after the other, never "the same place" | The same bars are at other seconds |
| A side with samples over 0 dBFS | It goes down until none is, the other side with it, and it says so. `T` also stays under `L − S`, where `S` is the side's loudest sample in dBFS, when that is over 0 | What is over 0 dBFS is cut off when it plays or is written, so that side would read quieter than was said: 3.8 LU quieter in one test. V turns down as the files do |
| A broken number in a side | Not matched, and says so | A gain can't repair it |

**Quiet parts and the meter's gate.** `T − L` is exact while everything that counts stays over −70 LUFS, as in any finished song. Below that, taking a side down takes parts out of what the meter counts. So the match keeps the meter's own blocks (one number for each tenth of a second) and asks them what the side reads at a gain, in the code `m2 listen` measures with. It takes off what is still over `T` and asks again, until nothing is. No second render. On our Linux server that took 0.1 ms for two sides of 3 minutes, and 6 ms at most for two of an hour.

**Then it is read back.** Those gains are worked out from the sound as rendered. A file holds it rounded to 24 bits, and starts at the range's first bar, where the render's meter had heard what comes before. Both differences are far too small to hear, but a steady part right at the gate can count in one reading and not in the other, and the whole then reads up to several LU louder or quieter. So each side is turned and rounded in memory, just as its file will be, and the meter reads that. When both are within 0.05 LU of `T`, as in any finished song, the gains stand. When not, `T` becomes the quieter one of what the two *files* read at the highest gains they may have, and each side goes down to it step by step, read back at each. Twelve steps at most; then it isn't matched, and says that part of that side is right at the gate. What it says each side reads is what was read back. V uses the same gains.

What it can't do:

- Two gains can read the same loudness, when a part goes under the gate between them. The one that turns the side down less is taken. So a very quiet song and a louder copy of it may be matched a few dB off the copy's own change, though both read the same.
- A steady part right at the gate can still count in the song's own loudness and not in its raw file's, or the other way round. A side's own numbers are the render's, as `m2 listen` says them.

A meter is not an ear. Two sides at the same LUFS can still *feel* different in loudness, most of all when one has much more bass. The UI says "Matched", never "equal".

### V in the app (step 3)

**V flips at once, always.** It never waits for a measurement.

1. You press V. Before plays, as today.
2. Meanwhile music2 renders both sides of the range offline, one after the other, on low-priority threads. The pill says **Matching…**
3. When done, the gain is set. If the quieter side is playing, nothing changes. If the louder one is, it glides down over half a second and the pill turns to **Matched**. From then on each flip carries its gain, over 10 ms, so there is no click.

| Question | Answer |
|---|---|
| Which bars? | The loop, when it is on. Else 8 bars from the bar you're in when you press V. Kept while the pill is open, and measured again if you move the loop. A loop over 3 minutes isn't matched, and says so |
| With what muted? | Your mute and solo, as you hear it (as `--as-heard`). M and S close the pill already (`web/src/lib/compare.ts:169`), so they can't change under it |
| Can I turn it off? | Yes: click **Matched** in the pill. It is on until you do. Your choice is remembered on this computer for every song (`~/.music2/settings.json`). Off, you hear both sides as they are, and the pill still tells you "1.1 dB louder" |
| What does it cost? | Both sides of these 8 bars took 6 to 11 s here (a debug build on a Linux server, measuring every track; V needs only the mix). **Not timed on a Mac yet**: see [below](#measuring-before-you-press-v). Memory: one more engine for that time, 195 MB for our biggest test song on Linux ([measured](../step7/build-notes.md)) |
| If I press V again on the same change? | The numbers are kept in memory while the song is open, by both sides, the range, and the mutes. No second wait |
| If I close the pill first? | The measuring stops, and nothing it found is used |
| A song with plugins? | **Step 3 doesn't match it, and says so:** `Not matched: this song uses plugins`. An in-app render would pause playback to borrow your plugins (RENDER-1). Step 5 runs `m2 compare` as its own process instead; the app already ships `m2` (`apps/music2-desktop/tauri.conf.json:79`) |

**Where the gain sits.** After the song's block and before the metronome (`core/runtime/src/engine.rs:782`). So the click isn't turned down. Every meter keeps showing the song's true level, as they read the song's own output, before this gain (TAP-5, TAP-6). At 0 dB it copies the sound bit for bit, as a mute's gain does today. It goes back to 0 dB when the pill closes, however it closes. An offline render has no such message to receive.

`POST /api/graph/compare` takes an optional `match` (true or false). The `compare` event and the open song's `comparing` gain `match`: its state, bars, both measurements and gains. Agents can read these, as every read.

### An old number can never touch new sound

A measurement takes seconds. In that time you may flip, close the pill, move the loop, or get another change. So each one carries a **ticket**: this opening of the pill (a number used once), both sides' revisions, the bars, and what was muted.

| Rule | |
|---|---|
| A result is used only if its ticket is still the one that is open, all of it | Else it is dropped. The server checks it at the moment of use, on the one thread that opens and closes the pill, so nothing can change in between |
| Closing the pill ends its ticket | Opening it again makes a new number, also for the same pair |
| The gain travels with the side | A flip sends the engine the new sound and its gain in one message. A gain can't land on the other side, or on the next song |
| A kept number is found by content | Both sides' content, the bars, the mutes, and the version of music2 and its packs. Change any and it isn't found |
| When in doubt, 0 dB | No ticket, no gain |

### Measuring before you press V

If music2 measured as soon as a change lands, the first flip could already be matched. **We don't decide this now. We time it on a Mac first** (step 4).

| Measured | Why |
|---|---|
| Time to measure both sides of 8 bars, and of the whole song | Is it done before you'd press V? |
| Late blocks while the song plays, with and without it | It may never make the sound crackle |
| Processor time and memory for each change that lands | Agents can land many changes a minute, and most are never compared |
| How often the bars it guessed are the bars V asks for | A wrong guess is wasted work |

Two commands time it (gate G14, [`crates/gates/README.md`](../../../crates/gates/README.md)):

```sh
cargo run -p m2-gates --release -- compare
cargo run -p m2-gates --release -- realtime --reference 50 --minutes 1 --beside compare
```

The last row needs no clock. V measures the loop when one is on, so there a guess is right until the loop moves. With no loop it measures 8 bars from where you press V, so while the song plays a guess is nearly always wrong. Without a loop, only the idea below can help.

- **One idea to test with it:** keep each side's loudness in small steps (the meter already works in 0.4 s steps), so one measurement of a longer stretch answers for any bars inside it. Then moving the loop needs no new wait.
- **Where:** GitHub's Mac for numbers that can be repeated, on three songs. It has no real speakers and no other apps, so **the owner's Mac has the last word**.
- **Yes only if** the first flip is matched most of the time, and there is not one more late block. The numbers and the decision are written here.
- The ticket rule holds for it as for any other: a result for a change that is no longer the newest is dropped.

### The blind compare (later)

**Not to be built yet.** The owner decides after using matched V. The design is kept here so that steps 1 to 3 leave room for it.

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

An agent works alone with `m2 compare`: make a change, compare it with the song as it is, read the numbers, send two files to something that can hear, and only then land the change. No window has to be open. In the app, an agent may prepare, never answer.

| An agent may | An agent may not |
|---|---|
| Run `m2 compare` on a Tx, two versions, two files | Press V, open the blind card, or answer (403, AGENT-11) |
| Later, with the blind card: suggest one, `m2 compare <song> ask like "is the busy break better?"`. A small card shows **Open** and **Not now**, as `m2 point`'s note does (AGENT-6). It covers nothing, goes away with one click, and never plays by itself (the owner's decision) | Read the order before the end |
| Later: read finished results: `m2 compare <song> results --json` | Write or change a result, or turn it into an edit by itself |

The result changes nothing in the song. The musician still keeps or undoes. Agents' edits don't have to wait during a blind test, since both sides are already rendered.

### The command line (step 2)

```
m2 compare <project> --with <tx.json | -> [--bars 25-32] [--as-heard] [output] [--json]
m2 compare <a.wav> <b.wav> [output] [--json]

output:  --wav out.wav [--levels matched | raw | both] [--target -15] [--ceiling -1]
         --wav out.wav --blind --key <file> [--levels matched | raw]
```

The blind card, when it comes, adds `ask` and `results`. Step 6 adds `--clip <clip> --versions <a>,<b>`.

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
| `--levels` | `matched` (the default), `raw` (each side as it is), or `both`: then the raw ones are `out.before.raw.wav` and `out.after.raw.wav`, from the same render. A raw file is bit for bit what `m2 listen --wav` writes |
| **The gains are always said** | `--json` lists every file: its side, `raw` or `matched`, the gain put on it in dB, and its loudness and peak before and after that gain. A matched file is never taken for a raw one |
| `m2 listen` | Doesn't change: its words, its JSON and its files, byte for byte, with a test |
| Two files | Each measured whole. Another sample rate is fine: each keeps its own |
| Cost | Its own process at low priority, in the same one-at-a-time queue as `m2 listen` (AGENT-7) |

**`--blind`: two files with no names**, for an agent that can hear, or a person without music2. It needs nothing from the blind card.

| | |
|---|---|
| Written | `out.1.wav` and `out.2.wav`. Which is which is drawn from the operating system's random source, again for each run |
| The key | Goes to the file `--key` names: which side is 1, the gains, the loudness of each, the bars, and a fingerprint (SHA-256) of both files, so an answer can be checked against the right pair |
| `--key` must be given, and **not in the folder of the files** | So the folder can be sent as it is, without the answer in it |
| What the report says | The bars, the length, that they are matched, and where the key is. Not which side is which, and no side's own numbers or gain: they would tell |
| The files themselves | The same kind of header, no name or date inside, written one after the other in the order 1, 2 |
| `--levels raw` with it | Allowed. The report and the key say "not matched: the loudness may tell" |
| It can't be matched | No files, exit 1, and the reason. `--levels raw` is offered |

Who makes the pair knows the key. So one agent makes it and another listens. music2 can't check that; it only makes it easy.

| Exit | When |
|---|---|
| 0 | Done. Also when only measuring, and no match is possible: the report says why |
| 1 | It failed, or matched files were asked and no match is possible. No file is left |
| 2 | A word it doesn't take (AGENT-41), or `--blind` without a `--key`, or with one in the files' folder. Nothing written |

It never exits 3 (busy): it writes nothing into the song, so it waits for no one but another listen.

### What it doesn't touch

The song's format: no new field, no new file in the song. Exports. The web: `@music2/web` plays finished songs and has nothing to compare. Plugins: nothing new is asked of one.

## Foundation and options

| Piece | | Why | Step |
|---|---|---|---|
| The match, the pair, the ticket: shared, no screen | Foundation | Everything else reads its answer | 1 |
| `m2 compare`: a Tx or two files; matched, raw, both; `--blind` files | Foundation | Agents that work alone need it as much as V does | 2 |
| The monitor gain in the engine; matched V for songs without plugins; the switch | Foundation | The fair flip | 3 |
| Measuring when a change lands | Decided by the numbers | Faster first flip, but work for changes you never compare | 4 |
| Matched V for songs with plugins | Foundation | Else V is fair only for some songs. Until then the pill says so | 5 |
| Versions, takes, a Tx not yet landed | Optional | More ways in, no new engine | 6 |
| The blind card, an agent's `ask`, `results` | **Waits for the owner** | V may be all that is needed | later |

## Alternatives

| Instead | Why not |
|---|---|
| A separate listening player outside music2 | The first proposal. You'd leave the song, export, and come back. The owner chose one engine for both |
| Turn the quieter side **up** | It could clip, and V would be louder than your song |
| Always −15 LUFS on V | Your song would drop each time you open V. Kept as an option for files |
| Match by the live meter as you listen | Free, and works with plugins. But it knows nothing until you've heard a whole loop of each side, and the first flip is the one that decides. It could be a fallback if step 5's own process is too slow |
| Match moment by moment, like a compressor | It would flatten the very dynamics the change made |
| Put a gain in the master for the compare | It writes into the song. V must never do that (AGENT-3) |
| Add `--match` to `m2 listen` | `m2 listen` has one input and one meaning: the true sound. Two files don't fit it, and a matched file could be taken for a real one |
| A blind test by live flips | Tails and held notes give the side away |
| Only the ABX test | It answers "can I hear it", which is rarely the question in music |
| An online listening test with other people | Uploads sound, and needs a server. Not for music2 |

## Phases

Each is one pull request, reviewed by itself. In each, the rule comes first, then the tests, which must fail, then the code.

**1. The shared match.** The match function, the pair, the ticket, the random order; the safe-output code moves to a file both commands use. Nothing looks or sounds different yet.
Tests first: every row of the matching table, by number; the real pair's numbers; two sides that are the same; `m2 listen`'s words, JSON and files, byte for byte as before the move.

**2. `m2 compare`.** The command, its files, `--levels`, `--blind`; the guide's page for agents.
Tests first: the outputs' safety tests of `m2 listen` run on it too; the files measured again; raw files equal to `m2 listen`'s; the gain of every file in the JSON; the report of a blind run is the same for both orders; exit codes.

**3. Matched V.** The engine's monitor gain; the measuring beside playback; the pill's word, its click and its status; the setting. Songs without plugins.
Tests first: every way a result can be late (below); gain 0 changes no bit; every way the pill closes puts the gain back; a flip while measuring is as quick as today; a browser suite for the pill.

**4. The Mac timing.** The numbers of [Measuring before you press V](#measuring-before-you-press-v), then the decision, then the code if it is yes. The timing itself can run as soon as step 1 is in.

**5. V for songs with plugins.** The app runs its own `m2 compare`.

**6. More pairs.** Two versions of a clip from the Playground (VER-6), two takes (VOX-1), a Tx an agent prepared.
Tests first: each makes the pair that playing it for real makes, bit for bit.

**Steps 2 and 3 are built side by side** once step 1 is in: they touch different files. After step 3 the owner uses it for a while, and says if the blind card is wanted.

### Rules the pull requests would add

Drafts only; `docs/architecture.md` is not edited by this note. The ids are the next free ones today.

| Id | Draft | Step |
|---|---|---|
| AGENT-48 | `m2 compare` MUST measure two sides over the same bars and say the gain that matches them. With `--wav` it writes them matched, raw or both, under AGENT-47, and MUST say each file's gain. It MUST play nothing, and leave `m2 listen`'s words and files as they are. | 2 |
| AGENT-49 | With `--blind`, no name, report, header or order MAY tell which side is which. The key MUST go to another folder than the files. | 2 |
| MON-16 | The engine MAY turn its output down by a monitor gain, never up. It MUST come after every tap and before the click, change no bit at 0 dB, and never reach an offline render. | 3 |
| AGENT-50 | While the Compare pill is open, the louder side MUST play turned down to the quieter one's measured loudness over the range told, unless the musician turned match off. A flip MUST NOT wait for it. Where no fair match exists, or the song has plugins, it MUST say so and turn nothing down. | 3 |
| AGENT-51 | A measurement MUST be used only for the opening of the pill, the two revisions, the bars and the mutes it was made for. Any other is dropped. | 3 |

The blind card's own rules are drafted when it is wanted: no route, event or log tells the order before the end; a result says the chance of guessing it, never that a side is better; results stay on this computer.

AGENT-3 and AGENT-11 get a sentence each: what the pill tells, and that a blind answer is the musician's. TB rows for the pill and the card go into [taste.md](../step8/taste.md).

## Dependencies

- **Inside music2:** nothing has to be built first. It uses V (AGENT-3), the listen meter (AGENT-7) and the render beside playback (RENDER-1), all in 0.6.1.
- **Outside programs:** none new. Plugins are measured with the ones you have.
- **The other three notes** (a note's own pitch, outside vocals, sampling and slices): it needs none of them, and none needs it. If outside vocals come first, step 6's "two takes" uses their takes list instead of the comp's. If a note's own pitch or slices come first, nothing changes: a side is a built song, whatever is in it.
- **The listening study with agents** stays apart. It needs the unmatched files of `m2 listen`, which don't change.

## Risks

| Risk | What we'd do |
|---|---|
| Measuring takes too long on a Mac, and you've decided before it is ready | Step 4: time it on a Mac, then decide about measuring when a change lands |
| It disturbs playback | Low-priority threads, as a bounce beside playback today. The existing playback gates run with a compare going |
| The offline number isn't what plays: at a loop's start, live has the tail of the loop's end | A test compares both on every example song. Over 0.3 LU on one: render the loop twice and measure the second time round |
| "Matched" is read as "equally loud to me" | The pill's hover says "by the meter". The guide says it too |
| You flip before it is matched, and judge | The pill says Matching… until it is. A turn of the louder side is always shown, never silent |
| The gain stays on after a crash of the page | It lives with the pill in the server, and the pill closes with its window's socket (AGENT-3) |
| A late measurement changes the sound of something else | The ticket, and a test for each way to be late |
| An agent sends the key along with the files | `--key` in the files' folder is refused |
| A leak in the blind files | The mirror test: the same run with the order turned round must print the same words. The blind card, later, gets its own |
| People treat 7 of 8 as proof | The words say the chance, each time. "Guessing" is named first |
| It becomes a study tool and grows | The card has two questions and no settings but the bars |

## Acceptance tests

| Done | Must happen | Checked by | Who |
|---|---|---|---|
| A song and the same song | Both sides the same bits; gain 0.0; "Same loudness" | `cargo test`, `m2 compare` | machine |
| The Last Light pair's numbers (as numbers, not audio) | Gains 0.0 and −1.1 dB; with `--target -15 --ceiling -1`, −1.2 and −2.3 dB | unit test of the match | machine |
| Matched files measured again | Within 0.2 LU of each other, no peak above the original's | `m2 listen <file>` in a test | machine |
| A side is silent, 0.3 s long, or has a broken number | No gain; the reason in words; exit 1 with `--wav`, no file left | tests | machine |
| `--levels both` | The raw pair is bit for bit `m2 listen --wav`'s; the matched pair is the raw one times the gain in the JSON | test | machine |
| `m2 listen`, every form it has, before and after step 1 | The same words, JSON and files, byte for byte | test against kept outputs | machine |
| **`--blind`, the mirror test**: one run with each order | The words, the JSON, the names and the headers are the same. Only the sound and the key differ | test with a given order | machine |
| `--blind` run 200 times | Both orders come, about as often | test | machine |
| `--blind` with no `--key`, or one beside the files | Exit 2, nothing written | test | machine |
| **A measurement that comes late**: after the pill closed; after it was closed and opened again; after a newer change; after the loop moved; after a mute; after another song opened; in the middle of a flip | It is dropped. The gain is what the open pair says, or 0 dB | server tests that hold the measurement back | machine |
| A change that only turns the master up 2 dB | "Only louder: 2.0 dB"; almost nothing left over | test | machine |
| V pressed while it measures | As quick as V today, on the same machine | the server gates | machine |
| Playback while it measures | No more late blocks than without | `m2-gates`, on a Mac | machine |
| Gain at 0 dB; pill closed in all of its ways | Live equals the export, bit for bit (RENDER-33) | bit identity tests | machine |
| Every old song and fixture | Renders the same bits as before the change | the existing render tests, unchanged | machine |
| Export, bounce, `m2 render`, `m2 listen` with the pill open and matched | The same bits as with it closed | test | machine |
| The metronome during a turned-down side | Its level doesn't change | engine test | machine |
| Offline loudness against live, on every example | Within 0.3 LU | test with the live tap | machine |
| `--wav` names an input, a link or a file that is there; the change doesn't build | Exit 1, no file replaced, none left behind | AGENT-47's tests, run on `m2 compare` | machine |
| The change moves the tempo | The report says `moved` | tests | machine |
| A song with plugins, V pressed | The pill says it isn't matched and why; the gain is 0 dB | server test | machine |
| The switch turned off, music2 started again | Still off, for every song | test with a scratch home | machine |
| No network, no file in the song, nothing plays unasked | True for the app and `m2 compare` | tests with a scratch home | machine |
| Flip V on the real pair, match on and off | No click; it feels as quick as today; the glide isn't annoying | the owner | **ears** |
| Three real changes, matched | "Matched" feels fair, bass-heavy ones too | the owner | **ears** |
| A blind pair sent to an outside agent that can hear | It can take the files and answer without asking anything back | the owner, with that agent | **ears** |

The blind card gets its own list when it is wanted: the mirror test over every event and answer, both sides on one frame, the chances by formula, no answer by an agent.

## Effort

The lines are guesses from what is there: today's pill is about 465 lines of code (server, page and button) and 329 of server tests; `m2 listen` is 1,412 and 1,328.

| Step | Code | Tests | An agent's time | The owner's time |
|---|---|---|---|---|
| 1. The shared match | ~350 | ~450 | 1 to 2 hours | none |
| 2. `m2 compare` | ~450 | ~600 | 1½ to 2½ hours | ~10 min: send one blind pair to the outside agent |
| 3. Matched V | ~600 | ~700 | 2 to 3½ hours | ~30 min: try the build on your Mac, listen, say if it feels right |
| 4. The Mac timing | ~150 | ~50 | ½ to 1 hour, plus the runs | ~10 min: one command on your Mac |
| 5. Plugins | ~250 | ~250 | 1 to 2 hours | ~10 min: one song with plugins |
| 6. More pairs | ~600 | ~600 | 2 to 3 hours | ~20 min |

**How the agent's time was got.** Writing is the small part: step 3 is about 20,000 tokens of code, tests and docs, about 80,000 with reading and rewriting, so about 10 minutes. The rest is waiting: `ci/check.sh --pr` takes 20 to 25 minutes here and each step needs one to three, plus the smaller builds and tests, plus 16 minutes in the merge queue. Steps 2 and 3 run side by side, so together they take about as long as step 3.

**What makes it unsure.** The engine's gain is on the audio path, where a check that fails costs a whole round. Plugins in their own process. Your listening sets the date, not the building.

## What it doesn't do

- It doesn't judge. It never says a side is better, and never picks one.
- It doesn't change what V compares: still only the newest change, made outside the app (gaps.md:499). It doesn't show Before in the views (gaps.md:498).
- It doesn't load a reference song (gap #60). The monitor gain is half of what that needs.
- It doesn't master or normalise anything.
- It doesn't run the agents' listening study, and it puts no AI in the app.
- It doesn't send, share or publish a result.

## The owner's decisions

Given on 2026-12-22, after reading the first draft.

| Question | Decision | Where |
|---|---|---|
| Is matching on when you first press V? | **Yes**, with a switch that is remembered | V in the app |
| May V be unmatched for songs with plugins at first? | **Yes, for now**, and the pill says so | V in the app; step 5 ends it |
| Build the blind card now? | **No.** Decide after using matched V | Foundation and options |
| May an agent suggest a blind compare on your screen? | **Yes**: a small card that can be dismissed, and never plays by itself. It comes with the blind card | Agents |

| Also asked for | Where |
|---|---|
| The shared matching first | Step 1 |
| `m2 compare` as important as V, for agents that work alone | Step 2, side by side with step 3 |
| `m2 listen` unchanged | The command line; a byte-for-byte test |
| Look into measuring when a change lands; time it on a Mac before deciding | Measuring before you press V; step 4 |
| An old measurement never touches a newer version or a closed compare | An old number can never touch new sound; AGENT-51 |
| Raw and matched both there, with the gains said | `--levels`, and the JSON; the switch in V |
| Random files without names for outside agents, without waiting for the blind card | `--blind`, in step 2 |
