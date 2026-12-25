//! What a text says about the versions of the book that cannot be read:
//! axes, values and variables that nobody declares, content that no version
//! shows, and references to content that this version leaves out.
use super::{Projection, project, units};
use crate::markup::conditions::{Outline, Scope};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

/// Why a condition, a variable or a reference does not work.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum ConditionProblem {
    /// A condition names an axis that the book does not declare.
    UnknownAxis(Arc<str>),
    /// A condition names a value that its axis, or no axis, declares.
    UnknownValue {
        /// The axis named by the condition.
        axis: Option<Arc<str>>,
        /// The value.
        value: Arc<str>,
    },
    /// None of the declared versions shows the content.
    NeverShown,
    /// An `otherwise` that does not follow a `when`.
    StrayOtherwise,
    /// The text prints a variable that is not declared.
    VariableUndefined(Arc<str>),
    /// The text prints a variable without a value for this version.
    VariableWithoutValue(Arc<str>),
    /// A reference to something that this version leaves out.
    ReferenceLeftOut(Arc<str>),
}

/// A problem, the condition as it is written, and its UTF-16 range.
#[derive(Debug)]
pub(crate) struct Fault {
    pub problem: ConditionProblem,
    pub condition: Option<Arc<str>>,
    pub range: Range<usize>,
}

/// The problems noted while a text is read. Those of its lines come before
/// those within its paragraphs.
#[derive(Default)]
pub(crate) struct Log {
    lines: Vec<Fault>,
    words: Vec<Fault>,
    left: BTreeSet<String>,
}

fn output(value: &str) -> bool {
    matches!(value, "pdf" | "canvas" | "html" | "epub" | "print" | "screen")
}

impl Scope<'_> {
    fn note(&self, words: bool, problem: ConditionProblem, condition: Option<&str>, range: Range<usize>) {
        if let Some(log) = &self.log {
            let mut log = log.borrow_mut();
            let list = if words { &mut log.words } else { &mut log.lines };
            list.push(Fault { problem, condition: condition.map(Arc::from), range });
        }
    }
    /// Whether a condition holds. `at` is the place of the line, or of the
    /// phrase, that it stands in.
    pub fn check(&self, source: &str, at: Range<usize>, words: bool) -> bool {
        if self.log.is_some() {
            self.examine(source, at, words);
        }
        self.test(source) || self.open(source).is_some()
    }
    fn examine(&self, source: &str, at: Range<usize>, words: bool) {
        let outline = Outline::read(source);
        let tell = |problem| self.note(words, problem, Some(source), at.clone());
        for test in outline.tests() {
            for value in test.values() {
                let axis = test.axis.or_else(|| self.axis_of(value));
                let unknown = || ConditionProblem::UnknownValue { axis: axis.map(Arc::from), value: value.into() };
                match axis {
                    None => tell(unknown()),
                    Some("locale") => (),
                    Some("output") if output(value) => (),
                    Some("output") => tell(unknown()),
                    Some(name) if self.axes[name].is_null() => tell(ConditionProblem::UnknownAxis(name.into())),
                    Some(name) => {
                        let list = self.axes[name]["values"].as_array();
                        if !list.is_some_and(|list| list.iter().any(|v| v == value)) {
                            tell(unknown());
                        }
                    }
                }
            }
        }
        let fixed = outline.axes(self).iter().any(|axis| matches!(*axis, "output" | "locale"));
        let mut variants = self.variants.as_object().into_iter().flatten().peekable();
        if !fixed && variants.peek().is_some() && variants.all(|(_, variant)| !self.with(variant).test(source)) {
            tell(ConditionProblem::NeverShown);
        }
    }
    /// An `otherwise` without the condition that it completes.
    pub fn stray(&self, at: Range<usize>) {
        self.note(false, ConditionProblem::StrayOtherwise, None, at);
    }
    /// A variable that prints its name.
    pub fn no_value(&self, name: &str, at: Range<usize>) {
        let declared = !self.variables[name].is_null();
        let problem =
            if declared { ConditionProblem::VariableWithoutValue } else { ConditionProblem::VariableUndefined };
        self.note(true, problem(name.into()), None, at);
    }
    /// Text that this version leaves out.
    pub fn leave(&self, text: &str) {
        if let Some(log) = &self.log {
            scan(text, defined, |id, _| _ = log.borrow_mut().left.insert(id));
        }
    }
}

/// Whether a text can hold a condition or a variable.
pub(crate) fn marked(text: &str) -> bool {
    [":when", ":var{", "when=", "when "].iter().any(|mark| text.contains(mark))
}

/// The problems of a text in the version that the settings choose.
pub(crate) fn read(body: &str, config: &Value) -> Vec<Fault> {
    let mut scope = Scope::new(config);
    scope.log = Some(RefCell::default());
    let text = project(body, config, &scope);
    let log = scope.log.take().map(RefCell::into_inner).unwrap_or_default();
    let mut out: Vec<Fault> = Vec::new();
    for fault in log.lines.into_iter().chain(log.words) {
        if !out.iter().any(|f| f.problem == fault.problem && f.range.start == fault.range.start) {
            out.push(fault);
        }
    }
    if !log.left.is_empty() {
        references(&text, &log.left, &mut out);
    }
    out
}

