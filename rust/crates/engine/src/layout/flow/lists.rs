//! Lists that give space back: an item that lacks a fraction of a line to
//! keep one more of them at the foot of its column takes it from the
//! space between the items (`headings.balancing.shrinkListSpacing`).
use super::{BLK_FLAG_LIST, BLK_FLAG_LIST_GIVES, BLK_FLAG_LIST_OPENS, Content, Geometry, Item, Role};
use crate::{BlockKind, markup::Inline};

pub(super) fn give(styles: &crate::Styles) -> bool {
    let v = &styles.settings["headings"]["balancing"];
    v["enabled"] != false && v["shrinkListSpacing"] == true
}

pub(super) fn flags(plan: &Geometry<'_>, item: &Item) -> u32 {
    if !matches!(item.role, Role::ListItem(_)) || !matches!(item.content, Content::Text { .. }) {
        return 0;
    }
    let Some(chapter) = plan.chapters.get(item.id.chapter) else { return BLK_FLAG_LIST };
    let above = (0..item.id.index)
        .rev()
        .filter_map(|i| chapter.block(i))
        .filter(|b| b.footnote.is_none())
        .find(|b| !matches!(b.kind, BlockKind::Begin(_) | BlockKind::End(_) | BlockKind::Directive(_)));
    let opens = !above.is_some_and(|b| matches!(b.kind, BlockKind::ListItem(..)));
    // The notes that its lines cite take their room at the same foot.
    let cites = plan.styles.settings["footnotes"]["placement"] != "chapterEnd"
        && chapter
            .block(item.id.index)
            .is_some_and(|b| b.text.spans.iter().any(|span| matches!(span.role, Inline::Footnote(_))));
    BLK_FLAG_LIST | if opens { BLK_FLAG_LIST_OPENS } else { 0 } | if cites { BLK_FLAG_LIST_GIVES } else { 0 }
}
