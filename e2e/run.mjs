#!/usr/bin/env node
// Runs the browser suites against the headless music2 server, each on its own fresh server.
//
//   M2_HEADLESS=<headless binary> node e2e/run.mjs <suite|all> [kind] [options]
//
//   suite    one of the names in SUITES below (or "all": every suite, each on a fresh server)
//   kind     the fixture the suite gets (default: the suite's own, see SUITES):
//              proj    examples/first-song open        node suite <root>
//              cables  a one-file song (fixtures/)     node suite <root>
//              fix     examples/first-song open        node suite <root> <home> <project>
//              attn    same as fix                     node suite <root> <home> <project>
//              empty   no project open                 node suite <root> empty
//              none    no project open                 node suite <root> <home>
//              export  examples/first-song open        node suite <root> <home> <project> <m2 cli>
//              library as export, and a registry: a bucket the m2 cli's robot builds from the three
//                      packs in fixtures/library, served over http on this computer while the run lasts
//                      (M2_REGISTRY names it); a path prefix written in <root>/library/drip is
//                      answered half, then held until that file is gone
//              web     no server: the suite serves the web engine itself (web-renders, web-net, web-player,
//                      web-bits, web-play, web-rate, web-life, web-vite, web-vite-play,
//                      web-vite-plugin, web-values, web-parts, web-sfx, web-sfx-bake, web-game,
//                      web-load, web-bundlers, site)
//                                                      node suite <root> <home> <m2 cli> <engine>
//   --repo <dir>   the checkout examples/first-song is copied from (the <root>/proj of every kind),
//                  passed on as E2E_REPO to the suites that copy an example themselves (live3b:
//                  examples/with-plugins; fx-fixes: examples/first-song). Default: the repo this
//                  e2e/ folder lives in. It does not change what the server serves: web/dist, std,
//                  templates/ and the projects behind "Open an Example" come from the source tree
//                  the headless binary was compiled in (crates/server's CARGO_MANIFEST_DIR), unless
//                  M2_STD / M2_TEMPLATES / M2_EXAMPLES are set. So use the checkout the binaries
//                  were built from; a note says so when the binary wasn't built in --repo.
//   --out <dir>    where each run's scratch folder and log go (default: a new temp folder)
//   --keep         keep every scratch folder (logs are always kept, and so is the folder of a run
//                  that wasn't ok)
//   --quiet        don't stream a single suite's output (all mode never streams)
//   --jobs <n>     run up to n suites at once (default 1: one at a time, in the list's order). Each
//                  still gets its own fresh server, scratch HOME, folder and browser; the suites
//                  marked `serial` in SUITES run after the others, alone. Results print in the
//                  list's order whatever the order they finish in, with the same counts, rules and
//                  exit status as at --jobs 1.
//   --tier <pr|nightly>
//                  with `all`: only the runs of that tier. Each run in SUITES is in the PR tier unless
//                  it says tier: "nightly", with why (a speed bound, a known flake). Without --tier,
//                  `all` is every run, as ci/check.sh wants. Nightly runs are never weakened to move
//                  back: their cause is fixed, then the tag goes.
//   --shard <i>/<n>
//                  with `all`: only the i-th of n parts of the runs (after --tier), so n machines
//                  can share them. Each run is in exactly one part: the runs are dealt out longest
//                  first (by their `s`) to the part with the least so far, so the parts take about
//                  as long; within a part they keep the list's order. The parts of one --tier
//                  together are exactly the runs of that --tier without --shard.
//   --no-clap      with `all`: leave out the runs marked `clap` (live3b, ph-window), for a machine
//                  without the test plugins (CI's Mac); said at the start. Without it, a run that
//                  needs them and lacks them is PART, never ok
//   --late-sleeps  with `all`: leave out the runs tagged `sleeps`, for a machine whose sleeps
//                  last longer than they ask (GitHub's Mac runner: ci/pr.sh passes it when
//                  M2_LATE_SLEEPS is set); said at the start. Everywhere else they run
//   --changed <file>
//                  with `all`: the change this run is for, the paths it touches, one a line
//                  (ci/pr.sh suites writes it). A run whose entry in SUITES names `paths` is left
//                  out unless the change touches one of them: a path it names, or one under a
//                  folder it names (ending in /). Said at the start, and in the summary as PART runs
//                  are (WEB-52). Without --changed nothing is left out for its paths: every night,
//                  and ci/check.sh, run them all
//   --list         print the runs that would run, one name a line (with --tier, --shard,
//                  --no-clap, --late-sleeps and --changed), and stop: no server, no browser. What
//                  was chosen, and why, goes to stderr
//
// Environment:
//   M2_HEADLESS  the server: `cargo build -p m2-server --example headless` → target/<profile>/examples/headless
//   M2_CLI       the m2 command line, for the export suite (default: <M2_HEADLESS dir>/../m2)
//   E2E_CHROME   chrome-headless-shell (default: puppeteer's cache, version 133.0.6943.141, for this OS;
//                off the Mac the suites run it through chrome-as-mac.sh: chrome.mjs)
//   CLAP_PATH    where hosted CLAP plugins are found. Only suites marked `clap` get it (live3b, whose
//                plugin part needs Surge XT and Airwindows Consolidated there), and only when you set
//                it: there is no default, so your own plugin folder is never used unasked
//                (CLAP_PATH=~/Library/Audio/Plug-Ins/CLAP uses it). Without it live3b skips that
//                part, and the run is PART, not ok. Every other suite runs WITHOUT CLAP_PATH,
//                fx-fixes in particular.
//   E2E_TIMEOUT  seconds a suite may take (default 600)
//   M2_WEB_ENGINE  the web engine module, for the `web` kind (default:
//                <target>/wasm32-unknown-unknown/release/m2_web.wasm, beside M2_HEADLESS's target):
//                cargo build --locked --release --target wasm32-unknown-unknown -p m2-web
//
// Every run gets a fresh scratch HOME (<root>/testhome) for both the server and the suite, so
// nothing reads or writes the real ~/.music2 or ~/Music.
//
// A run is ok only when the suite exited 0, printed no FAIL and no SKIP line, and passed exactly
// the number of checks SUITES expects of it. One that passed but printed a SKIP, or passed another
// number of checks, is PART, with the reason: part of it didn't run, or the suite changed and its
// `expect` here (and the README's table) must follow. Exit status: 0 when every run was ok, 1 when
// any failed, 3 when none failed but some were PART, 2 for a usage error.

import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { real as chrome, firefox } from "./chrome.mjs";

const E2E = path.dirname(fileURLToPath(import.meta.url));

