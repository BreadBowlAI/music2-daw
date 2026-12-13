//! A song from a web bundle's bytes (WEB-1, PLAT-4; the web engine note, track `web-node`): what
//! the engine plays in a page, made from the files the page fetched, never the disk. The bundle's
//! IR is checked against its packages, as the app's build checks it, and its data is read by
//! `m2-song` from a snapshot of its files, so it is the same `DataSet` the app plays. This file is
//! plain Rust: it builds and runs on any platform, with any kernel host.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use m2_ir::{Flat, Ir};
use m2_runtime::export::{Export, Length};
use m2_runtime::files::Files;
use m2_runtime::take::Take;
use m2_runtime::{PackageSet, View};
use m2_song::{DataSet, Project, Severity, Sha, Snapshot};

/// The newest bundle format this engine reads (WEB-2's `format`): it reads each from 1 to this
/// one. 2: a bundle that holds a recording only in part (WEB-56), which an engine of format 1 alone
/// refuses in words.
pub const FORMAT: u64 = 2;

/// A song, ready to render: its graph, its data and the packages it plays.
pub struct Song {
    pub(crate) flat: Flat,
    pub(crate) data: DataSet,
    pub(crate) packages: PackageSet,
    pub(crate) view: Arc<View>,
    pub(crate) sample_rate: u32,
    /// Every module of its graph by key, and whether it is a track: what a feed's open checks
    /// (FEED-1, WEB-14).
    pub(crate) modules: Vec<(String, bool)>,
    /// `controls.json`'s `sounds` (WEB-3): each sound that runs a stranger's code, by its node's
    /// name, with ABI-7's name of it ("Spin on Spinner, from @test/spin,"): what the watchdog's
    /// words say (WEB-15).
    pub(crate) sounds: Vec<(String, String)>,
    /// Its IR: a sound bank's takes are its tracks' clips (GAME-21).
    pub(crate) ir: Ir,
    /// The song's parts, by its markers (GAME-10): the manifest's `parts`.
    pub(crate) parts: Vec<Part>,
}

/// A part of the song (GAME-10): its name, and its beats.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub start: f64,
    pub end: f64,
}

/// What the Worker was doing when the watchdog stopped it (WEB-15), as the page's mark says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    /// Opening the song: building it, each sandbox's birth.
    Open,
    /// An offline render.
    Render,
    /// Playing it, live.
    Play,
}

