//! A section describes the content before its end marker. Start the
//! chapter at its first real width and coalesce adjacent pieces.
use super::{BlockId, Result, Story, Writer, folios::notes, twips};
use crate::{
    Block, BlockKind, HeadingSection, PageStyle, ParagraphStyle, Styles,
    layout::{
        furniture::RunningChapter,
        heading_story::{self, HeadingSource},
    },
    publication::word::{
        columns::{columns, poured},
        furniture::Running,
    },
    style::PageBreak,
};
use std::{fmt::Write, sync::Arc};

#[derive(Copy, Clone, PartialEq)]
pub(super) enum SectionEnd {
    Band,
    Page,
    Document,
}

#[derive(Copy, Clone, Default, PartialEq)]
enum Start {
    #[default]
    Chapter,
    Continuous,
    Page,
    Odd,
}

pub(super) enum Piece<'a> {
    Flow(bool),
    Heading(&'a Block, &'a ParagraphStyle),
    Break,
    /// A page of its own, as wide as the text, and whether it has the
    /// running head and the running foot of the book.
    Page([bool; 2]),
}

/// The foot that a design sets on the page it covers.
pub(in crate::publication::word) struct Foot {
    pub xml: String,
    /// From the edge of the page to its last line.
    pub distance: i64,
}

#[derive(Default)]
pub(super) struct Section {
    first: Option<BlockId>,
    last: Option<BlockId>,
    start: Start,
    wide: bool,
    // Preserve a break between real content. A break at the end of
    // a page or the beginning of a new one would leave a blank sheet.
    content: bool,
    pending: Option<usize>,
    table: bool,
    gap: Option<usize>,
    sheet: Option<Arc<Styles>>,
    /// It begins with a heading, which may leave no room under it.
    led: bool,
    /// What follows it begins on another page.
    fills: bool,
    /// The page prints no running head, or no running foot.
    bare: [bool; 2],
    foot: Option<Foot>,
    /// The heading style whose section it begins in.
    styled: Option<usize>,
    /// The one it has come to, which its later pages are in.
    reached: Option<usize>,
    /// Its left and right margins, when its style has less than the book.
    sides: Option<[f64; 2]>,
    /// The styles in the colours of the part it begins in.
    tone: Option<Arc<Styles>>,
    /// The block that goes on after it on the same page, and the heading
    /// style of the section that this one is in.
    next: Option<(BlockId, Option<usize>)>,
}

impl Section {
    pub(super) fn foot(&mut self, foot: Option<Foot>) {
        self.foot = foot;
    }

    /// A heading in a box opens a section of the book too.
    pub(super) fn reach(&mut self, headed: Option<(usize, u8)>) {
        self.reached = headed.map(|h| h.0);
    }

    pub(super) fn end_table(&mut self, offset: usize) {
        self.table = true;
        self.gap = Some(offset);
    }

    pub(super) fn end_figure(&mut self, xml: &str) {
        self.table = xml.ends_with("</w:tbl>");
    }

    pub(super) fn close(&mut self, table: bool) {
        self.table = table;
        self.gap = None;
    }

    pub(super) fn gap(&mut self, offset: usize) {
        self.gap = Some(offset);
    }

    fn chapter<'a>(&self, story: &'a Story<'_>, tail: bool) -> Option<&'a RunningChapter> {
        let from = BlockId { chapter: story.chapter, index: 0 };
        let headings = &story.source.outline.chapters;
        let at = if tail { self.last } else { self.first }?;
        headings
            .range(from..=at)
            .next_back()
            .or_else(|| headings.range(from..).next().filter(|(id, _)| id.chapter == story.chapter))
            .map(|(_, heading)| heading)
    }

