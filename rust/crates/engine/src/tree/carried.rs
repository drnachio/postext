//! Project the source of a carried story back onto the book's chapters.
//! Only the frame and the text it owns change coordinate systems.
use super::{
    Record,
    marks::place,
    value::{Value, json},
};
use crate::{BlockId, BlockKind, Snapshot};

#[derive(Clone, Copy)]
pub(super) struct Source {
    pub chapter: usize,
    pub start: usize,
    body: usize,
    file: usize,
}

pub(super) fn from(book: &Snapshot, chapter: usize) -> Option<Source> {
    let entry = book.document().context()?.arrivals.get(chapter.checked_sub(1)?)?;
    let at = &entry["native"];
    let unit = |v: &serde_json::Value| v.as_u64().and_then(|n| i32::try_from(n).ok()).unwrap_or_default() as usize;
    Some(Source { file: chapter, chapter: unit(&entry["chapter"]), start: unit(&at["start"]), body: unit(&at["body"]) })
}

impl Source {
    /// The exchange chapter appends each imported frame after its own
    /// blocks, irrespective of where that frame appears on the sheet.
    pub(super) fn offset(self, book: &Snapshot, names: &super::block::Names) -> usize {
        let last = book.chapter(0).and_then(|c| c.len().checked_sub(1)).map(|index| BlockId { chapter: 0, index });
        let own = last.map_or(0, |id| book.interchange_place(id) + (names.index(id) - id.index) + 1);
        let earlier = book
            .document()
            .context()
            .into_iter()
            .flat_map(|b| b.arrivals.iter())
            .take(self.file - 1)
            .map(|j| j["native"]["indices"].as_array().map_or(0, Vec::len) + 2)
            .sum::<usize>();
        own + earlier
    }
    pub(super) fn stamp(self, block: &mut Value, offset: usize) {
        if let Some(i) = block["contentIndex"].as_u64() {
            block["contentIndex"] = (offset + i as usize).into();
        }
        block["sourceChapter"] = self.chapter.into();
        if self.start > 0 {
            Self::shift(block, false, self.start as i32);
        }
    }

    pub(super) fn note(self, book: &Snapshot, id: BlockId, key: &str, block: &mut Value) {
        let Some(local) = book.source(id) else { return };
        let Some(entry) = book.document().context().and_then(|b| b.arrivals.get(id.chapter.saturating_sub(1))) else {
            return;
        };
        let Some(start) = entry["native"]["notes"]
            .as_array()
            .and_then(|notes| notes.iter().find(|n| n["key"] == key))
            .and_then(|n| n["start"].as_u64())
            .and_then(|n| i32::try_from(n).ok())
        else {
            return;
        };
        let Ok(at) = i32::try_from(local.start.utf16) else { return };
        block["sourceChapter"] = self.chapter.into();
        Self::shift(block, false, start - at);
    }

    fn shift(value: &mut Value, source: bool, delta: i32) {
        match value {
            Value::Number(n) if source && *n >= 0. => *n += delta as f64,
            Value::Places(offsets) if source => {
                for n in offsets.iter_mut().filter(|n| **n >= 0) {
                    *n = n.saturating_add(delta);
                }
            }
            Value::Array(values) => values.iter_mut().for_each(|v| Self::shift(v, source, delta)),
            Value::Object(fields) => {
                for (key, child) in fields.fields_mut() {
                    let offset = matches!(
                        key.as_ref(),
                        "sourceStart"
                            | "sourceEnd"
                            | "sourceMap"
                            | "attrSources"
                            | "titleSourceStart"
                            | "titleSourceEnd"
                            | "breakEnd"
                            | "atSource"
                    );
                    Self::shift(child, source || offset, delta);
                }
            }
            _ => (),
        }
    }
}

/// A host lists carried marks under the sending chapter, at the page of
/// the receiver. Marks before the cut have no visible line in this view.
pub(super) fn outline(book: &Snapshot) -> Vec<Value> {
    let mut out = vec![];
    let Some(context) = book.document().context() else { return out };
    for chapter in 1..=context.arrivals.len() {
        let Some(source) = from(book, chapter) else { continue };
        let Some(parsed) = book.chapter(chapter) else { continue };
        for (index, block) in parsed.blocks().enumerate() {
            let id = BlockId { chapter, index };
            if book.locations(id).is_empty() {
                continue;
            }
            let Some(base) = book.source(id).map(|s| s.start.utf16 as i64) else { continue };
            let mut add = |kind: &'static str, at: i64, offset: i64, label: Option<&String>| {
                let Some((page, bounds)) = place(book, id, at.max(0) as usize) else { return };
                let mut item = Record::default();
                item.set("kind", kind)
                    .set("chapter", source.chapter)
                    .set("pageIndex", page)
                    .set("sourceStart", offset + source.start as i64 - source.body as i64);
                if let Some(key) = label {
                    item.set("anchor", json!({"id":key.as_str(),"x":bounds.x,"y":bounds.y}));
                }
                out.push(item.into());
            };
            if matches!(block.kind, BlockKind::Heading(_)) {
                add("heading", base, base, block.attrs.get("id"));
            }
            if block.annotations.is_empty() {
                continue;
            }
            let lines = book
                .locations(id)
                .iter()
                .filter_map(|l| book.page(l.page)?.fragments.get(l.fragment))
                .flat_map(|f| f.lines.iter().filter_map(move |line| book.exchange_line_source(f, line)));
            let spans = lines.map(|s| s.start.utf16 as i64..=s.end.utf16 as i64).collect::<Vec<_>>();
            for mark in block.annotations.iter() {
                let at = base + mark.anchor;
                if !spans.iter().any(|s| s.contains(&at)) {
                    continue;
                }
                match mark.name.as_ref() {
                    "anchor" => add("anchor", at, base + mark.range.start, mark.attrs.get("id")),
                    "index" => add("indexMark", at, base + mark.range.start, None),
                    _ => (),
                }
            }
        }
    }
    out
}
