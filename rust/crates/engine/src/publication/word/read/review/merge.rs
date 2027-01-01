//! Translate proposals from the export snapshot to the live chapter.
//! Compare intersections before placement and edit the persistent source
//! in descending order so earlier addresses remain stable.
use super::super::Review;
use super::{
    Base, CancellationToken, Change, ChangeStatus, Comment, Diagnostic, Document, Edit, Offset, Plans, Result,
    Revision,
    diff::{self, Hunk},
    invalid, utf16,
};
use crate::{ResourceTarget, Source};
use std::ops::Range;

fn translated(local: &[Hunk], r: &Range<usize>) -> Option<Range<usize>> {
    let first = local.partition_point(|h| h.end < r.start || (h.end == r.start && (h.a != h.end || !r.is_empty())));
    if local.get(first).is_some_and(|h| h.touches(r.start, r.end)) {
        return None;
    }
    let start = if first == 0 {
        r.start
    } else {
        let h = local[first - 1];
        h.to + (r.start - h.end)
    };
    Some(start..start + r.len())
}
/// Whether a new paragraph is in the source already. The comparison of the
/// two sources can take its blank line from one side of it or the other.
fn inserted(local: &[Hunk], at: usize, ours: &[u16], after: &str) -> bool {
    let text: Vec<u16> = after.encode_utf16().collect();
    let near = local.iter().filter(|h| h.a == h.end && h.a >= at && h.a <= at + text.len());
    if text.is_empty() || near.map(|h| h.to - h.b).sum::<usize>() < text.len() {
        return false;
    }
    let before = local.iter().take_while(|h| h.end < at || h.end == at && h.a != h.end).last();
    let pos = before.map_or(at, |h| h.to + (at - h.end));
    ours.get(pos..pos + text.len()) == Some(&text)
}
fn already(local: &[Hunk], r: &Range<usize>, ours: &[u16], after: &str) -> bool {
    if r.is_empty() && inserted(local, r.start, ours, after) {
        return true;
    }
    let first = local.partition_point(|h| h.end < r.start || (h.end == r.start && h.a != h.end));
    let end = local.partition_point(|h| h.a < r.end || (h.a == r.end && h.end == h.a));
    if first >= end {
        return false;
    }
    let left = local[first];
    let right = local[end - 1];
    if left.a < r.start || right.end > r.end {
        return false;
    }
    let Some(a) = left.b.checked_sub(left.a - r.start) else {
        return false;
    };
    let b = right.to + (r.end - right.end);
    ours.get(a..b).is_some_and(|s| s.iter().copied().eq(after.encode_utf16()))
}
fn bounds(text: &Source, range: &Range<usize>) -> Result<(Offset, Offset)> {
    Ok((text.at_utf16(range.start)?, text.at_utf16(range.end)?))
}
struct Inputs<'a> {
    base: &'a [u16],
    live: Option<&'a Source>,
    local: &'a [Hunk],
    fields: &'a [super::field::Field],
    active: super::field::Fields,
    ours: &'a [u16],
}
impl Inputs<'_> {
    fn place(&mut self, edit: Edit, id: &str, exported: &Source) -> Result<Option<Change>> {
        let at = edit.at;
        let before = utf16(self.base.get(at.clone()).ok_or_else(|| invalid("review range outside chapter"))?)?;
        let (start, end) = bounds(exported, &at)?;
        let mut change = Change {
            chapter: id.into(),
            resource: None,
            start,
            end,
            before,
            after: edit.text,
            kind: edit.kind,
            status: ChangeStatus::Conflict,
            reason: None,
            citation_part: edit.citation.as_ref().and_then(|c| c.part),
            citation: edit.citation.map(|c| c.key),
        };
        if let Some(issue) = edit.issue {
            match issue {
                super::Issue::Rejected(reason, before) => {
                    change.before = before;
                    change.reason = Some(reason);
                    change.status = ChangeStatus::Rejected;
                }
                super::Issue::Copies(reason) => change.reason = Some(reason),
            }
        } else if let Some(source) = self.live {
            if already(self.local, &at, self.ours, &change.after) {
                return Ok(None);
            }
            if let Some(pos) = translated(self.local, &at)
                && self.ours.get(pos.clone()) == Some(&self.base[at.clone()])
                && (self.local.is_empty() || self.active.compatible(self.base, self.fields, &at, self.ours, &pos)?)
            {
                (change.start, change.end) = bounds(source, &pos)?;
                change.status = ChangeStatus::Applied;
            } else {
                change.reason = Some("changed-since-export");
            }
        } else {
            change.reason = Some("target-missing");
        }
        Ok(Some(change))
    }
}
pub(super) enum Address<'a> {
    Chapter(&'a Document, Option<usize>),
    Resource(&'a ResourceTarget, Option<&'a Source>),
}