    /// The running heads of the section.
    fn heads<'a>(&self, writer: &Writer<'_>, story: &'a Story<'_>, tail: bool) -> Running<'a> {
        static NONE: std::sync::LazyLock<RunningChapter> = std::sync::LazyLock::new(Default::default);
        let source = story.source;
        let styles = self.tone.clone().unwrap_or_else(|| writer.styles.clone());
        let at = if tail { self.last } else { self.first };
        let next = at.map(|id| BlockId { index: id.index + 1, ..id });
        let headings = HeadingSource {
            doc: source.document,
            chapters: &source.chapters,
            outline: &source.outline,
            styles: &styles,
            labels: None,
        };
        let part = next.and_then(|id| headings.part_of(id));
        // Word finds the title of each page when they all have one style.
        let later = next.zip(self.last).filter(|(a, b)| a <= b);
        let mut later = later.into_iter().flat_map(|(a, b)| source.outline.chapters.range(a..=b)).peekable();
        let several = later.peek().is_some()
            && later.all(|(id, _)| {
                let block = source.chapters[id.chapter].block(id.index);
                // A number is part of the paragraph that Word finds.
                let numbered = source.outline.prefixes.get(id).is_some_and(|p| !p.is_empty());
                !numbered && block.is_some_and(|b| writer.simple_title(b))
            });
        Running {
            chapter: self.chapter(story, tail).unwrap_or(&NONE),
            several,
            part,
            section: self.styled,
            // A section that goes on from another gives its heads to the pages
            // after the one that it begins on.
            later: if tail || self.start == Start::Page { self.styled } else { self.reached },
            page: writer.papers[&None].clone(),
            poured: writer.styles.page.clone(),
            styles,
            meta: &serde_json::Value::Null,
            opener: None,
            recto: None,
            first: false,
            bare: self.bare,
            after: self.next.filter(|(_, styled)| !tail && *styled != self.reached).map(|(id, styled)| {
                let chapter = source.outline.chapters.range(..=id).next_back().map_or(&*NONE, |(_, c)| c);
                (chapter, styled)
            }),
        }
    }
}

impl Styles {
    /// The heading style that gives the running heads after a heading. One
    /// that is named takes over from the one before, whatever its level.
    pub(super) fn headed(&self, before: Option<(usize, u8)>, b: &Block, level: u8) -> Option<(usize, u8)> {
        if let Some((index, _)) = crate::math::numbering::heading_style(b, &self.settings) {
            return Some((index, level));
        }
        let ends = |i: usize| self.settings["headingStyles"][i]["sectionEnd"] == "heading";
        before.filter(|&(index, own)| level > own && !ends(index))
    }
}

/// The left and the right margins of a page of a style that has less than
/// the book. One that has more keeps those of the book, for the design of its
/// heading needs the room.
fn wider(book: &PageStyle, own: &PageStyle) -> Option<[f64; 2]> {
    let sides = [book.margins.left.min(own.margins.left), book.margins.right.min(own.margins.right)];
    (columns(book).is_none() && sides != [book.margins.left, book.margins.right]).then_some(sides)
}

/// The heading style that the text is under after a block, or after the box
/// that opens with it.
fn reached_in(styles: &Styles, story: &Story<'_>, id: BlockId) -> Option<usize> {
    let mut headed = story.headed;
    let chapter = &story.source.chapters[id.chapter];
    let mut depth = 0;
    for b in (id.index..chapter.len()).map_while(|i| chapter.block(i)) {
        match b.kind {
            BlockKind::Begin(_) => depth += 1,
            BlockKind::End(_) => depth -= 1,
            BlockKind::Heading(level) => headed = styles.headed(headed, b, level),
            _ => {}
        }
        if depth <= 0 {
            break;
        }
    }
    headed.map(|h| h.0)
}

