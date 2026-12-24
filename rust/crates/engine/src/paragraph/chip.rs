//! Atomic inline labels. Only the single replacement character enters
//! paragraph breaking. The label retains real glyphs for every backend.
use super::{Composer, Input, Measures};
use crate::exercises::print::{ROOM, UPRIGHT};
use crate::{
    Alignment, Color, Inline, ParagraphStyle, PlacedLine, Rect, Result, WritingMode,
    markup::{Attributes, Span, Text},
    vdt::LineRole,
};
mod skin;
pub(crate) use skin::{LabelStyle, pick};
use std::sync::Arc;

/// Semantic role of an atomic inline box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InlineBoxKind {
    /// Typeset label or interactive field.
    Label,
    /// Inline color sample.
    Swatch,
}

/// One measured inline box. All dimensions use document pixels. The
/// containing run advances by both margins plus the outer box width.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    /// Kind of content represented by this box.
    pub kind: InlineBoxKind,
    pub(crate) paths: crate::paint::FramePaths,
    // A rule under the box in place of its outline.
    pub(crate) rule: Option<crate::paint::Rule>,
    pub(crate) plain_swatch: bool,
    pub(crate) named_swatch: bool,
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

/// Parse the words of a chip without ever composing another object
/// through its label. Whitespace belongs to the field's source, while
/// its visible words are separated by a single ordinary space.
pub(crate) fn label_text(label: &str) -> Text {
    let words;
    let label = if label.contains("  ") || label.chars().any(|c| c != ' ' && c.is_whitespace()) {
        words = label.split_whitespace().collect::<Vec<_>>().join(" ");
        &words
    } else {
        label.trim()
    };
    let input = crate::markup::inline_affix(label);
    if input.spans.iter().any(|s| matches!(s.role, Inline::Object(..))) { Text::plain(label, 0) } else { input }
}

