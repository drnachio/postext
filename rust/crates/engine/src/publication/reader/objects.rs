//! Atomic spans still have a logical reading. Resolve them on their
//! owning text, independently of physical page and line fragmentation.
mod style;
use super::{N, Reader, Xml};
use crate::{
    Color, Inline, ParagraphStyle, Result,
    forms::Field,
    markup::{Span, Text},
    paragraph::{chip, swatch},
    style::{Explain, Glyph},
};
use std::fmt::Write;
pub(super) use style::Names;

pub(super) fn any(t: &Text) -> bool {
    t.value.contains(['\u{2064}', '\u{e1a0}'])
        && t.spans
            .iter()
            .any(|s| matches!(&s.role,Inline::Object(id,_) if matches!(&**id,"chip"|"swatch"|"icon"|"conum")))
}

pub(super) fn round(px: f64) -> N {
    N((px * 1000.).round() / 1000.)
}

fn sample(out: &mut String, span: &Span, style: &ParagraphStyle) -> Result<()> {
    let swatch = swatch::resolve(span, style);
    let fill = swatch.fill.map(Color::css_hex);
    write!(out, "<span class=\"pt-swatch\" role=\"img\" aria-label=\"{}\"", fill.as_deref().unwrap_or("?"))?;
    if fill.is_some() || !swatch.plain {
        out.push_str(" style=\"");
        if let Some(ink) = &fill {
            write!(out, "background-color:{ink}")?
        }
        if !swatch.plain {
            let em = |px| round(px / style.text.size.max(1.));
            if fill.is_some() {
                out.push(';')
            }
            let side = em(swatch.side);
            write!(out, "width:{side}em;height:{side}em;box-sizing:border-box")?;
            if let Some(border) = swatch.border {
                if border > 0. {
                    write!(out, ";border-width:{}em", em(border))?;
                } else {
                    out.push_str(";border:none")
                }
            }
            if let Some(ink) = swatch.stroke {
                write!(out, ";border-color:{}", ink.css_hex())?
            }
            if swatch.radius > 0. {
                write!(out, ";border-radius:{}em", em(swatch.radius))?
            }
            if swatch.gap > 0.01 {
                write!(out, ";margin-inline-end:{}em", em(swatch.gap))?
            }
        }
        out.push('"')
    }
    out.push_str("></span>");
    Ok(())
}

/// The number of a listing's callout, as its style draws it in the text.
pub(super) fn callout(out: &mut String, n: &str, style: &ParagraphStyle, code: bool, link: Option<&str>) -> Result<()> {
    let look = &style.callout_numbers;
    let glyph = if code {
        look.glyph
    } else if look.explain == Explain::Markers {
        look.list
    } else {
        Glyph::Plain
    };
    let tag = if link.is_some() { "a" } else { "span" };
    write!(out, "<{tag} class=\"pt-conum\"")?;
    if code {
        // It is read at the item that explains the line.
        out.push_str(" aria-hidden=\"true\"");
    }
    let mut plain = "";
    if let Some(href) = link {
        write!(out, " tabindex=\"-1\" href=\"{}\"", Xml(href))?;
        plain = "text-decoration:none;";
    }
    if let Some(solid) = glyph.shape() {
        let fill = look.fill.css_hex();
        let ink = look.color.unwrap_or(if solid { Color::WHITE } else { look.fill }).css_hex();
        let ground = if solid { fill.as_str() } else { "transparent" };
        let radius = if matches!(glyph, Glyph::Circle(_)) { "1em" } else { ".18em" };
        write!(
            out,
            " style=\"{plain}display:inline-block;box-sizing:border-box;min-width:1.4em;padding:0 .22em;text-align:center;font-size:.75em;line-height:1.3;border:.09em solid {fill};border-radius:{radius};background-color:{ground};color:{ink}\""
        )?;
    } else if link.is_some() {
        write!(out, " style=\"{plain}color:inherit\"")?;
    }
    write!(out, ">{}</{tag}>", Xml(&glyph.text(n)))?;
    Ok(())
}

