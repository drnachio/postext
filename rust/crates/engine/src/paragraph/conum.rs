//! The number of a listing's callout as a box: beside its line of code,
//! before the item that explains it and in the text.
use super::{Chip, Composer, Line, Measures, Setting, chip::Label};
use crate::{
    Color, Inline, ParagraphStyle, Result,
    markup::{Attributes, Marks, Span, Strip},
    style::{CalloutNumbers, Glyph, dim},
};
use std::sync::Arc;

/// Set on a number that stands beside code or before an item: the centre of
/// its box lies on the centre of the digits.
const CENTRED: &str = "postext-centred";

/// The lines a number of the text stands for, in an edition that shows no
/// numbers in its listings.
pub(crate) const LINES: &str = "postext-lines";

fn size(look: &CalloutNumbers, style: &ParagraphStyle) -> f64 {
    dim(&look.size, style.dpi, style.text.size, style.text.size * 0.75).max(1.)
}

impl Composer {
    pub(super) fn callout_number(&mut self, span: &Span, n: &str, style: &ParagraphStyle) -> Result<Chip> {
        let look = style.callout_numbers.clone();
        let mark = span.attrs.get(CENTRED);
        let lines = span.attrs.get(LINES).map(String::as_str);
        let glyph = if mark.is_some_and(|v| v == "code") {
            look.glyph
        } else if mark.is_some() || look.explain == crate::style::Explain::Markers {
            look.list
        } else {
            Glyph::Plain
        };
        let size = size(&look, style);
        let shape = glyph.shape();
        let hollow = shape == Some(false);
        let border = if hollow { (size * 0.09).max(0.6) } else { 0. };
        let pad = if shape.is_some() { size * 0.12 } else { 0. };
        let height = size * 1.05 + 2. * (pad + border);
        // The box of a mark is centred on the digits instead of on the
        // letters of the text.
        let rise = if mark.is_some() { size * 0.085 } else { 0. };
        let fill = look.fill;
        let ink = look.color.unwrap_or(if shape == Some(true) { Color::WHITE } else { fill });
        let weight = if mark.is_some() || look.weight < 600 { look.weight } else { style.text.bold_weight };
        let label = Label {
            id: "conum",
            size,
            border,
            top: pad + rise,
            bottom: pad - rise,
            pad: if shape.is_some() { size * 0.22 } else { 0. },
            min_width: if shape.is_some() { height } else { 0. },
            radius: if matches!(glyph, Glyph::Circle(_)) { height } else { size * 0.18 },
            gap: 0.,
            background: if shape == Some(true) { fill } else { Color::CLEAR },
            stroke: if hollow { fill } else { Color::CLEAR },
            family: lines.is_none().then_some(&*look.family),
            weight: lines.is_none().then_some(weight),
            italic: false,
            color: lines.is_none().then_some(ink),
            underline: None,
            pen: None,
        };
        let mut plain;
        let style = if style.text.italic {
            plain = style.clone();
            plain.text.italic = false;
            &plain
        } else {
            style
        };
        self.boxed(span, lines.unwrap_or(&glyph.text(n)), style, label)
    }

    /// A number standing alone on a line, beside code or before an item.
    pub(crate) fn callout_mark(&mut self, n: u64, code: bool, style: &ParagraphStyle) -> Result<Arc<Line>> {
        let attrs = Attributes::from([(CENTRED.into(), if code { "code" } else { "item" }.into())]);
        let mut text = Strip::detached();
        let role = Inline::Object("conum".into(), n.to_string().into());
        text.object("\u{e1a0}", role, &attrs, &Marks::default(), 0..0);
        let text = text.finish();
        let mut style = style.clone();
        style.first_indent = 0.;
        style.indent = 0.;
        style.inset = 0.;
        style.end_inset = None;
        style.align = crate::Alignment::Left;
        style.writing = crate::WritingMode::Horizontal;
        let setting = Setting::Normal { split_words: false, label: None };
        let set = self.setting(&text, 1, &style, &Measures::uniform(&1e8), setting)?;
        set.and_then(|p| p.lines.first().cloned()).ok_or_else(|| crate::Error::Layout("callout number declined".into()))
    }

    /// Room between the numbers of one line of code.
    pub(super) fn callout_space(style: &ParagraphStyle) -> f64 {
        size(&style.callout_numbers, style) * 0.25
    }
}
