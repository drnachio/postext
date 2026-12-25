mod inline;
mod readings;
use super::{Damage, Edit};
use crate::{
    Block, BlockId, BlockKind, Document, Error, Inline, Offset, Paragraph, ParsedChapter, Position, Result, Session,
    Snapshot, Source, Statistics,
    layout::{Measured, SheetPlan, Trial, Tried, links, measure::check_equations, outline::needs_math_lookup},
    runtime::Job,
    sequence::Sequence,
    vdt::{ChapterIndex, Entry, Influence, LineRole, Role},
};
use std::sync::Arc;

pub(in crate::layout) struct Change {
    pub id: BlockId,
    pub parsed: Arc<ParsedChapter>,
    pub measured: Arc<Measured>,
    pub measurements: usize,
    placed: Option<Paragraph>,
    linked: bool,
    /// Each setting that balancing tried comes out as before.
    offered: bool,
}

pub(in crate::layout) fn independent(block: &Block, math_enabled: bool, vertical: bool) -> bool {
    block.kind == BlockKind::Paragraph
        && block.attrs.is_empty()
        && block.language.is_none()
        && block.direction.is_none()
        && block.annotations.is_empty()
        && block.footnote.is_none()
        && !block.continues
        && !block.verse
        && block.model.is_none()
        && block.text.spans.iter().all(|s| {
            // A vertical directive can add, remove or move a document
            // warning. Let the chapter pass rebuild its source range.
            if let Inline::Mark(name) = &s.role
                && &**name == "tab"
            {
                return !vertical
                    && s.range.len() == 1
                    && s.replacement.is_some()
                    && s.attrs.keys().all(|k| matches!(k.as_str(), "at" | "align" | "decimal" | "gap" | "leader"));
            }
            if let Inline::Object(kind, _) = &s.role {
                return matches!(kind.as_ref(), "chip" | "swatch")
                    && s.range.len() == 1
                    && s.replacement.is_some()
                    && !s.attrs.keys().any(|key| matches!(key.as_str(), "id" | "href" | "ref" | "anchor"));
            }
            if matches!(s.role, Inline::Ruby(..)) {
                return s.replacement.is_none()
                    && s.attrs
                        .keys()
                        .all(|k| matches!(k.as_str(), "rt" | "group" | "mode" | "pos" | "position" | "align"));
            }
            s.attrs.is_empty()
                && match &s.role {
                    Inline::Text | Inline::Code | Inline::Link(_) => s.replacement.is_none(),
                    Inline::Tabs(count) => *count > 0 && s.range.len() == 1 && s.replacement.is_some(),
                    // Only an atomic inline object with its own delimiters
                    // can be rebuilt without the publication outline.
                    Inline::Math(tex) => {
                        math_enabled
                            && s.range.len() == 1
                            && s.replacement.is_some()
                            && !needs_math_lookup(tex)
                            && !tex.contains("\\label")
                            && !tex.contains("\\tag")
                    }
                    _ => false,
                }
        })
}

fn isolated(s: &Source, at: usize, end: usize, chapter: &ParsedChapter, index: usize) -> bool {
    // An unchanged directive on its own line is also a hard boundary.
    // Only the fence and its immediately adjacent newline are trusted.
    let newline = |a, b| s.slice(a..b).is_ok_and(|v| matches!(v.as_ref(), "\n" | "\r\n"));
    let empty = |a, b| s.slice(a..b).is_ok_and(|v| matches!(v.as_ref(), "\n\n" | "\r\n\r\n"));
    let left = at == 0 || (at >= 2 && empty(at - 2, at)) || (at >= 4 && empty(at - 4, at));
    let right = end == s.len().utf8 || empty(end, end + 2) || empty(end, end + 4);
    let fixed_boundary = |name: &str| {
        matches!(name, "frame" | "composedPage" | "paragraphs" | "columns") || super::super::inset::boxed(name)
    };
    let opens = || {
        index.checked_sub(1).is_some_and(|i| {
            chapter.block(i).is_some_and(|b| matches!(&b.kind,BlockKind::Begin(name) if fixed_boundary(name)))
                && chapter.range(i).is_some_and(|r| newline(r.end.utf8, at))
        })
    };
    let closes = || {
        chapter.block(index + 1).is_some_and(|b| matches!(&b.kind,BlockKind::End(name) if fixed_boundary(name)))
            && chapter.range(index + 1).is_some_and(|r| newline(end, r.start.utf8))
    };
    (left || opens()) && (right || closes())
}