// [suite, default kind, options]. Order is the order of `all`. `expect`: the checks the suite
// passes on that kind at 933f4de (the README's table). `clap`: the suite gets CLAP_PATH. live3b's
// 51 include the 11 of its plugin part: without CLAP_PATH it passes 40 and prints a SKIP.
// `serial`: with --jobs above 1, the suite runs after the others, alone, for the reason its comment
// gives (none needs it at present: what suites share was checked, see the README's "In parallel").
// `s`: about how many seconds the run takes, one at a time on the Linux server (2026-10-21), so
// --shard can make parts of about the same length; it needn't be exact. `tier: "nightly"`, with
// `why`: the run is left out of the PR tier (--tier pr) and runs in the nightly one, for one of
// three reasons only. speed: it judges how fast something happens (a bound under 2 s, a rate), so
// a slow or busy machine fails it with correct code; a wait that only fails if something never
// happens isn't one. flake: it failed on correct code in a recorded run, and the cause isn't
// fixed yet (HANDOFF.md's "Known flakes"). measure: it only measures, for people to compare
// builds by (zoom-bench), and its checks prove only that it measured. `sleeps`, a why: the run needs a sleep to last what it
// asks (the capture's clock, the meters' tick, are sleeps), so a machine whose sleeps run long
// fails it with correct code, every time; --late-sleeps leaves it out there, and only there (the
// Rust tests of this kind: ci/sleeps-tests.txt). It says nothing of the run's tier. `paths`
// (WEB-52): the files whose change can break the run, paths of the repo, a folder's ending in /:
// with --changed, a change that touches none of them leaves the run out (it runs every night).
export const SUITES = [
  ["graph", "proj", { expect: 19, s: 3 }],
  ["cables", "cables", { expect: 15, s: 5 }],
  ["undo", "cables", { expect: 10, s: 6 }],
  ["nx-undo", "fix", { expect: 18, s: 2 }],
  ["ag-notice", "fix", { expect: 54, s: 22 }],
  ["ag-focus", "export", { expect: 91, s: 8 }],
  ["ag-match", "fix", { expect: 72, s: 9 }],
  ["effects", "proj", { expect: 12, s: 7 }],
  ["nx-effects", "fix", { expect: 47, s: 18, tier: "nightly", why: "flake: a tooltip read before it changed (HANDOFF.md)" }],
  ["sidechain", "fix", { expect: 15, s: 13 }],
  // sidechain's dip, apart: it needs the meters read every 33 ms.
  ["sidechain-dip", "fix", { expect: 6, s: 18, sleeps: "the bass's meter dips while the kick's is up, message by message: the meters' 33 ms tick is a sleep, and read every 120 ms a message holds a kick and the gap after it, and reads the bass's loudest; it passed on GitHub's Mac until RENDER-28a made each message hold the wall clock's worth of sound" }],
  ["layout", "proj", { expect: 39, s: 8 }],
  ["views", "proj", { expect: 30, s: 2 }],
  ["code", "proj", { expect: 58, s: 7 }],
  ["notes", "proj", { expect: 69, s: 11 }],
  ["s8-audition", "fix", { expect: 51, s: 10, tier: "nightly", why: "speed: a closed page lets go of its note within 1 s" }],
  ["nx-piano", "fix", { expect: 41, s: 6 }],
  ["game-preview", "fix", { expect: 42, s: 15 }],
  ["nx-midi", "fix", { expect: 25, s: 3 }],
  ["st-record", "fix", { expect: 67, s: 24, tier: "nightly", why: "speed: R records within 2 s", sleeps: "it counts the clicks the capture's clock played in a time" }],
  ["io-record", "fix", { expect: 38, s: 7 }],
  ["rec-takes", "fix", { expect: 41, s: 12 }],
  ["comp", "fix", { expect: 27, s: 3 }],
  ["playground", "fix", { expect: 72, s: 6 }],
  ["live", "fix", { expect: 23, s: 8 }],
  ["sung", "fix", { expect: 30, s: 8 }],
  ["pl-notes", "fix", { expect: 121, s: 16 }],
  ["nt-notes", "fix", { expect: 63, s: 10 }],
  // Track bend-reach: a note's bend as a line on it, dashed where it isn't heard (NOTE-11).
  ["bends", "fix", { expect: 25, s: 7 }],
  ["pl-lanes", "fix", { expect: 28, s: 4 }],
  ["ports", "proj", { expect: 50, s: 14 }],
  ["s8-meters", "fix", { expect: 24, s: 17, tier: "nightly", why: "speed: 20 to 40 meter messages a second", sleeps: "the meters' 33 ms tick is a sleep" }],
  ["dsp", "proj", { expect: 33, s: 3 }],
  ["start", "proj", { expect: 24, s: 3 }],
  ["start", "empty", { expect: 14, s: 2 }],
  ["st-guide", "none", { expect: 39, s: 7 }],
  ["fixes-graph", "fix", { expect: 42, s: 8 }],
  ["fixes-notes", "fix", { expect: 37, s: 6 }],
  ["attention", "attn", { expect: 60, s: 6, tier: "nightly", why: "flake: first runs failed in three checks, 2026-10-15 to 10-17; cause not recorded" }],
  ["st-errors", "fix", { expect: 34, s: 5, tier: "nightly", why: "flake: waited over 30 s for a Needs attention row, under load (HANDOFF.md)" }],
  ["newsong", "none", { expect: 71, s: 10, tier: "nightly", why: "flake: the New Song dialog didn't open after Cmd-N, at half CPU (2026-10-21)" }],
  ["pl-projects", "none", { expect: 68, s: 10 }],
  ["nx-settings", "none", { expect: 42, s: 12 }],
  ["tr-trust", "none", { expect: 25, s: 15 }],
  ["nx-nodevice", "none", { expect: 11, s: 2 }],
  ["sound-stops", "none", { expect: 13, s: 8 }],
  ["ex-faults", "none", { expect: 10, s: 6 }],
  ["export", "export", { expect: 37, s: 6, tier: "nightly", why: "speed: the server answers within 300 ms while exporting" }],
  ["st-midi", "fix", { expect: 41, s: 4, tier: "nightly", why: "flake: a first run failed (2026-10-18); cause not recorded" }],
  ["st-stems", "export", { expect: 49, s: 6 }],
  ["fx-fixes", "none", { expect: 75, s: 34 }],
  ["s4-clips", "fix", { expect: 28, s: 3 }],
  ["s8-clips", "fix", { expect: 94, s: 11, tier: "nightly", why: "flake: the left edge dragged a bar right read 8+28 (HANDOFF.md)" }],
  ["s8-automation", "fix", { expect: 46, s: 4 }],
  ["s8-leases", "fix", { expect: 55, s: 14, tier: "nightly", why: "speed: a lease closes within 1 s, and 3 or more tempos are seen mid-drag" }],
  ["st-audio", "fix", { expect: 100, s: 8, tier: "nightly", why: "flake: the revision moved after an MP3 was refused (HANDOFF.md)" }],
  ["pl-zoom", "fix", { expect: 62, s: 20 }],
  ["pl-arrange", "fix", { expect: 60, s: 8 }],
  ["sections", "fix", { expect: 32, s: 7 }],
  ["nx-nits", "fix", { expect: 27, s: 6 }],
  ["s4-attn", "fix", { expect: 13, s: 2 }],
  ["s4-problems", "fix", { expect: 18, s: 2 }],
  ["s4-meter", "fix", { expect: 8, s: 2 }],
  ["live3a", "fix", { expect: 49, s: 15, tier: "nightly", why: "speed: a ruler click and a seek land within 1 s" }],
  ["live3b", "proj", { clap: true, expect: 60, s: 37, tier: "nightly", why: "speed: previews answer within 150 ms during a compile; flake: its release writes another db() (HANDOFF.md; twice at half CPU, 2026-10-21)" }],
  ["ph-window", "none", { clap: true, expect: 9, s: 3 }],
  ["s5-knobs", "fix", { expect: 158, s: 5, tier: "nightly", why: "flake: the page detached after a double-click on a knob (HANDOFF.md)" }],
  ["s6-builders", "fix", { expect: 56, s: 5 }],
  ["s6-write", "fix", { expect: 36, s: 7 }],
  ["s6-fixes", "fix", { expect: 19, s: 4 }],
  ["taste", "fix", { expect: 39, s: 27, tier: "nightly", why: "flake: the Bass header's click didn't select it within 30 s (HANDOFF.md)" }],
  ["st-tips", "fix", { expect: 45, s: 11 }],
  ["gestures", "fix", { expect: 30, s: 8, tier: "nightly", why: "flake: a first run failed (2026-10-18); cause not recorded" }],
  ["g11-play", "fix", { expect: 24, s: 11 }],
  ["s8-tracks", "fix", { expect: 76, s: 5, tier: "nightly", why: "speed: within 1.5 s" }],
  ["pl-tracks", "fix", { expect: 20, s: 4 }],
  ["s8-mute", "export", { expect: 152, s: 28, tier: "nightly", why: "speed: overlays.json within 1.5 s; flake: once on the Mac at e7518f4 (HANDOFF.md)" }],
  ["s8-songbar", "fix", { expect: 84, s: 13 }],
  ["nx-click", "fix", { expect: 20, s: 8, sleeps: "it counts the clicks the capture's clock played in a time" }],
  ["s8-mix", "fix", { expect: 80, s: 23 }],
  ["taps", "fix", { expect: 23, s: 20 }],
  ["taps2", "fix", { expect: 20, s: 14 }],
  ["pl-mix", "fix", { expect: 47, s: 14, tier: "nightly", why: "speed: the meters floor within a second after a stop; flake: a first run failed (2026-10-18)" }],
  ["bus-mix", "fix", { expect: 38, s: 8 }],
  ["kits", "fix", { expect: 18, s: 6 }],
  ["beat-grid", "fix", { expect: 64, s: 9 }],
  ["make-kit", "fix", { expect: 24, s: 8 }],
  ["choke", "export", { expect: 20, s: 4 }],
  ["bounce", "fix", { expect: 26, s: 6 }],
  ["pl-sounds", "fix", { expect: 46, s: 4 }],
  ["pl-ids", "fix", { expect: 39, s: 3, tier: "nightly", why: "flake: a rename took more than one revision, at half CPU (2026-10-21)" }],
  ["pc-keys", "fix", { expect: 37, s: 3 }],
  ["ab-sampler", "export", { expect: 24, s: 4 }],
  ["cards", "fix", { expect: 38, s: 6 }],
  ["card-views", "fix", { expect: 65, s: 12 }],
  // Track graph-node: the graph's nodes at two sizes, the bar, +N, selection and the keyboard (taste.md DV-12 to DV-16).
  ["nodes", "fix", { expect: 157, s: 30 }],
  ["pictures", "fix", { expect: 45, s: 10 }],
  ["measure", "fix", { expect: 22, s: 8 }],
  ["dress", "fix", { expect: 44, s: 10 }],
  ["dress2a", "fix", { expect: 94, s: 20 }],
  // dress2a's gate strip, apart: it needs the meters read every 33 ms.
  ["dress2a-strip", "fix", { expect: 6, s: 12, sleeps: "its gate's strip goes dark between the hits, and lights once a read for each opening: the meters' 33 ms tick is a sleep, and read every 120 ms the gate opens and shuts inside one read" }],
  ["dressed", "fix", { expect: 41, s: 10 }],
  // Track dress2b: the instruments' pictures, and std's Limit and Master their ceiling, in the graph.
  ["instruments", "fix", { expect: 58, s: 12 }],
  ["upgrade", "fix", { expect: 26, s: 5 }],
  ["mixing", "fix", { expect: 29, s: 5 }],
  ["tune", "fix", { expect: 38, s: 16 }],
  // Track voice2: the Voice changer's and the Clipper's cards, and the three new cards shot live.
  ["voice", "fix", { expect: 39, s: 30 }],
  // Track vocoder: the Vocoder added after a synth, its Talks with row picking a vocal track, its picture moving with the song.
  ["vocoder", "fix", { expect: 25, s: 20 }],
  ["flanger-grains", "fix", { expect: 42, s: 40 }],
  ["wavetable", "fix", { expect: 33, s: 6 }],
  ["sx-follow", "fix", { expect: 22, s: 2 }],
  ["br-plugins", "fix", { probe: true, expect: 28, s: 3 }],
  ["br-presets", "fix", { probe: true, expect: 29, s: 2 }],
  ["pk-packs", "fix", { expect: 20, s: 3 }],
  ["spotlight", "fix", { expect: 53, s: 4 }],
  ["library", "library", { expect: 38, s: 9 }],
  ["own-edits", "fix", { expect: 48, s: 8 }],
  ["own-gate", "fix", { expect: 33, s: 12 }],
  ["own-base", "fix", { expect: 36, s: 20 }],
  ["own-window", "fix", { expect: 15, s: 15 }],
  // Track camera-probe: the command palette's frame meter and swipe probe (taste.md VIEW-10), before the camera.
  ["camera-probe", "fix", { expect: 62, s: 30 }],
  // The Graph zooms around the pointer (taste.md VIEW-5): ⌘-scroll, a pinch, the zoom bar.
  ["graph-zoom", "fix", { expect: 14, s: 10 }],
  // Track camera: every view on its camera (taste.md VIEW-1 to VIEW-12), on first-song and the big song.
  ["camera", "fix", { expect: 130, s: 75 }],
  // Track drawn-zoom: the last picture of a zoom by the hand against the page after it (taste.md VIEW-13).
  ["drawn-zoom", "fix", { expect: 28, s: 40 }],
  // Track zoom-bench: what a zoom's frames cost, split into their parts (the zoom note's §6 step 1).
  ["zoom-bench", "fix", { expect: 17, s: 90, tier: "nightly", why: "measure: it prints what each frame of a zoom costs, to compare builds by; it judges no speed, and a pull request gains nothing from its minute and a half" }],
  // Track web-chrome: the engine in a Chrome Worker: 24 of the 26 renders (examples/sounds is too big for a tab, gap 64), the stream, the worklet's copy (WEB-7, PLAT-4).
  ["web-renders", "web", { expect: 50, s: 40 }],
  // Track web-net: how a page fetches a bundle: its paths, limits, hashes and cache, each refusal in words; no cookie, no referrer (NET-7, WEB-8). Track site-recorded: a manifest of 1.5 MB opens, one over 8 MB is refused, and a bundle of 2,000 files opens, 32 fetched at a time.
  ["web-net", "web", { expect: 39, s: 20 }],
  // Track web-player: @music2/web's API in a page with the browser's own autoplay rule: open, play from a click (outside one it waits for the next: track iphone-start), set, stop, seek, loop, the end, render, the MessagePort path, CORS; each refusal in words (WEB-9 to WEB-13).
  ["web-player", "web", { expect: 52, s: 45 }],
  // Track web-feeds: feeds in a page: the feed/1 fixture through song.feeds, the relay; low, empty and jump once each; a put while playing lands on its beats, bit for bit (FEED-8, WEB-14).
  ["web-feeds", "web", { expect: 47, s: 40 }],
  // Track web-trim: a bundle cut to what the notes reach: a feed's open and a raised release or tune refused in WEB-57's words; a miss made on purpose told once as asset.cut, the song playing on, and render() failing in those words (WEB-56). Track web-credits: its song.credits, the test pack's line asking for a credit and std's not (WEB-59).
  ["web-cut", "web", { expect: 21, s: 30 }],
  // Track web-bits: the 15 songs' bundles through @music2/web: render() is the record's 30; play() from beat 0 is the render's f32 bits for 10 s, shifted by the song's latency, isolated and through a MessagePort (RENDER-33).
  ["web-bits", "web", { expect: 79, s: 110 }],
  // Track web-watchdog: a stranger's kernel that never returns: the Worker stopped at its limit, a new one plays on without that sound, its state and feeds sent again, fault in ABI-7's words; render() refused; a page without COOP and COEP refuses the pack (WEB-4, WEB-15).
  ["web-watchdog", "web", { expect: 18, s: 50 }],
  // Track web-ground: a context at another rate than the song's (44.1 kHz for a 48 kHz song): the ring's frames are the app's resampler fed the live stream, by e2e/resampled.sha256, isolated and not; none converted at the song's rate; the ring about 85 ms at 44.1, 48 and 96 kHz; play()'s own context at the device's rate, its time and a set's lead in that context's frames (WEB-17).
  ["web-rate", "web", { expect: 14, s: 35 }],
  // Track web-ground: sound starts from a touchend, not a touchstart (since track iphone-start a touchstart, or a touchend the browser doesn't count, waits for the next tap or click); the audio session plays; a hidden page pauses the song and it goes on, or plays on with { hidden: "play" }; a context suspended from outside is resumed by a click, a key, a touchend or a show, while the song plays (WEB-18, WEB-19).
  ["web-life", "web", { expect: 21, s: 40 }],
  // Track web-ground: a game that installs @music2/web, built by Vite (vite build and the dev server): the Worker and the engine module carried, the worklet in the script; it plays from a click, isolated and not, the render's bits (WEB-16).
  ["web-vite", "web", { expect: 12, s: 60 }],
  ["web-vite-play", "web", { expect: 6, s: 45, tier: "nightly", why: "speed: the game web-vite builds plays 10 s from a click with no underrun, isolated and not; the engine's Worker isn't a real-time thread, so a busy machine underruns with correct code" }],
  // Track vite-plugin: a game that imports its songs with @music2/web/vite (?music2): typed by @music2/web/client; the dev server exports, serves and watches them, reloads the page when one changes, shows m2's words when one doesn't build; vite build emits each under one hashed folder, base / and ./; both play from a click (WEB-33 to WEB-36).
  ["web-vite-plugin", "web", { expect: 23, s: 15 }],
  // Track game-values: a game value in a page: set by its name, in words when refused; without over the song m2 set writes; with over a glide, a step a block, the app's player's record's bits, isolated and through a MessagePort (GAME-5, GAME-6, WEB-13).
  ["web-values", "web", { expect: 15, s: 30 }],
  // Track game-music: music that follows a game: the markers are the parts; to() and stinger() refused in words; each move and a stinger the app's player's record's bits, landing on its line's frame, isolated and through a MessagePort; the states say a move waits and where it landed; a stinger's takes drawn as a sound effect's, never twice in a row, exact from a seed; each beat, bar and part told at its line's frame, its time when the worklet plays it (GAME-10 to GAME-15).
  ["web-parts", "web", { expect: 39, s: 60 }],
  // Track game-sfx: a game's sound effects: a sound bank's takes baked by a second Worker, each m2 bounce's bits of the whole song with its clip alone; start() from a click; play() at once, its takes never repeating, pitch, volume, vary and max; 3D following a mesh and a camera, never ramped; the cache; every refusal in words (GAME-20 to GAME-25).
  ["web-sfx", "web", { expect: 35, s: 45 }],
  // Track game-docs: the example game (core/web/examples/three-game), built by Vite with its own config and played in Chrome's software WebGL: the music, a game value and a move to a part, its sound effects, in 3D, and the stinger; and the games guide's examples, each run as written, with its table of std's blocks (WEB-38, WEB-39, WEB-40).
  ["web-game", "web", { expect: 22, s: 20 }],
  // Track game-load: a game's sound from anywhere (GAME-80 to GAME-85): plain WAV and MP3 files, a song and a sound bank from another origin, with CORS and without; the bar by bytes from a slow server; each failure in words while the rest load; retry, abort and free; a name one per game. Track dogfood-5: gameAudio() with nothing, load() before start(), ready("music"), a sound bank that failed, a bundle's CORS words.
  ["web-load", "web", { expect: 48, s: 15 }],
  // Track any-bundler: @music2/web in a page built by Next.js, webpack, Parcel, Rollup and esbuild, and by none (from another site, as a CDN serves it): each plays from a click, isolated and not; Rollup's, esbuild's and the CDN's through engineFiles, the engine copied by npx @music2/web copy-engine; esbuild's without it fails in words; the guide's table of tools says what is tried (WEB-16, WEB-48, WEB-49, WEB-51, WEB-53).
  ["web-bundlers", "web", { expect: 23, s: 30, paths: ["core/web/", "e2e/web-bundlers.mjs", "e2e/vitelib.mjs", "e2e/weblib.mjs", "e2e/chrome.mjs", "e2e/fixtures/web-bundlers/", "e2e/package.json", "e2e/package-lock.json", "docs/guide/web-page.md"] }],
  // Track site: the website (SITE-1 to SITE-6), built by ci/site.sh from the tree as a release builds it from npm, served at its root, as GitHub Pages serves it at its own address: the front page's title, card and files, the system's face (Inter from the site elsewhere), white in light and black in dark, the guide too, no request off the site; its demo plays the example game's music from a click and follows the game (danger, the fight part and back, the coins and the stinger); its song (SITE-7), the one in site/songs/: fetched only once in view, its bar filled, a lane per track, no credit owed or shown, Play from a click with the render's bits, Mute, Pause; asked to save data, nothing until Play; no AudioWorklet, said in words; pack-cut in its place, its CC BY credit shown; at 390 pixels wide nothing scrolls sideways; the guide under docs/ in the site's look; old addresses forward; llms.txt at the root; 404.html.
  ["site", "web", { expect: 36, s: 30, paths: ["site/", "ci/site.sh", "ci/site.mjs", "ci/llms.mjs", "ci/guide.sh", "docs/book.toml", "docs/theme/", "docs/guide/SUMMARY.md", "core/web/", "e2e/site.mjs", "e2e/vitelib.mjs", "e2e/weblib.mjs", "e2e/chrome.mjs", "core/session/tests/fixtures/pack-cut/", "core/session/tests/fixtures/packs/recorded/"] }],
  ["web-sfx-bake", "web", { expect: 5, s: 40, tier: "nightly", why: "speed: a bank of 12 sound effects (16 takes) bakes in its Worker in under 3 s, and opens again from the cache in under 1.5 s; a busy machine is slower with correct code" }],
  ["web-play", "web", { expect: 8, s: 45, tier: "nightly", why: "speed: starter plays 30 s through the worklet in real time with no underrun; the engine's Worker isn't a real-time thread, so a busy machine underruns with correct code" }],
  // Track web-browsers: the same suite files in Firefox (puppeteer's, over WebDriver BiDi) and WebKit (WebKitGTK's MiniBrowser, Linux only): each JavaScript engine's own WebAssembly gives the record's bits, live and offline, through the ring and a MessagePort, at the device's rate; and a song follows the page's life (WEB-20, WEB-21).
  ["web-renders", "firefox", { expect: 50, s: 35 }],
  ["web-bits", "firefox", { expect: 79, s: 120 }],
  ["web-rate", "firefox", { expect: 14, s: 30 }],
  ["web-life", "firefox", { expect: 21, s: 15 }],
  ["web-load", "firefox", { expect: 48, s: 15 }],
  ["web-cut", "firefox", { expect: 21, s: 30 }],
  ["web-renders", "webkit", { expect: 50, s: 30, os: "linux" }],
  ["web-bits", "webkit", { expect: 79, s: 320, os: "linux", tier: "nightly", why: "flake: in WebKitGTK 2.52 a song's shared ring once stopped for good mid-play (the 9th of 13 songs, each in a page of its own; one of three runs), its cause in JavaScriptCore not found (e2e/README.md, \"WebKit and Firefox\"); and it takes 5 min" }],
  ["web-rate", "webkit", { expect: 14, s: 30, os: "linux", tier: "nightly", why: "flake: in WebKitGTK 2.52 the time states stop coming (\"undefined s told\") while the set's lead still measures, as when web-bits-webkit's shared ring stopped: passed only on a retry in three full checks of 2026-12-07/08 (tracks vite-plugin, e2e-three, dogfood-docs) and failed twice in track dogfood-4's, untouched by any of them; its cause in JavaScriptCore not found (see \"WebKit and Firefox\")" }],
  // No touch input in WebKitGTK on X: its tap's end and the touchend resume are the iPhone check's.
  ["web-life", "webkit", { expect: 20, s: 10, os: "linux", tier: "nightly", why: "flake: in WebKitGTK 2.52 the time states stop coming while the context runs, as web-rate-webkit's do and as web-bits-webkit's shared ring stopped (\"its time states move on ( s)\" after a click starts it, or \"undefined s after it\" once shown again): failed once on the server (2026-12-12, track guide-release) and twice on GitHub (2026-12-13, #228 and #229), each time again alone in the same job, none touching it; its cause in JavaScriptCore not found (see \"WebKit and Firefox\")" }],
  ["web-load", "webkit", { expect: 48, s: 20, os: "linux" }],
];
const KINDS = ["proj", "cables", "fix", "attn", "empty", "none", "export", "library", "web", "firefox", "webkit"];
// The web kinds, each with the browser its suites drive (weblib.mjs's E2E_BROWSER): the same suite
// files in Chrome, Firefox and WebKit (track `web-browsers`).
const WEB = { web: "chrome", firefox: "firefox", webkit: "webkit" };

