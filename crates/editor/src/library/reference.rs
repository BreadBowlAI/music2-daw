//! The sound reference (AGENT-36): every instrument, effect and note effect of std and of the packs
//! music2 comes with, with every knob and setting and every sound (preset), as one page of the guide,
//! `docs/guide/sound-reference.md`, which `m2 docs sound-reference` prints.
//!
//! It is made from what the build says of each component, never from TypeScript read as text: the
//! catalog `m2_session::describe` makes (what `m2 search` reads), the library's items over it
//! ([`super::items`]: the same kinds, ids and words), and the presets' files. One line of what a knob
//! does comes from its code, where the code says it: the comment oxc attaches to the knob's
//! property in the `controls` of the `component()` call its descriptor names (`at`), following a
//! spread of an object the same file declares (`...SOUND`). Only its first sentence, without the
//! contract's rule ids, which are for music2's own authors.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use m2_ir::Unit;
use m2_script::Descriptor;
use m2_script::component::{ControlDesc, PortKind};
use oxc::allocator::Allocator;
use oxc::ast::Comment;
use oxc::ast::ast::{BindingPattern, CallExpression, Expression, ObjectExpression, ObjectPropertyKind, VariableDeclaration};
use oxc::ast_visit::{Visit, walk};
use oxc::parser::Parser;
use oxc::span::SourceType;

use super::{Item, Kind, Sources};
use crate::presets;

/// What the page's first line says: where it is made, and how to make it again.
const MADE: &str =
    "<!-- Made by `m2 docs sound-reference` from std's and music2's own packs' code: change it there, then run ci/guide.sh gen. -->";

/// The page for `packages` (std's and the packs', each its name and folder): Markdown. Why not,
/// when their code doesn't describe whole (a module that throws, an invalid descriptor).
pub fn page(packages: &[(String, PathBuf)]) -> Result<String, String> {
    let catalog = m2_session::describe(packages);
    if !catalog.problems.is_empty() {
        let said: Vec<String> = catalog.problems.iter().map(|p| format!("{}: {}", p.code, p.message)).collect();
        return Err(format!("the packages don't describe whole:\n{}", said.join("\n")));
    }
    let items = super::items(&Sources { catalog: &catalog, packages, yours: None, plugins: &[], samples: &[] });
    let mut out = String::new();
    out += MADE;
    out += "\n";
    out += HEAD;
    let mut units: Vec<String> = vec![];
    let mut parts = String::new();
    let mut anchors = Anchors::default();
    for a in HEAD.lines().filter_map(|l| l.strip_prefix('#')) {
        anchors.take(a.trim_start_matches('#').trim());
    }
    anchors.take("Units");
    let mut files = Files::new(packages);
    for (kind, title, one) in [
        (Kind::Instrument, "Instruments", "Instrument"),
        (Kind::Effect, "Effects", "Effect"),
        (Kind::NoteEffect, "Note effects", "Note effect"),
    ] {
        let mut these: Vec<&Item> = items.iter().filter(|i| i.kind == kind).collect();
        these.sort_by(|a, b| (&a.category, a.label.to_lowercase(), &a.id).cmp(&(&b.category, b.label.to_lowercase(), &b.id)));
        anchors.take(title);
        let mut index = format!("\n## {title}\n\n| {one} | Its id | Category | What it is |\n|---|---|---|---|\n");
        let mut sections = String::new();
        for i in these {
            let Some(d) = catalog.components.get(&i.id) else { continue };
            let anchor = anchors.take(&i.label);
            let _ = writeln!(
                index,
                "| [{}](#{anchor}) | `{}` | {} | {} |",
                cell(&i.label),
                i.id,
                cell(&i.category),
                cell(&sentence(&i.description))
            );
            let exports = catalog.exports.get(&i.id).map(Vec::as_slice).unwrap_or_default();
            let export = exports.iter().find(|e| !e.name.contains('.')).or_else(|| exports.first());
            let sounds: Vec<&Item> = items.iter().filter(|s| s.kind == Kind::Sound && s.component == i.id).collect();
            sections += &section(i, d, export, &sounds, &mut files, &mut units);
        }
        parts += &index;
        parts += &sections;
    }
    out += &units_said(&units);
    out += &parts;
    Ok(out)
}

