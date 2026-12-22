//! What a web bundle keeps of each recording a kernel reads (WEB-55; the web packs note,
//! `docs/designs/live/web-packs.md`, section 2): only what the song's notes reach, as the first part
//! of the pack's own file.
//!
//! [`trim`] works out each recording's **reach** from the graph and the notes: a `std:regions`
//! kernel in a `poly` that gives each note of a notes lane a voice of its own reaches, for each
//! note, the regions it matches, a gated one from its offset for (held + release) × its speed and a
//! block more, a one-shot or a release region whole; any other kernel reads its files whole. A
//! kernel whose pitch, gate, velocity, mode, tune, release or bend is moved by what the export can't
//! follow keeps its recordings whole, and says why. Then it cuts each pack recording not reached
//! whole ([`m2_runtime::decode::cut`]): a WAV on a sample frame, a FLAC on a FLAC frame, one no note
//! reaches to its header alone. What it found is the manifest's `recordings`, the tracks it cut and
//! the `limits` a page holds a cut Sampler's `tune` and `release` to (WEB-57), and what export
//! prints.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use m2_ir::{Ir, Mode, Node, Op, Origin};
use m2_runtime::decode::{self, Header};
use m2_session::Session;
use m2_song::{DataSet, LaneData, Sha, pack};
use serde_json::{Value, json};

use crate::controls::Control;

/// Which tracks' recordings a bundle keeps whole (`--whole`, WEB-55): every one, or those of these
/// tracks, by key.
#[derive(Clone, Debug, Default)]
pub struct Whole {
    pub all: bool,
    pub tracks: BTreeSet<String>,
}

/// What a kernel reads of a recording, at most: some of its first frames, or all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reach {
    Frames(f64),
    Whole,
}

impl Reach {
    /// The farther of the two.
    fn max(self, o: Reach) -> Reach {
        match (self, o) {
            (Reach::Frames(a), Reach::Frames(b)) => Reach::Frames(a.max(b)),
            _ => Reach::Whole,
        }
    }
}

/// A file a kernel reads: its name in the graph, its path in the bundle and on the disk, and the
/// SHA-256 the revision read it with.
pub(crate) struct Read {
    pub name: String,
    pub at: String,
    pub path: PathBuf,
    pub sha: Sha,
}

/// A recording a kernel reads, as the bundle holds it.
pub(crate) struct Recording {
    /// Its path in the bundle, and on the disk.
    pub at: String,
    pub path: PathBuf,
    pub header: Header,
    /// The SHA-256 and the size of the whole file.
    pub sha: Sha,
    pub size: u64,
    /// The frames the bundle holds of it.
    pub kept: u64,
    /// Its cut's bytes, when the bundle holds only its first part.
    pub cut: Option<Vec<u8>>,
    /// The modules whose kernels read it, by key, in the graph's order.
    pub tracks: Vec<String>,
}

impl Recording {
    /// Its bytes in the bundle.
    fn bytes(&self) -> u64 {
        self.cut.as_ref().map_or(self.size, |c| c.len() as u64)
    }

    /// What a page holds it in (WEB-58): each frame held, its channels (two at most), 2 bytes each
    /// for a file of 16 bits or fewer, held as its numbers (ABI-2), else 4.
    fn memory(&self) -> u64 {
        self.kept * u64::from(self.header.channels.min(2)) * if self.header.bits <= 16 { 2 } else { 4 }
    }
}

/// A control or game value a page may raise no higher (WEB-57): a cut Sampler's `tune` or
/// `release`.
pub(crate) struct Limit {
    pub control: String,
    pub most: f64,
    pub words: String,
    /// The module whose Sampler it moves.
    pub track: String,
}

/// What [`trim`] found.
pub(crate) struct Trimmed {
    /// Every recording a kernel reads whose header reads, by its path in the bundle.
    pub recordings: Vec<Recording>,
    pub limits: Vec<Limit>,
    /// Each module kept whole because what moves its Sampler can't be bounded, with why.
    pub unbounded: Vec<(String, String)>,
    /// Each module's label, by key, in the graph's order.
    labels: Vec<(String, String)>,
}

