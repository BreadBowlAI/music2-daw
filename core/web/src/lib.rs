//! In short: the web's shell (PLAT-2; the web engine note, decision 2 and track `web-node`).
//! music2's engine built for `wasm32-unknown-unknown` is this crate's module, `m2_web.wasm`: a page
//! gives it a web bundle's files as bytes, and it renders the song with the same bits as the app.
//!
//! - [`Song`]: a song from a bundle's bytes, checked and read as the app reads it, and rendered,
//!   or played as a stream with the render's bits (plain Rust, on any platform).
//! - [`Live`]: the song played as the app plays it, by its live engine: transport commands, cell
//!   writes, the song's end and the sounds that stopped (WEB-11 to WEB-13; plain Rust too), at the
//!   page's context's rate through the app's own resampler (WEB-17).
//! - [`Feeds`]: a song's feeds on the page's thread (WEB-14): `m2-feed`'s logic and `feed/1`'s
//!   answers and events, the Worker's [`Live::feed`] playing their notes (plain Rust too).
//! - `page` (built for the web alone): the module's exports, and its imports from the page's
//!   JavaScript, which are the runtime's web kernel host (`m2_runtime::host::web`).
//! - `js/engine.mjs`: the page's side, hand-written: it loads the module, and runs each kernel
//!   with the browser's own `WebAssembly`. `js/render-node.mjs` renders the 26 renders in Node.
//! - `js/worker.mjs`, `ring.mjs`, `worklet.mjs` and `player.mjs`: the engine in a dedicated
//!   Worker, streaming the song into a `SharedArrayBuffer` ring that an AudioWorklet copies to the
//!   speakers (WEB-7), each file found by a bundler or loaded from a Blob (WEB-16); `js/life.mjs`,
//!   the song's context through the page's life (WEB-18, WEB-19); `js/game.mjs`, a game's whole
//!   audio (`gameAudio`: its music, and a sound bank's takes baked by [`Song::bake`] in a second
//!   Worker and played by the browser itself, GAME-20 to GAME-25); `js/load.mjs`, the loader of a
//!   game's songs, sound banks and plain audio files, in levels (GAME-80 to GAME-85);
//!   `js/bundle.mjs` fetches a web bundle and checks it: its paths, sizes and
//!   hashes, the page's `integrity`, kept in Cache Storage by hash (WEB-8, NET-7).

mod feeds;
mod play;
mod song;

pub use feeds::Feeds;
pub use play::{Line, LineKind, Live, Step};
pub use song::{Doing, FORMAT, Part, Song};

#[cfg(target_arch = "wasm32")]
mod page;
