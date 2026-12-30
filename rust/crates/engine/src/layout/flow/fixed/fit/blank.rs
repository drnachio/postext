//! The end of a story: whether all that is left fits, and the source of one
//! that puts no ink on its page.
use super::{Cursor, Item, count, depth, spacing, unseen};
use crate::layout::Control;
use crate::{BlockKind, ParsedChapter, layout::Content};

/// Whether the story ends in `room`. It reads no further than the foot.
pub(super) fn ends_within(story: &[Item], from: Cursor, room: f64) -> bool {
    let mut total = 0.;
    let mut after = None;
    for (i, item) in story.iter().enumerate().skip(from.item) {
        if let Content::Control(Control::Skip(px)) = item.content {
            total += if after.is_some() || from == Cursor::default() { px } else { 0. };
            continue;
        }
        if count(item) == 0 || unseen(item) {
            continue;
        }
        total += after.map_or(0., |after| spacing(after, item.style.before));
        total += depth(item, if i == from.item { from.line } else { 0 }..count(item));
        after = Some(item.style.after);
        if total > room {
            return false;
        }
    }
    total <= room
}

/// The first and the last block of a story without ink. A paragraph that holds
/// only spaces owns a range even without a line. Room, a break or another
/// directive owns one too, and the frame that holds nothing else goes from the
/// first to the last. Contents without rows have none, and stretch no range.
pub(in crate::layout::flow) fn blank_span(chapter: &ParsedChapter, indices: &[usize]) -> Option<[usize; 2]> {
    let space = |c: char| matches!(c, ' ' | '\t'..='\r' | '\u{feff}' | '\u{2028}' | '\u{2029}');
    let blank = |&&i: &&usize| {
        chapter.block(i).is_some_and(|b| {
            b.kind == BlockKind::Paragraph && !b.text.value.is_empty() && b.text.value.chars().all(space)
        })
    };
    let mut written = indices.iter().filter(blank);
    if let Some(&first) = written.next() {
        return Some([first, written.next_back().copied().unwrap_or(first)]);
    }
    let told = |&&i: &&usize| {
        chapter.block(i).is_some_and(|b| {
            matches!(&b.kind, BlockKind::Directive(name)
                if matches!(name.as_ref(), "space" | "pagebreak" | "columnbreak" | "numbering"))
        })
    };
    let mut told = indices.iter().filter(told);
    told.next().map(|&first| [first, told.next_back().copied().unwrap_or(first)])
}
