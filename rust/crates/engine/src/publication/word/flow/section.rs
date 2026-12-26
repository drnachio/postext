//! A section describes the content before its end marker. Start the
//! chapter at its first real width and coalesce adjacent pieces.
use super::{BlockId, Result, Story, Writer, twips};
use crate::{Block, HeadingSection, PageStyle, ParagraphStyle, Styles, layout::heading_story, style::PageBreak};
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
pub(super) struct Foot {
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
}

impl Section {
    pub(super) fn foot(&mut self, foot: Option<Foot>) {
        self.foot = foot;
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

    fn running<'a>(&self, story: &'a Story<'_>, tail: bool) -> Option<&'a crate::layout::furniture::RunningChapter> {
        let from = BlockId { chapter: story.chapter, index: 0 };
        let headings = &story.source.outline.chapters;
        let at = if tail { self.last } else { self.first }?;
        headings
            .range(from..=at)
            .next_back()
            .or_else(|| headings.range(from..).next().filter(|(id, _)| id.chapter == story.chapter))
            .map(|(_, heading)| heading)
    }
}

/// The columns that text runs in.
fn columns(page: &PageStyle) -> (usize, i64) {
    if page.columns > 1 { (page.columns, twips(page.gutter, page.dpi)) } else { (1, 0) }
}

impl Writer<'_> {
    /// The sheets of a styled section that has its own columns or margins.
    pub(super) fn sheet_of(&mut self, section: Option<&HeadingSection>) -> Result<Option<Arc<Styles>>> {
        let Some(section) = section.filter(|_| !self.plain) else { return Ok(None) };
        if let Some(known) = self.sheets.get(&section.index) {
            return Ok(known.clone());
        }
        let sheet = self.styles.section(section.index)?.sheet.map(Arc::new);
        self.sheets.insert(section.index, sheet.clone());
        Ok(sheet)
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
        let old = columns(&story.section.sheet.as_ref().unwrap_or(&self.styles).page);
        let other = !self.plain && columns(page) != old;
        let change =
            story.section.first.is_some() && (story.section.wide != wide || other || start != Start::Continuous);
        if change {
            self.section(story, if start == Start::Continuous { SectionEnd::Band } else { SectionEnd::Page })?;
            story.section = Section { start, ..Section::default() };
        }
        let own = story.sheet.clone();
        let s = &mut story.section;
        s.wide = wide;
        if s.first.is_none() {
            s.first = Some(id);
            s.led = matches!(piece, Piece::Heading(..));
            // The title stands where the margins put it and takes the page.
            let body = |page: &PageStyle| page.height - page.margins.top - page.margins.bottom;
            s.fills = s.led && own.as_ref().is_some_and(|s| body(&s.page) < s.page.height / 4.);
            if let Piece::Page(shown) = piece {
                (s.fills, s.bare) = (!self.plain, shown.map(|b| !b));
            }
        }
        s.sheet = own;
        s.last = Some(id);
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
        let notes = !story.source.outline.notes.is_empty();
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
            if notes {
                let conf = &self.styles.settings["footnotes"];
                let restart = match conf["numbering"].as_str() {
                    Some("page") if conf["placement"] != "chapterEnd" => "eachPage",
                    Some("chapter" | "page") if !continuous => "eachSect",
                    _ => "continuous",
                };
                let format = match conf["numberFormat"].as_str() {
                    Some("symbols") => "chicago",
                    Some("lower-roman") => "lowerRoman",
                    Some("upper-roman") => "upperRoman",
                    Some("lower-alpha") => "lowerLetter",
                    Some("upper-alpha") => "upperLetter",
                    _ => "",
                };
                start.push_str("<w:footnotePr>");
                if !format.is_empty() {
                    write!(start, r#"<w:numFmt w:val="{format}"/>"#)?;
                }
                write!(start, r#"<w:numStart w:val="1"/><w:numRestart w:val="{restart}"/></w:footnotePr>"#)?;
            }
            if continuous {
                start.push_str(r#"<w:type w:val="continuous"/>"#);
            } else if !first || chapter > 0 {
                let parity = self.styles.settings["headings"]["levels"]
                    .as_array()
                    .and_then(|levels| levels.iter().find(|h| h["level"] == 1))
                    .and_then(|h| h["breakBefore"]["parity"].as_str());
                let kind = if kind == Start::Odd || first && !self.plain && matches!(parity, Some("odd" | "always-odd"))
                {
                    "oddPage"
                } else {
                    "nextPage"
                };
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
                if self.slots.present || foot.is_some() {
                    let heading = section.running(story, tail);
                    self.furniture_refs(
                        heading.unwrap_or(&Default::default()),
                        meta,
                        opener,
                        first_sheet,
                        section.bare,
                        foot.map(|f| f.xml.as_str()),
                    )?;
                }
                self.body.push_str(&start);
                let page = &self.styles.page;
                let t = |px| twips(px, page.dpi);
                // The page of a heading keeps the margins of the book: its
                // design is written in the flow.
                let own = section.start == Start::Page && !section.led;
                let mut m = if own { sheet.page.margins } else { page.margins };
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
                    t(page.margins.top / 2.),
                    foot.map_or_else(|| t(page.margins.bottom / 2.), |f| f.distance)
                )?;
                story.folios.write(&mut self.body, &self.styles, first)?;
                let (count, gutter) = columns(&sheet.page);
                if count > 1 && !wide && !tail {
                    write!(self.body, r#"<w:cols w:num="{count}" w:space="{gutter}"/>"#)?;
                } else {
                    self.body.push_str(r#"<w:cols w:space="720"/>"#);
                }
                if low {
                    self.body.push_str(r#"<w:vAlign w:val="bottom"/>"#);
                }
                if opener.is_some() || foot.is_some() {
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
