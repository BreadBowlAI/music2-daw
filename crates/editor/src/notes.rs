//! Lane edits: a notes lane's clips, as the piano roll and the timeline change them (WRITE-10:
//! `Confined { lanes }`).
//!
//! The client sends the whole lane, planned at a revision; the lane's file at that revision is
//! the Tx's base (the step 6 design's 12). A lane whose every clip has its own valid id is edited
//! by a `Clips` op putting each clip whose canonical line changed and deleting the ids gone, so
//! an outside change to another clip merges and one to the same clip is a conflict naming it
//! (WRITE-3). A lane with an anonymous, invalid-id or repeated clip has no address for its clips,
//! so it is written whole, and so is a lane file that isn't there yet. Clips given without an id
//! get one derived from the Tx's id (FMT-11). The file is in its canonical form, by `core/song`'s
//! writer (FMT-5, FMT-8a), so a change diffs as what it is. The planner asserts the candidate
//! reads every clip the edit put exactly as written, and none it deleted.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use m2_ir::Kind;
use m2_session::Session;
use m2_song::lane::{note_order, number, number_order, pitch_name};
use m2_song::tx::{Base, Confined, Expect, Op, Payload, TxPath};
use m2_song::{Arrangement, ClipId, DataPath, LaneAddr, LaneData, LaneKind, Note, NoteClip, canonical};

use crate::plan;
use crate::{EditError, Edited, ready};

/// Each clip by id, for the clips that have one (of an id written twice, the last, as a map
/// keeps it). Two clips are equal exactly when their canonical lines are: every number compares as
/// it is written, `-0` as `0`, and a pitch's name stands for one pitch (WRITE-3).
fn by_id(clips: &[NoteClip]) -> BTreeMap<&str, &NoteClip> {
    clips.iter().filter_map(|c| Some((c.id.as_deref()?, c))).collect()
}

/// A notes lane's clips; none for data of another kind.
fn notes_of(d: &LaneData) -> &[NoteClip] {
    match d {
        LaneData::Notes(c) => c,
        _ => &[],
    }
}

/// Replace the clips of `module`'s notes lane `lane`, as edited at revision `at`. Clips are
/// written in order of start and id, and each clip's notes in order of start and pitch.
pub fn write_notes(s: &mut Session, at: u64, module: &str, lane: &str, clips: &[NoteClip]) -> Result<Edited, EditError> {
    ready(s)?;
    let rev = s.accepted();
    let m = rev.compiled.ir.modules.iter().find(|m| m.key == module).ok_or_else(|| EditError::NotFound(module.to_string()))?;
    let decl = m.lanes.iter().find(|l| l.key == lane).ok_or_else(|| EditError::NotFound(format!("lane `{lane}` of {module}")))?;
    match decl.kind {
        Kind::Events(_) => {}
        Kind::Control(_) => return Err(EditError::Rejected(format!("`{lane}` is an automation lane, not a notes lane"))),
        Kind::Audio(_) => return Err(EditError::Rejected(format!("`{lane}` is an audio lane, not a notes lane"))),
    }
    let addr = LaneAddr::new(module, lane).map_err(EditError::Rejected)?;
    let file = file(&addr);
    let shown = DataPath::lane(&addr).to_string();
    // A file that doesn't read plays the data the lane had before (FMT-9), which is what the
    // edit was made on: writing it would replace the file's newer text with that old copy.
    if let Some(d) = rev.compiled.problems.iter().find(|d| d.src.as_deref() == Some(&shown) && d.code.starts_with("lane.")) {
        return Err(EditError::Rejected(format!(
            "{shown} doesn't read as the lane right now, so the notes shown are the ones it played before; fix the file first ({})",
            d.code
        )));
    }
    // The lane's file as the edit was planned on it.
    // Notes sit by beats: another's change that moved beats since makes these other music (AGENT-2).
    if at < rev.number {
        crate::beats_since(s, at, &shown)?;
    }
    let planned_on = s.snapshot(at).ok_or_else(|| EditError::stale(s, at, &shown))?;
    let mut base = planned_on.files.get(&file).cloned();
    let now = rev.snapshot.files.get(&file).cloned();
    // Changed since only by the window that asks: its own writes are what it made these from.
    if base != now && at < rev.number && s.only_own_since(at, &shown) {
        base = now.clone();
    }
    if base.is_none()
        && now.is_none()
        && let Some(by) = rev.snapshot.taken(&file)
    {
        return Err(EditError::Rejected(crate::data::there_already(&file, &by)));
    }
    let id = m2_song::tx::random_id();
    let old = match rev.compiled.data.lane(module, lane).map(|d| &**d) {
        Some(LaneData::Notes(c)) => c.clone(),
        _ => vec![],
    };
    let clips = tidy(&waiting_kept(clips, &old), &addr, &id)?;
    let new = LaneData::Notes(clips.clone());
    let text = canonical(&new);
    let same = || {
        let same = "no change".to_string();
        Ok(Edited { revision: s.accepted().number, file: file.display().to_string(), before: same.clone(), after: same })
    };
    if now.as_deref() == Some(text.as_str()) {
        return same();
    }
    let (before, after) = describe(&old, &clips, &rev.project.arrangement);
    let path = TxPath::lane(&addr);
    // The text the accepted revision read is that read, shared: a client planned on an older
    // revision whose file differs is the one parsed (PLANE-1).
    let was = match &base {
        Some(t) => Some(match rev.compiled.data.parsed(&addr, &LaneKind::Notes, t) {
            Some(d) => d.clone(),
            None => Arc::new(LaneData::read(t, &LaneKind::Notes).map_err(|_| EditError::stale(s, at, &shown))?),
        }),
        None => None,
    };
    let wrote = by_id(&clips);
    // Put and deleted by id where every clip has an address; else the whole lane.
    let (op, put, gone) = match &was {
        Some(was) if was.addressable() => {
            let old = by_id(notes_of(was));
            let put: Vec<String> = wrote.iter().filter(|(id, c)| old.get(*id) != Some(c)).map(|(id, _)| id.to_string()).collect();
            let gone: Vec<String> = old.keys().filter(|id| !wrote.contains_key(*id)).map(|id| id.to_string()).collect();
            if put.is_empty() && gone.is_empty() {
                return same();
            }
            let line = |id: &String| new.lines_of(id).pop().expect("a clip put is in the lane");
            let values = put.iter().map(|id| serde_json::from_str(&line(id)).expect("a canonical line is JSON")).collect();
            (Op::Clips { lane: addr.clone(), put: values, delete: gone.clone() }, put, gone)
        }
        _ => {
            let put = wrote.keys().map(|id| id.to_string()).collect();
            let gone = was.as_ref().map(|w| by_id(notes_of(w)).into_keys().map(str::to_string).collect()).unwrap_or_default();
            (Op::Write { file: path.clone(), bytes: Payload::Text(text.clone().into()) }, put, gone)
        }
    };
    let lanes = Expect::Confined(Confined { lanes: vec![addr.clone()], ..Confined::default() });
    let mut tx = plan::planned(s, (before.clone(), after.clone()), vec![op], lanes);
    tx.id = id;
    // Based on the text it was planned on: the accepted one's, hashed already, unless older (or
    // not UTF-8, which `planned` bases on its bytes).
    if base.as_deref() != now.as_deref() || rev.snapshot.not_utf8.contains_key(&file) {
        tx.base.insert(path, base.as_deref().map_or(Base::Absent, Base::text));
    }
    plan::run(s, tx, |_, checked| {
        // The planner's assertion: every clip it put reads as written, and none it deleted is
        // left; nothing but this lane's data changes (`Confined`).
        let lane = checked.candidate().compiled.data.lane(module, lane);
        let read = lane.map(|d| by_id(notes_of(d))).unwrap_or_default();
        let there = |id: &str| lane.is_some_and(|d| d.clips_with(id) > 0);
        let kept = put.iter().all(|id| read.get(id.as_str()) == wrote.get(id.as_str()))
            && gone.iter().all(|id| wrote.contains_key(id.as_str()) || !there(id));
        match kept {
            true => Ok(()),
            false => Err(EditError::Rejected(format!("writing {} would change more than the lane's notes", file.display()))),
        }
    })
    .map(|done| Edited { revision: done.number, file: file.display().to_string(), before, after })
    .map_err(|e| match e {
        // Changed since the window drew it: by whom, when a step says (AGENT-2).
        EditError::Changed(mut files) => {
            if let Some(by) = s.changed_by(at, &shown) {
                for f in files.iter_mut().filter(|f| f.file == shown && f.clip.is_none()) {
                    f.why = Some(format!("changed since the edit was planned: {}", crate::changed_it(&by)));
                }
            }
            EditError::Changed(files)
        }
        e => e,
    })
}

/// Where a lane is written: `data/<module>/<lane>.json`, as `DataPath` spells it.
pub fn file(addr: &LaneAddr) -> PathBuf {
    DataPath::lane(addr).path()
}

/// `clips` as a window that doesn't know of versions sends them, with the versions that wait in
/// the lane's clips `old` (VER-4): a clip sent without versions that has the id of a clip with
/// some keeps them. Only the first clip of an id is that clip; a copy after it is a new one
/// (FMT-12). A clip sent with versions is left as sent.
fn waiting_kept(clips: &[NoteClip], old: &[NoteClip]) -> Vec<NoteClip> {
    let mut seen = BTreeSet::new();
    let mut clips = clips.to_vec();
    for c in &mut clips {
        let Some(id) = c.id.as_deref() else { continue };
        if seen.insert(id.to_string())
            && c.versions.is_empty()
            && let Some(was) = old.iter().find(|o| o.id.as_deref() == Some(id))
        {
            c.versions = was.versions.clone();
        }
    }
    clips
}

/// The clips as they are written: checked, each with an id, in canonical order.
fn tidy(clips: &[NoteClip], addr: &LaneAddr, tx: &str) -> Result<Vec<NoteClip>, EditError> {
    let mut clips = clips.to_vec();
    for c in &clips {
        if !(c.start.is_finite() && c.start >= 0.0 && c.length.is_finite() && c.length > 0.0) {
            return Err(EditError::Rejected(format!("a clip starts at 0 or later and lasts a while, not at {} for {}", c.start, c.length)));
        }
        for n in &c.notes {
            if ![n.pitch, n.start, n.length, n.velocity].iter().all(|x| x.is_finite()) || n.length <= 0.0 || n.velocity < 0.0 {
                return Err(EditError::Rejected(format!(
                    "a note needs a pitch, a start, a length above 0 and a velocity of 0 or more, not {n:?}"
                )));
            }
        }
        if c.versions.is_empty() {
            continue;
        }
        m2_song::lane::versions_fit(&c.versions).map_err(|why| EditError::Rejected(format!("a clip's versions don't fit: {why}")))?;
        for v in c.versions.iter().filter_map(|v| v.notes.as_ref()) {
            crate::clips::notes_fit(v)?;
        }
    }
    // A clip keeps its id. A new clip, or a copy that came with the id of a clip before it, gets
    // one of its own, derived from the Tx's id, which a builder outside a sandbox draws at random
    // (FMT-11, FMT-12).
    let mut taken = BTreeSet::new();
    let fresh: Vec<bool> =
        clips.iter().map(|c| !c.id.as_deref().is_some_and(|i| ClipId::valid(i) && taken.insert(i.to_string()))).collect();
    let mut n = 0;
    for (c, _) in clips.iter_mut().zip(fresh).filter(|(_, fresh)| *fresh) {
        let id = loop {
            let id = ClipId::derive(tx, addr, n);
            n += 1;
            if taken.insert(id.clone()) {
                break id;
            }
        };
        c.id = Some(id);
    }
    let mut data = LaneData::Notes(clips);
    data.sort();
    let LaneData::Notes(clips) = data else { unreachable!("sorted in place") };
    Ok(clips)
}

/// `bar 2 beat 3`, counted from 1, in the arrangement's meter.
pub fn place(arrangement: &Arrangement, beat: f64) -> String {
    let (bar, at) = arrangement.bar_at(beat);
    format!("bar {} beat {}", bar + 1, number(at + 1.0))
}

