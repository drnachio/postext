//! Native flowing stories, with independently numbered sections, bookmarks
//! and a separate footnote part. No page composition is required.
pub(super) mod callout;
mod equations;
mod figures;
mod heading;
mod tables;
use super::{
    Diagnostic, Job, Manuscript, Result, Stage, Writer,
    map::{Fragment, Origin},
    twips,
};
use crate::layout::BodyBlock;
use crate::{
    Block, BlockId, BlockKind, CancellationToken, SourceRange,
    markup::{ListKind, Text},
};
use std::{fmt::Write, sync::Arc};

fn can_place(resource: &crate::Resource) -> bool {
    let d = resource.metadata();
    d["bitmap"].is_object()
        || !d["svg"].is_null()
        || resource.video_declaration().is_some()
        || d["video"]["poster"].is_object()
        || d["table"]["model"]["rows"].is_array()
}

#[derive(Copy, Clone, PartialEq)]
enum SectionEnd {
    Band,
    Chapter,
    Document,
}

pub(super) struct Story<'a> {
    pub source: &'a Manuscript<'a>,
    pub cancel: &'a CancellationToken,
    chapter: usize,
    counter: usize,
    last_list: Option<bool>,
    boxes: Vec<callout::Open>,
    pub(super) in_resource: bool,
    no_indent: bool,
    heading: Option<&'a crate::layout::furniture::RunningChapter>,
    wide: Option<bool>,
    continued: bool,
}
impl Story<'_> {
    pub(super) fn callout_style(&self) -> Option<&Arc<crate::ParagraphStyle>> {
        self.boxes.last().map(|o| &o.design.paragraph)
    }

    fn origin<'a>(&mut self, range: SourceRange, role: &'a str, note: bool) -> Origin<'a> {
        let chapter = self.chapter;
        let block = format!("c{chapter}b{}", self.counter);
        self.counter += 1;
        Origin { chapter, block, part: 0, range: range.start.utf16..range.end.utf16, role, note }
    }
}
impl Writer<'_> {
    fn reserve(&mut self, raw: &str) -> String {
        let mut name =
            raw.chars().take(40).map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>();
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            name.insert(0, 'b');
            name.truncate(40);
        }
        let mut result = name.clone();
        let mut i = 2;
        while !self.bookmarks.insert(result.to_ascii_lowercase()) {
            let suffix = format!("_{i}");
            name.truncate(40 - suffix.len());
            result = format!("{name}{suffix}");
            i += 1;
        }
        result
    }
    fn reserve_figure(&mut self, key: &str) {
        if !self.anchors.contains_key(key) {
            let name = self.reserve(key);
            self.anchors.insert(key.to_owned(), name);
        }
    }

    pub(super) fn flow(&mut self, source: &Manuscript<'_>, job: &mut Job<'_>) -> Result<()> {
        self.body.push_str("<w:body>");
        let mut chapter_names = vec![];
        let mut anchors = std::collections::BTreeMap::<BlockId, Vec<String>>::new();
        let mut boxes = std::collections::BTreeMap::new();
        for (c, chapter) in source.document.chapters().enumerate() {
            let mut stack = Vec::new();
            job.cancel.check()?;
            let name = self.reserve(&format!("chapter_{}", chapter.file));
            self.anchors.insert(chapter.file.to_string(), name.clone());
            chapter_names.push(name);
            for (index, step) in source.outline.body(&source.chapters[c]) {
                let b = match step {
                    BodyBlock::Authored(b) => b,
                    BodyBlock::Picture(key) => {
                        if source.document.resource(key).is_some_and(can_place) {
                            self.reserve_figure(key);
                        }
                        continue;
                    }
                };
                if b.footnote.is_some() {
                    continue;
                }
                // Only well-paired fences can become a table. Retain the
                // editable source fallback for an unmatched opening line.
                match &b.kind {
                    BlockKind::Begin(n) if n.as_ref() == "callout" => stack.push(index),
                    BlockKind::End(n) if n.as_ref() == "callout" => {
                        // The parser closes interrupted scopes with a
                        // zero-length recovery node. It owns no fence.
                        if let Some(start) = stack.pop()
                            && b.length.utf8 != 0
                        {
                            boxes.insert(BlockId { chapter: c, index: start }, index);
                        }
                    }
                    _ => {}
                }
                // Reserve bookmarks for the figures this story will actually
                // place, including those after the first referring paragraph.
                if let BlockKind::Resource(key) = &b.kind
                    && source.document.resource(key).is_some_and(can_place)
                {
                    self.reserve_figure(key);
                } else {
                    for span in b.text.spans.iter() {
                        if let crate::Inline::Reference(key) = &span.role
                            && let Some((key, _)) = source.outline.cited_float(source.document, key)
                        {
                            self.reserve_figure(key);
                        }
                    }
                }
                if let BlockKind::Math(tex) = &b.kind {
                    for (_, key) in crate::math::numbering::labels(tex) {
                        if !self.anchors.contains_key(key) && source.outline.numbering.get(key).is_some() {
                            let name = self.reserve(key);
                            self.anchors.insert(key.into(), name);
                        }
                    }
                }
                if !matches!(b.kind, BlockKind::Resource(_))
                    && let Some(key) = b.attrs.get("id").filter(|v| !v.is_empty())
                {
                    let name = self.reserve(key);
                    self.anchors.entry(key.clone()).or_insert_with(|| name.clone());
                    anchors.entry(BlockId { chapter: c, index }).or_default().push(name);
                }
                for a in b.annotations.iter().filter(|a| a.name.as_ref() == "anchor") {
                    let key = a.attrs.get("id").map_or(a.label.as_ref(), String::as_str);
                    if !key.is_empty() && !self.anchors.contains_key(key) {
                        let name = self.reserve(key);
                        self.anchors.insert(key.into(), name.clone());
                        anchors.entry(BlockId { chapter: c, index }).or_default().push(name);
                    }
                }
            }
        }
        let mut placed = std::collections::BTreeSet::new();
        for (c, chapter) in source.chapters.iter().enumerate() {
            job.send(Stage::Export, c, Some(source.chapters.len()))?;
            self.review.chapter();
            self.review.anchor(&chapter_names[c], &mut self.body)?;
            let mut s = Story {
                source,
                cancel: job.cancel,
                chapter: c,
                counter: 0,
                last_list: None,
                boxes: Vec::new(),
                no_indent: false,
                in_resource: false,
                heading: source
                    .outline
                    .chapters
                    .range(BlockId { chapter: c, index: 0 }..)
                    .take_while(|(id, _)| id.chapter == c)
                    .map(|(_, value)| value)
                    .next(),
                wide: None,
                continued: false,
            };
            for (index, step) in source.outline.body(chapter) {
                if index % 128 == 0 {
                    s.cancel.check()?;
                }
                let id = BlockId { chapter: c, index };
                let b = match step {
                    BodyBlock::Authored(b) => b,
                    BodyBlock::Picture(key) => {
                        if let Some(resource) = source.document.resource(key)
                            && can_place(resource)
                            && placed.insert(key.clone())
                        {
                            s.last_list = None;
                            self.figure(&mut s, id, resource, false)?;
                        }
                        continue;
                    }
                };
                if b.footnote.is_some() {
                    continue;
                }
                let r = chapter.range(index).unwrap();
                if b.length.utf8 == 0 && matches!(&b.kind, BlockKind::End(n) if n.as_ref()=="callout") {
                    continue;
                }
                if let Some(&end) = boxes.get(&id) {
                    self.open_callout(&mut s, id, b, end, anchors.get(&id).map_or(&[], Vec::as_slice))?;
                    continue;
                }
                if s.boxes.last().is_some_and(|open| open.end == index) {
                    self.close_callout(&mut s)?;
                    continue;
                }
                if b.is_markdown_table() {
                    self.band(&mut s, false)?;
                    self.literal_table(&mut s, id, r, anchors.get(&id).map_or(&[], Vec::as_slice))?;
                    continue;
                }
                if let BlockKind::Resource(key) = &b.kind
                    && let Some(resource) = source.document.resource(key)
                    && can_place(resource)
                {
                    s.last_list = None;
                    self.figure(&mut s, id, resource, true)?;
                    continue;
                }
                let heading = matches!(b.kind, BlockKind::Heading(_)).then(|| self.styles.of(b));
                let span = heading.as_ref().is_some_and(|h| h.span);
                self.band(&mut s, span)?;
                if let BlockKind::Directive(name) = &b.kind
                    && matches!(name.as_ref(), "pagebreak" | "columnbreak")
                {
                    self.controls += 1;
                    let breaks = self.controls;
                    let kind = if name.as_ref() == "pagebreak" { "page" } else { "column" };
                    write!(
                        self.body,
                        r#"<w:sdt><w:sdtPr><w:tag w:val="ptx:{name}"/><w:id w:val="{breaks}"/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent><w:p><w:r><w:br w:type="{kind}"/></w:r></w:p></w:sdtContent></w:sdt>"#
                    )?;
                    continue;
                }
                let targets = anchors.get(&id).map_or(&[][..], Vec::as_slice);
                let mut designed = false;
                if let Some(style) = heading {
                    designed = self.designed_heading(&mut s, id, b, r, targets, &style)?;
                }
                if !designed {
                    self.paragraph(&mut s, id, b, r, targets)?;
                }
                for span in b.text.spans.iter() {
                    if let crate::Inline::Reference(key) = &span.role
                        && let Some((key, resource)) = source.outline.cited_float(source.document, key)
                        && placed.insert(key.clone())
                    {
                        self.figure(&mut s, id, resource, false)?;
                    }
                }
            }
            self.section(&s, if c + 1 == source.chapters.len() { SectionEnd::Document } else { SectionEnd::Chapter })?;
        }
        job.send(Stage::Export, source.chapters.len(), Some(source.chapters.len()))
    }

    pub(super) fn footnote(&mut self, s: &mut Story<'_>, key: &Arc<str>) -> Result<Option<usize>> {
        let Some(&id) = s.source.outline.notes.get(&(s.chapter, key.clone())) else {
            return Ok(None);
        };
        if let Some(&number) = self.note_ids.get(&id) {
            return Ok(Some(number));
        }
        let number = self.note_ids.len() + 1;
        self.note_ids.insert(id, number);
        let chapter = &s.source.chapters[id.chapter];
        let b = chapter.block(id.index).unwrap();
        let r = chapter.range(id.index).unwrap();
        let (runs, f) = self.runs(s, id, r, &b.text, true)?;
        write!(
            self.notes,
            r#"<w:footnote w:id="{number}"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r>"#
        )?;
        self.review.wrap(&mut self.notes, &runs, f, s.origin(r, "footnote", true))?;
        self.notes.push_str("</w:p></w:footnote>");
        Ok(Some(number))
    }

    fn literal_table(&mut self, s: &mut Story<'_>, id: BlockId, range: SourceRange, anchors: &[String]) -> Result<()> {
        let doc = s.source.document;
        let raw = doc.chapter(id.chapter).unwrap().source.slice(range.start.utf8..range.end.utf8)?;
        let text = crate::Source::new(raw.into_owned());
        let parsed = crate::Parser::new().prose(id.chapter, &text, doc.config())?;
        self.warnings.push(
            Diagnostic::warning("docxPipeTable", "kept the pipe table as editable source for Word review").at(range),
        );
        for (i, b) in parsed.blocks().enumerate() {
            s.cancel.check()?;
            let sub = parsed.range(i).unwrap();
            let at = SourceRange { chapter: id.chapter, start: range.start + sub.start, end: range.start + sub.end };
            self.paragraph(s, id, b, at, if i == 0 { anchors } else { &[] })?;
        }
        Ok(())
    }

    fn paragraph(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        b: &Block,
        r: SourceRange,
        anchors: &[String],
    ) -> Result<()> {
        let mut p = String::new();
        let mut replacement = None;
        let mut role = "body".to_owned();
        let mut style = "Normal".to_owned();
        if !matches!(b.kind, BlockKind::ListItem(..)) {
            s.last_list = None;
        }
        match &b.kind {
            BlockKind::Heading(n) => {
                role = format!("heading:{n}");
                style = format!("Heading{n}");
                let listed = s.source.outline.listed_heading(id);
                let outline = if listed { n.saturating_sub(1).min(8) } else { 9 };
                write!(p, r#"<w:outlineLvl w:val="{outline}"/>"#)?;
            }
            BlockKind::Paragraph if b.verse => {
                style = "PostextVerse".into();
                role = "verse".into();
            }
            BlockKind::Paragraph => {
                if let Some(open) = s.boxes.last() {
                    style = open.design.body.clone();
                    role = format!("para:{style}");
                }
                let flush = s.boxes.last().is_some_and(|open| open.body_start == self.body.len())
                    && self.styles.settings["bodyText"]["indentFirstInBox"] != true;
                if flush || s.no_indent && self.plain {
                    p.push_str(r#"<w:ind w:firstLine="0"/>"#);
                }
            }
            BlockKind::Quote => {
                role = "quote".into();
                style = "Quote".into();
            }
            BlockKind::ListItem(kind, level, start) => {
                let ordered = matches!(kind, ListKind::Ordered);
                let name = if ordered { "ordered" } else { "unordered" };
                role = format!("list:{name}:{level}");
                let region = s.boxes.last();
                style = region.map_or("ListParagraph", |o| o.design.list.as_str()).into();
                let first = s.last_list != Some(ordered);
                if first {
                    let series = self.callouts.series(region, ordered, self.plain);
                    self.list_starts.push((series, start.unwrap_or(1) as usize));
                }
                s.last_list = Some(ordered);
                let level = level.saturating_sub(1).min(8);
                write!(
                    p,
                    r#"<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{}"/></w:numPr>"#,
                    self.list_starts.len()
                )?;
                let tail = !s.source.chapters[id.chapter].block(id.index + 1).is_some_and(
                    |next| matches!(&next.kind,BlockKind::ListItem(k,..) if matches!(k,ListKind::Ordered)==ordered),
                );
                let local = region.filter(|o| o.design.known()).map(|o| &o.design.lists);
                let settings = crate::style::ListSettings::new(&self.styles, ordered, local);
                let em = region.map_or(self.styles.body.text.size, |o| o.design.paragraph.text.size);
                let dpi = self.styles.page.dpi;
                let gap = |key: &str, default: f64| {
                    twips(crate::style::pixels(settings.dimension(key), dpi, em).unwrap_or(em * default), dpi)
                };
                let top = region.is_some_and(|o| o.body_start == self.body.len());
                let before = if self.plain || top { 0 } else { gap("marginTop", 1.5) };
                let after = match (self.plain, tail) {
                    (true, true) => 120,
                    (true, false) => 60,
                    (false, true) => gap("marginBottom", 1.5),
                    (false, false) => gap("itemSpacing", 0.),
                };
                let begin = if first { format!(r#" w:before="{before}""#) } else { String::new() };
                write!(p, r#"<w:spacing{begin} w:after="{after}"/><w:contextualSpacing w:val="0"/>"#)?;
                if let Some(open) = region {
                    write!(p, r#"<w:jc w:val="{}"/>"#, open.design.align)?;
                }
            }
            BlockKind::Math(tex) => {
                s.no_indent = true;
                return self.display_equation(s, id, r, tex, anchors);
            }
            BlockKind::Code(language) => {
                role = format!("code:{language}");
                style = "PostextCode".into();
            }
            _ => {
                let raw = s.source.document.chapter(id.chapter).unwrap().source.slice(r.start.utf8..r.end.utf8)?;
                replacement = Some(Text::plain(&raw, 0));
                role = "source".into();
                style = "PostextSource".into();
                self.warnings.push(
                    Diagnostic::warning("docxSource", format!("kept {} as editable source", b.kind.name())).at(r),
                );
            }
        }
        s.no_indent = matches!(b.kind, BlockKind::Heading(_));
        let (runs, f) = self.runs(s, id, r, replacement.as_ref().unwrap_or(&b.text), false)?;
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{p}</w:pPr>"#)?;
        for name in anchors {
            self.review.anchor(name, &mut self.body)?;
        }
        if s.no_indent
            && let Some(prefix) = s.source.outline.prefixes.get(&id).filter(|s| !s.is_empty())
        {
            let marker = self.generated_text(s, prefix)?;
            self.body.push_str(&marker);
        }
        self.review.wrap(&mut self.body, &runs, f, s.origin(r, &role, false))?;
        self.body.push_str("</w:p>");
        Ok(())
    }

    // A section describes the content *before* its end marker. Start
    // the chapter at its first real width and coalesce adjacent pieces.
    fn band(&mut self, story: &mut Story<'_>, span: bool) -> Result<bool> {
        // A cell cannot contain a Word section break.
        if !story.boxes.is_empty() {
            return Ok(false);
        }
        let wide = !self.plain && self.styles.page.columns > 1 && span;
        let change = story.wide.is_some_and(|prev| prev != wide);
        if change {
            self.section(story, SectionEnd::Band)?;
            story.continued = true;
        }
        story.wide = Some(wide);
        Ok(change && wide)
    }

    fn section(&mut self, story: &Story<'_>, end: SectionEnd) -> Result<()> {
        let heading = story.heading;
        let meta = &story.source.chapters[0].front.metadata;
        let chapter = story.chapter;
        let last = end == SectionEnd::Document;
        let notes = !story.source.outline.notes.is_empty();
        let wide = story.wide.unwrap_or(false);
        // Word balances columns above a continuous section break.
        // Leave an empty single-column section on this same page. A
        // trailing table must keep its own row heights and spans.
        const MARK: &str = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/><w:ind w:firstLine="0"/><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr>"#;
        let level = end != SectionEnd::Band
            && !wide
            && !self.plain
            && self.styles.page.columns > 1
            && self.styles.page.balance
            && !self.body.ends_with("</w:tbl>");
        for tail in [false, true] {
            if tail && !level {
                break;
            }
            let continuous = story.continued || tail;
            let paragraph = !last || level && !tail;
            if paragraph {
                self.body.push_str(MARK);
            } else if tail {
                self.body.push_str(MARK);
                self.body.push_str("</w:pPr></w:p>");
            }
            self.body.push_str("<w:sectPr>");
            let opener = if continuous {
                None
            } else {
                story.source.chapters[chapter]
                    .blocks()
                    .find(|b| b.footnote.is_none())
                    .map(|b| crate::DesignRole::leading(b, &self.styles))
                    .filter(|&role| role != crate::DesignRole::Body || chapter == 0 && self.special_first_sheet())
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
            } else if chapter > 0 {
                let parity = self.styles.settings["headings"]["levels"]
                    .as_array()
                    .and_then(|levels| levels.iter().find(|h| h["level"] == 1))
                    .and_then(|h| h["breakBefore"]["parity"].as_str());
                let kind =
                    if !self.plain && matches!(parity, Some("odd" | "always-odd")) { "oddPage" } else { "nextPage" };
                write!(start, r#"<w:type w:val="{kind}"/>"#)?;
            }
            if self.plain {
                self.body.push_str(r#"<w:footerReference w:type="default" r:id="rIdFtr1"/>"#);
                self.body.push_str(&start);
                self.body.push_str(r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1417" w:left="1417" w:header="709" w:footer="709" w:gutter="0"/><w:cols w:space="720"/>"#);
            } else {
                self.furniture_refs(heading.unwrap_or(&Default::default()), meta, opener, chapter == 0)?;
                self.body.push_str(&start);
                let page = &self.styles.page;
                let t = |px| twips(px, page.dpi);
                let m = page.margins;
                write!(
                    self.body,
                    r#"<w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/>"#,
                    t(page.width),
                    t(page.height),
                    t(m.top),
                    t(m.right),
                    t(m.bottom),
                    t(m.left),
                    t(m.top / 2.),
                    t(m.bottom / 2.)
                )?;
                if page.columns > 1 && !wide && !tail {
                    write!(self.body, r#"<w:cols w:num="{}" w:space="{}"/>"#, page.columns, t(page.gutter))?;
                } else {
                    self.body.push_str(r#"<w:cols w:space="720"/>"#);
                }
                if opener.is_some() {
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
