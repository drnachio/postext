//! What stands beside the letters of a line or folds them: brackets that the
//! layout adds, notes in two rows, kanbun marks and note calls over a word.
use super::{Record, Sheet, block::face, hex, segment, styled};
use crate::tree::value::{Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    FontFace, GlyphRun, Inline, Line, ParagraphStyle,
    markup::{Span, Text},
    paragraph::{Added, Kunten, added, ruby_style, written_kunten},
    style::annotations::FOLD,
    vdt::PlacedLine,
};
use std::ops::Range;

/// The annotations of one line. Places are units of the text of the line.
pub(super) struct Marks<'a> {
    line: &'a Line,
    text: Option<&'a Text>,
    brackets: Vec<Added>,
    /// The characters with kanbun marks.
    kunten: Vec<(Range<usize>, &'a Kunten)>,
    folds: bool,
}

/// True for a run that only moves the pen.
fn moves(run: &GlyphRun) -> bool {
    run.text.is_empty() && !run.space && run.chip.is_none() && run.equation.is_none() && !run.leader
}

/// The baseline of a text of size `own` whose middle is `away` from the
/// middle of a text of size `em`, from the baseline of the latter.
fn beside(em: f64, own: f64, away: f64) -> f64 {
    FontFace::DEFAULT_CENTRAL_BASELINE * (own - em) + away
}

impl<'a> Marks<'a> {
    pub fn of(line: &'a Line, text: Option<&'a Text>, style: &ParagraphStyle) -> Self {
        let brackets = text.map_or(vec![], |t| added(t, style, line));
        let mut out = Self { line, text, brackets, kunten: vec![], folds: false };
        let Some(text) = text.filter(|_| line.cells) else { return out };
        let near = text.spans[text.spans.partition_point(|s| s.range.end <= line.plain.start)..].iter();
        let mut near = near.take_while(|s| s.range.start < line.plain.end);
        out.folds = near.any(|s| style.fold(s).is_some());
        for mark in line.kunten() {
            let own = |g: &&crate::Glyph| (g.pen - mark.marks.start).abs() < 1e-6 && g.cluster_end > g.cluster;
            let Some(glyph) = line.glyphs.iter().find(own) else { continue };
            let start = glyph.cluster as usize;
            let stop = start + mark.marks.base.end.saturating_sub(out.plain(start));
            out.kunten.push((start..stop.max(glyph.cluster_end as usize), mark));
        }
        out
    }

    /// The place in the text of the paragraph of a unit of the line.
    pub fn plain(&self, at: usize) -> usize {
        let before = self.brackets.iter().take_while(|b| b.units.start < at);
        self.line.plain.start + at - before.map(|b| at.min(b.units.end) - b.units.start).sum::<usize>()
    }

    /// Whether the layout added what stands at a unit of the line.
    pub fn adds(&self, at: usize) -> bool {
        self.brackets.iter().any(|b| b.units.contains(&at))
    }

