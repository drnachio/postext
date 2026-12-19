//! Atomic inline labels. Only the single replacement character enters
//! paragraph breaking. The label retains real glyphs for every backend.
use super::{Composer, Input, Measures};
use crate::{
    Alignment, Color, Inline, ParagraphStyle, PlacedLine, Rect, Result, WritingMode,
    markup::{Attributes, Span, Text},
    style::dim,
    vdt::LineRole,
};
use serde_json::Value;
use std::sync::Arc;

/// One measured inline box. All dimensions use document pixels. The
/// containing run advances by both margins plus the outer box width.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub(crate) outline: Arc<[crate::PathElement]>,
    /// Resolved style identifier.
    pub style: Arc<str>,
    /// Original object attributes, including field type and constraints.
    pub attrs: Attributes,
    /// Field identifier for an interactive control.
    pub field: Option<Arc<str>>,
    /// The label relative to the upper left of the outer box.
    pub label: Option<PlacedLine>,
    /// Text size, including fields without a visible value.
    pub size: f64,
    /// Border-box width.
    pub width: f64,
    /// Distance from baseline to the top edge.
    pub ascent: f64,
    /// Distance from baseline to the bottom edge.
    pub descent: f64,
    /// Space before the box.
    pub left: f64,
    /// Space after the box.
    pub right: f64,
    /// Padding on each side including minimum-width centering.
    pub padding: f64,
    /// Outline thickness.
    pub border: f64,
    /// Rounded corner radius.
    pub radius: f64,
    /// Fill.
    pub background: Color,
    /// Stroke.
    pub stroke: Color,
    /// Minimum gap beside a word space.
    pub gap: f64,
}
impl Chip {
    /// Mapping from the local border box to a line with the given baseline.
    pub fn placement(&self, pen: f64, baseline: f64, vertical: bool) -> crate::Transform {
        if vertical {
            crate::Transform([0., 1., -1., 0., baseline + self.ascent, pen + self.left])
        } else {
            crate::Transform::translation(crate::Point::new(pen + self.left, baseline - self.ascent))
        }
    }
    /// Full advance used by the line solver.
    pub fn advance(&self) -> f64 {
        self.left + self.width + self.right
    }
    /// Border box in the chip's own coordinates.
    pub fn bounds(&self) -> Rect {
        Rect::new(0., 0., self.width, self.ascent + self.descent)
    }
    /// Logical text of the label. An unfilled field has no text.
    pub fn text(&self) -> &str {
        self.label.as_ref().map_or("", |l| l.text())
    }
}