fn self_contained(raw: &str) -> bool {
    !raw.is_empty()
        && !raw.contains(['\n', '\r', '<', '>'])
        && !raw.contains("::")
        && !raw.contains(":gls")
        && !raw.contains(":Gls")
        && !raw.starts_with([' ', '\t', '#', '~'])
        && !raw.starts_with("$$")
        && !raw.starts_with("---")
        && !raw.ends_with([' ', '\t'])
}

pub(super) fn prepare(
    session: &mut Session,
    edit: &Edit<'_>,
    old: &Snapshot,
    doc: &Document,
    cancel: &crate::CancellationToken,
) -> Result<Option<Change>> {
    let Some(id) = old.block_at(Position::new(edit.chapter, edit.bytes.start)) else { return Ok(None) };
    if old.exercises().at(id).is_some() {
        return Ok(None);
    }
    let Some(record) = old.entry(id).and_then(|e| e.measured.as_ref()) else { return Ok(None) };
    let chapter = old.chapter(id.chapter).ok_or(Error::InvalidPosition)?;
    let Some(block) = chapter.block(id.index) else { return Ok(None) };
    let range = chapter.range(id.index).ok_or(Error::InvalidPosition)?;
    let local = |b: &Block| independent(b, record.style.math.enabled, record.style.writing.vertical());
    if edit.bytes.end > range.end.utf8
        || !chapter.diagnostics.is_empty()
        || !local(block)
        || record.text != block.text
        || record.length != block.length.utf16
    {
        return Ok(None);
    }
    let source = &old.document().chapter(id.chapter).ok_or(Error::InvalidPosition)?.source;
    if !isolated(source, range.start.utf8, range.end.utf8, chapter, id.index) {
        return Ok(None);
    }
    let before = source.slice(range.bytes())?;
    if !self_contained(&before) || !inline::owned(block, &before) {
        return Ok(None);
    }
    let next = &doc.chapter(id.chapter).ok_or(Error::InvalidPosition)?.source;
    let end = range.end.utf8 - edit.bytes.len() + edit.text.len();
    let raw = next.slice(range.start.utf8..end)?;
    if !self_contained(&raw) {
        return Ok(None);
    }
    let part = Source::new(raw.as_ref());
    let parsed = session.parser.read(id.chapter, &part, doc.config())?;
    if parsed.len() != 1 || !parsed.diagnostics.is_empty() || parsed.leading != Offset::ZERO {
        return Ok(None);
    }
    let Some(new) = parsed.blocks.get(0) else { return Ok(None) };
    if !local(new) || new.length != part.len() || !inline::owned(new, &raw) || links::printed(&new.text, old.styles()) {
        return Ok(None);
    }
    use super::super::furniture::marks::{headword, used};
    if headword(&block.text) != headword(&new.text) && used(old.styles()) {
        return Ok(None);
    }

    let paragraph = super::super::opening::set(
        &mut session.composer,
        &new.text,
        new.length.utf16,
        &record.style,
        &crate::Measures::uniform(&record.width),
        record.opening.as_deref(),
    )?;
    if new.text.value.contains('\u{fffc}') {
        let mut warned = false;
        check_equations(&paragraph, |_| warned = true);
        if warned {
            return Ok(None);
        }
    }
    let start = chapter.blocks.prefix(id.index);
    let next = chapter.blocks.prefix(id.index + 1);
    let Some(utf8) = next.utf8.checked_sub(start.utf8 + block.length.utf8) else { return Ok(None) };
    let Some(utf16) = next.utf16.checked_sub(start.utf16 + block.length.utf16) else { return Ok(None) };
    let extent = new.length + Offset { utf8, utf16 };
    let blocks = chapter.blocks.replace(id.index, new.clone(), extent);
    let parsed = Arc::new(ParsedChapter { blocks, ..chapter.clone() });
    let measured = Arc::new(
        Measured::new(new.text.clone(), new.length.utf16, record.style.clone(), record.width, paragraph)
            .with_opening(record.opening.clone()),
    );
    let mut candidate = Change { id, parsed, measured, measurements: 1, placed: None, linked: false, offered: false };
    if record.opening.is_none() {
        candidate.check_link(old, record, &mut session.composer, cancel)?;
    }
    if old.entry(id).is_some_and(|e| e.influence == Influence::Offered) {
        candidate.check_offers(old, record, &mut session.composer, cancel)?;
    }
    Ok(Some(candidate))
}

