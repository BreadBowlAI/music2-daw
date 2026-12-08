# A game preview in the app

**In short**
- **The aim.** A musician making a game's audio in the app hears what the game will do with it: a move to a part on the next bar, a stinger over the music, a sound effect's takes one after another, and a game value set the way a game sets it. Before this, those existed only in a web page ([the games note](design.md)), so the app was no longer where game audio is made. The owner approved a game preview in the app on 2026-12-08.
- **Where.** A card, **Game preview**, at the timeline's lower right, opened from View ▸ Game Preview, as the keyboard piano is. It has two pages, **Music** and **Sounds**, the two things a game opens (`gameAudio({ music, sounds })`). Music lists the song's parts, stinger tracks and game values; Sounds lists its sound effects. Each row plays its thing when clicked.
- **Marks.** A stinger track carries a small lightning mark wherever tracks are listed: its header, its Mix strip and the card. A marker's menu offers **Move here on the next bar**.
- **The same engine.** Each control sends the web's own engine command: a move is `Cmd::To`, a stinger is `Msg::Stinger`, a sound effect is the take `take::bake` makes, played as it is baked. So a move and a stinger land on the same frame and give the same bits as a page's, which tests check against the web's records (`e2e/parts.sha256`).
- **Agents.** `GET /api/game` lists what there is to play, for agents too. The acts that play or move are the musician's, as the transport and audition are (AGENT-11): an agent can't hear, so it measures the same offline with `m2 listen` (`--bars`, `--stinger`, `--value`). The lead decided so on 2026-12-08, over this note's first draft, which opened them to agents.
- **Status:** being built by track `game-preview`, from 2026-12-08. The owner delegates look-and-feel calls; this track made the ones below by the taste guide and what good Mac apps do, and each is reversible (section 7).

## Words used here

| Word | Meaning |
|---|---|
| part | a stretch of the song a game moves between, from its marker to the next (GAME-10) |
| move | the song jumping to a part's start on a beat or bar line, then looping the part (`to()`, GAME-12) |
| stinger | a short phrase played over the music from the next beat or bar line (GAME-14) |
| stinger track | a track declared with `stinger()`: its clips play only as stingers, never where they sit |
| sound effect | a track of a sound bank: a short sound a game plays when something happens |
| take | one clip of a sound effect's or a stinger's track: one way it sounds |
| bake | render a take once, alone, into a buffer that is then played as it is (GAME-22) |
| listening only | heard now, written nowhere: the song's files don't change |

## 1. What the musician does

1. Opens the game's music in the app, and View ▸ Game Preview. The card shows **Music**: the parts (explore, fight, boss), the stinger tracks (win, lose) and the game values (danger).
2. Presses Space. The song plays. Clicks **fight**: the row says "on bar 4", and on bar 4's first beat the song jumps to the fight and loops it, as `audio.music.to("fight")` does.
3. Clicks **win**: on the next beat the win jingle plays over the music, one of its takes, never the same one twice in a row.
4. Drags **danger** up: the drums come in, as the game's `set("danger", 1)` does. The song's code still says 0; the value shows in the accent colour, listening only, and ⌥-click puts it back.
5. Opens the sound bank, and the card's **Sounds**: each sound effect is a row. Clicking **coin** plays one of its two takes, as `audio.play("coin")` does: the take alone, through the bank's mixer, the other take next time.

## 2. Where it lives, and why

**A card at the timeline's lower right, opened from View ▸ Game Preview.** It floats over the lanes, 16 px in from the timeline's corner, `raised`, `shadow-lift`, as the keyboard piano's card does (taste.md §3.9); when both are open, the game card sits above the piano's. It is closed until the musician opens it, and stays open per window while the song is open.

