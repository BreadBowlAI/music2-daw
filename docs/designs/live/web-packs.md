# Recorded packs in a web page

**In short**
- A song that plays recorded packs (a grand piano, a drum kit, guitars, strings) should play live in a web page, with the same bits as the app, at a size a page can load and hold. Today it can't. This note measures why, and proposes how, in small tracks.
- **Today it doesn't play, at any size.** The orchestra showcase song exports to 741 files, 328.9 MB: 99.7% of it is 706 recordings, every recording of every instrument it plays, whole. A page refuses it at 256 MB ([WEB-8](../../architecture.md#the-web)). Under any limit, the web engine refuses every bundle that holds a pack's recording, as it opens: `Project::data` looks for a pack's files on a disk the page hasn't got. The new recorded kit, `@m2/acoustic-drums`, is refused the same way. This is what [gaps.md](../../gaps.md) #64 means by "a pack's own sample read on the web".
- **Keep only what the song plays.** A note reaches only the recordings that match its key and velocity, and a held note only as far as it is held plus its release. Kept so, the orchestra's recordings go from 327.8 MB to 77.5 MB, a band played on the library's recorded piano, guitars, bass and strings from 496.4 MB to 41.2 MB, and the kit's groove from 50.9 MB to 13.9 MB. **Proved, not argued:** with every frame no note reaches set to silence, all three songs render the same bits as before, whole and from other places.
- **FLAC needs nothing new.** The engine already decodes it, exactly (`claxon` 0.4.3, built into main's `engine.wasm`; [FMT-24](../../architecture.md#assets-and-hashes)). A pack that ships FLAC, as the kit and the coming piano do, goes into a bundle as it is: the same bytes the app plays, so the same bits. A cut is the first part of the pack's own file, ending on a FLAC frame: no encoder, no new crate. The library's WAV packs should move to FLAC in new versions; cut and FLAC, the recorded band is 15 to 17 MB. Opus would be 4 to 6 MB, but a browser's decoder gives other floats than the app, so it breaks [RENDER-33](../../architecture.md#the-bit-identity-test) and [WEB-20](../../architecture.md#the-web): not recommended.
- **Memory, not download, is the wall.** Every recording was decoded whole into 32-bit floats. The kit is 51 MB to download and 462 MB in memory; the coming piano 54 MB and 606 MB. Cutting brings the kit, as the groove plays it, to 137 MB. Holding a 16-bit recording as 16-bit numbers, converted as each is read, halves that with the same bits (built, track 3: 69 MB); decoding as read (gap #22) would bring it near the download size. A page refuses, in words and before any download, a song too big to hold (`maxMemory`, track 3).
- **What changes live is refused in words.** A cut bundle plays the song as written: seeks, loops, parts (`to()`), sound banks and `render()` are safe. A feed's new notes, or raising a sampler's `tune` or `release`, could need what was cut: refused, saying how to export a track whole (`--whole <track>`).
- **Loading:** progress already counts bytes. Starting before every byte is in would cut a 25 s wait on a slow line to 7 s; it comes later, and it waits rather than play silence.
- **Packs from elsewhere** (later): by hash from music2's library or a vendor, which needs CORS on the bucket (today it sends none); credits on the page for CC-BY packs (the kit and the piano are); and the plain truth that a page gives every visitor what it plays.
- **The plan:** read a pack's recordings from the bundle, cut them, count and halve memory, the packs in FLAC, then the website's song. Later: start early, credits on the page, decode as read, packs by hash.
- Status: **a proposal, for the lead**, 2026-12-13. Not yet seen by the owner. Built: track 1 (`web-pack-read`, WEB-54), track 2 (`web-trim`, WEB-55 to WEB-57) and track 3 (`web-memory`, WEB-58 and ABI-2's integers): the cut groove's page 277 MB once open and 331 MB after a `render()`, where it was 359 and 561. Track 6 (`web-credits`, WEB-59): `song.credits`, read from the manifest as it is, and the export's lines naming each pack that asks for a credit. Track 5 (`site-recorded`, SITE-7): the front page plays a whole song live from the one folder in `site/songs/`, loading as it comes into view, with the credits a pack asks for. The owner picked Pop Star, on music2's own synths (734 KB), over the sketch on the recorded packs, Porch Light (39.1 MB, 1,406 files), so the site gets no packs from the library yet. Porch Light, opened in a page on the way, made a page's manifest limit 8 MB and its fetches 32 at a time (WEB-8); its page held 519 to 589 MB in Chrome.

## Words used here

| Word | Meaning |
|---|---|
| recording | one audio file of a pack that an instrument plays, such as `samples/snare/snare_v1_02.flac` |
| region | one recording and when it plays: which keys, which velocities, which take ([PKG-16](../../architecture.md#component-descriptors)) |
| round robin | several takes of one note, played in turn, so a repeated note doesn't sound the same each time |
| gated, one-shot | a gated note fades out over its `release` when it ends; a one-shot plays its recording to the end, whatever the note does. Every drum is a one-shot |
| release region | a recording played when a note ends, such as a piano's damper |
| reach | how far into a recording any note of the song can read |
| cut | a recording kept only up to its reach |
| web bundle | what `m2 export --web` writes: what a page needs to play one song ([WEB-1](../../architecture.md#the-web)) |
| FLAC | a lossless audio format: the very samples, in a quarter to a half of a WAV's bytes |
| Opus, AAC | lossy formats: smaller, but the samples that come back are not the ones that went in |
| miss | a frame a kernel asks for that the host doesn't hold: it reads as silence ([the asset import](../../kernel-abi.md#the-asset-import)) |

## 1. Today

### How a bundle carries a pack's recordings

- **The export** (`crates/editor/src/web.rs`, `plan`): every file any kernel names (`DataSet::kernel_assets`) goes in whole, a pack's at `packs/<name>/<version>/<file>`, with its credit ([WEB-6](../../architecture.md#the-web)). Nothing looks at which notes play. A Sampler names every recording of its instrument, so all of them go in.
- **The format** ([WEB-2](../../architecture.md#the-web)): `m2web.json` lists each file with its size and SHA-256, and each recording's credit. The page fetches every file before the song opens, checks each hash, and keeps it in Cache Storage by hash ([WEB-8](../../architecture.md#the-web)).
- **The engine** (`core/web/src/song.rs`, `Song::open`): it gives the runtime the bytes (`PackageSet::with_files`), builds the project from a snapshot of them, then reads the song's data with `Project::data`, as the app does. A Sampler's recordings would then be decoded whole from the bytes, by the runtime's one decoder (`m2_runtime::decode`): `hound` for a WAV, `claxon` 0.4.3 for a FLAC. Both are plain dependencies of `m2-runtime`, so both are in the web engine: main's `engine.wasm` holds `claxon`'s code.

### Does it play? No

Two walls, both measured:

| Where | What happens | Why |
|---|---|---|
| The page, before any fetch | "The bundle is 329 MB; this page allows 256 MB." | [WEB-8](../../architecture.md#the-web) step 4: `maxBytes` is 256 MB unless the page gives more |
| The engine, as the song opens | "The bundle's data has a problem the app's export would have refused:" then a line for each recording, such as "`@m2/strings:samples/double-bass-sustain/…-A#1-v1-1.wav` isn't in @m2/strings: there is no such file, so the sound on track `basses` that plays it is silent [asset.missing]": 678 lines for the orchestra, 363 for the kit's groove | `Project::data` finds a pack's file by listing its folder (`pack::package_file`, `std::fs::read_dir`) and hashes it with the hash cache (`HashCache::hash`, `std::fs::metadata`). Both read the disk. On the web there is none, so every pack recording is missing, and an error refuses the song |

The second wall stops **every** bundle that holds even one pack recording, WAV or FLAC, however small. None of the 13 songs the web suites play reads one, so no test saw it; the [web engine note](web-engine.md) left it open in track `web-node`. It was measured with main's engine module (`m2_web.wasm` built from `fb76bb70`) in Node 24, given the bundle's bytes as `core/web/js/render-node.mjs` gives them: the same code a page's Worker runs.

The showcase **band** is a different case: it plays modelled instruments, so its bundle is 46 files, 943 KB, with no recordings. It is refused too, but because its packs include `@m2/guitars` 1.0.0, a branch's build that main doesn't count as one of music2's own, which only a cross-origin isolated page may run ([WEB-4](../../architecture.md#the-web)).

### Where the 329 MB goes

| Part of the orchestra's bundle | Files | MB |
|---|---:|---:|
| `@m2/strings` recordings | 313 | 123.2 |
| `@m2/orchestral-percussion` recordings | 172 | 109.5 |
| `@m2/brass` recordings | 101 | 51.8 |
| `@m2/woodwinds` recordings | 120 | 43.3 |
| the rest: graph, controls, kernels, notes, lock | 34 | 0.6 |
| `m2web.json` | 1 | 0.4 |
| **All** | **741** | **328.9** |

The 706 recordings are 31 minutes of 44.1 kHz, 16-bit stereo WAV. The song is 74 s long. Its notes reach 169 of them. The biggest waste is the orchestral kit: 129 recordings, of which the percussion part plays 8.

The kit's groove (`@m2/acoustic-drums`, a 41 s, 17-bar groove on the whole kit) is 550 files, 51.6 MB: 540 recordings, already 16-bit FLAC, 20 minutes of audio. Its notes reach 180 of them.

## 2. Keeping only what the song plays

### What a note reaches

Read from [PKG-16](../../architecture.md#component-descriptors) and the Sampler's kernel (`std/kernels-src/src/sampler.rs`):

| What | How far into the recording it reads |
|---|---|
| A region no note of the song matches (its keys, its velocity range) | nothing: it is dropped |
| Every round-robin take of a matching region | kept, whichever take the song plays first: after a seek the turns carry on from where they were, so another take may play the same note |
| A gated note on a recording without a loop | its offset, plus (how long it is held + the release) × its speed, where speed = 2^((key + tune − root) / 12) × the file's rate / the song's rate |
| A gated note on a looped recording | the same, but never past the loop's end + the release × its speed: a held note goes round the loop |
| A one-shot (every drum) | the whole recording: it plays to the end |
| A release region | the whole recording |
| Then | one block more (128 frames × the speed, and 8): the kernel reads a block ahead into its window. Built (WEB-55): (128 + 2) × the speed + 8, as the window reads three frames past where it is |
| Any other kernel that reads a file (the wavetable, a Sampler fed by a note effect or whose pitch the code moves) | the whole file, for now |

It counts every note of every lane, each held its full length, and no voice stolen: a stolen or choked voice only reads less.

### Measured

Three songs. The orchestra and the kit's groove as they are; and the band's own notes played on the library's recorded packs (a scratch song, "band, recorded" here: the electric piano's part on `@m2/grand-piano` 0.1.0, the bass on `@m2/basses`' bass guitar, both guitars on `@m2/guitars`, the organ's part on `@m2/strings`' violins; its drums stay `@m2/drums`, modelled).

| | Orchestra | Band, recorded | Kit's groove |
|---|---:|---:|---:|
| Length | 74 s | 85 s | 41 s |
| Bundle today | 741 files, 328.9 MB | 737 files, 497.5 MB | 550 files, 51.6 MB |
| Its recordings | 706 WAV, 327.8 MB, 31 min | 707 WAV, 496.4 MB, 46 min | 540 FLAC, 50.9 MB, 20 min |
| Recordings a note reaches | 169, 84.6 MB | 172, 99.7 MB | 180, 13.9 MB |
| Each cut to its reach | **77.5 MB** | **41.2 MB** | **13.9 MB** (one-shots: nothing to cut) |

Dropping regions does most for the orchestra and the kit (every velocity layer and take of every drum is in the pack; the groove's notes reach a third); cutting does most for the band, whose piano, guitar and bass recordings ring for 5 to 10 s after a short note. Where the band's bytes go:

| Track | Recordings | Whole | Cut | Cut, as FLAC |
|---|---:|---:|---:|---:|
| Piano (24-bit stereo, 48 kHz; 15 of them release sounds) | 31 | 48.1 MB | 22.0 MB | 8.9 MB |
| Strings | 9 | 5.5 MB | 4.9 MB | 2.9 MB |
| Electric guitar | 18 | 16.4 MB | 4.4 MB | 1.1 MB |
| Bass guitar (40 of them release sounds) | 98 | 23.1 MB | 6.8 MB | 1.1 MB |
| Nylon guitar | 16 | 6.5 MB | 3.2 MB | 0.8 MB |

And the kit's, by drum: snare 2.6 MB, the two crashes 4.3 MB, the open hat 2.2 MB, the five toms 3.1 MB, the rest 1.8 MB; the ride and its bell, the second snare, the half-open and tight hats and the side stick none, as the groove never plays them. A song for a page can choose with that in view, and the export should print these tables (track 2).

### The proof: the same bits

In a copy of the pack store, every frame past each recording's reach was set to 0, and every recording no note reaches was made all silence, each file keeping its format, length, rate, channels and bits. Then `m2 render` from that store and from the real one:

| Song | What was silenced | Whole render | Partial renders |
|---|---|---|---|
| Orchestra | 58 recordings cut, 537 whole | the same file, `331af835…` | from 4, 31.5 and 60 s, 8 s each: the same |
| Band, recorded | 111 cut, 535 whole | the same file, `46845ae1…` | from 4, 31.5 and 60 s: the same |
| Kit's groove | 360 whole | the same file, `3dbd36db…` | from 4 and 20 s: the same |

And the check can fail: raise the piano's `release` from 1 s to 2 s in both copies of the band, and the cut one differs from 2.84 s on, by up to −48 dBFS. That is also why a page may not raise it (below).

### How a cut recording plays on the web

The kernel must see the same file. It reads the recording's length to clamp a loop, to place an offset, and to end a one-shot. So the engine gives it the **whole length** of the pack's recording, from the manifest, and holds only the frames kept; a frame past them reads as silence and counts as a miss. That is the asset import's rule for streaming already ([the kernel ABI](../../kernel-abi.md#the-asset-import), "Streaming live, later, still v1"), used here for frames never shipped. A dropped recording is the same: its length, no frames. No kernel and no graph changes, and the bits are those of the silenced store above.

**A cut is the first part of the pack's own file**, not a new file: a WAV's bytes up to the last sample frame kept, a FLAC's up to the end of the frame that holds it (FLAC frames decode on their own; ending on a whole frame of 4,096 samples keeps at most 85 ms more, measured at 0.25 to 0.29 MB more in all). Nothing is decoded or written again, the manifest says which pack file it is the start of and that file's hash, and a page can later fetch the same bytes from the library with a `Range` (section 6). [FMT-24](../../architecture.md#assets-and-hashes) refuses a file shorter than its header says, as damaged; the engine accepts it only for a recording the manifest declares cut, holding exactly the frames it names.

A miss should never happen. If one does, it is a fault the page is told once ([WEB-12](../../architecture.md#the-web)'s `fault`), in words that name the track and say how to export it whole: never silent and unexplained. And the export checks its own cut: one offline render of the song through a host that notes the farthest frame read of each recording (5 s for these songs). A read past what it kept is an export error, a bug in music2, said so.

### When the notes change live

| A change | Safe? | Why, or what is refused |
|---|---|---|
| `seek`, `loop`, `to(part)` | yes | the same notes; every take is kept, and no stealing was assumed |
| A sound bank's take, `play(name, { pitch })` | yes | takes are baked from the song's clips by the engine ([GAME-22](../../architecture.md#games)); `pitch` changes the baked buffer's speed, not what the engine reads |
| A stinger ([GAME-14](../../architecture.md#games)) | kept whole | a page plays a stinger track's notes from any line, where the tempo may be another, so a held note may last longer: track 2 keeps a stinger track's recordings whole, and says so |
| `render()` | yes | the song as written; an offline render takes no `set` ([WEB-13](../../architecture.md#the-web)) |
| `set` of a level, a pan, a filter, a mix, `attack`, a game value that reaches none of the below | yes | it doesn't change what a Sampler reads |
| `set` of a cut Sampler's `tune` or `release` | down yes, up **no** | up reads further. Refused: "Piano's release is 1 s in this bundle, and its recordings are cut to fit it: it can go lower, not higher. Export with --whole piano to raise it." A one-shot's `tune` is free: its recordings are whole |
| Any other control or game value that reaches a Sampler's pitch, tune, release or gate through the graph | — | the export can't bound it, so it keeps that track whole, and says so |
| A feed's new notes ([FEED-1](../../architecture.md#feeds)) on a track whose recordings were dropped or cut | **no** | any note may come. The feed doesn't open: "Drums play recordings this bundle holds only in part: the notes the song plays. A feed could play others, so it can't open on Drums here. Export with --whole drums to feed it any note." |

**Where it says so:** the export prints what it cut, per track, and what a page can't do with it; the manifest marks each such track; `@music2/web` refuses in the words above, at the call; the guide's web and games pages explain `--whole`.

**On by default?** Yes, recommended: a recorded pack, whole, rarely fits a page (the WAV piano alone is 306 MB; the FLAC kit fits the download but not a phone's memory, section 4). `--whole <track>` keeps one track's recordings whole, and `--whole` all of them.

## 3. Smaller files

### The options, measured on the cut recordings

| Format | Orchestra | Band, recorded | Bits app = web | What it needs |
|---|---:|---:|---|---|
| WAV, as the library's packs are today | 77.5 MB | 41.2 MB | yes | nothing |
| WAV, gzip -9 | 57.8 MB | 34.2 MB | yes | many hosts don't compress `.wav` |
| **FLAC, as the pack ships it** (the kit; the coming piano) | 29 to 32 MB | 15 to 17 MB | **yes: the same bytes** | **nothing**: carried and cut as they are |
| FLAC, fixed predictors only (libFLAC level 0) | 32.1 MB | 16.7 MB | yes | — |
| FLAC, libFLAC's default (level 5) | 29.3 MB | 14.9 MB | yes | — |
| FLAC, the most (level 8) | 29.1 MB | 14.8 MB | yes | — |
| Opus, about 128 kbit/s | 7.0 MB | 5.9 MB | **no** | a decoder in the app, and the browsers' own |
| Opus, about 96 kbit/s | 5.3 MB | 4.5 MB | **no** | the same |

The FLAC rows are the same cut recordings encoded with libsndfile, to show what the packs would weigh as FLAC: a pack's own encoder lands among them. For scale: FLAC of every orchestra recording, uncut, is 139 to 152 MB; the kit's FLACs are 22% of their WAV, as drums end in long quiet tails. AAC at a bit rate takes the same bytes as Opus at it. The website's next version (branch `site-music`) plays MP3s of the showcase songs: 1.7 MB (orchestra) and 2.0 MB (band).

### Lossless keeps the rule; lossy breaks it

- **FLAC** decodes to the very integers of the WAV, and music2 scales them to floats one way for both: "a song plays a pack's FLAC recording with the bits it plays the WAV of it with" ([FMT-24](../../architecture.md#assets-and-hashes), "Exact", tested by `a_flac_gives_the_bits_of_the_wav_of_its_samples`). Integer decoding is the same in every browser's WebAssembly. When the bundle carries the pack's own FLAC bytes, the page decodes the very file the app decodes. So RENDER-33 and WEB-20 hold, and no crate is added ([AGENTS.md](../../../AGENTS.md) rule 7).
- **Opus and AAC** give back other samples than the recording's, so the page would play another sound than the app: RENDER-33 breaks for any song with a recording. Worse, they differ between browsers: Opus's standard allows a decoder's output to differ within a tolerance, and fixed-point and floating-point builds do; `decodeAudioData` also resamples to the context's rate, and runs only on a page's thread, not in the engine's Worker. Keeping the app and the page the same would need one decoder of music2's own in both (a new crate, its own pull request, with its maths in `libm`, as V8's `Math` and the system's differ: [the web engine note](web-engine.md)), and the app would then play the lossy files too.
- **FLAC's weak spots:** `claxon` refuses two rare parts of FLAC ([FMT-24](../../architecture.md#assets-and-hashes), gaps #18). A pack reaches the library (or the kit its bucket) only through the registry's build, which runs `m2 pack check`: every sample decodes.

### Recommendation

**FLAC, as the pack ships it.** The bundle carries the pack's FLAC bytes, and cuts them as the first part of the file; music2 writes no audio. music2's own WAV packs (`@m2/strings`, `@m2/guitars`, `@m2/basses` and the rest) move to FLAC in new versions, as the kit and the coming piano already have: that is pack work, and it also halves what the app downloads from the library. An encoder in music2, for someone else's WAV pack, comes only if that is wanted; music2's own would need about 300 lines and no crate. Lossy stays out unless the owner chooses to let a page's song differ from the app's, which this note does not recommend.

## 4. Memory

A page holds each recording twice: its bytes, and its samples decoded whole as 32-bit floats ([the asset import](../../kernel-abi.md#the-asset-import), held **whole**). A FLAC is small to send and large to hold: here, memory is the wall before the download is.

| | Download | Held as floats (today) | Held as the file's numbers | Decoded as read |
|---|---:|---:|---:|---:|
| The kit, whole (the groove's bundle today) | 51.6 MB | 462 MB | 231 MB | about 51 MB |
| The kit as the groove plays it | 13.9 MB | **137 MB** | **69 MB** | about 14 MB |
| The coming piano, whole (0.2.0, 328 FLACs, not final) | 53.8 MB | 606 MB | 303 MB | about 54 MB |
| The orchestra, whole | 328.9 MB | 656 MB | 328 MB | — |
| The orchestra, cut | 29 to 32 MB as FLAC | 155 MB | 77 MB | about 30 MB |
| The recorded band, cut | 15 to 17 MB as FLAC | 68 MB | 49 MB (the piano is 24-bit) | about 16 MB |

Three ways down, in order of cost:
1. **Cut** (section 2): the kit as the groove plays it, 462 → 137 MB.
2. **Hold a recording as its file's numbers**: a 16-bit recording as 16-bit integers, each scaled to a float (`v / 2^15`, as the decoder does now) when a kernel reads it. The same floats reach the kernel, so the same bits; half the memory for every 16-bit pack, in the app too. A change to the runtime's held asset (`sandbox::Held`, `audio::Cache`), not to the kernel ABI.
3. **Decode as read**: hold the FLAC bytes, and decode each frame when a kernel first reads it. Memory near the download. On the web the engine runs in a Worker, ahead of the speakers, so a decode there is safe; in the app a live kernel's read must never wait, which is gap #22's streaming, a note of its own.

Measured in track 2, in headless Chrome 133 on the server, the page's renderer process (VmRSS; its peak, VmHWM), the kit's groove through `@music2/web`:

| The groove's bundle | Once open | While it plays | After a whole `render()` |
|---|---:|---:|---:|
| every recording left out (nothing to hold) | 177 MB | 183 MB | peak 238 MB |
| **cut** (14.7 MB) | **356 MB** | **348 MB** | **570 MB** |
| whole (51.7 MB) | 789 MB | 795 MB | 1,357 MB |

### Where it went (track 3)

Measured again before changing anything, the same way, the Worker's heaps and WebAssembly memories read through Chrome's DevTools protocol; and the engine's own memory at each step in Node, where it is the same to the byte (its WebAssembly memory, which grows and is never given back):

| The cut groove, once open | MB | How it was found |
|---|---:|---|
| Chrome's page, before anything opens | 78 | the page alone |
| the Worker, the engine module compiled, std's sandbox (a kernel memory of 32 MB) and the song built | +103 | the bundle with every recording left out: 181 MB |
| the recordings, decoded as floats | +137 | their frames × channels × 4 |
| the room their decode grew and never gave back | +50 | each channel grown by doubling as it decoded, never trimmed: the engine's memory is 211 MB where 9 MB, the floats and the bytes make 161 |
| the bundle's bytes, kept after decoding | +15 | every file stays in the engine, the recordings too, though nothing reads them again |
| the fetched files, in the Worker's JavaScript | up to +27 | garbage once given to the engine, until the next collection: 359 MB, 332 after one |
| **in all** | **359** | a page of the engine's memory never touched counts nothing, so the rows add up to a little more |

- **No copy across the Worker boundary:** the Worker fetches the bundle itself (`bundle.mjs` runs there), and copies each file once, into the engine.
- **The feeds' second engine module costs nothing here:** it is made at a feed's first act, and a cut track opens no feed. Made, it holds no file.
- **`render()`** built a second engine whose cache decoded every recording again, with the same slack, into memory that is never given back: the engine's memory went from 211 to 437 MB, and from 437 to 455 MB at a second `render()` (its 13 MB WAV grown by doubling, and held until the next call). The page: 561 MB.
- **Whole**, the same parts: the engine's memory 692 MB (462 of floats, 174 of slack, 52 of bytes), the JavaScript's garbage 63 MB.

So the note was wrong in two ways: it counted each recording twice (its bytes and its floats), where the decode's slack was a third part, as big as a third of the floats; and it left out that the WebAssembly memory a `render()` grows is never given back.

### What track 3 changed

- **Held as the file's numbers, in memory as big as its frames** ([ABI-2](../../architecture.md#kernel-abi-reservations)): a 16-bit recording as 16-bit integers, each scaled to its float as `m2.asset_read` copies it, in the app and on the web. A decode makes room for the frames its header says (a million at most, as a header's word is cheap) and gives back what it didn't use. A read costs a multiply a frame: 24.3 ns for a read of 131 frames where floats take 18.6 ns, natively.
- **Decoded once, as the song opens** ([WEB-58](../../architecture.md#the-web)), and shared, read-only, by the live engine, each `render()` and each take; the bytes of a pack's recording let go as it is decoded (a song's own file a clip plays keeps them). A `render()`'s WAV is made in room for its frames, and let go once the page has copied it.
- **Counted before any fetch:** `open(url, { maxMemory })`, 256 MB unless the page gives another, refuses a song whose recordings would hold more, in words. A bundle that holds a recording in part is format 2, so an older `@music2/web` (0.5.3 and before) refuses it in words rather than read the cut as damaged ("This bundle is format 2 (music2 0.5.3 wrote it); this @music2/web reads format 1. …"); every other stays format 1.

Measured after, the same way:

| The groove's bundle | Once open | While it plays | After a whole `render()` | The engine's memory, open → after two `render()`s |
|---|---:|---:|---:|---:|
| every recording left out | 181 MB | 172 MB | 201 MB | 9 MB |
| cut, before | 359 MB | 340 MB | 561 MB | 211 → 455 MB |
| **cut, after** | **277 MB** | **259 MB** | **331 MB** | **77 → 97 MB** |
| whole, before | 790 MB | 735 MB | 1,271 MB | 692 → 1,379 MB |
| **whole, after** | **518 MB** | **462 MB** | **535 MB** | **241 → 259 MB** |

Cut, the groove now adds 96 MB to the page once open: its 69 MB of recordings, about 9 MB of the engine's own, and the JavaScript's garbage until a collection (249 MB after one). What is left, in order of size: std's kernel memory, 32 MB for the song and 32 MB more for each `render()` until the page collects it, which is the sandboxes' (not this track's); the fetched files in JavaScript until a collection (2 × the bundle); and, at its peak as the song opens, the bundle's bytes beside the recordings decoded so far, which decoding each file as it arrives would save. Decoding as read (the third way above) is the next step after those.

A page knows before it downloads: the manifest gives each recording's frames kept, channels and bits, so `open` refuses a song too big to hold, in words, before any file but the manifest is fetched ("This song needs 137 MB of memory to play; this page allows 128 MB."). The default, 256 MB, as `maxBytes`'s: with the page's own (about 180 MB in Chrome) a page stays under half a gigabyte, which an iPhone that plays music2 (iOS 16.4 and later, 2 GB of memory at the least) should have room for. It is to be checked on the owner's iPhone, with the iPhone check page ([WEB-45](../../architecture.md#the-web)), in track 5: the website's song must open there.

## 5. Loading

### Progress

`open(url, { progress })` already tells the bytes as they come, from the Worker ([WEB-9](../../architecture.md#the-web)), and `gameAudio`'s `progress` tells each item's state, `downloading` then `preparing`, with a fraction that never goes back ([GAME-83](../../architecture.md#loading)). A cut bundle needs nothing new there: it is smaller, and `preparing` includes decoding.

### Decoding

Natively, libFLAC decodes the cut recordings in 0.14 s (the band, 17 million samples) and 0.29 s (the orchestra, 39 million). `claxon` in a Chrome Worker, measured in track 2 on the kit's groove, cut (180 recordings, 13.9 MB of FLAC, 34 million samples, 137 MB as floats): about **270 ms**, 350 ms the first time; whole (540 recordings, 50.9 MB): about 960 ms. Under the 1 s this note set, so decoding at first use (section 4, 3) needn't come sooner. How it was measured: `render({ seconds: 0.01 })` through `@music2/web` in headless Chrome 133 on the server (each builds a renderer, which decodes every recording the song reads, `Cache::offline`), against the same bundle with every recording left out, which builds and stops at its first block's miss (85 to 90 ms); three times each, the first slower.

### Starting before everything has arrived

Each recording's first use is known at export (the first note that reaches it). If the files come in that order, the song can start once the rest will arrive before it is needed. Measured from the cut FLAC sizes, at a steady rate:

| Connection | Band: all in | Band: could start | Orchestra: all in | Orchestra: could start |
|---|---:|---:|---:|---:|
| 5 Mbit/s | 25.3 s | 6.7 s | 48.3 s | 7.3 s |
| 10 Mbit/s | 12.7 s | 3.1 s | 24.1 s | 1.9 s |
| 25 Mbit/s | 5.1 s | 1.2 s | 9.7 s | 0.8 s |
| 50 Mbit/s | 2.5 s | 0.6 s | 4.8 s | 0.4 s |

Worth it on a phone, so it is planned, but **later**, and safely: the Worker **waits** before a block whose recordings haven't arrived (the ring underruns, which is counted), and never plays a miss, so the frames stay the render's, only later. A seek, a loop or a part change waits for what it needs, by each recording's uses in beats, which the manifest would carry. A feed can't open until its track's recordings are in. The first version waits for everything, as today: simpler, and on a fast line the bar is short (2.5 s for the band at 50 Mbit/s).

### The cache

The loader keeps each file by its hash ([WEB-8](../../architecture.md#the-web), [NET-7](../../architecture.md#network)), so a second visit fetches nothing. The cut depends on the notes, so a changed song changes its recordings' hashes and they are fetched again; an unchanged one, exported again, gives the same bytes and fetches nothing. A recording kept whole is the pack's own file, so two songs of one site share it. A browser keeps Cache Storage per site, so two sites never share a file.

## 6. Packs from elsewhere (later)

### What it buys, honestly

The owner's "real feature" is a page that downloads packs. But a whole pack is the wrong thing to send a visitor: the recorded band plays 8% of the audio its instruments name, and the groove 30% of the kit. Downloading from music2's library or a vendor helps in two cases: a developer who doesn't want to host recordings, and a game whose several songs share instruments (then one copy of each recording, kept by hash, serves them all within the site). Neither is needed for the front page, and the front page may make no request to another site ([SITE-3](../../architecture.md#the-website)). So it comes after the website.

### By hash, from music2's library

- The library is live: 11 recorded packs, about 1.8 GB, at `https://music2-packs.suite2.app` ([REG-11](../../architecture.md#registry)). Its bucket keeps every file of every version at `blobs/sha256/<hex>`, by its hash ([REG-5](../../architecture.md#registry)).
- So a bundle needn't hold a recording: its manifest names the pack file's SHA-256, and the page fetches `<source>/blobs/sha256/<hex>` from a source the page names (`open(url, { packs: ["https://music2-packs.suite2.app"] })`). The bundle's manifest, which the page pins with `integrity`, names every hash, so a source can't change what plays; at worst it fails to serve.
- A cut is the first part of the pack's file (section 2), so the page asks for those bytes with a `Range` header and checks them against the cut's own hash, in the manifest: the same bytes a bundle would hold.
- Worth it once the library's packs are FLAC (section 3): today they are WAV, 2.5 times the size.
- **CORS.** Measured on 2026-12-13: `catalog.json` answers 200 with no `Access-Control-Allow-Origin`, and a preflight (`OPTIONS`) answers 403. So today no page can read the bucket. It needs a CORS rule on the R2 bucket: any origin, `GET` and `HEAD`, the `Range` header. That is the owner's Cloudflare setting.
- **NET-7 changes:** today `@music2/web` fetches only under the bundle's address. It would also fetch from the sources the page names, only files the manifest names by hash, with no cookie and no referrer. The source still learns a visitor's address and the page's origin, as any CDN does; the page opts in by naming it.

### A vendor's address

The same, from any source that keeps the same layout, `blobs/sha256/<hex>`: a vendor running `m2 registry build` on its own bucket gets it for free. `m2 check-address` ([GAME-86](../../architecture.md#loading)) would check a source's CORS as it checks a bundle's. A vendor's pack with kernels of its own is a stranger's code, so [WEB-4](../../architecture.md#the-web) and WEB-15 hold: a cross-origin isolated page and the watchdog. A pack of recordings for std's Sampler, as the library's are and the kit is, runs no code of its own.

### Licences and credits

- The library takes CC0, CC-BY 3.0 and 4.0, MIT, Apache-2.0, BSD and ISC (design D6). Ten of its packs are CC0. Two that the website's song would play ask for a credit: `@m2/grand-piano` (**CC-BY 3.0**, Salamander: Alexander Holm's recordings) and `@m2/acoustic-drums` (**CC-BY 4.0**, Naked Drums by Wilkinson Audio). A page that plays them gives out their recordings, so it must credit them where the song plays.
- The manifest already carries each recording's credit ([WEB-6](../../architecture.md#the-web)), but a page can't read it. So `@music2/web` gives `song.credits`, one line per pack (name, version, authors, licence, and whether it asks for a credit), and the export prints which packs ask for one.
- A cut recording is changed. CC-BY 4.0 asks a credit to say so, and 3.0 asks it of an adaptation; it costs nothing, so the credit always says "cut by music2".
- A recording the cut dropped isn't given out, so it needs no credit.

### Paid packs: the plain truth

Anything a browser plays, a visitor can save: from the network tab, from Cache Storage, or by recording what comes out of the speakers. Encrypting the files doesn't help, as the key must be in the page; a browser's DRM protects a media element's playback, not samples handed to an engine. So a page that plays a paid pack gives its recordings to every visitor. What music2 can do: send only what the song plays (the recorded band gives out 237 s of the 2,777 s its instruments name, cut), say so at export ([WEB-6](../../architecture.md#the-web) already does), and leave it to the vendor's licence whether a web page may. It never pretends to protect them.

## 7. The plan

### The tracks

Each is one pull request with its test written first; the contract's edit comes first in each. The website's song plays live at the end of track 5. Tracks 1 to 3 are music2's code and may land as one pull request; track 4 is pack work and runs beside them.

| Track | What | Its test, written first | Needs |
|---|---|---|---|
| 1 `web-pack-read` | On the web, `Project::data` reads a pack's recordings from the bundle's snapshot, never the disk: `pack::package_file`'s listing and the hash come from the given bytes, as a song's own `assets/` already do. Closes gap #64's "a pack's own sample read on the web" | a fixture song on a tiny test pack (a WAV and a FLAC recording, a loop, a release sound, two takes), exported, renders in Node and in a Chrome Worker to the app's bits (new lines in `e2e/renders.sha256`). It fails today with `asset.missing`. By hand: the kit's groove plays in Chrome | — |
| 2 `web-trim` | The export keeps only what the notes reach (section 2): each cut the first part of the pack's file; the manifest lists each recording a kernel names with its whole length, rate and channels, what it kept, and the pack file's hash; the engine reads a declared cut and gives a kernel the whole length, silence past it, a miss told as a fault; the export's checking render; the refusals and their words; `--whole [<track>]`; the export prints the per-track tables, bytes and memory | the fixture bundle, cut, renders the app's bits with no miss; a Rust test of the silenced-store proof; a FLAC cut on a frame and a WAV cut on a sample frame read as the frames named, and one a byte short refused as damaged; the feed and the raised `release` refused in words; a miss made on purpose told once as a fault; `claxon`'s decode time in a Chrome Worker for the groove, written down | 1 |
| 3 `web-memory` | `open`'s `maxMemory`, counted from the manifest before any fetch, refused in words; a 16-bit recording held as 16-bit numbers, in the app and on the web | the fixture's renders unchanged, bit for bit, in the app and the page; the held bytes of a 16-bit recording are half its floats'; a song over `maxMemory` refused before its first recording is fetched | 2 |
| 4 `packs-flac` | New versions of music2's WAV packs with FLAC recordings (`@m2/strings`, `@m2/guitars`, `@m2/basses`; the rest after), listed in the library. Pack work: no music2 code | each version passes `m2 pack check`; a song moved to it renders the bits it rendered on the WAV version (FMT-24's rule) | — |
| 5 `site-recorded` | A song for the front page in `site/songs/`: `@m2/acoustic-drums`, the piano 0.2.0, bass, guitars and strings, about 60 to 90 s. The page plays it live from Play, with a loading bar and the two packs' credits, in place of the MP3s. `ci/site.sh` gets its packs from the library by the lock's hashes ([REG-17](../../architecture.md#registry)) | the suite `site`: the page opens the bundle and plays from a click, the frames the render's. CI may not reach the library (REG-11), so the suite plays a stand-in song on the test pack; the release's site build plays the real one. By hand: it opens and plays on the owner's iPhone | 1 to 4, `song.credits`, the owner's yes on the song |
| 6 `web-credits` | `song.credits`; the export says which packs ask for a credit (or in track 5) | the fixture's credits as the manifest has them; a CC-BY pack's line says so | 1 |
| later `web-early` | Starting before everything has arrived (section 5): files fetched in order of first use, each recording's uses in beats in the manifest, `open(url, { start: "early" })`, the Worker waiting, never a miss | the suite `web-load`'s slow server: Play starts before the last byte, and the frames are the render's, later by the waits | 2 |
| later `web-decode-late` | Decoding each FLAC frame at its first read, on the web first (section 4, 3); the app's side is gap #22 | the renders' bits unchanged; the groove held in about its FLAC's bytes | 3 |
| later `web-sources` | Packs by hash from a source the page names (section 6): NET-7's change, `Range` for a cut, `m2 check-address` for a source | a local source with CORS: the bundle plays the same bits; a source without CORS refused in words; a changed file refused by its hash | the bucket's CORS rule (the owner); track 4 |

### Rules to add to `docs/architecture.md`

| Id | Where | What it says |
|---|---|---|
| WEB-54 | The web | A page reads a pack's recordings from the bundle's bytes, by the path the graph names, and gets the app's `DataSet`; never a disk (track 1) |
| WEB-55 | The web | What `m2 export --web` keeps of each recording: the regions a note reaches, every take, each cut to its reach by section 2's table, as the first part of the pack's own file; other kernels' files whole; `--whole`; the export checks its cut with a render, and prints what it cut |
| WEB-56 | The web | A cut recording in the engine: its whole length to the kernel, the frames held exactly those the manifest names, silence past them, a miss told once as a fault in words. FMT-24 names this one exception to "shorter than its header is damaged", and kernel-abi.md's streaming paragraph names the web's cut |
| WEB-57 | The web | What a page refuses on a cut track, in which words: a feed's open, a `set` that raises a gated Sampler's `tune` or `release`; a track whose Sampler other controls reach is kept whole |
| WEB-58 | The web | What a page holds of a song's recordings: decoded once as it opens, shared read-only by every renderer, a pack recording's bytes let go; `maxMemory`, counted from the manifest, refused before any fetch (built, track 3) |
| ABI-2, amended | The asset import | A host may hold a recording as its file's integers (16 bits or fewer), scaled as each is read: the kernel reads the same floats (built, track 3) |
| WEB-59 | The web | `song.credits`, and the export's credit lines |
| SITE-7 | The website | The front page also plays a whole song live, served by the site itself, swapped by its folder (built as a new rule, SITE-4 kept for the game demo; the owner's song plays music2's own synths) |
| Later | | WEB-60, starting early (waits, never misses); NET-7 amended and WEB-61, pack sources by hash; the bucket's CORS rule in REG-5's setting-up |

[gaps.md](../../gaps.md) #64 loses "a pack's own sample read on the web" in track 1, and gains, until built: starting early, decoding as read, packs by hash from a source, a reach for a Sampler behind a note effect (kept whole until then), and an encoder for someone else's WAV pack.

## Decisions for the owner

1. **FLAC, not lossy**, carried as each pack ships it; music2's WAV packs move to FLAC in new versions. A page's song keeps the app's bits; the recorded band is about 16 MB rather than 5 MB. Recommended.
2. **Cut by default** for a recorded track, with `--whole`: a page can't feed it new notes or raise a gated sound's `tune` or `release`. Recommended.
3. **The website's song**: the recorded kit, the piano 0.2.0, bass, guitars and strings, with both CC-BY credits on the page.
4. **A memory limit a page can count on**, its default set by what the owner's iPhone holds.
5. **Packs from the library in a page come later**, after the website, and need the bucket's CORS rule (a Cloudflare setting). The front page keeps making no request to another site.

## Risks

| Risk | What guards it |
|---|---|
| A phone runs out of memory | cut and held as 16-bit numbers, the groove's kit is 69 MB (462 MB whole as floats); `maxMemory` refuses in words before any download; the website's song is opened on the owner's iPhone before it ships; decoding as read is the next step |
| The reach misses a case, and a page plays silence | the export's checking render fails the export; a miss on the page is a fault in words; anything the model doesn't know is kept whole |
| The site's CI can't fetch real packs (no test reaches the internet) | the suite plays a stand-in on a test pack; only the release's site build fetches, pinned by hash |
| `claxon` in a Worker is slow | measured in track 2; decoding at first use if it is |
| Pack versions | measured on the copies on this server: the orchestra's lock names older builds than the library's 0.1.0, the band's packs are the folders the library was made from, and the piano 0.2.0 isn't final. Sizes will move a little; the method doesn't |

## How it was measured

On the server, 2026-12-13, with `m2` 0.5.1 (a build of main) and main's engine module, a scratch `HOME` and copies of the songs and packs (nothing of the showcase's or the kit's folders written; the kit got from its local bucket with `m2 pack get`).
- **The bundles:** `m2 export --web` of each song; sizes from its `m2web.json`.
- **Does it play:** the bundle's files given to main's `m2_web.wasm` in Node 24, as `render-node.mjs` does, then `open`. `claxon` in the module: its source paths are in its names.
- **The reach:** a short Python script over each bundle's `ir.json` (each `std:regions` kernel: its recordings, its regions' values, its `tune`, `release` and `mode` inputs, the lane that feeds its voices), the lanes' notes, the tempo map, and each recording's header; by section 2's table.
- **The proof:** the store copied, each recording rewritten with libsndfile in its own format with frames past its reach set to 0 (or all of it, when no note reaches it), the packs renamed into a scratch scope so the store's hash check (`pkg.changed`) passes, and the songs pointed at them; then `m2 render`, whole and with `--from`.
- **Sizes:** libsndfile 1.2.2 (libFLAC levels 0, 5 and 8; Opus at about 96 and 128 kbit/s, each recording resampled to 48 kHz first, as Opus has no 44.1 kHz); gzip from Python's `gzip` at level 9. Memory: frames × channels × 4 bytes as floats, × 2 (or 4, for 24-bit) as the file's numbers, from each header.
- **Loading:** each recording's first use from the reach, the files in that order at a steady rate; the decode with libsndfile's FLAC reader.