/// The page's start: what it is, that it is made, and how to use what it says.
const HEAD: &str = "# Sound reference

**In short**
- Every instrument, effect and note effect that comes with music2, std's and the packs `@m2/…`: \
what each is, the id that adds it, every knob and setting, and every sound (preset) with the values it sets.
- Find the knob for softer drums, a darker pad or a longer reverb here, with its unit and range, \
without adding anything to a song first.
- This page is made from the code, as music2's build reads it. `m2 docs sound-reference` prints it \
from the `m2` you have; in music2's repo, `ci/guide.sh gen` writes it again.

## How to use it

| To | Do |
|---|---|
| add an instrument, on a track of its own | `m2 add-track <song> <id>`, such as `m2 add-track . @m2/keys:epiano` |
| add one with a sound's values | `m2 add-track <song> <sound's id>`, such as `m2 add-track . sound:std/@m2/keys:epiano/Soft` |
| add an effect after a call, or a note effect before it | `m2 add-effect <song> <call> <id>`, or a sound's id, such as `m2 add-effect . tracks/keys.ts#1 'sound:std/@m2/effects:reverb/Big hall'` (in quotes for its space). `m2 controls <song>` names the calls |
| turn a knob | `m2 set <song> <knob's id> <value>`, the value in the knob's unit. `m2 controls <song>` lists each knob's id: `tracks/keys.ts#1/1.bark` for one the call writes, `tracks/keys.ts#1/@bark` for one it leaves out, which plays its default |
| turn a choice or a switch | `m2 set` takes an option's name (`reed`), or `true` or `false` |
| change a setting | as a knob: `m2 set <song> tracks/keys.ts#1/@voices 8` |

A knob's row says its name (what the call's options and the `@<name>` of its id say), its label \
(what its card calls it), its unit, its default (what it plays when the call leaves it out), its \
range, and what it does, where the code says so. The range is what the knob shows: a value outside \
it still plays, unless the range says `strict`. `log` means the knob turns in ratios, as ears hear \
pitch and loudness. A setting is fixed while the song plays, such as how many notes can sound at \
once (`voices`). A sound sets only the knobs it names; the others keep their values.
";

/// What a value of each unit is, in words, for the units the page uses.
fn units_said(units: &[String]) -> String {
    const SAID: &[(&str, &str)] = &[
        ("db", "decibels: 0 leaves the level as it is, -6 is about half, -60 near silence, +6 about twice"),
        ("gain", "a factor: 1 leaves the level as it is, 0 is silent, 2 is twice"),
        ("hz", "hertz, times a second: a frequency (a filter's cutoff) or a rate (a wobble's speed)"),
        ("seconds", "seconds: 0.01 is 10 ms"),
        ("beats", "beats of the song's tempo"),
        ("semitones", "half steps: 12 is an octave"),
        ("unit01", "0 to 1: none to all"),
        ("bipolar", "-1 to 1: left to right for a pan, less to more around 0 for the rest"),
        ("scalar", "a plain number: a ratio or a multiple"),
        ("bpm", "beats a minute"),
        ("choice", "one of its options, by name"),
        ("switch", "on or off: `true` or `false`"),
        ("number", "a plain number, in whatever unit is given it"),
    ];
    let mut out = String::from("\n## Units\n\n| Unit | A value is |\n|---|---|\n");
    for (unit, said) in SAID {
        if units.iter().any(|u| u == unit) {
            let _ = writeln!(out, "| `{unit}` | {said} |");
        }
    }
    out
}

