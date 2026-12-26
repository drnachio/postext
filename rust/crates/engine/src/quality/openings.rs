//! Titles that take the room of the text after them, objects on the pages
//! that a title opens, and titles that do not end on their page.
use crate::{Block, BlockId, BlockKind, Snapshot, SourceRange, style::PageBreak, vdt::*};
use std::{collections::BTreeSet, sync::Arc};

/// What happens where a title stands.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpeningConcern {
    /// The design of a title leaves no line of text in its column, and the
    /// text goes on in another one.
    ClaimsColumn {
        /// Level of the title.
        level: u8,
        /// The element that needs the room. None when the least height of
        /// the design does.
        element: Option<Arc<str>>,
    },
    /// An object floated to a page that a title or a part opens. Only told
    /// when `layout.openerFloats` asks for it.
    FloatOnOpener {
        /// The figure or table. None for a box.
        resource: Option<Arc<str>>,
    },
}

impl OpeningConcern {
    /// The name of the finding in the 1.x report.
    pub fn code(&self) -> &'static str {
        match self {
            Self::ClaimsColumn { .. } => "headingClaimsColumn",
            Self::FloatOnOpener { .. } => "openerFloat",
        }
    }
}

/// One title or object to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpeningNotice {
    /// What happens.
    pub concern: OpeningConcern,
    /// The title, the box, or the block that calls for the figure.
    pub source: Option<SourceRange>,
    /// Zero-based physical page.
    pub page: usize,
}

/// A title whose design goes on past the foot of its page or column.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadingCut {
    /// Level of the title.
    pub level: u8,
    /// Whether it opens the page, and not a column.
    pub opener: bool,
    /// How far the last line of its texts goes past the foot, in document
    /// pixels.
    pub overflow_px: f64,
    /// The title.
    pub source: Option<SourceRange>,
    /// Zero-based physical page.
    pub page: usize,
}

fn opens_page(b: PageBreak) -> bool {
    matches!(b, PageBreak::Page | PageBreak::Odd | PageBreak::Even)
}

impl Snapshot {
    /// Titles that leave no room for their text, then the objects that float
    /// to an opening page when the settings ask to be told.
    pub fn opening_notices(&self) -> Vec<OpeningNotice> {
        let mut out = self.claims();
        if self.styles().settings["layout"]["openerFloats"] == "warn" {
            out.extend(self.floats_on_openers());
        }
        out
    }

    /// The first block of a chapter that is no mark or instruction.
    fn first_text(&self, chapter: usize) -> Option<(BlockId, &Block)> {
        let blocks = self.chapter(chapter)?.blocks().enumerate();
        let mut text = blocks
            .filter(|(_, b)| !matches!(b.kind, BlockKind::Begin(_) | BlockKind::End(_) | BlockKind::Directive(_)));
        text.next().map(|(index, b)| (BlockId { chapter, index }, b))
    }

    fn claims(&self) -> Vec<OpeningNotice> {
        let mut out = vec![];
        // A title that takes its column, until the next one with text.
        let mut open: Option<(usize, BlockId, OpeningConcern)> = None;
        let line = self.styles().body.text.leading;
        for page in self.pages() {
            let text = |c: &&Column| !c.reserved_for_floats;
            let several = page.columns.iter().filter(text).filter(|c| !c.spanning).count() > 1;
            for column in page.columns.iter().filter(text) {
                let own = || {
                    let all = column.fragments.iter().map(|&i| (i, &page.fragments[i]));
                    all.filter(|(_, f)| !f.floating && !matches!(f.role, Role::Note(_)))
                };
                let Some((_, first)) = own().next() else { continue };
                if let Some((from, title, concern)) = open.take()
                    && !self.sent_away(title, first, from != page.index)
                {
                    out.push(OpeningNotice { concern, source: self.source(title), page: from });
                }
                let Some((at, last)) = own().next_back() else { continue };
                let area = page.flow_axes(&self.styles().page).bounds(column.flow_bounds);
                if let Role::Heading(level) = last.role
                    && several
                    && last.first_line == 0
                    && let Some(element) = page.heading_band(at).and_then(|b| b.claim.clone())
                    && area.height - column.used < line - 0.01
                {
                    open = Some((page.index, last.block, OpeningConcern::ClaimsColumn { level, element }));
                }
            }
        }
        out
    }