impl Song {
    /// The song of the bundle at `root`, every file of it among `files`, by its path under `root`.
    /// Refused in words when it isn't a bundle of a format it reads, or its graph or data has an
    /// error a bundle can't have (WEB-5): the app wouldn't play it so. Each recording is decoded
    /// as it opens, once for every renderer of the song, and its bytes let go (WEB-58).
    pub fn open(files: Files, root: &Path) -> Result<Song> {
        let read = |files: &Files, name: &str| {
            files
                .get(&root.join(name))
                .map(<[u8]>::to_vec)
                .with_context(|| format!("{} has no {name}: is it a web bundle?", root.display()))
        };
        let manifest: serde_json::Value = serde_json::from_slice(&read(&files, "m2web.json")?).context("reading m2web.json")?;
        match manifest.get("format").and_then(serde_json::Value::as_u64) {
            Some(1..=FORMAT) => {}
            other => bail!("This bundle is format {}; this engine reads format {FORMAT}", other.map_or("none".into(), |f| f.to_string())),
        }

        // WEB-56: each recording the bundle holds only the first part of is read as that cut.
        let files = Arc::new(with_cuts(&manifest, root, files)?);

        // Its packages: each that runs code has its `m2pkg.toml`; one the song only reads files
        // of has those files alone (WEB-4).
        let mut packages = PackageSet::default().with_files(files.clone());
        let (mut packs, mut folders) = (vec![], vec![]);
        for p in manifest.get("packs").and_then(serde_json::Value::as_array).into_iter().flatten() {
            let field =
                |k: &str| p.get(k).and_then(serde_json::Value::as_str).with_context(|| format!("m2web.json: a pack without its {k}"));
            let (name, version) = (field("name")?, field("version")?);
            let dir = root.join("packs").join(name).join(version);
            folders.push((name.to_string(), dir.clone()));
            if files.get(&dir.join(m2_song::pack::PKG_MANIFEST)).is_none() {
                continue;
            }
            match name == m2_song::pack::STD {
                true => {
                    shipped(&files, &dir, version)?;
                    packages.load(&dir).with_context(|| format!("loading {name}"))?;
                }
                false => packs.push((name.to_string(), dir)),
            }
        }
        let view = match packages.view_of(&packs) {
            Ok(view) => view,
            Err(e) if e.chain().any(|c| c.is::<m2_runtime::host::web::Unwatched>()) => return Err(unwatched(&mut packages, &packs, e)),
            Err(e) => return Err(e),
        };

        let ir: Ir = serde_json::from_slice(&read(&files, "ir.json")?).context("reading ir.json")?;
        let flat = m2_ir::check(&ir, &*packages.viewing(&view)).map_err(|e| {
            let each: Vec<String> = e.iter().map(|d| format!("  {d}")).collect();
            anyhow!("The bundle's graph doesn't check:\n{}", each.join("\n"))
        })?;

        // Its data, as the app reads it: the declarations of its graph, the files of the bundle.
        let mut decls = m2_runtime::decls(&ir);
        decls.packages = folders.into_iter().collect();
        // A pack's files too: its recordings are found among them, never on a disk (WEB-54).
        let under: Vec<(PathBuf, &[u8], Sha)> =
            files.iter().filter_map(|(p, b, sha)| Some((p.strip_prefix(root).ok()?.to_path_buf(), b, sha))).collect();
        let snapshot = Snapshot::given(root, under.iter().map(|(p, b, sha)| (p.as_path(), *b, *sha)));
        let project = Project::from_snapshot(&snapshot).map_err(|d| said("The bundle's song doesn't open", &d))?;
        let (data, problems) = project.data(&decls, None);
        let errors: Vec<_> = problems.into_iter().filter(|d| d.severity == Severity::Error).collect();
        if !errors.is_empty() {
            return Err(said("The bundle's data has a problem the app's export would have refused", &errors));
        }
        let modules = ir.modules.iter().map(|m| (m.key.clone(), m.track)).collect();
        let sounds = files.get(&root.join("controls.json")).map(sounds_of).unwrap_or_default();
        let parts = parts_of(&manifest);
        let sample_rate = project.sample_rate();

        // WEB-58: each recording decoded once, now, for every renderer of the song, and its bytes
        // let go as it is: the song alone holds the files by then, so the next decodes reuse them.
        drop((snapshot, under));
        let packages = packages.with_files(Arc::default());
        let mut held = Arc::try_unwrap(files).unwrap_or_else(|files| (*files).clone());
        held.hold(&data);
        let packages = packages.with_files(Arc::new(held));
        Ok(Song { flat, data, packages, view, sample_rate, modules, sounds, ir, parts })
    }

    /// The words the watchdog says of the call into node `node`'s box it stopped (WEB-15), in
    /// ABI-7's words, while the Worker was `doing` that; `None` for a call that was no box's (a
    /// module's check as its package loaded).
    pub fn slow(&self, node: Option<u32>, doing: Doing) -> String {
        // ABI-7's subject ends with a comma when it names whose code runs: "Spin on Spinner, from
        // @test/spin, took too long".
        let named = node
            .and_then(|n| self.flat.nodes.get(n as usize))
            .map(|n| self.sounds.iter().find(|(name, _)| *name == n.name).map_or_else(|| n.name.clone(), |(_, words)| words.clone()));
        let sound = named.unwrap_or_else(|| "A sound's code".to_string());
        match doing {
            Doing::Play => format!(
                "{sound} took too long and was stopped. It stays silent until the song is opened again. The rest of the song plays on."
            ),
            Doing::Render => format!("{sound} took too long and was stopped, so the file wasn't made."),
            Doing::Open => format!("{sound} took too long to get ready and was stopped, so the song didn't open."),
        }
    }

    /// The takes of stinger track `module` (GAME-14): its takes as a sound bank's are counted
    /// ([`Song::takes`], GAME-21), each as its lane and the clip's place in it. None for a track
    /// that isn't a stinger track.
    pub fn stinger_takes(&self, module: &str) -> Vec<(String, usize)> {
        if !self.flat.stingers.iter().any(|s| s == module) {
            return vec![];
        }
        self.takes().into_iter().filter(|t| t.track == module).map(|t| (t.lane, t.index)).collect()
    }

    /// How many takes each stinger track has (GAME-14), by its key: what a page draws among.
    pub fn stingers(&self) -> serde_json::Value {
        self.flat
            .stingers
            .iter()
            .map(|k| (k.clone(), serde_json::json!(self.stinger_takes(k).len())))
            .collect::<serde_json::Map<_, _>>()
            .into()
    }

    /// Its parts (GAME-10), in order.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Its sample rate, in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// What a page's feeds need of it, as [`crate::Feeds::new`] reads it (WEB-14): its arrangement
    /// as its data read it (the tempo and the meter), its sample rate, and its modules that aren't
    /// tracks (no feed opens on one). The tracks and their lanes are the manifest's (WEB-2).
    pub fn for_feeds(&self) -> serde_json::Value {
        let parts: Vec<&str> = self.modules.iter().filter(|(_, track)| !track).map(|(k, _)| k.as_str()).collect();
        serde_json::json!({"arrangement": &*self.data.arrangement, "sample_rate": self.sample_rate, "parts": parts})
    }

