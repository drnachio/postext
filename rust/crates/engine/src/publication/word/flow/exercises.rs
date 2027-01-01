//! Exercises and their solutions. They are printed from the same parts as on
//! a page, so a pupil's file has blanks where a teacher's has the answers.
//! What the author wrote stays tied to its source. Blanks, labels, shuffled
//! columns and keys are made by the engine, and an edit there is reported.
use super::{Block, BlockId, Fragment, Piece, Result, Story, Track, Writer, group::Group, tables, twips};
use crate::{
    Alignment, BlockKind, Inline, Offset, ParagraphStyle, ParsedChapter, SourceRange,
    exercises::{
        Exercise, Exercises, Inks, Kind, Looks, SlotKind,
        print::{Part, Printed, Questions, Setter},
    },
    layout::Outline,
    markup::{Span, Strip, Text},
    publication::word::{furniture::hex, inline::text_run},
    style::{TabAlign, TabPosition},
};
use serde_json::Value;
use std::{fmt::Write, ops::Range, sync::Arc};

/// Text as written, for this file measures nothing. A width is the number of
/// characters.
struct Quiet<'a>(&'a Outline);
impl Setter for Quiet<'_> {
    fn resolve(&mut self, id: BlockId, b: &Block) -> Text {
        self.0.title(id, b).clone()
    }
    fn width(&mut self, label: &str, _: &str, _: &ParagraphStyle) -> Result<f64> {
        Ok(label.chars().count() as f64)
    }
}

/// What a fence of the printed form opened.
enum Shell {
    Box,
    /// Paragraphs with the text settings and the border of a frame that the
    /// book does not name.
    Bare(Arc<Value>),
    Columns {
        count: usize,
        at: usize,
        cell: i64,
    },
}

/// Where a piece of a printed line comes from.
#[derive(Clone, Debug, PartialEq)]
enum From {
    /// The engine, beside this place.
    Made(usize),
    /// An expression of the source that prints as something else.
    Stands(Range<usize>),
    Written,
}

fn origin(span: &Span) -> From {
    match &span.replacement {
        Some(r) if r.is_empty() => From::Made(r.start),
        Some(r)
            if matches!(&span.role, Inline::Object(..))
                && span.attrs.get("style").is_some_and(|s| s.starts_with("__postext-ex-")) =>
        {
            From::Stands(r.clone())
        }
        _ => From::Written,
    }
}

/// A line in pieces of one origin. The brackets and the bars of a choice
/// belong to the expression that they print.
fn pieces(text: &Text) -> Vec<(Range<usize>, From)> {
    let mut out: Vec<(Range<usize>, From)> = vec![];
    for span in text.spans.iter() {
        let from = origin(span);
        if let Some((range, last)) = out.last_mut() {
            let joined = match (&*last, &from) {
                (From::Written, From::Written) => Some(From::Written),
                (From::Made(a), From::Made(_)) => Some(From::Made(*a)),
                (From::Stands(a), From::Made(at)) if a.start == *at => Some(last.clone()),
                (From::Made(at), From::Stands(b)) if b.start == *at => Some(from.clone()),
                (From::Stands(a), From::Stands(b)) if a == b => Some(last.clone()),
                _ => None,
            };
            if let Some(joined) = joined {
                range.end = span.range.end;
                *last = joined;
                continue;
            }
        }
        out.push((span.range.clone(), from));
    }
    out
}

/// Whether the written pieces stand in the order of their source.
fn ordered(text: &Text, pieces: &[(Range<usize>, From)]) -> bool {
    let mut last = 0;
    pieces.iter().filter(|(_, from)| *from != From::Made(0)).all(|(range, from)| {
        let (start, end) = match from {
            From::Made(_) => return true,
            From::Stands(r) => (r.start, r.end),
            From::Written => {
                let r = text.original_range(range.clone()).unwrap_or_default();
                (r.start, r.end)
            }
        };
        let good = start >= last;
        last = end;
        good
    })
}

fn title(source: &ParsedChapter, before: usize) -> Option<&str> {
    (0..before).rev().filter_map(|i| source.block(i)).find(|b| b.kind == BlockKind::Heading(1)).map(|b| &*b.text.value)
}