/// A component's part: its words, its id, its inputs, its knobs and settings, its sounds, its kits
/// and its notes.
fn section(
    i: &Item,
    d: &Descriptor,
    export: Option<&m2_script::component::Export>,
    sounds: &[&Item],
    files: &mut Files,
    units: &mut Vec<String>,
) -> String {
    let mut out = format!("\n### {}\n\n{}\n\n", i.label, sentence(&i.description));
    let add = match i.kind {
        Kind::Instrument => format!("m2 add-track <song> {}", i.id),
        _ => format!("m2 add-effect <song> <call> {}", i.id),
    };
    let _ = writeln!(out, "- Id: `{}` (`{add}`)", i.id);
    let code = export.map_or(String::new(), |e| format!(" In code: `{}` from `{}`.", e.name, e.module));
    let _ = writeln!(out, "- From `{}`, in {}.{code}", i.package, i.category);
    let inputs: Vec<String> = d
        .inputs
        .iter()
        .map(|p| {
            let mut what = vec![
                match p.kind {
                    PortKind::Audio => "audio",
                    PortKind::Control => "a control",
                    PortKind::Notes => "notes",
                    PortKind::Any => "anything",
                }
                .to_string(),
            ];
            if p.sidechain {
                what.push("listens only".into());
            }
            if p.many {
                what.push("any number".into());
            }
            if p.optional {
                what.push("may be left out".into());
            }
            format!("`{}` ({})", p.name, what.join(", "))
        })
        .collect();
    if !inputs.is_empty() {
        let _ = writeln!(out, "- Takes: {}.", inputs.join("; "));
    }
    // Each knob, with the line its code says of it.
    let said = files.comments(d);
    out += "\n| Knob | Label | Unit | Default | Range or choices | What it does |\n|---|---|---|---|---|---|\n";
    for c in &d.controls {
        match &c.each {
            None => out += &knob_row(&c.name, c, said.get(&c.name).map(String::as_str), units),
            // A dictionary slot: a knob for each key it is given (PKG-6).
            Some(each) => {
                for e in &each.controls {
                    out += &knob_row(&format!("{}.<key>.{}", c.name, e.name), e, said.get(&c.name).map(String::as_str), units);
                }
            }
        }
    }
    if !d.settings.is_empty() {
        out += "\n| Setting | Kind | Default | Choices |\n|---|---|---|---|\n";
        for s in &d.settings {
            let kind = serde_json::to_value(s.kind).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
            let default = match &s.default {
                Some(serde_json::Value::String(v)) => v.clone(),
                Some(v) => v.to_string(),
                None if s.optional => "none (left out)".into(),
                None => "—".into(),
            };
            let choices = s.options.as_ref().map_or(String::new(), |o| o.join(", "));
            let _ = writeln!(out, "| `{}` | {kind} | {} | {} |", s.name, cell(&default), cell(&choices));
        }
    }
    if !sounds.is_empty() {
        out += "\n| Sound | Its id | What it sets |\n|---|---|---|\n";
        for s in sounds {
            let set = files.preset(&d.id, &s.label).map_or_else(|| "—".to_string(), |p| values_said(d, &p));
            let _ = writeln!(out, "| {} | `{}` | {} |", cell(&s.label), s.id, cell(&set));
        }
    }
    if !d.editor.kits.is_empty() {
        let kits: Vec<String> = d
            .editor
            .kits
            .iter()
            .map(|k| format!("{} ({})", k.name, crate::listed(&k.tracks.iter().map(|t| t.name.clone()).collect::<Vec<_>>())))
            .collect();
        let _ = writeln!(out, "\nIts kits, which `m2 add-kit <song> <kit>` adds: {}.", kits.join("; "));
    }
    if !d.editor.notes.is_empty() {
        let notes: Vec<String> = d.editor.notes.iter().map(|(n, name)| format!("{n} {name}")).collect();
        let _ = writeln!(out, "\nWhat its notes play, by MIDI note: {}.", notes.join(", "));
    }
    out
}

/// A knob's row: its name, label, unit, default, range or choices, and what its code says of it.
fn knob_row(name: &str, c: &ControlDesc, said: Option<&str>, units: &mut Vec<String>) -> String {
    let unit = match c.unit {
        Some(Unit::Choice(_)) => "choice".to_string(),
        Some(u) => u.name().to_string(),
        None => "number".to_string(),
    };
    if !units.contains(&unit) {
        units.push(unit.clone());
    }
    let label = c.label.clone().unwrap_or_else(|| name.to_string());
    let default = match (&c.default, c.unit) {
        (Some(d), u @ Some(Unit::Choice(_) | Unit::Switch)) => crate::kind::said(u, d.value).map_or_else(|| number(d.value), plain),
        (Some(d), _) => number(d.value),
        (None, _) if c.optional => "none (left out)".into(),
        (None, _) => "—".into(),
    };
    let range = match (c.options(), c.unit) {
        (Some(o), _) => o.names().iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", "),
        (None, Some(Unit::Switch)) => "true, false".into(),
        _ => {
            let mut r = range(c.range, c.log, c.strict);
            for a in &c.accepts {
                r += &format!("; or in {}: {}", a.unit.name(), range(a.range, a.log, false));
            }
            r
        }
    };
    format!("| `{name}` | {} | {unit} | {} | {} | {} |\n", cell(&label), cell(&default), cell(&range), cell(said.unwrap_or("")))
}

