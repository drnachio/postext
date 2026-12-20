//! Native flowing stories, with independently numbered sections, bookmarks
//! and a separate footnote part. No page composition is required.
mod figures;
mod tables;
use super::{
    Diagnostic, Job, Manuscript, Result, Stage, Writer,
    map::{Fragment, Origin},
    twips,
};
use crate::{
    Block, BlockId, BlockKind, CancellationToken, SourceRange,
    markup::{ListKind, Text},
};
use std::{fmt::Write, sync::Arc};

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
    pub(super) in_resource: bool,
    heading: bool,
    title: Option<&'a str>,
    wide: Option<bool>,
    continued: bool,
}
impl Story<'_> {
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
    pub(super) fn flow(&mut self, source: &Manuscript<'_>, job: &mut Job<'_>) -> Result<()> {
        self.body.push_str("<w:body>");
        let mut chapter_names = vec![];
        let mut anchors = std::collections::BTreeMap::new();
        for (c, chapter) in source.document.chapters().enumerate() {
            job.cancel.check()?;
            let name = self.reserve(&format!("chapter_{}", chapter.file));
            self.anchors.insert(chapter.file.to_string(), name.clone());
            chapter_names.push(name);
            for (index, b) in source.chapters[c].blocks().enumerate() {
                if !matches!(b.kind, BlockKind::Resource(_))
                    && let Some(key) = b.attrs.get("id").filter(|v| !v.is_empty())
                {
                    let name = self.reserve(key);
                    self.anchors.entry(key.clone()).or_insert_with(|| name.clone());
                    anchors.insert(BlockId { chapter: c, index }, name);
                }
            }
        }
        let mut breaks = 0;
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
                heading: false,
                in_resource: false,
                title: chapter
                    .blocks()
                    .find(|b| b.footnote.is_none() && matches!(b.kind, BlockKind::Heading(1)))
                    .map(|b| b.text.value.as_ref()),
                wide: None,
                continued: false,
            };
            for (index, b) in chapter.blocks().enumerate() {
                if index % 128 == 0 {
                    s.cancel.check()?;
                }
                if b.footnote.is_some() {
                    continue;
                }
                let id = BlockId { chapter: c, index };
                let r = chapter.range(index).unwrap();
                if b.is_markdown_table() {
                    self.band(&mut s, false)?;
                    self.literal_table(&mut s, id, r, anchors.get(&id))?;
                    continue;
                }
                if let BlockKind::Resource(key) = &b.kind
                    && let Some(resource) = source.document.resource(key)
                    && {
                        let d = resource.metadata();
                        d["bitmap"].is_object()
                            || !d["svg"].is_null()
                            || d["video"]["poster"].is_object()
                            || d["table"]["model"]["rows"].is_array()
                    }
                {
                    s.last_list = None;
                    self.figure(&mut s, id, resource, true)?;
                    continue;
                }
                let span = match &b.kind {
                    BlockKind::Heading(n) => {
                        self.styles.headings.get(n.saturating_sub(1) as usize).is_some_and(|h| h.span)
                    }
                    _ => false,
                };
                self.band(&mut s, span)?;
                if let BlockKind::Directive(name) = &b.kind
                    && matches!(name.as_ref(), "pagebreak" | "columnbreak")
                {
                    breaks += 1;
                    let kind = if name.as_ref() == "pagebreak" { "page" } else { "column" };
                    write!(
                        self.body,
                        r#"<w:sdt><w:sdtPr><w:tag w:val="ptx:{name}"/><w:id w:val="{breaks}"/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent><w:p><w:r><w:br w:type="{kind}"/></w:r></w:p></w:sdtContent></w:sdt>"#
                    )?;
                    continue;
                }
                self.paragraph(&mut s, id, b, r, anchors.get(&id))?;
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

    fn literal_table(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        range: SourceRange,
        anchor: Option<&String>,
    ) -> Result<()> {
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
            self.paragraph(s, id, b, at, if i == 0 { anchor } else { None })?;
        }
        Ok(())
    }

    fn paragraph(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        b: &Block,
        r: SourceRange,
        anchor: Option<&String>,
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
                write!(p, r#"<w:outlineLvl w:val="{}"/>"#, n.saturating_sub(1))?;
            }
            BlockKind::Paragraph if b.verse => {
                style = "PostextVerse".into();
                role = "verse".into();
            }
            BlockKind::Paragraph => {
                if s.heading && self.plain {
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
                style = "ListParagraph".into();
                let first = s.last_list != Some(ordered);
                if first {
                    self.list_starts.push((ordered, start.unwrap_or(1) as usize));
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
                let config = &self.styles.settings[if ordered { "orderedLists" } else { "unorderedLists" }];
                let em = self.styles.body.text.size;
                let dpi = self.styles.page.dpi;
                let gap = |key: &str, default: f64| {
                    twips(crate::style::pixels(&config[key], dpi, em).unwrap_or(em * default), dpi)
                };
                let before = if self.plain { 0 } else { gap("marginTop", 1.5) };
                let after = match (self.plain, tail) {
                    (true, true) => 120,
                    (true, false) => 60,
                    (false, true) => gap("marginBottom", 1.5),
                    (false, false) => gap("itemSpacing", 0.),
                };
                let begin = if first { format!(r#" w:before="{before}""#) } else { String::new() };
                write!(p, r#"<w:spacing{begin} w:after="{after}"/><w:contextualSpacing w:val="0"/>"#)?;
            }
            BlockKind::Math(_) => {
                role = "math".into();
                style = "PostextEquation".into();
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
        s.heading = matches!(b.kind, BlockKind::Heading(_));
        let (runs, f) = if let BlockKind::Math(tex) = &b.kind {
            let mut runs = String::new();
            let mut f = Fragment::default();
            self.formula(&mut runs, &mut f, tex, true, r.start.utf16..r.end.utf16)?;
            (runs, f)
        } else {
            self.runs(s, id, r, replacement.as_ref().unwrap_or(&b.text), false)?
        };
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{p}</w:pPr>"#)?;
        if let Some(name) = anchor {
            self.review.anchor(name, &mut self.body)?;
        }
        if s.heading
            && let Some(prefix) = s.source.outline.prefixes.get(&id).filter(|s| !s.is_empty())
        {
            let mut marker = String::new();
            super::inline::text_run(&mut marker, prefix, "")?;
            let mut log = Fragment::default();
            log.text = prefix.clone();
            for _ in prefix.encode_utf16() {
                log.unit(None);
            }
            let origin = s.origin(
                SourceRange { chapter: id.chapter, start: Default::default(), end: Default::default() },
                "number",
                false,
            );
            let (open, close) = self.review.delimit(log, origin, Some(serde_json::json!({"kind":"generated"})))?;
            write!(self.body, "{open}{marker}{close}")?;
        }
        self.review.wrap(&mut self.body, &runs, f, s.origin(r, &role, false))?;
        self.body.push_str("</w:p>");
        Ok(())
    }

    // A section describes the content *before* its end marker. Start
    // the chapter at its first real width and coalesce adjacent pieces.
    fn band(&mut self, story: &mut Story<'_>, span: bool) -> Result<bool> {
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
        let title = story.title;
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
            let opener = !continuous
                && chapter == 0
                && title.is_some()
                && self
                    .styles
                    .headings
                    .first()
                    .is_some_and(|h| h.span || h.break_before != crate::style::PageBreak::Auto);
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
                self.furniture_refs(title.unwrap_or_default(), meta, opener)?;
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
                if opener {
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
