//! A named frame may live in a chapter the host lays out in a separate
//! session. Carry just its source fence and the continuation cursor. No
//! glyph buffers, snapshots, process-local addresses or host paths cross.
use super::{Cursor, Incoming, Item, Job, Origin, Plan, Prepared, Routes, Trials};
use crate::{BlockId, Error, Result, vdt::Role};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub(super) struct Destination {
    pub chapter: usize,
    pub target: String,
    pub goal: Option<String>,
    pub frame: String,
}

impl Destination {
    pub(super) fn send(
        self,
        plan: &Plan<'_>,
        input: &Prepared,
        (story, items): (usize, &[Item]),
        origin: &Origin,
        sheets: &mut super::super::Set,
        offsets: [f64; 5],
    ) -> Result<BTreeSet<BlockId>> {
        let here = &input.plan.stories[story];
        let range = input.source.range;
        let chapter = plan.doc.chapter(input.chapter).ok_or(Error::InvalidPosition)?;
        let text = chapter.source.slice(range.start.utf8..range.end.utf8)?;
        let mut native = json!({
            "source":text.as_ref(), "start":range.start.utf16, "body":plan.chapters[input.chapter].front.body.utf16, "story":story,
            "indices":here.indices.iter().filter_map(|i|i.checked_sub(input.source.blocks.start)).collect::<Vec<_>>(),
        });
        // A second jump keeps the original story and its source coordinates.
        if let Some((headings, note)) =
            plan.outline.before_fence.get(&crate::BlockId { chapter: input.chapter, index: input.source.blocks.start })
        {
            native["headings"] = json!(headings);
            native["note"] = (*note).into();
        }
        let mut author = None;
        if let Some(from) = input.received.get(&story).filter(|o| o.remote) {
            let previous = &plan.doc.context().ok_or(Error::InvalidPosition)?.arrivals[from.item];
            native = previous["native"].clone();
            native["source"] =
                plan.doc.chapter(from.item + 1).ok_or(Error::InvalidPosition)?.source.text().as_ref().into();
            author = previous["chapter"].as_u64();
        }
        let sent = transfer_notes(plan, items, origin.cursor, &mut native, author.is_some())?;
        let rule = match &self.goal {
            Some(name) => format!("page:{}#{name}", self.target),
            None => format!("page:{}", self.target),
        };
        native["width"] = origin.width.into();
        native["columns"] = origin.columns.0.into();
        native["gap"] = origin.columns.1.into();
        let mut value = json!({
            "target":self.target, "rule":rule, "frame":self.frame, "fromFrameId":origin.from.as_ref(),
            "head":here.head,"template":input.plan.template.id(),"slot":origin.slot.as_ref(),
            "collapsed":false, "pieces":origin.leaf+1, "headBlockId":origin.from.as_ref(),
            "cut":{"child":origin.cursor.item,"line":origin.cursor.line,"widths":[{"fromLine":0,"width":origin.width}]},
            "native":native,
        });
        value["orderedLevelIndentsPx"] = json!(offsets);
        if origin.cursor.line > 0
            && let Some(Item { content: super::Content::Text { paragraph, .. }, .. }) = items.get(origin.cursor.item)
            && let Some(line) = paragraph.lines.get(origin.cursor.line)
        {
            value["cut"]["resume"] = line.plain.start.into();
        }
        let mut numbers = vec![];
        for (i, index) in here.indices.iter().enumerate() {
            let id = BlockId { chapter: items.first().map_or(input.chapter, |it| it.id.chapter), index: *index };
            let prefix = plan.outline.prefixes.get(&id);
            let number = plan.outline.heading_values.get(&id);
            if prefix.is_none() && number.is_none() {
                continue;
            }
            let mut item = json!({"at":i+1});
            if let Some(p) = prefix {
                item["prefix"] = p.as_str().into();
            }
            if let Some(n) = number {
                item["value"] = (*n).into();
            }
            if let Some(r) = plan.outline.chapters.get(&id).filter(|r| !r.number.is_empty()) {
                item["chapterNumber"] = r.number.as_ref().into();
            }
            numbers.push(item);
        }
        if !numbers.is_empty() {
            value["numbers"] = numbers.into();
        }
        if let Some(frame) = self.goal {
            value["targetFrame"] = frame.into();
        }
        if let Some(author) = author {
            value["chapter"] = author.into();
            if let Some(earlier) = input.received.get(&story).and_then(|o| plan.doc.context()?.arrivals.get(o.item))
                && let Some(widths) = earlier["orderedLevelIndentsPx"].as_array()
            {
                value["orderedLevelIndentsPx"] = widths.clone().into();
            }
        }
        if let Some(mark) = &origin.mark {
            value["fromMark"] = mark.as_ref().into();
        }
        let page = sheets
            .pages
            .iter_mut()
            .find(|p| p.info.frames.iter().any(|f| f.id == origin.from && f.facing.is_none()))
            .ok_or(Error::InvalidPosition)?;
        let outgoing = &mut Arc::make_mut(&mut page.info).outgoing;
        let outbox = Arc::make_mut(outgoing.get_or_insert_default());
        outbox.transferred.extend(items.iter().skip(origin.cursor.item).map(|i| i.id));
        outbox.jumps.push(value);
        Ok(sent)
    }
}

