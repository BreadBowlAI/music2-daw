# Interchangeable vocals: a singing synth, a singer and a guide on one phrase

| | |
|---|---|
| **Status** | proposed, 2026-12-22: nothing is built; the owner reviews it first |
| **Written** | 2026-12-22, from `main` at fe740e51 (music2 0.6.1). It changes nothing in [design.md](design.md), the accepted vocals note |
| **Serves** | gap #25's takes from separate recordings. It gives gap #48 (`m2 credits`) the facts a voice needs. Gaps are in [gaps.md](../../gaps.md) |

**In short**
- **For a song:** one line of the lead can be sung by a singing synth, a real singer or your own guide voice. You swap them on the same bars, with the same effects, at the same loudness.
- **The synth stays outside music2.** You own it and run it. A phrase goes out as files (notes, words, tempo, a backing track). A WAV comes back. music2 calls no service and contains no voice.
- **Takes** sit in the audio clip, as **versions** already sit in a notes clip. One plays, the others wait, and one Undo goes back.
- **Each take says where it came from:** whose voice, which tool, which licence, and whether the singer agreed.
- **A take says when it is old:** "2 notes and 1 word changed since this take". It still plays.
- **It can be tried today with no code.** Phase 0 is that trial, on one line of Last Light. Your ears decide if we go on.
- **Try Synthesizer V Studio 2 Pro first.** OpenUtau, which is free, is the fallback. No large singing synth we found is a CLAP plugin, so files are the way in.
- **Nobody has judged any of these voices for this song.** Claude can't hear them. The prices and licences below were read on the web on 2026-12-22.

## Words used here

| Word | Meaning |
|---|---|
| **Phrase**, **take** | One sung line (its notes, words and place), and one recording of it by any voice |
| **Guide**, **dry** | A rough voice that shows how the line goes, not for release; a sound with no effects on it |
| **Voicebank** | The voice a singing synth uses, sold or shared by its maker, with its own licence |
| **MusicXML** | A file format for written music. It carries notes and words |
| **LUFS** | A measure of how loud a sound seems. 1 LU is 1 dB |

## What you can do with it

1. **Fix the line people can't make out.** "last train home" in Last Light's second chorus is in bar 52. You try three voices on bars 51 to 52 and pick by ear. The harmonies, the reverb and the rest of the song don't move.
2. **Write with a synth, release with a singer.** The synth sings your melody tonight. Next month a singer records over it. Their takes land in the same clip, and the synth waits as a guide.
3. **Change a word late.** You change "home" to "tonight". The synth take says it is old. You send the phrase out again, and the new take sits beside the old one.

## What exists today

### In music2 (checked in the code at fe740e51)

