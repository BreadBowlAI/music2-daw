# Last Light / Two Flashes

**In short** — [Play both mixes](Compare.html). Start at **Fifth floor** and listen through **Answer** with looping off. In the remake, the singer gets a line before the drums return after the two bells. I prefer the pause because it gives me a second to wonder whether she has been invited back.

[Master WAV](Two%20Flashes.wav) · [MP3](Two%20Flashes.mp3) · [Words](../Lyrics.md) · [Song code](Last%20Light%20-%20Two%20Flashes/song.ts)

## Listen for the decisions

The offline player starts on the remake. A and B switch on the same beat. **Try blind** hides and shuffles the names until you reveal them. **Loop section** repeats the current passage. Leave it off to hear a transition. Both full songs play at about −15 LUFS, a measure of average perceived loudness. The quieter verse still gets to be quieter. This player is a separate listening aid. The command keeps each file at its actual level.

| Jump | What I changed | What I heard |
|---|---|---|
| 0:07 · Blue seats | Pulled out most of the beat for four bars. Started “I saved” earlier, softened the S sounds and changed the breaths. | The first line feels closer. I still lose consonants in “last ten seconds of your voice.” |
| 0:29 · Hook | Added high strings, small square-wave plucks and a second vocal arrangement. | More movement above the long vowels. The melody still carries most of the emotion. |
| 0:43 · Break | Built six pitched metal and rubber sounds. Rewrote the bass and kick to leave gaps between the sounds. | The short bends leave space for the fragments of “light.” Longer, louder bends kept stealing the line. |
| 1:12 · Fifth floor | Took drums out under the count. Left the last two notes in the open. | The counting has a destination now. |
| 1:27 · Answer | Held back the rhythm section for one more bar. | The second “leave the light on” lands harder. Both versions measured −13.0 LUFS over bars 47–54. |
| 1:41 · Last train | Reduced the metallic hits, brought up the strings and let the sliding lead take over. | The last break sings back the shape of the hook. |

## Replay one decision

[Hear the saved break followed by the busier alternative](Break%20test.mp3). The second take starts at about 0:15. Only the Mercury clips in bars 25–32 change. The raw takes measured −13.8 and −12.7 LUFS. I turned them down by 1.2 and 2.3 dB for this example. I kept the first take.

With the new m2 build, run these commands from the Remake folder. Pick fresh output names on each run. The [proposal](more-metal.json) checks the saved Mercury lane against its original hash. It is a preview and leaves the song alone.

```sh
m2 listen "Last Light - Two Flashes" --bars 47-54 --audio answer.wav --json
m2 listen "Last Light - Two Flashes" --bars 25-32 --with more-metal.json --compare bends --json
```

The second command creates `bends/before.wav` and `bends/after.wav`. An audio-capable agent still has to pass those files to its audio input. I listened to short mono copies at 24 kHz, including an overlapping pass through the entire final render. Stereo checks came from the meters. These later-bar previews warm up for two bars, so they may miss a long tail. The saved song reproduced the accepted previews of bars 24–31 and 47–54 byte for byte. Both full masters were rendered from the start.

| Master | Duration | Integrated loudness | True peak |
|---|---:|---:|---:|
| Last Light | 2:06.27 | −13.8 LUFS | −1.4 dBTP |
| Two Flashes | 2:05.36 | −14.0 LUFS | −1.2 dBTP |

The tempo is 132 BPM throughout. The remake has a shorter fade. The player adds silence at the end of the shorter file for synchronized looping. The downloadable masters retain their original levels and durations.

## What still gets in the way

1. **Voice.** The new phrasing is easier to follow in places, but the singer still sounds like a machine shaping vowels. I would first try a different performance of the same words over the same backing. That would separate the effect of the voice from the arrangement. The current result cannot establish which model or DAW feature limits the song.
2. **Editable sounds.** Each metal hit refers to an offset in a WAV. Named slices with shared start and end points would let an agent adjust one attack across a whole part and then audition the change.
3. **Comparisons.** The player handles blind switching and loudness matching separately. A reusable comparison tool could accept two saved previews, randomize their order, remember a preference by bar range, and retain both the raw gain and playback gain. Each preference would apply to the particular passage and listener.

I wrote the new singing and percussion sources outside the DAW in Python with NumPy. In a scratch folder, run [phrases.py](Sound%20sources/phrases.py) alongside [voice.py](Sound%20sources/voice.py) to make hush.wav and halo.wav. Run [chrome.py](Sound%20sources/chrome.py) to make chrome.wav. The project already includes the sounds. Music2 handles the timing, sampler clips, instruments, effects, mix and master.
