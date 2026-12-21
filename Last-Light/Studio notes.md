# Last Light

**In short** — I would first improve how agents audition the audio they make. For sound design, I would build editable slices next. The part that still needs the most artistic work is the singer. These are three different problems.

[Play the song and compare the four choruses](Listen.html) · [Master](Last%20Light.wav) · [Backing track](Last%20Light%20-%20instrumental.wav) · [Words](Lyrics.md)

## What I heard

A passenger counts windows from a train. The two notes in the opening become an answer from the fifth floor. My favorite moment is around 1:26, when the instruments get out of the way and the two lights blink back. That silence does more for the story than another eight bars of harmony would.

The sung hook holds together on its own. I still lose parts of “I saved the last ten seconds of your voice” around 0:11. The singer has a distinct electronic color, but the same hard edge on nearly every vowel makes the vulnerable lines feel further away. I would try a close, quiet human take for the verses and keep the artificial voice for the hook and its chopped replies. The [instrumental](Last%20Light%20-%20instrumental.wav) leaves room for that experiment.

## What the comparison tells us

All four loops cover bars 17–24. Each is 698,182 stereo frames at 48 kHz. I trimmed them to the same musical boundaries, changed each by a constant gain and remeasured each at −15.0 LUFS with `m2 listen`. The full song plays at its mastered level. Switch between loops to compare them.

| Switch | What stayed fixed | What changed | What to listen for |
|---|---|---|---|
| B → C | Same voice recordings, song and music2 build | Faders, sends, drum accents, bass balance and chords brought forward | Does the hook feel bigger when the slam is quieter? This is the clearest test of production choices. |
| A → D | Same hook pitches and nominal timing, backing notes, tempo, key and engine | A uses a mono synth with chorus for the topline. D brings in the sung parts, vocal cuts and station sounds. | Can you still hum it on A? Which details make D feel like this particular song? Several sounds change together. |
| C → D | Same words, main melody and harmonic structure | New vocal source, revised transitions and mix | Can you make out “last train home”? Does the gap before the repeat help? |

The two loudest clues from my first mix were a slam that dominated and a bell I could barely pick out. Here are the channel readings after the faders, before the master, over bars 17–32. These are section measurements with music2’s two-bar lead-in. A track’s integrated loudness depends on what it plays and when.

| Channel | First pass | Final | Change |
|---|---:|---:|---:|
| Door and spring | −19.1 | −26.4 | −7.3 LU |
| Two flashes | −38.1 | −28.1 | +10.0 LU |
| Sodium chords | −34.6 | −24.9 | +9.7 LU |
| Current bass | −27.7 | −24.1 | +3.6 LU |
| Lead vocal | −24.2 | −22.2 | +2.0 LU |

The difference between the bell and the door went from 19.0 to 1.7 LU. The mixer, arrangement, automation and sends already let me make that change. I also made an avoidable writing mistake in the second pass. Both instrumental breaks did almost the same thing. At 1:42 the final version breaks into half-time, slides through the hook, then rushes back into four kicks a bar. That was an arrangement decision.

One song by one agent cannot rank models. There was no controlled run with another model and no blind panel. The strongest evidence here is how far the same program and same agent moved between passes. The result still depends on taste, source performances and hearing what to change.

## What to build, in order

### 1. A fast listening loop for agents and musicians

The [agent guide](../docs/guide/for-agents.md) assumes that agents cannot hear. Some agents can accept an audio attachment. The [meters](../docs/guide/listening.md) already support sections, masking and a proposed edit through `--with`. The CLI can also render a range. I still needed a separate render, conversion to short audio inputs and a custom player for fair, synchronized comparisons. My audio checks in this session used short mono downmixes. I checked width and bass correlation with stereo meters. A headphone and speaker check by a person is still valuable.

