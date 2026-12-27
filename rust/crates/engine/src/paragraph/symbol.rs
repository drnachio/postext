//! Symbols in a line of text: a picture of the publication, a glyph or a
//! sample of a line. A symbol is as tall as a capital, stands on the
//! baseline and is read by its alternative text.
use super::{Chip, Composer, InlineBoxKind};
use crate::{
    Color, ParagraphStyle, Rect, Result,
    markup::Span,
    paint::{FramePaths, Rule},
    vdt::Image,
};
use std::sync::Arc;

/// Project file of the picture.
pub(crate) const FILE: &str = "postext-file";
/// Vector source written in the resource itself.
pub(crate) const SOURCE: &str = "postext-source";
/// Width of the picture over its height.
pub(crate) const ASPECT: &str = "postext-aspect";
/// Height of a capital in ems.
pub(crate) const CAPITAL: f64 = 0.75;

pub(crate) type Palette = std::collections::BTreeMap<Arc<str>, Color>;

/// The color that a symbol names, by its code or its entry in the palette.
pub(crate) fn tint(span: &Span, palette: &Palette) -> Option<Color> {
    let name = span.attrs.get("color")?.trim();
    Color::from_hex(name).or_else(|| palette.get(name).copied())
}

/// Height, reach below the baseline and tint of a symbol.
pub(crate) fn dimensions(span: &Span, style: &ParagraphStyle) -> (f64, f64, Option<Color>) {
    let em = style.text.size;
    let number = |k: &str| span.attrs.get(k)?.trim().parse::<f64>().ok().filter(|v| *v > 0. && *v <= 1e4);
    let tint = tint(span, &style.palette);
    ((number("size").unwrap_or(CAPITAL) * em).max(1.), number("drop").unwrap_or(0.) * em, tint)
}

/// The picture of a symbol in a box of its own proportions.
pub(crate) fn picture(span: &Span, alt: &str, height: f64, tint: Option<Color>) -> Option<Image> {
    let attr = |k: &str| span.attrs.get(k).map(|s| Arc::from(s.as_str()));
    let (file, svg) = (attr(FILE), attr(SOURCE));
    (file.is_some() || svg.is_some()).then(|| Image {
        id: span.attrs["resource"].trim().into(),
        file,
        video: None,
        diagram: None,
        svg,
        bounds: Rect::new(0., 0., height * aspect(span), height),
        alt: alt.into(),
        decorative: alt.is_empty(),
        crop: None,
        intrinsic: None,
        slices: None,
        labels: None,
        tint,
    })
}

fn aspect(span: &Span) -> f64 {
    span.attrs.get(ASPECT).and_then(|v| v.parse().ok()).unwrap_or(1.)
}

impl Composer {
    pub(super) fn symbol(&mut self, span: &Span, alt: &str, style: &ParagraphStyle) -> Result<Chip> {
        let (height, drop, tint) = dimensions(span, style);
        let text = &style.text;
        let ink = if span.marks.bold {
            text.bold_color
        } else if span.marks.italic {
            text.italic_color
        } else {
            text.color
        };
        let mut chip = Chip {
            kind: InlineBoxKind::Symbol,
            paths: FramePaths::default(),
            rule: None,
            ink: None,
            readings: vec![],
            plain_swatch: false,
            named_swatch: false,
            picture: None,
            alt: Some(alt.into()),
            style: "".into(),
            field: None,
            attrs: span.attrs.clone(),
            size: text.size,
            label: None,
            width: height,
            ascent: height - drop,
            descent: drop,
            left: 0.,
            right: 0.,
            padding: 0.,
            border: 0.,
            radius: 0.,
            background: Color::CLEAR,
            stroke: Color::CLEAR,
            gap: 0.,
        };
        if span.attrs.contains_key("resource") {
            chip.width = height * aspect(span);
            chip.picture = picture(span, alt, height, tint).map(Arc::new);
            if chip.picture.is_none() {
                // An empty outline holds the place of an unknown picture.
                chip.border = (height * 0.06).max(0.5);
                chip.stroke = ink;
                chip.paths = FramePaths::new(chip.bounds(), 0., chip.border, chip.background, ink);
            }
        } else if let Some(glyph) = span.attrs.get("glyph") {
            let mut inner = style.clone();
            inner.text.size = height / CAPITAL;
            inner.text.leading = inner.text.size;
            if let Some(family) = span.attrs.get("font").map(|s| s.trim()).filter(|s| !s.is_empty()) {
                inner.text.family = family.into();
                inner.text.weight = 400;
                inner.text.italic = false;
            }
            inner.text.color = tint.unwrap_or(ink);
            if let Some(line) = self.label_line(&crate::markup::Text::plain(glyph, 0), &mut inner)? {
                chip.width = line.advance;
                chip.label = Some(super::chip::seated(line, 0., height));
            } else {
                chip.width = 0.;
            }
        } else {
            chip.width = height * 2.;
            chip.border = (0.09 * text.size).max(1.);
            chip.stroke = tint.unwrap_or(ink);
            let kind = span.attrs.get("line").map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
            chip.rule = Some(Rule::across(0., chip.width, height * 0.5, chip.border, &kind, 2.));
        }
        Ok(chip)
    }
}

impl crate::PlacedLine {
    /// The pictures set in this line, with their place in its coordinates.
    pub fn symbols(&self) -> impl Iterator<Item = (crate::Transform, &Image)> {
        let origin = self.origin();
        self.line.runs.iter().filter_map(move |run| {
            let chip = run.chip.as_ref()?;
            let img = chip.picture.as_deref()?;
            let at = chip.placement(run.start, self.line.seat(false), self.line.writing.vertical());
            Some((at.then(crate::Transform::translation(origin)), img))
        })
    }
}
