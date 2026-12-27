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
    fit::{self, Adjustment, Fit, Target},
    text::Content,
    twips,
};
use crate::utf16::Utf16 as _;
use crate::{GlyphRun, Inline, PlacedLine, markup::Span};
use std::fmt::Write;

#[derive(Default)]
struct Pending<'a> {
    props: String,
    text: String,
    href: Option<&'a str>,
    linked: bool,
}
impl<'a> Pending<'a> {
    fn run(&mut self, xml: &mut String) -> Result<()> {
        if !self.text.is_empty() {
            text_run(xml, &self.text, &self.props)?;
            self.text.clear();
        }
        Ok(())
    }
    fn flush(&mut self, xml: &mut String) -> Result<()> {
        self.run(xml)?;
        if self.linked {
            xml.push_str("</w:hyperlink>");
            self.linked = false;
        }
        self.href = None;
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
        // A tracking or font change inside a link only ends its run.
        // Separate hyperlink elements break shaping in some Word readers.
        if self.href != href {
            self.flush(xml)?;
            self.href = href;
            if let Some(tag) = href.and_then(|uri| writer.link(uri, false, false)) {
                xml.push_str(&tag);
                self.linked = true;
            }
        }
        if self.props != props {
            self.run(xml)?;
            self.props = props;
        }
        self.text.push_str(value);
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Face<'a> {
    run: &'a GlyphRun,
    span: Option<&'a Span>,
    preceding: Option<&'a GlyphRun>,
    caption: bool,
    rtl_marker: bool,
    base: f64,
    adjustment: Adjustment,
}

impl<'a> Face<'a> {
    fn written(&self) -> &'a GlyphRun {
        self.preceding
            .filter(|_| {
                self.run.space || self.span.is_some_and(|s| matches!(&s.role,Inline::Mark(tag) if &**tag=="fixed-gap"))
            })
            .unwrap_or(self.run)
    }
}
impl PageWriter<'_, '_> {
    fn properties(&self, f: Face<'_>) -> Result<(String, String, Option<bool>)> {
        let r = f.run;
        let face = f.written();
        let family = self.view.fonts().get(face.font).map_or("Times New Roman", |font| &font.descriptor().family);
        let (sz, original) = fit::size(face.size, self.dpi);
        let scale = f.adjustment.scale.unwrap_or(original);
        let literal =
            !r.space || f.caption || f.span.is_some_and(|s| s.replacement.as_ref().is_some_and(|r| r.is_empty()));
        let selected = self.writer.fonts.select(family, face.weight, face.italic);
        let bold = literal
            && selected.bold
            && f.span.is_some_and(|s| s.marks.bold || matches!(s.role, Inline::Reference(_)) && r.weight >= 600);
        // The typography may express emphasis with a color, an overline,
        // weight or a change back to roman. Log only direct Word flags.
        let source = literal && f.span.is_some_and(|s| s.marks.italic);
        let italic = source && selected.italic;
        let source_italic = (source || (!r.space && selected.italic)).then_some(source);
        let tag = match f.span.map(|s| &s.role) {
            Some(Inline::Mark(name)) => name.as_ref(),
            Some(Inline::Footnote(_)) if r.script_size => "sup",
            _ => "",
        };
        let mut flags = String::new();
        let mut props = String::new();
        let weight = if selected.bold && !bold { "W" } else { "" };
        let slant = if selected.italic && !italic { "S" } else { "" };
        let script = match tag {
            "sup" => "Superscript",
            "sub" => "Subscript",
            _ => "",
        };
        if !weight.is_empty() || !slant.is_empty() || !script.is_empty() {
            write!(props, r#"<w:rStyle w:val="PostextFace{weight}{slant}{script}"/>"#)?;
        }
        props.push_str(&fonts(if f.adjustment.symbol { "Segoe UI Symbol" } else { selected.name }));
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
        if r.equation.is_some() {
            props.push_str("<w:noProof/>");
        }
        if r.strike {
            props.push_str("<w:strike/>");
        }
        let c = r.color;
        write!(props, r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)?;
        if f.adjustment.spacing != 0 {
            write!(props, r#"<w:spacing w:val="{}"/>"#, f.adjustment.spacing.clamp(-31680, 31680))?;
        }
        if scale != 100 {
            write!(props, r#"<w:w w:val="{scale}"/>"#)?;
        }
        props.push_str(if f.adjustment.fitted { r#"<w:kern w:val="0"/>"# } else { r#"<w:kern w:val="1"/>"# });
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
        let rtl = f.rtl_marker || r.rtl();
        if rtl {
            props.push_str("<w:rtl/>");
        }
        let lang = &self.writer.meta.language;
        if self.writer.explicit_language {
            if rtl {
                write!(props, r#"<w:lang w:val="{0}" w:bidi="{0}"/>"#, Xml(lang))?;
            } else {
                write!(props, r#"<w:lang w:val="{}"/>"#, Xml(lang))?;
            }
        }
        props.push_str(r#"<w14:ligatures w14:val="standardContextual"/>"#);
        Ok((props, flags, source_italic))
    }

    pub(super) fn line(
        &mut self,
        xml: &mut String,
        log: &mut Fragment,
        placed: &PlacedLine,
        ctx: &Content<'_>,
        mut tabs: &[super::tabs::Stop],
    ) -> Result<()> {
        let l = &placed.line;
        let mut sorted = l.runs.iter().collect::<Vec<_>>();
        sorted.sort_unstable_by_key(|r| r.text.start);
        let mut index = l.plain.start;
        let justified = l.space_ratio.is_some() || (ctx.justify_last && l.last);
        let mut previous = None;
        let mut pending = Pending::default();
        let mut fit = Fit::default();
        let mut hidden = l.invisible.iter().peekable();
        for (i, &r) in sorted.iter().enumerate() {
            let raw = l.run_text(r).unwrap_or_default();
            if raw.is_empty() {
                continue;
            }
            let span = r.span.and_then(|k| ctx.text?.spans.get(k as usize)).or_else(|| {
                if ctx.role != "caption" || !r.space {
                    return None;
                }
                let spans = &ctx.text?.spans;
                spans.get(spans.partition_point(|s| s.range.end <= index)).filter(|s| s.range.contains(&index))
            });
            let href = ctx.text.and_then(|text| r.hyperlink(text));
            let source =
                span.and_then(|s| s.replacement.as_ref()).map(|range| ctx.offset + range.start..ctx.offset + range.end);
            if r.equation.is_some() {
                let at = log.units;
                if let Some(range) = source.filter(|range| !range.is_empty()) {
                    log.position(at, "math", range.clone());
                    log.unit(Some(range.start));
                } else {
                    log.unit(None);
                }
                log.text.push('\u{a0}');
                let face =
                    self.view.fonts().get(r.font).and_then(|face| {
                        self.writer.fonts.select(&face.descriptor().family, r.weight, r.italic).source
                    });
                let (props, marks, source_italic) = self.properties(Face {
                    run: r,
                    span,
                    preceding: None,
                    caption: false,
                    rtl_marker: false,
                    base: ctx.size,
                    adjustment: fit.holder(r, self.dpi, face)?,
                })?;
                pending.push(self.writer, xml, props, href, "\u{a0}")?;
                log.run_format(at, &marks, href, source_italic);
                index += 1;
                // The holder does not change the last written word's face.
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
            // The compositor applies tracking to text. A space has its
            // own advance, even when the words beside it were tightened.
            let mut spacing = if r.space { 0 } else { twips(l.letter_spacing + l.tracking, self.dpi) };
            if r.space && justified {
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
                let baseline = placed.baseline() + l.seat(false) - l.baseline;
                let rect = chip.placement(pen, baseline, vertical).bounds(chip.bounds()).expand(-chip.border / 2.);
                self.shape(
                    rect,
                    0.,
                    Shape::Box {
                        color: chip.background,
                        border: chip.rule.is_none().then_some((chip.stroke, chip.border)),
                        radius: (chip.radius - chip.border / 2.).max(0.),
                    },
                )?;
                if chip.rule.is_some() {
                    let b = chip.bounds();
                    // A blank is ruled at its foot, a line sample across its middle.
                    let y = if chip.kind == crate::InlineBoxKind::Symbol {
                        b.center().y
                    } else {
                        b.bottom() - chip.border / 2.
                    };
                    let edge = crate::Rect::new(b.x, y, b.width, 0.);
                    let edge = chip.placement(pen, baseline, vertical).bounds(edge);
                    self.shape(edge, 0., Shape::Rule(chip.stroke, chip.border))?;
                }
                if let Some(picture) = &chip.picture {
                    self.placed_image(picture, false, chip.placement(pen, baseline, vertical))?;
                }
                let label = chip.text();
                let prefix = match span.map(|s| &s.role) {
                    Some(Inline::Object(kind, _)) => kind.utf16_len() + 2,
                    _ => 0,
                };
                let start = source.as_ref().map(|r| r.start + prefix);
                for n in 0..label.utf16_len() {
                    log.unit(start.map(|v| v + n).filter(|v| source.as_ref().is_some_and(|r| *v < r.end)));
                }
                log.text.push_str(label);
                let face = chip.label.as_ref().and_then(|l| l.line.runs.first()).unwrap_or(r);
                if let Some((cut, _)) = label.char_indices().next_back() {
                    for (word, extra) in
                        [(&label[..cut], 0), (&label[cut..], twips(chip.right + chip.padding + chip.border, self.dpi))]
                    {
                        let (props, _, _) = self.properties(Face {
                            run: face,
                            span: None,
                            preceding: None,
                            caption: false,
                            rtl_marker: false,
                            base: chip.size,
                            adjustment: Adjustment { spacing: extra, ..Default::default() },
                        })?;
                        pending.push(self.writer, xml, props, None, word)?;
                    }
                }
                index += raw.utf16_len();
                previous = Some(r);
                continue;
            }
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
            let f = Face {
                run: r,
                span,
                preceding: previous.or_else(|| {
                    r.space
                        .then(|| {
                            sorted[i + 1..]
                                .iter()
                                .copied()
                                .find(|q| !q.space && q.equation.is_none() && q.chip.is_none())
                        })
                        .flatten()
                }),
                caption: ctx.role == "caption",
                rtl_marker: ctx.role == "marker" && l.rtl && !l.writing.vertical(),
                base: ctx.size,
                adjustment: Adjustment::default(),
            };
            let mut flags = String::new();
            let mut slant = None;
            let tab = tabs.first().is_some_and(|s| s.byte == r.text.start);
            if tab {
                let (props, marks, source_italic) = self.properties(f)?;
                flags = marks;
                slant = source_italic;
                // Close text in the same link. A tab has neither
                // character spacing nor a width adjustment.
                pending.push(self.writer, xml, props, link, "")?;
                pending.run(xml)?;
                write!(xml, "<w:r>{}<w:tab/></w:r>", pending.props)?;
                tabs = &tabs[1..];
            } else {
                let written = f.written();
                let face = self.view.fonts().get(written.font).and_then(|face| {
                    self.writer.fonts.select(&face.descriptor().family, written.weight, written.italic).source
                });
                let before_tab =
                    tabs.first().is_some_and(|s| sorted.get(i + 1).is_some_and(|n| n.text.start == s.byte));
                let gap = if gap > 0.5 && !before_tab { (gap * 1440. / self.dpi).floor() as i64 } else { 0 };
                let small_caps = span
                    .is_some_and(|s| matches!(&s.role,Inline::Mark(tag) if matches!(tag.as_ref(),"smallcaps"|"sc")));
                let parts = fit.pieces(Target {
                    line: l,
                    justified,
                    run: r,
                    text: &text,
                    face,
                    px: written.size,
                    dpi: self.dpi,
                    flat: spacing,
                    gap,
                    small_caps,
                })?;
                for part in parts {
                    let (props, marks, source_italic) = self.properties(Face { adjustment: part.adjustment, ..f })?;
                    flags = marks;
                    slant = source_italic;
                    pending.push(self.writer, xml, props, link, &text[part.bytes.clone()])?;
                }
            }
            let text = if tab { "\t" } else { text.as_ref() };
            log.text.push_str(text);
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
            log.run_format(at, &flags, href, slant);
            if !r.space {
                previous = Some(r);
            }
        }
        pending.flush(xml)
    }
}
