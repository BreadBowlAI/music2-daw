//! A plain number written far outside its control's range (PKG-8): most likely in another unit
//! than the control reads, as `brightness: 0.45` on a cutoff in hz, a silent pluck. A Warning at
//! the number, `control.out-of-range`; the song plays it as written, since a range is a hint and
//! never a clamp. A number written with its unit (`hz(0.45)`) says it is meant, and is never warned.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use m2_ir::{Diagnostic, Ir, Node, Op, Severity, Unit};
use m2_script::Descriptor;
use m2_script::sites::{Arg, Site};
use m2_song::Project;

/// Each plain number of the project's own code, written straight into a declared control, that
/// lies far outside the range the control declares for its unit: under a tenth of a log range's
/// low end or over ten times its high end; a linear range's width beyond either end. A number a
/// little outside is a choice, not a slip. In the order they are written, each once.
pub(crate) fn far_outside(ir: &Ir, sites: &[Site], components: &BTreeMap<String, Arc<Descriptor>>, project: &Project) -> Vec<Diagnostic> {
    let sites: HashMap<u32, &Site> = sites.iter().filter(|s| s.in_project).map(|s| (s.id, s)).collect();
    let mut found: BTreeMap<(String, u32), Diagnostic> = BTreeMap::new();
    let mut seen = HashSet::new();
    for m in &ir.modules {
        walk(&m.nodes, &mut |n: &Node| {
            let (Op::Const { value, unit }, Some(o)) = (&n.op, &n.origin) else { return };
            // Written in the call, not left out, not a game value, and not a quantity: a quantity's
            // origin is its own call (`hz(…)`), a plain number's the component's.
            let Some(slot) = o.control.as_ref().filter(|s| !s.inherited && o.value.is_none() && !o.arg.is_empty()) else { return };
            let Some(frame) = m.frames.get(slot.frame as usize).filter(|f| f.site == o.site) else { return };
            if !seen.insert((o.site, o.arg.clone(), slot.slot.clone())) {
                return;
            }
            let Some(site) = sites.get(&o.site) else { return };
            let Some(Arg::Number { start, .. }) = site.arg(&o.arg) else { return };
            let Some(desc) = frame.component.as_deref().and_then(|id| components.get(id)) else { return };
            // A strict range refused it at build already.
            if desc.control(&slot.slot).is_none_or(|c| c.strict) {
                return;
            }
            let Some(((lo, hi), log)) = desc.range_for(&slot.slot, *unit) else { return };
            let Some(side) = far(*value, (lo, hi), log) else { return };
            let Some((word, call)) = spelled(*unit) else { return };
            let (callee, name, v) = (&site.callee, &slot.slot, value);
            let message = match word {
                Some(u) => format!(
                    "{callee}'s {name} {v} is {v} {u}, far {side} its range of {lo} to {hi} {u}: a plain number is read in {u}. \
                     Write its unit to say what you mean, such as {call}({v})"
                ),
                None => {
                    format!("{callee}'s {name} {v} is far {side} its range of {lo} to {hi}. Write {call}({v}) to say it is what you mean")
                }
            };
            let mut d = Diagnostic::error("control.out-of-range", message).module(m.key.clone()).at(place(project, site, *start));
            d.severity = Severity::Warning;
            found.insert((site.file.clone(), *start), d);
        });
    }
    found.into_values().collect()
}

/// Which side of its range `v` is far beyond, if it is.
fn far(v: f64, (lo, hi): (f64, f64), log: bool) -> Option<&'static str> {
    let (under, over) = match log && lo > 0.0 {
        true => (lo / 10.0, hi * 10.0),
        false => (lo - (hi - lo), hi + (hi - lo)),
    };
    match () {
        _ if v < under => Some("under"),
        _ if v > over => Some("over"),
        _ => None,
    }
}

/// How a message names a unit, and the `@m2/core` call that writes a number in it. A plain
/// fraction, level or ratio has no word. None for what isn't a number.
fn spelled(unit: Option<Unit>) -> Option<(Option<&'static str>, &'static str)> {
    Some(match unit? {
        Unit::Hz => (Some("hz"), "hz"),
        Unit::Db => (Some("dB"), "db"),
        Unit::Semitones => (Some("semitones"), "semis"),
        Unit::Seconds => (Some("seconds"), "secs"),
        Unit::Beats => (Some("beats"), "beats"),
        Unit::Bpm => (Some("bpm"), "bpm"),
        Unit::Gain => (None, "linear"),
        Unit::Unit01 => (None, "frac"),
        Unit::Bipolar => (None, "bipolar"),
        Unit::Scalar => (None, "scalar"),
        Unit::Switch | Unit::Choice(_) | Unit::Keyset => return None,
    })
}

/// `file:line:col` of byte `start` of `site`'s file, the column in characters.
fn place(project: &Project, site: &Site, start: u32) -> Option<String> {
    let text = project.code.get(&site.file)?;
    let start = (start as usize).min(text.len());
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line = text[..start].matches('\n').count() + 1;
    let col = text.get(line_start..start)?.chars().count() + 1;
    Some(format!("{}:{line}:{col}", site.file))
}

fn walk(ns: &[Node], f: &mut impl FnMut(&Node)) {
    for n in ns {
        f(n);
        if let Op::Poly { body, .. } = &n.op {
            walk(&body.nodes, f);
        }
    }
}
