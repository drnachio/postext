//! The notes of a run of text, each with the item that calls it. The pass
//! sets them at the foot of the columns while it places that text
//! (`seats::desk`).
use super::super::{Content, Item};
use crate::{
    BlockId,
    layout::{Control, Plan, inset::Span},
    style::dim,
    vdt::{LineRole, Object, Role},
};
use std::{collections::BTreeMap, ops::Range};

/// How the text that calls a note stands on its page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Site {
    /// In the lines of a column.
    Text,
    /// In a box. The note waits for the text after it.
    Boxed,
    /// In a box of the side column, called with the text beside it.
    Beside,
    /// On a composed page, by its place in the set.
    Sheet(usize),
}

pub(super) struct Citation {
    pub owner: BlockId,
    /// Source of the call in its block.
    pub offset: usize,
    /// The measured note.
    pub item: usize,
    /// The item that holds the call.
    pub at: usize,
    /// The item of the text that it goes with, for an object.
    pub gate: usize,
    pub site: Site,
}

#[derive(Default)]
pub(super) struct Notes {
    /// Those called in the text, in its order, and then those of objects.
    pub list: Vec<Citation>,
    /// Those of objects by the item of the text that each goes with.
    gated: Vec<(usize, usize)>,
    /// How many the text calls.
    pub text: usize,
    /// First items of the chapters after the first one.
    pub chapters: Vec<usize>,
    /// The space and the rule over the first note of a column.
    pub head: f64,
    /// They stand on the odd page of a spread.
    pub spread: bool,
    /// Pages of the book before the first one.
    pub before: usize,
}

impl Notes {
    pub const fn none() -> Self {
        Self { list: Vec::new(), gated: Vec::new(), text: 0, chapters: Vec::new(), head: 0., spread: false, before: 0 }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Notes called by the items of a range, by their place in the list.
    pub fn called(&self, items: Range<usize>) -> Range<usize> {
        let text = &self.list[..self.text];
        text.partition_point(|n| n.at < items.start)..text.partition_point(|n| n.at < items.end)
    }

    /// Notes called in an object.
    pub fn held(&self, item: usize) -> impl Iterator<Item = usize> + '_ {
        let objects = &self.list[self.text..];
        let start = self.text + objects.partition_point(|n| n.at < item);
        (start..self.list.len()).take_while(move |&n| self.list[n].at == item)
    }

    /// Notes of the text and of its objects that go with the items of a
    /// range, by their place in the list.
    pub fn gated(&self, items: Range<usize>) -> Vec<usize> {
        let of = |index: usize| self.gated.partition_point(|n| n.0 < index);
        let mut out = self.called(items.clone()).collect::<Vec<_>>();
        let text = out.len();
        out.extend(self.gated[of(items.start)..of(items.end)].iter().map(|n| n.1));
        out[text..].sort_unstable();
        out
    }
}

fn sheet_passages(fragments: &[crate::Fragment], visit: &mut impl FnMut(BlockId, usize)) {
    for f in fragments {
        if let Some(line) = f.lines.iter().find(|line| line.role == LineRole::Body) {
            visit(f.block, line.line.source.start);
        }
    }
}

/// The parts of blocks that an item sets, in some of its rows: the source
/// where each one starts and where the next one would.
pub(super) fn passages(item: &Item, rows: Option<Span>, visit: &mut impl FnMut(BlockId, Range<usize>)) {
    match &item.content {
        Content::Control(Control::Sheets(set)) => {
            for sheet in &set.pages {
                sheet_passages(&sheet.fragments, &mut |id, from| visit(id, from..usize::MAX));
            }
        }
        Content::Control(Control::Comic { text: Some(text), .. }) => {
            for text in text.iter().flatten() {
                sheet_passages(&text.fragments, &mut |id, from| visit(id, from..usize::MAX));
            }
        }
        Content::Display(d) => {
            if let Some(Object::Comic(board)) = d.object.as_deref()
                && let Some(text) = board.panel_text()
            {
                sheet_passages(&text.fragments, &mut |id, from| visit(id, from..usize::MAX));
            }
        }
        Content::Inset(frame) => {
            for p in frame.pieces(rows.unwrap_or_else(|| (0..frame.rows()).into())) {
                passages(p.item, Some(p.rows), visit);
            }
        }
        Content::Text { paragraph, .. } if !matches!(item.role, Role::Note(_)) => {
            let rows = rows.map_or(0..paragraph.lines.len(), |r| r.start.row..r.end.row);
            if paragraph.lines.get(rows.start).is_some() {
                let start = |row: usize| paragraph.lines.get(row).map_or(usize::MAX, |l| l.source.start);
                visit(item.id, if rows.start == 0 { 0 } else { start(rows.start) }..start(rows.end));
            }
        }
        Content::Designed(_) => visit(item.id, 0..usize::MAX),
        _ => (),
    }
}

