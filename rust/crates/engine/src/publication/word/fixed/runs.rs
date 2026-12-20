//! DrawingML text is read in logical order. Rebuild that order from
//! byte ranges, independently of glyph direction or font fallback.
use super::{
    super::{
        Writer, Xml,
        inline::text_run,
        map::Fragment,
        styles::{fonts, size},
    },
    PageWriter, Result, Shape,
    text::Content,
    twips,
};
use crate::{GlyphRun, Inline, PlacedLine, markup::Span};
use std::fmt::Write;

#[derive(Default)]
struct Pending<'a> {
    props: String,
    text: String,
    href: Option<&'a str>,
}
impl<'a> Pending<'a> {
    fn flush(&mut self, writer: &mut Writer<'_>, xml: &mut String) -> Result<()> {
        if self.text.is_empty() {
            return Ok(());
        }
        let link = self.href.and_then(|uri| writer.link(uri, false, false));
        if let Some(tag) = &link {
            xml.push_str(tag);
        }
        text_run(xml, &self.text, &self.props)?;
        if link.is_some() {
            xml.push_str("</w:hyperlink>");
        }
        self.text.clear();
        Ok(())
    }
    fn push(
        &mut self,
        writer: &mut Writer<'_>,
        xml: &mut String,
        props: String,
        href: Option<&'a str>,
        value: &str,
    ) -> Result<()> {
        if self.props != props || self.href != href {
            self.flush(writer, xml)?;
            self.props = props;
            self.href = href;
        }
        self.text.push_str(value);
        Ok(())
    }
}

struct Face<'a> {
    run: &'a GlyphRun,
    span: Option<&'a Span>,
    preceding: Option<&'a GlyphRun>,
    base: f64,
    spacing: i64,
}

