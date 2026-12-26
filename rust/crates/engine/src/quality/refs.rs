use crate::utf16::Utf16 as _;
use crate::{
    BlockId, CancellationToken, Inline, Result, Snapshot, SourceRange,
    vdt::{ReferenceKind, ReferenceTarget},
};
use serde_json::Value;
use std::borrow::Cow;
use unicode_properties::{GeneralCategory as Cat, GeneralCategoryGroup as Group, UnicodeGeneralCategory};

/// How an authored label disagrees with a resolved destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReferenceProblem {
    /// The digits disagree with the book's numbering.
    NumberMismatch,
    /// The word names a different kind of resource.
    TypeMismatch,
}

/// One authored label to review. Generated labels and unresolved links
/// never count as a disagreement with a printed number.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferenceIssue {
    /// Disagreement with the destination.
    pub kind: ReferenceProblem,
    /// Source of the reference in the chapter that cites it.
    pub source: SourceRange,
    /// Target id as cited, including an optional Pandoc prefix.
    pub id: String,
    /// Word and number written by the author.
    pub written: String,
    /// Label of the target in this revision.
    pub expected: String,
}

fn letter(c: char) -> bool {
    c.general_category_group() == Group::Letter
}
fn part(c: char) -> bool {
    matches!(c.general_category_group(), Group::Letter | Group::Mark)
}
fn digit(c: char) -> bool {
    c.general_category() == Cat::DecimalNumber
}
fn gap(c: char) -> bool {
    c == '~' || c.is_whitespace()
}
fn separator(c: char) -> bool {
    "-‐‑–:".contains(c)
}
fn normalize(number: &str) -> String {
    number
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '(' | ')'))
        .map(|c| if separator(c) { '.' } else { c })
        .collect::<String>()
        .to_lowercase()
}
fn before(text: &str) -> Option<&str> {
    let s = text.trim_end_matches(gap);
    let bare = s.strip_suffix('.').unwrap_or(s);
    let start = bare.trim_end_matches(part).len();
    let word = &s[start..];
    (word.starts_with(letter) && word.utf16_len() <= 40).then_some(word)
}

/// Last label in the author's text. Each branch consumes a disjoint
/// substring. Invalid numbers cannot send the scanner back into a word.
fn last_label(mut text: &str) -> Option<(&str, &str)> {
    let mut last = None;
    while let Some(at) = text.find(|c| c == '§' || letter(c)) {
        let start = &text[at..];
        text = if let Some(rest) = start.strip_prefix('§') {
            rest
        } else {
            let tail = start.trim_start_matches(part);
            tail.strip_prefix('.').unwrap_or(tail)
        };
        let word = &start[..start.len() - text.len()];
        text = text.trim_start_matches(gap);
        if !text.starts_with(digit) {
            continue;
        }
        let number = text;
        text = text.trim_start_matches(digit);
        while let Some(next) = text.strip_prefix(|c| c == '.' || separator(c))
            && next.starts_with(digit)
        {
            text = next.trim_start_matches(digit);
        }
        let suffix = text.strip_prefix(|c: char| c.general_category() == Cat::LowercaseLetter).unwrap_or(text);
        if suffix.starts_with(|c| digit(c) || letter(c)) {
            continue;
        }
        text = suffix;
        last = Some((word, &number[..number.len() - text.len()]));
    }
    last
}

struct Vocabulary<'a> {
    classes: Vec<(&'a str, Vec<String>)>,
    headings: &'a Value,
}
impl<'a> Vocabulary<'a> {
    fn new(view: &'a Snapshot) -> Self {
        let classes = view.document().config()["resourceTypes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| {
                let id = t["id"].as_str()?;
                let names = ["captionPrefix", "shortLabel", "name", "namePlural"]
                    .into_iter()
                    .filter_map(|key| t[key].as_str())
                    .map(|w| w.trim().trim_end_matches('.').to_lowercase())
                    .filter(|w| !w.is_empty())
                    .collect();
                Some((id, names))
            })
            .collect();
        Self { classes, headings: &view.styles().settings["crossRefs"] }
    }
    fn check(&self, target: &ReferenceTarget, word: &str, number: &str) -> Option<ReferenceProblem> {
        if !target.number.contains(digit) {
            return None;
        }
        let name = word.trim_end_matches('.').to_lowercase();
        let mut named = false;
        let mut correct = false;
        if name.utf16_len() >= 2 || name.contains(|c: char| c.general_category() == Cat::OtherLetter) {
            for (id, words) in &self.classes {
                if words.iter().any(|w| w.starts_with(&name)) {
                    named = true;
                    if matches!(&target.kind,ReferenceKind::Resource(k) if k.as_ref()==*id) {
                        correct = true;
                        break;
                    }
                }
            }
        }
        if named && !correct {
            return Some(ReferenceProblem::TypeMismatch);
        }
        if number.is_empty() || normalize(number) == normalize(&target.number) {
            return None;
        }
        if !named
            && word != "§"
            && !word.starts_with(|c: char| {
                matches!(c.general_category(), Cat::UppercaseLetter | Cat::TitlecaseLetter | Cat::OtherLetter)
            })
        {
            let names = |s: &str| s.split(|c| !part(c)).any(|w| w.to_lowercase() == name);
            let known = match &target.kind {
                ReferenceKind::Heading(_) => {
                    ["chapter", "section"].iter().any(|k| self.headings[*k].as_str().is_some_and(names))
                }
                ReferenceKind::Anchor => names(&target.label),
                ReferenceKind::Resource(_) => false,
            };
            if !known {
                return None;
            }
        }
        Some(ReferenceProblem::NumberMismatch)
    }
}

