//! Kanbun marks: the return marks and the inflection of a character, and
//! the rule that joins it to the next one. They are shaped like readings
//! and painted in the layer of the readings.
use super::super::{Composer, EmphasisRule, Input, Line, ink::Context};
use super::labels::{Form, Labels};
use super::prepare::{CENTRAL, annotation_style};
use super::{Reading, ReadingRun, RubyPosition};
use crate::{
    Color, Error, ParagraphStyle, Result,
    markup::{Attributes, Text},
    style::annotations::{KAERI, KUNTEN, OKURI, TATE},
};
use postext_measure::cjk::kunten::{Kunten as Measured, Placed};
use std::ops::Range;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// The marks of one character on a composed line.
#[derive(Clone, Debug, PartialEq)]
pub struct Kunten {
    /// Return marks (返り点) and inflection (送り仮名) as positioned text.
    pub marks: Reading,
    /// The rule (竪点) to the next character.
    pub rule: Option<EmphasisRule>,
}

/// Shaped marks of a passage of the text.
pub(in crate::paragraph) struct Marks {
    span: usize,
    base: Range<usize>,
    source: Range<usize>,
    kaeri: Vec<Arc<Line>>,
    okuri: Option<Arc<Line>>,
    tate: bool,
    size: f64,
    color: Color,
    language: Arc<str>,
}

/// A code point of the Kanbun block stands for an ordinary character.
fn ordinary(c: char) -> char {
    let index = (c as usize).wrapping_sub(0x3191);
    "レ一二三四上中下甲乙丙丁天地人".chars().nth(index).unwrap_or(c)
}

/// An inflection may be written between parentheses.
fn bare(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix(['(', '（']).and_then(|t| t.strip_suffix([')', '）'])).unwrap_or(text)
}

/// The return marks and the inflection of a character as they are set.
pub(crate) fn written(attrs: &Attributes) -> (String, &str) {
    let attr = |key: &str| attrs.get(key).map_or("", |v| v.trim());
    (attr(KAERI).chars().map(ordinary).collect(), bare(attr(OKURI)))
}

pub(in crate::paragraph) fn prepare(c: &mut Composer, text: &Text, style: &ParagraphStyle) -> Result<Vec<Marks>> {
    let mut out: Vec<Marks> = vec![];
    if text.spans.iter().all(|s| s.attrs.is_empty() || !s.attrs.contains_key(KUNTEN)) {
        return Ok(out);
    }
    let mut labels = Labels::take(c, annotation_style(style, "kunten")?);
    let mut id = None;
    for (index, s) in text.spans.iter().enumerate() {
        let own = s.attrs.get(KUNTEN);
        let same = own.is_some() && own == id;
        id = own;
        if own.is_none() {
            continue;
        }
        let source = text.original_range(s.range.clone()).ok_or(Error::InvalidPosition)?;
        if let Some(last) = out.last_mut().filter(|_| same) {
            (last.span, last.base.end, last.source.end) = (index, s.range.end, source.end);
            continue;
        }
        let (kaeri, okuri) = written(&s.attrs);
        out.push(Marks {
            span: index,
            base: s.range.clone(),
            source,
            kaeri: kaeri.graphemes(true).map(|g| labels.mark(c, g, Form::Normal)).collect::<Result<_>>()?,
            okuri: (!okuri.is_empty()).then(|| labels.mark(c, okuri, Form::Normal)).transpose()?,
            tate: s.attrs.get(TATE).is_some_and(|v| v != "false" && v != "no"),
            size: labels.style.text.size,
            color: labels.style.text.color,
            language: labels.style.text.language.clone(),
        });
    }
    out.retain(|m| !m.kaeri.is_empty() || m.okuri.is_some() || m.tate);
    Ok(out)
}

fn inline(style: &ParagraphStyle) -> bool {
    style.cjk["kunten"]["placement"] != "interlinear"
}