// An unplaced paragraph also participates in earlier break decisions.
// A single row at every possible width leaves the number of rows, gaps,
// keeps and legal cuts invariant, even in a slot it never reaches.
fn stable_row(old: &Paragraph, new: &Paragraph) -> bool {
    let ([a], [b]) = (old.lines.as_ref(), new.lines.as_ref()) else { return false };
    [old, new].iter().all(|p| !p.substituted && !p.emergency && p.tightened.is_none())
        && [a, b].iter().all(|l| !l.overfull && !l.hyphenated && l.missing_glyphs() == 0)
        && a.height == b.height
        && a.baseline == b.baseline
        && old.depth == new.depth
}

fn admissible(p: &Paragraph) -> bool {
    !p.substituted
        && p.missing_glyphs() == 0
        && p.opening
            .as_ref()
            .is_none_or(|o| o.notice.is_none() && o.initial.as_ref().is_some_and(|i| i.unavailable_family.is_none()))
}

fn same_reservation(a: &Paragraph, b: &Paragraph) -> bool {
    match (a.initial(), b.initial()) {
        (None, None) => true,
        (Some(a), Some(b)) => a.rise == b.rise && a.sink == b.sink && a.reserve == b.reserve,
        _ => false,
    }
}

fn same_rows(a: &Paragraph, b: &Paragraph) -> bool {
    a.lines.len() == b.lines.len()
        && a.lines.iter().zip(b.lines.iter()).all(|(a, b)| a.height == b.height && a.baseline == b.baseline)
}

/// The setting of a paragraph that stands on the page: its own, or one that
/// balancing made a line longer or shorter.
fn stood<'a>(view: &Snapshot, id: BlockId, record: &'a Measured) -> Option<&'a Paragraph> {
    if view.entry(id)?.influence != Influence::Offered {
        return Some(&record.paragraph);
    }
    let first = view.fragment(*view.locations(id).first()?)?.lines.iter().find(|l| l.role == LineRole::Body)?;
    let tried = [&record.longer, &record.shorter].into_iter().filter_map(|t| t.get()?.paragraph.as_ref());
    std::iter::once(&record.paragraph).chain(tried).find(|p| p.lines.iter().any(|l| Arc::ptr_eq(l, &first.line)))
}

fn body_rows(f: &crate::Fragment) -> usize {
    if f.opening.is_none() { f.lines.len() } else { f.lines.iter().filter(|l| l.role == LineRole::Body).count() }
}

impl Change {
    pub fn visible(&self) -> &Paragraph {
        self.placed.as_ref().unwrap_or(&self.measured.paragraph)
    }