**First small change** — Give audio-capable agents a documented path to render and attach 8–15 seconds. Keep the numbers-only path available. Then add a proposed-edit preview to render, using the same transaction that `listen --with` checks. Write two aligned WAVs and a small manifest with start frame, duration, loudness and safe comparison gains. Keep all intelligence outside the DAW. This complements [gap #60](../docs/gaps.md), which covers comparing with a reference.

**Done when** a proposed balance change to bars 17–24 can be heard before committing it. Both renders start on the same sample, the comparison levels match within 0.2 LU, and an unchanged proposal nulls when one render is subtracted from the other. A tempo change should flag timing differences. Leave the project and undo history untouched.

### 2. Turn a piece of audio into a playable instrument

I cut [96 vocal clips](Last%20Light/data/ghost/clips.json) and placed 199 station sounds across two more lanes. Beats locate the clips, seconds locate each slice in the source and pitch can change playback speed. Music2 handles the playback. The difficult part was keeping track of which source offsets meant “light,” “on” or the door latch. A new performance with different timing makes those offsets fragile.

**First small change** — Give a slice a stable ID, a source range and a name. Start with explicit boundaries, audition, short fades, reverse and a key assignment. Support both the UI and CLI. Add transient suggestions later. See [#52 and #22](../docs/gaps.md) and the existing [audio clip fields](../core/song/src/lane.rs#L292). Audio clips can already reverse. The sampler has different limits.

**Done when** bars 25–28 can be played from named keys. Move the start of “light” once and every linked hit follows it. A detached hit stays where it was. Render the result offline, undo and verify that the original audio comes back.

### 3. Keep expression attached to the note

The lead’s slides come from overlapping notes with [one glide setting](Last%20Light/tracks/flare.ts). Brightness lives on a [separate lane](Last%20Light/data/flare/shine.json). In contrast, the singer’s scoops, breath, consonants and falling pitch were designed in [a separate instrument](Sound%20sources/voice.py) and printed to audio. The [note data](../core/song/src/lane.rs#L147) holds pitch, start, length and velocity. It has no per-note curves for a bend, pressure or timbre. Global controls and custom DSP can cover many cases.

**First small change** — Try note-relative pitch points on one stock lead. Move, duplicate and split them with the note. Then test timbre, pressure and mapped controls. This extends [#24](../docs/gaps.md). Curved automation and macro knobs are related work under #14 and #57.

**Done when** two notes in a chord can bend independently, and the last 120 ms of one can fall 70 cents without moving the other. Copy the phrase to a new bar and hear the same gesture. Old notes with no points must sound identical.

### 4. Make vocal takes replaceable

I hand-programmed the voice and train sounds in Python and NumPy. Music2 did the arranging, clip playback, effects, mix and master. The bundled tools include [Find notes, timed edits, pitch moves, Tune and a vocoder](../docs/guide/audio.md). They need a source voice. An artificial singer’s poor diction is largely a source problem. More pitch correction alone would leave it intact.

**First small change** — Let an external instrument or a singer supply a new take plus optional named word boundaries. Preview replacement of a single phrase with the existing routing, then relink selected chops by name. Keep the other take available. This would work with a microphone, a conventional singing synthesizer or any external tool. See [#50 and #51](../docs/gaps.md) for the separate pitch-editing backlog.

**Done when** a new “last train home” can replace the phrase in chorus two while chorus one, the sends and unrelated chops sound identical. Test the synthetic and recorded verses blind before investing in a larger voice library.

## Reopen and reproduce

Open the **Last Light** folder in music2. The project has 16 source tracks and two return buses, ten section markers, 68 bars at 132 BPM in F♯ minor and no third-party plugin dependency. The two earlier vocal reels remain available as `signal.wav` and `choir.wav`. The live clips use `light.wav`, `prism.wav` and `platform.wav`.

I rebuilt the checkout’s locked 0.5.3 CLI because the pre-existing release binary reported 0.6.0 and looked for templates and std at a missing build location. I used a scratch home with audio, MIDI and the registry disabled. The CLI reported that it could not lower the priority of its meter process in this sandbox. The meters completed at normal priority. No desktop playback, real-time stress test or plugin-host test was involved.

`m2 check` passed. Two 24-bit, 48 kHz stereo exports were byte-identical. The full WAV runs 126.27 seconds including the tail. It measured −13.8 LUFS integrated, −1.4 dBTP, 13.6 dB crest, 0.89 stereo correlation, mono lows, zero clipped samples and zero non-finite samples. The backing mix is a separate render with vocal channels removed. It ends about 0.18 seconds earlier as the effects fade. The player uses the MP3 for full playback and uncompressed 16-bit WAVs for the four comparison loops.

To regenerate the three source reels, run [phrases.py](Sound%20sources/phrases.py) and [foley.py](Sound%20sources/foley.py) from an empty working directory, with [voice.py](Sound%20sources/voice.py) beside the scripts. Use Python 3.12 and NumPy 2.3.5. Each script writes WAV files to the working directory. I regenerated all three and compared them byte for byte with the active assets. To try new takes, use `m2 import` with fresh filenames. Leave the song’s existing assets in place.