/// `lo … hi`, with `log` and `strict` when they are; a dash for none.
fn range(r: Option<(f64, f64)>, log: bool, strict: bool) -> String {
    let Some((lo, hi)) = r else { return "—".into() };
    let mut out = format!("{} … {}", number(lo), number(hi));
    if log {
        out += ", log";
    }
    if strict {
        out += ", strict";
    }
    out
}

/// What a preset sets, in the order its component declares its knobs: `bark 0.15, bell 0.25`, a
/// choice by its option's name, a switch true or false; then any value for a knob it hasn't got.
fn values_said(d: &Descriptor, p: &presets::Preset) -> String {
    let mut said = vec![];
    for c in &d.controls {
        if let Some(&v) = p.values.get(&c.name) {
            let v = match c.unit.filter(|u| !u.is_number()) {
                Some(u) => crate::kind::said(Some(u), v).map_or_else(|| number(v), plain),
                None => number(v),
            };
            said.push(format!("{} {v}", c.name));
        }
    }
    for (k, v) in &p.values {
        if d.controls.iter().all(|c| &c.name != k) {
            said.push(format!("{k} {}", number(*v)));
        }
    }
    said.join(", ")
}

/// A number as Rust writes it shortest, `0` for either zero.
fn number(x: f64) -> String {
    if x == 0.0 { "0".into() } else { x.to_string() }
}

/// A JSON value's words: a string as itself.
fn plain(v: serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s,
        v => v.to_string(),
    }
}

/// `words` as a sentence: a full stop at its end.
fn sentence(words: &str) -> String {
    let w = words.trim();
    if w.is_empty() || w.ends_with(['.', '!', '?']) { w.to_string() } else { format!("{w}.") }
}

/// Text in a table's cell: one line, its bars escaped.
fn cell(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|")
}

/// The headings' anchors, as the guide's site makes them (mdBook, `ci/mdlib.mjs`'s `slug`): a
/// second heading with the same words gets `-1`.
#[derive(Default)]
struct Anchors(HashMap<String, usize>);

impl Anchors {
    fn take(&mut self, heading: &str) -> String {
        let base: String = heading
            .replace('`', "")
            .trim()
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
            .map(|c| if c == ' ' { '-' } else { c })
            .collect();
        let n = self.0.entry(base.clone()).or_insert(0);
        let anchor = if *n == 0 { base } else { format!("{base}-{n}") };
        *n += 1;
        anchor
    }
}

/// The packages' files, read once each: a component's defining file, for its knobs' comments, and
/// its package's presets.
struct Files<'p> {
    packages: &'p [(String, PathBuf)],
    files: HashMap<PathBuf, Option<String>>,
}

impl<'p> Files<'p> {
    fn new(packages: &'p [(String, PathBuf)]) -> Self {
        Self { packages, files: HashMap::new() }
    }

    /// The file a descriptor names as people see it (`std/src/fx.ts`, `@m2/keys/src/epiano.ts`), in
    /// its package's folder.
    fn path(&self, shown: &str) -> Option<PathBuf> {
        self.packages.iter().find_map(|(name, dir)| shown.strip_prefix(name.as_str())?.strip_prefix('/').map(|rest| dir.join(rest)))
    }