/// Keep the first call of each note with its text, including a cut in
/// the middle of a paragraph. Both halves must see all definitions to
/// resolve calls and their original numbers. Only one half sets the note.
fn transfer_notes(
    plan: &Plan<'_>,
    items: &[Item],
    cut: Cursor,
    native: &mut Value,
    forwarded: bool,
) -> Result<BTreeSet<BlockId>> {
    let mut seen = BTreeSet::new();
    let mut sent = BTreeSet::new();
    let mut calls = vec![];
    let mut extra = String::new();
    for (i, item) in items.iter().enumerate() {
        let id = item.id;
        let c = &plan.chapters[id.chapter];
        let Some(block) = c.block(id.index) else { continue };
        let row = match &item.content {
            super::Content::Text { paragraph, .. } if cut.line > 0 => {
                paragraph.lines.get(cut.line).map_or(usize::MAX, |l| l.source.start)
            }
            _ => 0,
        };
        for (n, span) in block.text.spans.iter().enumerate() {
            let Some(key) = plan.outline.note_key(id, n, &span.role) else { continue };
            let Some(&definition) = plan.outline.notes.get(&(id.chapter, key.clone())) else { continue };
            if !seen.insert(definition) {
                continue;
            }
            let Some(range) = c.range(definition.index) else { continue };
            let mut start = range.start.utf16;
            let mut can_move = true;
            if forwarded {
                if let Some(old) = native["notes"].as_array().and_then(|a| a.iter().find(|f| f["key"] == key.as_ref()))
                {
                    start = index(&old["start"])?;
                    can_move = old["carry"] != false;
                } else {
                    continue;
                }
            } else {
                let source = &plan.doc.chapter(id.chapter).ok_or(Error::InvalidPosition)?.source;
                let definition = source.slice(range.start.utf8..range.end.utf8)?;
                extra.push_str("\n\n[^");
                extra.push_str(key);
                extra.push_str("]: ");
                extra.push_str(definition.as_ref());
            }
            let carry = can_move
                && (i > cut.item
                    || (i == cut.item && block.text.original(span.range.start).unwrap_or_default() >= row));
            if carry {
                sent.insert(definition);
            }
            let number = plan.outline.note_numbers.get(&(id.chapter, key.clone()));
            calls.push(json!({"key":key.as_ref(),"start":start,"number":number,"carry":carry}));
        }
    }
    if !extra.is_empty()
        && let Value::String(source) = &mut native["source"]
    {
        source.push_str(&extra);
    }
    if forwarded || !calls.is_empty() {
        native["notes"] = calls.into();
    }
    Ok(sent)
}

#[derive(Default)]
pub(super) struct Notes {
    pub(super) sent: BTreeSet<BlockId>,
    target: Option<BlockId>,
    pending: BTreeMap<BlockId, Vec<Item>>,
}

impl Routes {
    pub(in crate::layout) fn import_notes(&mut self, entry: &Value, notes: &mut Vec<Item>) {
        let Some(to) = self.notes.target.take() else { return };
        let Some(calls) = entry["native"]["notes"].as_array() else { return };
        self.notes.pending.entry(to).or_default().extend(notes.drain(..).filter(
            |i| matches!(&i.role, Role::Note(k) if calls.iter().any(|c|c["carry"]!=false&&c["key"]==k.as_ref())),
        ));
    }

