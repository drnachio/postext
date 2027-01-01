//! Atomic inline labels. Only the single replacement character enters
//! paragraph breaking. The label retains real glyphs for every backend.
use super::{Composer, Input, Measures};
use crate::exercises::print::{READINGS, ROOM, UPRIGHT};
use crate::{
    Alignment, Color, Inline, ParagraphStyle, PlacedLine, Rect, Result, WritingMode,
    markup::{Attributes, Span, Text},
    vdt::LineRole,
};
mod skin;
pub(super) mod upright;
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
    /// Picture, glyph or line sample with an alternative text.
    Symbol,
}

/// One measured inline box. All dimensions use document pixels. The
/// containing run advances by both margins plus the outer box width.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    /// Kind of content represented by this box.
    pub kind: InlineBoxKind,
    pub(crate) paths: crate::paint::FramePaths,
    // The colour that the style gives to the words.
    pub(crate) ink: Option<Color>,
    // The readings of an answer, which stand outside its box.
    pub(crate) readings: Vec<PlacedLine>,
    // A rule under the box in place of its outline.
    pub(crate) rule: Option<crate::paint::Rule>,
    pub(crate) plain_swatch: bool,
    pub(crate) named_swatch: bool,
    /// Picture of a symbol, relative to the upper left of the box.
    pub picture: Option<Arc<crate::vdt::Image>>,
    pub(crate) alt: Option<Arc<str>>,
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
/// The central line of a letter over its baseline, in ems.
const CENTRAL: f64 = crate::FontFace::DEFAULT_CENTRAL_BASELINE;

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
    /// The words that take the space between scripts at the edges of the
    /// box, with those that a blank hides.
    pub(super) fn words(&self) -> Option<&str> {
        let hidden = || self.attrs.get(crate::exercises::print::EDGES).map(String::as_str);
        Some(self.text()).filter(|s| !s.is_empty()).or_else(hidden).filter(|_| self.alt.is_none())
    }
    /// The readings that stand outside the box, over or under it.
    pub fn readings(&self) -> &[PlacedLine] {
        &self.readings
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

/// Whether the first letter of a text runs from right to left.
fn leftward(text: &str) -> bool {
    let class = |c| postext_bidi::class_code(u32::from(c));
    let [left, right, arabic] = ['a', '\u{5d0}', '\u{627}'].map(class);
    let strong = text.chars().map(class).find(|c| [left, right, arabic].contains(c));
    strong.is_some_and(|c| c != left)
}

/// Look of a label, resolved from a chip style or by the engine.
pub(super) struct Label<'a> {
    pub id: &'a str,
    pub size: f64,
    pub border: f64,
    pub top: f64,
    pub bottom: f64,
    pub pad: f64,
    pub min_width: f64,
    pub radius: f64,
    pub gap: f64,
    pub background: Color,
    pub stroke: Color,
    pub family: Option<&'a str>,
    /// Unset for the weight of the text.
    pub weight: Option<u16>,
    pub italic: bool,
    pub color: Option<Color>,
    pub underline: Option<&'a str>,
    pub pen: Option<super::pen::Penned>,
}

/// A line of a label with its baseline `ascent` under the top of its box.
pub(super) fn seated(line: Arc<super::Line>, x: f64, ascent: f64) -> PlacedLine {
    PlacedLine::new(Rect::new(x, ascent - line.baseline, line.advance, line.height), line, LineRole::Body)
}

impl Composer {
    fn chip(&mut self, span: &Span, label: &str, style: &ParagraphStyle) -> Result<Chip> {
        let v = pick(span, style);
        let LabelStyle { size, border, top, bottom, pad, min_width, radius, gap, background, stroke } =
            LabelStyle::new(v, style);
        let look = Label {
            id: v["id"].as_str().unwrap_or(""),
            size,
            border,
            top,
            bottom,
            pad,
            min_width,
            radius,
            gap,
            background,
            stroke,
            family: v["fontFamily"].as_str(),
            weight: (span.marks.bold || v["bold"] == true).then_some(style.text.bold_weight),
            italic: v["italic"] == true,
            color: (!v["color"].is_null()).then(|| Color::read(&v["color"], style.text.color)),
            underline: v["underline"].as_str(),
            pen: v["dotted"]
                .is_object()
                .then(|| super::pen::Penned::read(v, style.dpi, size, style.text.color, false))
                .flatten(),
        };
        self.boxed(span, label, style, look)
    }