    fn check_link(
        &mut self,
        old: &Snapshot,
        record: &Measured,
        composer: &mut crate::Composer,
        cancel: &crate::CancellationToken,
    ) -> Result<()> {
        let [loc] = old.locations(self.id) else { return Ok(()) };
        let Some(sheet) = old.page(loc.page).and_then(|p| p.composed.as_ref()) else { return Ok(()) };
        let Some(SheetPlan::Linked(widths)) = old.sheets.get(&sheet.first) else { return Ok(()) };
        let Some(f) = old.fragment(*loc) else { return Ok(()) };
        let [line] = f.lines.as_ref() else { return Ok(()) };
        if f.first_line != 0
            || !f.last
            || self.measured.text.value.contains('\u{fffc}')
            || record.text.value.contains('\u{fffc}')
            || old.diagnostics.on_page(loc.page)
        {
            return Ok(());
        }
        let visible = record.style.writing.measure(f.bounds).max(1.);
        let mut matched = false;
        let mut valid = true;
        for &width in widths {
            cancel.check()?;
            if width == record.width {
                valid &= stable_row(&record.paragraph, &self.measured.paragraph);
                if visible == width {
                    matched = record.paragraph.lines.first() == Some(&line.line);
                }
                continue;
            }
            // Optional probes may encounter a width never reached by this
            // block. Only the normal pass should decide whether it is fatal.
            let mut probe = |m: &Measured| {
                self.measurements += 1;
                composer.text(&m.text, m.length, &m.style, &crate::Measures::uniform(&width))
            };
            let Ok(before) = probe(record) else { return Ok(()) };
            let Ok(after) = probe(&self.measured) else { return Ok(()) };
            valid &= stable_row(&before, &after);
            if visible == width {
                matched = before.lines.first() == Some(&line.line);
                self.placed = Some(after);
            }
        }
        self.linked = valid && matched;
        Ok(())
    }

    /// Try the paragraph a line longer and a line shorter where balancing
    /// did. The columns stand as they are while each trial has the same
    /// answer.
    fn check_offers(
        &mut self,
        old: &Snapshot,
        record: &Measured,
        composer: &mut crate::Composer,
        cancel: &crate::CancellationToken,
    ) -> Result<()> {
        let now = &self.measured;
        if !same_rows(&record.paragraph, &now.paragraph) {
            return Ok(());
        }
        let Some(stood) = stood(old, self.id, record) else { return Ok(()) };
        let limits = Trial::limits(old.styles(), &now.text, &now.style, &now.paragraph);
        let mut stats = Statistics::default();
        for (extra, kept, slot) in [(1, &record.longer, &now.longer), (-1, &record.shorter, &now.shorter)] {
            let Some(trial) = kept.get() else { continue };
            let again = Tried {
                text: &now.text,
                units: now.length,
                style: &now.style,
                paragraph: &now.paragraph,
                opening: now.opening.as_deref(),
            };
            let found = again.set(composer, &mut stats, cancel, (limits, trial.width), extra)?;
            match (&trial.paragraph, &found) {
                (None, None) => (),
                (Some(a), Some(b)) if same_rows(a, b) => {
                    if std::ptr::eq(a, stood) {
                        self.placed = Some(b.clone());
                    }
                }
                _ => return Ok(()),
            }
            let _ = slot.set(Box::new(Trial { limits, width: trial.width, paragraph: found }));
        }
        self.measurements += stats.measured;
        self.offered = true;
        Ok(())
    }

    pub fn fits(&self, view: &Snapshot) -> bool {
        self.safe(view)
            && view
                .entry(self.id)
                .and_then(|e| e.measured.as_ref())
                .is_some_and(|p| same_rows(&p.paragraph, &self.measured.paragraph))
    }