    /// Whether the text after a title starts elsewhere because the author
    /// asks for it.
    fn sent_away(&self, title: BlockId, next: &Fragment, turned: bool) -> bool {
        let to = next.block;
        if to.chapter != title.chapter {
            return true;
        }
        let Some(chapter) = self.chapter(to.chapter) else { return true };
        let directive = |index: usize, name: &str| {
            chapter.block(index).is_some_and(|b| match &b.kind {
                BlockKind::Directive(own) => &**own == name,
                BlockKind::Begin(own) => name == "pagebreak" && &**own == "part",
                _ => false,
            })
        };
        let between = title.index + 1..to.index;
        between.clone().any(|i| directive(i, "columnbreak"))
            || turned
                && (between.into_iter().any(|i| directive(i, "pagebreak"))
                    || self.paragraph_style(to).is_some_and(|s| opens_page(s.break_before))
                    || next.callout.is_some())
    }

    /// Whether a figure that the text cites was set in the flow of the
    /// columns, where a box across the page cuts them.
    pub(crate) fn floats_at_cut(&self, f: &Fragment) -> bool {
        let doc = self.document();
        let key = f.anchor.as_deref().filter(|_| !f.floating && f.object.is_some());
        let placed =
            |r: &crate::project::Resource| matches!(r.placement(doc, "position").as_str(), Some("here" | "paragraph"));
        let cites = |b: &Block| b.text.spans.iter().any(|s| matches!(s.role, crate::Inline::Reference(_)));
        key.and_then(|k| doc.resource(k)).is_some_and(|r| !placed(r)) && self.block(f.block).is_some_and(cites)
    }

    fn floats_on_openers(&self) -> Vec<OpeningNotice> {
        let mut out = vec![];
        let mut seen = BTreeSet::new();
        for page in self.pages() {
            let opens = |(at, f): (usize, &Fragment)| {
                matches!(f.role, Role::Heading(_))
                    && f.first_line == 0
                    && (self.paragraph_style(f.block).is_some_and(|s| opens_page(s.break_before))
                        || page.heading_band(at).is_some_and(|b| b.starts_page)
                        || self.first_text(f.block.chapter).is_some_and(|(id, _)| id == f.block))
            };
            if page.part_opener().is_none() && !page.fragments.iter().enumerate().any(opens) {
                continue;
            }
            let cut = page.fragments.iter().filter(|f| page.composed.is_none() && self.floats_at_cut(f));
            for f in page.floats().chain(cut).filter(|f| f.parent.is_none() && f.first_line == 0) {
                let boxed = f.callout.is_some();
                // A box beside the text stands where the author fenced it.
                let beside = page.columns.get(f.column).is_some_and(|c| c.reserved_for_floats);
                let key = (f.block.chapter, (!boxed).then(|| f.anchor.clone()), boxed.then_some(f.block));
                if boxed && beside || !seen.insert(key) {
                    continue;
                }
                let source = if boxed { self.enclosed(f.block) } else { self.fragment_source(f) };
                let resource = f.anchor.clone().filter(|_| !boxed);
                out.push(OpeningNotice {
                    concern: OpeningConcern::FloatOnOpener { resource },
                    source,
                    page: page.index,
                });
            }
        }
        out
    }

    /// A container from its opening fence to its closing one.
    fn enclosed(&self, id: BlockId) -> Option<SourceRange> {
        let chapter = self.chapter(id.chapter)?;
        let mut depth = 0;
        let end = (id.index..chapter.len()).find(|&index| {
            match chapter.block(index).map(|b| &b.kind) {
                Some(BlockKind::Begin(_)) => depth += 1,
                Some(BlockKind::End(_)) => depth -= 1,
                _ => (),
            }
            depth == 0
        })?;
        Some(SourceRange { end: chapter.range(end)?.end, ..chapter.range(id.index)? })
    }

    /// Titles whose texts go on past the foot of the page they open, or of
    /// their column. Not among [Snapshot::findings], as in 1.x.
    pub fn heading_cuts(&self) -> Vec<HeadingCut> {
        let mut out = vec![];
        for page in self.pages().filter(|p| p.part_opener().is_none()) {
            let axes = page.flow_axes(&self.styles().page);
            for band in page.heading_bands.iter() {
                let f = &page.fragments[band.fragment];
                let Role::Heading(level) = f.role else { continue };
                let area = match page.columns.get(f.column).filter(|_| !band.opener) {
                    Some(column) => axes.bounds(column.bounds),
                    None => axes.bounds(page.trim),
                };
                let texts = band.elements.iter().filter_map(|e| match &e.content {
                    HeadingContent::Text { lines, .. } => f.lines.get(lines.clone()),
                    _ => None,
                });
                let foot = |l: &PlacedLine| l.exchange_bounds(axes).y + l.exchange_baseline(self.fonts());
                let last = texts.flatten().map(foot).fold(f64::NEG_INFINITY, f64::max);
                let overflow_px = last - area.bottom();
                if overflow_px > 0.5 {
                    let source = self.source(f.block);
                    out.push(HeadingCut { level, opener: band.opener, overflow_px, source, page: page.index });
                }
            }
        }
        out
    }
}