/// Where a clip or a marker is: `bar 9`, or as [`place`] says it, `bar 9 beat 2.5`, off a bar line.
pub fn clip_place(arrangement: &Arrangement, beat: f64) -> String {
    match arrangement.bar_at(beat) {
        (bar, into) if into.abs() < 1e-6 => format!("bar {}", bar + 1),
        _ => place(arrangement, beat),
    }
}

/// A lane's clips before and after an edit that changed which clips it has (AGENT-27), from how
/// many it had and has, and the spans (`start`, `length`, in beats) only one side has: clips added
/// to a lane that had some say how many it had and has, and which were added; taken from a lane
/// that keeps some, the same; otherwise the clips only each side has, by their beat where their
/// bars read the same.
pub(crate) fn clips_said(had: usize, has: usize, gone: &[(f64, f64)], new: &[(f64, f64)], arrangement: &Arrangement) -> (String, String) {
    let count = |n: usize| match n {
        0 => "no clip".to_string(),
        1 => "1 clip".to_string(),
        n => format!("{n} clips"),
    };
    let clip = |at: String, (start, length): (f64, f64)| {
        let bars = length / arrangement.meter_at(start).bar();
        format!("clip at {at} ({} {})", number(bars), if bars == 1.0 { "bar" } else { "bars" })
    };
    let listed = |spans: &[(f64, f64)]| match spans {
        [] => "no clip".to_string(),
        [one] => clip(format!("bar {}", arrangement.bar_at(one.0).0 + 1), *one),
        cs => format!("{} clips", cs.len()),
    };
    // The same, by the beat the first of them starts on.
    let placed = |spans: &[(f64, f64)]| match spans {
        [one] => clip(clip_place(arrangement, one.0), *one),
        cs => format!("{} from {}", listed(cs), clip_place(arrangement, cs.iter().map(|c| c.0).fold(f64::INFINITY, f64::min))),
    };
    // A clip by its place, else how many: "clip at bar 9 (1 bar) added", "2 added".
    let which = |spans: &[(f64, f64)]| if spans.len() == 1 { listed(spans) } else { spans.len().to_string() };
    let (was, mut is) = match (gone.is_empty(), new.is_empty()) {
        (true, false) if had > 0 => (count(had), format!("{}, {} added", count(has), which(new))),
        (false, true) if has > 0 => (count(had), format!("{}, {} taken out", count(has), which(gone))),
        // One more, or one less, right where another is.
        (true, true) => (count(had), count(has)),
        _ if listed(gone) != listed(new) => (listed(gone), listed(new)),
        _ => (placed(gone), placed(new)),
    };
    if was == is {
        is += ", changed";
    }
    (was, is)
}

/// What an edit of a lane changed, to show it and its undo: the clips or notes only one
/// side has. `C4 at bar 1 beat 2` → `D4 at bar 1 beat 4`; `no clip` → `clip at bar 10 (1 bar)`.
pub fn describe(before: &[NoteClip], after: &[NoteClip], arrangement: &Arrangement) -> (String, String) {
    let span = |c: &NoteClip| (c.start, c.length);
    let by_span = |a: &NoteClip, b: &NoteClip| number_order(a.start, b.start).then(number_order(a.length, b.length));
    let sorted = |cs: &[NoteClip]| {
        let mut cs = cs.to_vec();
        cs.sort_by(by_span);
        cs
    };
    let (before, after) = (sorted(before), sorted(after));
    if !before.iter().map(span).eq(after.iter().map(span)) {
        let only = |a: &[NoteClip], b: &[NoteClip]| -> Vec<(f64, f64)> {
            a.iter().filter(|c| !b.iter().any(|d| span(d) == span(c))).map(span).collect()
        };
        return clips_said(before.len(), after.len(), &only(&before, &after), &only(&after, &before), arrangement);
    }
    // The same clips: the notes only one side has, where they play.
    let (mut gone, mut new, mut rest) = (vec![], vec![], after.as_slice());
    for was in before.chunk_by(|a, b| by_span(a, b).is_eq()) {
        let (is, more) = rest.split_at(was.len());
        let placed = |ns: Vec<Note>| ns.into_iter().map(|n| (was[0].start, n));
        let (only_was, only_is) = only_notes(was, is);
        gone.extend(placed(only_was));
        new.extend(placed(only_is));
        rest = more;
    }
    if gone.is_empty() && new.is_empty() {
        // What the lane plays is what it played: only its clips may have changed.
        let text = |cs: &[NoteClip]| canonical(&LaneData::Notes(cs.to_vec()));
        if text(&before) != text(&after) {
            return clips_said(before.len(), after.len(), &[], &[], arrangement);
        }
    }
    let at = |(start, n): &(f64, Note)| {
        format!("{} at {}", pitch_name(n.pitch).unwrap_or_else(|| number(n.pitch)), place(arrangement, start + n.start))
    };
    // Notes that changed among others the clips keep are said as so many of all: "8 of 9 notes",
    // never as if the clips held 8 (the dogfood test's request 6).
    let replaced = !gone.is_empty() && !new.is_empty();
    let list = |ns: &[(f64, Note)], clips: &[NoteClip]| {
        let all: usize = clips.iter().map(|c| c.notes.len()).sum();
        match ns {
            [] => "no note".to_string(),
            [n] => at(n),
            ns if replaced && ns.len() < all => format!("{} of {all} notes", ns.len()),
            ns => format!("{} notes", ns.len()),
        }
    };
    let (mut was, mut is) = (list(&gone, &before), list(&new, &after));
    if let ([(_, a)], [(_, b)]) = (gone.as_slice(), new.as_slice())
        && was == is
    {
        // The same note, longer or louder.
        if a.length != b.length {
            was += &format!(", {} beats long", number(a.length));
            is += &format!(", {} beats long", number(b.length));
        }
        if a.velocity != b.velocity {
            was += &format!(", velocity {}%", number((a.velocity * 100.0).round()));
            is += &format!(", velocity {}%", number((b.velocity * 100.0).round()));
        }
        if a.bend != b.bend {
            let (x, y) = (bent(&a.bend), bent(&b.bend));
            is += &format!(", {y}{}", if x == y { ", changed" } else { "" });
            was += &format!(", {x}");
        }
    } else if gone.len() > 1 && was == is {
        // As many notes either side ("4 notes"): what tells them apart, so the two sides never read
        // the same when something changed (the page names an undo step only then).
        let (x, y) = apart(&gone, &new, arrangement);
        was += &x;
        is += &y;
    }
    if was == is && !gone.is_empty() {
        is += ", changed";
    }
    (was, is)
}

/// The notes only `before` has and those only `after` has, of clips of one start and one length, each
/// as often as it is there (AGENT-27). A clip is compared with the one of its id. The clips no id
/// tells apart, as a write gives one without an id its own, are compared as one clip with all their
/// notes: they play together, so what is there more or less is what changed, and nothing has to guess
/// which clip was which.
fn only_notes(before: &[NoteClip], after: &[NoteClip]) -> (Vec<Note>, Vec<Note>) {
    let mut clips_of: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
    for (side, cs) in [before, after].into_iter().enumerate() {
        cs.iter().filter_map(|c| c.id.as_deref()).for_each(|id| clips_of.entry(id).or_default()[side] += 1);
    }
    let mut groups: BTreeMap<Option<&str>, [Vec<&Note>; 2]> = BTreeMap::new();
    for (side, cs) in [before, after].into_iter().enumerate() {
        for c in cs {
            let id = c.id.as_deref().filter(|id| clips_of[id] == [1, 1]);
            groups.entry(id).or_default()[side].extend(&c.notes);
        }
    }
    // Both in order, so each note of `a` finds its like in `b`, if one is left for it, in one pass.
    let only = |a: &[&Note], b: &[&Note]| -> Vec<Note> {
        let mut b = b.iter().peekable();
        let mut has = |n: &Note| {
            while b.next_if(|m| note_order(m, n).is_lt()).is_some() {}
            b.next_if(|m| note_order(m, n).is_eq()).is_some()
        };
        a.iter().filter(|n| !has(n)).map(|n| (*n).clone()).collect()
    };
    let (mut gone, mut new) = (vec![], vec![]);
    for [mut was, mut is] in groups.into_values() {
        was.sort_by(|a, b| note_order(a, b));
        is.sort_by(|a, b| note_order(a, b));
        gone.extend(only(&was, &is));
        new.extend(only(&is, &was));
    }
    (gone, new)
}

/// A note and where its clip starts.
type Placed = (f64, Note);
/// Something about some notes, in words.
type Summary<'a> = dyn Fn(&[Placed]) -> String + 'a;

/// A note's bend in words: how far it goes, by its point furthest from the note's pitch (FMT-26).
fn bent(bend: &[(f64, f64)]) -> String {
    let far = bend.iter().map(|&(_, s)| s).fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a });
    match far {
        0.0 => "no bend".into(),
        f => format!("bent by {} semitone{}", number(f), if f.abs() == 1.0 { "" } else { "s" }),
    }
}

