//! Emit text and review offsets together. Formatting boundaries do not
//! introduce synthetic characters in the source map.
use super::{Diagnostic, Result, Writer, Xml, flow::Story, map::Fragment, math};
use crate::{
    BlockId, BlockKind, Inline, ParagraphStyle, SourceRange,
    markup::{Span, Text},
};
use std::fmt::Write;

pub(super) const CITATION: &str = r#"<w:rStyle w:val="PostextCitation"/>"#;

pub(super) fn text_run(xml: &mut String, text: &str, props: &str) -> Result<()> {
    for chunk in text.split_inclusive(['\n', '\t', '\u{2028}']) {
        let raw = chunk.trim_end_matches(['\n', '\t', '\u{2028}']);
        if !raw.is_empty() {
            xml.push_str("<w:r>");
            if !props.is_empty() {
                write!(xml, "<w:rPr>{props}</w:rPr>")?;
            }
            write!(xml, r#"<w:t xml:space="preserve">{}</w:t></w:r>"#, Xml(raw))?;
        }
        if chunk.ends_with(['\n', '\u{2028}']) {
            xml.push_str("<w:r><w:br/></w:r>");
        }
        if chunk.ends_with('\t') {
            xml.push_str("<w:r><w:tab/></w:r>");
        }
    }
    Ok(())
}
// Word decides the final page. Emit one field per page reference,
// retaining the localized words on either side as ordinary styled runs.
pub(super) fn page_field(xml: &mut String, bookmark: &str, props: &str) -> Result<()> {
    let run = format!("<w:r><w:rPr>{props}</w:rPr>");
    write!(
        xml,
        r#"{run}<w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r>{run}<w:instrText xml:space="preserve"> PAGEREF {} \h </w:instrText></w:r>{run}<w:fldChar w:fldCharType="separate"/></w:r>{run}<w:fldChar w:fldCharType="end"/></w:r>"#,
        Xml(bookmark)
    )?;
    Ok(())
}
pub(super) fn properties(span: &Span, style: &str, plain: bool, base: &crate::TextStyle) -> (String, String) {
    let mut r = String::new();
    let mut flags = String::new();
    if !style.is_empty() {
        r.push_str(&format!(r#"<w:rStyle w:val="{}"/>"#, Xml(style)));
    }
    let m = &span.marks;
    let mut color = None;
    if m.bold {
        r.push_str("<w:b/><w:bCs/>");
        flags.push('b');
        color = Some(base.bold_color);
    }
    if m.italic {
        r.push_str("<w:i/><w:iCs/>");
        flags.push('i');
        // Words in both take the color of the bold, as on the page.
        color = color.or(Some(base.italic_color));
    }
    let tag = match &span.role {
        Inline::Mark(name) => name.as_ref(),
        _ => "",
    };
    if matches!(tag, "sc" | "smallcaps") {
        r.push_str("<w:smallCaps/>");
        flags.push('c');
    }
    if m.strike {
        r.push_str("<w:strike/>");
    }
    if !plain
        && let Some(c) = color
        && c != base.color
    {
        r.push_str(&format!(r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b));
    }
    if m.underline {
        r.push_str(r#"<w:u w:val="single"/>"#);
    }
    match tag {
        "sup" => {
            r.push_str(r#"<w:vertAlign w:val="superscript"/>"#);
            flags.push('p');
        }
        "sub" => {
            r.push_str(r#"<w:vertAlign w:val="subscript"/>"#);
            flags.push('s');
        }
        "rtl" => r.push_str("<w:rtl/>"),
        _ => {}
    }
    if matches!(span.role, Inline::Code) {
        flags.push('k');
    }
    (r, flags)
}

/// Which span of its block this is, when the text is only a piece of it.
fn place(s: &Story<'_>, id: BlockId, text: &Text, span: &Span, i: usize) -> usize {
    let block = s.source.chapters[id.chapter].block(id.index).filter(|_| s.piece);
    let same = |b: &crate::Block| {
        let at = text.original(span.range.start);
        b.text.spans.iter().position(|own| b.text.original(own.range.start) == at)
    };
    block.and_then(same).unwrap_or(i)
}

/// A family, its weight and whether it is slanted.
type Dress = (Box<str>, (u16, bool));

impl Writer<'_> {
    /// Finish wp:docPr and register an external relationship for an
    /// active poster. A drawing link does not add a run to the review text.
    pub(super) fn finish_picture_properties(&mut self, href: Option<&str>) -> std::borrow::Cow<'static, str> {
        let Some(url) = href else { return "/>".into() };
        self.links.push(url.to_owned());
        format!(r#"><a:hlinkClick r:id="rIdLink{}"/></wp:docPr>"#, self.links.len()).into()
    }

    /// The colour that a part gives to its links and references.
    fn part_ink(&self) -> String {
        let of = |styles: &crate::Styles| styles.body.text.reference_color;
        match self.tone.as_ref().map(|t| of(&t.styles)) {
            Some(own) if own != of(&self.styles) && !super::styles::pale(own, crate::Color::WHITE) => {
                format!(r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, own.r, own.g, own.b)
            }
            _ => String::new(),
        }
    }

    pub(super) fn link(&mut self, href: &str, note: bool, reference: bool) -> Option<String> {
        if let Some(target) = href.strip_prefix('#') {
            let name = self.anchors.get(target)?;
            let history = if reference { r#" w:history="1""# } else { "" };
            return Some(format!(r#"<w:hyperlink w:anchor="{}"{history}>"#, Xml(name)));
        }
        let scheme = href.split_once(':')?.0;
        if !["https", "http", "mailto", "tel"].iter().any(|s| scheme.eq_ignore_ascii_case(s))
            || href.chars().any(|c| c.is_control())
        {
            return None;
        }
        let links = if note { &mut self.note_links } else { &mut self.links };
        links.push(href.to_owned());
        Some(format!(r#"<w:hyperlink r:id="rIdLink{}">"#, links.len()))
    }

    pub(super) fn equation_size(&self) -> i64 {
        if self.plain { 22 } else { (self.styles.body.text.size * 144. / self.styles.page.dpi).round() as i64 }
    }

    /// The size in half points of the text that a ruby stands over.
    fn base_size(&self, own: &crate::ParagraphStyle, kind: Option<&BlockKind>, note: bool, caption: bool) -> f64 {
        if self.plain {
            return match kind {
                _ if note || caption => 18.,
                Some(BlockKind::Heading(n)) => {
                    f64::from(*[40, 32, 28, 24].get(usize::from(*n).max(1) - 1).unwrap_or(&22))
                }
                _ => 22.,
            };
        }
        let (styles, dpi) = (&self.styles, self.styles.page.dpi);
        let size = match kind {
            _ if note => styles.note.text.size,
            _ if caption => crate::style::dim(
                &styles.settings["captionStyle"]["fontSize"],
                dpi,
                styles.body.text.size,
                styles.body.text.size,
            ),
            Some(BlockKind::Heading(n)) => {
                styles.headings.get(usize::from(*n).max(1) - 1).unwrap_or(&styles.body).text.size
            }
            _ => own.text.size,
        };
        (size * 144. / dpi).round()
    }

    /// The family, the weight and the slant that a style gives to its text.
    fn face_of(
        &self,
        s: &Story<'_>,
        local: Option<&ParagraphStyle>,
        kind: Option<&BlockKind>,
        note: bool,
    ) -> Result<Option<Dress>> {
        let body = &self.styles.body.text;
        let of = |t: &crate::TextStyle, italic| Some((Box::from(&*t.family), (t.weight, italic)));
        if self.plain || s.piece {
            return Ok(None);
        }
        if s.in_resource {
            // A caption, or its note. The cells have styles of their own.
            let doc = s.source.document;
            let Some(resource) = s.citing.as_ref().and_then(|(key, _)| doc.resource(key)) else { return Ok(None) };
            let look = self.styles.caption_style(doc.type_for_resource(resource.type_id()))?;
            let own = look["fontFamily"].as_str().filter(|f| !f.is_empty());
            return Ok(own.map_or_else(|| of(body, false), |f| Some((f.into(), (400, false)))));
        }
        Ok(match (local, kind) {
            _ if note => of(body, false),
            (Some(own), _) => of(&own.text, own.text.italic),
            (_, Some(BlockKind::Quote)) => of(body, self.styles.quote.text.italic),
            (_, Some(BlockKind::Paragraph | BlockKind::ListItem(..))) => of(body, false),
            _ => None,
        })
    }

    pub(super) fn runs(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        range: SourceRange,
        text: &Text,
        note: bool,
    ) -> Result<(String, Fragment)> {
        let source = &s.source.document.chapter(range.chapter).unwrap().source;
        let raw = if self.review.enabled() { source.slice(range.bytes())? } else { Default::default() };
        self.runs_of(s, id, range, &raw, text, note)
    }

    /// As [Self::runs], for a text that is not of the chapter. `raw` is what
    /// the author wrote.
    pub(super) fn runs_of(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        range: SourceRange,
        raw: &str,
        text: &Text,
        note: bool,
    ) -> Result<(String, Fragment)> {
        let written: Vec<u16> = if self.review.enabled() { raw.encode_utf16().collect() } else { vec![] };
        let mut f = Fragment::default();
        let mut xml = String::new();
        let base = range.start.utf16;
        let kind = s.source.chapters[id.chapter].block(id.index).map(|b| &b.kind);
        let local = s
            .callout_style()
            .filter(|_| !note && !s.in_resource && matches!(kind, Some(BlockKind::Paragraph | BlockKind::ListItem(..))))
            .cloned();
        // The items of a list have the inks of the text too.
        let body = local.is_some()
            || !s.in_resource
                && (matches!(kind, Some(BlockKind::Paragraph | BlockKind::Resource(_)))
                    || !s.piece && matches!(kind, Some(BlockKind::ListItem(..))));
        let face = self.face_of(s, local.as_deref(), kind, note)?;
        let mut marks = Vec::new().into_iter().peekable();
        if !s.in_resource && !s.piece {
            // The cells of a table are written under the block that cites it.
            // Any other block has all its marks, also on the lines before it.
            let block = s.source.chapters[id.chapter].range(id.index).map(|r| r.start.utf16..=r.end.utf16);
            let cell = matches!(kind, Some(BlockKind::Resource(_))) || !block.is_some_and(|r| r.contains(&base));
            let own = base as i64..=range.end.utf16 as i64;
            let mut held = self.index_marks(s, id);
            // Put a named inline destination at the first letter of its
            // label, even inside a run shared with the preceding prose.
            if !cell && let Some(list) = self.inline_anchors.remove(&id) {
                for (at, name) in list {
                    let mut bookmark = String::new();
                    self.review.anchor(&name, &mut bookmark)?;
                    held.push((at, bookmark));
                }
                held.sort_by_key(|item| item.0);
            }
            if cell {
                held.retain(|(at, _)| own.contains(at));
            }
            marks = held.into_iter().peekable();
        }
        for (i, (span, raw)) in text.runs().enumerate() {
            let begins = text.original(span.range.start).map(|at| (base + at) as i64);
            while let Some((_, mark)) = marks.next_if(|(at, _)| begins.is_some_and(|b| *at <= b)) {
                xml.push_str(&mark);
            }
            if i % 256 == 0 {
                s.cancel.check()?;
            }
            let origin = || {
                let r =
                    span.replacement.clone().or_else(|| text.original_range(span.range.clone())).unwrap_or_default();
                base + r.start..base + r.end
            };
            let mut href = span.hyperlink();
            let mut style = if href.is_some() { "Hyperlink" } else { "" };
            let mut atom = None;
            let mut page = None;
            let mut label;
            let look;
            let mut ink = String::new();
            let mut visible = raw;
            let reference = matches!(span.role, Inline::Reference(_));
            let anchor;
            match &span.role {
                Inline::Code => style = "PostextCodeChar",
                Inline::Reference(key) => {
                    label = s.source.outline.reference_text(key, &span.attrs, |_| None).unwrap_or_else(|| {
                        self.warnings.push(
                            Diagnostic::warning("unresolved-reference", format!("unresolved reference {key}"))
                                .at(range),
                        );
                        format!("[{key}]")
                    });
                    if let Some(resource) =
                        s.source.outline.resource_key(key).and_then(|k| s.source.document.resource(k))
                    {
                        self.review.resource(s.source.document, resource)?;
                    }
                    // Ask the shared resolver for the page position. Only
                    // a slot that varies with the folio becomes a field.
                    let name = crate::vdt::reference::find_entry(&s.source.outline.targets, key)
                        .map_or_else(|| key.trim_start_matches('#'), |(k, _)| k.as_ref());
                    if label.contains('?')
                        && let Some(target) = self.anchors.get(name)
                        && let Some(known) = s.source.outline.reference_text(key, &span.attrs, |_| Some("\u{fffc}"))
                        && let Some(at) = label.bytes().zip(known.bytes()).position(|(a, b)| a != b)
                    {
                        page = Some((at, target.clone()));
                        label = known;
                    }
                    anchor = format!("#{name}");
                    if self.anchors.contains_key(name) || s.source.outline.resource_key(key).is_none() {
                        href = Some(anchor.as_str());
                    }
                    visible = &label;
                    atom = Some("ref");
                    style = "PostextReference";
                }
                Inline::Footnote(key) => {
                    if !note && let Some(number) = self.footnote(s, key)? {
                        write!(
                            xml,
                            r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="{number}"/></w:r>"#
                        )?;
                        f.atom("footnote", "\u{fffc}", origin(), None);
                        continue;
                    }
                    label = format!("[^{key}]");
                    visible = &label;
                    atom = Some("footnote");
                    self.warnings.push(
                        Diagnostic::warning("docxFootnote", format!("preserved note marker {key} as text")).at(range),
                    );
                }
                Inline::Math(tex) => {
                    let source = origin();
                    let expression = s.source.outline.numbering.resolve_if_needed(tex);
                    match math::inline(&expression, &self.styles.body.math.macros, self.equation_size()) {
                        Ok(eq) => {
                            xml.push_str(&eq);
                            let start = f.units;
                            f.atom("math", "\u{fffc}", source, self.review.math_hash(&eq)?);
                            let (_, flags) = properties(
                                span,
                                "",
                                self.plain || !body,
                                &local.as_ref().unwrap_or(&self.styles.body).text,
                            );
                            f.format(start, &flags, None);
                        }
                        Err(e) => {
                            self.warnings.push(
                                Diagnostic::warning("docxTexSource", format!("preserved TeX as text: {e}")).at(range),
                            );
                            // Retain every original source unit, including the delimiters.
                            // Content inside a caption can come from its own source.
                            let t = if s.in_resource {
                                format!("${tex}$")
                            } else {
                                let raw = &s.source.document.chapter(id.chapter).unwrap().source;
                                let a = raw.at_utf16(source.start)?;
                                let b = raw.at_utf16(source.end)?;
                                raw.slice(a.utf8..b.utf8)?.replace('\r', " ")
                            };
                            text_run(&mut xml, &t, r#"<w:rStyle w:val="PostextSourceChar"/>"#)?;
                            f.text.push_str(&t);
                            for (i, _) in t.encode_utf16().enumerate() {
                                f.unit((i < source.len()).then_some(source.start + i));
                            }
                        }
                    }
                    continue;
                }
                Inline::Citation(raw) => {
                    if let Some((resource, field)) = &s.citing {
                        let edition = s.source.citations_with(s.cancel)?;
                        // A later figure of the chapter can say other words here.
                        let same = |n: &usize| edition.context().occurrences()[*n].raw == *raw;
                        let own = edition.worded(id.chapter, resource, field, i).filter(same);
                        let own = own.map(|n| &edition.output().citations[n]).filter(|m| !m.is_empty());
                        label = own.map_or_else(|| raw.to_string(), |m| m.plain());
                    } else if let Some((text, own)) =
                        s.source.outline.cited(id, place(s, id, text, span, i)).filter(|_| !s.in_resource)
                    {
                        let source = origin();
                        if let Some(own) = own.filter(|_| !note) {
                            let number = self.cited_note(s, &own.text, source.clone())?;
                            let name = text.runs().next().filter(|(s, _)| !matches!(s.role, Inline::Footnote(_)));
                            let name = name.map_or("", |(_, name)| name);
                            text_run(&mut xml, name, &properties(span, "", true, &self.styles.body.text).0)?;
                            write!(
                                xml,
                                r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="{number}"/></w:r>"#
                            )?;
                            f.atom("citation-note", &format!("{name}\u{fffc}"), source, None);
                        } else {
                            let (runs, made) = self.words(s, text, CITATION, false)?;
                            xml.push_str(&runs);
                            f.cover("citation", made, source);
                        }
                        continue;
                    } else {
                        label = raw.to_string();
                    }
                    visible = &label;
                    atom = Some("citation");
                    style = "PostextCitation";
                }
                Inline::Object(kind, value) => {
                    let own = local.as_ref().unwrap_or(&self.styles.body).clone();
                    let object = self.object(kind, value, span, &own)?;
                    label = object.text;
                    look = object.style;
                    ink = object.props;
                    style = &look;
                    visible = &label;
                    atom = Some(kind.as_ref());
                }
                _ => {}
            }
            let named;
            if atom.is_none() {
                let own = local.as_ref().unwrap_or(&self.styles.body).clone();
                let (own, marks) = self.passage_look(span, &own, !style.is_empty())?;
                named = own;
                ink.push_str(&marks);
                if style.is_empty() {
                    style = &named;
                }
            }
            let link = href.and_then(|dest| self.link(dest, note, reference));
            if let Some(start) = link.as_ref() {
                xml.push_str(start);
            } else if href.is_some() {
                self.warnings
                    .push(Diagnostic::warning("docxLink", "unavailable or unsupported link kept as text").at(range));
            }
            if let Some((family, own)) = face.as_ref().filter(|_| atom.is_none() && !matches!(span.role, Inline::Code))
                && !ink.contains("<w:rFonts ")
                && (style.is_empty() || href.is_some())
            {
                let weight = if span.marks.bold { own.0.max(self.styles.body.text.bold_weight) } else { own.0 };
                if let Some(name) = self.fonts.emphasis(family, *own, (weight, own.1 || span.marks.italic)) {
                    ink.push_str(&super::styles::fonts(name));
                }
            }
            if matches!(style, "Hyperlink" | "PostextReference") && !ink.contains("<w:color ") {
                ink.push_str(&self.part_ink());
            }
            let (props, flags) =
                properties(span, style, self.plain || !body, &local.as_ref().unwrap_or(&self.styles.body).text);
            let props = if ink.is_empty() { props } else { super::objects::arranged(&props, &ink) };
            // The punctuation at either end of inline code belongs to
            // the code even in an RTL paragraph. Direction marks are
            // generated characters and must not consume source offsets.
            let keep_ltr = matches!(span.role, Inline::Code) && self.styles.body.rtl;
            let lrm = |xml: &mut String, f: &mut Fragment| -> Result<()> {
                f.text.push('\u{200e}');
                f.unit(None);
                text_run(xml, "\u{200e}", "")
            };
            if keep_ltr {
                lrm(&mut xml, &mut f)?;
            }
            let start = f.units;
            let mut from = f.text.len();
            if let Some(kind) = atom {
                f.atom(kind, visible, origin(), None);
            } else {
                let mut pos = span.range.start;
                for c in visible.chars() {
                    // The page ties the dash of a dialogue to its words. The
                    // file has the space that was written.
                    let tied = c == '\u{a0}' && pos == 1 && text.value.starts_with(['—', '–']);
                    let spaced = || {
                        let source = &s.source.document.chapter(range.chapter)?.source;
                        let at = source.at_utf16(base + text.original(pos)?).ok()?.utf8;
                        source.slice(at..at + 1).ok().filter(|c| c == " ")
                    };
                    let c = if tied && spaced().is_some() { ' ' } else { c };
                    let at = text.original(pos).map(|at| (base + at) as i64);
                    while page.is_none()
                        && let Some((_, mark)) = marks.next_if(|(mark, _)| at.is_some_and(|at| *mark <= at))
                    {
                        text_run(&mut xml, &f.text[from..], &props)?;
                        from = f.text.len();
                        xml.push_str(&mark);
                    }
                    let n = c.len_utf16();
                    // A line of verse ends its paragraph. The mark stands for
                    // the end of the line and the spaces of the next one.
                    if c == '\n'
                        && let Some(open) = s.verses.next()
                    {
                        text_run(&mut xml, &f.text[from..], &props)?;
                        xml.push_str(if link.is_some() { "</w:hyperlink></w:p>" } else { "</w:p>" });
                        xml.push_str(&open);
                        xml.push_str(link.as_deref().unwrap_or(""));
                        let start = text.original(pos).unwrap_or_default();
                        let end = text.original(pos + n).unwrap_or(start + 1).max(start);
                        f.atom("line", "\u{2029}", base + start..base + end, None);
                        from = f.text.len();
                        pos += n;
                        continue;
                    }
                    if !matches!(c,'\0'..='\u{8}'|'\u{b}'|'\u{c}'|'\u{e}'..='\u{1f}'|'\u{fffe}'|'\u{ffff}') {
                        f.text.push(if c == '\u{2028}' { '\n' } else { c });
                        f.written(c, n, text.original(pos), &written, base);
                    }
                    pos += n;
                }
            }
            f.format(start, &flags, if atom.is_none() { href } else { None });
            if let Inline::Ruby(reading, group) = &span.role {
                let own = local.as_deref().unwrap_or(&self.styles.body);
                let size = self.base_size(own, kind.filter(|_| !s.in_resource), note, s.in_resource);
                let (small, set) = self.reading_look(own, size, (reading, visible, *group))?;
                xml.push_str("<w:r><w:ruby>");
                xml.push_str(&set);
                xml.push_str("<w:rt>");
                text_run(&mut xml, reading, &small)?;
                xml.push_str("</w:rt><w:rubyBase>");
            }
            if let Some((at, target)) = page {
                let (head, rest) = visible.split_at(at);
                text_run(&mut xml, head, &props)?;
                page_field(&mut xml, &target, &props)?;
                text_run(&mut xml, &rest['\u{fffc}'.len_utf8()..], &props)?;
            } else {
                text_run(&mut xml, &f.text[from..], &props)?;
            }
            if matches!(span.role, Inline::Ruby(..)) {
                xml.push_str("</w:rubyBase></w:ruby></w:r>");
            }
            if keep_ltr {
                lrm(&mut xml, &mut f)?;
            }
            if link.is_some() {
                xml.push_str("</w:hyperlink>");
            }
        }
        marks.for_each(|(_, mark)| xml.push_str(&mark));
        Ok((xml, f))
    }
}