    /// The words of a run from `at` on, cut round the characters with marks.
    pub fn cut<'w>(&self, words: &'w str, at: usize) -> Vec<&'w str> {
        let (mut out, mut from, mut unit) = (vec![], 0, at);
        if !self.kunten.is_empty() {
            for (i, c) in words.char_indices() {
                if i > from && self.kunten.iter().any(|(r, _)| r.start == unit || r.end == unit) {
                    out.push(&words[from..i]);
                    from = i;
                }
                unit += c.len_utf16();
            }
        }
        out.push(&words[from..]);
        out
    }

    /// The kanbun marks of the character that starts at a unit of the line.
    pub fn kunten(&self, sheet: Sheet<'_>, at: usize, style: &ParagraphStyle) -> Option<Value> {
        let (_, mark) = self.kunten.iter().find(|(r, _)| r.start == at)?;
        let own = ruby_style(style, "kunten").ok()?.text;
        let (kaeri, okuri) = written_kunten(&self.text?.spans.get(mark.marks.span as usize)?.attrs);
        let last = mark.marks.runs.len().wrapping_sub(1);
        let runs = mark.marks.runs.iter().enumerate().map(|(i, r)| {
            let set = r.line.runs.first().map(|g| face(sheet.book, g));
            let role = if i == last && !okuri.is_empty() { "okuri" } else { "kaeri" };
            json!({"text":r.line.text.as_ref(),"dx":r.dx,"dy":r.dy,"fontString":set,"role":role})
        });
        let mut out = Record::default();
        out.some("kaeri", (!kaeri.is_empty()).then_some(kaeri)).some("okuri", (!okuri.is_empty()).then_some(okuri));
        out.set("fontString", styled(sheet.book, &own, own.weight, own.italic, own.size));
        out.some("color", (own.color != style.text.color).then(|| hex(own.color)));
        out.set("runs", runs.collect::<Vec<_>>());
        if let Some(rule) = &mark.rule {
            let dy = -FontFace::DEFAULT_CENTRAL_BASELINE * style.text.size;
            let dx = rule.start - mark.marks.start;
            out.set("tate", json!({"dx":dx,"dy":dy,"length":rule.length,"thickness":rule.thickness}));
        }
        Some(out.into())
    }

    fn span(&self, run: &GlyphRun) -> Option<&'a Span> {
        self.text?.spans.get(run.span? as usize)
    }

    /// The folded note that a run belongs to.
    fn note(&self, run: &GlyphRun) -> Option<&'a str> {
        let own = |s: &'a Span| s.attrs.get(FOLD).map(String::as_str);
        if run.span.is_none() && !run.text.is_empty() && !self.brackets.is_empty() {
            let at = self.line.text[..run.text.start].utf16_len();
            let bracket = self.brackets.iter().find(|b| b.row && b.units.contains(&at))?;
            return own(self.text?.spans.iter().find(|s| s.range.contains(&bracket.inside))?);
        }
        own(self.span(run)?)
    }

    /// Whether a run is in one of the two rows of a note.
    pub fn folded(&self, run: &GlyphRun) -> bool {
        self.folds && self.note(run).is_some()
    }

    /// The runs of the part of a note that starts with the first of these.
    pub fn stretch(&self, runs: &[&GlyphRun]) -> Option<usize> {
        if !self.folds {
            return None;
        }
        let id = self.note(runs[0])?;
        let within = |run: &GlyphRun| self.note(run) == Some(id);
        let mut end = 1;
        while let Some(run) = runs.get(end) {
            // The pen returns between the two rows.
            let between = moves(run) && run.advance < 0. && runs.get(end + 1).is_some_and(|r| within(r));
            if !within(run) && !between {
                break;
            }
            end += 1;
        }
        // The rest of the wider row.
        let fills = runs.get(end).is_some_and(|r| moves(r) && r.advance > 0.);
        Some(end + usize::from(fills))
    }

    /// The part of a note on this line, in two rows.
    pub fn fold(&self, sheet: Sheet<'_>, runs: &[&GlyphRun], style: &ParagraphStyle) -> Record {
        let base = &style.text;
        let span = self.span(runs[0]);
        let own = span.and_then(|s| style.fold(s)).or_else(|| style.annotations.as_deref().map(|a| &a.fold));
        let size = own.and_then(|n| n.size).map_or(base.size, |s| s.pixels(base.size));
        let turn = runs.iter().position(|r| moves(r) && r.advance < 0.).unwrap_or(runs.len());
        let (upper, lower) = (beside(base.size, size, -size / 2.), beside(base.size, size, size / 2.));
        let note = span
            .and_then(|s| s.attrs.get(crate::style::annotations::READING_FONT))
            .cloned()
            .unwrap_or_else(|| styled(sheet.book, base, base.weight, base.italic, size));
        let mut set: Vec<Record> = vec![];
        let mut row = |runs: &[&GlyphRun], dy: f64| {
            let (mut text, mut last) = (String::new(), None);
            for run in runs.iter().filter(|r| !r.text.is_empty()) {
                let words = &self.line.text[run.text.clone()];
                // An object has the face of the text that names it.
                let object = run.chip.is_some() || run.equation.is_some();
                let face = if object { note.clone() } else { face(sheet.book, run) };
                match set.last_mut().filter(|_| last.as_ref() == Some(&face)) {
                    Some(same) => {
                        let joined = format!("{}{words}", same.0["text"].as_str().unwrap_or_default());
                        same.set("text", joined);
                    }
                    None => {
                        let mut part = Record::default();
                        part.set("text", words).set("dx", run.start - self.start(runs)).set("dy", dy);
                        part.set("fontString", face.as_str());
                        set.push(part);
                    }
                }
                last = Some(face);
                text += words;
            }
            text
        };
        let (first, second) = (row(&runs[..turn], upper), row(&runs[turn..], lower));
        let mut rows = Record::default();
        rows.set("upper", first.as_str()).set("lower", second.as_str());
        rows.set("fontString", note);
        rows.set("upperDy", upper).set("lowerDy", lower);
        rows.some("color", own.and_then(|n| n.color).map(hex));
        rows.set("runs", set.into_iter().map(Value::from).collect::<Vec<_>>());
        let mut out = Record::default();
        out.set("kind", "text").set("text", first + &second);
        out.set("width", runs.iter().map(|r| r.advance).sum::<f64>()).set("warichu", rows);
        if let Some(text) = self.text {
            let unit = |byte: usize| self.plain(self.line.text[..byte].utf16_len());
            let range = unit(runs[0].text.start)..unit(runs[runs.len() - 1].text.end);
            segment::passages(&mut out, text, (range.clone(), range.end), true, style);
            // The style of its letters is told by their faces.
            out.0.shift_remove("charStyle");
        }
        out.some("href", self.text.and_then(|t| runs.iter().find_map(|r| r.hyperlink(t))));
        out
    }

    /// Where the letters of these runs start.
    fn start(&self, runs: &[&GlyphRun]) -> f64 {
        runs.iter().find(|r| !r.text.is_empty()).map_or(0., |r| r.start)
    }

    /// A note call over the end of the words before it, and its runs. It
    /// takes no room in the line.
    pub fn call(
        &self,
        sheet: Sheet<'_>,
        placed: &PlacedLine,
        runs: &[&GlyphRun],
        style: &ParagraphStyle,
    ) -> Option<(Record, usize)> {
        let first = *runs.get(1).filter(|_| moves(runs[0]) && runs[0].advance < 0.)?;
        self.span(first).filter(|s| matches!(s.role, Inline::Footnote(_)) && style.call_position(s).0)?;
        let own = runs[1..].iter().take_while(|r| r.span == first.span && !r.text.is_empty());
        let mut end = 1 + own.count();
        let text: String = runs[1..end].iter().map(|r| &self.line.text[r.text.clone()]).collect();
        end += usize::from(runs.get(end).is_some_and(|r| moves(r) && r.advance > 0.));
        let mut out = Record::default();
        out.set("kind", "text").set("text", text.as_str());
        let width: f64 = runs[..end].iter().map(|r| r.advance).sum();
        out.set("width", if width.abs() < 1e-6 { 0. } else { width });
        out.0.extend(segment::look(sheet, placed, first, self.text, style).0);
        for key in ["script", "baselineShift"] {
            out.0.shift_remove(key);
        }
        let own = face(sheet.book, first);
        let dy = beside(style.text.size, first.size, -(style.text.size + first.size) / 2.);
        let run = json!({"text":text,"dx":runs[0].advance,"dy":dy,"fontString":&own});
        out.set("fontString", own).set("sideMarker", json!({"runs":[run]}));
        Some((out, end))
    }
}