impl Reader<'_> {
    pub(super) fn inline_object(&self, out: &mut String, i: usize, span: &Span) -> Result<bool> {
        let Inline::Object(name, label) = &span.role else { return Ok(false) };
        let style = self.book.view.paragraph_style(self.book.items[i].read.id).unwrap_or(&self.book.view.styles().body);
        match &**name {
            "swatch" => sample(out, span, style)?,
            "chip" => read_over(out, span, |out| self.label(out, i, span, label, style))?,
            "icon" => self.symbol(out, span, label, style)?,
            "conum" => callout(out, label, style, false, None)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn label(&self, out: &mut String, i: usize, span: &Span, label: &str, style: &ParagraphStyle) -> Result<()> {
        let v = chip::pick(span, style);
        let empty = label.trim().is_empty();
        out.push_str("<span class=\"pt-chip");
        if let Some(name) = v["id"].as_str().and_then(|id| self.assets.labels.get(id)) {
            write!(out, " pt-chip-{name}")?
        }
        if empty {
            out.push_str(" pt-chip-empty")
        }
        out.push_str("\" dir=\"auto\"");
        field(out, &span.attrs, empty)?;
        out.push('>');
        if !empty {
            let words = chip::label_text(label);
            for (s, text) in words.runs() {
                let mut run = s.clone();
                run.marks.bold |= span.marks.bold || v["bold"] == true;
                run.marks.italic |= span.marks.italic || v["italic"] == true;
                run.marks.underline |= span.marks.underline;
                run.marks.strike |= span.marks.strike;
                super::inline::marked(out, &run, text, false, self.place(i), false)?;
            }
        }
        out.push_str("</span>");
        Ok(())
    }
}

/// The readings that print has over a label.
pub(super) fn reading(span: &Span) -> String {
    let value = span.attrs.get(crate::exercises::print::READINGS);
    let value = value.and_then(|v| serde_json::from_str::<serde_json::Value>(v).ok());
    let rows = value.as_ref().and_then(|v| v[1].as_array()).into_iter().flatten();
    rows.filter_map(|r| r[2].as_str()).collect::<Vec<_>>().join(" ")
}

/// A label with its readings. They ask for the word where the label is a
/// blank.
pub(super) fn read_over(out: &mut String, span: &Span, label: impl FnOnce(&mut String) -> Result<()>) -> Result<()> {
    let reading = reading(span);
    if reading.is_empty() {
        return label(out);
    }
    out.push_str("<ruby>");
    label(out)?;
    write!(out, "<rt>{}</rt></ruby>", Xml(&reading))?;
    Ok(())
}

fn field(out: &mut String, attrs: &crate::markup::Attributes, empty: bool) -> Result<()> {
    if let Some(field) = Field::parse(attrs) {
        let name = field.tooltip.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(&field.name);
        let role = if empty { "img" } else { "group" };
        write!(
            out,
            " data-pt-field=\"{}\" data-pt-kind=\"{}\" role=\"{role}\" aria-label=\"{}\"",
            Xml(&field.name),
            field.kind.name(),
            Xml(name)
        )?;
    }
    Ok(())
}

/// A fixed sheet already paints this object in its SVG. Give the
/// transparent selection layer its words and a named hit area only.
pub(super) fn fixed(reader: &Reader<'_>, out: &mut String, chip: &crate::Chip) -> Result<()> {
    match chip.kind {
        crate::InlineBoxKind::Swatch | crate::InlineBoxKind::Symbol => write!(
            out,
            r#"<span class="pt-swatch" role="img" aria-label="{}" style="display:inline-block;width:100%;height:100%"></span>"#,
            Xml(&chip.accessible_name())
        )?,
        crate::InlineBoxKind::Label => {
            out.push_str("<span class=\"pt-chip\" dir=\"auto\" style=\"display:inline-block;width:100%;height:100%\"");
            field(out, &chip.attrs, chip.text().is_empty())?;
            out.push('>');
            reader.chip_words(out, chip)?;
            out.push_str("</span>")
        }
    }
    Ok(())
}
