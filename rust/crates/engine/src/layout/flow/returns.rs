//! Enter, Shift+Enter and a join in a standalone column. Keep the
//! measurements outside the changed paragraphs. A new block may change
//! every following ID, so rebuild the compact location index of the page.
//! A larger chapter or a column that spills uses ordinary recomposition.
use super::{LineRole, PageBreak, Role, region, resume};
use crate::{
    Block, BlockId, Document, Edit, Error, Inline, Offset, Result, Session, Snapshot, Stage, Statistics,
    layout::{
        Measured,
        edit::{Damage, Recomposition, Reflow},
    },
    runtime::Job,
    sequence::Sequence,
    vdt::{ChapterIndex, Entry, Influence, Location},
};
use std::sync::Arc;

const FIRST: BlockId = BlockId { chapter: 0, index: 0 };

// A new link, directive or label needs the book's definitions and targets.
// Generated text, ornaments and numbered blocks require a fresh index.
fn simple(b: &Block) -> bool {
    super::super::edit::independent(b, false, false)
        && b.text.given.is_none()
        && b.text.spans.iter().all(|s| matches!(s.role, Inline::Text | Inline::Code))
}

pub(in crate::layout) fn attempt(
    old: &Snapshot,
    doc: &Document,
    edit: &Edit<'_>,
    session: &mut Session,
    job: &mut Job<'_>,
) -> Result<Option<Recomposition>> {
    if !edit.text.contains('\n') && edit.bytes.is_empty() {
        return Ok(None);
    }
    if old.page_count() != 1
        || doc.chapter_count() != 1
        || doc.context().is_some()
        || !old.unreserved
        || super::furniture::marks::used(old.styles())
        || old.styles().page.side.is_some()
        || old.styles().settings["lineNumbers"]["enabled"] == true
        || old.styles().page.columns != 1
        || !old.sheets.is_empty()
        || old.diagnostics.touches_tail(FIRST, 0)
        || old.asks.iter().any(|ask| *ask != Default::default())
        || old.book.as_ref().is_some_and(|book| book.outline.dependent)
    {
        return Ok(None);
    }
    let prev = old.chapters.get(0).ok_or(Error::InvalidPosition)?;
    let page = old.page(0).ok_or(Error::InvalidPosition)?;
    let source = &doc.chapter(0).ok_or(Error::InvalidPosition)?.source;
    if prev.exchange.is_some()
        || prev.seeded.is_some()
        || prev.frames.is_some()
        || page.columns.len() != 1
        || page.fragments.len() != prev.entries.len()
        || page.composed.is_some()
        || !page.heading_bands.is_empty()
        || !page.note_areas.is_empty()
        // The running text is unchanged on this page. The guard above
        // excludes headers which read a word from the body.
        || page.decoration_sources.iter().any(|d| !matches!(d, crate::vdt::DecorationSource::Header(_) | crate::vdt::DecorationSource::Footer(_)))
        || !prev.parsed.diagnostics.is_empty()
        || prev.parsed.leading != Offset::ZERO
        || source.len().utf8 > 65536
        || edit.bytes.len() > 65536
        || edit.text.len() > 65536
    {
        return Ok(None);
    }
    if !edit.text.contains('\n')
        && (edit.bytes.is_empty()
            || !old
                .document()
                .chapter(0)
                .ok_or(Error::InvalidPosition)?
                .source
                .slice(edit.bytes.clone())?
                .contains('\n'))
    {
        return Ok(None);
    }
    let Some(base) = old.entry(FIRST).and_then(|e| e.measured.as_deref()) else { return Ok(None) };
    if base.style.hidden || base.style.span || base.style.keep_next || base.style.break_before != PageBreak::Auto {
        return Ok(None);
    }
    let before = &prev.parsed;
    for (index, (entry, block)) in prev.entries.iter().zip(before.blocks()).enumerate() {
        let Some(record) = entry.measured.as_deref() else { return Ok(None) };
        let f = &page.fragments[index];
        if f.block != (BlockId { chapter: 0, index })
            || f.role != Role::Paragraph
            || f.object.is_some()
            || f.first_line != 0
            || !f.last
            || f.anchor.is_some()
            || f.generated.is_some()
            || f.lines.iter().any(|line| line.role != LineRole::Body)
            || record.paragraph.opening.is_some()
            || record.poem.is_some()
            || !simple(block)
            || entry.influence != Influence::Free
            || entry.locations.as_ref() != [Location { page: 0, fragment: index }]
            || record.style != base.style
            || record.width != base.width
            || record.opening.is_some()
            || record.text != block.text
            || record.length != block.length.utf16
        {
            return Ok(None);
        }
    }

    // One page only. Reading the actual chapter also detects a new heading,
    // a list, a definition or an opening fence at the start of a new line.
    let parsed = session.parser.chapter(doc, 0)?;
    if parsed.is_empty()
        || parsed.leading != Offset::ZERO
        || !parsed.diagnostics.is_empty()
        || parsed.blocks().any(|b| !simple(b))
    {
        return Ok(None);
    }
    // A reference definition can disappear from the visible blocks.
    // Require every gap to consist only of paragraph separators.
    let mut end = 0;
    for i in 0..parsed.len() {
        let span = parsed.range(i).ok_or(Error::InvalidPosition)?;
        if end > span.start.utf8 || !source.slice(end..span.start.utf8)?.trim().is_empty() {
            return Ok(None);
        }
        end = span.end.utf8;
    }
    if !source.slice(end..source.len().utf8)?.trim().is_empty() {
        return Ok(None);
    }
    let prefix = before.blocks().zip(parsed.blocks()).take_while(|(a, b)| a == b).count();
    let suffix = before
        .blocks
        .iter_rev()
        .zip(parsed.blocks.iter_rev())
        .take(before.len().min(parsed.len()) - prefix)
        .take_while(|(a, b)| a == b)
        .count();
    if prefix + suffix == 0 {
        return Ok(None);
    }
    let count = parsed.len() - prefix - suffix;
    let mut entries = Vec::with_capacity(parsed.len());
    let mut items = Vec::with_capacity(parsed.len());
    for (index, block) in parsed.blocks().enumerate() {
        job.cancel.check()?;
        let kept = if index < prefix {
            Some(index)
        } else if index >= parsed.len() - suffix {
            Some(before.len() - (parsed.len() - index))
        } else {
            None
        };
        let record = if let Some(i) = kept {
            prev.entries.get(i).and_then(|e| e.measured.clone()).ok_or(Error::InvalidPosition)?
        } else {
            let paragraph = session.composer.paragraph(block, &base.style, base.width)?;
            let record =
                Measured::new(block.text.clone(), block.length.utf16, base.style.clone(), base.width, paragraph);
            if !record.silent() {
                return Ok(None);
            }
            Arc::new(record)
        };
        items.push(resume::item(BlockId { chapter: 0, index }, &record));
        let entry = Entry {
            locations: Arc::from([Location { page: 0, fragment: index }]),
            measured: Some(record),
            influence: Influence::Free,
        };
        entries.push((Arc::new(entry), Offset::ZERO));
    }
    let Some(new) = region::one_column(old, page, &items, job)? else { return Ok(None) };
    job.pass = 1;
    job.send(Stage::Measure, count, Some(count))?;
    job.page(&new, Some(1))?;
    let lines = new.finding_lines().count();
    let statistics = Statistics {
        reused_paragraphs: prefix + suffix,
        parsed_blocks: parsed.len(),
        measured: count,
        passes: 1,
        composed_pages: 1,
        converged: true,
        ..Statistics::default()
    };
    let chapter =
        ChapterIndex { parsed: Arc::new(parsed), entries: Sequence::from_items(entries), ..prev.as_ref().clone() };
    let snapshot = Snapshot {
        document: doc.clone(),
        chapters: old.chapters.replace(0, Arc::new(chapter), Offset::ZERO),
        pages: old.pages.replace(0, Arc::new(new), lines),
        diagnostics: old.diagnostics.clone().for_revision(true, lines),
        statistics,
        ..old.clone()
    };
    Ok(Some((snapshot, vec![Damage { page: 0, bounds: page.bounds, block: None }], Reflow::Region)))
}
