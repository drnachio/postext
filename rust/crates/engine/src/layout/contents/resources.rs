//! Lists of figures, of tables or of any other resource type. Each row
//! has the number and the caption of a resource and the page it stands
//! on, which is rarely the page that cites it.
use super::{Format, Layout, Level, Ready, given, group_rank};
use crate::utf16::Utf16 as _;
use crate::{
    Block, BlockId, CancellationToken, Document, Inline, Result,
    layout::{Item, headings::HeadingSource},
    markup::{Marks, Parser, Runs, Text},
    vdt::ContentsEntry,
};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The types an `of` attribute names. None leaves a list of headings.
pub(super) fn types(value: &str) -> Option<Vec<&str>> {
    let types: Vec<_> =
        value.split(|c: char| c == ',' || c.is_whitespace()).map(str::trim).filter(|s| !s.is_empty()).collect();
    (!types.is_empty()).then_some(types)
}

/// End of the first sentence, in bytes. A full stop is left out, and one
/// before a no-break space belongs to an abbreviation.
pub(super) fn sentence(text: &str) -> Option<usize> {
    let end = text.char_indices().find_map(|(i, c)| {
        let next = text[i + c.len_utf8()..].chars().next();
        let spaced = next.is_some_and(|c| c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{202f}'));
        match c {
            '。' => Some(i),
            '！' | '？' => Some(i + c.len_utf8()),
            '.' if spaced => Some(i),
            '!' | '?' | '…' if spaced => Some(i + c.len_utf8()),
            _ => None,
        }
    })?;
    (end > 0 && end < text.trim_end().len()).then_some(end)
}

/// The runs of a caption in a list. References print their label,
/// formulas their source and chips their words. A citation, a note, a
/// swatch or an icon would be out of place there.
fn runs(source: HeadingSource<'_>, raw: &str) -> Runs {
    let text = Parser::snippet(raw, source.doc.config());
    let mut out = Runs::default();
    for (span, part) in text.runs() {
        let marks = Marks { bold: span.marks.bold, italic: span.marks.italic, ..Default::default() };
        let words: Cow<'_, str> = match &span.role {
            Inline::Citation(_) | Inline::Footnote(_) => continue,
            Inline::Object(kind, label) if &**kind == "chip" => label.as_ref().into(),
            Inline::Object(..) => continue,
            Inline::Math(tex) => tex.as_ref().into(),
            Inline::Reference(key) => match span.attrs.get("text") {
                Some(text) => text.into(),
                None => {
                    let known = source.outline.resource_key(key).and_then(|key| source.outline.resources.get(key));
                    known.map(|label| label.brief()).unwrap_or_default().into()
                }
            },
            _ => part.into(),
        };
        out.push(&words.replace(['\u{2028}', '\n'], " "), &marks);
    }
    out
}

pub(super) struct Row<'a> {
    /// The title it opens under, where the list prints titles.
    pub head: Option<(ContentsEntry, Text)>,
    pub entry: ContentsEntry,
    pub text: Text,
    pub group: &'a str,
}

/// The resource as cited. Its words can come from a `:::figure` of the
/// chapter and those of a table from the block that contains it.
fn model<'a>(source: HeadingSource<'a>, at: BlockId, key: &str) -> Option<Cow<'a, Value>> {
    let chapter = &source.chapters[at.chapter];
    let block = chapter.block(at.index)?;
    if matches!(&block.kind, crate::BlockKind::Resource(own) if own.as_ref() == key) {
        return source.doc.block_resource(block);
    }
    Some(source.doc.resource(key)?.with_figure_words(chapter.figure_words(key)))
}

fn setting<'a>(b: &'a Block, own: &'a Value, key: &str, choices: [&str; 2]) -> &'a str {
    b.attrs.get(key).map(|s| s.trim()).filter(|s| choices.contains(s)).or_else(|| own[key].as_str()).unwrap_or_default()
}

fn prefix<'a>(doc: &'a Document, group: &str) -> &'a str {
    doc.type_for_resource(group).and_then(|t| t["captionPrefix"].as_str()).unwrap_or_default().trim()
}

/// Whether the numbers of a list have the word of their type before them.
pub(super) fn prefixed(b: &Block, own: &Value) -> bool {
    setting(b, own, "label", ["number", "prefixed"]) == "prefixed"
}

/// Whether a list prints only the first sentence of each caption.
pub(super) fn shortened(b: &Block, own: &Value) -> bool {
    setting(b, own, "caption", ["full", "sentence"]) == "sentence"
}

pub(super) fn numbered(prefix: Option<&str>, number: &str) -> Arc<str> {
    match prefix.filter(|p| !p.is_empty()) {
        Some(prefix) if number.is_empty() => prefix.into(),
        Some(prefix) => format!("{prefix}\u{a0}{number}").into(),
        None => number.into(),
    }
}

/// The words of a row. A space holds the line of the leader and of the folio
/// where there are none.
pub(super) fn held(text: Text) -> Text {
    if text.value.is_empty() { Text::plain("\u{a0}", 0) } else { text }
}