impl Snapshot {
    /// Compare the author's words in Markdown links and Postext or TeX
    /// references to their numbered targets across all composed chapters.
    pub fn reference_issues(&self) -> Vec<ReferenceIssue> {
        self.reference_issues_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::reference_issues].
    pub fn reference_issues_with(&self, cancel: &CancellationToken) -> Result<Vec<ReferenceIssue>> {
        let vocabulary = Vocabulary::new(self);
        let mut out = vec![];
        for (chapter, c) in self.chapters.iter().enumerate() {
            for (index, b) in c.parsed.blocks().enumerate() {
                cancel.check()?;
                if !b.text.spans.iter().any(|s| s.hyperlink().is_some() || matches!(s.role, Inline::Reference(_))) {
                    continue;
                }
                let id = BlockId { chapter, index };
                let mut byte = 0;
                for (span, text) in b.text.runs() {
                    let prefix = &b.text.value[..byte];
                    byte += text.len();
                    let (key, label) = match (span.hyperlink(), &span.role) {
                        (Some(href), _) if href.starts_with('#') => {
                            let key = &href[1..];
                            let key = if key.contains('%') {
                                crate::project::decode_url(key, true).map_or(Cow::Borrowed(key), Cow::Owned)
                            } else {
                                Cow::Borrowed(key)
                            };
                            (key, last_label(text))
                        }
                        (_, Inline::Reference(key)) => {
                            let label = if let Some(s) = span.attrs.get("text") {
                                last_label(s)
                            } else if span.attrs.get("style").is_some_and(|s| s == "number") {
                                before(prefix).map(|w| (w, ""))
                            } else {
                                None
                            };
                            (Cow::Borrowed(key.as_ref()), label)
                        }
                        _ => continue,
                    };
                    let Some((word, number)) = label else { continue };
                    let Some(target) = self.reference_target(&key) else { continue };
                    let Some(kind) = vocabulary.check(target, word, number) else { continue };
                    let Some(units) = b.text.original_range(span.range.clone()) else { continue };
                    let Some(mut source) = self.source_units(id, units) else { continue };
                    if span.hyperlink().is_some() {
                        source = self.link_extent(source);
                    }
                    out.push(ReferenceIssue {
                        kind,
                        source,
                        id: key.into_owned(),
                        expected: target.label.to_string(),
                        written: if number.is_empty() { word.to_owned() } else { format!("{word} {number}") },
                    });
                }
            }
        }
        Ok(out)
    }

    // Display runs map to the link text. Include its Markdown delimiters
    // when they directly bracket this run. Preserve a precise inner span
    // for a label inside a longer link with mixed emphasis.
    fn link_extent(&self, range: SourceRange) -> SourceRange {
        let Some(chapter) = self.document().chapter(range.chapter) else { return range };
        let source = &chapter.source;
        let Some(from) = range.start.utf8.checked_sub(1) else { return range };
        if !source.slice(from..range.start.utf8).is_ok_and(|s| s == "[") {
            return range;
        }
        let mut end = source.len().utf8.min(range.end.utf8.saturating_add(1024));
        while source.at_byte(end).is_err() {
            end -= 1;
        }
        let Ok(tail) = source.slice(range.end.utf8..end) else { return range };
        if !tail.starts_with("](") {
            return range;
        }
        let Some(at) = tail.find([')', '\n']).filter(|&i| tail.as_bytes()[i] == b')') else { return range };
        let (Ok(start), Ok(end)) = (source.at_byte(from), source.at_byte(range.end.utf8 + at + 1)) else {
            return range;
        };
        SourceRange { start, end, ..range }
    }
}