- *Why a card:* the preview is something you play, like the keyboard piano, not a place you edit. Logic keeps its Musical Typing and Step Input keyboards in small floating windows for the same reason, and Wwise's Soundcaster and FMOD's Sandbox, the game audio tools, are separate panes that gather events, states and parameters in one place to try them. The timeline stays in sight under it, so the musician sees the playhead jump.
- *Why closed by default:* most songs aren't game audio. Nothing of it shows for them but the menu item.
- *The other choices:*
  - a fifth dock view, Game, beside Graph, Notes, Mix and Code. The dock has room, but its view is one choice for the window (§3.7) and a fifth tab would sit in every song's dock, a dead end for most;
  - a panel down the right of the window. music2 has none, and it would take the lanes' width for good while open;
  - controls only where things already are (a play button in each track header). A sound bank has twelve tracks and no other game feature; the parts, stingers and values would be scattered over three places.

**Music and Sounds.** A song is the game's music or its sound bank, and nothing in the files says which (the games note, decision 3). So the card has a segmented control at its top, **Music · Sounds**, the words of `gameAudio({ music, sounds })`. It opens on Music when the song has a part, a stinger track or a game value, else on Sounds; the musician's choice is kept per song for the window.

## 3. The controls

### The card

```
┌ Game preview      [ Music | Sounds ]  × ┐
│ PARTS             [Now|Beat|Bar|End]    │   each move waits for this line; Bar unless chosen
│   explore                 bars 1–2      │
│ ▸ fight                   on bar 4      │   waiting: in the accent, then playing (the ▸)
│   boss                    bars 5–6      │
│ STINGERS               [Beat|Bar]       │   Beat unless chosen
│ ⚡ Win                    1 take        │
│ ⚡ Lose                   take 2 of 3   │   the take it played last
│ GAME VALUES                             │
│   danger   [██████████░░░░░░]  0.62     │   a bar (DV-14); listening only
└─────────────────────────────────────────┘
```