function usage(msg) {
  if (msg) console.error(`run.mjs: ${msg}`);
  console.error("usage: M2_HEADLESS=<bin> node e2e/run.mjs <suite|all> [kind] [--repo DIR] [--out DIR] [--keep] [--quiet] [--jobs N] [--tier pr|nightly] [--shard I/N] [--no-clap] [--late-sleeps] [--changed FILE] [--list]");
  console.error(`suites: ${[...new Set(SUITES.map(([s]) => s))].join(" ")}`);
  process.exit(2);
}

const argv = process.argv.slice(2);
const opts = { repo: path.resolve(E2E, ".."), out: null, keep: false, quiet: false, jobs: 1, tier: null, shard: null, list: false, noClap: false, lateSleeps: false, changed: null };
const pos = [];
for (let i = 0; i < argv.length; i++) {
  const a = argv[i];
  if (a === "--repo") opts.repo = path.resolve(argv[++i] ?? usage("--repo needs a folder"));
  else if (a === "--out") opts.out = path.resolve(argv[++i] ?? usage("--out needs a folder"));
  else if (a === "--keep") opts.keep = true;
  else if (a === "--quiet") opts.quiet = true;
  else if (a === "--jobs" || a.startsWith("--jobs=")) {
    const n = a === "--jobs" ? argv[++i] : a.slice("--jobs=".length);
    if (!/^[1-9][0-9]*$/.test(n ?? "")) usage("--jobs needs a whole number, 1 or more");
    opts.jobs = Number(n);
  } else if (a === "--tier" || a.startsWith("--tier=")) {
    const t = a === "--tier" ? argv[++i] : a.slice("--tier=".length);
    if (t !== "pr" && t !== "nightly") usage("--tier is pr or nightly");
    opts.tier = t;
  } else if (a === "--shard" || a.startsWith("--shard=")) {
    const v = a === "--shard" ? argv[++i] : a.slice("--shard=".length);
    const m = /^([1-9][0-9]*)\/([1-9][0-9]*)$/.exec(v ?? "");
    if (!m || Number(m[1]) > Number(m[2])) usage("--shard needs i/n, with i from 1 to n");
    opts.shard = [Number(m[1]), Number(m[2])];
  } else if (a === "--changed" || a.startsWith("--changed=")) {
    const f = a === "--changed" ? argv[++i] : a.slice("--changed=".length);
    if (!f || !fs.existsSync(f) || !fs.statSync(f).isFile()) usage(`--changed needs a file listing the change's paths, one a line: ${f ?? "none"} isn't one`);
    opts.changed = fs.readFileSync(f, "utf8").split("\n").map((l) => l.trim()).filter(Boolean);
  } else if (a === "--list") opts.list = true;
  else if (a === "--no-clap") opts.noClap = true;
  else if (a === "--late-sleeps") opts.lateSleeps = true;
  else if (a === "-h" || a === "--help") usage();
  else if (a.startsWith("--")) usage(`unknown option ${a}`);
  else pos.push(a);
}
const [which, kindArg] = pos;
if (!which) usage();
if (kindArg && !KINDS.includes(kindArg)) usage(`unknown kind ${kindArg} (${KINDS.join(", ")})`);
if ((opts.tier || opts.shard || opts.noClap || opts.lateSleeps || opts.changed) && which !== "all") usage("--tier, --shard, --no-clap, --late-sleeps and --changed go with all");