    pub fn safe(&self, view: &Snapshot) -> bool {
        let Some(entry) = view.entry(self.id) else { return false };
        let Some(record) = &entry.measured else { return false };
        let p = &self.measured.paragraph;
        let Some(stood) = stood(view, self.id, record) else { return false };
        if entry.influence == Influence::Pinned
            || entry.influence == Influence::Offered && !self.offered
            || entry.locations.is_empty()
            || !view.statistics().converged
            || p.lines.is_empty()
            || !admissible(p)
            || !admissible(self.visible())
            || !admissible(stood)
            || !same_reservation(p, &record.paragraph)
        {
            return false;
        }
        // A word cut at the foot of a column can be sent on whole, which
        // breaks the paragraph again.
        let cut = |p: &Paragraph| p.lines.iter().any(|l| l.hyphenated);
        if super::super::flow::guarded(view.styles()) && (cut(self.visible()) || cut(stood)) {
            return false;
        }
        if view.diagnostics.covers(self.id) {
            return false;
        }
        let mut next = 0;
        for &place in entry.locations.iter() {
            if let Some(sheet) = view.page(place.page).and_then(|p| p.composed.as_ref())
                // Fixed-frame fitting can choose a different trial on a cut
                // even if the natural paragraph has the same row heights.
                && (p.emergency || record.paragraph.emergency || match view.sheets.get(&sheet.first) {
                    None => true,
                    Some(SheetPlan::Linked(_)) => !self.linked,
                    Some(SheetPlan::Isolated(_)) => false,
                } || p.lines.iter().any(|line| line.hyphenated && !line.text.trim().contains(char::is_whitespace)))
            {
                return false;
            }
            let Some(f) = view.fragment(place) else { return false };
            if f.role != Role::Paragraph
                || f.object.is_some()
                || f.first_line != next
                || f.lines.iter().any(|l| !l.role.is_text())
            {
                return false;
            }
            // A remeasured strip, a split opening or a different initial
            // cannot be repositioned using the natural paragraph's cuts.
            if let Some(expected) = &stood.opening {
                if next == 0 && !f.opening.as_ref().is_some_and(|o| Arc::ptr_eq(o, expected)) {
                    return false;
                }
                for l in f.lines.iter().filter(|l| l.role == LineRole::Body) {
                    if !stood.lines.get(next).is_some_and(|b| Arc::ptr_eq(b, &l.line)) {
                        return false;
                    }
                    next += 1;
                }
            } else {
                next += f.lines.len();
            }
        }
        next == stood.lines.len()
    }

    pub fn publish(
        &self,
        old: &Snapshot,
        doc: &Document,
        region: Option<super::super::flow::Region>,
        job: &mut Job<'_>,
    ) -> Result<(Snapshot, Vec<Damage>)> {
        let id = self.id;
        let chapter = old.chapters.get(id.chapter).ok_or(Error::InvalidPosition)?;
        let entry = old.entry(id).ok_or(Error::InvalidPosition)?;
        let stored = Arc::new(Entry { measured: Some(self.measured.clone()), ..entry.clone() });
        let mut entries = chapter.entries.replace(id.index, stored, Offset::ZERO);
        if let Some(region) = &region {
            for &(index, ref locations) in &region.locations {
                // A changed split may move the edited paragraph itself.
                let current = entries.get(index).ok_or(Error::InvalidPosition)?.as_ref();
                let updated = Arc::new(Entry { locations: locations.clone(), ..current.clone() });
                entries = entries.replace(index, updated, Offset::ZERO);
            }
        }
        let mut pages = old.pages.clone();
        let mut damage = vec![];
        let mut reused_paragraphs = 0;
        if let Some(region) = region {
            reused_paragraphs = region.reused;
            for page in region.pages {
                job.page(&page, Some(pages.len()))?;
                damage.push(Damage { page: page.index, bounds: page.bounds, block: None });
                let count = page.finding_lines().count();
                pages = pages.replace(page.index, Arc::new(page), count);
            }
        } else {
            let mut places = entry.locations.iter().peekable();
            while let Some(&loc) = places.peek().copied() {
                job.cancel.check()?;
                let mut page = old.page(loc.page).ok_or(Error::InvalidPosition)?.clone();
                let fragments = Arc::make_mut(&mut page.fragments);
                let mut bounds = fragments[loc.fragment].paint_bounds();
                while let Some(&placement) = places.next_if(|p| p.page == loc.page) {
                    let f = &mut fragments[placement.fragment];
                    let end = f.first_line + body_rows(f);
                    let mut lines = Vec::with_capacity(f.lines.len());
                    bounds = bounds.union(f.paint_bounds());
                    f.opening = super::super::flow::RowOrigin::Paragraph.place_text(
                        &mut lines,
                        self.visible(),
                        &self.measured.style,
                        f.first_line..end,
                        f.bounds,
                        LineRole::Body,
                    );
                    let old = f.lines.iter().filter(|l| l.role == LineRole::Body);
                    lines
                        .iter_mut()
                        .filter(|l| l.role == LineRole::Body)
                        .zip(old)
                        .for_each(|(new, old)| new.take_row(old));
                    f.lines = lines.into();
                    bounds = bounds.union(f.paint_bounds());
                }
                job.page(&page, Some(pages.len()))?;
                let count = page.finding_lines().count();
                pages = pages.replace(loc.page, Arc::new(page), count);
                let margin = self.measured.style.text.size;
                damage.push(Damage { page: loc.page, bounds: bounds.expand(margin), block: Some(id) });
            }
        }
        self.repaint_shifted(old, chapter, &mut pages, &mut damage, job)?;
        self.commit(old, doc, entries, pages, damage, reused_paragraphs)
    }