    /// Its takes, as a sound bank (GAME-21): each clip of each track's notes and audio lanes.
    pub fn takes(&self) -> Vec<Take> {
        m2_runtime::take::takes(&self.ir, &self.data)
    }

    /// Take `clip` of lane `lane` of track `track` baked (GAME-22): the whole song with that clip
    /// alone, its frames at the song's rate, the bits the app's engine gives
    /// ([`m2_runtime::take::bake`]). Refused in words when the song has no such take.
    pub fn bake(&self, track: &str, lane: &str, clip: &str) -> Result<Vec<[f32; 2]>> {
        let takes = self.takes();
        let Some(take) = takes.iter().find(|t| t.track == track && t.lane == lane && t.clip == clip) else {
            bail!("The sound bank has no take {track}/{lane}:{clip}.");
        };
        m2_runtime::take::bake(&self.flat, &self.data, &self.packages.viewing(&self.view), self.sample_rate, take)
    }

    /// Render it from `from` seconds, for `length`, as `m2 render` does: a 24-bit stereo WAV, the
    /// same bytes (RENDER-2, PLAT-4). A read past a recording the bundle holds in part fails it, in
    /// WEB-56's words.
    pub fn render(&self, from: f64, length: Length) -> Result<Vec<u8>> {
        // Room for its frames (and a whole tail), so the WAV is never grown, and so never held
        // twice as it is (WEB-58); what it didn't use is let go.
        let (first, end) = m2_runtime::export::bounds(&self.data, self.sample_rate, from, length)?;
        let rate = self.sample_rate as f64;
        let frames = match length {
            Length::Seconds(s) => (s * rate).ceil() as u64,
            _ => end.saturating_sub(first) + (m2_runtime::export::TAIL_MAX * rate).ceil() as u64,
        };
        let mut wav = Cursor::new(Vec::with_capacity(44 + 6 * frames as usize));
        let made = Export::new(&self.flat, &self.data, &self.packages.viewing(&self.view), self.sample_rate, from, length)
            .and_then(|e| e.write(&mut wav, |_| {}));
        if let Err(e) = made {
            let missed = e.downcast_ref::<m2_runtime::fault::Failed>().and_then(|f| match (f.fault.code, f.fault.subject) {
                (m2_runtime::fault::Code::Cut, m2_runtime::fault::Subject::Asset { node, slot }) => self.missed(node, slot),
                _ => None,
            });
            return Err(missed.map_or(e, |words| anyhow!("{words}")));
        }
        let mut wav = wav.into_inner();
        wav.shrink_to_fit();
        Ok(wav)
    }

    /// WEB-56's words for a read past the part the bundle holds of the file top-level node `node`
    /// reads at place `slot` (a miss, `asset.cut`): the track, the file, and how to export it whole.
    pub(crate) fn missed(&self, node: u32, slot: u32) -> Option<String> {
        let n = self.flat.nodes.get(node as usize)?;
        let file = m2_runtime::audio::assets_of(n).get(slot as usize).copied()?;
        let label = self.ir.modules.iter().find(|m| m.key == n.module).map_or(n.module.as_str(), |m| m.label());
        Some(format!(
            "{label} read a recording past the part this bundle holds of it ({file}), so it was silent there. That is a bug in music2's \
             export: please report it. Export with --whole {} to keep its recordings whole.",
            n.module
        ))
    }

    /// Play it from `from` seconds (replaying up to there first): the stream whose
    /// [`Export::next`] gives its frames, block after block, with the offline render's bits
    /// (RENDER-33, WEB-7). Past where its file would end it goes on, into silence.
    pub fn play(&self, from: f64) -> Result<Export> {
        Export::new(&self.flat, &self.data, &self.packages.viewing(&self.view), self.sample_rate, from, Length::Song)
    }
}