// shard(list, i, n): the i-th of n parts of list, dealt out longest first (by `s`, ties in the
// list's order) to the part with the least so far (ties: the first), in the list's order.
function shard(list, i, n) {
  const secs = (k) => list[k][2]?.s ?? 10;
  const order = list.map((_, k) => k).sort((a, b) => secs(b) - secs(a) || a - b);
  const load = new Array(n).fill(0);
  const part = new Array(list.length);
  for (const k of order) {
    let best = 0;
    for (let j = 1; j < n; j++) if (load[j] < load[best]) best = j;
    part[k] = best;
    load[best] += secs(k);
  }
  return list.filter((_, k) => part[k] === i - 1);
}

let runs;
// What --tier and --shard chose, said at the start of the run.
let chose = "";
// WEB-52: the runs --changed left out for their paths, said in the summary.
let gated = [];
if (which === "all") {
  if (kindArg) usage("all takes no kind");
  runs = SUITES;
  // Two runs of one name would share a folder and a log.
  const names = SUITES.map(([s, k]) => `${s}-${k}`);
  const twice = names.find((n, i) => names.indexOf(n) !== i);
  if (twice) usage(`SUITES lists ${twice} twice`);
  const untagged = SUITES.find(([, , o]) => o.tier && (o.tier !== "nightly" || !o.why));
  if (untagged) usage(`SUITES: ${untagged[0]}-${untagged[1]} needs tier: "nightly" and a why`);
  const bare = SUITES.find(([, , o]) => "sleeps" in o && (typeof o.sleeps !== "string" || !o.sleeps));
  if (bare) usage(`SUITES: ${bare[0]}-${bare[1]}'s sleeps must say why`);
  // A path that isn't there would never be touched, and leave its run out of every pull request.
  for (const [s, k, o] of SUITES.filter(([, , o]) => "paths" in o)) {
    if (!Array.isArray(o.paths) || !o.paths.length || o.paths.some((p) => typeof p !== "string" || !p)) usage(`SUITES: ${s}-${k}'s paths must be a list of the repo's paths`);
    const gone = o.paths.find((p) => !fs.existsSync(path.join(E2E, "..", p)));
    if (gone) usage(`SUITES: ${s}-${k}'s paths name ${gone}, which isn't in the repo`);
  }
  if (opts.tier) {
    runs = runs.filter(([, , o]) => (o.tier ?? "pr") === opts.tier);
    chose = `tier ${opts.tier}: ${runs.length} of ${SUITES.length} runs`;
  }
  // A run for one OS only (WebKitGTK is Linux's): left out elsewhere, and said.
  const host = { darwin: "macos", linux: "linux" }[process.platform] ?? process.platform;
  const away = runs.filter(([, , o]) => o.os && o.os !== host).map(([s, k]) => `${s}-${k}`);
  if (away.length) {
    runs = runs.filter(([, , o]) => !o.os || o.os === host);
    chose += `${chose ? "; " : ""}left out on ${host}: ${away.join(", ")} (they need ${host === "macos" ? "WebKitGTK, Linux's" : "another OS"})`;
  }
  if (opts.noClap) {
    const gone = runs.filter(([, , o]) => o.clap).map(([s, k]) => `${s}-${k}`);
    runs = runs.filter(([, , o]) => !o.clap);
    chose += `${chose ? "; " : ""}--no-clap: ${gone.length ? `${gone.join(", ")} left out` : "nothing to leave out"}`;
  }
  if (opts.lateSleeps) {
    const gone = runs.filter(([, , o]) => o.sleeps).map(([s, k]) => `${s}-${k}`);
    runs = runs.filter(([, , o]) => !o.sleeps);
    chose += `${chose ? "; " : ""}--late-sleeps: ${gone.length ? `${gone.join(", ")} left out` : "nothing to leave out"}`;
  }
  if (opts.changed) {
    const touched = (paths) => opts.changed.some((f) => paths.some((p) => (p.endsWith("/") ? f.startsWith(p) : f === p)));
    gated = runs.filter(([, , o]) => o.paths && !touched(o.paths));
    runs = runs.filter((r) => !gated.includes(r));
    const names = gated.map(([s, k]) => `${s}-${k}`).join(", ");
    chose += `${chose ? "; " : ""}--changed: ${gated.length ? `${names} left out, as the change touches none of ${gated.length === 1 ? "its" : "their"} paths (${opts.changed.length} ${opts.changed.length === 1 ? "file" : "files"} changed)` : "nothing left out"}`;
  }
  if (opts.shard) {
    const [i, n] = opts.shard;
    const of = runs.length;
    runs = shard(runs, i, n);
    const secs = runs.reduce((a, [, , o]) => a + (o.s ?? 10), 0);
    chose += `${chose ? "; " : ""}shard ${i}/${n}: ${runs.length} of ${of} runs (about ${secs} s one at a time)`;
  }
} else {
  const known = SUITES.filter(([s]) => s === which);
  if (!known.length) usage(`unknown suite ${which}`);
  if (!kindArg) runs = known.slice(0, 1);
  // A kind SUITES doesn't list for this suite: its options, but no count to expect.
  else runs = [known.find(([, k]) => k === kindArg) ?? [which, kindArg, { ...known[0][2], expect: undefined }]];
}