- 280 px wide; at most the timeline's height less 32 px, its rows scrolling inside. A 32 px head in `chrome` with the title in `text-sm` 600, the segmented control and a close button (`X`, "Close the game preview").
- A section's header is `text-xs` 600 `fg-muted`, with its timing at its right as a segmented control. A row is 28 px, a button, `text-sm`: its name, and at its right in `text-xs` `fg-muted` what it is or what it just did.
- **Parts:** one row for each part (GAME-10), named by its marker, with its bars. A click moves there on the line chosen above (`to(part, { at })`). While the move waits the row says "on bar 4" (or "on beat 9.5", "now") in `accent`; the part the playhead is in has a `Play` glyph (filled, 12 px) before its name. With no markers the section says "Mark the song's parts with markers on the ruler: each marker names a part." Stopped, a move lands at once: the playhead goes to the part, which loops.
- **Stingers:** one row for each stinger track, its colour chip, its label, and its number of takes; once played, "take 2 of 3". A click plays one on the line chosen above.
- **Game values:** one bar each (DV-14's bar: drag up and down, ⇧ fine, the arrow keys step it, ⌥-click or ⌫ resets), named by the value's name, over its declaration's range. Moving it is **listening only**: the value plays as a game sets it, and the code keeps its default. A value set here shows its number in `accent`, its tooltip "As the game sets it, listening only: the song's code says 0.00. ⌥-click to hear the song's own." The values come back to the code's when the song closes. The knob on the value's node (GAME-5) stays the one that writes the code.
- **Sounds:** one row for each sound effect (each track with a clip on a notes or audio lane, GAME-21; a stinger track is music, so it isn't one), its colour chip, label and takes; once played, "take 1 of 2". A click plays one take now.
- Keyboard: Tab goes through the rows and controls; Return or Space on a row plays it (Space only while a row has the focus); Esc closes the card when the focus is in it.
- A move waiting says its line as a bar ("on bar 2") or, on a beat inside a bar, as the transport shows a position ("on 3.2.1").

### Marks and the markers

- **A stinger track's mark:** Lucide `Zap`, `fg-muted`: 14 px after the track's name in its header, where the Bus tag sits; 12 px before its name in its Mix strip, where a bus's mark sits; and on its row in the card. Its tooltip: "Stinger: its clips play only when a game calls for one, over the music. Game preview plays one." One mark, one meaning, everywhere (taste.md §2.12): `Zap` is used for nothing else.
- **A marker's menu** gains, after Loop to next marker and Select to next marker, a line and **Move here on the next bar**: `to(<that part>, { at: "bar" })`, the default a game's `to()` has. Moving on another line is the card's. The plain click on a marker is unchanged: it goes there at once.

### What the musician hears

| Control | Heard | As a game does |
|---|---|---|
| a part | the song jumps on its line, then loops the part | `music.to(part, { at })` |
| a stinger | one take, over the music, from its line | `music.stinger(track, { at })` |
| a sound effect | one take, alone through the bank's mixer, now | `audio.play(name)` |
| a game value | every place that reads it, at the next block | `music.set(name, value)` |

## 4. In the engine: what it reuses

| Control | Engine path | Shared with the web |
|---|---|---|
| a move | `Cmd::To { start, end, at }` (GAME-12), sent as the page's Worker sends it; the part from the markers as `m2_editor::markers::parts` reads them (GAME-10) | the same command, the same line, the same jump |
| a stinger | `Msg::Stinger { generation, slot, clip, at }` (GAME-14) | the same message; the take drawn as a page draws it |
| a sound effect | `m2_runtime::take::bake` (GAME-22), then **`Msg::Take`**: the frames mixed into the engine's output from the next block line | the same bake; a page plays the baked buffer with the browser's own player from its next block |
| a game value | a cell write to the value's group (`Player::set_cells`, RENDER-22, GAME-4) | a page's `set` without `over` |

Two small engine additions:

1. **`Msg::Take`**, the frames of a baked take: the engine adds them to its output after the song's block is made, as it adds the metronome's click, from the block line where it reads the message. So a take plays over whatever the song plays, at the engine's rate, through the app's output device, and never in an export or a render (they make no engine, RENDER-1). Up to 16 play at once; a 17th replaces the oldest. A Stop leaves them (a game's sound effect isn't the music's), Stop All Sound (⌘.) ends them, and one sent while an export holds the engine is refused, as a live note is. The engine doesn't fall idle while one plays, so a take with a silent gap (the jump's second blip) plays whole.
   - *Why not through a track:* a take is the whole bank's output with that clip alone, started fresh at its clip (GAME-22). The song's own engine can't be that, but its output can carry it, as the browser's output carries the buffer.
   - *Why not the web view's own `<audio>`, as a library preview plays:* that sound goes to the system's default output, not the device chosen in Settings, and can't be heard with the song's mix timing. Audition, the keyboard piano and MIDI keyboards all play through the engine; a take does too.
2. **The part lines.** A move at `"end"` with no loop lands on the next part's line (GAME-12), which the renderer holds (`Renderer::set_part_lines`). The app sets them on every plan it sends, from the markers, and sends new ones to the plan that plays when the markers change (**`Msg::PartLines`**, in order behind activations, the old list retired off the audio thread). A page's are fixed: its bundle's parts.

The engine's status also says what the transport loops and the line a move waits for, so the app shows the move waiting and the loop the move set when it lands, as a page's `state` events say `to` and `moved` (GAME-12).

## 5. The draws

A stinger's take and a sound effect's take are drawn as a page draws them (GAME-14, GAME-24): mulberry32, never the one the track played last when it has two or more, the first time the `⌊r × n⌋`th, then the `⌊r × (n − 1)⌋`th counting past the last. The app keeps one generator for the open song, seeded from the system's random numbers when the song opens. A route given `seed` starts it again from that seed, and forgets the takes played last, as a page opened with that seed: so `{"track": "lose", "seed": 7}` plays the take a page opened with seed 7 plays first, which the record `parts-stinger-lose-seed-7.f32` holds.

## 6. Routes

None writes a file or takes an undo step, so each answers a read-only window too. `GET /api/game` is open to agents; the four acts are the musician's (AGENT-11): the tools key gets 403, and `m2 call` refuses them before sending. An agent measures what they play with `m2 listen` instead: a part's bars with `--bars`, a stinger with `--stinger`, a game value with `--value` (GAME-43, GAME-44).

| Route | Body | Answer |
|---|---|---|
| `GET /api/game` | | `{music, sounds, values, waiting}`: the parts (`{name, start, end, bars}`), the stinger tracks and the sound effects (`{track, label, takes}`), the game values (`{name, value, song, range, unit, set}`), and the move waiting (`{part, at, beat}` or null) |
| `POST /api/game/to` | `{"part": "fight", "at": "bar"}` | `{part, at, start, end, waiting}`: `waiting` is the beat of the line it waits for, null when it landed at once |
| `POST /api/game/stinger` | `{"track": "win", "at": "beat", "seed": 7}` | `{track, take, takes, clip}`: the take played, from 1 |
| `POST /api/game/play` | `{"sound": "coin", "seed": 7}` | `{sound, take, takes, clip, seconds}` |
| `POST /api/game/value` | `{"name": "danger", "value": 0.8}`, or `"value": null` | `{name, value, song}`: what plays, and the code's |

Each refuses in a page's words, the fix first (a part or a track the song hasn't, an `at` that isn't one).

## 7. Choices, reversible

| Choice | Why | To undo it |
|---|---|---|
| a floating card, closed by default | a thing you play; out of the way of songs that aren't game audio | move `GamePreview` into the dock as a view |
| Music · Sounds | the API's two words; a bank and a song look alike | show every section at once |
| `Zap` for a stinger | a cue that fires; the icon set has no "stinger" | another Lucide icon, in one place (`StingerMark`) |
| values listening only | a game sets them; a preview that wrote the code would start the game there (the dogfood test's request 3, GAME-43) | write through the node's knob instead |
| one marker menu row, at `"bar"` | `to()`'s default; the card has every line | more rows |
| no key for the card | none in Logic or Live to follow; the View menu and the palette have it | a ⌘ chord in `menu.rs` |

## 8. Rules and tests

GAME-60 to GAME-65 in [the contract](../../architecture.md#games):

| Rule | What | Its test, first |
|---|---|---|
| GAME-60 | the card, its pages and rows; the marks; the marker's row | the browser suite `game-preview`: each control clicked, what the engine did read back from the server |
| GAME-61 | a move from the app: `Cmd::To`, its part lines, its waiting and landing | through the server with a driven player, a move's frames are `e2e/parts.sha256`'s |
| GAME-62 | a stinger from the app, its draw | the server's stingers are the records' bits; 12 of `lose` seeded 7 draw as a page |
| GAME-63 | a sound effect's take from the app: the bake, `Msg::Take` | the engine's output is the music plus the baked frames from the block line; the bank's takes drawn as `play()` |
| GAME-64 | a game value set listening only | the value plays, survives a new plan, never written; null puts back the code's |
| GAME-65 | the routes: `GET /api/game` for agents, the acts the musician's | each route over HTTP, with the tools key and the page's; refusals in words |

## 9. Left for later

- `play()`'s `pitch`, `volume` and `vary`, and a value's glide (`over`, GAME-6): the card plays each as the game does with none.
- A stinger track's clips are drawn in the arrangement as every clip is, though they play only as stingers.
- The beat, bar and part events (GAME-15) have nothing to show in the app.

## 10. As built: departures

| The note said | Built | Why |
|---|---|---|
| the header's mark before the name | after it, where the Bus tag sits | the header's other marks (Bus, Live, Takes, a problem) all follow the name |
| a value's bar types a value on a double-click | it doesn't yet | the bar's type-in belongs to the graph's knobs (a lease and a write); a listening-only one needs its own |
| (not said) | a move while stopped answers at once; while playing, the route waits up to 1 s for the engine to take it | so its answer says the line it waits for, as a page's `state` event does |
| (not said) | `/api/graph/status` says `takes`, how many play | the browser suite reads what the engine plays from it; a take is mixed after the song's meters, which never see it |
| Sounds lists the sound effects | in GAME-21's order, by key | the order `gameAudio`'s `sounds` lists them in |

