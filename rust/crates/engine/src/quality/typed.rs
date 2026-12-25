//! Markup that reads as something else: typed in fullwidth characters, a
//! page without its fourth colon, and chapter styles that lead nowhere.
use super::{marks::MarkProblem, syntax::space};
use crate::{BlockKind, Offset, ParsedChapter, Snapshot, comics};
use std::{borrow::Cow, collections::BTreeSet, ops::Range};

type Found = Vec<(MarkProblem, Range<usize>)>;

fn wide(c: char) -> bool {
    matches!(c, '\u{ff00}'..='\u{ffef}')
}

/// The length of the characters at the start of the text.
fn run(text: &str, holds: impl Fn(char) -> bool) -> usize {
    text.find(|c| !holds(c)).unwrap_or(text.len())
}

/// The first part of the text that `read` measures and that has a fullwidth
/// character.
fn first(text: &str, open: impl Fn(char) -> bool, read: impl Fn(&str) -> Option<usize>) -> Option<Range<usize>> {
    let mut at = 0;
    while let Some(n) = text[at..].find(&open) {
        at += n;
        match read(&text[at..]) {
            Some(length) if text[at..at + length].contains(wide) => return Some(at..at + length),
            Some(length) => at += length,
            None => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    None
}

/// `［＾1］`.
fn note(text: &str) -> Option<usize> {
    let mut rest = text.chars();
    rest.next();
    rest.next().filter(|c| matches!(c, '＾' | '^'))?;
    let words = rest.as_str();
    let inside = run(words, |c| !matches!(c, '［' | '[' | ']' | '］') && !space(c));
    let close = words[inside..].chars().next().filter(|c| inside > 0 && matches!(c, ']' | '］'))?;
    Some(text.len() - words.len() + inside + close.len_utf8())
}

/// `＊＊words＊＊`.
fn strong(text: &str) -> Option<usize> {
    let words = text.strip_prefix("＊＊")?;
    let inside = run(words, |c| c != '＊');
    (inside > 0 && words[inside..].starts_with("＊＊")).then_some(inside + 2 * "＊＊".len())
}

/// The attributes at the end of a title or after the name of a fence.
fn braces(text: &str) -> Option<Range<usize>> {
    let after_name = |before: &str| {
        let colons = run(before, |c| matches!(c, ':' | '：'));
        let name = before[colons..].trim_start_matches(space).trim_end_matches(space);
        before[..colons].chars().count() == 3
            && name.starts_with(|c: char| c.is_ascii_lowercase())
            && name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    };
    text.match_indices('｛').find_map(|(at, open)| {
        let words = &text[at + open.len()..];
        let inside = run(words, |c| !matches!(c, '｛' | '｝'));
        let rest = words[inside..].strip_prefix('｝')?;
        let whole = at..text.len() - rest.len();
        (rest.trim_start_matches(space).is_empty() || after_name(&text[..at])).then_some(whole)
    })
}

/// The first mark of the line typed in fullwidth characters, and what the
/// parser reads.
fn fullwidth(line: &str) -> Option<(Range<usize>, Cow<'static, str>)> {
    let others = line.contains(['＃', '［', '＾', '］', '＊', '｛']);
    if !others && !line.contains('：') {
        return None;
    }
    let text = line.trim_start_matches(space);
    let lead = line.len() - text.len();
    if !others && !text.starts_with([':', '：']) && !text.contains("[^") {
        return None;
    }
    let colons = run(text, |c| matches!(c, ':' | '：'));
    let marks = run(text, |c| matches!(c, '#' | '＃'));
    let count = |n: usize| text[..n].chars().count();
    let fence = || {
        let rest = &text[colons..];
        let brace = rest.trim_start_matches(space);
        let opens =
            rest.starts_with(|c: char| c.is_ascii_lowercase()) || brace.is_empty() || brace.starts_with(['{', '｛']);
        (count(colons) >= 3 && opens && text[..colons].contains(wide)).then_some((0..colons, ":::".into()))
    };
    let title = (1..=6).contains(&count(marks)) && text[marks..].starts_with([' ', '\t', '\u{3000}']);
    let heading = || (title && text[..marks].contains(wide)).then(|| (0..marks, "#".repeat(count(marks)).into()));
    let start = fence().or_else(heading);
    let inline = || {
        let call = first(text, |c| matches!(c, '［' | '['), note).map(|r| (r, "[^…]".into()));
        let bold = first(text, |c| c == '＊', strong).map(|r| (r, "**…**".into()));
        call.into_iter().chain(bold).min_by_key(|(r, _): &(Range<usize>, _)| r.start)
    };
    let attributes = || braces(text).filter(|_| title || count(colons) >= 3).map(|r| (r, "{…}".into()));
    let (r, ascii) = start.or_else(inline).or_else(attributes)?;
    Some((r.start + lead..r.end + lead, ascii))
}

/// Every line of the chapter with its place, without those of formulas.
fn fullwidth_marks(chapter: &ParsedChapter, text: &str, found: &mut Found) {
    let mut at = chapter.front.body;
    let Some(body) = text.get(at.utf8..).filter(|s| s.contains(['：', '＃', '［', '＾', '］', '＊', '｛']))
    else {
        return;
    };
    let formulas = chapter.blocks().enumerate().filter(|(_, b)| matches!(b.kind, BlockKind::Math(_)));
    let formulas: Vec<_> = formulas
        .filter_map(|(i, _)| {
            let r = chapter.range(i)?.bytes();
            Some(r.start..r.start + text.get(r)?.trim_end().len())
        })
        .collect();
    for line in body.split_inclusive('\n') {
        let own = line.trim_end_matches('\n');
        let formula = || formulas.iter().any(|f| f.start <= at.utf8 + own.len() && f.end >= at.utf8);
        if let Some((r, ascii)) = fullwidth(own).filter(|_| !formula()) {
            let start = at.utf16 + Offset::len_of(&own[..r.start]).utf16;
            let end = start + Offset::len_of(&own[r.clone()]).utf16;
            let problem = MarkProblem::FullwidthMarkup { typed: own[r].into(), ascii: ascii.as_ref().into() };
            found.push((problem, start..end));
        }
        at = at + Offset::len_of(line);
    }
}

/// The value of `style` among the attributes of a line.
fn style_of(line: &str) -> Option<String> {
    let attrs = crate::markup::line_attributes(line);
    attrs.get("style").map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// The styles that a chapter and its parts ask for.
fn chapter_styles(book: &Snapshot, number: usize, chapter: &ParsedChapter, text: &str, found: &mut Found) {
    let list = book.document().config()["chapterStyles"].as_array();
    let known: BTreeSet<&str> = list.into_iter().flatten().filter_map(|s| s["id"].as_str()).collect();
    let own = chapter.front.metadata["chapterStyle"].as_str().map(str::trim);
    if let (Some(style), Some(place)) = (own, chapter.front.fields.get("chapterStyle"))
        && !style.is_empty()
        && !known.contains(style)
    {
        let problem = MarkProblem::UnknownChapterStyle { style: style.into(), part: false };
        found.push((problem, place.start.utf16..place.end.utf16));
    }
    for (index, b) in chapter.blocks().enumerate() {
        if !matches!(&b.kind, BlockKind::Begin(name) if &**name == "part") {
            continue;
        }
        let style = b.attrs.get("style").map(|s| s.trim()).filter(|s| !s.is_empty());
        let Some((style, range)) = style.zip(chapter.range(index)) else { continue };
        let place = range.start.utf16..range.end.utf16;
        if !known.contains(style) {
            found.push((MarkProblem::UnknownChapterStyle { style: style.into(), part: true }, place.clone()));
        }
        if index > 0 {
            found.push((MarkProblem::StyleMidChapter { style: style.into(), section: false }, place));
        }
    }
    let sections = book.diagnostics().iter().filter(|d| d.code == "partStyleMidChapter");
    for s in sections.filter_map(|d| d.source).filter(|s| s.chapter == number) {
        let Some(line) = text.get(s.bytes()) else { continue };
        let trimmed = line.trim_start();
        let start = s.start.utf16 + line.len() - trimmed.len();
        let end = start + Offset::len_of(trimmed.trim_end()).utf16;
        let style = style_of(trimmed.trim_end()).unwrap_or_default().into();
        found.push((MarkProblem::StyleMidChapter { style, section: true }, start..end));
    }
}

/// Pages of a comic that name a template, which only composed pages have.
fn page_fences(chapter: &ParsedChapter, text: &str, found: &mut Found) {
    for (index, script) in chapter.comics() {
        if script.kind != comics::Kind::Page || !script.properties.values.contains_key("template") {
            continue;
        }
        let Some(range) = chapter.range(index) else { continue };
        let line = text.get(range.bytes()).and_then(|s| s.lines().next()).unwrap_or_default();
        // The fence with the spaces before it.
        let before = text[..range.start.utf8].rfind('\n').map_or(0, |n| n + 1);
        let start = range.start.utf16 - Offset::len_of(&text[before..range.start.utf8]).utf16;
        found.push((MarkProblem::ShortPageFence, start..range.start.utf16 + Offset::len_of(line).utf16));
    }
}

pub(super) fn review(book: &Snapshot, number: usize, chapter: &ParsedChapter, text: &str, found: &mut Found) {
    fullwidth_marks(chapter, text, found);
    chapter_styles(book, number, chapter, text, found);
    page_fences(chapter, text, found);
}