if (opts.list) {
  for (const [s, k] of runs) console.log(`${s}-${k ?? "proj"}`);
  if (chose) console.error(chose);
  for (const [s, k, o] of gated) console.error(`  left out: ${s}-${k}: the change touches none of ${o.paths.join(", ")}`);
  process.exit(0);
}

const headless = process.env.M2_HEADLESS && path.resolve(process.env.M2_HEADLESS);
if (!headless || !fs.existsSync(headless)) usage("set M2_HEADLESS to the headless server binary");
const cli = path.resolve(process.env.M2_CLI ?? path.join(path.dirname(headless), "..", "m2"));
// <target>/debug/examples/headless → <target>/wasm32-unknown-unknown/release/m2_web.wasm
const webEngine = path.resolve(process.env.M2_WEB_ENGINE ?? path.join(path.dirname(headless), "../../wasm32-unknown-unknown/release/m2_web.wasm"));
if (!fs.existsSync(chrome)) usage(`no chrome-headless-shell at ${chrome} (set E2E_CHROME)`);
// No default: a suite gets the plugins you name, never your own folder unasked.
const clapPath = process.env.CLAP_PATH ? path.resolve(process.env.CLAP_PATH) : null;
const timeout = Number(process.env.E2E_TIMEOUT ?? 600) * 1000;
if (!fs.existsSync(path.join(opts.repo, "examples/first-song"))) usage(`${opts.repo} has no examples/first-song`);
if (!fs.existsSync(path.join(E2E, "node_modules/puppeteer-core"))) usage(`run \`npm ci\` in ${E2E} first`);