impl Marks {
    pub fn measured(marks: &[Self], input: &Input, style: &ParagraphStyle) -> Vec<Measured> {
        let place = |at: usize| input.unit(at) as u32;
        let end = |at: usize| input.map.partition_point(|&v| (v as usize) < at).min(input.units.len()) as u32;
        let own = marks.iter().map(|m| Measured {
            start: place(m.base.start),
            end: end(m.base.end),
            em: style.text.size,
            size: m.size,
            kaeri: (!m.kaeri.is_empty()).then(|| m.kaeri.iter().map(|g| g.advance).sum()),
            okuri: m.okuri.as_ref().map(|g| g.advance),
            tate: m.tate,
            inline: inline(style),
        });
        own.filter(|m| m.start < m.end).collect()
    }

    fn positioned(&self, line: &Line, start: f64, p: &Placed, style: &ParagraphStyle) -> Kunten {
        let (em, rt) = (style.text.size, self.size);
        let axis = -CENTRAL * em;
        let inline = inline(style);
        let across = |axis: f64| axis + CENTRAL * rt;
        let mut runs = vec![];
        let mut at = p.kaeri;
        let dy = across(axis + em / 2. + if inline { -rt / 2. } else { rt / 2. });
        for g in &self.kaeri {
            runs.push(ReadingRun::place(line, g, start, (at, dy), rt, false));
            at += g.advance;
        }
        if let Some(g) = &self.okuri {
            runs.push(ReadingRun::place(line, g, start, (p.okuri, across(axis - (em + rt) / 2.)), rt, false));
        }
        let text: String = self.kaeri.iter().chain(&self.okuri).map(|g| &*g.text).collect();
        let vertical = line.writing.vertical();
        let rule = self.tate.then(|| EmphasisRule {
            start: start + p.tate.0,
            length: p.tate.1,
            // The middle of a vertical line is its own origin.
            offset: if vertical { 0. } else { axis },
            thickness: (0.06 * em).max(0.5),
            color: self.color,
        });
        Kunten {
            marks: Reading {
                text: text.into(),
                span: self.span as u32,
                base: self.base.clone(),
                source: self.source.clone(),
                id: 0,
                group: true,
                jukugo: false,
                japanese: false,
                position: RubyPosition::Over,
                language: self.language.clone(),
                start,
                base_width: 0.,
                exchange_base_width: 0.,
                width: 0.,
                reading_width: 0.,
                inset: 0.,
                tracking: 0.,
                runs: runs.into(),
            },
            rule,
        }
    }
}

/// Puts the marks of the characters on a line in its annotation layer.
pub(in crate::paragraph) fn attach(line: &mut Arc<Line>, ctx: &Context<'_>, marks: &[Marks], placed: &[Placed]) {
    if marks.is_empty() {
        return;
    }
    let mut out = vec![];
    for p in placed {
        let at = ctx.input.map[p.start as usize] as usize;
        if !line.plain.contains(&at) {
            continue;
        }
        let mark = marks.get(marks.partition_point(|m| m.base.end <= at));
        let Some(mark) = mark.filter(|m| m.base.contains(&at)) else { continue };
        let Some(source) = ctx.text.original(at) else { continue };
        let Some(glyph) = line.glyphs.iter().find(|g| g.source().contains(&source)) else { continue };
        out.push(mark.positioned(line, glyph.pen, p, ctx.style));
    }
    if !out.is_empty() {
        Arc::make_mut(line).kunten = Some(Arc::new(out));
    }
}

impl Line {
    /// Everything set in the annotation layer, readings before kanbun marks.
    pub fn annotations(&self) -> impl Iterator<Item = &Reading> + '_ {
        self.readings().iter().chain(self.kunten().iter().map(|k| &k.marks))
    }

    /// Kanbun marks in logical order.
    pub fn kunten(&self) -> &[Kunten] {
        self.kunten.as_ref().map_or(&[], |k| k.as_slice())
    }
}

#[test]
fn marks_read_as_their_ordinary_characters() {
    assert_eq!("㆑㆒㆟下".chars().map(ordinary).collect::<String>(), "レ一人下");
    assert_eq!([bare(" （ヲ） "), bare("(ニ)"), bare("ハ")], ["ヲ", "ニ", "ハ"]);
}
