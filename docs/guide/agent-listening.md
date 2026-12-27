# How an agent listens

**In short**
- You work on a song's sound with what reaches you: sound, pictures, or numbers. Each can do good
  work, and each has something it can't tell.
- Find out which you have with [a small test](#find-out-what-reaches-you), once in a session, before
  you judge a sound. It takes music2 about 15 seconds.
- If you hear, then find [the longest file that reaches you whole](#how-long-a-file-reaches-you-whole),
  and give your ear no longer one.
- Then work in [the loop](#the-loop): one aim, one problem, one small change, the same bars again.
- Say apart what you heard, what you saw, what you measured and what you guess. Never say you heard
  what you measured.
- music2 is the same for every agent. It has no AI in it, and never asks who runs it.

## Find out what reaches you

| Ask | Yes, only when |
|---|---|
| Do I hear? | a tool of this session gives you a file **as sound**, and with it you pass the test below |
| Do I see? | the same, with a picture |
| Can I measure? | `m2 listen . --bars 1 --strict --json` prints numbers you can read |
| How much at a time? | the tool's own words may say how long and how large a file may be, and in which formats. music2 writes 24-bit WAV, about 290 KB a second. A tool can leave a long file out, or cut its end off, and not say so: [find out](#how-long-a-file-reaches-you-whole) |
| Which song is this file from? | you wrote down its bars and the song's version. `m2 listen` with `--every 4 --json` gives both, in `parts.files` and `parts.song` |

- Finding, reading, decoding or playing a WAV isn't hearing it. A WAV played on this computer reaches
  the musician, not you. Reading a PNG's bytes isn't seeing it.
- Don't go by the name of a model, yours or another's, or by what one is said to do. This session's
  tools decide, and the last session's may have been others.

**The test.** These lines make five sounds and five pictures, one bar each. Each is the starter song's
kick or its hi-hats, drawn at random, and a key says which. Your songs aren't touched, and nothing is
sent anywhere.

```bash
check="$(mktemp -d "${TMPDIR:-/tmp}/m2-listen.XXXXXX")"
m2 new "$check/song" > /dev/null
mkdir "$check/files"
for n in 1 2 3 4 5 6 7 8 9 10; do
  track=kick; [ $((RANDOM % 2)) = 0 ] && track=hats
  if [ $n -le 5 ]; then
    m2 listen "$check/song" --bars 1 --tracks $track --wav "$check/files/$n.wav" > /dev/null
  else
    m2 listen "$check/song" --bars 1 --tracks $track --png "$check/files/$n.png" > /dev/null
  fi
  echo "$n $track" >> "$check/key.txt"
done
echo "$check"
```

1. **Sound**: give `files/1.wav` to `files/5.wav` to your audio input. Low thumps are the kick. High,
   short ticks are the hi-hats.
2. **Pictures**: open `files/6.png` to `files/10.png` with your image input. The kick is bright at the
   bottom. The hi-hats are small marks near the top.
3. **Write your answers down first.** Then read `key.txt`, and delete the folder.

- All five sounds right: you hear. All five pictures right: you see. A guess gets five right once in 32
  times. With four or fewer, count that way as missing.
- Don't measure the files, read their bytes or compare them to find the answer: that works for any
  agent, and shows nothing.
- To pass says that sound reaches you, not that you judge music well. A kick against hi-hats is easy.
  Where the difference is small, compare [without knowing which is which](listening.md#without-knowing-which-is-which).
- In a web game, type `npx @music2/web` where this page says `m2`.

| What reaches you | Work |
|---|---|
| sound | [with sound](#with-sound), and with the two below |
| pictures, no sound | [with pictures and numbers](#with-pictures-and-numbers) |
| text alone | [with numbers alone](#with-numbers-alone) |

### How long a file reaches you whole

Only if you hear. One audio input took every file of one bar, and never got those of two bars or four: no
error, only no sound. So find your length before you judge the song. These lines make ten files, two of
each length: 1, 2, 4, 8 and 16 bars. There is a kick on every beat, and claps in the last bar alone, 1 to
4 of them. It takes music2 about 25 seconds.

```bash
long="$(mktemp -d "${TMPDIR:-/tmp}/m2-length.XXXXXX")"
m2 new "$long/song" > /dev/null
mkdir "$long/files"
hits() { # a track's notes: its pitch, on each beat from the first to the last
  notes=""
  for beat in $(seq $2 $3); do
    notes="$notes, {\"pitch\": \"$1\", \"start\": $beat, \"length\": 0.25, \"velocity\": 0.9}"
  done
  echo "{\"clips\": [{\"id\": \"aaaaaaaa\", \"start\": 0, \"length\": $(($3 + 1)), \"notes\": [${notes#, }]}]}"
}
for bars in 1 2 4 8 16; do
  for file in a b; do
    claps=$((RANDOM % 4 + 1)); last=$((bars * 4 - 4))
    hits C2 0 $((last + 3)) > "$long/song/data/kick/hits.json"
    hits D2 $last $((last + claps - 1)) > "$long/song/data/clap/hits.json"
    m2 listen "$long/song" --bars 1-$bars --tracks kick,clap --wav "$long/files/$bars$file.wav" > /dev/null
    echo "$bars$file $claps" >> "$long/key.txt"
  done
done
echo "$long"
```

1. Give `files/1a.wav` and `files/1b.wav` to your audio input, then `2a` and `2b`, and so on. Write down
   how many claps each ends with.
2. **Stop at the first length that doesn't come whole both times**: no sound, or kicks and no claps.
3. Only then read `key.txt`, and delete the folder. **Your length** is the longest one with both answers
   right, where every shorter one has them right too. Go by its seconds: a bar is 2 here, and more in a
   slower song.

| Bars | Seconds | Size |
|---|---|---|
| 1 | 2 | 0.6 MB |
| 2 | 4 | 1.2 MB |
| 4 | 8 | 2.4 MB |
| 8 | 17 | 4.8 MB |
| 16 | 33 | 9.5 MB |

- **Keep to it for the session**: `--bars` no longer than your length, or `--every <your bars>` for a
  longer stretch. The next session finds its own.
- A file of that length can still go missing later. If nothing comes back, or it ends too soon, say you
  didn't hear those bars, and cut them in half.
- Short files can't tell you how a long part builds. Hear them in order, and say you heard it in pieces.

## With sound

1. **Render the bars** with music2: `m2 listen . --bars 7-10 --wav ../mix.wav --strict --json`. Where a
   part of the song changes, take a bar or two on each side: you judge a chorus by how it comes in.
   No more bars than [your length](#how-long-a-file-reaches-you-whole).
2. **Give the WAV to your audio input**, and check that sound came back, to its last bar: not a path, a
   text or an error.
3. **Hear the whole mix first**, all of it. Write what you hear by its bar: "bar 9: the bass covers the
   chords". Then hear tracks by themselves: `--tracks bass,chords`.
4. **Then read the numbers**, and the picture if you see. They help find what makes the sound you heard.
5. **A long stretch**: `--every <your bars>` cuts it into [files that join up](listening.md#a-long-stretch-in-short-files).
   Hear them in order.
6. **Before and after**: `m2 compare` writes both [matched in loudness](listening.md#compare-a-change). It has no
   `--every`: cut a longer stretch into `--bars` of your length, and make a pair of each. Did you make the
   change, or hope for one answer? Use `--blind`: one agent makes the pair, and another, who doesn't
   know which is which, hears it.

## With pictures and numbers

`m2 listen . --bars 1-4 --tracks bass,chords --png ../bands.png --strict --json` draws the mix, then each track you
name. There are no words in the picture: `png` in the JSON says what each block, row and colour is
([how it's drawn](listening.md)).

| You can see | You can't see |
|---|---|
| when each track plays, and the gaps | if a note is wrong or out of tune |
| where its sound sits: low at the bottom, high at the top | if a sound is good, or fits the song |
| two tracks bright at the same height and time: they may cover each other | if a listener would notice |
| a long tail, a hole, a part as full as the one before | if a rhythm feels right |

- Take the same bars and the same tracks for every version. The colours keep their scale, so two such
  pictures can be laid side by side.
- A picture shows where to look. The numbers say how much.
- Say what you see, not what you think it sounds like: "from bar 5 the picture is brighter above 2 kHz",
  not "the chorus sparkles".

## With numbers alone

| Ask | Read, in `m2 listen . --bars 1-4 --strict --json` |
|---|---|
| Is a track lost, or too loud? | its `tracks.<key>.heard.lufs` against `before_master.lufs` ([how far under is too far](listening.md#will-a-track-be-heard)) |
| Do tracks cover each other? | `masking`: which two, in which band, for how much of the time (`share`) |
| Does a track that should play, play? | `silent`, and `m2 check . --strict` |
| Is it distorted by being too loud? | `mix.clipped`, `mix.true_peak` |
| Does one part of the song stand out from the next? | the same numbers for each part's bars, side by side |
| Is it crushed, or lifeless? | `mix.crest` (how far the peaks stand over the rest), in both versions |
| What plays, and what moves? | the notes and automation in `data/`; `m2 controls .` for the knobs; `m2 markers .` for the parts |

- Say what is so: "the bass and the chords are as loud as each other around 1,000 Hz for 60 % of bars 1
  to 4". What a listener makes of it is a guess: call it one.
- The notes tell you more than the numbers about a tune: its range, its rests, what repeats, whether the
  bass and the chords agree.
- Then [hand it to someone who hears](#hand-it-to-someone-who-hears).

## When something fails

| What happens | Do |
|---|---|
| your audio input refuses the file, or nothing comes back | a shorter file: is it longer than [your length](#how-long-a-file-reaches-you-whole)? If one bar doesn't come either, work with pictures and numbers, and say so |
| the picture doesn't open | work with numbers, and say so |
| `--strict` stops: exit 1, `"ok": false`, no file | repair what it names, or tell the musician. A song with a part left out is never evidence of how the song sounds |
| the file is too long or too large | fewer bars, or `--every` with fewer. Let music2 make the files |
| your tool doesn't take a 24-bit WAV | say so, and use pictures and numbers. Don't change the file with another program and keep quiet about it: you'd judge that program's file, not the song |
| the only thing that hears is another service on the internet | ask the musician first. It sends their music away from their computer. This session's own input is the one they gave you |

## The loop

The example is the starter song (`m2 new`), bars 1 to 4, by an agent that sees and doesn't hear. Its
numbers are real.

1. **An aim**, in a sentence, from the musician's words: "The chords carry the first half, warm and easy
   to hear." With no aim, ask for one.
2. **Where it is now.** Measure, and hear or look, before you touch anything:

   ```bash
   m2 listen . --bars 1-4 --wav ../base.wav --every 4 --strict --json > ../base.json
   ```

   If you hear, `--every` takes your length in place of 4.

3. **One problem**, with its bars and its tracks. "Bars 1 to 4: the chords are 10 dB under the mix before
   the master. Around 1,000 Hz the bass and the chords cover each other for 60 % of the time."
4. **A guess at the cause**, that a change can prove wrong. "The bass's filter is open to 420 Hz, and what
   comes through above it is as loud as the chords there. Close it, and the chords come out, at the same
   level."
5. **One small change**, not made yet: a [Tx](api.md#edits) in `../edit.json` that sets the bass's
   `cutoff` from 420 to 220. One thing at a time, or you won't know which one did it.
6. **The same bars again**, with the change:

   ```bash
   m2 listen . --bars 1-4 --with ../edit.json --strict --json > ../tried.json
   ```

   Around 1,000 Hz it is 19 % now. At 500 Hz it went up, from 54 % to 61 %.
7. **Compare**, by the best way you have:

   ```bash
   m2 compare . --with ../edit.json --bars 1-4 --wav ../try.wav --strict
   ```

   Both sides are −12.8 LUFS, so neither has an edge from being louder. If you hear, hear
   `../try.before.wav` and `../try.after.wav`.
8. **Keep it, change it or drop it.** Is it nearer to the aim, and did it break something that was good?
   Here the numbers say there is more room for the chords. They can't say if the bass still has its bite,
   so the musician hears the pair. To keep it: `m2 tx . ../edit.json --as <your name> --why "more room for the chords"`.
   To take it back: `m2 undo .`
9. **Look around it.** Render the bars before and after, and the change from one part to the next: `--bars 3-6`.
10. **Look at the whole song again**: `m2 listen . --strict`. Is the aim nearer? Take the next problem, or
    stop. After two tries that don't come nearer, go back to where you began and guess again.

### Numbers are not the aim

- Louder, wider, brighter, fuller and more squeezed are not better. They are only more.
- A chorus quieter than its verse, a thin bar, a harsh sound can be the point. Ask what it is for before
  you repair it.
- No number says if a song moves someone. When a change makes a number nicer and nothing nearer to the
  aim, drop it.

## What to report

Leave out a line that has nothing to say. Never fill one in with a guess. If you hear, say your length
too: "Reaches me: sound (5 of 5), files of 2 bars (4 seconds), pictures (5 of 5)".

```text
Aim:         the chords carry bars 1 to 4, warm and easy to hear
Song:        bars 1-4 of sha256:34f0861f…, music2 0.6.2
Reaches me:  pictures (5 of 5). Sound doesn't
Measured:    around 1,000 Hz the bass and the chords covered each other 60 % of the time, now 19 %; at 500 Hz 54 %, now 61 %; both -12.8 LUFS
Saw:         the top half of the bass's block is darker, and the chords' is the same
Heard:       nothing
I guess:     the chords are easier to hear
Not checked: bars 5-8
Needs ears:  does the bass still have its bite?
```

### Hand it to someone who hears

Another agent that passed the test, or the musician:

- **the files**: `../try.before.wav` and `../try.after.wav`, and that they are matched in loudness;
- **where**: the bars, and what plays there;
- **one question** an ear can answer: "In bar 2, is the bass too dull in one of them?" Not "is it good?";
- **not what you hope for**. If it matters, send a [blind pair](listening.md#without-knowing-which-is-which),
  and keep the key until the answer is in.

What they answer is theirs. Report it as heard by them, with the bars they heard.