const made = opts.out ?? fs.mkdtempSync(path.join(os.tmpdir(), "m2-e2e-"));
fs.mkdirSync(made, { recursive: true });
// By its real path: the app names folders by theirs (a Mac's temporary folder is a link, /var to
// /private/var), so the suites' paths, HOME's among them, say the same.
const root = fs.realpathSync(made);

// The server serves web/dist, std, templates/ and the examples behind "Open an Example" from the
// tree it was compiled in (concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/dist") and the like),
// not from --repo. True when that tree is --repo, false when it is another, null when the binary
// doesn't say.
function builtIn(bin, repo) {
  let buf;
  try {
    buf = fs.readFileSync(bin);
  } catch {
    return null;
  }
  const tail = "/crates/server/../../web/dist";
  if (buf.indexOf(tail) < 0) return null;
  const dirs = new Set([repo]);
  try {
    dirs.add(fs.realpathSync(repo));
  } catch {}
  return [...dirs].some((d) => buf.indexOf(`${d}${tail}`) >= 0);
}
if (builtIn(headless, opts.repo) === false) {
  console.log(
    `note: ${headless} wasn't built in ${opts.repo}: the server serves web/dist, std, templates/ and ` +
      `"Open an Example" from the checkout it was compiled in, whatever --repo says. Pass that checkout as --repo.`,
  );
}
if (chose) console.log(chose);
if (runs.some(([, , o]) => o?.clap) && !clapPath) {
  console.log(
    "note: CLAP_PATH is not set, so live3b skips its plugin part (11 checks) and is reported PART. " +
      "Set it to a folder with Surge XT and Airwindows Consolidated (CLAP_PATH=~/Library/Audio/Plug-Ins/CLAP for yours).",
  );
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Removes a run's scratch folder: its folders made writable first, since a pack installed in its
// HOME's store is read-only (PACK-6).
function removeTree(dir) {
  const writable = (d) => {
    try {
      fs.chmodSync(d, 0o755);
      for (const e of fs.readdirSync(d, { withFileTypes: true })) if (e.isDirectory()) writable(path.join(d, e.name));
    } catch {}
  };
  writable(dir);
  fs.rmSync(dir, { recursive: true, force: true });
}

// Builds the scratch folder for one run, as the suites expect it.
function prepare(dir, kind) {
  removeTree(dir);
  const home = path.join(dir, "testhome");
  fs.mkdirSync(path.join(home, ".music2"), { recursive: true });
  const proj = path.join(dir, "proj");
  fs.cpSync(path.join(opts.repo, "examples/first-song"), proj, { recursive: true });
  // The suites compare edits against the fixture's own files.
  fs.copyFileSync(path.join(proj, "song.ts"), path.join(dir, "orig-song.ts"));
  fs.copyFileSync(path.join(proj, "tracks/keys.ts"), path.join(dir, "keys-orig.ts"));
  let open = proj;
  if (kind === "cables") {
    const cables = path.join(dir, "cables");
    fs.cpSync(path.join(E2E, "fixtures/cables"), cables, { recursive: true });
    fs.copyFileSync(path.join(cables, "song.ts"), path.join(dir, "cables-orig.ts"));
    open = cables;
  } else if (kind === "empty" || kind === "none" || WEB[kind]) {
    open = "-";
  }
  if (kind === "library") library(dir, home);
  const args = {
    proj: [dir],
    cables: [dir],
    fix: [dir, home, proj],
    attn: [dir, home, proj],
    empty: [dir, "empty"],
    none: [dir, home],
    export: [dir, home, proj, cli],
    library: [dir, home, proj, cli],
    web: [dir, home, cli, webEngine],
    firefox: [dir, home, cli, webEngine],
    webkit: [dir, home, cli, webEngine],
  }[kind];
  return { home, open, args };
}

// A 16-bit mono WAV of a tenth of a second of a tone at 48 kHz, as a pack's sample.
function tone(file) {
  const n = 4800;
  const b = Buffer.alloc(44 + n * 2);
  b.write("RIFF", 0);
  b.writeUInt32LE(36 + n * 2, 4);
  b.write("WAVEfmt ", 8);
  b.writeUInt32LE(16, 16);
  b.writeUInt16LE(1, 20);
  b.writeUInt16LE(1, 22);
  b.writeUInt32LE(48000, 24);
  b.writeUInt32LE(96000, 28);
  b.writeUInt16LE(2, 32);
  b.writeUInt16LE(16, 34);
  b.write("data", 36);
  b.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) b.writeInt16LE(Math.round(Math.sin(i / 10) * 8000 * (1 - i / n)), 44 + i * 2);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, b);
}