impl Writer<'_> {
    /// The side of the page that a section begins on, when it is known.
    fn side(&self, story: &Story<'_>, start: Start, first: bool) -> Option<bool> {
        if first && let Some(n) = story.folios.starts() {
            return Some(n % 2 != 0);
        }
        if first && story.chapter == 0 {
            return Some(self.styles.page.recto(0));
        }
        (start == Start::Odd || first && self.recto_starts()).then_some(true)
    }

    /// The chapters of the book begin on a page on the right.
    fn recto_starts(&self) -> bool {
        let levels = self.styles.settings["headings"]["levels"].as_array();
        let first = levels.and_then(|levels| levels.iter().find(|h| h["level"] == 1));
        !self.plain && matches!(first.and_then(|h| h["breakBefore"]["parity"].as_str()), Some("odd" | "always-odd"))
    }

    /// The sheets of a styled section that has its own columns or margins.
    pub(super) fn sheet_of(&mut self, section: Option<&HeadingSection>) -> Result<Option<Arc<Styles>>> {
        let Some(section) = section.filter(|_| !self.plain) else { return Ok(None) };
        if let Some(known) = self.sheets.get(&section.index) {
            return Ok(known.clone());
        }
        let sheet = self.styles.section(section.index)?.sheet.map(|mut sheet| {
            let page = poured(&sheet.page, sheet.body.rtl);
            self.papers.insert(Some(section.index), std::mem::replace(&mut sheet.page, page));
            Arc::new(sheet)
        });
        self.sheets.insert(section.index, sheet.clone());
        Ok(sheet)
    }

    /// A title set in the style of its level, without a design.
    fn simple_title(&self, b: &Block) -> bool {
        let levels = self.styles.settings["headings"]["levels"].as_array();
        let level = levels.and_then(|levels| levels.iter().find(|h| h["level"] == 1));
        crate::math::numbering::heading_style(b, &self.styles.settings).is_none()
            && level.is_none_or(|h| h["advancedDesign"]["enabled"] != true)
    }

    /// The styles of the book with the page that the story is on.
    pub(super) fn sheet(&self, s: &Story<'_>) -> Arc<Styles> {
        s.sheet.as_ref().unwrap_or(&self.styles).clone()
    }

    /// Returns true only for the first table in a new page-wide
    /// continuous band. A heading can also open a fresh page at the
    /// same measure. Inside a cell there are no section changes.
    pub(super) fn band(&mut self, story: &mut Story<'_>, id: BlockId, piece: Piece<'_>) -> Result<bool> {
        if story.nested() {
            return Ok(false);
        }
        let sheet = self.sheet(story);
        let page = &sheet.page;
        let (span, mut start) = match piece {
            Piece::Heading(block, style) if !self.plain => {
                let start = match style.break_before {
                    PageBreak::Odd => Start::Odd,
                    PageBreak::Even | PageBreak::Page => Start::Page,
                    _ => Start::Continuous,
                };
                (heading_story::page_band(&self.styles, block, style), start)
            }
            Piece::Flow(span) => (span, Start::Continuous),
            Piece::Page(_) if !self.plain => (true, Start::Page),
            _ => (false, Start::Continuous),
        };
        let wide = !self.plain && page.columns > 1 && span;
        if story.section.fills && start == Start::Continuous && !matches!(piece, Piece::Break) {
            start = Start::Page;
        }
        let styled = story.headed.map(|h| h.0);
        if let Piece::Heading(block, _) = piece
            && crate::math::numbering::heading_style(block, &self.styles.settings).is_some()
        {
            let opens = start != Start::Continuous || story.section.start == Start::Chapter && !story.section.content;
            story.sides = opens.then(|| wider(&self.styles.page, page)).flatten().zip(styled);
        }
        let sides = story.sides.filter(|(_, own)| Some(*own) == styled && !self.plain).map(|(sides, _)| sides);
        let turned = !matches!(piece, Piece::Break) && story.section.sides != sides;
        if turned && start == Start::Continuous && story.section.pending.is_some() {
            start = Start::Page;
        }
        let old = columns(&story.section.sheet.as_ref().unwrap_or(&self.styles).page);
        let other = !self.plain && columns(page) != old;
        let change = story.section.first.is_some()
            && (story.section.wide != wide || other || turned || start != Start::Continuous);
        if change {
            story.section.next = (start == Start::Continuous).then(|| (id, reached_in(&self.styles, story, id)));
            self.section(story, if start == Start::Continuous { SectionEnd::Band } else { SectionEnd::Page })?;
            story.section = Section { start, ..Section::default() };
        }
        let own = story.sheet.clone();
        let tone = self.tone().clone();
        let s = &mut story.section;
        s.wide = wide;
        if !matches!(piece, Piece::Break) || s.first.is_none() {
            s.sides = sides;
        }
        if s.first.is_none() {
            s.first = Some(id);
            s.led = matches!(piece, Piece::Heading(..));
            s.styled = styled;
            s.tone = Some(tone);
            // The title stands where the margins put it and takes the page.
            let body = |page: &PageStyle| page.height - page.margins.top - page.margins.bottom;
            s.fills = s.led && own.as_ref().is_some_and(|s| body(&s.page) < s.page.height / 4.);
            if let Piece::Page(shown) = piece {
                (s.fills, s.bare) = (!self.plain, shown.map(|b| !b));
            }
        }
        s.reached = styled;
        s.sheet = own;
        // A box moved to the foot of its page comes after later blocks.
        s.last = s.last.max(Some(id));
        if matches!(piece, Piece::Break) {
            if s.content || s.start == Start::Continuous {
                s.pending.get_or_insert(self.body.len());
            }
        } else {
            s.pending = None;
            s.table = false;
            s.gap = None;
            s.content = true;
        }
        Ok(change && start == Start::Continuous && wide)
    }

    pub(super) fn flow_break(&mut self, story: &mut Story<'_>, id: BlockId, name: &str) -> Result<()> {
        self.band(story, id, Piece::Break)?;
        if !story.nested() && story.section.pending.is_none() {
            return Ok(());
        }
        self.controls += 1;
        let breaks = self.controls;
        let kind = if name == "pagebreak" { "page" } else { "column" };
        write!(
            self.body,
            r#"<w:sdt><w:sdtPr><w:tag w:val="ptx:{name}"/><w:id w:val="{breaks}"/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent><w:p><w:r><w:br w:type="{kind}"/></w:r></w:p></w:sdtContent></w:sdt>"#
        )?;
        Ok(())
    }

    pub(super) fn section(&mut self, story: &Story<'_>, end: SectionEnd) -> Result<()> {
        let section = &story.section;
        if end != SectionEnd::Band
            && let Some(at) = section.gap.or(section.pending)
        {
            self.body.truncate(at);
        }
        let meta = &story.source.chapters[0].front.metadata;
        let chapter = story.chapter;
        let last = end == SectionEnd::Document;
        let noted = !story.source.outline.notes.is_empty();
        let wide = section.wide;
        let sheet = section.sheet.as_ref().unwrap_or(&self.styles).clone();
        // Word balances columns above a continuous section break.
        // Leave an empty single-column section on this same page. A
        // trailing table must keep its own row heights and spans.
        const MARK: &str = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/><w:ind w:firstLine="0"/><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr>"#;
        let level = end != SectionEnd::Band
            && !wide
            && !self.plain
            && sheet.page.columns > 1
            && self.styles.page.balance
            && !section.table
            && !self.body.ends_with("</w:tbl>");
        for tail in [false, true] {
            if tail && !level {
                break;
            }
            let kind = if tail { Start::Continuous } else { section.start };
            let continuous = kind == Start::Continuous;
            let first = kind == Start::Chapter;
            let first_sheet = chapter == 0 && first;
            let paragraph = !last || level && !tail;
            if paragraph {
                self.body.push_str(MARK);
            } else if tail {
                self.body.push_str(MARK);
                self.body.push_str("</w:pPr></w:p>");
            }
            self.body.push_str("<w:sectPr>");
            let opener = if continuous || !self.slots.present {
                None
            } else {
                section
                    .first
                    .and_then(|id| story.source.chapters[chapter].block(id.index))
                    .map(|b| crate::DesignRole::leading(b, &self.styles))
                    .filter(|&role| role != crate::DesignRole::Body || first_sheet && self.slots.hide_first)
            };
            let mut start = String::new();
            if noted {
                // The notes count from one at the title of a chapter.
                let titled = || {
                    let block = section.first.and_then(|id| story.source.chapters[id.chapter].block(id.index));
                    section.led && block.is_some_and(|b| b.kind == BlockKind::Heading(1))
                };
                start = notes(&self.styles, Some(first || !continuous && titled()));
            }
            if continuous {
                start.push_str(r#"<w:type w:val="continuous"/>"#);
            } else if !first || chapter > 0 {
                let kind = if kind == Start::Odd || first && self.recto_starts() { "oddPage" } else { "nextPage" };
                write!(start, r#"<w:type w:val="{kind}"/>"#)?;
            }
            if self.plain {
                self.body.push_str(r#"<w:footerReference w:type="default" r:id="rIdFtr1"/>"#);
                self.body.push_str(&start);
                self.body.push_str(r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1417" w:left="1417" w:header="709" w:footer="709" w:gutter="0"/><w:cols w:space="720"/>"#);
                if self.styles.body.rtl {
                    self.body.push_str("<w:bidi/>");
                }
            } else {
                let foot = section.foot.as_ref().filter(|_| !tail);
                // The page of a heading keeps the margins of the book: its
                // design is written in the flow.
                let own = section.start == Start::Page && !section.led;
                let mut m = if own { sheet.page.margins } else { self.styles.page.margins };
                let paper =
                    section.styled.filter(|_| own || section.sides.is_some()).and_then(|n| self.papers.get(&Some(n)));
                let paper = paper.unwrap_or(&self.papers[&None]).clone();
                if let Some([left, right]) = section.sides {
                    (m.left, m.right) = (left, right);
                }
                let mut places = [self.styles.page.margins.top, self.styles.page.margins.bottom]
                    .map(|v| twips(v / 2., self.styles.page.dpi));
                let mut titled = false;
                if self.slots.present || foot.is_some() {
                    let run = Running {
                        page: PageStyle { margins: paper.margins, ..self.papers[&None].clone() },
                        poured: PageStyle { margins: m, ..self.styles.page.clone() },
                        recto: self.side(story, kind, first),
                        first: first_sheet,
                        opener,
                        meta,
                        ..section.heads(self, story, tail)
                    };
                    (titled, places) = self.furniture_refs(&run, foot)?;
                }
                self.body.push_str(&start);
                let page = &self.styles.page;
                let t = |px| twips(px, page.dpi);
                // Text that stands low on its page is given twice the room,
                // and set at the foot of it.
                let low = m.top > page.margins.top.max(page.height / 2.);
                if low {
                    m.top = page.margins.top.max(2. * m.top + m.bottom - page.height);
                }
                write!(
                    self.body,
                    r#"<w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/>"#,
                    t(page.width),
                    t(page.height),
                    t(m.top),
                    t(m.right),
                    t(m.bottom),
                    t(m.left),
                    places[0],
                    places[1]
                )?;
                story.folios.write(&mut self.body, &self.styles, first)?;
                let cols = columns(&sheet.page).filter(|_| !wide && !tail);
                self.body.push_str(cols.as_deref().unwrap_or(r#"<w:cols w:space="720"/>"#));
                if low {
                    self.body.push_str(r#"<w:vAlign w:val="bottom"/>"#);
                }
                if titled {
                    self.body.push_str("<w:titlePg/>");
                }
                if page.writing.vertical() {
                    self.body.push_str(r#"<w:textDirection w:val="tbRl"/>"#);
                }
                if self.styles.body.rtl {
                    self.body.push_str("<w:bidi/>");
                }
            }
            self.body.push_str(r#"<w:docGrid w:linePitch="360"/></w:sectPr>"#);
            if paragraph {
                self.body.push_str("</w:pPr></w:p>");
            }
        }
        Ok(())
    }
}