/// What tells two sets of notes apart, beside their count: their pitches, where the first plays,
/// their lengths, their velocities, how far they bend; the first of these that differs, or
/// `", changed"` after.
fn apart(a: &[Placed], b: &[Placed], arrangement: &Arrangement) -> (String, String) {
    let span = |ns: &[Placed], f: &dyn Fn(&Placed) -> f64| {
        let lo = ns.iter().map(f).fold(f64::INFINITY, f64::min);
        let hi = ns.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        (lo, hi)
    };
    let range =
        |(lo, hi): (f64, f64), show: &dyn Fn(f64) -> String| if lo == hi { show(lo) } else { format!("{} to {}", show(lo), show(hi)) };
    let pitches = |ns: &[Placed]| format!(", {}", range(span(ns, &|(_, n)| n.pitch), &|p| pitch_name(p).unwrap_or_else(|| number(p))));
    let first = |ns: &[Placed]| format!(" from {}", place(arrangement, span(ns, &|(s, n)| s + n.start).0));
    let lengths = |ns: &[Placed]| format!(", {} beats long", range(span(ns, &|(_, n)| n.length), &number));
    let velocities = |ns: &[Placed]| format!(", velocity {}%", range(span(ns, &|(_, n)| n.velocity), &|v| number((v * 100.0).round())));
    // Of all their bends, the one that goes furthest.
    let bends = |ns: &[Placed]| format!(", {}", bent(&ns.iter().flat_map(|(_, n)| n.bend.iter().copied()).collect::<Vec<_>>()));
    let sides: [&Summary<'_>; 5] = [&pitches, &first, &lengths, &velocities, &bends];
    sides.iter().map(|f| (f(a), f(b))).find(|(x, y)| x != y).unwrap_or_else(|| (String::new(), ", changed".into()))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use m2_runtime::PackageSet;
    use m2_session::Session;
    use m2_song::{Note, Tempo};

    use super::*;
    use crate::Gestures;

    struct Fixture(PathBuf);

    impl Fixture {
        fn empty() -> Self {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!("m2-lanes-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        /// A copy of the stable first-song fixture.
        fn first_song() -> Self {
            fn copy(from: &Path, to: &Path) {
                std::fs::create_dir_all(to).unwrap();
                for e in std::fs::read_dir(from).unwrap().flatten() {
                    let (f, t) = (e.path(), to.join(e.file_name()));
                    if f.is_dir() { copy(&f, &t) } else { std::fs::copy(&f, &t).map(drop).unwrap() }
                }
            }
            let fixture = Self::empty();
            copy(&crate::testing::fixtures().join("first-song"), &fixture.0);
            fixture
        }

        fn write(&self, name: &str, text: &str) {
            let p = self.0.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }

        fn read(&self, name: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(name)).ok()
        }

        fn open(&self) -> Session {
            let mut packages = PackageSet::default().with_store(m2_song::pack::test_store());
            packages.load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std")).unwrap();
            Session::open(&self.0, packages).unwrap_or_else(|d| panic!("{d:?}"))
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn note(pitch: f64, start: f64, length: f64, velocity: f64) -> Note {
        Note { pitch, start, length, velocity, bend: vec![] }
    }

    // AGENT-27: clips added beside a lane's own say how many it had and has; taken from a lane that
    // keeps some, the same; otherwise the clips only one side has, as they were said.
    #[test]
    fn clips_added_beside_others_say_how_many_the_lane_had_and_has() {
        let arr = Arrangement::default();
        let at = |start: f64| NoteClip { id: None, other_id: None, versions: vec![], start, length: 4.0, notes: vec![] };
        let (two, four) = (vec![at(0.0), at(4.0)], vec![at(0.0), at(4.0), at(8.0), at(12.0)]);
        let said = |a: &[NoteClip], b: &[NoteClip]| {
            let (x, y) = describe(a, b, &arr);
            format!("{x} → {y}")
        };
        assert_eq!(said(&two, &four), "2 clips → 4 clips, 2 added");
        assert_eq!(said(&two[..1], &two), "1 clip → 2 clips, clip at bar 2 (1 bar) added");
        assert_eq!(said(&four, &four[..3]), "4 clips → 3 clips, clip at bar 4 (1 bar) taken out");
        assert_eq!(said(&four, &two), "4 clips → 2 clips, 2 taken out");
        assert_eq!(said(&[], &two), "no clip → 2 clips", "a lane that had none");
        assert_eq!(said(&two, &[]), "2 clips → no clip", "a lane that keeps none");
        assert_eq!(said(&two[..1], &[at(8.0)]), "clip at bar 1 (1 bar) → clip at bar 3 (1 bar)", "each side its own");
    }

    // AGENT-27: clips whose bars read the same on both sides say the beat they start on, so an edit
    // never reads as if it had changed nothing.
    #[test]
    fn clips_moved_inside_a_bar_say_their_beat() {
        let arr = Arrangement::default();
        let at = |start: f64, length: f64| NoteClip { id: None, other_id: None, versions: vec![], start, length, notes: vec![] };
        let said = |a: &[NoteClip], b: &[NoteClip]| {
            let (x, y) = describe(a, b, &arr);
            format!("{x} → {y}")
        };
        assert_eq!(said(&[at(4.0, 6.0)], &[at(4.5, 6.0)]), "clip at bar 2 (1.5 bars) → clip at bar 2 beat 1.5 (1.5 bars)");
        assert_eq!(said(&[at(4.5, 4.0)], &[at(5.0, 4.0)]), "clip at bar 2 beat 1.5 (1 bar) → clip at bar 2 beat 2 (1 bar)");
        let two = |by: f64| [at(4.0 + by, 1.0), at(6.0 + by, 1.0)];
        assert_eq!(said(&two(0.0), &two(0.5)), "2 clips from bar 2 → 2 clips from bar 2 beat 1.5");
        assert_eq!(said(&two(0.0), &two(4.0)), "2 clips from bar 2 → 2 clips from bar 3", "and moved by bars, as many");
        assert_eq!(
            said(&two(0.0), &[at(4.0, 2.0), at(6.0, 2.0)]),
            "2 clips from bar 2 → 2 clips from bar 2, changed",
            "longer, where they were"
        );
        assert_eq!(said(&[at(4.0, 4.0)], &[at(4.0, 4.0), at(4.0, 4.0)]), "1 clip → 2 clips", "a copy right on the clip");
    }

    fn clips(s: &Session, module: &str, lane: &str) -> Vec<NoteClip> {
        match s.accepted().compiled.data.lane(module, lane).map(|d| &**d) {
            Some(LaneData::Notes(c)) => c.clone(),
            _ => vec![],
        }
    }

    // FMT-5, FMT-8a: lanes are written by core/song's canonical writer, so a lane written back
    // unchanged is byte for byte what it was, and an edit changes only what changed.
    #[test]
    fn rewriting_a_lane_changes_only_what_changed() {
        let fixture = Fixture::first_song();
        let mut s = fixture.open();
        for (module, lane) in [("bass", "notes"), ("hats", "hits"), ("keys", "chords"), ("kick", "hits")] {
            let original = fixture.read(&format!("data/{module}/{lane}.json")).unwrap();
            assert_eq!(canonical(&LaneData::Notes(clips(&s, module, lane))), original, "{module}/{lane}");
        }
        let original = fixture.read("data/bass/notes.json").unwrap();
        let same = s.write_notes(1, "bass", "notes", &clips(&s, "bass", "notes")).unwrap();
        assert_eq!(
            (same.revision, same.after.as_str(), s.can_undo()),
            (1, "no change", false),
            "an edit that changes nothing writes nothing"
        );

        let mut edited = clips(&s, "bass", "notes");
        edited[0].notes[0].length = 0.75;
        let e = s.write_notes(1, "bass", "notes", &edited).unwrap();
        assert_eq!(
            (e.revision, e.file.as_str(), e.before.as_str(), e.after.as_str()),
            (2, "data/bass/notes.json", "A1 at bar 1 beat 1, 0.5 beats long", "A1 at bar 1 beat 1, 0.75 beats long")
        );
        let changed = fixture.read("data/bass/notes.json").unwrap();
        assert_eq!(changed.lines().filter(|l| !original.contains(*l)).count(), 1, "one note's line changed:\n{changed}");
        assert_eq!(clips(&s, "bass", "notes"), edited, "the accepted revision plays it");

        // Undo puts every byte back; redo writes the edit again.
        s.undo().unwrap();
        assert_eq!(fixture.read("data/bass/notes.json").unwrap(), original);
        s.redo().unwrap();
        assert_eq!(clips(&s, "bass", "notes"), edited);
    }

    #[test]
    fn a_new_clip_creates_the_lane_file_and_undoing_it_removes_the_file() {
        let fixture = Fixture::empty();
        fixture.write(
            "song.ts",
            "import { song, track } from \"@m2/core\";\nimport { drums } from \"@m2/drums\";\n\
             const k = track(\"kick\", ({ lane }) => drums.drum(lane.notes(\"hits\")));\nexport default song(() => k.out);\n",
        );
        fixture.write("music2.toml", crate::testing::MANIFEST);
        let mut s = fixture.open();
        assert!(fixture.read("data/kick/hits.json").is_none());
        // Given out of order, clips and notes are written in order; the new clip without an id
        // gets one (FMT-11), the other keeps its own.
        let written = [
            NoteClip {
                id: None,
                other_id: None,
                versions: vec![],
                start: 4.0,
                length: 4.0,
                notes: vec![note(24.0, 1.0, 0.25, 0.8), note(25.0, 0.0, 0.25, 1.0)],
            },
            NoteClip { id: Some("a1".into()), other_id: None, versions: vec![], start: 0.0, length: 2.0, notes: vec![] },
        ];
        let e = s.write_notes(1, "kick", "hits", &written).unwrap();
        assert_eq!((e.before.as_str(), e.after.as_str()), ("no clip", "2 clips"));
        let read = clips(&s, "kick", "hits");
        let id = read[1].id.clone().unwrap();
        assert!(ClipId::valid(&id) && id.len() == 8, "{id}");
        let expected = format!(
            "{{\"clips\": [\n  {{\"id\": \"a1\", \"start\": 0, \"length\": 2, \"notes\": []}},\n  {{\"id\": \"{id}\", \"start\": 4, \"length\": 4, \"notes\": [\n    \
             {{\"pitch\": \"C#1\", \"start\": 0, \"length\": 0.25, \"velocity\": 1}},\n    {{\"pitch\": \"C1\", \"start\": 1, \"length\": 0.25, \"velocity\": 0.8}}\n  ]}}\n]}}\n"
        );
        assert_eq!(fixture.read("data/kick/hits.json").unwrap(), expected);

        s.undo().unwrap();
        assert!(fixture.read("data/kick/hits.json").is_none(), "the file the edit created is gone");
        assert!(clips(&s, "kick", "hits").is_empty() && !s.refresh());
        s.redo().unwrap();
        assert_eq!(fixture.read("data/kick/hits.json").unwrap(), expected);

        // FMT-12: a copy that comes with another clip's id gets one of its own; the first keeps it.
        let mut copied = clips(&s, "kick", "hits");
        copied.push(NoteClip { start: 8.0, ..copied[0].clone() });
        s.write_notes(s.accepted().number, "kick", "hits", &copied).unwrap();
        let ids: Vec<String> = clips(&s, "kick", "hits").into_iter().map(|c| c.id.unwrap()).collect();
        assert_eq!((ids.len(), &ids[..2]), (3, &["a1".to_string(), id.clone()][..]));
        assert!(!ids[..2].contains(&ids[2]) && ClipId::valid(&ids[2]), "{ids:?}");

        // Emptied, the lane keeps its file.
        s.write_notes(s.accepted().number, "kick", "hits", &[]).unwrap();
        assert_eq!(fixture.read("data/kick/hits.json").unwrap(), "{\"clips\": []}\n");
    }

    #[test]
    fn only_a_declared_notes_lane_can_be_written() {
        let fixture = Fixture::first_song();
        let mut s = fixture.open();
        let before = fixture.read("data/bass/cutoff.json").unwrap();
        let one =
            [NoteClip { id: None, other_id: None, versions: vec![], start: 0.0, length: 4.0, notes: vec![note(45.0, 0.0, 1.0, 0.8)] }];
        assert!(matches!(s.write_notes(1, "bass", "cutoff", &one), Err(EditError::Rejected(why)) if why.contains("automation lane")));
        assert!(matches!(s.write_notes(1, "bass", "melody", &one), Err(EditError::NotFound(_))));
        assert!(matches!(s.write_notes(1, "nobody", "notes", &one), Err(EditError::NotFound(_))));
        let silent = [NoteClip { id: None, other_id: None, versions: vec![], start: 0.0, length: 0.0, notes: vec![] }];
        assert!(matches!(s.write_notes(1, "bass", "notes", &silent), Err(EditError::Rejected(_))));
        let bad =
            [NoteClip { id: None, other_id: None, versions: vec![], start: 0.0, length: 4.0, notes: vec![note(f64::NAN, 0.0, 1.0, 0.8)] }];
        assert!(matches!(s.write_notes(1, "bass", "notes", &bad), Err(EditError::Rejected(_))));
        assert_eq!(fixture.read("data/bass/cutoff.json").unwrap(), before);
        assert!(fixture.read("data/bass/melody.json").is_none());
        assert_eq!((s.accepted().number, s.can_undo()), (1, false));
    }

    // WRITE-3 (the step 6 design's 20.1): an edit planned on an older lane file is a `Clips` Tx
    // on that file: a change since to a clip it edits is never overwritten (a conflict naming the
    // clip, nor undone over); a change to another clip merges.
    #[test]
    fn an_edit_planned_before_the_lane_changed_is_refused() {
        let fixture = Fixture::first_song();
        let mut s = fixture.open();
        let mut edited = clips(&s, "bass", "notes");
        edited[0].notes[0].velocity = 0.5;

        // A save elsewhere doesn't touch the lane: the edit goes ahead.
        let song = fixture.read("song.ts").unwrap();
        fixture.write("song.ts", &format!("// Edited elsewhere.\n{song}"));
        assert!(s.refresh() && s.accepted().number == 2);
        s.write_notes(1, "bass", "notes", &edited).unwrap();
        assert!(fixture.read("data/bass/notes.json").unwrap().contains("\"velocity\": 0.5"));

        // A change to the same clip since revision 3 is never overwritten.
        let changed = fixture.read("data/bass/notes.json").unwrap().replacen("\"velocity\": 0.5", "\"velocity\": 0.25", 1);
        fixture.write("data/bass/notes.json", &changed);
        edited[0].notes[0].velocity = 1.0;
        let refused = s.write_notes(3, "bass", "notes", &edited);
        let clip = edited[0].id.clone();
        assert!(matches!(&refused, Err(EditError::Changed(files)) if files[0].clip == clip), "{refused:?}");
        assert_eq!(fixture.read("data/bass/notes.json").unwrap(), changed);
        // Nor undone over.
        assert!(s.undo().is_err());
        assert_eq!(fixture.read("data/bass/notes.json").unwrap(), changed);

        // A change to another clip merges with the edit.
        assert!(s.refresh());
        let mut two = clips(&s, "bass", "notes");
        two.push(NoteClip {
            id: Some("later".into()),
            other_id: None,
            versions: vec![],
            start: 64.0,
            length: 4.0,
            notes: vec![note(45.0, 0.0, 1.0, 0.8)],
        });
        s.write_notes(s.accepted().number, "bass", "notes", &two).unwrap();
        let at = s.accepted().number;
        let other = fixture.read("data/bass/notes.json").unwrap().replacen("\"start\": 64", "\"start\": 72", 1);
        fixture.write("data/bass/notes.json", &other);
        two[0].notes[0].velocity = 0.75;
        s.write_notes(at, "bass", "notes", &two).unwrap();
        let now = fixture.read("data/bass/notes.json").unwrap();
        assert!(now.contains("\"velocity\": 0.75") && now.contains("\"start\": 72"), "both changes: {now}");
    }

    // R6, FMT-12: a lane whose only clip has no id has no address for it, so an edit of one of
    // its notes writes the lane whole: exactly one clip, now with an id.
    #[test]
    fn a_note_edit_in_an_anonymous_clip_keeps_one_clip() {
        let fixture = Fixture::first_song();
        let text = fixture.read("data/bass/notes.json").unwrap();
        fixture.write("data/bass/notes.json", &text.replacen("\"id\": \"db9f9t5s\", ", "", 1));
        let mut s = fixture.open();
        let mut edited = clips(&s, "bass", "notes");
        assert_eq!((edited.len(), edited[0].id.as_deref()), (1, None));
        edited[0].notes[0].velocity = 0.5;
        s.write_notes(s.accepted().number, "bass", "notes", &edited).unwrap();
        let now = clips(&s, "bass", "notes");
        assert_eq!(now.len(), 1, "one clip, never a copy beside the old one");
        assert!(now[0].id.as_deref().is_some_and(ClipId::valid) && now[0].notes[0].velocity == 0.5, "{now:?}");
    }

    // WRITE-21, the step 6 gate: undoing a clip edit after an outside change to that clip is a
    // conflict naming the lane and the clip; after a change to another clip it goes ahead, and the
    // other clip keeps its change.
    #[test]
    fn undoing_a_clip_after_its_outside_change_conflicts() {
        let fixture = Fixture::first_song();
        let mut s = fixture.open();
        let mut two = clips(&s, "bass", "notes");
        two.push(NoteClip {
            id: Some("later".into()),
            other_id: None,
            versions: vec![],
            start: 64.0,
            length: 4.0,
            notes: vec![note(45.0, 0.0, 1.0, 0.8)],
        });
        s.write_notes(s.accepted().number, "bass", "notes", &two).unwrap();
        let mut moved = clips(&s, "bass", "notes");
        moved[0].notes[0].velocity = 0.5;
        s.write_notes(s.accepted().number, "bass", "notes", &moved).unwrap();
        // An outside writer changes the same clip.
        let file = fixture.read("data/bass/notes.json").unwrap();
        fixture.write("data/bass/notes.json", &file.replacen("\"velocity\": 0.5", "\"velocity\": 0.25", 1));
        assert!(s.refresh());
        assert!(!s.can_undo());
        let clip = moved[0].id.clone();
        match crate::undo(&mut s) {
            Err(EditError::Changed(files)) => {
                assert_eq!((files[0].file.as_str(), &files[0].clip), ("data/bass/notes.json", &clip));
                assert!(EditError::Changed(files).to_string().contains(&format!("clip `{}`", clip.unwrap())));
            }
            other => panic!("{other:?}"),
        }
        // Taken back, and another clip changed instead: undo goes ahead, and keeps that change.
        let other = file.replacen("\"start\": 64", "\"start\": 72", 1);
        fixture.write("data/bass/notes.json", &other);
        assert!(s.refresh());
        assert!(s.can_undo());
        crate::undo(&mut s).unwrap();
        let now = fixture.read("data/bass/notes.json").unwrap();
        assert!(!now.contains("\"velocity\": 0.5") && now.contains("\"start\": 72"), "{now}");
    }

    // FMT-9, WRITE-12: while a lane's file doesn't read, the lane plays the notes it had, and
    // those are what an edit in the app was made on. Writing them would replace someone's newer
    // text (an agent's new clip), so the edit is refused until the file reads.
    #[test]
    fn a_lane_whose_file_doesnt_read_is_never_written_over() {
        let fixture = Fixture::first_song();
        let mut s = fixture.open();
        let edited = |s: &Session| {
            let mut c = clips(s, "kick", "hits");
            c[0].notes[0].velocity = 0.5;
            c
        };
        let agent = fixture.read("data/kick/hits.json").unwrap().replacen(
            "\n]}",
            ",\n  {\"id\": \"agent001\", \"start\": 64, \"length\": 4, \"notes\": [{\"pitch\": \"C1\", \"start\": 0, \"length\": 1, \"velocty\": 1}]}\n]}",
            1,
        );
        fixture.write("data/kick/hits.json", &agent);
        assert!(s.refresh() && s.draft_errors.is_empty());
        assert_eq!(s.problems()[0].code, "lane.invalid");
        let refused = s.write_notes(s.accepted().number, "kick", "hits", &edited(&s));
        assert!(matches!(&refused, Err(EditError::Rejected(why)) if why.contains("fix the file first")), "{refused:?}");
        assert_eq!(fixture.read("data/kick/hits.json").unwrap(), agent, "the agent's edit is still there");
        // Once it reads, the lane is edited as it is now.
        fixture.write("data/kick/hits.json", &agent.replace("velocty", "velocity"));
        assert!(s.refresh() && s.problems().is_empty(), "{:?}", s.problems());
        s.write_notes(s.accepted().number, "kick", "hits", &edited(&s)).unwrap();
        assert!(fixture.read("data/kick/hits.json").unwrap().contains("agent001"));
    }

    // FMT-7, ID-1: a lane's folder in other capitals (`data/Bass`) isn't read, and on a disk that
    // ignores capitals a new file would go into it: the edit says so, on every disk alike,
    // instead of failing as if the file had changed.
    #[test]
    fn a_folder_in_other_capitals_is_named_not_written_into() {
        let fixture = Fixture::first_song();
        std::fs::rename(fixture.0.join("data/bass"), fixture.0.join("data/Bass")).unwrap();
        let mut s = fixture.open();
        assert!(s.problems().iter().any(|d| d.code == "file.unknown" && d.src.as_deref() == Some("data/Bass/notes.json")));
        let one =
            [NoteClip { id: None, other_id: None, versions: vec![], start: 0.0, length: 4.0, notes: vec![note(45.0, 0.0, 1.0, 0.8)] }];
        let refused = s.write_notes(1, "bass", "notes", &one);
        let why = match &refused {
            Err(EditError::Rejected(why)) => why,
            other => panic!("{other:?}"),
        };
        assert!(why.contains("data/Bass is there already") && why.contains("Rename it as its key is spelled"), "{why}");
        assert!(fixture.read("data/Bass/notes.json").is_some() && !s.can_undo());
    }

    #[test]
    fn every_lane_edit_of_a_long_session_can_be_undone_and_redone() {
        let fixture = Fixture::first_song();
        let mut s = fixture.open();
        let original = fixture.read("data/bass/notes.json").unwrap();
        // Far more edits than the session remembers revisions for.
        for i in 0..80 {
            let mut edited = clips(&s, "bass", "notes");
            edited[0].notes[0].velocity = f64::from(i + 5) / 100.0;
            s.write_notes(s.accepted().number, "bass", "notes", &edited).unwrap_or_else(|e| panic!("edit {i}: {e}"));
        }
        let last = fixture.read("data/bass/notes.json").unwrap();
        for i in 0..80 {
            assert!(s.can_undo(), "undo {i} is offered");
            s.undo().unwrap_or_else(|e| panic!("undo {i}: {e}"));
        }
        assert!(!s.can_undo());
        assert_eq!(fixture.read("data/bass/notes.json").unwrap(), original);
        for i in 0..80 {
            s.redo().unwrap_or_else(|e| panic!("redo {i}: {e}"));
        }
        assert_eq!(fixture.read("data/bass/notes.json").unwrap(), last);
    }

    #[test]
    fn a_save_from_the_code_editor_is_undone_in_turn_and_never_blocks_a_lane_undo() {
        let fixture = Fixture::first_song();
        let mut s = fixture.open();
        let (notes, song) = (fixture.read("data/keys/chords.json").unwrap(), fixture.read("song.ts").unwrap());
        let mut edited = clips(&s, "keys", "chords");
        edited[0].notes.push(note(72.0, 0.0, 1.0, 0.8));
        s.write_notes(1, "keys", "chords", &edited).unwrap();

        // The code editor saves another file: an edit made here, like any other (WRITE-2).
        let commented = song.replacen('\n', " // my first edit\n", 1);
        assert!(s.save(Path::new("song.ts"), Base::text(&song), &commented).unwrap().recorded);
        assert!(s.can_undo());
        let undone = s.undo().unwrap();
        assert_eq!(undone.file, "song.ts");
        assert!(undone.after.starts_with("// The root module") && undone.after.chars().count() <= 48, "{}", undone.after);
        assert_eq!(fixture.read("song.ts").unwrap(), song);
        // Then the notes, as the lane's own edit left them.
        assert!(s.can_undo());
        s.undo().unwrap();
        assert_eq!(fixture.read("data/keys/chords.json").unwrap(), notes);
        s.redo().unwrap();
        s.redo().unwrap();
        assert_eq!(fixture.read("song.ts").unwrap(), commented);

        // A save that doesn't compile isn't accepted, so there is nothing to record; neither
        // is a save that leaves the file as it was.
        s.save(Path::new("song.ts"), Base::text(&commented), "export default (").unwrap();
        assert!(!s.can_undo(), "nothing can be undone while the code doesn't compile");
        s.save(Path::new("song.ts"), Base::text("export default ("), &commented).unwrap();
        assert!(s.can_undo() && !s.can_redo());
        s.undo().unwrap();
        assert_eq!(fixture.read("song.ts").unwrap(), song, "the redone save is the latest change");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_planted_where_a_write_goes_first_is_never_written_through() {
        let fixture = Fixture::first_song();
        let outside = Fixture::empty();
        outside.write("victim.txt", "victim data\n");
        let mut s = fixture.open();
        // The old temporary name, and the first new one.
        for name in ["notes.m2tmp", &format!(".notes.json.{}-0.m2tmp", std::process::id())] {
            std::os::unix::fs::symlink(outside.0.join("victim.txt"), fixture.0.join("data/bass").join(name)).unwrap();
        }
        let mut edited = clips(&s, "bass", "notes");
        edited[0].notes[0].velocity = 0.5;
        s.write_notes(1, "bass", "notes", &edited).unwrap();
        assert_eq!(outside.read("victim.txt").unwrap(), "victim data\n");
        let file = fixture.0.join("data/bass/notes.json");
        assert!(!std::fs::symlink_metadata(&file).unwrap().file_type().is_symlink());
        assert!(fixture.read("data/bass/notes.json").unwrap().contains("\"velocity\": 0.5"));
    }

    #[test]
    fn an_edit_is_described_by_what_it_changed() {
        let clip =
            |start: f64, length: f64, notes: Vec<Note>| NoteClip { id: None, other_id: None, versions: vec![], start, length, notes };
        let c4 = note(60.0, 1.0, 0.25, 0.8);
        let one = [clip(4.0, 8.0, vec![c4.clone()])];
        let d = |a: &[NoteClip], b: &[NoteClip]| {
            let (x, y) = describe(a, b, &Arrangement::default());
            format!("{x} → {y}")
        };
        assert_eq!(d(&one, &[clip(4.0, 8.0, vec![note(62.0, 3.0, 0.25, 0.8)])]), "C4 at bar 2 beat 2 → D4 at bar 2 beat 4");
        assert_eq!(
            d(&one, &[clip(4.0, 8.0, vec![note(60.0, 1.0, 0.75, 0.5)])]),
            "C4 at bar 2 beat 2, 0.25 beats long, velocity 80% → C4 at bar 2 beat 2, 0.75 beats long, velocity 50%"
        );
        assert_eq!(d(&one, &[clip(4.0, 8.0, vec![])]), "C4 at bar 2 beat 2 → no note");
        assert_eq!(
            d(&one, &[clip(4.0, 8.0, vec![c4.clone(), note(60.0, 1.5, 0.25, 0.8), note(64.0, 1.5, 0.25, 0.8)])]),
            "no note → 2 notes"
        );
        // As many notes either side: what tells them apart, never the same words (the page names
        // an undo step only when the two sides differ).
        let run = |f: &dyn Fn(usize) -> Note| [clip(4.0, 8.0, (0..4).map(f).collect())];
        let plain = run(&|k| note(33.0 + k as f64, k as f64 * 0.25, 0.25, 0.8));
        assert_eq!(d(&plain, &run(&|k| note(45.0 + k as f64, k as f64 * 0.25, 0.25, 0.8))), "4 notes, A1 to C2 → 4 notes, A2 to C3");
        assert_eq!(
            d(&plain, &run(&|k| note(33.0 + k as f64, k as f64 * 0.25 + 0.5, 0.25, 0.8))),
            "4 notes from bar 2 beat 1 → 4 notes from bar 2 beat 1.5"
        );
        assert_eq!(
            d(&plain, &run(&|k| note(33.0 + k as f64, k as f64 * 0.25, 1.0 - k as f64 * 0.25, 0.8))),
            "3 of 4 notes, 0.25 beats long → 3 of 4 notes, 0.5 to 1 beats long"
        );
        let louder = run(&|k| note(33.0 + k as f64, k as f64 * 0.25, 0.25, 0.9));
        assert_eq!(d(&plain, &louder), "4 notes, velocity 80% → 4 notes, velocity 90%");
        let swapped = |a: f64, b: f64| run(&|k| note(33.0 + k as f64, k as f64 * 0.25, 0.25, if k % 2 == 0 { a } else { b }));
        assert_eq!(d(&swapped(0.5, 0.8), &swapped(0.8, 0.5)), "4 notes → 4 notes, changed");
        assert_eq!(d(&[], &one), "no clip → clip at bar 2 (2 bars)");
        assert_eq!(d(&one, &[clip(36.0, 8.0, vec![c4.clone()])]), "clip at bar 2 (2 bars) → clip at bar 10 (2 bars)");
        assert_eq!(d(&one, &[clip(4.0, 4.0, vec![c4])]), "clip at bar 2 (2 bars) → clip at bar 2 (1 bar)");
    }

    /// What `describe` says of an edit, as `before → after`.
    fn said(before: &[NoteClip], after: &[NoteClip]) -> String {
        let (x, y) = describe(before, after, &Arrangement::default());
        format!("{x} → {y}")
    }

    // AGENT-27, FMT-8a: a clip at `-0` starts at beat 0, so an edit is said as it is with every zero a
    // plain one: whichever side writes `-0`, whichever clip has it, whichever way round the clips come.
    #[test]
    fn an_edit_of_clips_at_minus_0_is_described_as_of_clips_at_0() {
        let clip = |id: &str, start: f64, length: f64, pitch: f64, velocity: f64| {
            let notes = vec![note(pitch, 0.0, 0.25, velocity)];
            NoteClip { id: Some(id.into()), other_id: None, versions: vec![], start, length, notes }
        };
        let (a, z) = (clip("a", 0.0, 2.0, 57.0, 0.5), clip("z", 0.0, 4.0, 70.0, 0.5));
        let two = [a.clone(), z.clone()];
        let and = |c: NoteClip| [&two[..], &[c]].concat();
        let cases = [
            (
                two.to_vec(),
                vec![clip("a", 0.0, 2.0, 57.0, 0.85), z.clone()],
                "A3 at bar 1 beat 1, velocity 50% → A3 at bar 1 beat 1, velocity 85%",
            ),
            (two.to_vec(), vec![a.clone(), clip("z", 0.0, 4.0, 71.0, 0.5)], "A#4 at bar 1 beat 1 → B4 at bar 1 beat 1"),
            (two.to_vec(), vec![NoteClip { notes: vec![], ..a.clone() }, z.clone()], "A3 at bar 1 beat 1 → no note"),
            (two.to_vec(), and(clip("n", 8.0, 4.0, 60.0, 0.5)), "2 clips → 3 clips, clip at bar 3 (1 bar) added"),
            (two.to_vec(), and(clip("n", 0.0, 8.0, 60.0, 0.5)), "2 clips → 3 clips, clip at bar 1 (2 bars) added"),
            (and(clip("n", 0.0, 8.0, 60.0, 0.5)), two.to_vec(), "3 clips → 2 clips, clip at bar 1 (2 bars) taken out"),
            (two.to_vec(), vec![z.clone()], "2 clips → 1 clip, clip at bar 1 (0.5 bars) taken out"),
            (two.to_vec(), vec![clip("a", 8.0, 2.0, 57.0, 0.5), z.clone()], "clip at bar 1 (0.5 bars) → clip at bar 3 (0.5 bars)"),
            (two.to_vec(), vec![clip("a", 0.0, 3.0, 57.0, 0.5), z.clone()], "clip at bar 1 (0.5 bars) → clip at bar 1 (0.75 bars)"),
            (two.to_vec(), vec![clip("a", 0.0, 6.0, 57.0, 0.5), z.clone()], "clip at bar 1 (0.5 bars) → clip at bar 1 (1.5 bars)"),
        ];
        // The clips `mask` names at `-0`, those at 0 only; and the same the other way round.
        let written = |clips: &[NoteClip], mask: usize| {
            let zero = |(i, c): (usize, &NoteClip)| match c.start == 0.0 && mask >> i & 1 == 1 {
                true => NoteClip { start: -0.0, ..c.clone() },
                false => c.clone(),
            };
            let one: Vec<_> = clips.iter().enumerate().map(zero).collect();
            let other = one.iter().rev().cloned().collect::<Vec<_>>();
            [one, other]
        };
        let mut wrong = vec![];
        for (before, after, expected) in &cases {
            assert_eq!(said(before, after), *expected);
            for (i, j) in (0..1 << before.len()).flat_map(|i| (0..1 << after.len()).map(move |j| (i, j))) {
                for (b, a) in written(before, i).iter().flat_map(|b| written(after, j).map(|a| (b.clone(), a))) {
                    if said(&b, &a) != *expected {
                        wrong.push(format!("{} for {expected}", said(&b, &a)));
                    }
                }
            }
        }
        let n = wrong.len();
        wrong.dedup();
        assert!(wrong.is_empty(), "{n} said otherwise:\n{}", wrong.join("\n"));
    }

    // AGENT-27: of clips that start together and last as long, one is compared with itself: by its id,
    // or, where a write gave them new ones, by what it plays. So whichever way round they come, and
    // whichever ids they got, an edit of one note reads as that.
    #[test]
    fn clips_in_one_place_are_each_compared_with_themselves() {
        let clip = |id: Option<&str>, start: f64, pitch: f64, velocity: f64| {
            let notes = vec![note(pitch, 0.0, 0.25, velocity)];
            NoteClip { id: id.map(str::to_string), other_id: None, versions: vec![], start, length: 4.0, notes }
        };
        let louder = "A3 at bar 1 beat 1, velocity 50% → A3 at bar 1 beat 1, velocity 85%";
        let ways = |a: NoteClip, b: NoteClip| [[a.clone(), b.clone()], [b, a]];
        for (one, other) in [(0.0, 0.0), (-0.0, 0.0), (0.0, -0.0), (-0.0, -0.0)] {
            let mut now = vec![];
            for (had, has) in [
                // Each keeps its id; the ids run as the pitches do, and against them.
                ([Some("a"), Some("z")], [Some("a"), Some("z")]),
                ([Some("z"), Some("a")], [Some("z"), Some("a")]),
                // The file has none; the write gives each one, in no order.
                ([None, None], [Some("a"), Some("z")]),
                ([None, None], [Some("z"), Some("a")]),
                // The edited one comes back without its id, and gets another.
                ([Some("m"), Some("n")], [Some("a"), Some("n")]),
                ([Some("m"), Some("n")], [Some("z"), Some("n")]),
            ] {
                for before in ways(clip(had[0], one, 57.0, 0.5), clip(had[1], other, 70.0, 0.5)) {
                    for after in ways(clip(has[0], 0.0, 57.0, 0.85), clip(has[1], 0.0, 70.0, 0.5)) {
                        now.push(said(&before, &after));
                    }
                }
            }
            now.dedup();
            assert_eq!(now, [louder], "{one:?} and {other:?}");
        }
    }

    // AGENT-27, FMT-8a, WRITE-21, as Codex's review found it: two bass clips start together, one written
    // `-0`; the lane is read, and sent back as a page has it, with one note louder. The edit says that
    // note, its undo and its redo say it too, and what plays goes back and forth with them. As with a
    // plain 0, whichever clip has the `-0`, and whichever comes first in the file.
    #[test]
    fn a_louder_note_beside_a_clip_at_minus_0_is_said_and_undone_as_it_is() {
        let file = "data/bass/notes.json";
        let heard = |s: &Session| {
            let rev = s.accepted();
            m2_runtime::Renderer::new(&rev.compiled.flat, &rev.compiled.data, &s.packages, 48_000).unwrap().render(1.0).unwrap()
        };
        let (soft, loud) = ("A3 at bar 1 beat 1, velocity 50%", "A3 at bar 1 beat 1, velocity 85%");
        for (a, z) in [("0", "-0.0"), ("0", "0"), ("-0.0", "0"), ("-0.0", "-0.0")] {
            for turned in [false, true] {
                let line = |id: &str, start: &str, length: u32, pitch: u32| {
                    format!(
                        r#"{{"id": "{id}", "start": {start}, "length": {length}, "notes": [{{"pitch": {pitch}, "start": 0, "length": 0.25, "velocity": 0.5}}]}}"#
                    )
                };
                let mut lines = [line("a", a, 2, 57), line("z", z, 4, 70)];
                if turned {
                    lines.reverse();
                }
                let case = format!("a at {a}, z at {z}, {}", if turned { "z first" } else { "a first" });
                let fixture = Fixture::first_song();
                fixture.write(file, &format!("{{\"clips\": [\n  {}\n]}}\n", lines.join(",\n  ")));
                let mut s = fixture.open();
                let was = heard(&s);

                let saved = canonical(&LaneData::Notes(clips(&s, "bass", "notes")));
                let LaneData::Notes(mut sent) = LaneData::read(&saved, &LaneKind::Notes).unwrap() else { unreachable!() };
                sent.iter_mut().find(|c| c.id.as_deref() == Some("a")).unwrap().notes[0].velocity = 0.85;
                let done = s.write_notes(s.accepted().number, "bass", "notes", &sent).unwrap();
                assert_eq!((done.before.as_str(), done.after.as_str()), (soft, loud), "{case}");
                let louder = heard(&s);
                assert!(louder != was, "{case}: the note is heard louder");

                let undone = s.undo().unwrap();
                assert_eq!((undone.before.as_str(), undone.after.as_str()), (loud, soft), "{case}: undone");
                assert!(heard(&s) == was, "{case}: undone, it plays as it did");
                let redone = s.redo().unwrap();
                assert_eq!((redone.before.as_str(), redone.after.as_str()), (soft, loud), "{case}: redone");
                assert!(heard(&s) == louder, "{case}: redone, it plays louder again");
            }
        }
    }

    /// Clips of 4 beats at the start of bar 1, each with one A3 a quarter of a beat long at its velocity.
    fn stacked(clips: &[(Option<&str>, f64, f64)]) -> Vec<NoteClip> {
        let clip = |&(id, start, velocity): &(Option<&str>, f64, f64)| NoteClip {
            id: id.map(str::to_string),
            other_id: None,
            versions: vec![],
            start,
            length: 4.0,
            notes: vec![note(57.0, 0.0, 0.25, velocity)],
        };
        clips.iter().map(clip).collect()
    }

    /// Every order `clips` can come in.
    fn orders(clips: &[NoteClip]) -> Vec<Vec<NoteClip>> {
        if clips.len() < 2 {
            return vec![clips.to_vec()];
        }
        let first = |i: usize| {
            let mut rest = clips.to_vec();
            let one = rest.remove(i);
            orders(&rest).into_iter().map(move |more| [vec![one.clone()], more].concat())
        };
        (0..clips.len()).flat_map(first).collect()
    }

    // AGENT-27, as Codex's review found it: two clips in one place hold the same note at two
    // velocities, and one is made louder than the other, or softer. That note is said, not both: with
    // no ids, with ids the write gave them, and with ids of their own; at `-0` or 0, in any order.
    #[test]
    fn a_velocity_that_passes_another_clips_is_said_as_that_note() {
        for (from, to, other) in [(0.5, 0.85, 0.65), (0.85, 0.5, 0.65), (0.5, 0.6, 0.65), (0.8, 0.7, 0.65)] {
            let percent = |v: f64| format!("A3 at bar 1 beat 1, velocity {}%", number((v * 100.0).round()));
            let expected = format!("{} → {}", percent(from), percent(to));
            for (had, has) in [
                ([None, None], [None, None]),
                ([None, None], [Some("a"), Some("z")]),
                ([None, None], [Some("z"), Some("a")]),
                ([Some("a"), Some("z")], [Some("a"), Some("z")]),
                ([Some("z"), Some("a")], [Some("z"), Some("a")]),
                // One of them has an id, or keeps it.
                ([Some("m"), None], [Some("m"), Some("a")]),
                ([None, Some("m")], [Some("z"), Some("m")]),
                ([Some("m"), Some("n")], [Some("a"), Some("b")]),
            ] {
                for zeros in 0..16 {
                    let zero = |bit: u32| if zeros >> bit & 1 == 1 { -0.0 } else { 0.0 };
                    let before = stacked(&[(had[0], zero(0), from), (had[1], zero(1), other)]);
                    let after = stacked(&[(has[0], zero(2), to), (has[1], zero(3), other)]);
                    for (b, a) in orders(&before).iter().flat_map(|b| orders(&after).into_iter().map(move |a| (b, a))) {
                        assert_eq!(said(b, &a), expected, "ids {had:?} to {has:?}, zeros {zeros:04b}, {b:?} to {a:?}");
                    }
                }
            }
        }
    }

    // AGENT-27: clips that are the same count as often as they are there, so of three alike with one
    // edited, one note is said; with two edited, two.
    #[test]
    fn clips_that_are_the_same_count_as_often_as_they_are_there() {
        let alike = |ids: [Option<&str>; 4], v: [f64; 4]| stacked(&ids.iter().zip(v).map(|(id, v)| (*id, 0.0, v)).collect::<Vec<_>>());
        let one = "A3 at bar 1 beat 1, velocity 50% → A3 at bar 1 beat 1, velocity 85%";
        for ids in [[None; 4], [Some("d"), Some("b"), Some("c"), Some("a")]] {
            for (now, expected) in [
                ([0.85, 0.5, 0.5, 0.65], one),
                ([0.85, 0.85, 0.5, 0.65], "2 of 4 notes, velocity 50% → 2 of 4 notes, velocity 85%"),
                ([0.85, 0.7, 0.5, 0.65], "2 of 4 notes, velocity 50% → 2 of 4 notes, velocity 70 to 85%"),
                ([0.85, 0.85, 0.85, 0.65], "3 of 4 notes, velocity 50% → 3 of 4 notes, velocity 85%"),
            ] {
                let before = alike([None; 4], [0.5, 0.5, 0.5, 0.65]);
                for (b, a) in orders(&before).iter().flat_map(|b| orders(&alike(ids, now)).into_iter().map(move |a| (b, a))) {
                    assert_eq!(said(b, &a), expected, "{ids:?}, {now:?}");
                }
            }
        }
    }

    // AGENT-27: two clips in one place that both changed are said as two changes, and only what
    // changed in them: each is compared with the one it has the most notes in common with, whichever
    // comes first by what is in it.
    #[test]
    fn two_clips_changed_in_one_place_are_said_as_two() {
        let both = |v: [f64; 2]| stacked(&[(None, 0.0, v[0]), (None, 0.0, v[1])]);
        let clip = |id: Option<&str>, notes: Vec<Note>| NoteClip { notes, ..stacked(&[(id, 0.0, 0.5)]).remove(0) };
        let run = |first: f64, pitch: f64| {
            let rest = (1..4).map(move |k| note(pitch + k as f64, k as f64, 0.25, 0.5));
            [vec![note(57.0, 0.0, 0.25, first)], rest.collect()].concat()
        };
        for (before, after, expected) in [
            (both([0.5, 0.65]), both([0.85, 0.7]), "2 notes, velocity 50 to 65% → 2 notes, velocity 70 to 85%"),
            (both([0.5, 0.65]), both([0.4, 0.3]), "2 notes, velocity 50 to 65% → 2 notes, velocity 30 to 40%"),
            // The first notes pass each other; the other six stay.
            (
                vec![clip(None, run(0.5, 60.0)), clip(None, run(0.6, 70.0))],
                vec![clip(None, run(0.9, 60.0)), clip(None, run(0.8, 70.0))],
                "2 of 8 notes, velocity 50 to 60% → 2 of 8 notes, velocity 80 to 90%",
            ),
        ] {
            let named = after.iter().zip(["z", "a"]).map(|(c, id)| NoteClip { id: Some(id.into()), ..c.clone() }).collect::<Vec<_>>();
            for after in [after, named] {
                for (b, a) in orders(&before).iter().flat_map(|b| orders(&after).into_iter().map(move |a| (b, a))) {
                    assert_eq!(said(b, &a), expected, "{b:?} to {a:?}");
                }
            }
        }
    }

    /// Clips of 4 beats at beat 0, one of each id and its notes: `C4@50 A4@85`, each a quarter of a
    /// beat long with its velocity in percent, or `-` for none. C4 is on the first beat, any other
    /// pitch on the second.
    fn pile(clips: &[(Option<&str>, &str)]) -> Vec<NoteClip> {
        let one = |w: &str| {
            let (pitch, velocity) = w.split_once('@').unwrap();
            let start = if pitch == "C4" { 0.0 } else { 1.0 };
            note(m2_song::parse_pitch(pitch).unwrap(), start, 0.25, velocity.parse::<f64>().unwrap() / 100.0)
        };
        let clip = |&(id, text): &(Option<&str>, &str)| NoteClip {
            notes: text.split(' ').filter(|w| *w != "-").map(one).collect(),
            ..stacked(&[(id, 0.0, 0.5)]).remove(0)
        };
        clips.iter().map(clip).collect()
    }

    // AGENT-27, as Codex's review found it: two clips with no ids share a C4, and one note in each is
    // made louder at once. That is two notes, whichever clip looks most like which: with a third clip
    // beside them, at `-0` or 0, in any order, and as with ids of their own. So is its undo.
    #[test]
    fn two_clips_that_share_notes_and_are_edited_at_once_say_two_notes() {
        let (had, has) = (["C4@50 A4@50", "C4@50 G4@50", "E4@50"], ["C4@85 A4@50", "C4@50 G4@85", "E4@50"]);
        let (a, b, c) = (Some("a"), Some("b"), Some("c"));
        for (clips, of) in [(2, 4), (3, 5)] {
            let (soft, loud) = (format!("2 of {of} notes, velocity 50%"), format!("2 of {of} notes, velocity 85%"));
            for (old, new) in [
                // None, and the ones a write gives them.
                ([None; 3], [None; 3]),
                ([None; 3], [a, b, c]),
                ([None; 3], [b, a, c]),
                // Their own, kept.
                ([a, b, c], [a, b, c]),
                ([b, a, c], [b, a, c]),
                // One has its own.
                ([a, None, None], [a, b, c]),
                ([None, a, None], [b, a, c]),
            ] {
                let side = |ids: [Option<&'static str>; 3], notes: [&'static str; 3]| {
                    pile(&ids.into_iter().zip(notes).take(clips).collect::<Vec<_>>())
                };
                let (before, after) = (side(old, had), side(new, has));
                for (b, a) in orders(&before).iter().flat_map(|b| orders(&after).into_iter().map(move |a| (b, a))) {
                    for zeros in 0..1 << clips {
                        let mut b = b.clone();
                        for (_, c) in b.iter_mut().enumerate().filter(|(i, _)| zeros >> i & 1 == 1) {
                            c.start = -0.0;
                        }
                        assert_eq!(said(&b, &a), format!("{soft} → {loud}"), "{b:?} to {a:?}");
                        assert_eq!(said(&a, &b), format!("{loud} → {soft}"), "undone: {a:?} to {b:?}");
                    }
                }
            }
        }
    }

    // AGENT-27: whichever notes of three clips with much in common are made louder at once, they are
    // said as that many, with ids and with none: which clip looks most like which has many ties here.
    #[test]
    fn notes_made_louder_at_once_are_said_as_that_many() {
        for clips in [["C4 A4", "C4 G4", "C4 E4"], ["C4 A4", "C4 A4", "C4 G4"], ["C4 C4", "C4 A4", "C4 A4"], ["C4", "C4 A4", "C4 A4 G4"]] {
            let all = clips.concat().matches('4').count();
            for louder in 1..1_u32 << all {
                let mut nth = 0..all;
                let edited = clips.map(|c| {
                    let one = |w| format!("{w}@{}", if louder >> nth.next().unwrap() & 1 == 1 { 85 } else { 50 });
                    c.split(' ').map(one).collect::<Vec<_>>().join(" ")
                });
                let had = clips.map(|c| c.split(' ').map(|w| format!("{w}@50")).collect::<Vec<_>>().join(" "));
                for ids in [[None; 3], [Some("c"), Some("a"), Some("b")]] {
                    let side = |notes: &[String; 3]| pile(&ids.into_iter().zip(notes.iter().map(String::as_str)).collect::<Vec<_>>());
                    let (was, is) = describe(&side(&had), &side(&edited), &Arrangement::default());
                    let case = format!("{had:?} to {edited:?}, ids {ids:?}: {was} → {is}");
                    let (was, is) = (was.strip_suffix(", velocity 50%").expect(&case), is.strip_suffix(", velocity 85%").expect(&case));
                    assert_eq!(was, is, "{case}");
                    match louder.count_ones() as usize {
                        1 => assert!(was.contains(" at bar 1 beat "), "{case}"),
                        n if n == all => assert_eq!(was, format!("{all} notes"), "{case}"),
                        n => assert_eq!(was, format!("{n} of {all} notes"), "{case}"),
                    }
                }
            }
        }
    }

    // AGENT-27: a note counts as often as it is there, in one clip and in clips that are alike.
    #[test]
    fn a_note_that_is_there_twice_counts_as_two() {
        for (had, has, expected) in [
            (["C4@50 C4@50", "-"], ["C4@50 C4@85", "-"], "C4 at bar 1 beat 1, velocity 50% → C4 at bar 1 beat 1, velocity 85%"),
            (["C4@50 C4@50", "-"], ["C4@50", "-"], "C4 at bar 1 beat 1 → no note"),
            (["C4@50", "-"], ["C4@50 C4@50 C4@50", "-"], "no note → 2 notes"),
            (["C4@50 C4@50 A4@50", "-"], ["C4@85 C4@85 A4@50", "-"], "2 of 3 notes, velocity 50% → 2 of 3 notes, velocity 85%"),
            (["C4@50 C4@50"; 2], ["C4@50 C4@85"; 2], "2 of 4 notes, velocity 50% → 2 of 4 notes, velocity 85%"),
            (["C4@50 A4@50"; 2], ["C4@50 A4@50", "C4@50"], "A4 at bar 1 beat 2 → no note"),
        ] {
            for ids in [[None; 2], [Some("a"), Some("b")]] {
                let side = |notes: [&'static str; 2]| pile(&ids.into_iter().zip(notes).collect::<Vec<_>>());
                assert_eq!(said(&side(had), &side(has)), expected, "{had:?} to {has:?}, ids {ids:?}");
            }
        }
    }

    // AGENT-27: a clip that has an id is that clip still, so notes that change places between two are
    // said. Clips with none in one place play as one, whichever of them holds a note: there the clips
    // changed, and no note did. The ids a write gives, and one that two clips have (FMT-12), tell
    // nothing of which clip was which.
    #[test]
    fn notes_that_change_clips_are_said_of_clips_with_ids() {
        let had = ["C4@50 A4@50", "C4@85 G4@50"];
        let side = |ids: [Option<&'static str>; 2], notes: [&'static str; 2]| pile(&ids.into_iter().zip(notes).collect::<Vec<_>>());
        let (a, b, z) = (Some("a"), Some("b"), Some("z"));
        let changed_places = ["C4@85 A4@50", "C4@50 G4@50"];
        for (old, new, expected) in [
            ([a, b], [a, b], "2 of 4 notes → 2 of 4 notes, changed"),
            ([None; 2], [None; 2], "2 clips → 2 clips, changed"),
            ([None; 2], [z, a], "2 clips → 2 clips, changed"),
        ] {
            assert_eq!(said(&side(old, had), &side(new, changed_places)), expected, "ids {old:?} to {new:?}");
        }
        for (old, new) in [([a, a], [a, z]), ([a, a], [z, a]), ([a, b], [a, b]), ([None; 2], [z, a])] {
            let g = "G4 at bar 1 beat 2, velocity 50% → G4 at bar 1 beat 2, velocity 85%";
            assert_eq!(said(&side(old, had), &side(new, ["C4@50 A4@50", "C4@85 G4@85"])), g, "ids {old:?} to {new:?}");
        }
        // The same clips the other way round: nothing changed.
        assert_eq!(said(&side([None; 2], had), &side([None; 2], [had[1], had[0]])), "no note → no note");
    }

    /// The most of `a` that can each be beside a note just like it in `b`, one for one: every way tried.
    fn alike(a: &[Note], b: &[Note]) -> usize {
        let Some((one, rest)) = a.split_first() else { return 0 };
        let beside = |j: usize| {
            let mut b = b.to_vec();
            b.remove(j);
            1 + alike(rest, &b)
        };
        (0..b.len()).filter(|&j| b[j] == *one).map(beside).chain([alike(rest, b)]).max().unwrap()
    }

    // AGENT-27: of every way small clips in one place can be before and after, the words say as many
    // notes as had to change, never more, worked out here by trying every note beside every other: of
    // clips with no ids, over them all; of clips with ids, each in its own. An undo says as many.
    #[test]
    fn as_many_notes_are_said_as_had_to_change() {
        let four = ["C4@50", "C4@85", "A4@50", "A4@85"];
        let ones: Vec<String> = ["-"].into_iter().chain(four).map(String::from).collect();
        let pairs = (0..4).flat_map(|i| (i..4).map(move |j| format!("{} {}", four[i], four[j])));
        let twos: Vec<String> = ones.iter().cloned().chain(pairs).collect();
        // Each pile of two clips of up to two notes, and of three of up to one, once: the order they
        // come in is the other tests'.
        let of_two = (0..15).flat_map(|i| (i..15).map(move |j| vec![i, j]));
        let of_three = (0..5).flat_map(|i| (i..5).flat_map(move |j| (j..5).map(move |k| vec![i, j, k])));
        // How many notes one side's words say.
        let count = |words: &str| {
            let mut words = words.split([' ', ',']);
            match (words.next().unwrap(), words.next().unwrap()) {
                ("no", _) | (_, "clips") => 0,
                (n, _) => n.parse().unwrap_or(1),
            }
        };
        let notes = |cs: &[NoteClip]| cs.iter().flat_map(|c| c.notes.clone()).collect::<Vec<_>>();
        let mut tried = 0;
        for piles in [of_two.collect::<Vec<_>>(), of_three.collect()] {
            for (p, q) in piles.iter().flat_map(|p| piles.iter().map(move |q| (p, q))) {
                for ids in [[None; 3], [Some("a"), Some("b"), Some("c")]] {
                    let side = |p: &[usize]| pile(&ids.into_iter().zip(p).map(|(id, &i)| (id, twos[i].as_str())).collect::<Vec<_>>());
                    let (b, a) = (side(p), side(q));
                    let same = match ids[0] {
                        None => alike(&notes(&b), &notes(&a)),
                        Some(_) => b.iter().zip(&a).map(|(b, a)| alike(&b.notes, &a.notes)).sum(),
                    };
                    let (was, is) = describe(&b, &a, &Arrangement::default());
                    let case = format!("{p:?} to {q:?}, ids {ids:?}: {was} → {is}");
                    assert_eq!((count(&was), count(&is)), (notes(&b).len() - same, notes(&a).len() - same), "{case}");
                    assert_eq!(was == is, p == q, "{case}");
                    let undone = describe(&a, &b, &Arrangement::default());
                    assert_eq!((count(&undone.0), count(&undone.1)), (count(&is), count(&was)), "{case}, undone {undone:?}");
                    tried += 1;
                }
            }
        }
        assert_eq!(tried, 2 * (120 * 120 + 35 * 35));
    }

    // AGENT-27, WRITE-21: Codex's case through the session, as a page sends the lane: a note in each of
    // two bass clips with no ids made louder in one write. The write, its undo and its redo say two
    // notes, and what plays goes there and back with them, sample for sample.
    #[test]
    fn two_clips_edited_at_once_are_said_and_undone_as_two_notes() {
        let file = "data/bass/notes.json";
        let heard = |s: &Session| {
            let rev = s.accepted();
            m2_runtime::Renderer::new(&rev.compiled.flat, &rev.compiled.data, &s.packages, 48_000).unwrap().render(1.0).unwrap()
        };
        let text = |clips: &[(&str, &str)]| {
            let clip = |&(start, notes): &(&str, &str)| {
                let data = LaneData::Notes(pile(&[(None, notes)]));
                canonical(&data).replace("\"start\": 0, \"length\": 4,", &format!("\"start\": {start}, \"length\": 4,"))
            };
            let clips: Vec<String> = clips.iter().map(clip).collect();
            let inside = |t: &String| t.split_once("[\n").unwrap().1.rsplit_once("\n]").unwrap().0.trim().to_string();
            format!("{{\"clips\": [\n  {}\n]}}\n", clips.iter().map(inside).collect::<Vec<_>>().join(",\n  "))
        };
        let (had, has) = (["C4@50 A4@50", "C4@50 G4@50", "E4@50"], ["C4@85 A4@50", "C4@50 G4@85", "E4@50"]);
        for (n, zeros, turned) in
            [2, 3].iter().flat_map(|n| ["0", "-0.0"].iter().flat_map(move |z| [false, true].map(move |turned| (*n, *z, turned))))
        {
            let lane = |notes: [&'static str; 3]| {
                let mut clips: Vec<_> = [zeros, "0", "0"].into_iter().zip(notes).take(n).collect();
                if turned {
                    clips.reverse();
                }
                text(&clips)
            };
            let case = format!("{n} clips, the first at {zeros}{}", if turned { ", turned" } else { "" });
            let of = if n == 2 { 4 } else { 5 };
            let (soft, loud) = (format!("2 of {of} notes, velocity 50%"), format!("2 of {of} notes, velocity 85%"));
            let fixture = Fixture::first_song();
            fixture.write(file, &lane(has));
            let as_edited = heard(&fixture.open());
            fixture.write(file, &lane(had));
            let mut s = fixture.open();
            let was = heard(&s);

            let mut sent = clips(&s, "bass", "notes");
            assert!(sent.len() == n && sent.iter().all(|c| c.id.is_none() && c.start == 0.0), "{case}: {sent:?}");
            let louder = |sent: &mut [NoteClip], pitch: f64, beside: f64| {
                let clip = sent.iter_mut().find(|c| c.notes.iter().any(|n| n.pitch == beside)).unwrap();
                clip.notes.iter_mut().find(|n| n.pitch == pitch).unwrap().velocity = 0.85;
            };
            louder(&mut sent, 60.0, 69.0);
            louder(&mut sent, 67.0, 67.0);
            let done = s.write_notes(s.accepted().number, "bass", "notes", &sent).unwrap();
            assert_eq!((&done.before, &done.after), (&soft, &loud), "{case}");
            let now = heard(&s);
            assert!(now != was && now == as_edited, "{case}: it plays as a file with those notes does");

            let undone = s.undo().unwrap();
            assert_eq!((&undone.before, &undone.after), (&loud, &soft), "{case}: undone");
            assert!(heard(&s) == was, "{case}: undone, it plays as it did");
            let redone = s.redo().unwrap();
            assert_eq!((&redone.before, &redone.after), (&soft, &loud), "{case}: redone");
            assert!(heard(&s) == now, "{case}: redone, it plays as edited again");
        }
    }

    // AGENT-27, FMT-8a, WRITE-21, as Codex's review found it: two bass clips with no ids start together
    // and last as long, and hold one note at two velocities. The lane is read and sent back, as a page
    // has it, with one note past the other's velocity. The edit says that note, its undo and its redo
    // too, and what plays is what such a file plays: the words are all that is ever told apart here.
    #[test]
    fn a_note_past_the_next_clips_velocity_is_said_and_undone_as_it_is() {
        let file = "data/bass/notes.json";
        let heard = |s: &Session| {
            let rev = s.accepted();
            m2_runtime::Renderer::new(&rev.compiled.flat, &rev.compiled.data, &s.packages, 48_000).unwrap().render(1.0).unwrap()
        };
        let text = |clips: [(&str, f64); 2]| {
            let line = |(start, velocity): (&str, f64)| {
                format!(
                    r#"{{"start": {start}, "length": 4, "notes": [{{"pitch": 57, "start": 0, "length": 0.25, "velocity": {velocity}}}]}}"#
                )
            };
            format!("{{\"clips\": [\n  {}\n]}}\n", clips.map(line).join(",\n  "))
        };
        for (from, to, other) in [(0.5, 0.85, 0.65), (0.85, 0.5, 0.65)] {
            let words = |v: f64| format!("A3 at bar 1 beat 1, velocity {}%", v * 100.0);
            let (was_said, is_said) = (words(from), words(to));
            for (one, two) in [("0", "-0.0"), ("0", "0"), ("-0.0", "0"), ("-0.0", "-0.0")] {
                for turned in [false, true] {
                    let mut clips_in = [(one, from), (two, other)];
                    let mut edited = [(one, to), (two, other)];
                    if turned {
                        clips_in.reverse();
                        edited.reverse();
                    }
                    let case = format!("{from} to {to}, at {one} and {two}, {}", if turned { "turned" } else { "as they are" });
                    let fixture = Fixture::first_song();
                    fixture.write(file, &text(edited));
                    let as_edited = heard(&fixture.open());
                    fixture.write(file, &text(clips_in));
                    let mut s = fixture.open();
                    let was = heard(&s);

                    let saved = canonical(&LaneData::Notes(clips(&s, "bass", "notes")));
                    let LaneData::Notes(mut sent) = LaneData::read(&saved, &LaneKind::Notes).unwrap() else { unreachable!() };
                    assert!(sent.iter().all(|c| c.id.is_none()), "{case}: no ids yet");
                    sent.iter_mut().find(|c| c.notes[0].velocity == from).unwrap().notes[0].velocity = to;
                    let done = s.write_notes(s.accepted().number, "bass", "notes", &sent).unwrap();
                    assert_eq!((&done.before, &done.after), (&was_said, &is_said), "{case}");
                    let now = heard(&s);
                    assert!(now != was && now == as_edited, "{case}: it plays as a file with that note does");

                    let undone = s.undo().unwrap();
                    assert_eq!((&undone.before, &undone.after), (&is_said, &was_said), "{case}: undone");
                    assert!(heard(&s) == was, "{case}: undone, it plays as it did");
                    let redone = s.redo().unwrap();
                    assert_eq!((&redone.before, &redone.after), (&was_said, &is_said), "{case}: redone");
                    assert!(heard(&s) == now, "{case}: redone, it plays as edited again");
                }
            }
        }
    }

    // NOTE-10, AGENT-27: a bend that is all that changed is said: how far it goes, and of two that go
    // as far, that it changed.
    #[test]
    fn a_change_of_bend_is_described() {
        let bent = |k: usize, bend: &[(f64, f64)]| Note { bend: bend.to_vec(), ..note(60.0 + k as f64, k as f64, 0.25, 0.8) };
        let clip = |notes: Vec<Note>| [NoteClip { id: None, other_id: None, versions: vec![], start: 4.0, length: 8.0, notes }];
        let d = |a: Vec<Note>, b: Vec<Note>| {
            let (x, y) = describe(&clip(a), &clip(b), &Arrangement::default());
            format!("{x} → {y}")
        };
        let (fall, late) = ([(0.0, 0.0), (0.2, -0.7)], [(0.1, 0.0), (0.2, -0.7)]);
        assert_eq!(d(vec![bent(0, &[])], vec![bent(0, &fall)]), "C4 at bar 2 beat 1, no bend → C4 at bar 2 beat 1, bent by -0.7 semitones");
        assert_eq!(
            d(vec![bent(0, &fall)], vec![bent(0, &[(0.0, 0.5), (0.1, -1.0)])]),
            "C4 at bar 2 beat 1, bent by -0.7 semitones → C4 at bar 2 beat 1, bent by -1 semitone"
        );
        assert_eq!(
            d(vec![bent(0, &fall)], vec![bent(0, &late)]),
            "C4 at bar 2 beat 1, bent by -0.7 semitones → C4 at bar 2 beat 1, bent by -0.7 semitones, changed"
        );
        let two = |b: &[(f64, f64)]| vec![bent(0, b), bent(1, b)];
        assert_eq!(d(two(&[]), two(&fall)), "2 notes, no bend → 2 notes, bent by -0.7 semitones");
        assert_eq!(d(two(&fall), two(&late)), "2 notes → 2 notes, changed");
    }

    // The dogfood test's jingle (its request 6): an A major arpeggio and chord, 9 notes, made C
    // major. One note, the chord's E5, is in both, so 8 changed: said as 8 of the clip's 9, never
    // as if the clip held 8.
    #[test]
    fn notes_changed_among_others_say_of_how_many() {
        let clip = |notes: Vec<Note>| [NoteClip { id: None, other_id: None, versions: vec![], start: 0.0, length: 4.0, notes }];
        let jingle = |p: [f64; 5], chord: [f64; 4]| {
            let mut notes: Vec<Note> = p.iter().zip([0.0, 0.25, 0.5, 0.75, 1.25]).map(|(&p, s)| note(p, s, 0.25, 0.9)).collect();
            notes.extend(chord.iter().map(|&p| note(p, 1.5, 2.0, 0.8)));
            clip(notes)
        };
        let a = jingle([69.0, 73.0, 76.0, 81.0, 76.0], [69.0, 73.0, 76.0, 81.0]);
        let c = jingle([72.0, 76.0, 79.0, 84.0, 79.0], [72.0, 76.0, 79.0, 84.0]);
        let (x, y) = describe(&a, &c, &Arrangement::default());
        assert_eq!(format!("{x} → {y}"), "8 of 9 notes, A4 to A5 → 8 of 9 notes, C5 to C6");
    }

    /// Each clip's canonical line by id: what the diff and the assertion compared before they
    /// compared clips (WRITE-3).
    fn lines(d: &LaneData) -> BTreeMap<String, String> {
        d.clip_lines().into_iter().filter_map(|(id, line)| Some((id?.to_string(), line))).collect()
    }

    // WRITE-3 (the G11 fix's A.3): the clips put and deleted, found by comparing clips, are the
    // ones whose canonical lines changed, over generated lanes: numbers of every kind, `-0`, named
    // and fractional pitches, ids repeated and missing.
    #[test]
    fn a_note_write_puts_the_clips_whose_lines_changed() {
        let mut x: u64 = 0x5eed_a3a3;
        let mut below = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let numbers = [0.0, -0.0, 0.5, 1.0, 0.1 + 0.2, 0.3, 1e-9, 4.0, 60.0, 60.5, 127.0, 128.0];
        let lane = |below: &mut dyn FnMut(u64) -> u64| -> Vec<NoteClip> {
            (0..below(5))
                .map(|_| NoteClip {
                    id: [None, Some("a"), Some("b"), Some("c")][below(4) as usize].map(str::to_string),
                    other_id: None,
                    versions: vec![],
                    start: numbers[below(numbers.len() as u64) as usize],
                    length: numbers[below(numbers.len() as u64) as usize],
                    notes: (0..below(3))
                        .map(|_| {
                            let n = |below: &mut dyn FnMut(u64) -> u64| numbers[below(numbers.len() as u64) as usize];
                            Note { pitch: n(below), start: n(below), length: n(below), velocity: n(below), bend: vec![] }
                        })
                        .collect(),
                })
                .collect()
        };
        for case in 0..20_000 {
            let was = LaneData::Notes(lane(&mut below));
            // Often the same lane with one thing changed, so most clips match.
            let mut new = match &was {
                LaneData::Notes(c) if below(2) == 0 => c.clone(),
                _ => lane(&mut below),
            };
            if let Some(c) = new.first_mut() {
                match below(4) {
                    0 => c.start = numbers[below(numbers.len() as u64) as usize],
                    1 => c.notes.iter_mut().for_each(|n| n.pitch = numbers[below(numbers.len() as u64) as usize]),
                    _ => {}
                }
            }
            let mut sorted = LaneData::Notes(new);
            sorted.sort();
            let new = notes_of(&sorted);
            let (old_lines, new_lines) = (lines(&was), lines(&sorted));
            let line_put: Vec<&String> = new_lines.iter().filter(|(id, l)| old_lines.get(*id) != Some(l)).map(|(id, _)| id).collect();
            let line_gone: Vec<&String> = old_lines.keys().filter(|id| !new_lines.contains_key(*id)).collect();
            let (old, wrote) = (by_id(notes_of(&was)), by_id(new));
            let put: Vec<&str> = wrote.iter().filter(|(id, c)| old.get(*id) != Some(c)).map(|(id, _)| *id).collect();
            let gone: Vec<&str> = old.keys().filter(|id| !wrote.contains_key(*id)).copied().collect();
            assert_eq!(put, line_put, "case {case}: {was:?} → {new:?}");
            assert_eq!(gone, line_gone, "case {case}");
        }
    }

    // PLANE-1, WRITE-12, WRITE-3: a lane read once is shared while its text is the file's: the
    // lanes a write doesn't touch are the very data played before, and the one it writes reads as
    // its file. An outside edit between two writes is planned on: one to another clip merges,
    // one to the clip written is a conflict naming it.
    #[test]
    fn a_lane_write_after_an_outside_edit_is_planned_on_the_file() {
        let fixture = Fixture::first_song();
        let file = "data/bass/notes.json";
        // A second clip, so one can change while the other is written.
        let mut two = LaneData::read(&fixture.read(file).unwrap(), &LaneKind::Notes).unwrap();
        let LaneData::Notes(c) = &mut two else { unreachable!() };
        c.push(NoteClip { id: Some("second".into()), start: 32.0, ..c[0].clone() });
        fixture.write(file, &canonical(&two));
        let mut s = fixture.open();
        let read = |s: &Session, m: &str, l: &str| s.accepted().compiled.data.lane(m, l).cloned().unwrap();
        assert!(read(&s, "bass", "notes").addressable());
        let mut edited = clips(&s, "bass", "notes");
        edited[0].notes[0].velocity = 0.5;
        let (keys, hats) = (read(&s, "keys", "chords"), read(&s, "hats", "hits"));
        let done = s.write_notes(s.accepted().number, "bass", "notes", &edited).unwrap();
        assert!(Arc::ptr_eq(&keys, &read(&s, "keys", "chords")) && Arc::ptr_eq(&hats, &read(&s, "hats", "hits")));
        let fresh = || LaneData::read(&fixture.read(file).unwrap(), &LaneKind::Notes).unwrap();
        assert_eq!(format!("{:?}", *read(&s, "bass", "notes")), format!("{:?}", fresh()), "the written lane reads as its file");

        // Another clip changed on disk, not taken in: the next write keeps it.
        let other = edited.len() - 1;
        assert!(other > 0, "two clips at least");
        let text = fixture.read(file).unwrap();
        let mut outside = fresh();
        let LaneData::Notes(c) = &mut outside else { unreachable!() };
        c[other].notes[0].velocity = 0.25;
        fixture.write(file, &canonical(&outside));
        let mut again = clips(&s, "bass", "notes");
        again[0].notes[0].velocity = 0.75;
        s.write_notes(done.revision, "bass", "notes", &again).unwrap();
        let LaneData::Notes(now) = fresh() else { unreachable!() };
        assert_eq!((now[0].notes[0].velocity, now[other].notes[0].velocity), (0.75, 0.25), "both kept");
        assert_eq!(format!("{:?}", *read(&s, "bass", "notes")), format!("{:?}", fresh()));
        assert_ne!(fixture.read(file).unwrap(), text);

        // The clip it writes changed on disk: a conflict, and the file is as the outside left it.
        let mut outside = fresh();
        let LaneData::Notes(c) = &mut outside else { unreachable!() };
        c[0].notes[0].velocity = 1.0;
        fixture.write(file, &canonical(&outside));
        let mut third = clips(&s, "bass", "notes");
        third[0].notes[0].velocity = 0.6;
        let e = s.write_notes(s.accepted().number, "bass", "notes", &third).unwrap_err();
        assert!(e.to_string().contains("changed since the edit was planned"), "{e}");
        assert_eq!(fixture.read(file).unwrap(), canonical(&outside));
    }

    // FMT-13: bars are counted in the arrangement's meter.
    #[test]
    fn places_follow_the_meter() {
        let three = Arrangement {
            tempo: vec![Tempo { beat: 0.0, bpm: 120.0 }],
            meter: vec![m2_song::Meter { beat: 0.0, beats: 3, unit: 4 }],
            key: None,
        };
        assert_eq!(place(&three, 0.0), "bar 1 beat 1");
        assert_eq!(place(&three, 4.5), "bar 2 beat 2.5");
        assert_eq!(place(&Arrangement::default(), 4.5), "bar 2 beat 1.5");
    }

    // VER-4: the roll writes a lane's clips whole and doesn't know of versions; a clip it sends
    // without them keeps the ones that wait in it. A clip sent with versions is put as sent.
    #[test]
    fn the_rolls_write_keeps_waiting_versions() {
        use crate::clips::{Act, ClipRef, Gesture, NewVersion};
        let fixture = Fixture::first_song();
        let mut s = fixture.open();
        let id = clips(&s, "bass", "notes")[0].id.clone().unwrap();
        let clip = ClipRef { lane: LaneAddr::new("bass", "notes").unwrap(), id: Some(id), at: None, sha: None };
        let add = Act::Add { versions: vec![NewVersion { name: "busy".into(), notes: vec![note(45.0, 0.0, 0.25, 0.8)] }], play: false };
        crate::clips::edit(&mut s, &Gesture::Versions { clip, act: add, by: Some("Claude".into()) }).unwrap();
        let had = clips(&s, "bass", "notes");
        assert_eq!(had[0].versions.len(), 2);

        // As the page sends them: the clips it read, without the field, one note moved, one clip new.
        let mut sent: Vec<NoteClip> = had.iter().map(|c| NoteClip { versions: vec![], ..c.clone() }).collect();
        sent[0].notes[0].pitch += 12.0;
        sent.push(NoteClip { id: None, other_id: None, versions: vec![], start: 64.0, length: 4.0, notes: vec![] });
        s.write_notes(s.accepted().number, "bass", "notes", &sent).unwrap();
        let now = clips(&s, "bass", "notes");
        assert_eq!(now[0].versions, had[0].versions, "the versions wait as they did");
        assert_eq!(now[0].notes[0].pitch, had[0].notes[0].pitch + 12.0, "and the edit landed");
        assert!(now[1].versions.is_empty());
        assert!(fixture.read("data/bass/notes.json").unwrap().contains("{\"name\": \"busy\", \"by\": \"Claude\", \"notes\": ["));

        // A copy the roll makes under the same id gets its own id, and no versions.
        let mut copied = now.clone();
        copied.push(NoteClip { start: 96.0, versions: vec![], ..now[0].clone() });
        s.write_notes(s.accepted().number, "bass", "notes", &copied).unwrap();
        let now = clips(&s, "bass", "notes");
        assert_eq!(now.iter().map(|c| c.versions.len()).collect::<Vec<_>>(), [2, 0, 0]);

        // Sent with versions, a clip has the ones it is sent with; ones that don't fit are refused.
        let mut other = now.clone();
        other[0].versions[1].star = true;
        s.write_notes(s.accepted().number, "bass", "notes", &other).unwrap();
        assert!(clips(&s, "bass", "notes")[0].versions[1].star);
        other[0].versions[1].name = "original".into();
        let why = s.write_notes(s.accepted().number, "bass", "notes", &other).unwrap_err().to_string();
        assert!(why.contains("two versions are named `original`"), "{why}");
    }
}