/// The bundle's std, in `dir`, is std as music2 ships it (WEB-4, PACK-17a): its listing's hash is
/// one the record holds for `version`, and the listing names its `m2pkg.toml` and each file it
/// names (the module) by the very bytes given, which are the ones the runtime reads. A pack's is
/// decided as it loads (`packages::checked`); std, trusted by its name in the app, where the host
/// loads its own, is trusted here only so.
fn shipped(files: &Files, dir: &Path, version: &str) -> Result<()> {
    let refused = || {
        anyhow!(
            "This bundle's std (std {version}) isn't std as music2 ships it: its m2pkg.toml or its kernels changed. A web page \
             trusts only std as music2 ships it, by its hash. Export the song again with the std that came with music2."
        )
    };
    let text = files.get(&dir.join(m2_song::pack::LISTING)).ok_or_else(refused)?;
    let std = m2_song::pack::PackName::new(m2_song::pack::STD).expect("std is a name");
    let v = m2_song::Version::parse(version).ok_or_else(refused)?;
    if !m2_song::pack::own(&std, &v, &m2_song::Sha::of(text)) {
        return Err(refused());
    }
    let listing = m2_song::pack::Listing::read(std::str::from_utf8(text).map_err(|_| refused())?).map_err(|_| refused())?;
    let given = |f: &m2_song::pack::Listed| files.get(&dir.join(&f.path)).is_some_and(|b| m2_song::Sha::of(b) == f.sha256);
    match listing.files.iter().any(|f| f.path == m2_song::pack::PKG_MANIFEST) && listing.files.iter().all(given) {
        true => Ok(()),
        false => Err(refused()),
    }
}

/// `files`, each recording the manifest's `recordings` says the bundle holds only the first part of
/// (`kept` under `frames`, WEB-55) declared a cut of it, so it is read as one (WEB-56): its whole
/// length given to the kernel, the frames it holds exactly those the manifest names. A bundle with
/// no `recordings` (before track `web-trim`) holds every recording whole.
fn with_cuts(manifest: &serde_json::Value, root: &Path, mut files: Files) -> Result<Files> {
    let mut cuts = vec![];
    for r in manifest.get("recordings").and_then(serde_json::Value::as_array).into_iter().flatten() {
        let path = r.get("path").and_then(serde_json::Value::as_str).context("m2web.json: a recording without its path")?;
        let n = |k: &str| r.get(k).and_then(serde_json::Value::as_u64).with_context(|| format!("m2web.json: {path} without its {k}"));
        let (frames, rate, channels, kept) = (n("frames")?, n("rate")?, n("channels")?, n("kept")?);
        if kept > frames {
            bail!("m2web.json: {path} keeps {kept} of its {frames} frames");
        }
        if kept < frames {
            let (rate, channels) = (u32::try_from(rate)?, u16::try_from(channels)?);
            cuts.push((root.join(path), m2_runtime::decode::Cut { frames, rate, channels, kept }));
        }
    }
    for (path, c) in cuts {
        files.cut(path, c);
    }
    Ok(files)
}

/// The manifest's `parts` (GAME-10, WEB-2): each `{ name, start, end }`; none when it has none.
fn parts_of(manifest: &serde_json::Value) -> Vec<Part> {
    let each = manifest.get("parts").and_then(serde_json::Value::as_array).into_iter().flatten();
    each.filter_map(|p| {
        let n = |k: &str| p.get(k).and_then(serde_json::Value::as_f64).filter(|x| x.is_finite());
        Some(Part { name: p.get("name")?.as_str()?.to_string(), start: n("start")?, end: n("end")? })
    })
    .filter(|p| p.end > p.start)
    .collect()
}

/// `controls.json`'s `sounds` (WEB-3), each `{node, words}`: none when it has none, or doesn't read.
fn sounds_of(bytes: &[u8]) -> Vec<(String, String)> {
    let v: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_default();
    let each = v.get("sounds").and_then(serde_json::Value::as_array).into_iter().flatten();
    each.filter_map(|s| Some((s.get("node")?.as_str()?.to_string(), s.get("words")?.as_str()?.to_string()))).collect()
}

/// `e`, a stranger's module refused on a page that can't stop it (WEB-4), in words that name its
/// pack: the first of `packs` that won't load so.
fn unwatched(packages: &mut PackageSet, packs: &[(String, PathBuf)], e: anyhow::Error) -> anyhow::Error {
    let stranger = packs.iter().find(|(name, dir)| {
        packages.view_of(&[(name.clone(), dir.clone())]).is_err_and(|e| e.chain().any(|c| c.is::<m2_runtime::host::web::Unwatched>()))
    });
    match stranger {
        Some((name, _)) => anyhow!(
            "This song plays {name}, which isn't one of music2's own packs. A page plays other packs' code only when it can stop a \
             sound that takes too long, and for that the page must be cross-origin isolated (served with Cross-Origin-Opener-Policy: \
             same-origin and Cross-Origin-Embedder-Policy: require-corp)."
        ),
        None => e,
    }
}

/// `what`, then each of `problems` as `m2 check` says it.
fn said(what: &str, problems: &[m2_song::Diagnostic]) -> anyhow::Error {
    let each: Vec<String> = problems.iter().map(|d| format!("  {d}")).collect();
    anyhow!("{what}:\n{}", each.join("\n"))
}