    pub(in crate::layout) fn carry_notes(&mut self, id: BlockId, framed: &mut Vec<BlockId>, notes: &mut Vec<Item>) {
        if let Some(extra) = self.notes.pending.remove(&id) {
            framed.extend(extra.iter().map(|i| i.id));
            notes.extend(extra);
        }
        if !self.notes.sent.is_empty() {
            notes.retain(|i| !self.notes.sent.contains(&i.id));
            self.notes.sent.clear();
        }
    }
}

fn bad() -> Error {
    Error::Manifest("book.json: invalid story continuation".into())
}

fn index(v: &Value) -> Result<usize> {
    v.as_u64().and_then(|n| u32::try_from(n).ok()).map(|n| n as usize).ok_or_else(bad)
}

impl Trials<'_, '_> {
    /// Pick the same free chain a single-document transfer would take.
    /// The donor is a source fragment, not another physical page.
    pub(in crate::layout::flow::fixed) fn import(
        &mut self,
        entry: &Value,
        input: &mut Prepared,
        stories: &mut [Vec<Item>],
        diagnostics: &mut Vec<crate::Diagnostic>,
        job: &Job<'_>,
    ) -> Result<()> {
        // A staged donor is a single fence and its note definitions.
        // Never skip an ordinary chapter on the strength of the context.
        let source = &self.plan.chapters[input.chapter];
        let range = &input.source.blocks;
        if range.start != 0 || source.blocks().skip(range.end).any(|b| b.footnote.is_none()) {
            return Err(bad());
        }
        let data = &entry["native"];
        let story = index(&data["story"])?;
        let head = entry["head"].as_str().ok_or_else(bad)?;
        let frame = entry["frame"].as_str().ok_or_else(bad)?;
        let target = entry["target"].as_str().ok_or_else(bad)?;
        let chapter = index(&entry["fromChapter"])?;
        let goal = entry["targetFrame"].as_str();
        let cursor = Cursor { item: index(&entry["cut"]["child"])?, line: index(&entry["cut"]["line"])? };
        let items = stories.get_mut(story).ok_or_else(bad)?;
        let item = items.get(cursor.item).ok_or_else(bad)?;
        if cursor.line > super::super::fit::count(item) {
            return Err(bad());
        }
        if self.routes.index.is_none() {
            self.routes.index = Some(Routes::index(self.plan, job)?);
        }
        let receiver = self.routes.index.as_mut().and_then(|i| i.get_mut(target)).and_then(|pages| pages.get_mut(&0));
        let Some(seat) = receiver.and_then(|to| to.choose(goal, head, frame)) else {
            diagnostics.push(
                crate::Diagnostic::warning(
                    "continueTargetMissing",
                    format!("Frame {frame} has no later page named {target}"),
                )
                .with("frame", frame)
                .with("target", target)
                .with("fromChapter", chapter)
                .with("template", entry["template"].clone()),
            );
            return Ok(());
        };
        let width = data["width"].as_f64().filter(|n| n.is_finite() && *n > 0.).ok_or_else(bad)?;
        let columns = index(&data["columns"])?;
        let gap = data["gap"].as_f64().filter(|n| n.is_finite() && *n >= 0.).ok_or_else(bad)?;
        if !(1..=64).contains(&columns) {
            return Err(bad());
        }
        let origin = Origin {
            remote: true,
            item: input.chapter - 1,
            cursor,
            leaf: seat.leaf,
            from: entry["fromFrameId"].as_str().ok_or_else(bad)?.into(),
            chapter,
            page: 0,
            mark: entry["fromMark"].as_str().map(Arc::from),
            slot: seat.slot,
            width,
            columns: (columns, gap),
            attrs: input.attrs(story).map(|(id, attrs)| (id, attrs.into_owned())),
        };
        let page = self
            .origin_page(items)
            .or_else(|| Some(Arc::new(input.again(input.plan.template.clone(), input.formats.clone()))));
        self.routes.notes.target = Some(seat.first);
        self.routes.deferred |= seat.leaf > 0;
        self.routes.pending.entry(seat.first).or_default().push(Incoming {
            name: seat.name,
            indices: std::mem::take(&mut input.plan.stories[story].indices),
            origin,
            items: std::mem::take(items),
            page,
        });
        Ok(())
    }
}