| Part | Today | Where |
|---|---|---|
| Words on notes | **None.** A note is `pitch`, `start`, `length`, `velocity`, and refuses any other field. No file in `core`, `crates`, `apps` or `web/src` has the word "lyric" | `core/song/src/lane.rs:146`, [FMT-8](../../architecture.md#strictness) |
| MIDI out | One notes clip, from the clip's start, with the tempo: **Export as MIDI…** in its menu. No words: the reader skips them and the writer has none. No MusicXML, in or out | `crates/editor/src/midifile.rs:279`, `crates/editor/src/smf.rs:7`, `web/src/components/SongTimeline.tsx:2816` |
| Audio in | WAV or FLAC, copied into `assets/`, never written over ([FMT-14](../../architecture.md#assets-and-hashes)). `m2 import … --track --at` places it. It lands **on top**: the old clip plays too | tried, see below |
| Takes of a voice | Only the passes of **one loop recording**, in one file. The clip's Takes menu moves the clip to another pass ([MON-11](../../architecture.md#monitoring-overlays-and-mute-in-song)) | `crates/editor/src/take.rs:302` |
| Comping | Only across those passes ([VOX-1 to VOX-7](../../architecture.md#vocals)). A comp finds its pieces by their file, so two files never mix | `crates/editor/src/comp.rs`, `crates/editor/src/clips.rs:718` |
| Versions | Notes clips only ([VER-1 to VER-6](../../architecture.md#a-clips-versions)). An audio clip is refused in words | `crates/editor/src/clips.rs:825`, `core/song/src/lane.rs:292` |
| Where a file came from | A note beside it, `assets/<file>.json` ([LIB-7](../../architecture.md#library)): a pack's name and licence, or "yours". A synth's WAV is "yours", and the web export says "no licence on record (your own)" | `crates/editor/src/library/samples.rs:999`, `crates/editor/src/web.rs:52` |
| Loudness | `m2 listen` measures a track or a file on its own (BS.1770, the standard way) | `crates/editor/src/listen.rs`, `crates/editor/src/library/preview.rs:363` |

### The hand route, tried on 2026-12-22

Claude ran the music2 half of phase 0 on a throwaway copy of Last Light's remake (from the public research branch), with music2 0.6.1. The stand-in for a synth was the old voice itself, turned down 7 dB. **No synth was run and nobody listened.** These are measures.

| Step | What happened |
|---|---|
| Split the vocal half a beat before bar 51, and at bar 53 | The loudness stayed at −15.5 LUFS. The peak moved by 0.1 dB at most |
| Delete the middle, import the WAV at bar 50, trim it to fill the hole | Worked. The WAV lined up with the song from its bar |
| Match its loudness | 8.8 dB of clip volume (the clip's old 1.85, plus the 7 taken off) gave −15.5 LUFS again |
| Undo all seven edits | Every file of the song had its first bytes back. The WAV stayed in `assets/` |

One number matters for the design. Turning the clip up by 2.8 dB (from 6 to 8.8) raised the track by only **1.3 dB**. The vocal's compressor and de-esser answer to level, which would explain it. In a second copy with the vocal's effects taken out, the same 2.8 dB raised it by 2.8 dB. So a take must be matched **before** the effects. Matching after them would change how hard they work on each voice.

### The tools outside

All read on 2026-12-22. Prices are from shops and change often. "Not found" means we looked and saw nothing, not that it can't exist.

| | Synthesizer V Studio 2 Pro | ACE Studio 2 | VOCALOID6 | OpenUtau, with DiffSinger voices | VoiSona Song |
|---|---|---|---|---|---|
| **Price** | $99 at [one shop](https://www.pluginboutique.com/products/17506-Synthesizer-V-Studio-2-Pro), $179 at [another](https://www.native-instruments.com/en/pricing/synthesizer-v-studio-2-pro). Pay once. The first shop includes one voice: Liam, Mo Xu or Mai 2. Prices differ by country (€106 there) | $398 [once](https://www.pluginboutique.com/product/1-Instruments/140-Vocal-Synth/15411-ACE-Studio-2-0-Artist-Lifetime-License), with cloud credits for two years. More credits cost more | $225 [at a shop](https://www.pluginboutique.com/product/1-Instruments/64-Virtual-Instruments/14002-VOCALOID6). 31-day trial | Free, MIT licence. Each voice has its own terms | [Free to try](https://voisona.com/song/download/). Price not confirmed |
| **Mac / Linux** | Mac yes. Linux [no, dropped in version 2](https://forum.dreamtonics.com/t/why-was-linux-support-removed-from-synthesizer-v-studio-2/1172) | Mac yes. Linux not found | [macOS 14 to 26](https://www.vocaloid.com/en/vocaloid6/specs/). Linux not listed | [Both](https://github.com/openutau/OpenUtau/releases). The Mac build is for Apple chips only | Mac yes. Linux not found |
| **Plugin kinds** | VST3, AU, AAX, ARA. No CLAP found | VST3, AU, AAX, through its bridge. No CLAP found | VST3, AU. No CLAP listed | None of its own (see below) | VST3, AU. No CLAP found |
| **Reads** | [MIDI and MusicXML](https://sv2.docs.dreamtonics.com/en/project). Its docs say English words come in better from MusicXML | [MIDI, MusicXML, UFData](https://docs.acestudio.ai/project/file-management/import-files). Words in MIDI: [yes from MuseScore](https://acestudio.ai/blog/musescore-acestudio-integrate) | MIDI, VPR, VSQX. MusicXML isn't listed | MIDI and MusicXML, both with words; also UST, USTX, VSQX, UFData | Not confirmed |
| **Gives** | [WAV](https://sv2.docs.dreamtonics.com/en/render) | [WAV](https://docs.acestudio.ai/export), 44.1 or 48 kHz, 24-bit | WAV | WAV | Not confirmed |
| **Scripts** | [JavaScript and Lua](https://resource.dreamtonics.com/scripting/), inside its editor | Not found | Not found | No command line in its source | Not found |
| **Selling a song** | Allowed, with no cap on income. [Its terms](https://dreamtonics.com/terms) set limits on how a voice is credited. Lite voices: no | [Most voices yes](https://docs.acestudio.ai/voice-licenses), with a PDF certificate. A few need a third party's licence | [Yes for Yamaha's own voices](https://www.vocaloid.com/en/support/faq/703). Others: read each one | **Each voice differs.** Some are free for any use, some non-commercial, [some sell a commercial licence](https://nebm.gumroad.com/l/vvhyg) | [Terms](https://www.voisona.com/static/pdf/en/terms.pdf) not read closely |

**What we couldn't confirm:**
- Dreamtonics' terms and manual pages refused our reader, so we saw them only as text in search results. Read the terms yourself before you buy.
- We don't know if trial output may be released. Another company's licence for a Synthesizer V 2 voice [seems to forbid it](https://ec.crypton.co.jp/download/pdf/eula_AHSSV2.pdf) (in Japanese, read as a search extract). So treat every trial take as throwaway.
- ACE Studio's page doesn't say what happens to songs when a subscription ends. We found no terms for the well-known English DiffSinger voices. A [forum user](https://forum.dreamtonics.com/t/can-synthesizer-v-import-midi-files-with-lyrics-in-them-karaoke-files/1096) found that words landed on the wrong notes in an older Synthesizer V. What we say of OpenUtau's words is from its source code. Nothing was run.

**CLAP.** music2 hosts CLAP only, by the owner's choice (gap #33). We found small CLAP singing synths, among them [a plugin built on OpenUtau](https://github.com/BoBeR76/OpenUtau-DAW): Windows only, and GitHub shows no licence for it. None is a base to build on now.

### Which to try, and what a singer needs

**First: Synthesizer V Studio 2 Pro.** It runs on a Mac and is paid once. It reads both formats, has a 14-day trial (7 days for each voice), and its terms allow songs for sale. We chose it on these facts, **not on its sound**. For an experimental-pop lead, try two or three English voices and pick by ear.

**Fallback: OpenUtau.** It is free, and it reads words from both formats. It needs a Mac with an Apple chip, or Linux. The work is in the voice: find one whose licence allows a song for sale, and keep a copy of that licence. ACE Studio comes third: it seems capable, but it costs more, and its makers advise staying online.

**A human singer** needs four things. The phrase folder of phase 2 makes the first two:

1. **To sing to:** a guide mix with no lead and one empty bar in front (here, bars 50 to 53), the words, and the melody as notes or a guide voice. Tell them the tempo, the key and the range: 132 beats a minute, F# minor, A3 up to E4.
2. **How to send it back:** dry, mono, 24-bit WAV at 44.1 or 48 kHz, starting where the guide starts.
3. **What to try:** one plain take, one close and quiet, one bigger.
4. **A written agreement:** what they are paid, that you may release and edit it, and how they are credited. If they write words or melody, they are a co-writer. Singers' own listings ran from [about $40 for a guide vocal](https://www.airgigs.com/) to [about $500 a song](https://soundbetter.com/profiles/): two sites on one day, not a study.

### Whose voice it is

1. **No copy of a real singer without their written yes.** That covers cloning, and picking a voice because it passes for a famous one. Some US states have laws on this now, such as Tennessee's ELVIS Act and California's AB 1836 and AB 2602 (we read about these second-hand). A national law, [the NO FAKES Act](https://www.govtrack.us/congress/bills/119/s4591), had passed only a Senate committee when we read. This isn't legal advice.
2. **Only a named voice with a licence you can point to,** credited by its own name, as its maker asks.
3. **Shops may ask.** Blogs say Spotify is testing credits for AI-made parts, set through your distributor. We didn't find Spotify's own page. Ask your distributor before release.

## The design

One idea holds it together: **a phrase is a notes clip, a take is a version of an audio clip, and only files cross between music2 and a voice.**

```
melody clip ──> phrase folder ──> a synth, or a singer ──> WAV ──> a take in the vocal's clip
(notes+words)   (files, words)    (outside music2)                 (with its source and level)
```

### Words on notes

A note gains one optional field, `lyric`:

```json
{"pitch": "C#4", "start": 2.5, "length": 0.75, "lyric": "win-"},
{"pitch": "B3", "start": 3.25, "length": 0.5, "lyric": "dow"}
```

- It holds one word or one syllable: 1 to 40 characters, no spaces at its ends and no control characters. A final `-` means the word goes on in the next note. A `-` alone holds the last syllable over this note.
- It moves, copies, splits and waits in a version with its note, because it is part of the note.
- **Nothing that makes sound reads it.** A synth in music2 plays the same with or without it.
- `format` stays 1. The field is written only where used, so every old song keeps its bytes. An older music2 can't read a lane that has one. It says so and plays the rest ([FMT-9](../../architecture.md#strictness)).

### Takes on an audio clip

An audio clip gains the optional field a notes clip has, `versions` ([VER-1](../../architecture.md#a-clips-versions)):

```json
{"id": "w6ph1pbj", "start": 199.5, "length": 8.5,
 "asset": "last-train-synth.wav", "hash": "9f2c3a1be07d44c1", "offset": 1.59, "gain_db": 8.8,
 "fade_in": 0.01, "fade_out": 0.02,
 "versions": [
   {"name": "original", "sound": {"asset": "hush.wav", "hash": "4a4335d1f1d58763", "offset": 68.86, "gain_db": 1.85}},
   {"name": "synth 1", "by": "Claude"}
 ]}
```

| Part | Belongs to | Fields |
|---|---|---|
| The **frame** | the clip, shared by every take | `id`, `start`, `length`, `fade_in`, `fade_out` |
| The **sound** | each take | `asset`, `hash`, `offset`, `gain_db`, `reverse`, `pitch`, `warp`, `render`, `sung` |

- Exactly one take has no `sound`: it plays, and its sound is the clip's own fields. So nothing is written twice.
- The clip stays on its lane, **so the lane's effects, sends and automation never change with the voice.** The compiler, the engine, export and `m2 listen` never read a waiting take, as [VER-2](../../architecture.md#a-clips-versions) says for notes.
- The app calls them **Takes**. The file and `m2` say `versions`, so there is one mechanism with one set of acts: `add`, `play`, `star`, `rename`, `remove`, `keep`.

**What an edit does while takes wait** (VER-4's rule, for audio):

| Edit | What happens |
|---|---|
| Move, copy, duplicate, paste | Every take goes along |
| Drag an edge | Every take's `offset` moves by the same time in the song, so each keeps its place |
| Volume, reverse, Follow tempo, Find notes | Changes the take that plays |
| Split, join, comp a range | Refused: "Keep one version first" |

So the order is: split the phrase out of the long vocal first, half a beat early so a first consonant has room, then add takes to that piece. The old take still plays straight through the splits.

**Loop passes stay as they are.** A take can itself be a loop recording. Its menu then shows two groups, **Takes** and **Passes of this recording**. A comp made of several clips isn't one take. Comp it on a spare track with no effects, bounce that track, and add the result.

### Adding a take

`add` on an audio clip takes a WAV or FLAC, or another audio clip of the song (a singer recorded on a spare track). In one undo step it:

1. brings the file into `assets/`, as any import does;
2. lines it up: the file starts at a named place, the lead-in bar's start when it comes from a phrase folder. A clip of the song keeps its own place;
3. **matches its loudness.** It measures both takes dry over the clip's bars and sets the new take's `gain_db` so the two are equal. `--as-is` turns this off. After that it is plain clip volume, and nothing changes it again;
4. writes the source record, before the song names the file ([WRITE-1](../../architecture.md#the-two-write-primitives));
5. lets it wait, or plays it with `--play`.

If the clip is shorter than 1 second or a take is silent there, the measure isn't reliable. Then the level is left alone and the answer says so. A file that ends before the clip does is allowed: the rest is silence, and the list says where it stops.

### Where a take came from

The facts go in the file's note, `assets/<file>.json`, so they follow the file into every clip and copy of the song:

```json
{"from": {"voice": {
   "kind": "synth",
   "name": "the voicebank's name", "tool": "Synthesizer V Studio 2 Pro 2.3.0",
   "license": "Dreamtonics terms", "terms": "https://dreamtonics.com/terms", "read": "2026-12-22",
   "credit": "as its maker asks", "release": "no: made with the trial",
   "settings": "breath 0.2, no vibrato"}},
 "phrase": {"clip": "melody/notes:k3f9q2zt", "at": 200, "bpm": 132, "notes": ["the phrase as it was sent"]}}
```

- `kind` is `synth`, `singer` or `guide`. A singer's record has `consent` ("written, 2027-01-10") in place of `tool` and `settings`.
- Every field but `kind` and `name` may be left out. Then the list says "licence: not written down". It never guesses.
- Never in it: a fee, an address, a phone number or a path on your disk. The song folder may be shared, and the details form says so.
- Notes are written once today. One new act may correct a voice's record, or add one to a file of yours. It never touches a pack's note, and a pack's note never replaces a voice's (LIB-7 lets it replace "yours").
- The web export reads it: "a voice: *name*, licence …" in place of "no licence on record (your own)", and a warning when `release` says no. It warns and never blocks.

### When the phrase changes

`phrase` in the record is the line as it was sent. music2 compares it with the melody clip now. The mark is **worked out each time, never stored**, and it never stops a take from playing.

| What changed | What it says |
|---|---|
| A pitch, a start, a length or a word | "2 notes and 1 word changed since this take" |
| The melody clip moved against the take | "The melody is 1 bar later than this take" |
| The tempo over the phrase, when the take doesn't follow it | "The tempo changed: 132 to 128" |

Changes smaller than 1/1000 of a beat don't count, and neither does velocity. If the melody clip is gone, it says so. With no phrase in the record it says nothing, and the details say why.

### The phrase folder

**Export for a singer…** on a notes clip, or `m2 phrase export`, writes one new folder in the songs folder's `Exports`:

| File | What it is | Who reads it |
|---|---|---|
| `phrase.musicxml` | Notes, words, tempo, meter | Synthesizer V, ACE Studio, OpenUtau, score programs |
| `phrase.mid` | The same, with each word as a MIDI lyric event | VOCALOID6, and everything else |
| `words.txt` | The words on one line | You, to paste or to sing |
| `guide.wav` | The song over those bars, without the lanes you leave out | A singer, and your ears in the synth |
| `phrase.json` | The phrase as sent, where the files start, and the clip's id | music2, when the take comes back |

- Every file starts at the same place: **one empty bar before the phrase**. A "b" or an "s" starts before the beat, and that bar gives it room. The guide goes on one bar after it.
- No UST, USTX, SVP or VPR. Each belongs to one program, and OpenUtau reads the two above. Phase 0 tests both files in the real tool. If one loses words, the fallback is to type them once from `words.txt`.

### In the app

- The clip's right-click menu has **Add a take…** (pick a file) and **Takes** (the list, a tick on the one that plays). Each row shows its name, its voice, and "old" if it is stale. Choosing one is one undo step, as today's Takes menu is. **Details…** shows a take's source record as a small form.
- A clip with takes shows the playing take's name and a small count. Nothing else is drawn on the arrangement.
- In Notes, **Words…** takes a typed line and lays it over the selected notes in order. The words show on the notes.

### On the command line, and for agents

Everything new in the app has an `m2` form, and its route is open to agents ([AGENT-8](../../architecture.md#agents)):

```
m2 versions <song> add <clip> <name> --wav take.wav [--start 50] [--phrase <folder>]
            [--source source.json] [--as-is] [--play]
m2 phrase   <song> words  <clip> "I can see your win- dow from the last train home"
m2 phrase   <song> export <clip> [--without signal,choir] [--to <folder>]
m2 source   <song> <asset> [<source.json> | -]        read a file's record, or correct a voice's
```

`play`, `star`, `remove`, `rename`, `keep` and `list` stay as they are. An agent can prepare a phrase, bring a take in, measure it and write its record. **It can't say which take is better**, and `m2` never runs a synth.

**The engine, the web and plugins:**
- **Web:** a web export carries the playing take's sound and not the waiting ones: it collects each clip's own `asset` (`crates/editor/src/web.rs:276`). The lane file goes as it is, so the names of waiting takes are in it. Remove them first if a name is private.
- **Engine and plugins:** nothing new. Choosing a take is an ordinary change of a clip, as choosing a loop pass is today. If a good CLAP singing synth appears, music2 can host it as an instrument, and Bounce makes its WAV.

### New contract rules (drafts; the pull request that builds each adds it)

| Id | In one line |
|---|---|
| VER-1, 2, 4 | Changed to say "a notes clip or an audio clip", with the two tables above |
| VER-7 | An audio clip's version holds a sound; the frame is the clip's; exactly one version has no sound, and it plays. Moving an edge moves every version's offset by the same song time |
| VOX-60 | Adding a take places its file at a named song place, in one undo step, and by default matches its dry loudness over the clip |
| VOX-61 | A voice's file has a source record; it holds no path, fee or contact, and unknown facts are said to be unknown. One named act corrects it; a pack's note never changes |
| VOX-62 | A note may hold a `lyric`; nothing that makes sound reads it |
| VOX-63 | A phrase folder's files all start at one place, one bar before the phrase, and the same song writes the same bytes |
| VOX-64 | MIDI files carry words both ways: a lyric event at a note's start is that note's `lyric` |
| VOX-65 | A take made from a phrase says in words what changed since; the mark is worked out, never stored, and never stops it playing |

## Foundation and options

| Piece | Kind | Why | Phase |
|---|---|---|---|
| A trial by hand | Foundation | It is the cheapest answer to "is this worth it?" | 0 |
| Takes on an audio clip | Foundation | A singer, a synth and a guide all need it, with or without a synth | 1 |
| Source record | Foundation | Without it, in a year nobody knows whose voice is in the song | 1 |
| Matched level | Foundation | The louder voice tends to win a comparison, and the compressor would treat each voice differently | 1 |
| Words on notes, the phrase folder | Foundation | The one way out that every tool and every singer can use | 2 |
| Stale marks | Foundation, small | A phrase will change after its take | 3 |
| Comp across takes: a line from two voices, joined as [VOX-4](../../architecture.md#vocals) joins passes | Optional | Wait until someone needs it | 4 |
| A phrase from a recorded voice's **Find notes** | Optional | Last Light's vocal is audio with no melody clip. Its found notes could make one | 4 |
| The Playground (⌥P) for audio takes | Optional | It would loop the bars while you flip. The menu does the job first | 4 |
| A script for Synthesizer V that opens a phrase folder | Optional | A bridge for one tool. It only saves clicks | 4 |

## Alternatives

| Alternative | Why not |
|---|---|
| Host the synth as a plugin | The large ones we found have no CLAP version, and hosting VST3 or AU was refused by the owner (gap #33) |
| Put a singing voice inside music2 | It would need a trained voice model. AI stays outside, and a good voice is years of someone else's work |
| Keep words in a file beside the lane, or out of music2 | A file drifts from the notes at the first edit or split. With no words at all, you type them again at each export, and music2 can't say that a word changed |
| One track for each voice, muted | Works today, but each track has its own copy of the effects. They drift apart, and then you compare effects and not voices |
| Join all the voices into one long file, as a loop recording has | It fits comping as built, but it copies audio, forces one sample rate, and loses each file's own source record |

## Phases

Each phase from 1 on is its own pull request, useful alone, with its tests written first. Phase 4 is the options, each only when asked for.

### Phase 0: the trial, with no code

Line: "I can see your window from the last train home", bars 51 to 52, in a **copy** of Last Light. "Claude" below means any agent you ask.

1. **Claude** copies the song folder and works only in the copy. It writes `phrase.musicxml`, `phrase.mid` and `words.txt` by hand from the line's 11 notes, with one empty bar in front. It makes the guide too: `m2 listen <copy> --bars 50-53 --tracks <all but the voices> --wav guide.wav`. (Tried: it works.)
2. **You** install the synth's trial and open `phrase.musicxml`. Look: are there 11 notes, each with its own syllable, at 132 beats a minute? Then try `phrase.mid`. Write down what each one lost. **This tells us which format phase 2 should trust.**
3. **You** pick an English voice. Listen to the line alone and fix any word that sounds wrong. Change nothing else.
4. **You** export a dry WAV, one voice, starting at the project's start, 48 kHz and 24-bit if it offers them. Keep the licence page or its PDF.
5. **Claude** puts it in the copy, as tried above: split, delete, import, trim. To match them it measures both lines dry, in a second copy whose vocal track has no effects, and sets the clip volume. Then it checks that every other clip is unchanged.
6. **Two friends** who haven't seen the words each hear the chorus once, one with the old voice and one with the new. They write down the words. Then each hears their voice alone and writes again. (The full song comes first: after the line alone, they would know the words.)
7. **You** hear both choruses, not told which is which. As a separate question from the words: which would you keep? The doubles in `choir` still sing the old voice under both. Leave them the first time. Then mute them in **both** and listen again.

**Go or stop.** If one voice fails, try one more, then stop. The owner decides, by ear:

| What you find | What we do |
|---|---|
| The words are clearer, and you would keep the take | Go: phases 1, 2 and 3 |
| The words are clearer, but the voice is wrong for the song | Build phase 1, and use the synth as a guide for a singer |
| Clear alone, lost in the mix | The voice isn't the fault. Work on volume, the de-esser and what covers the voice, before any code |
| No better with two voices | Stop phases 2 and 3. Phase 1 still stands, for a singer |

### Phases 1 to 3, then options

| Phase | What is in it | Useful alone because |
|---|---|---|
| **1. Takes with a source and a matched level** | `versions` on audio clips, `add` from a WAV or a clip, the source record, `m2 source`, the web export's words, the Takes menu and its details | Any two recordings swap on one phrase |
| **2. Words and the phrase folder** | `lyric` on a note, Words… in Notes, words in and out of MIDI, the MusicXML writer, the guide, `m2 phrase` | A phrase goes to any singer, synth or score program |
| **3. Old takes say so** | The comparison, and its words in the menu and in `list`. It needs 1 and 2 | You never release a take of last week's melody by mistake |

## Dependencies

- **In the repo:** the versions code (`crates/editor/src/versions.rs`), the MIDI code (`midifile.rs`, `smf.rs`), LIB-7's notes, the loudness code. No new crate: MusicXML is written as text, and only written. New app screens follow the taste guide.
- **Docs:** each phase updates [Audio](../../guide/audio.md) or [Versions](../../guide/versions.md) and the generated command pages.
- **Other notes proposed the same day.** None is needed. If *matched and blind comparing* comes first, phase 0's step 7 can use its blind mode, and `add` its loudness step. *Per-note expression* also adds an optional field to a note, so the second one in settles the order of the fields in the file. *Sampling and slices* changes nothing here.
- **Outside:** a synth you buy, a singer you pay, and their terms. music2 builds and tests with neither: the tests use sounds music2 makes itself.

## Risks

| Risk | What we'd do |
|---|---|
| The synth sounds wrong for this song | Phase 0 finds out before any code. Stop is a good answer |
| Someone writes a false or empty record, or terms change | music2 can't check it. It says "not written down", keeps the date the terms were read, and never claims a right |
| An old way to edit drops the waiting takes | One table (VER-4) and one test for each edit, as was done for notes |
| Loudness match isn't what the ear wants: a breathy voice can measure equal and seem quieter | It is a start. The volume is yours, and `--as-is` exists |
| Many takes fill the disk | Each phrase is small: a 7-second mono take at 48 kHz, 24-bit is about 1 MB. Clearing out unused files is gap #18, and it must then count waiting takes as used |

## Acceptance tests

| What is done | What must happen | Checked by | Who |
|---|---|---|---|
| Every example song is read, written and rendered, before and after | The same bytes and the same bits | the lane tests in `core/song`, `ci/pr.sh renders` | machine |
| A song gets waiting takes and words | It renders the same bits as without them | a test beside `waiting_versions_render_the_same_bits` | machine |
| A take is added, played, and the first played again | The clip's playing fields are the first ones, exactly; each is one undo step | an editor test | machine |
| A 48 kHz take and a 24 kHz take of one click track are swapped | The click lands on the same frame, give or take one | a render test | machine |
| The same sound, 7 dB quieter, is added | Both takes measure the same dry, within 0.1 LU | an editor test | machine |
| Each edit in the table is made while takes wait | It does what the table says, or refuses in words | one editor test each | machine |
| A phrase folder is written twice, and its files read back | The same bytes; every file starts at the same place; the same notes and words, with bars that add up in the MusicXML | an editor test | machine |
| One note and one word change | "1 note and 1 word changed since this take", and the audio is the same | an editor test | machine |
| A voice's file goes into a web export | Its name and licence are in the list | `web` tests | machine |
| Takes are added, chosen and undone in the app | The menu, the name and Undo agree | a browser suite, beside `e2e/comp.mjs` | machine |
| Both files are opened in the chosen synth | 11 notes, 11 right syllables, 132 beats a minute | phase 0, then once for each release of that tool you use | a person |
| Two friends write the words before seeing them | More right words with the new voice than with the old | phase 0, step 6 | **ears** |
| Takes are swapped while the chorus loops | No click, and they seem equally loud | phase 1's try build | **ears** |
| The owner is asked "would you keep it?" | A yes or a no | phase 0 | **ears** |

## Effort

Lines are guesses from pull requests of the same shape. #142 (versions for notes) was 805 lines of code and 466 of tests, and #84 (comping) was 828 and 623. The commits on each ran over about 1 h 10 and 1 h 20.

| Phase | Code / tests, in lines | Agent time | Your time |
|---|---|---|---|
| 0 | none | about 15 min, in two parts | 2 to 3 hours: install, type, choose, export. Then 30 min of listening, with two friends |
| 1 | 1,300 / 900 | about 3 hours | 30 min with a try build |
| 2 | 900 / 700 | about 2.5 hours | 30 min: open both files in your synth |
| 3 | 350 / 300 | about 1.5 hours | 5 min |
| 4 | 300 to 800 each | 1.5 to 2.5 hours each | 15 min each |

**How we got it:** lines × #142's pace (1,271 lines in 70 minutes), plus an hour a phase for two full checks (20 to 23 min each) and one merge queue (16 min). Writing is a small part: phase 1's 2,200 lines are about 3 minutes of typing for an agent. The rest is reading, building and fixing tests.

**What makes it unsure:** phase 1 touches every edit of an audio clip, so it could grow by half. How each synth reads MusicXML is unknown until phase 0. Your time sets the date: the trial and the listening can't be hurried or handed to an agent.

## What it doesn't do

- It doesn't run, download, buy or bundle a singing synth, and it sends nothing anywhere. It doesn't clone, change or check a voice, write words or melodies, or judge a take. It isn't legal advice.
- It doesn't read MusicXML or a synth's own project (UST, USTX, SVP, VPR), or line words up with audio. Tune, Find notes, loop takes and comping stay as they are.

## Questions for the owner

| # | Question | Recommendation |
|---|---|---|
| 1 | Run phase 0 with Synthesizer V's free trial, before any code? | **Yes.** It costs an evening. Buy only if you'd keep a take, then export it again with the bought version |
| 2 | May a note hold a word, as an optional field? | **Yes.** It is the one place where words can't drift from the notes |
| 3 | Build phase 1 even if the synth disappoints? | **Yes.** A real singer needs it just as much |
| 4 | When a voice has no licence or no consent written down, should an export stop, or warn? | **Warn.** music2 can't know the truth, and a block would teach people to type anything |