// The library kind's registry: fixtures/library's two packs listed with `m2 registry add`,
// unpacked as the registry's CI unpacks them, and built into <dir>/library/bucket by `m2 registry
// build`, as the registry's CI builds one.
function library(dir, home) {
  const at = path.join(dir, "library");
  fs.cpSync(path.join(E2E, "fixtures/library"), at, { recursive: true });
  fs.mkdirSync(path.join(at, "registry/packs"), { recursive: true });
  tone(path.join(at, "drums/samples/kicks/Boom.wav"));
  const env = { ...process.env, HOME: home, M2_AUDIO: "none", M2_MIDI: "none", M2_REGISTRY: "none" };
  const m2 = (...a) => execFileSync(cli, a, { cwd: at, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  for (const [pack, owner] of [["drums", "alice"], ["keys", "bob"], ["pad", "carol"]]) {
    const said = m2("registry", "add", "registry", pack, "--source", `https://github.com/${owner}/${pack}/releases/download/v1/${pack}.tar.gz`);
    const hex = /sha256:([0-9a-f]{64})/.exec(said)?.[1];
    if (!hex) throw new Error(`m2 registry add ${pack} said: ${said}`);
    fs.cpSync(path.join(at, pack), path.join(at, "sources", hex, pack), { recursive: true });
  }
  m2("registry", "build", "registry", "--sources", "sources", "--out", "bucket", "--made", "2026-10-30T12:00:00Z");
}

// The library kind's bucket, served over http on this computer while the run lasts: a GET of a path
// is its file's bytes, else 404. While <root>/library/drip names a prefix of a path asked for, the
// answer sends half its bytes, then waits until that file is gone (a slow download, to see a Get's
// progress and cancel it). Its address, and how to stop it.
async function serveBucket(dir) {
  const bucket = path.join(dir, "library/bucket");
  const drip = path.join(dir, "library/drip");
  const server = http.createServer(async (req, res) => {
    const rel = decodeURIComponent(new URL(req.url, "http://x").pathname).replace(/^\/+/, "");
    let body;
    try {
      if (rel.split("/").includes("..")) throw new Error("no");
      body = fs.readFileSync(path.join(bucket, rel));
    } catch {
      res.writeHead(404, { "content-length": 0 });
      return res.end();
    }
    res.writeHead(200, { "content-length": body.length });
    const held = fs.existsSync(drip) && rel.startsWith(fs.readFileSync(drip, "utf8").trim());
    if (!held) return res.end(body);
    res.write(body.subarray(0, body.length >> 1));
    while (fs.existsSync(drip) && !res.destroyed) await sleep(50);
    res.end(body.subarray(body.length >> 1));
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const stop = () =>
    new Promise((r) => {
      server.close(r);
      server.closeAllConnections();
    });
  return { url: `http://127.0.0.1:${server.address().port}`, stop };
}

function envFor(home, clap, probe, kind) {
  const env = { ...process.env, HOME: home, M2_AUDIO: "none", M2_MIDI: "inject", M2_AUDIO_INPUT: "inject", M2_AUDIO_INPUTS: "Test mic,USB mic", E2E_CHROME: chrome, E2E_FIREFOX: firefox, E2E_REPO: opts.repo, E2E_HEADLESS: headless };
  delete env.CLAP_PATH;
  delete env.M2_PROBE;
  if (WEB[kind]) env.E2E_BROWSER = WEB[kind];
  else delete env.E2E_BROWSER;
  // ci/tools.sh's cache, as this run's own HOME has it: a suite that builds the guide (site) finds
  // mdBook there, not in its scratch HOME, where it would fetch it again.
  if (!env.M2_TOOLS) env.M2_TOOLS = path.join(process.env.XDG_CACHE_HOME || path.join(os.homedir(), ".cache"), "m2-tools");
  // No suite reads a registry unless its kind serves one (the library kind's): never music2's own,
  // the default (REG-11), which would fetch its catalog from the internet as the server starts.
  env.M2_REGISTRY = "none";
  if (clap && clapPath) env.CLAP_PATH = clapPath;
  // The probe plugin, which a debug server installs (br-plugins).
  if (probe) env.M2_PROBE = "1";
  return env;
}

async function runOne(suite, kind, o = {}, stream) {
  const name = `${suite}-${kind}`;
  const dir = path.join(root, name);
  const logFile = path.join(root, `${name}.log`);
  const { home, open, args } = prepare(dir, kind);
  const env = envFor(home, o.clap, o.probe, kind);
  const bucket = kind === "library" ? await serveBucket(dir) : null;
  if (bucket) env.M2_REGISTRY = bucket.url;
  // However the run ends, the bucket's server stops with it.
  try {
    const session = path.join(home, ".music2/session.json");
    const log = fs.openSync(logFile, "w");
    // Once the log is closed, a late line goes to it by name: its old descriptor may belong to
    // another run's file by then.
    let closed = false;
    const say = (s) => {
      if (closed) fs.appendFileSync(logFile, s);
      else fs.writeSync(log, s);
      if (stream) process.stdout.write(s);
    };

    // The web kinds' suites serve what they test themselves: no headless server.
    const serverLog = fs.openSync(path.join(dir, "headless.log"), "w");
    const server = WEB[kind] ? null : spawn(headless, [open, session, `e2e${Date.now()}`], { env, stdio: ["ignore", serverLog, serverLog] });
    let serverExit = null;
    server?.on("exit", (code, sig) => (serverExit = sig ?? code));
    // It couldn't be started: say so in its run, not as a crash of every run.
    server?.on("error", (e) => (serverExit ??= e.code ?? String(e)));
    const t0 = Date.now();
    while (server && !fs.existsSync(session) && serverExit === null && Date.now() - t0 < 30000) await sleep(100);
    if (server) await sleep(300);
    let code;
    if (server && !fs.existsSync(session)) {
      say(`FAIL  the headless server didn't start (exit ${serverExit}); see ${path.join(dir, "headless.log")}\n`);
      code = 1;
    } else {
      code = await new Promise((resolve) => {
        const child = spawn(process.execPath, [path.join(E2E, `${suite}.mjs`), ...args], { cwd: E2E, env, stdio: ["ignore", "pipe", "pipe"] });
        child.stdout.on("data", (d) => say(d.toString()));
        child.stderr.on("data", (d) => say(d.toString()));
        // Its output can still be on the way when it exits: wait for the end of both (at most 2 s,
        // in case something it started holds them open), so every line it printed is counted.
        const ends = Promise.all([child.stdout, child.stderr].map((s) => new Promise((r) => s.once("end", r).once("error", r))));
        // On a timeout, SIGTERM first: puppeteer closes its browser on it (a SIGKILL would leave
        // chrome-headless-shell running, since puppeteer starts it in its own process group).
        let hard;
        const timer = setTimeout(() => {
          say(`FAIL  timed out after ${timeout / 1000}s\n`);
          child.kill("SIGTERM");
          hard = setTimeout(() => child.kill("SIGKILL"), 5000);
        }, timeout);
        child.on("exit", (c, sig) => {
          clearTimeout(timer);
          clearTimeout(hard);
          Promise.race([ends, sleep(2000)]).then(() => resolve(sig ? 1 : c));
        });
        // node couldn't be started: that run fails, and the others go on.
        child.on("error", (e) => {
          clearTimeout(timer);
          clearTimeout(hard);
          say(`FAIL  the suite didn't start: ${e.message}\n`);
          resolve(1);
        });
      });
    }
    if (server && serverExit === null) {
      server.kill("SIGTERM");
      for (let i = 0; i < 30 && serverExit === null; i++) await sleep(100);
      if (serverExit === null) server.kill("SIGKILL");
    }
    fs.closeSync(serverLog);
    closed = true;
    fs.closeSync(log);
    const text = fs.readFileSync(logFile, "utf8");
    const pass = (text.match(/^PASS/gm) ?? []).length;
    const fail = (text.match(/^FAIL/gm) ?? []).length;
    const skips = text.match(/^SKIP.*$/gm) ?? [];
    const { expect } = o;
    // Why a run that failed nothing still isn't ok.
    const why = [];
    if (expect !== undefined && pass < expect) why.push(`${pass} of its ${expect} checks passed, ${expect - pass} didn't run`);
    if (expect !== undefined && pass > expect) why.push(`${pass} checks passed where ${expect} are expected: update its count in run.mjs and the README`);
    why.push(...skips.map((s) => s.replace(/^SKIP\s+/, "skipped ")));
    const status = code !== 0 || fail > 0 ? "FAIL" : why.length ? "PART" : "ok";
    if (!opts.keep && status === "ok") removeTree(dir);
    return { name, code, pass, fail, skip: skips.length, expect, why, status, logFile };
  } finally {
    await bucket?.stop();
  }
}

// One run, never a crash of all of them: anything runOne throws is that run's FAIL, in its log.
async function runSafe(suite, kind, o, stream) {
  const t0 = Date.now();
  try {
    return { ...(await runOne(suite, kind, o, stream)), ms: Date.now() - t0 };
  } catch (e) {
    const name = `${suite}-${kind}`;
    const logFile = path.join(root, `${name}.log`);
    fs.appendFileSync(logFile, `FAIL  run.mjs couldn't run it: ${e?.stack ?? e}\n`);
    return { name, code: 1, pass: 0, fail: 1, skip: 0, expect: o.expect, why: [], status: "FAIL", logFile, ms: Date.now() - t0 };
  }
}

// Every run, up to opts.jobs at once, the `serial` ones after the others and alone (at --jobs 1, all
// of them one at a time in the list's order, as before). Each result prints once every run before
// it in the list has printed, so the lines come in the list's order.
const started = Date.now();
const results = new Array(runs.length);
let printed = 0;
function finished(i, r) {
  results[i] = r;
  for (; printed < runs.length && results[printed]; printed++) {
    if (runs.length === 1) continue;
    const r = results[printed];
    const counts = `${r.pass} pass ${r.fail} fail${r.skip ? ` ${r.skip} skip` : ""}`;
    const short = r.expect !== undefined && r.pass !== r.expect ? ` (expected ${r.expect} pass)` : "";
    console.log(`${r.status.padEnd(4)} ${r.name.padEnd(18)} exit=${r.code} ${counts}${short}  ${Math.round(r.ms / 1000)} s`);
  }
}
const one = async (i) => {
  const [suite, kind, o] = runs[i];
  finished(i, await runSafe(suite, kind ?? "proj", o ?? {}, runs.length === 1 && !opts.quiet));
};
const all = runs.map((_, i) => i);
const together = opts.jobs > 1 ? all.filter((i) => !runs[i][2]?.serial) : all;
const alone = opts.jobs > 1 ? all.filter((i) => runs[i][2]?.serial) : [];
let next = 0;
await Promise.all(
  Array.from({ length: Math.min(opts.jobs, together.length) }, async () => {
    while (next < together.length) await one(together[next++]);
  }),
);
for (const i of alone) await one(i);

const failed = results.filter((r) => r.status === "FAIL");
const part = results.filter((r) => r.status === "PART");
const sum = (f) => results.reduce((a, r) => a + f(r), 0);
const expected = results.every((r) => r.expect !== undefined) ? ` of ${sum((r) => r.expect)} expected` : "";
console.log(
  `\n${results.length - failed.length - part.length}/${results.length} suites ok` +
    `${part.length ? `, ${part.length} PART (passed, but not in full)` : ""}${failed.length ? `, ${failed.length} failed` : ""}; ` +
    `${sum((r) => r.pass)}${expected} checks passed, ${sum((r) => r.fail)} failed, ${sum((r) => r.skip)} skipped. Logs: ${root}`,
);
console.log(`time: ${((Date.now() - started) / 60000).toFixed(1)} min, ${opts.jobs === 1 ? "one suite at a time" : `up to ${opts.jobs} suites at once${alone.length ? `, then ${alone.length} alone` : ""}`}`);
for (const r of part) console.log(`  PART:   ${r.name}: ${r.why.join("; ")}. ${r.logFile}`);
// WEB-52: neither ok nor failed: not run, for this change. It runs every night.
for (const [s, k, o] of gated) console.log(`  left out: ${s}-${k}: the change touches none of ${o.paths.join(", ")}; it runs every night`);
for (const r of failed) console.log(`  failed: ${r.name} (exit ${r.code}) ${r.logFile}`);
process.exit(failed.length ? 1 : part.length ? 3 : 0);
