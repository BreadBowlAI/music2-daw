//! Bends that aren't heard (DIAG-7): a note may hold a bend, a line its pitch follows (FMT-26), and
//! not all that plays notes can play one. `bend.unheard` is a Warning for each notes lane and each
//! thing that plays it and can't: an organ, a drum, a voice that never reads its note's pitch, a
//! note effect, a plugin. What plays a lane is read from the graph, once for a build; how many of
//! its notes are bent, from the data, so the notice follows every edit of the notes.

use std::collections::BTreeMap;
use std::sync::Arc;

use m2_ir::check::{FNode, FOp, Input, NoteField, Voice};
use m2_ir::{Flat, Frame, Ir, Kernels, Kind, Module, Node, Op, split_ref};
use m2_runtime::PackageSet;
use m2_script::Descriptor;
use m2_script::component::PortKind;
use m2_song::path::slashed;
use m2_song::{DataSet, Diagnostic, LaneAddr, LaneData, Project};

/// Something that plays a notes lane and can't play its notes' bends.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Unbent {
    lane: LaneAddr,
    /// The lane's track, as the app shows it.
    track: String,
    /// What can't, by the name the app shows, with its own track when it sits on another.
    what: String,
    /// It is a note effect: the bend stops there, before what plays its notes.
    effect: bool,
}

/// `bend.unheard` for each of `unbent` whose lane has notes with a bend in `data` (DIAG-7), in the
/// lane's own file, so the roll can say it on the notes (NOTE-11).
pub(crate) fn unheard(unbent: &[Unbent], project: &Project, data: &DataSet) -> Vec<Diagnostic> {
    let notice = |u: &Unbent| {
        let LaneData::Notes(clips) = &**data.lane(u.lane.module.as_str(), u.lane.lane.as_str())? else { return None };
        let n = m2_song::lane::bent(clips);
        let (notes, they) = match n {
            0 => return None,
            1 => ("1 note has a bend".to_string(), "It"),
            n => (format!("{n} notes have a bend"), "They"),
        };
        let s = if n == 1 { "s" } else { "" };
        let (does, heard) = match u.effect {
            true => ("pass on", format!("play{s} without it")),
            false => ("play", format!("sound{s} at {} written pitch", if n == 1 { "its" } else { "their" })),
        };
        let said = Diagnostic::warning("bend.unheard", format!("{}: {notes} that {} can't {does}. {they} {heard}.", u.track, u.what));
        let said = said.module(&u.lane.module);
        Some(match project.lane_file(&u.lane) {
            Some(file) => said.file(slashed(file)),
            None => said,
        })
    };
    unbent.iter().filter_map(notice).collect()
}

/// Everything in `flat` that plays a notes lane and can't play a bend, by lane, then in the order
/// the code makes it (DIAG-7).
pub(crate) fn unbent(ir: &Ir, flat: &Flat, components: &BTreeMap<String, Arc<Descriptor>>, packages: &PackageSet) -> Vec<Unbent> {
    let graph = Graph { ir, flat, components, packages };
    let mut reached = flat.order.clone();
    reached.sort_unstable();
    // Who takes each lane, a lane each time the code reads it.
    let mut takers: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &i in &reached {
        for lane in takes(&flat.nodes[i].op) {
            takers.entry(lane).or_default().push(i);
        }
    }
    let mut lanes: Vec<(LaneAddr, Vec<(usize, usize)>)> = vec![];
    for &i in &reached {
        let FOp::Lane { module, lane, kind: Kind::Events(_), .. } = &flat.nodes[i].op else { continue };
        // The checker held the keys to their rule (ID-1).
        let Ok(addr) = LaneAddr::new(module, lane) else { continue };
        let at = lanes.iter().position(|(a, _)| *a == addr).unwrap_or_else(|| {
            lanes.push((addr, vec![]));
            lanes.len() - 1
        });
        lanes[at].1.extend(takers.get(&i).into_iter().flatten().map(|&taker| (taker, i)));
    }
    lanes.iter_mut().for_each(|(_, takers)| takers.sort_unstable());
    lanes.into_iter().flat_map(|(addr, takers)| graph.of(addr, &takers)).collect()
}

/// The notes nodes `op` takes: a `poly`'s, and those wired to a kernel's or a plugin's inputs. (A
/// wire that isn't notes is in no lane's list.)
fn takes(op: &FOp) -> Vec<usize> {
    match op {
        FOp::Poly { lane, .. } => vec![*lane],
        FOp::Kernel { inputs, .. } | FOp::Plugin { inputs, .. } => {
            inputs.iter().filter_map(|i| if let Input::Port { src, .. } = i { Some(src.node) } else { None }).collect()
        }
        _ => vec![],
    }
}