    // A shifted UTF-16 position changes rough strokes even when every
    // line, image placement and balloon survives. The chapter's sparse
    // list deliberately excludes solid borders and unplaced directives.
    fn repaint_shifted(
        &self,
        old: &Snapshot,
        chapter: &ChapterIndex,
        pages: &mut Sequence<Arc<crate::Page>, usize>,
        damage: &mut Vec<Damage>,
        job: &mut Job<'_>,
    ) -> Result<()> {
        let Some(blocks) = &chapter.seeded else { return Ok(()) };
        let prev = old.source(self.id).ok_or(Error::InvalidPosition)?.end;
        let next = self.parsed.range(self.id.index).ok_or(Error::InvalidPosition)?.end;
        if prev.utf16 == next.utf16 {
            return Ok(());
        }
        let start = blocks.partition_point(|&i| i <= self.id.index);
        for &index in &blocks[start..] {
            job.cancel.check()?;
            let at = self.parsed.range(index).ok_or(Error::InvalidPosition)?.start.utf16;
            let entry = chapter.entries.get(index).ok_or(Error::InvalidPosition)?;
            for loc in entry.locations.iter() {
                let original = pages.get(loc.page).ok_or(Error::InvalidPosition)?;
                let f = original.fragments.get(loc.fragment).ok_or(Error::InvalidPosition)?;
                let Some(board) = f.comic().and_then(|b| b.relocated(at)) else {
                    continue;
                };
                let mut page = original.as_ref().clone();
                Arc::make_mut(&mut page.fragments)[loc.fragment].object =
                    Some(Arc::new(crate::vdt::Object::Comic(board)));
                let change = Damage { page: page.index, bounds: page.bounds, block: None };
                match damage.binary_search_by_key(&page.index, |d| d.page) {
                    Ok(i) => damage[i] = change,
                    Err(i) => damage.insert(i, change),
                }
                job.page(&page, Some(pages.len()))?;
                let count = page.finding_lines().count();
                *pages = pages.replace(page.index, Arc::new(page), count);
            }
        }
        Ok(())
    }

    pub(in crate::layout) fn commit(
        &self,
        old: &Snapshot,
        doc: &Document,
        entries: Sequence<Arc<Entry>>,
        pages: Sequence<Arc<crate::Page>, usize>,
        damage: Vec<Damage>,
        reused_paragraphs: usize,
    ) -> Result<(Snapshot, Vec<Damage>)> {
        let id = self.id;
        let chapter = old.chapters.get(id.chapter).ok_or(Error::InvalidPosition)?;
        let index = Arc::new(ChapterIndex {
            parsed: self.parsed.clone(),
            entries,
            exchange: chapter.exchange.clone(),
            frames: chapter.frames.clone(),
            seeded: chapter.seeded.clone(),
        });
        let chapters = old.chapters.replace(id.chapter, index, Offset::ZERO);
        let statistics = Statistics {
            reused_paragraphs,
            parsed_blocks: 1,
            measured: self.measurements,
            passes: 1,
            composed_pages: damage.len(),
            reused_pages: pages.len() - damage.len(),
            converged: true,
            ..Statistics::default()
        };
        let before = old.source(id).ok_or(Error::InvalidPosition)?.end;
        let after = self.parsed.range(id.index).ok_or(Error::InvalidPosition)?.end;
        let diagnostics = old.diagnostics.clone().for_revision(before != after, pages.extent());
        let snapshot = Snapshot { document: doc.clone(), chapters, pages, diagnostics, statistics, ..old.clone() };
        Ok((snapshot, damage))
    }
}