pub(super) fn place(
    address: Address<'_>,
    base: &Base<'_>,
    plans: Plans,
    review: &Review,
    result: &mut Revision,
    cancel: &CancellationToken,
) -> Result<Option<Source>> {
    if plans.edits.is_empty() && plans.comments.is_empty() {
        return Ok(None);
    }
    let (index, resource, live) = match address {
        Address::Chapter(current, index) => (index, None, index.and_then(|i| current.chapter(i)).map(|c| &c.source)),
        Address::Resource(target, live) => (None, Some(target), live),
    };
    let original = plans.original;
    let text = live.map(Source::text);
    let changed = text.as_deref().filter(|s| *s != base.text).map(|s| s.encode_utf16().collect::<Vec<_>>());
    // The usual case is the still-current export. Its source already
    // provides the byte/UTF-16 index and the chapter needs no second copy.
    let snapshot;
    let source = if let Some(s) = live
        && changed.is_none()
    {
        s
    } else {
        snapshot = Source::new(base.text);
        &snapshot
    };
    let ours = changed.as_deref().unwrap_or(&original);
    let local = diff::difference(&original, ours, cancel)?;
    let mut fields = plans.fields;
    fields.sort_unstable_by_key(super::field::Field::start);
    let mut inputs = Inputs { base: &original, live, local: &local, ours, fields: &fields, active: Default::default() };
    let mut order = vec![];
    for edit in plans.edits {
        cancel.check()?;
        let at = edit.at.clone();
        if let Some(mut change) = inputs.place(edit, base.id, source)? {
            change.resource = resource.cloned();
            if change.status == ChangeStatus::Applied {
                if !at.is_empty() {
                    let i = plans.placements.partition_point(|(range, _)| range.end <= at.start);
                    if let Some((_, placed)) = plans.placements.get(i).filter(|(range, _)| range.start < at.end) {
                        change.reason = Some(if *placed { "bookmark-placed" } else { "bookmark-unpaired" });
                    }
                }
                order.push(result.changes.len());
            }
            result.changes.push(change);
        }
    }
    let Some(source) = live else {
        return Ok(None);
    };
    {
        for (id, range) in plans.comments {
            cancel.check()?;
            let Some((author, text)) = review.comments.get(&id) else {
                continue;
            };
            let Some(pos) = translated(&local, &range) else {
                result.diagnostics.push(Diagnostic::warning("docxCommentConflict", "Comment intersects edited source"));
                continue;
            };
            let (start, end) = bounds(source, &pos)?;
            result.comments.push(Comment {
                chapter: base.id.into(),
                resource: resource.cloned(),
                start,
                end,
                author: author.clone(),
                text: text.clone(),
            });
        }
    }
    order.sort_by_key(|&i| {
        let e = &result.changes[i];
        (e.start.utf8, e.end.utf8, i)
    });
    let current = if local.is_empty() { fields.as_slice() } else { inputs.active.live_directives() };
    super::field::check_lines(current, ours, &mut result.changes, &order)?;
    let mut floor = usize::MAX;
    let mut edited: Option<Source> = None;
    for i in order.into_iter().rev() {
        cancel.check()?;
        let change = &mut result.changes[i];
        if change.status != ChangeStatus::Applied {
            continue;
        }
        if change.end.utf8 > floor {
            change.status = ChangeStatus::Conflict;
            change.reason = Some("overlap");
            continue;
        }
        let bytes = change.start.utf8..change.end.utf8;
        if let Some(index) = index {
            result.document = result.document.replace(index, bytes, &change.after)?;
        } else {
            edited = Some(edited.as_ref().unwrap_or(source).replace(bytes, &change.after)?);
        }
        floor = change.start.utf8;
    }
    Ok(edited)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unchanged_boundaries_are_not_conflicts() {
        let insert = Hunk { a: 4, end: 4, b: 4, to: 7 };
        assert_eq!(translated(&[insert], &(4..8)), Some(7..11));
        assert_eq!(translated(&[insert], &(0..4)), Some(0..4));
        assert_eq!(translated(&[insert], &(0..5)), None);
        assert_eq!(translated(&[insert], &(4..4)), None);
        let replace = Hunk { a: 4, end: 6, b: 4, to: 5 };
        assert_eq!(translated(&[replace], &(6..9)), Some(5..8));
        assert_eq!(translated(&[replace], &(5..5)), None);
        assert_eq!(translated(&[replace], &(4..4)), Some(4..4));
    }
}
