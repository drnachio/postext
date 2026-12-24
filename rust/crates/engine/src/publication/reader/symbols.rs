//! Symbols of a line of text in a reflowing publication: a picture keeps
//! its file, a glyph stays a character and a line sample is drawn by the
//! style sheet. Each is read by its alternative text.
use super::{Reader, Xml, assets::family, objects::round};
use crate::{
    Color, Inline, ParagraphStyle, Result,
    markup::{Span, Text},
    paragraph::symbol,
    vdt::Image,
};
use std::fmt::Write;

/// Name shared by every use of the same picture.
pub(super) fn key(img: &Image) -> std::borrow::Cow<'_, str> {
    let key = img.file.as_deref().or(img.svg.as_deref()).unwrap_or(&img.id);
    img.tint.map_or(key.into(), |c| format!("{key} {}", c.css_hex()).into())
}

/// The pictures set as symbols in a text.
pub(super) fn pictures<'a>(t: &'a Text, palette: &'a symbol::Palette) -> impl Iterator<Item = Image> + 'a {
    let any = t.value.contains('\u{2064}');
    t.spans.iter().filter(move |_| any).filter_map(|s| match &s.role {
        Inline::Object(kind, alt) if &**kind == "icon" => symbol::picture(s, alt, 1., symbol::tint(s, palette)),
        _ => None,
    })
}

impl Reader<'_> {
    pub(super) fn symbol(&self, out: &mut String, span: &Span, alt: &str, style: &ParagraphStyle) -> Result<()> {
        let (height, drop, tint) = symbol::dimensions(span, style);
        let em = |px: f64| round(px / style.text.size.max(1.));
        let ink = tint.map(Color::css_hex);
        let named = |out: &mut String| {
            if alt.is_empty() {
                out.push_str(" aria-hidden=\"true\"");
                Ok(())
            } else {
                write!(out, " role=\"img\" aria-label=\"{}\"", Xml(alt))
            }
        };
        if span.attrs.contains_key("resource") {
            let own = symbol::tint(span, &self.book.view.styles().body.palette);
            let file =
                symbol::picture(span, alt, height, own).and_then(|img| self.assets.symbols.get(&*key(&img)).copied());
            if let Some(i) = file {
                write!(
                    out,
                    "<img class=\"pt-symbol\" style=\"height:{}em;vertical-align:{}em\" ",
                    em(height),
                    em(-drop)
                )?;
                return self.source(out, i, alt);
            }
            out.push_str("<span class=\"pt-symbol\"");
            named(out)?;
            out.push('>');
        } else if let Some(glyph) = span.attrs.get("glyph") {
            out.push_str("<span class=\"pt-symbol\"");
            named(out)?;
            write!(out, " style=\"font-size:{}em", em(height / symbol::CAPITAL))?;
            if drop > 0. {
                write!(out, ";vertical-align:{}em", em(-drop * symbol::CAPITAL * style.text.size / height))?;
            }
            if let Some(name) = span.attrs.get("font").map(|s| s.trim()).filter(|s| !s.is_empty()) {
                write!(out, ";font-family:'{}'", family(name))?;
            }
            if let Some(ink) = &ink {
                write!(out, ";color:{ink}")?;
            }
            write!(out, "\">{}", Xml(glyph))?;
        } else {
            let line = match span.attrs.get("line").map(|s| s.trim().to_ascii_lowercase()).as_deref() {
                Some("dashed") => "dashed",
                Some("dotted") => "dotted",
                _ => "solid",
            };
            let weight = (0.09 * style.text.size).max(1.);
            out.push_str("<span class=\"pt-symbol\"");
            named(out)?;
            write!(
                out,
                " style=\"display:inline-block;width:{}em;vertical-align:{}em;border-top:{}em {line} {}\">",
                em(height * 2.),
                em((height - weight) / 2. - drop),
                em(weight),
                ink.as_deref().unwrap_or("currentColor")
            )?;
        }
        out.push_str("</span>");
        Ok(())
    }
}
