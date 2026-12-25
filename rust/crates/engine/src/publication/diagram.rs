//! One diagram as an SVG file of its own, sized as it prints.
use super::{ExportOptions, media::Asset};
use crate::{
    Diagnostic, Error, FontId, Result,
    diagrams::{DiagramDrawing, SheetOptions},
    xml::DoubleQuoted,
};
use std::{collections::BTreeSet, fmt::Write, sync::Arc};

/// Numbers with up to three decimals.
fn num(v: f64) -> f64 {
    (v * 1000.).round() / 1000. + 0.
}

impl DiagramDrawing {
    /// A complete SVG file: the drawing at the size it prints at, its
    /// padding and ground, and its alternative text. `embed_fonts` puts in it
    /// the faces that its words are set in, so that it looks the same where
    /// they are not installed. Faces that may not be given away are named
    /// only, and told.
    pub fn to_svg(&self, sheet: &SheetOptions, embed_fonts: bool) -> Result<(String, Vec<Diagnostic>)> {
        let (inner_width, inner_height) = self.size();
        let pad = sheet.padding;
        let (width, height) = (inner_width + pad * 2., inner_height + pad * 2.);
        let mm = |px: f64| num(px * 25.4 / self.dpi);
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\"><title>{}</title>",
            mm(width),
            mm(height),
            num(width),
            num(height),
            DoubleQuoted(&self.alt)
        );
        if !self.info.description.is_empty() {
            write!(out, "<desc>{}</desc>", DoubleQuoted(&self.info.description))?;
        }
        let mut told = Vec::new();
        if embed_fonts && !self.failed {
            self.faces(&mut out, &mut told)?;
        }
        if let Some(ground) = sheet.ground {
            let (w, h) = (num(width), num(height));
            write!(out, "<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>", ground.hex())?;
        }
        let place = format!(
            "x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
            num(pad),
            num(pad),
            num(inner_width),
            num(inner_height)
        );
        if self.failed {
            write!(out, "<rect {place} fill=\"#ececec\"/>")?;
        } else {
            let (w, h) = (num(self.natural.0), num(self.natural.1));
            write!(out, "<svg {place} viewBox=\"0 0 {w} {h}\">{}", body(&self.svg))?;
        }
        out.push_str("</svg>\n");
        if out.len() > ExportOptions::default().max_bytes {
            return Err(Error::Limit("publication bytes"));
        }
        Ok((out, told))
    }

    /// The faces of the words of the drawing, as rules of its style sheet.
    fn faces(&self, out: &mut String, told: &mut Vec<Diagnostic>) -> Result<()> {
        let fonts = self.view().fonts();
        let mut used: BTreeSet<FontId> = BTreeSet::new();
        for tag in self.svg.split("<text ").skip(1).filter_map(|rest| rest.split_once('>')).map(|(tag, _)| tag) {
            let attr = |name: &str| tag.split_once(&format!("{name}=\"")).and_then(|(_, v)| v.split('"').next());
            let weight = attr("font-weight").and_then(|w| w.parse().ok()).unwrap_or(400);
            let italic = attr("font-style") == Some("italic");
            let families = attr("font-family").unwrap_or_default().split(',');
            used.extend(families.filter_map(|f| fonts.select(f.trim(), weight, italic)).take(1));
        }
        let mut rules = String::new();
        for face in used.into_iter().filter_map(|id| fonts.get(id)) {
            let desc = face.descriptor();
            if !desc.redistributable || !face.embedding().outlines || face.bytes().starts_with(b"ttcf") {
                told.push(Diagnostic::warning(
                    "font-withheld",
                    format!("{} {} omitted from publication", desc.family, desc.weight),
                ));
                continue;
            }
            let mime = if face.bytes().starts_with(b"OTTO") { "font/otf" } else { "font/ttf" };
            let asset = Asset { mime, bytes: Arc::clone(face.bytes()), ink: None, stencil: None };
            write!(
                rules,
                "@font-face{{font-family:'{}';font-weight:{};font-style:{};src:url(",
                desc.family.replace(['\'', '\\', '<', '&'], ""),
                desc.weight,
                if desc.italic { "italic" } else { "normal" }
            )?;
            asset.append_url(&mut rules);
            rules.push_str(")}");
        }
        if !rules.is_empty() {
            write!(out, "<style>{rules}</style>")?;
        }
        Ok(())
    }
}

/// The drawing after its own root, title and description, with the end of
/// the root.
fn body(svg: &str) -> &str {
    let mut rest = svg.split_once('>').map_or("", |(_, rest)| rest);
    for (start, end) in [("<title>", "</title>"), ("<desc>", "</desc>")] {
        if let Some((_, after)) = rest.strip_prefix(start).and_then(|r| r.split_once(end)) {
            rest = after;
        }
    }
    rest
}
