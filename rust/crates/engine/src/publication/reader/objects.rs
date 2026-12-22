//! Atomic spans still have a logical reading. Resolve them on their
//! owning text, independently of physical page and line fragmentation.
mod style;
use super::{N, Reader, Xml};
use crate::{
    Color, Inline, ParagraphStyle, Result,
    forms::Field,
    markup::{Span, Text},
    paragraph::{chip, swatch},
};
use std::fmt::Write;
pub(super) use style::Names;

pub(super) fn any(t: &Text) -> bool {
    t.value.contains(['\u{2064}', '\u{e1a0}'])
        && t.spans.iter().any(|s| matches!(&s.role,Inline::Object(id,_) if matches!(&**id,"chip"|"swatch")))
}

fn round(px: f64) -> N {
    N((px * 1000.).round() / 1000.)
}

fn colour(c: Color) -> String {
    let mut hex = c.hex();
    if c.a != 255 {
        write!(hex, "{:02x}", c.a).unwrap()
    }
    hex
}

fn sample(out: &mut String, span: &Span, style: &ParagraphStyle) -> Result<()> {
    let swatch = swatch::resolve(span, style);
    let fill = swatch.fill.map(colour);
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
                write!(out, ";border-color:{}", colour(ink))?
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

impl Reader<'_> {
    pub(super) fn inline_object(&self, out: &mut String, i: usize, span: &Span) -> Result<bool> {
        let Inline::Object(name, label) = &span.role else { return Ok(false) };
        let style = self.book.view.paragraph_style(self.book.items[i].read.id).unwrap_or(&self.book.view.styles().body);
        match &**name {
            "swatch" => sample(out, span, style)?,
            "chip" => self.label(out, span, label, style)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn label(&self, out: &mut String, span: &Span, label: &str, style: &ParagraphStyle) -> Result<()> {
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
        if let Some(field) = Field::parse(&span.attrs) {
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
        out.push('>');
        if !empty {
            let words = chip::label_text(label);
            for (s, text) in words.runs() {
                let mut run = s.clone();
                run.marks.bold |= span.marks.bold || v["bold"] == true;
                run.marks.italic |= span.marks.italic || v["italic"] == true;
                run.marks.underline |= span.marks.underline;
                run.marks.strike |= span.marks.strike;
                super::inline::marked(out, &run, text, false)?;
            }
        }
        out.push_str("</span>");
        Ok(())
    }
}