/// Take the called notes out of the text. Their items go to `extra`.
pub(super) fn take(items: &mut Vec<Item>, plan: &Plan<'_>, extra: &mut Vec<Item>) -> Notes {
    let settings = &plan.styles.settings["footnotes"];
    if plan.outline.note_numbers.is_empty() || settings["placement"] == "chapterEnd" {
        return Notes::none();
    }
    let mut list = Vec::new();
    let mut offsets = BTreeMap::new();
    for item in items.iter() {
        passages(item, None, &mut |owner, _| {
            let b = plan.chapters[owner.chapter].block(owner.index).unwrap();
            for (i, span) in b.text.spans.iter().enumerate() {
                if let Some(key) = plan.outline.note_key(owner, i, &span.role) {
                    offsets
                        .entry((owner.chapter, key.clone()))
                        .or_insert_with(|| (owner, b.text.original(span.range.start).unwrap_or(0)));
                }
                if let Some(key) = plan.outline.links.call(owner, i) {
                    offsets
                        .entry((owner.chapter, key.clone()))
                        .or_insert_with(|| (owner, b.text.original(span.range.end - 1).unwrap_or(0)));
                }
            }
        });
    }
    items.retain(|item| {
        let Role::Note(key) = &item.role else { return true };
        let k = (item.id.chapter, key.clone());
        let Some(&(owner, offset)) = offsets.get(&k) else { return true };
        list.push(Citation { owner, offset, item: extra.len(), at: 0, gate: 0, site: Site::Text });
        extra.push(item.clone());
        false
    });
    let line = &settings["separator"];
    let size = plan.styles.body.text.size;
    let rule = if line["enabled"] == false { 0. } else { dim(&line["lineWidth"], plan.styles.page.dpi, size, 0.) };
    Notes {
        list,
        head: plan.styles.note.before + rule.max(0.),
        spread: settings["placement"] == "spread",
        before: plan.styles.page.before,
        ..Notes::none()
    }
}

impl Notes {
    /// Find the item that calls each note, once the objects left the text.
    /// `gate` gives the item of the text that an object goes with, and
    /// whether it stands beside it.
    pub(super) fn settle(&mut self, items: &[Item], regular: usize, gate: &BTreeMap<usize, (usize, bool)>) {
        if self.is_empty() {
            return;
        }
        let mut calls = BTreeMap::<BlockId, Vec<usize>>::new();
        for (n, note) in self.list.iter_mut().enumerate() {
            note.item += regular;
            note.at = usize::MAX;
            calls.entry(note.owner).or_default().push(n);
        }
        for (i, item) in items.iter().enumerate() {
            let (gate, beside) = if i < regular {
                (i, false)
            } else {
                let Some(&found) = gate.get(&i) else { continue };
                found
            };
            let (at, site) = match item.content {
                _ if beside => (gate, Site::Beside),
                Content::Inset(_) => (i, Site::Boxed),
                _ => (i, Site::Text),
            };
            let leaves: Option<Vec<&[crate::Fragment]>> = match &item.content {
                Content::Control(Control::Sheets(set)) => Some(set.pages.iter().map(|s| &*s.fragments).collect()),
                Content::Control(Control::Comic { text: Some(text), .. }) => {
                    Some(text.iter().map(|t| t.as_ref().map_or(&[][..], |t| &*t.fragments)).collect())
                }
                _ => None,
            };
            if let Some(leaves) = leaves {
                for (k, leaf) in leaves.into_iter().enumerate() {
                    sheet_passages(leaf, &mut |id, from| {
                        for &n in calls.get(&id).into_iter().flatten() {
                            let note = &mut self.list[n];
                            if note.at == usize::MAX || note.at == i && from <= note.offset {
                                (note.at, note.gate, note.site) = (i, i, Site::Sheet(k));
                            }
                        }
                    });
                }
                continue;
            }
            passages(item, None, &mut |id, _| {
                for &n in calls.get(&id).into_iter().flatten() {
                    let note = &mut self.list[n];
                    if note.at == usize::MAX {
                        (note.at, note.gate, note.site) = (at, gate, site);
                    }
                }
            });
        }
        self.list.sort_by_key(|n| (n.at, n.item));
        self.text = self.list.partition_point(|n| n.at < regular);
        // A note goes with the very item of the text that calls it.
        debug_assert!(self.list[..self.text].iter().all(|n| n.gate == n.at));
        self.gated = (self.text..self.list.len()).map(|n| (self.list[n].gate, n)).collect();
        self.gated.sort_unstable();
        self.chapters = (1..regular).filter(|&i| items[i].id.chapter != items[i - 1].id.chapter).collect();
    }

    /// The notes called in some rows of a box, by their place in the list.
    pub(super) fn in_rows(&self, item: &Item, index: usize, rows: Option<Span>) -> Vec<usize> {
        let mine = self.called(index..index + 1);
        let mut found = vec![];
        if mine.is_empty() {
            return found;
        }
        passages(item, rows, &mut |id, source| {
            found.extend(mine.clone().filter(|&n| self.list[n].owner == id && source.contains(&self.list[n].offset)));
        });
        found.sort_unstable();
        found.dedup();
        found
    }
}