    /// What the code says of each of `d`'s knobs, by name ([`comments`]).
    fn comments(&mut self, d: &Descriptor) -> BTreeMap<String, String> {
        let mut parts = d.at.rsplitn(3, ':');
        let (Some(col), Some(line), Some(file)) = (parts.next(), parts.next(), parts.next()) else { return BTreeMap::new() };
        let (Ok(line), Ok(col)) = (line.parse::<usize>(), col.parse::<usize>()) else { return BTreeMap::new() };
        let Some(path) = self.path(file).filter(|p| p.extension().is_some_and(|x| x == "ts")) else { return BTreeMap::new() };
        let source = self.files.entry(path.clone()).or_insert_with(|| std::fs::read_to_string(&path).ok());
        source.as_deref().map(|s| comments(s, line, col)).unwrap_or_default()
    }

    /// The preset `name` of component `sound`, from its package's own (FMT-22).
    fn preset(&self, sound: &str, name: &str) -> Option<presets::Preset> {
        let (package, _) = m2_song::pack::split_id(sound)?;
        let (_, dir) = self.packages.iter().find(|(n, _)| n == package)?;
        presets::read(&presets::factory(dir, sound)?, sound, name).ok()
    }
}

/// The objects an expression may be, as written: one written in place, a name the file declares,
/// either side of a choice (`reed ? { … } : {}`).
enum Shape {
    Object(Object),
    Name(String),
}

/// An object as written: each property's name and where it starts, in order, and what it spreads.
#[derive(Default)]
struct Object {
    items: Vec<Either>,
}

enum Either {
    Property(String, u32),
    Spread(Vec<Shape>),
}

fn shapes(e: &Expression, out: &mut Vec<Shape>) {
    match e {
        Expression::ObjectExpression(o) => out.push(Shape::Object(object(o))),
        Expression::Identifier(i) => out.push(Shape::Name(i.name.to_string())),
        Expression::ParenthesizedExpression(p) => shapes(&p.expression, out),
        Expression::TSAsExpression(x) => shapes(&x.expression, out),
        Expression::TSSatisfiesExpression(x) => shapes(&x.expression, out),
        Expression::ConditionalExpression(c) => {
            shapes(&c.consequent, out);
            shapes(&c.alternate, out);
        }
        Expression::LogicalExpression(l) => shapes(&l.right, out),
        _ => {}
    }
}

fn object(o: &ObjectExpression) -> Object {
    let mut out = Object::default();
    for p in &o.properties {
        match p {
            ObjectPropertyKind::ObjectProperty(p) if !p.computed => {
                if let Some(k) = p.key.static_name().and_then(|k| k.into_cow_str()) {
                    out.items.push(Either::Property(k.to_string(), p.span.start));
                }
            }
            ObjectPropertyKind::SpreadProperty(s) => {
                let mut spread = vec![];
                shapes(&s.argument, &mut spread);
                out.items.push(Either::Spread(spread));
            }
            _ => {}
        }
    }
    out
}

/// What a file declares and calls: each name declared as an object (the first of a name), and the
/// `controls` of the `component()` call that starts at byte `at`.
struct Find {
    at: u32,
    declared: HashMap<String, Vec<Shape>>,
    controls: Option<Vec<Shape>>,
}

impl<'a> Visit<'a> for Find {
    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        for d in &it.declarations {
            if let (BindingPattern::BindingIdentifier(b), Some(init)) = (&d.id, d.init.as_ref()) {
                let mut found = vec![];
                shapes(init, &mut found);
                if !found.is_empty() {
                    self.declared.entry(b.name.to_string()).or_insert(found);
                }
            }
        }
        walk::walk_variable_declaration(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if it.span.start == self.at
            && let Some(Expression::ObjectExpression(spec)) = it.arguments.first().and_then(|a| a.as_expression())
        {
            for p in &spec.properties {
                if let ObjectPropertyKind::ObjectProperty(p) = p
                    && p.key.static_name().and_then(|k| k.into_cow_str()).is_some_and(|k| k == "controls")
                {
                    let mut found = vec![];
                    shapes(&p.value, &mut found);
                    self.controls = Some(found);
                }
            }
        }
        walk::walk_call_expression(self, it);
    }
}