/// One thing that plays a lane (DIAG-7).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Player {
    /// All that one call of a component makes from the lane: its module's index and its frame's.
    Component(usize, u32),
    /// All that a track's own code makes from it in voices.
    Voice(usize),
    /// A kernel or a plugin the track's own code calls: its node.
    Node(usize),
}

/// What a player makes of the lane.
struct Played {
    player: Player,
    /// Where its first part is: a node.
    node: usize,
    /// Any part of it plays a bend.
    bends: bool,
    /// It is given the lane to listen to as well.
    listens: bool,
}

/// A checked song and what its frames and nodes name.
struct Graph<'a> {
    ir: &'a Ir,
    flat: &'a Flat,
    components: &'a BTreeMap<String, Arc<Descriptor>>,
    packages: &'a PackageSet,
}

impl Graph<'_> {
    /// What takes `lane` (`takers`, each with the lane's node it takes) and can't play a bend.
    fn of(&self, lane: LaneAddr, takers: &[(usize, usize)]) -> Vec<Unbent> {
        let mut players: Vec<Played> = vec![];
        for &(node, from) in takers {
            let taker = &self.flat.nodes[node];
            let Some(at) = self.module_of(taker) else { continue };
            let chain = self.chain(at, taker);
            // A lane it only listens to isn't one it plays (PKG-18); one given to it both ways is.
            let wires = self.wires(at, taker, from);
            let listens = |r: &str| chain.iter().flat_map(|(_, f)| &f.sidechain).any(|s| s.source == r && !s.played);
            if wires.iter().all(|r| listens(r)) {
                continue;
            }
            // A plugin that isn't installed plays nothing: `plugin.missing` says so.
            let Some(bends) = self.plays(taker) else { continue };
            let player = match self.component(&chain) {
                Some((frame, _)) => Player::Component(at, frame),
                None if matches!(taker.op, FOp::Poly { .. }) => Player::Voice(at),
                None => Player::Node(node),
            };
            match players.iter_mut().find(|p| p.player == player) {
                Some(p) => p.bends |= bends,
                None => {
                    let hears = |f: &Frame| f.sidechain.iter().any(|s| wires.contains(&s.source.as_str()));
                    let listens = chain.iter().any(|(i, f)| player == Player::Component(at, *i) && hears(f));
                    players.push(Played { player, node, bends, listens });
                }
            }
        }
        // A song's own component may give what it plays to an instrument it calls, and make itself
        // only what it listens for: then that instrument is what plays the lane.
        let calls = |p: &Played| {
            let Player::Component(at, frame) = p.player else { return false };
            let inside = |q: &Played| {
                matches!(q.player, Player::Component(m, f) if m == at && f != frame)
                    && self.chain(at, &self.flat.nodes[q.node]).iter().any(|(f, _)| *f == frame)
            };
            players.iter().any(inside)
        };
        let track = self.ir.modules.iter().find(|m| m.key == lane.module.as_str()).map_or(lane.module.as_str(), |m| m.label());
        let mut out: Vec<Unbent> = vec![];
        for p in players.iter().filter(|p| !p.bends && !(p.listens && calls(p))) {
            let node = &self.flat.nodes[p.node];
            let (what, effect) = self.name(node);
            let on = self.module_of(node).map(|at| &self.ir.modules[at]).filter(|m| m.key != lane.module.as_str());
            let what = on.map_or(what.clone(), |m| format!("{what} on {}", m.label()));
            // Two organs on one track are one thing to say.
            let unbent = Unbent { lane: lane.clone(), track: track.into(), what, effect };
            if !out.contains(&unbent) {
                out.push(unbent);
            }
        }
        out
    }

    /// Whether what `node` gives changes with a bend of the notes it takes (RENDER-44), or None for
    /// a plugin that isn't installed. A note effect and a plugin aren't given bends.
    fn plays(&self, node: &FNode) -> Option<bool> {
        Some(match &node.op {
            FOp::Poly { voice, .. } => self.voice_plays(voice),
            FOp::Kernel { kernel, .. } => !node.is_note_effect() && self.follows(kernel),
            FOp::Plugin { plugin, .. } => {
                self.packages.plugin_info(plugin)?;
                false
            }
            _ => false,
        })
    }

    /// Whether kernel `id` says it follows a bend (ABI-16).
    fn follows(&self, id: &str) -> bool {
        self.packages.kernel(id).is_some_and(|k| k.bends)
    }

    /// Whether the note's pitch, or its bend, reaches the voice's sound through what follows it.
    fn voice_plays(&self, voice: &Voice) -> bool {
        let mut bent = vec![false; voice.nodes.len()];
        loop {
            let mut more = false;
            for &i in voice.order.iter().filter(|i| !bent[**i]).collect::<Vec<_>>() {
                let reached = match &voice.nodes[i].op {
                    FOp::NoteField(f) => matches!(f, NoteField::Pitch | NoteField::Bend),
                    FOp::Kernel { kernel, .. } if !self.follows(kernel) => false,
                    FOp::Feedback { input, .. } => bent[input.node],
                    op => op.deps().iter().any(|d| bent[*d]),
                };
                bent[i] = reached;
                more |= reached;
            }
            if !more {
                return bent[voice.out.node];
            }
        }
    }

    /// The name the app shows for what `node` is part of, and whether it is a note effect: its
    /// component's label, its plugin's name, its kernel's id, or for a track's own voice, plain words.
    fn name(&self, node: &FNode) -> (String, bool) {
        let chain = self.module_of(node).map(|at| self.chain(at, node)).unwrap_or_default();
        if let Some((_, d)) = self.component(&chain) {
            return (d.label.clone(), d.output.as_ref().is_some_and(|o| o.kind == PortKind::Notes));
        }
        match &node.op {
            FOp::Kernel { kernel, .. } => (kernel.clone(), node.is_note_effect()),
            FOp::Plugin { plugin, .. } => (self.packages.plugin_info(plugin).map_or(plugin.clone(), |i| i.found.name.clone()), false),
            _ => ("the voice in its code".into(), false),
        }
    }

    /// The component that takes the notes of the frames around a node, outermost first: a pack's,
    /// which is one thing whatever it is made of, before the song's own, which may call several.
    fn component(&self, chain: &[(u32, &Frame)]) -> Option<(u32, &Descriptor)> {
        let mut taking = chain.iter().filter_map(|(i, f)| {
            let id = f.component.as_deref()?;
            let d = self.components.get(id)?;
            d.inputs.iter().any(|i| i.kind == PortKind::Notes).then_some((*i, id, &**d))
        });
        let first = taking.clone().next();
        taking.find(|(_, id, _)| id.contains(':')).or(first).map(|(i, _, d)| (i, d))
    }

    /// `node` as its module's code made it.
    fn made(&self, module: usize, node: &FNode) -> Option<&Node> {
        let m = &self.ir.modules[module];
        let id = node.name.strip_prefix(&m.key).and_then(|r| r.strip_prefix('/')).unwrap_or(&node.name);
        m.nodes.iter().find(|n| n.id == id)
    }

    /// The refs by which `node` takes the lane's node `from`: two when the code names it twice.
    fn wires(&self, module: usize, node: &FNode, from: usize) -> Vec<&str> {
        let refs: Vec<&str> = match self.made(module, node).map(|n| &n.op) {
            Some(Op::Poly { events, .. }) => vec![events],
            Some(Op::Kernel { inputs, .. } | Op::Plugin { inputs, .. }) => inputs.values().map(String::as_str).collect(),
            _ => vec![],
        };
        refs.into_iter().filter(|r| self.lane_at(&self.ir.modules[module], r) == Some(from)).collect()
    }

    /// The frames `node` was made in, outermost first, each with its index.
    fn chain(&self, module: usize, node: &FNode) -> Vec<(u32, &Frame)> {
        let m = &self.ir.modules[module];
        let frame = self.made(module, node).and_then(|n| n.frame);
        m.chain(frame).into_iter().filter_map(|f| m.frames.iter().position(|g| std::ptr::eq(f, g)).map(|i| (i as u32, f))).collect()
    }

    fn module_of(&self, node: &FNode) -> Option<usize> {
        self.ir.modules.iter().position(|m| m.key == node.module)
    }

    /// The lane's node the ref `r` of module `m` reads, through the exports of other modules.
    fn lane_at(&self, m: &Module, r: &str) -> Option<usize> {
        let (mut m, mut r) = (m, r);
        // The checker refused imports that go round in a circle.
        loop {
            let (id, _) = split_ref(r);
            match &m.nodes.iter().find(|n| n.id == id)?.op {
                Op::Import { module, export } => {
                    m = self.ir.modules.iter().find(|m| m.key == *module)?;
                    r = m.exports.get(export)?;
                }
                _ => {
                    let name = format!("{}/{id}", m.key);
                    return self.flat.nodes.iter().position(|n| n.name == name);
                }
            }
        }
    }
}