fn references(text: &Projection<'_>, left: &BTreeSet<String>, out: &mut Vec<Fault>) {
    let mut kept = BTreeSet::new();
    scan(&text.text, defined, |id, _| _ = kept.insert(id));
    let mut tell = |id: String, at: Range<usize>| {
        if left.contains(&id) && !kept.contains(&id) {
            let start = text.original(units(&text.text[..at.start]));
            let range = start..start + units(&text.text[at]);
            let problem = ConditionProblem::ReferenceLeftOut(id.trim_start_matches('^').into());
            out.push(Fault { problem, condition: None, range });
        }
    };
    scan(&text.text, named, &mut tell);
    scan(&text.text, bare, tell);
}

/// Look for a form at each place of a text, after the one before it.
fn scan(text: &str, form: fn(&str, usize) -> Option<(String, usize)>, mut found: impl FnMut(String, Range<usize>)) {
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let next = form(text, at).map(|(id, length)| {
            found(id, at..at + length);
            length
        });
        at += next.unwrap_or(c.len_utf8());
    }
}

fn letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The name at the start of a text.
fn ident(text: &str) -> Option<&str> {
    let end = text.find(|c: char| !letter(c) && !matches!(c, '.' | ':' | '-')).unwrap_or(text.len());
    Some(&text[..end]).filter(|id| id.starts_with(letter))
}

/// `id=name`, with a quote or without, and its length.
fn assigned(text: &str) -> Option<(&str, usize)> {
    let value = text.strip_prefix("id")?.trim_start().strip_prefix('=')?.trim_start();
    let value = value.strip_prefix(['"', '\'']).unwrap_or(value);
    let id = ident(value)?;
    Some((id, text.len() - value.len() + id.len()))
}

/// The name of a note after `[^`, and the length up to its bracket.
fn note(text: &str) -> Option<(&str, usize)> {
    let end = text.find(|c: char| c == ']' || c.is_whitespace()).filter(|&n| n > 0 && text[n..].starts_with(']'))?;
    Some((&text[..end], end + 1))
}

/// What a text gives a name to: `{#id}`, `id="…"`, the text of a note.
fn defined(text: &str, at: usize) -> Option<(String, usize)> {
    let rest = &text[at..];
    if let Some(inner) = rest.strip_prefix('{') {
        let inner = &inner[..inner.find(['{', '}', '\n']).unwrap_or(inner.len())];
        return inner.match_indices('#').find_map(|(i, _)| {
            let id = ident(&inner[i + 1..])?;
            Some((id.to_owned(), 2 + i + id.len()))
        });
    }
    if rest.starts_with("id") {
        let word = text[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        return assigned(rest).filter(|_| !word).map(|(id, length)| (id.to_owned(), length));
    }
    if at == 0 || text[..at].ends_with('\n') {
        let line = rest.trim_start();
        let (id, end) = note(line.strip_prefix("[^")?)?;
        let start = rest.len() - line.len();
        return line[2 + end..].starts_with(':').then(|| (format!("^{id}"), start + 3 + end));
    }
    None
}

/// What a text refers to, with the mark `^` for a note.
fn named(text: &str, at: usize) -> Option<(String, usize)> {
    let rest = &text[at..];
    if let Some(inner) = rest.strip_prefix(":ref{") {
        let inner = &inner[..inner.find('}').unwrap_or(inner.len())];
        return inner.char_indices().find_map(|(i, c)| {
            let (id, length) = match c {
                'i' => assigned(&inner[i..])?,
                '#' | '{' => ident(&inner[i + 1..]).map(|id| (id, id.len() + 1))?,
                _ => return None,
            };
            Some((id.to_owned(), 5 + i + length))
        });
    }
    if let Some(name) = rest.strip_prefix('@') {
        if text[..at].ends_with(|c: char| letter(c) || matches!(c, '\\' | '@')) {
            return None;
        }
        let (kind, id) = name.split_once(':')?;
        let kinds = ["sec", "fig", "tbl", "eq", "lst"];
        let known =
            kinds.iter().any(|k| kind.len() == k.len() && kind.get(1..) == k.get(1..) && kind.eq_ignore_ascii_case(k));
        let id = ident(id).filter(|_| known)?.trim_end_matches(['.', ':', '-']);
        return Some((format!("{kind}:{id}"), 2 + kind.len() + id.len()));
    }
    if let Some(tail) = rest.strip_prefix("\\ref{").or_else(|| rest.strip_prefix("\\eqref{")) {
        let end = tail.find(|c: char| matches!(c, '{' | '}') || c.is_whitespace())?;
        return (end > 0 && tail[end..].starts_with('}'))
            .then(|| (tail[..end].to_owned(), rest.len() - tail.len() + end + 1));
    }
    if let Some(tail) = rest.strip_prefix("](#") {
        let end = tail.find(|c: char| c == ')' || c.is_whitespace())?;
        return (end > 0 && tail[end..].starts_with(')')).then(|| (tail[..end].to_owned(), end + 4));
    }
    let (id, end) = note(rest.strip_prefix("[^")?)?;
    (!rest[2 + end..].starts_with(':')).then(|| (format!("^{id}"), 2 + end))
}

/// `:ref[id]` and `:ref{id}`.
fn bare(text: &str, at: usize) -> Option<(String, usize)> {
    let rest = text[at..].strip_prefix(":ref")?;
    let (inner, close) = match rest.strip_prefix('[') {
        Some(inner) => (inner.trim_start(), ']'),
        None => (rest.strip_prefix('{')?, '}'),
    };
    let inner = if close == ']' { inner.strip_prefix('#').unwrap_or(inner) } else { inner.trim_start() };
    let id = ident(inner)?;
    let tail = inner[id.len()..].trim_start().strip_prefix(close)?;
    Some((id.to_owned(), text.len() - at - tail.len()))
}