impl PageWriter<'_, '_> {
    fn properties(&self, f: Face<'_>) -> Result<(String, String)> {
        let r = f.run;
        let face = f
            .preceding
            .filter(|_| r.space || f.span.is_some_and(|s| matches!(&s.role,Inline::Mark(tag) if &**tag=="fixed-gap")))
            .unwrap_or(r);
        let family = self.view.fonts().get(face.font).map_or("Times New Roman", |font| &font.descriptor().family);
        let exact = face.size * 144. / self.dpi;
        let sz = exact.round().clamp(2., 1638.) as i64;
        let scale = (100. * exact / sz as f64 + 1e-9).floor().clamp(1., 600.) as i64;
        let literal = !r.space || f.span.is_some_and(|s| s.replacement.as_ref().is_some_and(|r| r.is_empty()));
        let bold = literal
            && f.span.is_some_and(|s| s.marks.bold || matches!(s.role, Inline::Reference(_)) && r.weight >= 600);
        let italic = literal && f.span.is_some_and(|s| s.marks.italic);
        let tag = match f.span.map(|s| &s.role) {
            Some(Inline::Mark(name)) => name.as_ref(),
            Some(Inline::Footnote(_)) if r.script_size => "sup",
            _ => "",
        };
        let mut flags = String::new();
        let mut props = String::new();
        let weight = if face.weight >= 600 && !bold { "W" } else { "" };
        let slant = if face.italic && !italic { "S" } else { "" };
        let script = match tag {
            "sup" => "Superscript",
            "sub" => "Subscript",
            _ => "",
        };
        if !weight.is_empty() || !slant.is_empty() || !script.is_empty() {
            write!(props, r#"<w:rStyle w:val="PostextFace{weight}{slant}{script}"/>"#)?;
        }
        props.push_str(&fonts(family));
        if bold {
            props.push_str("<w:b/><w:bCs/>");
            flags.push('b');
        }
        if italic {
            props.push_str("<w:i/><w:iCs/>");
            flags.push('i');
        }
        if matches!(tag, "smallcaps" | "sc") {
            props.push_str("<w:smallCaps/>");
            flags.push('c');
        }
        if r.strike {
            props.push_str("<w:strike/>");
        }
        let c = r.color;
        write!(props, r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)?;
        if f.spacing != 0 {
            write!(props, r#"<w:spacing w:val="{}"/>"#, f.spacing.clamp(-31680, 31680))?;
        }
        if scale != 100 {
            write!(props, r#"<w:w w:val="{scale}"/>"#)?;
        }
        props.push_str(r#"<w:kern w:val="1"/>"#);
        if !script.is_empty() {
            let delta = if tag == "sup" {
                flags.push('p');
                0.333
            } else {
                flags.push('s');
                -0.15
            };
            let shift = (f.base * delta * 144. / self.dpi).round() as i64;
            write!(props, r#"<w:position w:val="{shift}"/>"#)?;
        }
        props.push_str(&size(sz));
        if r.underline {
            props.push_str(r#"<w:u w:val="single"/>"#);
        }
        if r.rtl() {
            props.push_str("<w:rtl/>");
        }
        let lang = &self.writer.meta.language;
        if !lang.is_empty() {
            if r.rtl() {
                write!(props, r#"<w:lang w:val="{0}" w:bidi="{0}"/>"#, Xml(lang))?;
            } else {
                write!(props, r#"<w:lang w:val="{}"/>"#, Xml(lang))?;
            }
        }
        props.push_str(r#"<w14:ligatures w14:val="standardContextual"/>"#);
        Ok((props, flags))
    }

    pub(super) fn line(
        &mut self,
        xml: &mut String,
        log: &mut Fragment,
        placed: &PlacedLine,
        ctx: &Content<'_>,
    ) -> Result<()> {
        let l = &placed.line;
        let mut sorted = l.runs.iter().collect::<Vec<_>>();
        sorted.sort_unstable_by_key(|r| r.text.start);
        let mut index = l.plain.start;
        let mut previous = None;
        let mut pending = Pending::default();
        let mut hidden = l.invisible.iter().peekable();
        let mut formula = None;
        for (i, &r) in sorted.iter().enumerate() {
            let raw = l.run_text(r).unwrap_or_default();
            if raw.is_empty() {
                continue;
            }
            let span = r.span.and_then(|k| ctx.text?.spans.get(k as usize)).or_else(|| {
                if ctx.role != "caption" || !r.space {
                    return None;
                }
                ctx.text?.spans.first().filter(|s| s.range.contains(&index))
            });
            let href = r.hyperlink_span().and_then(|k| match &ctx.text?.spans.get(k as usize)?.role {
                Inline::Link(uri) => Some(uri.as_ref()),
                _ => None,
            });
            let source =
                span.and_then(|s| s.replacement.as_ref()).map(|range| ctx.offset + range.start..ctx.offset + range.end);
            if let Some(Span { role: Inline::Math(tex), .. }) = span
                && let Some(range) = source.clone()
            {
                if formula != r.span {
                    pending.flush(self.writer, xml)?;
                    self.writer.formula(xml, log, tex, false, range)?;
                    formula = r.span;
                }
                index += raw.encode_utf16().count();
                continue;
            }
            let at = log.units;
            if let Some(s) = span
                && s.range.start == index
                && let Some(range) = source.as_ref().filter(|r| !r.is_empty())
            {
                let kind = match s.role {
                    Inline::Reference(_) => Some("ref"),
                    Inline::Footnote(_) => Some("footnote"),
                    Inline::Citation(_) => Some("cite"),
                    _ => None,
                };
                if let Some(kind) = kind {
                    log.position(at, kind, range.clone());
                }
            }
            let mut spacing = twips(l.letter_spacing + l.tracking, self.dpi);
            if r.space && l.space_ratio.is_some() {
                spacing -= 2;
            }
            let following = sorted.get(i + 1).and_then(|r| r.chip.as_ref());
            if let Some(chip) = following {
                spacing += twips(chip.left + chip.padding + chip.border, self.dpi);
            }
            if let Some(chip) = &r.chip {
                let origin = placed.origin();
                let vertical = l.writing.vertical();
                let pen = if vertical { origin.y } else { origin.x } + r.start;
                let rect =
                    chip.placement(pen, placed.baseline(), vertical).bounds(chip.bounds()).expand(-chip.border / 2.);
                self.shape(
                    rect,
                    0.,
                    Shape::Box {
                        color: chip.background,
                        border: Some((chip.stroke, chip.border)),
                        radius: (chip.radius - chip.border / 2.).max(0.),
                    },
                )?;
                let label = chip.text();
                let prefix = match span.map(|s| &s.role) {
                    Some(Inline::Object(kind, _)) => kind.encode_utf16().count() + 2,
                    _ => 0,
                };
                let start = source.as_ref().map(|r| r.start + prefix);
                for n in 0..label.encode_utf16().count() {
                    log.unit(start.map(|v| v + n).filter(|v| source.as_ref().is_some_and(|r| *v < r.end)));
                }
                log.text.push_str(label);
                let face = chip.label.as_ref().and_then(|l| l.line.runs.first()).unwrap_or(r);
                if let Some((cut, _)) = label.char_indices().next_back() {
                    for (word, extra) in
                        [(&label[..cut], 0), (&label[cut..], twips(chip.right + chip.padding + chip.border, self.dpi))]
                    {
                        let (props, _) = self.properties(Face {
                            run: face,
                            span: None,
                            preceding: None,
                            base: chip.size,
                            spacing: extra,
                        })?;
                        pending.push(self.writer, xml, props, None, word)?;
                    }
                }
                index += raw.encode_utf16().count();
                previous = Some(r);
                continue;
            }
            let (props, flags) =
                self.properties(Face { run: r, span, preceding: previous, base: ctx.size, spacing })?;
            let text = if raw.contains(['\n', '\r', '\t', '\u{2028}']) {
                std::borrow::Cow::Owned(raw.replace(['\n', '\r', '\t', '\u{2028}'], " "))
            } else {
                std::borrow::Cow::Borrowed(raw)
            };
            let link = href.filter(|s| !s.starts_with('#'));
            // Same-direction runs can be separated by intervening visual
            // runs. Only the final character carries that physical gap.
            let gap = sorted.get(i + 1).filter(|next| r.rtl() == l.rtl && next.rtl() == l.rtl).map_or(0., |next| {
                if l.rtl { r.start - next.start - next.advance } else { next.start - r.start - r.advance }
            });
            if gap > 0.5
                && let Some((cut, _)) = text.char_indices().next_back()
            {
                pending.push(self.writer, xml, props, link, &text[..cut])?;
                let spacing = spacing + (gap * 1440. / self.dpi).floor() as i64;
                let (tail, _) = self.properties(Face { run: r, span, preceding: previous, base: ctx.size, spacing })?;
                pending.push(self.writer, xml, tail, link, &text[cut..])?;
            } else {
                pending.push(self.writer, xml, props, link, &text)?;
            }
            log.text.push_str(&text);
            for _ in text.encode_utf16() {
                while hidden.peek().is_some_and(|h| ctx.text.and_then(|t| t.original(index)) == Some(h.start)) {
                    hidden.next();
                    index += 1;
                }
                if index >= l.plain.end || source.as_ref().is_some_and(|r| r.is_empty()) {
                    log.unit(None);
                } else {
                    log.unit(ctx.original(index));
                }
                index += 1;
            }
            log.format(at, &flags, href);
            previous = Some(r);
        }
        pending.flush(self.writer, xml)
    }
}