fn rounded(width: f64, height: f64, radius: f64, border: f64) -> Arc<[crate::PathElement]> {
    use crate::{PathElement::*, Point};
    let x = border * 0.5;
    let r = (radius - x).max(0.);
    if r == 0. {
        return Arc::default();
    }
    let w = width - x;
    let h = height - x;
    let a = r * (1. - 0.5522847498307936);
    let p = Point::new;
    Arc::from([
        Move(p(x + r, x)),
        Line(p(w - r, x)),
        Cubic(p(w - a, x), p(w, x + a), p(w, x + r)),
        Line(p(w, h - r)),
        Cubic(p(w, h - a), p(w - a, h), p(w - r, h)),
        Line(p(x + r, h)),
        Cubic(p(x + a, h), p(x, h - a), p(x, h - r)),
        Line(p(x, x + r)),
        Cubic(p(x, x + a), p(x + a, x), p(x + r, x)),
        Close,
    ])
}
impl Composer {
    fn chip(&mut self, span: &Span, label: &str, style: &ParagraphStyle) -> Result<Chip> {
        let id = span.attrs.get("style").map_or("", String::as_str);
        let styles = style.chip_styles.as_array().map_or(&[][..], |s| s.as_slice());
        let v = styles.iter().find(|s| s["id"] == id).or_else(|| styles.first()).unwrap_or(&Value::Null);
        let mut inner = style.clone();
        let dpi = style.dpi;
        let size = dim(&v["fontSize"], dpi, style.text.size, style.text.size).max(0.01);
        let length = |key: &str, default: f64| if v.is_null() { 0. } else { dim(&v[key], dpi, size, default).max(0.) };
        let border = length("borderWidth", dpi / 144.);
        let y = length("paddingY", size * 0.1);
        let pad = length("paddingX", size * 0.3);
        let ascent = size * 0.8 + length("paddingTop", y) + border;
        let descent = size * 0.25 + length("paddingBottom", y) + border;
        let field = span.attrs.get("field").filter(|s| !s.trim().is_empty()).map(|s| Arc::from(s.as_str()));
        let mut placed = None;
        let mut actual = 0.;
        let label = label.trim();
        if !label.is_empty() {
            inner.text.size = size;
            inner.text.leading = size;
            inner.align = Alignment::Left;
            inner.writing = WritingMode::Horizontal;
            inner.first_indent = 0.;
            inner.indent = 0.;
            inner.hyphenate = false;
            inner.tighten = None;
            inner.text.italic |= span.marks.italic || v["italic"] == true;
            if span.marks.bold || v["bold"] == true {
                inner.text.weight = inner.text.bold_weight
            }
            if let Some(family) = v["fontFamily"].as_str() {
                inner.text.family = family.into()
            }
            if !v["color"].is_null() {
                let c = Color::read(&v["color"], inner.text.color);
                inner.text.color = c;
                inner.text.bold_color = c;
                inner.text.italic_color = c;
            }
            // Never recurse into another inline object through its label.
            let mut input = crate::markup::inline_affix(label);
            if input.spans.iter().any(|s| matches!(s.role, Inline::Object(..))) {
                input = Text::plain(label, 0)
            }
            let paragraph = self.text(&input, input.units(), &inner, &Measures::uniform(&1.0e8))?;
            if let Some(line) = paragraph.lines.first() {
                actual = line.advance;
                placed = Some(PlacedLine {
                    bounds: Rect::new(0., ascent - line.baseline, actual, line.height),
                    line: line.clone(),
                    role: LineRole::Body,
                });
            }
        }
        let width = (actual + 2. * (pad + border)).max(length("minWidth", 0.));
        let padding = (width - actual) * 0.5 - border;
        if let Some(line) = &mut placed {
            line.bounds.x = padding + border
        }
        let radius = length("borderRadius", 0.3 * size).min((ascent + descent).min(width) * 0.5);
        Ok(Chip {
            outline: rounded(width, ascent + descent, radius, border),
            style: v["id"].as_str().unwrap_or("").into(),
            field,
            attrs: span.attrs.clone(),
            size,
            label: placed,
            width,
            ascent,
            descent,
            left: 0.,
            right: 0.,
            padding,
            border,
            radius,
            background: if v.is_null() || v["backgroundEnabled"] == false {
                Color::CLEAR
            } else {
                Color::read(&v["background"], Color::rgb(232, 238, 247))
            },
            stroke: Color::read(&v["borderColor"], Color::rgb(41, 90, 163)),
            gap: length("gap", 0.25 * size),
        })
    }
    pub(super) fn chips(&mut self, text: &Text, style: &ParagraphStyle) -> Result<Vec<(usize, Arc<Chip>)>> {
        let mut chips = vec![];
        if text.value.contains('\u{e1a0}') {
            // Labels often repeat within exercise sheets. Neighbour-
            // dependent gaps are applied later with Arc::make_mut.
            let mut labels = std::collections::BTreeMap::new();
            for s in text.spans.iter() {
                if let Inline::Object(name, label) = &s.role
                    && name.as_ref() == "chip"
                {
                    let key = (&s.attrs, label.as_ref(), s.marks.bold, s.marks.italic);
                    let value = match labels.entry(key) {
                        std::collections::btree_map::Entry::Vacant(slot) => {
                            slot.insert(Arc::new(self.chip(s, label, style)?))
                        }
                        std::collections::btree_map::Entry::Occupied(slot) => slot.into_mut(),
                    };
                    chips.push((s.range.start, Arc::clone(value)));
                }
            }
        }
        Ok(chips)
    }
}
impl Input {
    pub fn set_chips(&mut self, values: &[(usize, Arc<Chip>)], space: f64) {
        self.chips.clear();
        self.advances.clear();
        if values.is_empty() || self.units.is_empty() {
            return;
        }
        let at = self.map[0] as usize;
        for (src, chip) in values.iter().skip(values.partition_point(|(s, _)| *s < at)) {
            let pos = self.map.partition_point(|&v| (v as usize) < *src);
            if pos >= self.units.len() {
                break;
            }
            if self.map[pos] as usize == *src {
                self.chips.push((pos as u32, chip.clone()))
            }
        }
        for i in 0..self.chips.len() {
            let pos = self.chips[i].0 as usize;
            let gap = self.chips[i].1.gap;
            let short = (gap - space).max(0.);
            let space_at = |j| matches!(self.units.get(j), Some(32 | 160 | 8239));
            if pos > 0 && space_at(pos - 1) && (i == 0 || self.chips[i - 1].0 as usize + 2 != pos) && short > 0. {
                Arc::make_mut(&mut self.chips[i].1).left = short;
            }
            if space_at(pos + 1) {
                if self.chips.get(i + 1).is_some_and(|(p, _)| *p as usize == pos + 2) {
                    let share = (gap.max(self.chips[i + 1].1.gap) - space).max(0.) / 2.;
                    if share > 0. {
                        Arc::make_mut(&mut self.chips[i].1).right = share;
                        Arc::make_mut(&mut self.chips[i + 1].1).left = share;
                    }
                } else if short > 0. {
                    Arc::make_mut(&mut self.chips[i].1).right = short
                }
            }
        }
        self.advances.extend(self.chips.iter().map(|(pos, c)| (*pos, c.advance())));
    }
    pub fn chip(&self, at: usize) -> Option<&Arc<Chip>> {
        self.chips.binary_search_by_key(&(at as u32), |(p, _)| *p).ok().map(|i| &self.chips[i].1)
    }
}