/// The first sentence of the comment the code writes before each knob of the `component()` call at
/// `line` and `col` (1-based, a column counted in characters) of `source`, by the knob's name: the
/// first property of that name with one, following spreads of what the file declares.
fn comments(source: &str, line: usize, col: usize) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let start: usize = source.split_inclusive('\n').take(line.saturating_sub(1)).map(str::len).sum();
    let Some(offset) = source[start..].char_indices().nth(col.saturating_sub(1)).map(|(i, _)| start + i) else { return out };
    let alloc = Allocator::default();
    let parsed = Parser::new(&alloc, source, SourceType::ts()).parse();
    if !parsed.diagnostics.is_empty() {
        return out;
    }
    let mut find = Find { at: offset as u32, declared: HashMap::new(), controls: None };
    find.visit_program(&parsed.program);
    let Some(controls) = find.controls else { return out };
    // Each leading comment by the token it is attached to.
    let mut leading: BTreeMap<u32, Vec<&Comment>> = BTreeMap::new();
    for c in parsed.program.comments.iter().filter(|c| c.is_leading()) {
        leading.entry(c.attached_to).or_default().push(c);
    }
    let mut properties = vec![];
    flatten(&controls, &find.declared, &mut properties, 0);
    for (name, at) in properties {
        if out.contains_key(&name) {
            continue;
        }
        if let Some(said) = leading.get(&at).map(|cs| words(source, cs)).filter(|w| !w.is_empty()) {
            out.insert(name, said);
        }
    }
    out
}

/// Every property `shapes` write, in order, spreads followed into what the file declares (a few
/// deep at most, so a name that spreads itself ends).
fn flatten(shapes: &[Shape], declared: &HashMap<String, Vec<Shape>>, out: &mut Vec<(String, u32)>, depth: usize) {
    if depth > 8 {
        return;
    }
    for s in shapes {
        match s {
            Shape::Name(n) => {
                if let Some(d) = declared.get(n) {
                    flatten(d, declared, out, depth + 1);
                }
            }
            Shape::Object(o) => {
                for i in &o.items {
                    match i {
                        Either::Property(name, at) => out.push((name.clone(), *at)),
                        Either::Spread(s) => flatten(s, declared, out, depth + 1),
                    }
                }
            }
        }
    }
}

/// The first sentence of `comments`, one after another, as one line: no `//`, `/*`, `*` or rule
/// ids (`(PKG-5)`).
fn words(source: &str, comments: &[&Comment]) -> String {
    let mut text = String::new();
    for c in comments {
        let span = c.content_span();
        for line in source[span.start as usize..span.end as usize].lines() {
            let line = line.trim().trim_start_matches('*').trim();
            text.push(' ');
            text += line;
        }
    }
    let text = without_rule_ids(&text.split_whitespace().collect::<Vec<_>>().join(" "));
    match text.find(". ") {
        Some(end) => text[..=end].to_string(),
        None => text,
    }
}

/// `text` without the contract's rule ids in brackets: ` (PKG-5)`, ` (VOX-20, VOX-28)`.
fn without_rule_ids(text: &str) -> String {
    let id = |w: &str| {
        let (letters, digits) = w.split_once('-').unwrap_or(("", ""));
        !letters.is_empty()
            && letters.chars().all(|c| c.is_ascii_uppercase())
            && digits.trim_end_matches(|c: char| c.is_ascii_lowercase()).chars().all(|c| c.is_ascii_digit())
            && !digits.is_empty()
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find(" (") {
        let Some(close) = rest[open..].find(')').map(|c| open + c) else { break };
        let inside = &rest[open + 2..close];
        out += &rest[..open];
        if !inside.split(", ").all(id) {
            out += &rest[open..=close];
        }
        rest = &rest[close + 1..];
    }
    out + rest
}

/// The packages the reference describes for an `m2` whose std is in `std` and whose own packs
/// are in `packs` (PACK-15): std, then each pack, by its name.
pub fn own(std: &Path, packs: &Path) -> Vec<(String, PathBuf)> {
    let mut out = vec![(m2_song::pack::STD.to_string(), std.to_path_buf())];
    for dir in m2_song::pack::bundled(packs) {
        if let Ok(m) = m2_song::pack::PkgManifest::at(&dir) {
            out.push((m.package.name.to_string(), dir));
        }
    }
    out
}

#[cfg(test)]
#[path = "reference_tests.rs"]
mod tests;