/// A `std:regions` kernel whose reach was worked out: its module, its files, and its `tune` and
/// `release` when a page can set them.
struct Sampler {
    module: String,
    assets: Vec<String>,
    settable: Vec<(&'static str, f64, Origin)>,
}

/// An input of a kernel inside a voice, as far as the reach needs it.
enum In<'a> {
    /// A field of the voice's note (`pitch`, `gate`, `velocity`, `bend`).
    Field(&'a str),
    /// A number no page changes.
    Fixed(f64),
    /// A control's or a game value's constant: a page's `set` changes it (WEB-13).
    Set(f64, &'a Origin),
    /// Anything else, or nothing: what it is while the song plays isn't known here.
    Other,
}

/// The words for `--whole <t>` when the song has no module `t`; `keys`, its tracks'.
pub fn no_track(t: &str, keys: &[&str]) -> String {
    format!("This song has no track {t}: --whole takes a track's key: {}.", keys.join(", "))
}

/// The kernels' reach of every recording they read (WEB-55), and each recording cut to it, as
/// `whole` asks. `reads` is every file a kernel reads. Nothing is written.
pub(crate) fn trim(s: &Session, reads: &[Read], whole: &Whole) -> Result<Trimmed> {
    let rev = s.accepted();
    let ir = &rev.compiled.ir;
    let data = &rev.compiled.data;
    for t in &whole.tracks {
        if !ir.modules.iter().any(|m| m.key == *t) {
            let keys: Vec<&str> = ir.modules.iter().filter(|m| m.track).map(|m| m.key.as_str()).collect();
            bail!("{}", no_track(t, &keys));
        }
    }
    let mut headers = BTreeMap::new();
    for r in reads {
        if let Ok(h) = decode::header_of(&r.path) {
            headers.insert(r.name.clone(), h);
        }
    }
    let controls = crate::controls::controls(s);
    let mut w = Walk {
        data,
        rate: rev.project.sample_rate() as f64,
        headers: &headers,
        controls: &controls,
        whole,
        reach: BTreeMap::new(),
        readers: BTreeMap::new(),
        samplers: vec![],
        unbounded: vec![],
    };
    w.ir(ir);

    let mut recordings = vec![];
    for r in reads {
        let Some(&header) = headers.get(&r.name) else { continue };
        let package = matches!(pack::AssetRef::parse(&r.name), Ok(pack::AssetRef::Package { .. }));
        let size = std::fs::metadata(&r.path).with_context(|| format!("reading {}", r.path.display()))?.len();
        let mut rec = Recording {
            at: r.at.clone(),
            path: r.path.clone(),
            header,
            sha: r.sha,
            size,
            kept: header.frames,
            cut: None,
            tracks: w.readers.get(&r.name).cloned().unwrap_or_default(),
        };
        // Only a pack's recordings are cut; a song's own assets go in whole.
        if let (true, Some(Reach::Frames(reach))) = (package, w.reach.get(&r.name).copied()) {
            let bytes = std::fs::read(&r.path).with_context(|| format!("reading {}", r.path.display()))?;
            if Sha::of(&bytes) != r.sha {
                bail!("{} changed while it was exported: export again", r.at);
            }
            if let Some((len, kept)) = decode::cut(&bytes, reach.ceil() as u64).with_context(|| format!("reading {}", r.at))? {
                rec.kept = kept;
                rec.cut = Some(bytes[..len].to_vec());
            }
        }
        recordings.push(rec);
    }
    recordings.sort_by(|a, b| a.at.cmp(&b.at));

    // WEB-57: a cut Sampler's tune and release, where a page can set them, go no higher.
    let short: BTreeSet<&str> = reads
        .iter()
        .filter(|r| recordings.iter().any(|x| x.at == r.at && x.kept > 0 && x.kept < x.header.frames))
        .map(|r| r.name.as_str())
        .collect();
    let mut limits: BTreeMap<String, Limit> = BTreeMap::new();
    for k in w.samplers.iter().filter(|k| k.assets.iter().any(|a| short.contains(a.as_str()))) {
        let label = ir.modules.iter().find(|m| m.key == k.module).map_or(k.module.as_str(), |m| m.label());
        for (what, most, origin) in &k.settable {
            let Some(c) = controls.iter().find(|c| c.origin.same_value(origin)) else { continue };
            let amount = match c.unit.map(|u| u.name()) {
                Some("seconds") => format!("{most} s"),
                Some("semitones") => format!("{most} semitones"),
                _ => format!("{most}"),
            };
            let words = format!(
                "{label}'s {what} is {amount} in this bundle, and its recordings are cut to fit it: it can go lower, not higher. Export \
                 with --whole {} to raise it.",
                k.module
            );
            let limit = Limit { control: c.id.clone(), most: *most, words, track: k.module.clone() };
            limits.entry(c.id.clone()).and_modify(|l| l.most = l.most.min(*most)).or_insert(limit);
        }
    }
    let labels = ir.modules.iter().map(|m| (m.key.clone(), m.label().to_string())).collect();
    Ok(Trimmed { recordings, limits: limits.into_values().collect(), unbounded: w.unbounded, labels })
}

impl Trimmed {
    /// Whether any recording is held only in part.
    pub fn cuts(&self) -> bool {
        self.recordings.iter().any(|r| r.kept < r.header.frames)
    }

    /// The modules a kernel of which reads a recording held only in part: a page opens no feed on
    /// one (WEB-57).
    pub fn cut_tracks(&self) -> BTreeSet<String> {
        self.recordings.iter().filter(|r| r.kept < r.header.frames).flat_map(|r| r.tracks.iter().cloned()).collect()
    }

    /// The manifest's `recordings` (WEB-55).
    pub fn manifest(&self) -> Value {
        let each = self.recordings.iter().map(|r| {
            json!({
                "path": r.at, "frames": r.header.frames, "rate": r.header.rate, "channels": r.header.channels,
                "bits": r.header.bits, "kept": r.kept, "sha256": r.sha,
            })
        });
        Value::Array(each.collect())
    }

    /// The manifest's `limits` (WEB-55, WEB-57).
    pub fn limits(&self) -> Value {
        Value::Array(self.limits.iter().map(|l| json!({"control": l.control, "most": l.most, "words": l.words})).collect())
    }

    /// A module's label, by its key.
    fn label<'a>(&'a self, key: &'a str) -> &'a str {
        self.labels.iter().find(|(k, _)| k == key).map_or(key, |(_, l)| l.as_str())
    }

    /// What export says of it (WEB-55): for each track with recordings, by its label, how many it
    /// keeps whole, cuts and leaves out, their bytes in the bundle of the pack's, and the memory a
    /// page holds them in; each track kept whole for what moves its Sampler; then what a page can't
    /// do with each cut track.
    pub fn said(&self) -> Vec<String> {
        if self.recordings.is_empty() {
            return vec![];
        }
        let mut lines = vec!["Recordings, each kept as far as the song's notes reach it (--whole keeps them whole):".to_string()];
        for (key, label) in &self.labels {
            let mine: Vec<&Recording> = self.recordings.iter().filter(|r| r.tracks.contains(key)).collect();
            if mine.is_empty() {
                continue;
            }
            let whole = mine.iter().filter(|r| r.kept == r.header.frames).count();
            let left = mine.iter().filter(|r| r.kept == 0).count();
            let cut = mine.len() - whole - left;
            let parts: Vec<String> = [(whole, "whole"), (cut, "cut"), (left, "left out")]
                .iter()
                .filter(|(n, _)| *n > 0)
                .map(|(n, w)| format!("{n} {w}"))
                .collect();
            let (bytes, of) = (mine.iter().map(|r| r.bytes()).sum::<u64>(), mine.iter().map(|r| r.size).sum::<u64>());
            let size = match bytes == of {
                true => super::size(bytes),
                false => format!("{} of {}", super::size(bytes), super::size(of)),
            };
            let memory = super::size(mine.iter().map(|r| r.memory()).sum());
            let n = mine.len();
            lines.push(format!(
                "  {label}: {n} recording{}: {}: {size}, and {memory} of memory as a page plays them",
                if n == 1 { "" } else { "s" },
                parts.join(", ")
            ));
        }
        for (key, why) in &self.unbounded {
            lines.push(format!("{} is kept whole: {why}, so the export can't tell how far its notes read.", self.label(key)));
        }
        let limited: BTreeSet<&str> = self.limits.iter().map(|l| l.track.as_str()).collect();
        for key in self.cut_tracks() {
            let raise = if limited.contains(key.as_str()) { ", nor raise its tune or release" } else { "" };
            lines.push(format!("A page can't open a feed on {}{raise}: export with --whole {key} for that.", self.label(&key)));
        }
        lines
    }

    /// The overlay a checking render reads (WEB-55): each cut's bytes at its file's path on the
    /// disk, held as a page holds it.
    pub fn overlay(&self) -> m2_runtime::files::Files {
        let mut files = m2_runtime::files::Files::new();
        for r in &self.recordings {
            if let Some(bytes) = &r.cut {
                files.insert(r.path.clone(), bytes.clone());
                let h = r.header;
                files.cut(r.path.clone(), decode::Cut { frames: h.frames, rate: h.rate, channels: h.channels, kept: r.kept });
            }
        }
        files
    }

    /// The recording at `path` on the disk, when it is held in part.
    pub fn cut_at(&self, path: &std::path::Path) -> Option<&Recording> {
        self.recordings.iter().find(|r| r.path == path && r.cut.is_some())
    }
}

/// The walk of the graph that works out each recording's reach.
struct Walk<'a> {
    data: &'a DataSet,
    rate: f64,
    headers: &'a BTreeMap<String, Header>,
    controls: &'a [Control],
    whole: &'a Whole,
    reach: BTreeMap<String, Reach>,
    /// The modules whose kernels read each file, by its name.
    readers: BTreeMap<String, Vec<String>>,
    samplers: Vec<Sampler>,
    unbounded: Vec<(String, String)>,
}

impl<'a> Walk<'a> {
    /// Each module's kernels: every file a kernel reads, its reach.
    fn ir(&mut self, ir: &'a Ir) {
        for m in &ir.modules {
            let top: HashMap<&str, &Node> = m.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
            for n in &m.nodes {
                match &n.op {
                    Op::Kernel { kernel, assets, .. } => self.other(&m.key, kernel, assets),
                    Op::Poly { events, alloc, body, .. } => {
                        let inner: HashMap<&str, &Node> = body.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
                        for k in &body.nodes {
                            let Op::Kernel { kernel, inputs, assets, values } = &k.op else { continue };
                            if kernel != "std:regions" {
                                self.other(&m.key, kernel, assets);
                                continue;
                            }
                            let lane = top.get(events.as_str()).and_then(|l| match &l.op {
                                Op::Lane { lane } => Some(lane.as_str()),
                                _ => None,
                            });
                            let input = |port: &str| self.input(inputs.get(port).map(String::as_str), &inner, &top);
                            // `bend`, left out, is 0: the key is the note's pitch (PKG-16, rule 1).
                            let bend = if inputs.contains_key("bend") { input("bend") } else { In::Fixed(0.0) };
                            let [pitch, gate, velocity, mode, tune, release] =
                                ["pitch", "gate", "velocity", "mode", "tune", "release"].map(input);
                            let ins = [pitch, gate, velocity, mode, tune, release, bend];
                            let why = self.bounded(m, lane, alloc.mode, &ins);
                            self.regions(&m.key, assets, values, lane.filter(|_| why.is_none()), &ins, why);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// A kernel other than `std:regions` reads each of its files whole; `std:regionmark` reads no
    /// frame of them.
    fn other(&mut self, module: &str, kernel: &str, assets: &[String]) {
        if kernel == "std:regionmark" {
            return;
        }
        for a in assets {
            self.read(module, a, Reach::Whole);
        }
    }

    /// `module` reads file `a` that far.
    fn read(&mut self, module: &str, a: &str, r: Reach) {
        let readers = self.readers.entry(a.to_string()).or_default();
        if !readers.iter().any(|m| m == module) {
            readers.push(module.to_string());
        }
        let was = self.reach.get(a).copied().unwrap_or(Reach::Frames(0.0));
        self.reach.insert(a.to_string(), was.max(r));
    }

    /// What a voice's kernel input `id` is: a note's field, a number, a constant a page sets, or
    /// anything else.
    fn input(&self, id: Option<&str>, inner: &HashMap<&str, &'a Node>, top: &HashMap<&str, &'a Node>) -> In<'a> {
        let Some(id) = id else { return In::Other };
        if let Some(n) = inner.get(id)
            && let Op::Lane { lane } = &n.op
        {
            return In::Field(lane);
        }
        let Some(n) = inner.get(id).or_else(|| top.get(id)) else { return In::Other };
        match (&n.op, &n.origin) {
            (Op::Const { value, .. }, Some(o)) if self.controls.iter().any(|c| c.origin.same_value(o)) => In::Set(*value, o),
            (Op::Const { value, .. }, _) => In::Fixed(*value),
            _ => In::Other,
        }
    }

    /// Why a `std:regions` kernel of module `m`, given notes by lane `lane` (none: not a notes lane
    /// of its own) in `mode`, with inputs `ins` (pitch, gate, velocity, mode, tune, release, bend), keeps its
    /// recordings whole; none when its reach can be worked out. Kept whole as `--whole` asks, said
    /// nowhere.
    fn bounded(&mut self, m: &m2_ir::Module, lane: Option<&str>, mode: Mode, ins: &[In; 7]) -> Option<String> {
        if self.whole.all || self.whole.tracks.contains(&m.key) {
            return Some(String::new());
        }
        let why = if m.stinger {
            "a page plays a stinger track's notes wherever the song is, in another tempo maybe"
        } else if lane.is_none() {
            "its notes come through a note effect, which may play any note"
        } else if mode != Mode::Poly {
            "its sampler plays one note at a time, gliding between them"
        } else if !matches!(ins[0], In::Field("pitch")) {
            "its sampler's pitch is moved by more than its notes"
        } else if !matches!(ins[1], In::Field("gate")) {
            "its sampler's gate is moved by more than its notes"
        } else if !matches!(ins[2], In::Field("velocity") | In::Fixed(_)) {
            "its sampler's velocity is moved by more than its notes"
        } else if !matches!(ins[3], In::Fixed(_)) {
            "its sampler's mode is moved by more than a setting"
        } else if !matches!(ins[4], In::Fixed(_) | In::Set(..)) {
            "its sampler's tune is moved by more than a control"
        } else if !matches!(ins[5], In::Fixed(_) | In::Set(..)) {
            "its sampler's release is moved by more than a control"
        } else if !matches!(ins[6], In::Field("bend") | In::Fixed(0.0)) {
            "its sampler's bend is moved by more than its notes"
        } else {
            return None;
        };
        if !self.unbounded.iter().any(|(k, _)| *k == m.key) {
            self.unbounded.push((m.key.clone(), why.to_string()));
        }
        Some(why.to_string())
    }

    /// The reach of a `std:regions` kernel of `module` reading `assets`, its regions in `values`
    /// (PKG-16's layout, `std/m2pkg.toml`), played by the notes of its module's lane `lane`, with
    /// inputs `ins`: whole when `why` says it can't be bounded, or with no lane.
    fn regions(&mut self, module: &str, assets: &[String], values: &[f64], lane: Option<&str>, ins: &[In; 7], why: Option<String>) {
        let (Some(lane), None) = (lane, why) else {
            for a in assets {
                self.read(module, a, Reach::Whole);
            }
            return;
        };
        for a in assets {
            self.read(module, a, Reach::Frames(0.0));
        }
        let value = |i: &In| match *i {
            In::Fixed(v) | In::Set(v, _) => v,
            _ => 0.0,
        };
        let (mode, tune, release) = (value(&ins[3]), value(&ins[4]), value(&ins[5]));
        let velocity = match ins[2] {
            In::Fixed(v) => Some(v),
            _ => None,
        };
        let settable = [("tune", &ins[4]), ("release", &ins[5])]
            .into_iter()
            .filter_map(|(what, i)| match i {
                In::Set(v, o) => Some((what, *v, (*o).clone())),
                _ => None,
            })
            .collect();
        self.samplers.push(Sampler { module: module.to_string(), assets: assets.to_vec(), settable });

        let data = self.data;
        let Some(LaneData::Notes(clips)) = data.lane(module, lane).map(|l| &**l) else { return };
        let tempo = data.tempo();
        let rate = self.rate;
        let at = |beat: f64| (tempo.seconds_at(beat) * rate).round().max(0.0);
        let regions = regions(values, assets.len());
        let release = release.clamp(0.0, 60.0) * rate;
        let told = matches!(ins[6], In::Field(_));
        let notes = clips.iter().flat_map(|c| c.notes.iter().filter_map(move |n| Some((c.start + n.start, n, c.plays(n)?))));
        for (start, n, (from, to)) in notes {
            // As the kernel reads them (std/kernels-src/src/sampler.rs): in f32.
            let read = |p: f32| if p.is_nan() { 60.0 } else { p.clamp(-48.0, 160.0) };
            let (own, first) = (n.pitch as f32, n.bend_at(from) as f32);
            // The key is the note's own, its bend taken off again to a thousandth; a kernel not told
            // the bend knows only the pitch the note starts at (RENDER-43).
            let key = match told {
                true if first != 0.0 => ((own + first - first) * 1_000.0).round() / 1_000.0,
                true => own,
                false => own + first,
            };
            let (key, pitch) = (read(key).round(), read(own + n.highest_bend() as f32));
            let v = ((velocity.unwrap_or(n.velocity) as f32).clamp(0.0, 1.0) * 127.0).round().clamp(1.0, 127.0) as u32;
            let held = at(start + to) - at(start + from);
            for r in regions.iter().filter(|r| key >= r.lo && key <= r.hi && r.soft <= v && v <= r.loud) {
                let name = &assets[r.file];
                let Some(h) = self.headers.get(name) else { continue };
                if r.release || mode < 0.5 {
                    self.read(module, name, Reach::Whole);
                    continue;
                }
                let semis = pitch as f64 + tune.clamp(-48.0, 48.0) + r.tune - r.root;
                let step = ((semis / 12.0).exp2() * h.rate as f64 / rate).min(64.0);
                let frames = h.frames as f64;
                let offset = r.offset.clamp(0.0, frames);
                let mut pos = offset + (held + release) * step;
                // A loop holds a held note: never past its end + the release.
                if let Some((start, last)) = r.looped.map(|(s, l)| (s, l.min(frames - 1.0)))
                    && start < last
                    && offset < last + 1.0
                {
                    pos = pos.min(last + 1.0 + release * step);
                }
                self.read(module, name, Reach::Frames(pos + (m2_runtime::BLOCK as f64 + 2.0) * step + 8.0));
            }
        }
    }
}

/// One region, as `std:regions` reads it from its values.
struct Region {
    file: usize,
    root: f64,
    lo: f32,
    hi: f32,
    soft: u32,
    loud: u32,
    release: bool,
    /// Its loop's first and last frame.
    looped: Option<(f64, f64)>,
    /// In semitones.
    tune: f64,
    offset: f64,
}

/// The regions of a `std:regions` kernel's `values` reading `files` files: how many values a region
/// takes, then each region's, as `std/kernels-src/src/sampler.rs` (`regions_of`, `region`) reads them;
/// one that names no file is none.
fn regions(values: &[f64], files: usize) -> Vec<Region> {
    let Some((&fields, body)) = values.split_first() else { return vec![] };
    if !(1.0..=256.0).contains(&fields) || fields.fract() != 0.0 {
        return vec![];
    }
    body.chunks(fields as usize)
        .filter_map(|r| {
            let at = |k: usize, default: f64| r.get(k).copied().filter(|x| x.is_finite()).unwrap_or(default);
            let whole = |k: usize, default: f64, lo: f64, hi: f64| at(k, default).round().clamp(lo, hi);
            let file = at(0, -1.0);
            if !(file >= 0.0 && file.fract() == 0.0 && file < files as f64) {
                return None;
            }
            let (start, last) = (at(9, -1.0).round(), at(10, -1.0).round());
            Some(Region {
                file: file as usize,
                root: at(1, 60.0) as f32 as f64,
                lo: at(2, 0.0) as f32,
                hi: at(3, 127.0) as f32,
                soft: whole(4, 1.0, 1.0, 127.0) as u32,
                loud: whole(5, 127.0, 1.0, 127.0) as u32,
                release: at(8, 0.0) >= 0.5,
                looped: (start >= 0.0).then_some((start, last)),
                tune: (at(11, 0.0).clamp(-2400.0, 2400.0) / 100.0) as f32 as f64,
                offset: at(14, 0.0).round(),
            })
        })
        .collect()
}