/// The rows of a list in the order of the book, without their pages.
pub(super) fn rows<'a>(
    source: HeadingSource<'a>,
    b: &Block,
    format: &Format<'_>,
    types: &[&'a str],
    cancel: &CancellationToken,
) -> Result<Vec<Row<'a>>> {
    let head = head(b);
    let mut rows = Vec::new();
    let mut opened = 0;
    let mut pending = None;
    for (before, at, key) in &source.outline.numbered {
        cancel.check()?;
        // A heading above the rank of the groups closes the last one.
        for target in &source.outline.contents[opened..*before] {
            if let Some(head) = head
                && (1..=head).contains(&target.level)
            {
                pending = (target.level == head).then_some(target);
            }
        }
        opened = *before;
        let Some(label) = source.outline.resources.get(key) else { continue };
        let Some(spec) = model(source, *at, key) else { continue };
        let group = spec["typeId"].as_str().unwrap_or("figure");
        let Some(&group) = types.iter().find(|t| **t == group) else { continue };
        let own = &format.settings["lists"][group];
        let number = numbered(prefixed(b, own).then(|| prefix(source.doc, group)), &label.number);
        let caption = |raw: &str| runs(source, raw).folded();
        let short = spec.get("listCaption").map(crate::layout::objects::text).map(caption);
        let text = short.unwrap_or_else(|| {
            let full = caption(crate::layout::objects::text(&spec["caption"]));
            match sentence(&full.value) {
                Some(end) if shortened(b, own) => full.head(full.value[..end].trim_end().utf16_len()),
                _ => full,
            }
        });
        let title = text.value.clone();
        let text = held(text);
        let entry = ContentsEntry {
            target: *at,
            level: 1,
            numbered: !number.is_empty(),
            number,
            title,
            subtitle: None,
            label: None,
            leader: None,
            destination: None,
            continued: false,
            resource: Some(key.clone()),
            book: None,
        };
        let head = pending.take().map(|target: &super::Target| target.resolve(source, format)).transpose()?;
        let head = head.map(|(entry, title)| (ContentsEntry { subtitle: None, ..entry }, title));
        rows.push(Row { head, entry, text, group });
    }
    Ok(rows)
}

pub(super) fn head(b: &Block) -> Option<u8> {
    b.attrs.get("keep").and_then(|v| group_rank(&v.trim().to_ascii_lowercase())).filter(|&n| n > 0)
}

impl Layout<'_, '_, '_> {
    pub(super) fn append_resources(
        &mut self,
        list: &mut Vec<Item>,
        id: BlockId,
        b: &Block,
        width: f64,
        format: &Format<'_>,
        types: &[&str],
    ) -> Result<()> {
        let plan = self.plan;
        let head = head(b);
        let given = plan.outline.given.as_deref();
        let mut rows = match given {
            Some(book) => given::figures(book, b, format, types, self.job.cancel)?,
            None => rows(plan.headings(), b, format, types, self.job.cancel)?,
        };
        let mut levels = BTreeMap::<&str, Level>::new();
        for row in &mut rows {
            if row.entry.book.is_none()
                && let Some((block, folio)) = row.entry.resource.as_ref().and_then(|key| plan.places.resources.get(key))
            {
                row.entry.destination = Some(*block);
                row.entry.label = Some(folio.label.clone());
            }
            if !levels.contains_key(row.group) {
                levels.insert(row.group, format.list(row.group)?);
            }
        }
        // The numbers of each list, and those of its headings, share the
        // width of the widest.
        let page = plan.styles.page.width;
        let mut marks = Vec::with_capacity(rows.len());
        for row in &rows {
            let level = levels.get_mut(row.group).unwrap();
            let mark =
                if row.entry.numbered { self.worker.mark(&row.entry.number, &level.marker, page)? } else { None };
            if let Some(line) = &mark {
                level.width = level.width.max(line.natural);
            }
            marks.push(mark);
        }
        let mut heads = None;
        if let Some(n) = head
            && rows.iter().any(|row| row.head.is_some())
        {
            let mut level = format.entry(n, true)?;
            let of = |(l, numbered, number): (u8, bool, &'_ Arc<str>)| (l == n && numbered).then(|| number.clone());
            let numbers: Vec<_> = match given {
                Some(book) => book.heads.iter().filter_map(|h| of((h.level, h.numbered, &h.number))).collect(),
                None => plan.outline.contents.iter().filter_map(|t| of((t.level, t.numbered, &t.number))).collect(),
            };
            for number in numbers.iter().filter(|n| !n.is_empty()) {
                if let Some(line) = self.worker.mark(number, &level.marker, page)? {
                    level.width = level.width.max(line.natural);
                }
            }
            heads = Some((level, format.entry(n, false)?));
        }
        let mut ready = Vec::with_capacity(rows.len());
        for (row, mark) in rows.into_iter().zip(marks) {
            if let Some((entry, title)) = row.head
                && let Some((numbered, plain)) = &heads
            {
                let level = if entry.numbered { numbered } else { plain };
                let mark = if entry.numbered { self.worker.mark(&entry.number, &level.marker, page)? } else { None };
                let (style, marker) = level.beside(mark.as_ref());
                ready.push(Ready { entry, title, style, marker });
            }
            let (style, marker) = levels[row.group].beside(mark.as_ref());
            ready.push(Ready { entry: row.entry, title: row.text, style, marker });
        }
        self.set(list, id, b, ready, head, width, format)
    }
}
