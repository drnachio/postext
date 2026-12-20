use super::super::{
    spreads::Item,
    story::{Inline, Story},
};
use super::{Anchor, OrderedStory, Within};
use indexmap::IndexMap;
fn collect<'a>(out: &mut Vec<Anchor<'a>>, root: &'a Item, paragraph: usize, within: Within) {
    let mut stack = vec![root];
    while let Some(item) = stack.pop() {
        let mut add = |story: &'a str| {
            if !story.is_empty() {
                out.push(Anchor { item, paragraph, within, story })
            }
        };
        if let Some(f) = &item.text_frame {
            add(&f.story)
        }
        for path in &item.text_paths {
            add(&path.story)
        }
        stack.extend(item.children.iter().rev());
    }
}
fn nested(parent: Within, child: Within) -> Within {
    if parent == Within::Text { child } else { parent }
}
fn anchors(story: &Story) -> Vec<Anchor<'_>> {
    let mut out = Vec::new();
    let mut pending = Vec::new();
    for (i, top) in story.paragraphs.iter().enumerate() {
        pending.push((std::slice::from_ref(top), Within::Text));
        while let Some((paragraphs, within)) = pending.pop() {
            for p in paragraphs {
                for inline in p.runs.iter().flat_map(|r| &r.content) {
                    match inline {
                        Inline::Item { item } => collect(&mut out, item, i, within),
                        Inline::Footnote { paragraphs } => pending.push((paragraphs, nested(within, Within::Footnote))),
                        Inline::Endnote { paragraphs, .. } => {
                            pending.push((paragraphs, nested(within, Within::Footnote)))
                        }
                        Inline::Note { paragraphs } => pending.push((paragraphs, nested(within, Within::Note))),
                        Inline::Table { table } => {
                            let inside = nested(within, Within::Table);
                            for cell in &table.cells {
                                for item in &cell.items {
                                    collect(&mut out, item, i, inside)
                                }
                                pending.push((&cell.paragraphs, inside))
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    out
}
pub(super) fn attach<'a>(entries: &mut IndexMap<&'a str, OrderedStory<'a>>) {
    for host in 0..entries.len() {
        for a in anchors(entries[host].story) {
            let Some(child) = entries.get_index_of(a.story) else { continue };
            if host == child || entries[child].flags.anchored || !entries[child].frames.is_empty() {
                continue;
            }
            entries[child].flags.anchored = true;
            entries[child].flags.unplaced = false;
            entries[host].anchored.push(a)
        }
    }
    let mut reached = vec![false; entries.len()];
    let mut pending: Vec<_> =
        entries.values().enumerate().filter_map(|(i, e)| (!e.flags.anchored).then_some(i)).collect();
    while let Some(i) = pending.pop() {
        if std::mem::replace(&mut reached[i], true) {
            continue;
        }
        pending.extend(entries[i].anchored.iter().filter_map(|a| entries.get_index_of(a.story)))
    }
    // A disconnected cycle cannot hide all of its stories. Keep the
    // earlier entries visible as roots and only retain already safe edges.
    for i in 0..entries.len() {
        if reached[i] {
            continue;
        }
        entries[i].flags.anchored = false;
        entries[i].flags.unplaced = true;
        let mut edges = std::mem::take(&mut entries[i].anchored);
        edges.retain(|a| entries.get_index_of(a.story).is_some_and(|j| reached[j]));
        entries[i].anchored = edges;
        reached[i] = true
    }
}