impl<'a> Story<'a> {
    pub(super) fn exercises(&self) -> Option<&'a Exercises> {
        let source: &'a super::Manuscript<'a> = self.source;
        source.exercises.as_deref()
    }
}

impl Writer<'_> {
    fn exercise_looks(&mut self, all: &Exercises, style: &str) -> Result<Arc<Looks>> {
        if let Some(looks) = self.looks.get(style) {
            return Ok(looks.clone());
        }
        let styles = self.styles.clone();
        let looks = Arc::new(all.looks(style, &styles, &styles.locale)?);
        self.looks.insert(style.to_owned(), looks.clone());
        Ok(looks)
    }

    /// Prints an exercise and returns the block after it.
    pub(super) fn exercise(&mut self, s: &mut Story<'_>, track: &mut Track, id: BlockId, b: &Block) -> Result<usize> {
        let Some(all) = s.exercises() else { return Ok(0) };
        let Some(ex) = all.at(id).filter(|ex| ex.start == id) else { return Ok(0) };
        let styles = self.styles.clone();
        let looks = self.exercise_looks(all, &ex.style)?;
        let chapter: &ParsedChapter = &s.source.chapters[id.chapter];
        let mut sheet = all.sheet(ex, &ex.style, chapter, &styles, &styles.locale, looks);
        sheet.flat = true;
        let mut ctx = Quiet(&s.source.outline);
        let mut lines = 0;
        let mut parts = sheet.print(&mut ctx, &mut lines)?;
        match sheet.placement() {
            "after" | "inverted" => sheet.enclosed(&mut ctx, &mut lines, &mut parts)?,
            "chapterEnd" | "directive" => s.pending.push(ex),
            _ => {}
        }
        let names = track.anchors.get(&id).cloned().unwrap_or_default();
        self.printed(s, track, id, ("ptx:exercise", Some(b)), &names, parts)?;
        Ok(ex.end)
    }

    /// The text of a block that keeps its own style, with its gaps set.
    fn passage(&mut self, s: &Story<'_>, id: BlockId) -> Result<Option<(Arc<Looks>, Text)>> {
        if s.source.chapters[id.chapter].block(id.index).is_some_and(Block::has_table_gaps) {
            // The grid sets these questions one cell at a time.
            return Ok(None);
        }
        let Some(all) = s.exercises() else { return Ok(None) };
        let Some(ex) = all.at(id) else { return Ok(None) };
        let styles = self.styles.clone();
        let looks = self.exercise_looks(all, &ex.style)?;
        let chapter: &ParsedChapter = &s.source.chapters[id.chapter];
        let mut sheet = all.sheet(ex, &ex.style, chapter, &styles, &styles.locale, looks.clone());
        sheet.flat = true;
        let text = sheet.passage(&mut Quiet(&s.source.outline), id.index, looks.paragraph("text"))?;
        Ok(text.map(|text| (looks, text)))
    }

    /// A cell has its own source range. A converted reference link or
    /// escaped bar can prevent an exact match in the Markdown. Keep that
    /// cell generated instead of applying an edit to a different cell.
    pub(super) fn exercise_cell(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        questions: &mut Questions<'_>,
        raw: &str,
        written: Option<SourceRange>,
    ) -> Result<String> {
        let text = crate::Parser::cell_contents(raw, s.source.document.config(), true);
        let looks = questions.looks().clone();
        let text = questions.cell(&mut Quiet(&s.source.outline), text, looks.paragraph("text"))?;
        let block = s.source.chapters[id.chapter].range(id.index).unwrap();
        let before = self.body.len();
        self.words_at(s, (id, &looks), &text, "cell", written.is_none(), written.unwrap_or(block))?;
        Ok(self.body.split_off(before))
    }

    /// The solutions that wait for the end of a chapter, or for a line that
    /// prints them. The line can ask for those of the whole book.
    pub(super) fn solutions(
        &mut self,
        s: &mut Story<'_>,
        track: &mut Track,
        id: BlockId,
        line: Option<&Block>,
    ) -> Result<()> {
        let Some(all) = s.exercises() else { return Ok(()) };
        let styles = self.styles.clone();
        if line.is_none() && !s.pending.iter().any(|ex| all.placement(ex, &styles) == "chapterEnd") {
            return Ok(());
        }
        let attr = |name: &str| line.and_then(|b| b.attrs.get(name)).map(String::as_str);
        let whole = attr("scope") == Some("book");
        let waiting = std::mem::take(&mut s.pending);
        let list: Vec<&Exercise> = if whole { all.all().iter().collect() } else { waiting };
        let general = all.digital.style(None)["id"].as_str().unwrap_or("exercise").to_owned();
        let mut ctx = Quiet(&s.source.outline);
        let (mut parts, mut rows, mut lines) = (vec![], vec![], 0);
        let mut close = None;
        let mut chapter = None;
        for ex in list {
            s.cancel.check()?;
            let source: &ParsedChapter = &s.source.chapters[ex.start.chapter];
            let style = if whole { &general } else { &ex.style };
            let looks = self.exercise_looks(all, style)?;
            let mut sheet = all.sheet(ex, style, source, &styles, &styles.locale, looks);
            sheet.flat = true;
            if close.is_none() {
                let own = sheet.heading();
                close = Some(sheet.list(&mut parts, id, attr("title").unwrap_or(&own)));
            }
            if whole {
                let title = (chapter != Some(ex.start.chapter)).then(|| title(source, ex.start.index));
                chapter = Some(ex.start.chapter);
                sheet.summary(id, title.flatten(), (&ex.number, &ex.key, &ex.solution), &mut lines, &mut rows);
            } else {
                sheet.solution(&mut ctx, &mut lines, Some(id), &mut parts)?;
            }
        }
        if let Some(last) = rows.last_mut() {
            last.last = true;
        }
        parts.extend(rows.into_iter().map(|p| Part::Text(Box::new(p))));
        if parts.len() < 2 {
            return Ok(());
        }
        parts.extend(close);
        self.printed(s, track, id, ("ptx:solutions", line), &[], parts)
    }

    /// Sets the parts of an exercise in a control of their own.
    fn printed(
        &mut self,
        s: &mut Story<'_>,
        track: &mut Track,
        id: BlockId,
        (tag, b): (&str, Option<&Block>),
        names: &[String],
        parts: Vec<Part>,
    ) -> Result<()> {
        self.band(s, id, Piece::Flow(false))?;
        self.control(tag, b)?;
        s.last_list = None;
        s.groups.push(Group::plain(usize::MAX, s.boxes.len(), self.body.len()));
        let mut names = names.to_vec();
        let mut shells: Vec<Shell> = vec![];
        let mut silent = 0;
        let mut pairs = false;
        for part in parts {
            s.cancel.check()?;
            if pairs && !matches!(&part, Part::Text(p) if p.name == "pairs") {
                self.body.push_str("</w:tbl>");
                pairs = false;
            }
            match part {
                Part::Open(at, fence) => {
                    let shell = self.open_shell(s, at, &fence)?;
                    shells.push(shell);
                }
                Part::Close(..) => match shells.pop() {
                    Some(Shell::Box) => self.close_callout(s)?,
                    Some(Shell::Columns { count, at, cell }) => {
                        if at % count != 0 {
                            for _ in at % count..count {
                                self.cell(cell)?;
                                self.body.push_str("<w:p/></w:tc>");
                            }
                            self.body.push_str("</w:tr>");
                        }
                        self.body.push_str("</w:tbl>");
                    }
                    _ => {}
                },
                Part::Authored(index) => {
                    let at = BlockId { index, ..id };
                    let b = s.source.chapters[at.chapter].block(index).unwrap();
                    if index >= silent && b.footnote.is_none() {
                        s.passage = self.passage(s, at)?;
                        silent = self.step(s, track, at, b)?;
                        s.passage = None;
                    }
                }
                Part::Text(line) => {
                    if line.name == "pairs" {
                        self.pair(s, &line, !pairs)?;
                        pairs = true;
                        continue;
                    }
                    if let Some(Shell::Columns { count, at, cell }) = shells.last_mut() {
                        if *at % *count == 0 {
                            self.body.push_str("<w:tr>");
                        }
                        let cell = *cell;
                        self.cell(cell)?;
                    }
                    let frame = shells.iter().rev().find_map(|shell| match shell {
                        Shell::Bare(model) => Some(model.clone()),
                        _ => None,
                    });
                    let border = match shells.last() {
                        Some(Shell::Bare(model)) => border(model, self.plain),
                        _ => String::new(),
                    };
                    let (mut own, more) = match line.generated {
                        None => (track.anchors.get(&line.id).cloned().unwrap_or_default(), true),
                        Some(_) => (vec![], false),
                    };
                    own.append(&mut names);
                    self.line(s, &line, &border, frame.as_deref(), &own)?;
                    if more {
                        self.cited_pictures(s, track, line.id)?;
                    }
                }
                Part::Area(at, slot, shown) => {
                    let ex = s.exercises().and_then(|all| all.at(at));
                    if let Some(ex) = ex {
                        self.area(s, ex, slot, shown)?;
                    }
                    if let Some(Shell::Columns { count, at, .. }) = shells.last_mut() {
                        self.body.push_str("</w:tc>");
                        *at += 1;
                        if *at % *count == 0 {
                            self.body.push_str("</w:tr>");
                        }
                    }
                }
                Part::Grid(at) => {
                    let ex = s.exercises().and_then(|all| all.at(at));
                    if let Some(ex) = ex {
                        self.puzzle(s, ex)?;
                    }
                }
            }
        }
        if pairs {
            self.body.push_str("</w:tbl>");
        }
        self.close_group(s)
    }

    fn cell(&mut self, width: i64) -> Result<()> {
        write!(self.body, r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr>"#)?;
        Ok(())
    }

    pub(super) fn table(&mut self, columns: usize, cell: i64, rtl: bool, more: &str) -> Result<()> {
        if super::group::ends_with_table(&self.body) {
            self.body.push_str("<w:p/>");
        }
        write!(
            self.body,
            r#"<w:tbl><w:tblPr>{}<w:tblW w:w="{}" w:type="dxa"/>{more}<w:tblLayout w:type="fixed"/><w:tblLook w:val="0000" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/></w:tblPr><w:tblGrid>"#,
            tables::order(rtl),
            cell * columns as i64
        )?;
        for _ in 0..columns {
            write!(self.body, r#"<w:gridCol w:w="{cell}"/>"#)?;
        }
        self.body.push_str("</w:tblGrid>");
        Ok(())
    }

    fn open_shell(&mut self, s: &mut Story<'_>, at: BlockId, fence: &Block) -> Result<Shell> {
        if matches!(&fence.kind, BlockKind::Begin(name) if name.as_ref() == "columns") {
            let count = fence.attrs.get("count").and_then(|n| n.parse().ok()).unwrap_or(2).max(1);
            let cell = (self.measure(s) / count as i64).max(240);
            self.table(count, cell, self.styles.body.rtl, "")?;
            return Ok(Shell::Columns { count, at: 0, cell });
        }
        let Some(model) = &fence.model else {
            self.open_callout(s, at, fence, usize::MAX, &[])?;
            return Ok(Shell::Box);
        };
        if let Some(title) = fence.attrs.get("title").filter(|t| !t.is_empty()) {
            let (style, name) = ("PostextSolutions", "Postext Solutions");
            let before = self.figure_gap();
            let props =
                format!(r#"<w:keepNext/><w:spacing w:before="{before}" w:after="80"/><w:ind w:firstLine="0"/>"#);
            let (props, _) = self.listed(style, name, props, "<w:b/><w:bCs/>".into())?;
            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{props}</w:pPr>"#)?;
            let runs = self.generated_field(s, title, "exercise:solutions")?;
            self.body.push_str(&runs);
            self.body.push_str("</w:p>");
        }
        if !fence.attrs.contains_key("title") && border(model, self.plain).is_empty() {
            let size = self.styles.body.text.size;
            let dpi = self.styles.page.dpi;
            let room = twips(crate::style::dim(&model["marginTop"], dpi, size, 0.), dpi);
            if room >= 20 && !self.plain {
                self.spacer(room, true)?;
            }
        }
        Ok(Shell::Bare(model.clone()))
    }

    /// The Word style of a printed line, and what the line has of its own.
    fn line_style(
        &mut self,
        s: &Story<'_>,
        p: &Printed,
        frame: Option<&Value>,
        border: &str,
    ) -> Result<(String, String)> {
        let styles = self.styles.clone();
        let open = s.boxes.last();
        let body = open.map(|o| &o.design.cfg["body"]).or(frame.map(|m| &m["body"])).filter(|v| v.is_object());
        let mut set = match body {
            Some(body) => p.looks.within(p.name, body, &styles)?,
            None => ParagraphStyle::clone(p.looks.base(p.name)),
        };
        let region = open.map_or("", |o| o.design.body.as_str());
        if !p.first {
            set.before = 0.;
        }
        if !p.last {
            set.after = set.between;
        }
        let t = |px| twips(px, set.dpi);
        let start = t(set.inset);
        let (first, left) = (start + t(set.first_indent), start + t(set.indent));
        let mut props = String::new();
        if p.name == "instruction" {
            props.push_str("<w:keepNext/>");
        }
        props.push_str(border);
        if let Some(tabs) = set.tabs.as_ref().filter(|t| !t.stops.is_empty()) {
            let measure = self.measure(s);
            props.push_str("<w:tabs>");
            for stop in tabs.stops.iter() {
                let (align, at) = match stop.position {
                    TabPosition::End => ("right", measure),
                    TabPosition::Percent(p) => ("left", start + ((measure - start) as f64 * p / 100.).round() as i64),
                    TabPosition::Length(l) => ("left", start + t(l.pixels(set.text.size))),
                };
                let align = match stop.align {
                    TabAlign::End => "right",
                    TabAlign::Center => "center",
                    TabAlign::Decimal => "decimal",
                    TabAlign::Start => align,
                };
                write!(props, r#"<w:tab w:val="{align}" w:pos="{at}"/>"#)?;
            }
            props.push_str("</w:tabs>");
        }
        if self.plain || !set.hyphenate {
            props.push_str("<w:suppressAutoHyphens/>");
        }
        let mut setting = self.setting(&set, (first, left));
        if !self.plain && set.align == Alignment::Justify {
            setting = setting.replace(r#"<w:jc w:val="left"/>"#, r#"<w:jc w:val="both"/>"#);
        }
        props.push_str(&setting);
        let mut face = self.face(&set)?;
        if self.plain && p.name == "instruction" {
            face = "<w:b/><w:bCs/>".into();
        }
        let look = p.looks.id("").trim_start_matches("__postext-ex-").trim_end_matches('-').to_owned();
        let own = if look == "exercise" { String::new() } else { format!(" {look}") };
        let slug = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).collect::<String>();
        let region = region.trim_start_matches("PostextBox");
        let id = format!("PostextExercise{}{}{}", slug(p.name), slug(&own), slug(region));
        let inside = if region.is_empty() { String::new() } else { format!(" in {region}") };
        let name = format!("Exercise {}{own}{inside}", p.name);
        let (props, _) = self.listed(&id, &name, props, face)?;
        Ok((id, props))
    }

    fn line(
        &mut self,
        s: &mut Story<'_>,
        p: &Printed,
        border: &str,
        frame: Option<&Value>,
        names: &[String],
    ) -> Result<()> {
        let (style, props) = self.line_style(s, p, frame, border)?;
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{props}</w:pPr>"#)?;
        for name in names {
            self.review.anchor(name, &mut self.body)?;
        }
        self.words_of(s, (p.id, &p.looks), &p.text, role(s, p), p.generated.is_some())?;
        self.body.push_str("</w:p>");
        Ok(())
    }

    /// Two sides of a match, as the cells of a row.
    fn pair(&mut self, s: &mut Story<'_>, p: &Printed, first: bool) -> Result<()> {
        let cell = (self.measure(s) / 2).max(240);
        if first {
            self.table(2, cell, self.styles.body.rtl, "")?;
        }
        let tab = p.text.spans.iter().find(|s| matches!(s.role, Inline::Tabs(_))).map(|s| s.range.clone());
        let tab = tab.unwrap_or(p.text.units()..p.text.units());
        self.body.push_str("<w:tr>");
        for range in [0..tab.start, tab.end..p.text.units()] {
            self.cell(cell)?;
            let (style, props) = self.line_style(s, p, None, "")?;
            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{props}</w:pPr>"#)?;
            self.words_of(s, (p.id, &p.looks), &part(&p.text, range), "exercise:match", false)?;
            self.body.push_str("</w:p></w:tc>");
        }
        self.body.push_str("</w:tr>");
        Ok(())
    }

    /// The runs of a printed line in as many as three passages: a label, the
    /// words of the author, and what the engine sets after them.
    pub(super) fn words_of(
        &mut self,
        s: &mut Story<'_>,
        (id, looks): (BlockId, &Arc<Looks>),
        text: &Text,
        role: &str,
        generated: bool,
    ) -> Result<()> {
        let block = s.source.chapters[id.chapter].range(id.index).unwrap();
        self.words_at(s, (id, looks), text, role, generated, block)
    }

    fn words_at(
        &mut self,
        s: &mut Story<'_>,
        (id, looks): (BlockId, &Arc<Looks>),
        text: &Text,
        role: &str,
        generated: bool,
        block: SourceRange,
    ) -> Result<()> {
        self.look = Some(looks.clone());
        let mut all = pieces(text);
        let made = |p: &(Range<usize>, From)| matches!(p.1, From::Made(_));
        if generated || !ordered(text, &all) || all.iter().all(made) {
            return self.made_words(s, text, 0..text.units(), role);
        }
        let from = all.iter().position(|p| !made(p)).unwrap_or(0);
        let tail = all.split_off(all.iter().rposition(|p| !made(p)).map_or(0, |i| i + 1));
        let label = format!("{role}:label");
        if from > 0 {
            self.made_words(s, text, 0..all[from].0.start, &label)?;
        }
        let mut runs = String::new();
        let mut log = Fragment::default();
        for (_, mark) in self.index_marks(s, id) {
            runs.push_str(&mark);
        }
        s.piece = true;
        for (range, from) in all.drain(from..) {
            let text = part(text, range);
            let (xml, made) = match from {
                From::Written => self.runs(s, id, block, &text, false)?,
                From::Made(_) => self.words(s, &text, "", false)?,
                From::Stands(source) => {
                    let (xml, made) = self.words(s, &text, "", false)?;
                    let mut f = Fragment::default();
                    let base = block.start.utf16;
                    f.cover("gap", made, base + source.start..base + source.end);
                    (xml, f)
                }
            };
            runs.push_str(&xml);
            log.join(made);
        }
        s.piece = false;
        let at = s.origin(block, role, false);
        self.review.wrap(&mut self.body, &runs, log, at)?;
        if let (Some(first), Some(last)) = (tail.first(), tail.last()) {
            self.made_words(s, text, first.0.start..last.0.end, &label)?;
        }
        Ok(())
    }

    fn made_words(&mut self, s: &mut Story<'_>, text: &Text, range: Range<usize>, role: &str) -> Result<()> {
        let (runs, log) = self.words(s, &part(text, range), "", true)?;
        let at = SourceRange { chapter: s.chapter, start: Offset::default(), end: Offset::default() };
        let origin = s.origin(at, role, false);
        let (open, close) = self.review.delimit(log, origin, Some(serde_json::json!({"kind":"generated"})))?;
        write!(self.body, "{open}{runs}{close}")?;
        Ok(())
    }

    /// Room for an answer, or the answer itself in a teacher's edition.
    fn area(&mut self, s: &mut Story<'_>, ex: &Exercise, slot: usize, shown: bool) -> Result<()> {
        let Some(all) = s.exercises() else { return Ok(()) };
        let slot = &ex.slots[slot];
        let style = all.digital.style(Some(&ex.style));
        let mut rows = slot.rows.max(1);
        if (all.digital.teacher || shown) && !slot.accept.is_empty() {
            let bold = if self.plain { "" } else { r#"<w:ind w:firstLine="0"/>"# };
            for answer in &slot.accept {
                write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="Normal"/>{bold}</w:pPr>"#)?;
                let words = crate::markup::Text::plain(answer, 0);
                let (runs, log) = self.words(s, &words, "<w:b/><w:bCs/>", false)?;
                let at = SourceRange { chapter: s.chapter, start: Offset::default(), end: Offset::default() };
                let origin = s.origin(at, "exercise:answer", false);
                let (open, close) = self.review.delimit(log, origin, Some(serde_json::json!({"kind":"generated"})))?;
                write!(self.body, "{open}{runs}{close}</w:p>")?;
            }
            rows = rows.saturating_sub(slot.accept.len());
        }
        let bare = slot.bare || slot.paper == crate::exercises::Paper::Plain && ex.kind != Kind::Scramble;
        let height = (slot.line_pt.unwrap_or(22.) * 20.).round().clamp(200., 2000.) as i64;
        let color = if self.plain {
            "808080".into()
        } else {
            let c = Inks::new(style, all.digital.main()).area;
            format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
        };
        // Word draws the rule between two paragraphs only when both ask for it.
        let rule = |side: &str| format!(r#"<w:{side} w:val="single" w:sz="4" w:space="1" w:color="{color}"/>"#);
        let border =
            if bare { String::new() } else { format!("<w:pBdr>{}{}</w:pBdr>", rule("bottom"), rule("between")) };
        for _ in 0..rows {
            write!(
                self.body,
                r#"<w:p><w:pPr><w:pStyle w:val="Normal"/>{border}<w:spacing w:before="0" w:after="0" w:line="{height}" w:lineRule="exact"/><w:ind w:firstLine="0"/></w:pPr></w:p>"#
            )?;
        }
        if self.body.ends_with("</w:tcPr>") {
            self.body.push_str("<w:p/>");
        }
        Ok(())
    }

    /// A grid of letters as a table, and operations as lines.
    fn puzzle(&mut self, s: &mut Story<'_>, ex: &Exercise) -> Result<()> {
        let Some(all) = s.exercises() else { return Ok(()) };
        if ex.kind == Kind::Arithmetic {
            let range = ex.start..BlockId { index: ex.end, ..ex.start };
            let mut n = 0;
            for (_, block) in all.blocks.range(range) {
                let Some(line) = &block.replacement else { continue };
                n += 1;
                self.body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:ind w:firstLine="0"/></w:pPr>"#);
                let number = all.number(&self.styles, n);
                let runs = self.generated_field(s, &format!("{number}. {line}"), "exercise:operation")?;
                self.body.push_str(&runs);
                self.body.push_str("</w:p>");
            }
            return Ok(());
        }
        let Some(grid) = ex.grids.first() else { return Ok(()) };
        let used: std::collections::BTreeSet<[usize; 2]> =
            ex.slots.iter().filter(|s| s.kind == SlotKind::Cell).filter_map(|s| s.cell).collect();
        let letters = ex.kind == Kind::WordSearch;
        let cell = ((grid.cell_pt * 20.).round() as i64).min(self.measure(s) / grid.columns.max(1) as i64).max(60);
        let half = ((cell as f64 / 20. * 1.1).round() as i64).clamp(8, 40);
        let ink = Inks::new(all.digital.style(Some(&ex.style)), all.digital.main());
        let color = if self.plain { crate::Color::BLACK } else { ink.rule };
        let line =
            format!(r#"w:val="single" w:sz="4" w:space="0" w:color="{:02X}{:02X}{:02X}""#, color.r, color.g, color.b);
        self.table(grid.columns, cell, grid.rtl, r#"<w:jc w:val="center"/>"#)?;
        // A mark on the first text tells the grid from a table typed in Word.
        let mut marked = false;
        for r in 0..grid.rows {
            s.cancel.check()?;
            write!(
                self.body,
                r#"<w:tr><w:trPr><w:cantSplit/><w:trHeight w:val="{cell}" w:hRule="exact"/><w:jc w:val="center"/></w:trPr>"#
            )?;
            for c in 0..grid.columns {
                write!(self.body, r#"<w:tc><w:tcPr><w:tcW w:w="{cell}" w:type="dxa"/>"#)?;
                let on = letters || used.contains(&[r, c]);
                if on {
                    self.body.push_str("<w:tcBorders>");
                    for side in ["top", "left", "bottom", "right"] {
                        write!(self.body, "<w:{side} {line}/>")?;
                    }
                    self.body.push_str("</w:tcBorders>");
                } else if let Some(fill) = ink.blocked.filter(|_| !self.plain) {
                    write!(
                        self.body,
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="{:02X}{:02X}{:02X}"/>"#,
                        fill.r, fill.g, fill.b
                    )?;
                }
                self.body.push_str(r#"<w:tcMar><w:left w:w="20" w:type="dxa"/><w:right w:w="20" w:type="dxa"/></w:tcMar><w:vAlign w:val="center"/></w:tcPr>"#);
                let clue = grid.clues.iter().find(|clue| clue.cell == [r, c]);
                let teacher = all.digital.teacher;
                let text = &grid.cells[r * grid.columns + c];
                let number = clue.filter(|_| !letters).map_or("", |c| c.number.as_str());
                let align = if number.is_empty() || teacher { "center" } else { "left" };
                write!(
                    self.body,
                    r#"<w:p><w:pPr><w:pStyle w:val="Normal"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:firstLine="0"/><w:jc w:val="{align}"/></w:pPr>"#
                )?;
                let shown = if on && (letters || teacher) { text.as_str() } else { "" };
                let mut close = String::new();
                if !marked && !(number.is_empty() && shown.is_empty()) {
                    marked = true;
                    let words = crate::markup::Text::plain(&format!("{number}{shown}"), 0);
                    let (_, log) = self.words(s, &words, "", false)?;
                    let at = SourceRange { chapter: s.chapter, start: Offset::default(), end: Offset::default() };
                    let target = Some(serde_json::json!({"kind":"generated"}));
                    let open;
                    (open, close) = self.review.delimit(log, s.origin(at, "exercise:grid", false), target)?;
                    self.body.push_str(&open);
                }
                if !number.is_empty() {
                    let small = (half / 2).max(8);
                    text_run(&mut self.body, number, &format!(r#"<w:sz w:val="{small}"/><w:szCs w:val="{small}"/>"#))?;
                }
                if !shown.is_empty() {
                    text_run(&mut self.body, shown, &format!(r#"<w:sz w:val="{half}"/><w:szCs w:val="{half}"/>"#))?;
                }
                self.body.push_str(&close);
                self.body.push_str("</w:p></w:tc>");
            }
            self.body.push_str("</w:tr>");
        }
        self.body.push_str("</w:tbl>");
        // A line keeps the clues off the grid.
        self.spacer(self.figure_gap(), false)
    }
}

fn part(text: &Text, range: Range<usize>) -> Text {
    let mut out = Strip::default();
    out.append_part(text, range, false);
    out.finish()
}

fn border(model: &Value, plain: bool) -> String {
    let border = &model["border"];
    if border["enabled"] != true {
        return String::new();
    }
    let ink = if plain { "808080".to_owned() } else { hex(&border["color"]) };
    let line = format!(r#"w:val="single" w:sz="6" w:space="4" w:color="{ink}""#);
    format!("<w:pBdr><w:top {line}/><w:left {line}/><w:bottom {line}/><w:right {line}/></w:pBdr>")
}

/// What a printed line is, for a reader of the review.
fn role(s: &Story<'_>, p: &Printed) -> &'static str {
    let kind = s.exercises().and_then(|all| all.at(p.id)).map(|ex| ex.kind);
    let gap = |name: &str| p.text.spans.iter().any(|s| s.attrs.get("style").is_some_and(|id| *id == p.looks.id(name)));
    match p.name {
        "instruction" => "exercise:instruction",
        "option" | "option-under" => "exercise:option",
        "statement" => "exercise:statement",
        "key" if p.generated.is_none() && kind == Some(Kind::Crossword) => "exercise:clue",
        "key" if p.generated.is_none() => "exercise:worked",
        "key" => "exercise:key",
        "row" => "exercise:words",
        "item" if kind == Some(Kind::Scramble) => "exercise:scramble",
        "item" if kind == Some(Kind::Order) => "exercise:order",
        _ if gap("word") => "exercise:bank",
        _ if gap("blank") || gap("choice") => "exercise:gaps",
        _ => "exercise:text",
    }
}