impl Composer {
    fn chip(&mut self, span: &Span, label: &str, style: &ParagraphStyle) -> Result<Chip> {
        let v = pick(span, style);
        let mut inner = style.clone();
        let LabelStyle { size, border, top, bottom, pad, min_width, radius, gap, background, stroke } =
            LabelStyle::new(v, style);
        let ascent = size * 0.8 + top + border;
        let descent = size * 0.25 + bottom + border;
        let field = span.attrs.get("field").map(|s| s.trim()).filter(|s| !s.is_empty()).map(Arc::from);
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
            inner.fill = None;
            inner.text.italic |= span.marks.italic || v["italic"] == true;
            inner.text.italic &= !span.attrs.contains_key(UPRIGHT);
            if span.marks.bold || v["bold"] == true {
                inner.text.weight = inner.text.bold_weight
            }
            if let Some(family) = v["fontFamily"].as_str() {
                inner.text.set_family(family)
            }
            if !v["color"].is_null() {
                let c = Color::read(&v["color"], inner.text.color);
                inner.text.color = c;
                inner.text.bold_color = c;
                inner.text.italic_color = c;
            }
            let input = label_text(label);
            let paragraph = self
                .setting(&input, input.units(), &inner, &Measures::uniform(&1.0e8), super::Setting::InlineLabel)?
                .ok_or_else(|| crate::Error::Layout("inline label declined".into()))?;
            if let Some(line) = paragraph.lines.first() {
                actual = line.advance;
                placed = Some(PlacedLine::new(
                    Rect::new(0., ascent - line.baseline, actual, line.height),
                    line.clone(),
                    LineRole::Body,
                ));
            }
        }
        let room = span.attrs.get(ROOM).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.);
        let width = (actual.max(room) + 2. * (pad + border)).max(min_width);
        let padding = (width - actual) * 0.5 - border;
        if let Some(line) = &mut placed {
            line.bounds.x = padding + border
        }
        let radius = radius.min((ascent + descent).min(width) * 0.5);
        let bounds = Rect::new(0., 0., width, ascent + descent);
        let rule = v["underline"]
            .as_str()
            .filter(|_| border > 0. && stroke.a != 0)
            .map(|kind| crate::paint::Rule::under(bounds, border, kind));
        let outline = if rule.is_some() { Color::CLEAR } else { stroke };
        Ok(Chip {
            kind: InlineBoxKind::Label,
            plain_swatch: false,
            named_swatch: false,
            paths: crate::paint::FramePaths::new(bounds, radius, border, background, outline),
            rule,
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
            background,
            stroke,
            gap,
        })
    }
    /// Advance of words in a chip style, without its padding. Every em
    /// space at their end counts as one em.
    pub(crate) fn label_width(&mut self, label: &str, id: &str, style: &ParagraphStyle) -> Result<f64> {
        let words = label.trim_end_matches('\u{2003}');
        let spaces = label[words.len()..].chars().count() as f64;
        let span = Span {
            range: 0..1,
            marks: Default::default(),
            role: Inline::Object("chip".into(), words.into()),
            attrs: Attributes::from([("style".to_owned(), id.to_owned())]),
            replacement: None,
        };
        let chip = self.chip(&span, words, style)?;
        Ok(chip.label.map_or(0., |l| l.line.advance) + spaces * chip.size)
    }
    pub(super) fn chips(&mut self, text: &Text, style: &ParagraphStyle) -> Result<Vec<(usize, Arc<Chip>)>> {
        let mut chips = vec![];
        if text.value.contains(['\u{e1a0}', '\u{2064}']) {
            // Labels often repeat within exercise sheets. Neighbour-
            // dependent gaps are applied later with Arc::make_mut.
            let mut labels = std::collections::BTreeMap::new();
            for s in text.spans.iter() {
                if let Inline::Object(name, label) = &s.role
                    && matches!(name.as_ref(), "chip" | "swatch")
                {
                    let key = (name.as_ref(), &s.attrs, label.as_ref(), s.marks.bold, s.marks.italic);
                    let value = match labels.entry(key) {
                        std::collections::btree_map::Entry::Vacant(slot) => {
                            slot.insert(Arc::new(if name.as_ref() == "swatch" {
                                super::swatch::sample(s, style)
                            } else {
                                self.chip(s, label, style)?
                            }))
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
        if values.is_empty() || self.units.is_empty() {
            return;
        }
        let at = self.map[0] as usize;
        for (src, chip) in values.iter().skip(values.partition_point(|(s, _)| *s < at)) {
            let pos = self.unit(*src);
            if pos >= self.units.len() {
                break;
            }
            if self.map[pos] as usize == *src {
                self.chips.push((pos as u32, chip.clone()))
            }
        }
        for i in 0..self.chips.len() {
            let pos = self.chips[i].0 as usize;
            if self.chips[i].1.kind == InlineBoxKind::Swatch {
                continue;
            }
            let gap = self.chips[i].1.gap;
            let short = (gap - space).max(0.);
            let space_at = |j| matches!(self.units.get(j), Some(32 | 160 | 8239));
            if pos > 0
                && space_at(pos - 1)
                && (i == 0
                    || self.chips[i - 1].0 as usize + 2 != pos
                    || self.chips[i - 1].1.kind != InlineBoxKind::Label)
                && short > 0.
            {
                Arc::make_mut(&mut self.chips[i].1).left = short;
            }
            if space_at(pos + 1) {
                if self.chips.get(i + 1).is_some_and(|(p, c)| *p as usize == pos + 2 && c.kind == InlineBoxKind::Label)
                {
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
    /// Starts of the chips which hold words.
    pub fn labels(&self) -> Vec<u32> {
        self.chips.iter().filter(|(_, c)| c.kind == InlineBoxKind::Label).map(|(at, _)| *at).collect()
    }
    /// The parts of a chip's advance that a line edge takes away.
    pub fn margins(&self, at: usize) -> Option<(f64, f64)> {
        self.chip(at).filter(|c| c.kind == InlineBoxKind::Label).map(|c| (c.left, c.right))
    }
    pub fn chip(&self, at: usize) -> Option<&Arc<Chip>> {
        self.chips.binary_search_by_key(&(at as u32), |(p, _)| *p).ok().map(|i| &self.chips[i].1)
    }
}
