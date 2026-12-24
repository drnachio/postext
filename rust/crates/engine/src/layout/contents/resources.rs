//! Lists of figures, of tables or of any other resource type. Each row
//! has the number and the caption of a resource and the page it stands
//! on, which is rarely the page that cites it.
use super::{Format, Layout, Level, Ready, group_rank};
use crate::{
    Block, BlockId, Document, Inline, Result,
    layout::{Item, Plan},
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
fn sentence(text: &str) -> Option<usize> {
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
fn runs(plan: &Plan<'_>, raw: &str) -> Runs {
    let text = Parser::snippet(raw, plan.doc.config());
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
                    let known = plan.outline.resource_key(key).and_then(|key| plan.outline.resources.get(key));
                    known.map(|label| label.brief()).unwrap_or_default().into()
                }
            },
            _ => part.into(),
        };
        out.push(&words.replace(['\u{2028}', '\n'], " "), &marks);
    }
    out
}

struct Row<'a> {
    head: Option<&'a super::Target>,
    entry: ContentsEntry,
    text: Text,
    group: &'a str,
}

/// The resource as cited. Its words can come from a `:::figure` of the
/// chapter and those of a table from the block that contains it.
fn model<'a>(plan: &Plan<'a>, at: BlockId, key: &str) -> Option<Cow<'a, Value>> {
    let chapter = &plan.chapters[at.chapter];
    let block = chapter.block(at.index)?;
    if matches!(&block.kind, crate::BlockKind::Resource(own) if own.as_ref() == key) {
        return plan.doc.block_resource(block);
    }
    Some(plan.doc.resource(key)?.with_figure_words(chapter.figure_words(key)))
}

fn setting<'a>(b: &'a Block, own: &'a Value, key: &str, choices: [&str; 2]) -> &'a str {
    b.attrs.get(key).map(|s| s.trim()).filter(|s| choices.contains(s)).or_else(|| own[key].as_str()).unwrap_or_default()
}

fn prefix<'a>(doc: &'a Document, group: &str) -> &'a str {
    doc.type_for_resource(group).and_then(|t| t["captionPrefix"].as_str()).unwrap_or_default().trim()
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
        let head = b.attrs.get("keep").and_then(|v| group_rank(&v.trim().to_ascii_lowercase())).filter(|&n| n > 0);
        let mut rows = Vec::new();
        let mut levels = BTreeMap::<&str, Level>::new();
        let mut opened = 0;
        let mut pending = None;
        for (before, at, key) in &plan.outline.numbered {
            self.job.cancel.check()?;
            // A heading above the rank of the groups closes the last one.
            for target in &plan.outline.contents[opened..*before] {
                if let Some(head) = head
                    && (1..=head).contains(&target.level)
                {
                    pending = (target.level == head).then_some(target);
                }
            }
            opened = *before;
            let Some(label) = plan.outline.resources.get(key) else { continue };
            let Some(spec) = model(plan, *at, key) else { continue };
            let group = spec["typeId"].as_str().unwrap_or("figure");
            let Some(&group) = types.iter().find(|t| **t == group) else { continue };
            let own = &format.settings["lists"][group];
            let number: Arc<str> = if setting(b, own, "label", ["number", "prefixed"]) == "prefixed" {
                let prefix = prefix(plan.doc, group);
                match (prefix.is_empty(), label.number.is_empty()) {
                    (false, false) => format!("{prefix}\u{a0}{}", label.number).into(),
                    (false, true) => prefix.into(),
                    _ => label.number.as_str().into(),
                }
            } else {
                label.number.as_str().into()
            };
            let caption = |raw: &str| runs(plan, raw).folded();
            let short = spec.get("listCaption").map(crate::layout::objects::text).map(caption);
            let mut text = short.unwrap_or_else(|| {
                let full = caption(crate::layout::objects::text(&spec["caption"]));
                match sentence(&full.value) {
                    Some(end) if setting(b, own, "caption", ["full", "sentence"]) == "sentence" => {
                        full.head(full.value[..end].trim_end().encode_utf16().count())
                    }
                    _ => full,
                }
            });
            let title = text.value.clone();
            if title.is_empty() {
                // It holds the line of the leader and of the folio.
                text = Text::plain("\u{a0}", 0);
            }
            let place = plan.places.resources.get(key);
            let entry = ContentsEntry {
                target: *at,
                level: 1,
                numbered: !number.is_empty(),
                number,
                title,
                subtitle: None,
                label: place.map(|(_, folio)| folio.label.clone()),
                leader: None,
                destination: place.map(|(block, _)| *block),
                continued: false,
                resource: Some(key.clone()),
            };
            if !levels.contains_key(group) {
                levels.insert(group, format.list(group)?);
            }
            rows.push(Row { head: pending.take(), entry, text, group });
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
            for target in plan.outline.contents.iter().filter(|t| t.level == n && t.numbered && !t.number.is_empty()) {
                if let Some(line) = self.worker.mark(&target.number, &level.marker, page)? {
                    level.width = level.width.max(line.natural);
                }
            }
            heads = Some((level, format.entry(n, false)?));
        }
        let mut ready = Vec::with_capacity(rows.len());
        for (row, mark) in rows.into_iter().zip(marks) {
            if let Some(target) = row.head
                && let Some((numbered, plain)) = &heads
            {
                let (mut entry, title) = target.resolve(plan, format)?;
                entry.label = None;
                entry.subtitle = None;
                let level = if target.numbered { numbered } else { plain };
                let mark = if target.numbered { self.worker.mark(&target.number, &level.marker, page)? } else { None };
                let (style, marker) = level.beside(mark.as_ref());
                ready.push(Ready { entry, title, style, marker });
            }
            let (style, marker) = levels[row.group].beside(mark.as_ref());
            ready.push(Ready { entry: row.entry, title: row.text, style, marker });
        }
        self.set(list, id, b, ready, head, width, format)
    }
}