    /// Set words on one line, whatever the paragraph around them does.
    pub(super) fn label_line(&mut self, text: &Text, style: &mut ParagraphStyle) -> Result<Option<Arc<super::Line>>> {
        style.align = Alignment::Left;
        style.writing = WritingMode::Horizontal;
        style.first_indent = 0.;
        style.indent = 0.;
        style.hyphenate = false;
        style.tighten = None;
        style.fill = None;
        let set = self.setting(text, text.units(), style, &Measures::uniform(&1.0e8), super::Setting::InlineLabel)?;
        let set = set.ok_or_else(|| crate::Error::Layout("inline label declined".into()))?;
        Ok(set.lines.first().cloned())
    }

    pub(super) fn boxed(&mut self, span: &Span, label: &str, style: &ParagraphStyle, look: Label<'_>) -> Result<Chip> {
        self.boxed_text(span, &label_text(label.trim()), style, look)
    }

    pub(super) fn boxed_text(
        &mut self,
        span: &Span,
        input: &Text,
        style: &ParagraphStyle,
        look: Label<'_>,
    ) -> Result<Chip> {
        let mut inner = style.clone();
        let Label { size, border, top, bottom, pad, min_width, radius, gap, background, stroke, .. } = look;
        let ascent = size * 0.8 + top + border;
        let descent = size * 0.25 + bottom + border;
        let field = span.attrs.get("field").map(|s| s.trim()).filter(|s| !s.is_empty()).map(Arc::from);
        let mut placed = None;
        let mut actual = 0.;
        if !input.value.is_empty() {
            inner.text.size = size;
            inner.text.leading = size;
            inner.text.italic |= span.marks.italic || look.italic;
            inner.text.italic &= !span.attrs.contains_key(UPRIGHT);
            if let Some(weight) = look.weight {
                inner.text.weight = weight
            }
            if let Some(family) = look.family {
                inner.text.set_family(family)
            }
            if let Some(c) = look.color {
                inner.text.color = c;
                inner.text.bold_color = c;
                inner.text.italic_color = c;
            }
            // A label reads in the direction of its first letter, whatever the
            // text around it does.
            inner.rtl = leftward(&input.value);
            inner.arabic_numbers = false;
            // Digits alone in a label have no script to follow.
            inner.fallback_script = None;
            if let Some(mut line) = self.label_line(input, &mut inner)? {
                if let Some(pen) = look.pen.filter(|_| field.is_none()) {
                    pen.set(&mut line);
                }
                if style.writing.vertical() {
                    upright::stand(&mut line, super::cjk::region(style));
                }
                actual = line.advance;
                placed = Some(seated(line, 0., ascent));
            }
        }
        let room = span.attrs.get(ROOM).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.);
        let (mut readings, words) = match span.attrs.get(READINGS).and_then(|v| serde_json::from_str(v).ok()) {
            Some(value) => self.readings(&value, style, &look)?,
            None => (vec![], 0.),
        };
        let row = readings.first().zip(readings.last()).map_or(0., |(a, b)| b.0.bounds.right() - a.0.bounds.x);
        let width = (actual.max(room).max(row) + 2. * (pad + border)).max(min_width);
        let padding = (width - actual) * 0.5 - border;
        if let Some(line) = &mut placed {
            line.bounds.x = padding + border
        }
        for (reading, under) in &mut readings {
            let axis = if *under { descent + size * 0.31 } else { -(ascent + size * 0.31) };
            let y = ascent + axis + CENTRAL * size * 0.5;
            reading.bounds.x += (width - words) * 0.5;
            reading.bounds.y = y - reading.line.baseline;
        }
        let radius = radius.min((ascent + descent).min(width) * 0.5);
        let bounds = Rect::new(0., 0., width, ascent + descent);
        let rule = look
            .underline
            .filter(|_| border > 0. && stroke.a != 0)
            .map(|kind| crate::paint::Rule::under(bounds, border, kind));
        let outline = if rule.is_some() { Color::CLEAR } else { stroke };
        Ok(Chip {
            kind: InlineBoxKind::Label,
            plain_swatch: false,
            named_swatch: false,
            picture: None,
            alt: None,
            ink: look.color,
            readings: readings.into_iter().map(|r| r.0).collect(),
            paths: crate::paint::FramePaths::new(bounds, radius, border, background, outline),
            rule,
            style: look.id.into(),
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

    /// The readings of an answer from the start of its words, with the width
    /// of those. Readings that would touch stand a quarter of their
    /// size apart, as one row over the words.
    fn readings(
        &mut self,
        value: &serde_json::Value,
        style: &ParagraphStyle,
        look: &Label<'_>,
    ) -> Result<(Vec<(PlacedLine, bool)>, f64)> {
        let words = value[0].as_f64().unwrap_or_default();
        let mut inner = style.clone();
        inner.text.size = look.size * 0.5;
        inner.text.leading = inner.text.size;
        if let Some(family) = look.family {
            inner.text.set_family(family)
        }
        if let Some(color) = look.color {
            inner.text.color = color;
        }
        let mut out: Vec<(PlacedLine, bool)> = vec![];
        let apart = look.size * 0.125;
        let mut moved = false;
        for reading in value[1].as_array().into_iter().flatten() {
            let text = Text::plain(reading[2].as_str().unwrap_or_default(), 0);
            let Some(line) = self.label_line(&text, &mut inner)? else { continue };
            let base = |n: usize| reading[n].as_f64().unwrap_or_default();
            let mut x = base(0) + (base(1) - line.advance) * 0.5;
            if let Some((before, _)) = out.last().filter(|b| b.0.bounds.right() + apart > x) {
                x = before.bounds.right() + apart;
                moved = true;
            }
            out.push((seated(line, x, 0.), reading[3] == true));
        }
        if let Some((first, last)) = out.first().zip(out.last()).filter(|_| moved) {
            let (start, end) = (first.0.bounds.x, last.0.bounds.right());
            let shift = (words - (end - start)) * 0.5 - start;
            out.iter_mut().for_each(|r| r.0.bounds.x += shift);
        }
        Ok((out, words))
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
    pub(super) fn chips(
        &mut self,
        text: &Text,
        style: &ParagraphStyle,
        objects: super::Objects<'_>,
    ) -> Result<Vec<(usize, Arc<Chip>)>> {
        let mut chips = vec![];
        if text.value.contains(['\u{e1a0}', '\u{2064}']) {
            // Labels often repeat within exercise sheets. Neighbour-
            // dependent gaps are applied later with Arc::make_mut.
            let mut labels = std::collections::BTreeMap::new();
            for s in text.spans.iter() {
                if let Inline::Object(name, label) = &s.role
                    && matches!(name.as_ref(), "chip" | "swatch" | "icon" | "conum")
                {
                    let key = (name.as_ref(), &s.attrs, label.as_ref(), s.marks.bold, s.marks.italic);
                    let value = match labels.entry(key) {
                        std::collections::btree_map::Entry::Vacant(slot) => {
                            slot.insert(Arc::new(match name.as_ref() {
                                "swatch" => super::swatch::sample(s, style),
                                "icon" => self.symbol(s, label, style)?,
                                "conum" => self.callout_number(s, label, style)?,
                                _ => match objects.get(s) {
                                    Some(part) => self.resolved_chip(s, &part["chip"], style)?,
                                    None => self.chip(s, label, style)?,
                                },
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
            if self.chips[i].1.kind != InlineBoxKind::Label {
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
