# What music2 can't do yet

**In short**
- What a musician or an agent may look for in music2 and not find yet, and what to use today.
- Each line names its gap by number (#39). The full list has every detail, and the small loose ends:
  [What music2 can't do yet](https://github.com/BreadBowlAI/music2-daw/blob/main/docs/gaps.md), in music2's repo.
- An agent: look here before you tell someone music2 has no such thing, and before you look long for it.

A gap's number stays the same everywhere, in the full list and here.

## Sounds

| You may look for | What music2 has today | Gap |
|---|---|---|
| An acoustic piano, strings, brass, woodwinds, real guitars: instruments made from recordings | None comes with music2. Its keys are modelled from how the real ones work: an electric piano, an organ and a clavinet ([Sounds and effects](sounds.md)). Packs of recorded instruments are made, and come from the library once it is live | #39 |
| Something that writes notes for you: a chord progression, a rhythm | Note effects play an arpeggio, chords or echoes from the notes you write, as they play ([Note effects](sounds.md#note-effects)); none writes notes into a clip | #62 |
| A convolution reverb: the sound of a real room, from a recording of it | The Reverb of `@m2/effects` | #55 |
| A Sampler that plays a sample backwards, or stops at an end point | The Sampler plays each sample forwards, to its end | #22 |
| Pitch correction that follows a melody you draw, or Humanize | Tune moves a voice onto the song's key ([Tune a voice](audio.md#tune-a-voice)) | #50 |
| VST3 and AU plugins | CLAP plugins only: not planned ([CLAP plugins](plugins.md)) | #33 |

## Playing, notes and the arrangement

| You may look for | What music2 has today | Gap |
|---|---|---|
| The pitch wheel, the mod wheel or the sustain pedal recorded into a clip | The sustain pedal plays live only | #24 |
| A tool to draw a note's bend in Notes | A bend is written in the lane file, and Notes shows it as a line ([Bend a note](code.md#bend-a-note)) | #65 |
| MIDI learn: a knob of your controller tied to a knob in the app | Not yet | #56 |
| A macro knob: one knob that turns several | Not yet | #57 |
| Automation that curves between its points, or a point's value typed | Straight lines between points | #14 |
| A tempo that speeds up or slows down smoothly | Tempo changes in steps, on the ruler | #58 |
| A key change part way through a song | One key for the whole song | #16 |
| A loop or a vocal sliced at its hits, each slice on a key | Not yet | #52 |
| A clip launcher, as Ableton's Session view | The timeline | #61 |
| Bars dragged to move them | Cut and paste, or `m2 sections move` ([Sections](sections.md)) | #23 |

## Mixing and files

| You may look for | What music2 has today | Gap |
|---|---|---|
| A reference track: a finished song beside yours, to compare | Not yet | #60 |
| An MP3 or AIFF brought in | WAV and FLAC only | #18 |
| An export as MP3 or AAC, of a range, at another bit depth | A 24-bit WAV of the whole song, stems as WAVs, the notes as MIDI ([Export](songs.md)) | #36 |
| Stems of a song that plays plugins | Stems of a song with no plugin | #36 |

## Computers and updates

| You may look for | What music2 has today | Gap |
|---|---|---|
| music2 on Windows, an Intel Mac or Linux on ARM | A Mac with Apple silicon, and Linux on x64 ([Install and run music2](install.md)) | #44 |
| The app updating itself, or saying a newer one is out | A new release is downloaded by hand | #45 |
| `m2` typed alone on a Mac | Its whole path: `/Applications/music2.app/Contents/MacOS/m2` | #42 |

## For agents

| You may look for | What music2 has today | Gap |
|---|---|---|
| `m2` commands to change a track's instrument or its id, with the app closed | With the app open, `m2 call` reaches each one ([The local API](api.md)). With it closed: add a track with the new instrument (`m2 add-track`), move the clips onto it (`m2 clips`), then delete the old track, and add its effects again: they go with it | #37 |
| A JSON Schema of the API, or an MCP server | `m2 routes --json`: every route, its words and an example body | #38 |
