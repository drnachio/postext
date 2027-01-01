//! The pieces of a line.
use super::{
    Record, Sheet,
    annotation::Marks,
    block::{face, faced},
    cell, chip, hex,
    joined::{Word, resumed},
    math,
};
use crate::paragraph::{Cell, Chip, chip::label_text, decor::marked_by_style, joins};
use crate::tree::value::{Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    GlyphRun, Inline, Line, ParagraphStyle, Snapshot, TabAlign, TabLeaderKind,
    exercises::print::SLOT,
    markup::{Span, Text},
    style::annotations::{MARK, MARK_STYLE},
    vdt::{Fragment, GeneratedKind, LineRole, PlacedLine, ReferenceKind},
};
use postext_measure::cjk::classes::is_cjk_code_point;
use std::ops::Range;

/// The width of each space before the line is justified, by the run of its
/// face. The room that the line gives or takes is shared by all of them.
struct Spaces {
    slack: f64,
    ratio: f64,
    /// Own widths, in a line whose spaces are not all of one type.
    own: Vec<(usize, f64)>,
    /// The room after the head of an entry of the glossary.
    label: Option<f64>,
}

impl Spaces {
    fn of(
        book: &Snapshot,
        line: &Line,
        text: Option<&Text>,
        style: &ParagraphStyle,
        (row, entry): (bool, bool),
        marks: &Marks<'_>,
    ) -> Self {
        let mut out = Self { slack: 0., ratio: 1., own: vec![], label: None };
        let tracked = line.space_ratio.filter(|_| line.tracking != 0.);
        if let Some(ratio) = tracked {
            out.ratio = ratio;
        } else if line.space_ratio.is_none() && line.advance >= line.natural - 1e-6 {
            return out;
        }
        // The room after the head of an entry is justified as one more space.
        if row
            && let Some(ratio) = line.space_ratio.filter(|r| *r > 0.)
            && line.text.matches(LABEL_SPACE).count() == 1
            && tracked.is_none()
        {
            let room = |c: char| line.runs.iter().map(|r| painted(line, r, c)).sum::<f64>();
            let (label, spaces) = (room('\u{2002}'), room(' '));
            out.ratio = ratio;
            out.label = Some(label + spaces - spaces / ratio + line.natural - line.advance);
            return out;
        }
        let spaced: Vec<_> = line
            .runs
            .iter()
            .filter(|r| !marks.folded(r) && !r.cell.has(Cell::GAP) && line.code_index(r).is_none())
            // A blank in the base of a reading is one of its letters.
            .filter(|r| line.reading_index(r).is_none())
            .map(|r| (r, free(line, r, text, entry, marks)))
            .filter(|(_, n)| *n > 0)
            .collect();
        let count: usize = spaced.iter().map(|(_, n)| n).sum();
        if count == 0 {
            return out;
        }
        // The letters of a tracked line are given a part of the room.
        if tracked.is_none() {
            // A mark that hangs stands past the end of the line.
            let hangs = line.runs.iter().filter(|r| r.cell.has(Cell::HANGS)).map(|r| r.advance).sum::<f64>();
            out.slack = (line.natural + hangs - line.advance) / count as f64;
        }
        let span = |r: &GlyphRun| text?.spans.get(r.span? as usize);
        // The weight and the slant of the words of the same span.
        let look = |r: &GlyphRun| {
            let of = |w: &&GlyphRun| w.span == r.span && !w.space && !w.script_size;
            let marks = span(r).map(|s| (s.marks.bold, s.marks.italic)).unwrap_or_default();
            let word = line.runs.iter().find(of);
            let word = word.map(|w| (w.weight == style.text.bold_weight && w.weight != style.text.weight, w.italic));
            word.unwrap_or(marks)
        };
        let apart = |r: &GlyphRun| look(r) != (false, false) || span(r).is_some_and(|s| style.character(s).is_some());
        if spaced.iter().any(|(r, _)| apart(r)) {
            // The words tell their slant: a label stands upright in italics.
            let word = |r: &GlyphRun| line.runs.iter().find(|w| w.span == r.span && !w.space && !w.script_size);
            let slant = |r: &GlyphRun| word(r).map(|w| w.italic).or(look(r).1.then_some(true));
            let own =
                |r: &GlyphRun| Some((r.glyphs.start, natural_space(book, style, span(r), (look(r).0, slant(r)))?));
            let own: Vec<_> = spaced.iter().filter_map(|(r, _)| own(r)).collect();
            if own.len() == spaced.len() {
                if tracked.is_some() {
                    // Its spaces are set as those of the plain words are.
                    let (r, n) = spaced[0];
                    let plain = natural_space(book, style, None, (false, None));
                    out.slack = plain.map_or(0., |w| painted(line, r, ' ') / n as f64 / out.ratio - w);
                } else {
                    let room = spaced.iter().zip(&own).map(|((r, n), (_, w))| painted(line, r, ' ') - w * *n as f64);
                    out.slack += room.sum::<f64>() / count as f64;
                }
                out.own = own;
            }
        }
        out
    }

    fn width(&self, run: &GlyphRun, painted: f64) -> f64 {
        if run.cell.has(Cell::GAP) {
            return painted;
        }
        match self.own.iter().find(|(at, _)| *at == run.glyphs.start) {
            Some((_, own)) => own + self.slack,
            None => painted / self.ratio + self.slack,
        }
    }
}

/// Whether two pieces have only characters of cells, all of one width.
fn boxes(a: &Record, b: &Record) -> bool {
    let cell = |s: &Record| {
        let text = s.0["text"].as_str().unwrap_or_default();
        let whole = text.chars().all(|c| is_cjk_code_point(c as u32, false));
        let width = s.0["width"].as_f64().unwrap_or_default() / text.chars().count().max(1) as f64;
        whole.then_some(width)
    };
    cell(a).zip(cell(b)).is_some_and(|(a, b)| (a - b).abs() < 1e-3)
}

/// Whether two pieces differ in nothing but their words and their width.
fn alike(a: &Record, b: &Record) -> bool {
    let (a, b) = (a.0.fields(), b.0.fields());
    let own = |key: &str| matches!(key, "text" | "width");
    a.len() == b.len() && a.iter().all(|(key, v)| own(key) || b.iter().any(|(k, other)| k == key && other == v))
}

/// The spaces of a run that part words. Those of a label that is never divided
/// are letters, and so is the one before the number of an entry.
fn free(line: &Line, run: &GlyphRun, text: Option<&Text>, entry: bool, marks: &Marks<'_>) -> usize {
    let words = &line.text[run.text.clone()];
    if !words.contains(' ') {
        return 0;
    }
    let span = run.span.and_then(|n| text?.spans.get(n as usize)).filter(|s| matches!(s.role, Inline::Reference(_)));
    let mut at = line.text[..run.text.start].utf16_len();
    let mut count = 0;
    for c in words.chars() {
        let place = marks.plain(at);
        let letter = entry && place == 0 || text.zip(span).is_some_and(|(t, s)| lettered(t, s, place));
        count += usize::from(c == ' ' && !letter);
        at += c.len_utf16();
    }
    count
}

/// True for a space that is a letter of the label of a reference.
fn lettered(text: &Text, span: &Span, at: usize) -> bool {
    units(&text.value, span.range.clone()).is_some_and(|r| joins(&text.value[r], span, at))
}

/// The width of a space in a paragraph, in an emphasis or in a named style.
/// `look` is bold and, where it is known, the slant.
fn natural_space(
    book: &Snapshot,
    style: &ParagraphStyle,
    span: Option<&Span>,
    look: (bool, Option<bool>),
) -> Option<f64> {
    let named = span.and_then(|s| style.character(s));
    let (bold, italic) = look;
    let base = &style.text;
    let family = named.and_then(|n| n.family.as_deref()).unwrap_or(&base.family);
    let size = named.and_then(|n| n.size).map_or(base.size, |s| s.pixels(base.size));
    let weight = if bold { base.bold_weight } else { named.and_then(|n| n.weight).unwrap_or(base.weight) };
    let italic = italic.unwrap_or(base.italic || named.is_some_and(|n| n.italic));
    let tracking = named.and_then(|n| n.tracking).map_or(base.tracking, |s| s.pixels(size));
    let more = named.and_then(|n| n.word_spacing).map_or(0., |s| s.pixels(size));
    Some(book.fonts().word_space(family, weight, italic)? * size + tracking + base.word_spacing + more)
}

/// The room that the spaces of one kind take in a run.
fn painted(line: &Line, run: &GlyphRun, space: char) -> f64 {
    let mut at = line.text[..run.text.start].utf16_len();
    let mut spaces = vec![];
    for c in line.text[run.text.clone()].chars() {
        if c == space {
            spaces.push(at);
        }
        at += c.len_utf16();
    }
    let glyphs = line.glyphs[run.glyphs.clone()].iter();
    glyphs.filter(|g| spaces.contains(&(g.cluster as usize))).map(|g| g.advance).sum()
}

/// The width of the spaces of a line against their own, when they are narrower.
pub(super) fn tightened(book: &Snapshot, line: &Line, text: &Text, style: &ParagraphStyle) -> Option<f64> {
    let (mut set, mut own) = (0., 0.);
    for run in line.runs.iter() {
        let count = line.text[run.text.clone()].matches(' ').count();
        if count > 0 {
            let span = run.span.and_then(|n| text.spans.get(n as usize));
            let look = span.map(|s| (s.marks.bold, s.marks.italic)).unwrap_or_default();
            own += natural_space(book, style, span, (look.0, look.1.then_some(true)))? * count as f64;
            set += painted(line, run, ' ');
        }
    }
    (own > 0. && set < own * (1. - 1e-4)).then(|| set / own)
}

/// The runs of a text that hold a stretch of it: a highlight, a line
/// through or under the words, and a named style.
/// `written` ends before the hyphen of a divided word.
pub(super) fn passages(
    out: &mut Record,
    text: &Text,
    (range, written): (Range<usize>, usize),
    word: bool,
    style: &ParagraphStyle,
) {
    let full = range.end;
    let range = range.start..full.min(written.max(range.start));
    let first = text.spans.partition_point(|s| s.range.end <= range.start);
    let near = || text.spans[first.min(text.spans.len())..].iter().take_while(|s| s.range.start < range.end);
    // The run starts where its first span does.
    let start =
        |i: usize, same: &dyn Fn(&Span) -> bool| (0..i).rev().take_while(|&n| same(&text.spans[n])).last().unwrap_or(i);
    let stop = |i: usize, same: &dyn Fn(&Span) -> bool| {
        text.spans[i..].iter().take_while(|s| same(s)).last().map_or(0, |s| s.range.end)
    };
    if let Some((i, name)) = near().enumerate().find_map(|(n, s)| Some((first + n, s.marks.character.clone()?))) {
        let same = |s: &Span| s.marks.character.as_ref() == Some(&name);
        out.set("charStyle", json!({"id":start(i, &same),"style":name.as_ref()}));
    }
    if !word {
        return;
    }
    let mut passage = |key: &'static str, i: usize, same: &dyn Fn(&Span) -> bool, style: Option<&str>| {
        let (from, to) = (text.spans[start(i, same)].range.start, stop(i, same));
        let mut part = Record::default();
        part.set("id", start(i, same)).some("style", style);
        if style.is_some() {
            part.flag("start", from >= range.start).flag("end", to <= range.end);
        }
        if from > range.start || to.min(range.end) < full {
            part.set("from", from.max(range.start) - range.start).set("to", to.min(range.end) - range.start);
        }
        out.set(key, part);
    };
    for (n, span) in near().enumerate() {
        let i = first + n;
        if let Some(id) = span.attrs.get(MARK) {
            let style = span.attrs.get(MARK_STYLE).map_or("", String::as_str);
            passage("mark", i, &|s| s.attrs.get(MARK) == Some(id), Some(style));
        }
        // A named style can bring a highlight.
        if let Some(mark) = marked_by_style(style, span) {
            let same = |s: &Span| s.marks.character == span.marks.character && !s.attrs.contains_key(MARK);
            passage("mark", i, &same, Some(&mark.id));
        }
        if span.marks.strike {
            passage("strike", i, &|s| s.marks.strike, None);
        }
        if span.marks.underline {
            passage("underline", i, &|s| s.marks.underline, None);
        }
    }
}

/// The words and the spaces between them, in reading order. A space has the
/// width it has before the line is justified. The second value is the order
/// in which they are painted, when it is another.
pub(super) fn write(
    sheet: Sheet<'_>,
    f: &Fragment,
    placed: &PlacedLine,
    words: &super::line::Words<'_>,
    style: &ParagraphStyle,
) -> (Vec<Value>, Option<Vec<usize>>) {
    let (text, terms, objects) = (words.text, &words.terms, words.unplaced);
    let unplaced = objects.is_some();
    let line = &placed.line;
    let field_cells = unplaced && !line.cells && line.text.contains('\t');
    let code = line.listing.is_some();
    let made = f.generated.as_ref().map(|g| &g.kind);
    let entry = matches!(made, Some(GeneratedKind::BibliographyEntry(_)));
    let head = match made {
        Some(GeneratedKind::Index(e)) => e.head.as_ref().map_or(0, |h| h.utf16_len()),
        _ => 0,
    };
    let row = matches!(made, Some(GeneratedKind::Glossary(_)));
    let mut runs: Vec<&GlyphRun> = line.runs.iter().collect();
    runs.sort_by_key(|r| (r.text.start, r.text.end));
    let marks = Marks::of(line, text, style);
    let spaces = Spaces::of(sheet.book, line, text, style, (row, entry), &marks);
    // The language that a container gives to its words.
    let passage = sheet.book.block(f.block).and_then(|b| b.language.as_deref()).filter(|l| {
        let own = made.is_none() && !code && !matches!(f.role, crate::vdt::Role::Note(_));
        own && !crate::language::tag::same(l, &sheet.book.styles().body.text.language)
    });
    let reach = f.lines.iter().filter(|l| l.role == placed.role).map(|l| l.line.measure).fold(line.measure, f64::max);
    let mut out: Vec<Record> = vec![];
    let mut counted = (0, 0);
    let mut pens = vec![];
    // The room at both sides of a leader is a space of its own.
    let mut edge: Option<(f64, bool)> = None;
    // Where the leader of a tab ends.
    let mut led = None;
    // A contents row ends with its page and its subtitle.
    let (tail, second) = match made {
        Some(GeneratedKind::Contents(e)) if e.level > 0 => {
            let units = |s: &str| 1 + s.utf16_len();
            let end = text.map_or(usize::MAX, Text::units);
            let second = end.saturating_sub(e.subtitle.as_deref().map_or(0, units));
            let label = e.label.as_deref().filter(|s| !s.is_empty()).map_or(0, units);
            (second.saturating_sub(label), second)
        }
        _ => (usize::MAX, usize::MAX),
    };
    let mut code_box = None;
    // The reading of the segment before this one.
    let mut base = None;
    // A link of a formatted text ends where its own words do. In other texts
    // it has the whole of the word it stands in.
    let parted = made.is_none() && text.is_some_and(|t| line.cells || line.letter_spacing != 0. || formatted(t, style));
    let parted = match (parted, line.cells) {
        (true, true) => Parted::Links,
        (true, false) => Parted::Citations,
        _ => Parted::No,
    };
    // There such spaces are no letters of a word, except after the number of
    // a note. So it is between the words of an exercise.
    let words_of = matches!(made, Some(GeneratedKind::Exercise(_))) && text.is_some_and(|t| formatted(t, style));
    let wide = match parted {
        Parted::Links => true,
        Parted::Citations => !matches!(f.role, crate::vdt::Role::Note(_)),
        Parted::No => words_of,
    };
    let verse = placed.role == LineRole::Body && sheet.book.block(f.block).is_some_and(|b| b.verse);
    let mut joined: Option<Word> = None;
    let fonts = sheet.book.fonts();
    let mut done = 0;
    for (n, &run) in runs.iter().enumerate() {
        if n < done {
            continue;
        }
        // Words of the other direction stand in the order of their own.
        let end = match edge {
            _ if !style.rtl => run.start + run.advance,
            Some((from, _)) => from.min(run.start),
            None => run.start,
        };
        // So is the one before the page of a contents row without a leader.
        let apart = |before: &GlyphRun| {
            let gap = line.text.get(before.text.end..run.text.start);
            matches!(made, Some(GeneratedKind::Contents(_)))
                && gap.is_some_and(|s| !s.is_empty() && s.trim().is_empty())
        };
        let apart = n > 0 && apart(runs[n - 1]);
        if let Some((from, _)) = edge.filter(|&(_, leader)| leader || apart || run.is_leader()) {
            let gap = if style.rtl {
                // The dots of a leader have one place in the text.
                let same = runs[n..].iter().take_while(|r| run.is_leader() && r.is_leader() && r.text == run.text);
                from - same.fold(run.start + run.advance, |end, r| end.max(r.start + r.advance))
            } else {
                run.start - from
            };
            if gap > 0.01 {
                let mut space = room(gap);
                // The leader of a tab stands within its space.
                let tab = runs[n..].iter().find(|r| run.is_leader() && &line.text[r.text.clone()] == "\t");
                if let Some(tab) = tab.filter(|_| !verse) {
                    let at = line.text[..tab.text.start].utf16_len();
                    space.set("text", "\t").set("labelTab", true).some("tab", halt((line, reach), marks.plain(at)));
                    space.flag("rtl", style.rtl);
                    led = Some(end);
                }
                if verse {
                    space.set("text", "").set("labelTab", true);
                }
                out.push(space);
                pens.push(if style.rtl { from - gap } else { from });
            }
        }
        edge = Some((end, run.is_leader()));
        // Framed code is one box on its line.
        if let Some(i) = line.code_index(run) {
            let example = &line.code_boxes()[i];
            if code_box.replace(i) != Some(i) {
                let runs = &line.runs[example.runs.clone()];
                let mut segment = Record::default();
                let marks_of = run.span.and_then(|n| text?.spans.get(n as usize)).map(|s| &s.marks);
                segment.flag("bold", marks_of.is_some_and(|m| m.bold));
                segment.flag("italic", marks_of.is_some_and(|m| m.italic));
                let from = marks.plain(line.text[..example.text.start].utf16_len());
                let code = &line.text[example.text.clone()];
                if style.rtl {
                    let level = match text {
                        Some(text) => chip::level(text, from..from + code.utf16_len(), style),
                        None => 1,
                    };
                    segment.flag("rtl", level & 1 == 1);
                    segment.some("level", (level > 1).then_some(level));
                } else if run.level > 1 {
                    segment.set("level", run.level);
                }
                segment.set("kind", "chip").set("text", line.exchange_code_text(i).unwrap_or_default());
                segment.set("width", example.frame.advance());
                segment.set("chip", chip::code(sheet, &example.frame, line, runs, style));
                if let Some(text) = text {
                    segment.some("href", run.hyperlink(text));
                    let end = from + code.utf16_len();
                    passages(&mut segment, text, (from..end, end), true, style);
                }
                out.push(segment);
                pens.push(example.start);
            }
            continue;
        }
        // A folded note and a call over the line are one segment each.
        let whole = marks.stretch(&runs[n..]).map(|end| (marks.fold(sheet, &runs[n..n + end], style), end));
        let whole = whole.or_else(|| marks.call(sheet, placed, &runs[n..], style));
        if let Some((segment, end)) = whole.or_else(|| noted(sheet, placed, &runs[n..], text, style)) {
            done = n + end;
            let last = runs[done - 1];
            edge = Some((if style.rtl { last.start } else { last.start + last.advance }, false));
            out.push(segment);
            pens.push(if style.rtl { last.start.min(run.start) } else { run.start });
            continue;
        }
        let words = &line.text[run.text.clone()];
        let mut look = look(sheet, placed, run, text, style);
        // A public caller can supply the same CSS face for two styles.
        // The logical emphasis of its words still belongs to the source.
        if unplaced
            && !run.space
            && let Some(span) = run.span.and_then(|n| text?.spans.get(n as usize))
        {
            look.flag("bold", span.marks.bold).flag("italic", span.marks.italic);
        }
        // They have a face of their own, as the leader does.
        // The runs come in the order of their text: the count goes on from the one before.
        counted = (run.text.start, counted.1 + line.text[counted.0..run.text.start].utf16_len());
        let mut at = counted.1;
        let place = marks.plain(at);
        let leads = tail != usize::MAX && run.is_leader();
        if leads || place >= tail {
            let plain: &[&str] =
                if leads || place < second { &["bold", "italic", "rtl", "level"] } else { &["bold", "italic"] };
            for key in plain {
                look.0.shift_remove(key);
            }
            look.set("fontString", face(sheet.book, run)).set("color", hex(run.color));
        }
        // The letter above a group of the index has a face of its own.
        if head > line.plain.start
            && ["bold", "italic"].iter().filter(|key| look.0.shift_remove(key).is_some()).count() > 0
        {
            look.set("fontString", face(sheet.book, run)).set("color", hex(run.color));
        }
        let glyphs = &line.glyphs[run.glyphs.clone()];
        let given = objects.and_then(|o| o.get(text?.spans.get(run.span? as usize)?));
        let rendered = given.and_then(|v| v.get("mathRender")).filter(|v| v.is_object());
        if run.chip.is_some() || run.equation.is_some() || rendered.is_some() || words.is_empty() {
            let mut segment = Record::default();
            segment.set("kind", "text").set("text", words).set("width", run.advance);
            segment.0.extend(look.0);
            if line.cells && run.space {
                // The room beside a character with marks, or between scripts.
                segment.0.retain(|key| key == "text" || key == "width");
                segment.set("kind", "space").set("autospace", true);
            }
            // The room before the rest of a row, with the mark that tells it.
            if let Some(row) = line.listing.as_ref().filter(|r| r.continued && n == 0 && words.is_empty()) {
                segment.set("inserted", true);
                if let Some((label, sign)) = row.label.as_ref().and_then(|l| Some((l, l.runs.first()?))) {
                    segment.set("text", label.text.as_ref()).set("leader", "text");
                    segment.set("fontString", face(sheet.book, sign)).set("color", hex(sign.color));
                }
            }
            if let Some(rendered) = rendered {
                segment.set("kind", "math").set("mathRender", Value::from(rendered));
                segment.0.shift_remove("fontString");
            } else if let Some(equation) = &run.equation {
                segment.set("kind", "math").set("mathRender", math::write(equation, style.math.color));
                // The formula has no face of its own, and its colour is in its drawing.
                segment.0.shift_remove("fontString");
                if Some(run.color) == style.math.color {
                    segment.0.shift_remove("color");
                }
            }
            if let Some(chip) = run.chip.as_ref().filter(|_| !(line.cells && run.space)) {
                let span = run.span.and_then(|n| text?.spans.get(n as usize));
                chip::segment(&mut segment, sheet, chip, run.color, span.map(|s| (s, style)));
                if let Some(part) = given {
                    chip::supplied(&mut segment, part);
                }
                // The sign that holds its place has no face of its own.
                segment.0.shift_remove("fontString");
                let place = chip.attrs.get(SLOT).zip(sheet.book.exercises().at(f.block));
                if let Some((label, (slot, e))) = segment.0.get_mut("chip").zip(place) {
                    label["exercise"] = json!({"ex":((f.block.chapter as u64) << 24) + e.id as u64,"slot":slot});
                }
                let own = (f.generated.is_none() && placed.role == LineRole::Body)
                    || (matches!(made, Some(GeneratedKind::Exercise(_))) && text.is_some_and(|t| t.editing));
                let letters = text.zip(span).filter(|_| own).and_then(|from| letters(sheet.book, f, from, chip));
                if let (Some(letters), Some(chip)) = (letters, segment.0.get_mut("chip")) {
                    chip["sourceOffsets"] = letters.into();
                }
            }
            if verse && run.is_leader() {
                // The mark of a turned line, or the sign between two halves.
                let ink = glyphs.iter().filter_map(|g| line.leader_units(run.font, g.id));
                let ink: Vec<u16> = ink.flatten().copied().collect();
                segment.set("text", String::from_utf16_lossy(&ink)).set("inserted", true);
            } else if run.is_leader() {
                let pattern = sheet.book.styles().settings["toc"]["leader"]["char"].as_str();
                let pattern = pattern.filter(|p| !p.is_empty() && matches!(made, Some(GeneratedKind::Contents(_))));
                // The parts of a pattern can be runs of their own.
                let count = |s: &Record| s.0["text"].as_str().map_or(0, |t| t.chars().count());
                let field = runs[n..].iter().find(|r| &line.text[r.text.clone()] == "\t").map(|r| r.text.start);
                let field = field.map(|at| marks.plain(line.text[..at].utf16_len()));
                let written = line.tabs().iter().find(|t| Some(t.offset) == field).and_then(|t| t.leader.as_ref());
                let written = match written.map(|l| &l.kind) {
                    Some(TabLeaderKind::Text(words)) if pattern.is_none() => Some(words.as_ref()),
                    _ => None,
                };
                let follows = n > 0 && runs[n - 1].is_leader() && (runs[n - 1].start - run.start).abs() > 1e-9;
                if let Some(before) = out.last_mut().filter(|_| follows) {
                    let text = pattern.unwrap_or(".").chars().cycle().take(count(before) + glyphs.len());
                    let text = written.map_or_else(|| text.collect::<String>(), str::to_owned);
                    let width = before.0["width"].as_f64().unwrap_or_default() + run.advance;
                    before.set("text", text).set("width", width);
                    led = led.map(|_| end);
                    continue;
                }
                let text = pattern.unwrap_or(".").chars().cycle().take(glyphs.len());
                let text = written.map_or_else(|| text.collect::<String>(), str::to_owned);
                segment.set("leader", "text").set("text", text);
            }
            out.push(segment);
            pens.push(run.start);
            continue;
        }
        if marks.adds(at) {
            let mut segment = Record::default();
            segment.set("kind", "text").set("text", words).set("width", run.advance).set("inserted", true);
            segment.0.extend(look.0);
            cell::write(&mut segment, run);
            out.push(segment);
            pens.push(run.start);
            continue;
        }
        let begins = at;
        let mut start = at;
        let ends = at + words.utf16_len();
        let parts = marks.cut(words, at).into_iter().flat_map(|part| {
            let from = marks.plain(start);
            start += part.utf16_len();
            pieces(part, from, text, (entry || row, wide), parted)
        });
        let lying = if code || run.rotation != 1 || !line.writing.vertical() {
            0
        } else {
            crate::paragraph::cjk::upright_digits(style)
        };
        let parts = parts.flat_map(|piece| cell::numbers(piece, lying));
        let ordered = glyphs.is_sorted_by_key(|g| g.cluster);
        let before = n.checked_sub(1).map_or(0, |n| runs[n].text.end);
        let mut turn = line.text.get(before..run.text.start).filter(|s| !s.is_empty() && s.chars().all(directs));
        // A whole word can have several measured parts in a single glyph
        // run. Respect narrower divisions made by the markup above.
        let parts = parts.flat_map(|piece| {
            let cuts = (piece.len() == words.len()).then(|| line.subdivision(run)).flatten();
            let intact = cuts.is_none().then_some((piece, None));
            intact.into_iter().chain(cuts.into_iter().flatten().map(|m| (m.text, Some((m.advance, m.start)))))
        });
        for (piece, measured) in parts {
            let end = at + piece.utf16_len();
            let (mut width, mut pen) = measured.unwrap_or_else(|| {
                let place = |unit: usize| glyphs.partition_point(|g| (g.cluster as usize) < unit);
                let own = if ordered { &glyphs[place(at)..place(end)] } else { glyphs };
                let own = own.iter().filter(|g| (at..end).contains(&(g.cluster as usize)));
                let (mut width, mut pen) = (0., f64::INFINITY);
                for g in own {
                    width += g.advance;
                    pen = pen.min(g.pen);
                }
                (width, pen)
            });
            // The first script in a stack returns the pen to its start.
            // Summing glyphs with the final negative advance can leave a
            // rounding residue even though the run advances exactly zero.
            if run.script_size && run.advance == 0. && piece.len() == words.len() {
                width = 0.;
            }
            let mut piece = piece;
            if pen.is_infinite() && style.rtl {
                (width, pen) = (run.advance, run.start);
            } else if pen.is_infinite() {
                pen = run.start;
            }
            // The stop that a tab leads to is where the next words start.
            let filled = led.take_if(|_| words == "\t");
            if (width == 0. || filled.is_some())
                && words.trim().is_empty()
                && let Some(next) = runs.get(n + 1).filter(|_| filled.is_some() || !style.rtl)
            {
                if let Some(from) = filled.filter(|_| style.rtl) {
                    pen = runs[n + 1..].iter().map(|r| r.start + r.advance).fold(f64::MIN, f64::max);
                    width = from - pen;
                } else {
                    width = next.start - filled.unwrap_or(run.start);
                }
                if filled.is_some() {
                    piece = "";
                }
            }
            let from = marks.plain(at);
            let kunten = marks.kunten(sheet, at, style);
            at = end;
            // A listing keeps its spaces within the words.
            // The room before the number of an entry is a label.
            let pad = entry && from == 0 && piece == " ";
            // A blank in the number of a note keeps its own width.
            let number = matches!(piece, " " | "\u{a0}") && text.is_some_and(|t| t.numbered(from));
            let fixed = unplaced
                && !line.cells
                && run
                    .span
                    .and_then(|n| text?.spans.get(n as usize))
                    .is_some_and(|s| matches!(&s.role, Inline::Mark(name) if name.as_ref() == "fixed-gap"));
            let space = piece == " " && !code && !pad && !number && !fixed;
            // An em space parts a box from what follows it.
            let after = piece == "\u{2003}" && n > 0 && runs[n - 1].chip.is_some();
            let tab = words == "\t";
            let blank = space
                || number
                || after
                || tab
                || !fixed && (wide || unplaced && line.cells) && piece.chars().all(spacious)
                || row && piece == LABEL_SPACE;
            let mut segment = Record::default();
            segment.set("kind", if blank { "space" } else { "text" }).set("text", piece);
            let label = spaces.label.filter(|_| piece == LABEL_SPACE);
            segment.set("width", if space { spaces.width(run, width) } else { label.unwrap_or(width) });
            segment.0.extend(look.0.clone());
            if number {
                ["script", "baselineShift"].iter().for_each(|key| _ = segment.0.shift_remove(key));
            }
            if let Some(text) = text {
                let first = text.spans.get(text.spans.partition_point(|s| s.range.end <= from));
                let first = first.filter(|s| s.range.contains(&from));
                if let Some(first) = first {
                    cell::turned(&mut segment, line, first);
                    let end = from + piece.utf16_len();
                    owned(&mut segment, sheet, (first, text), from..end, style, parted);
                    if !blank && first.range.end < end {
                        super::joined::marked(&mut segment, text, piece, from);
                    }
                }
                passages(&mut segment, text, (from..from + piece.utf16_len(), line.plain.end), !space, style);
            }
            if let Some(lang) = passage.filter(|_| !segment.0.contains_key("lang")) {
                segment.set("lang", lang);
            }
            if space {
                // In the public exchange an optimal separator is glue.
                // Greedy styled words keep the source style of the space.
                if unplaced && !line.cells {
                    if style.optimal {
                        segment.0.shift_remove("bold");
                        segment.0.shift_remove("italic");
                    } else if (style.hyphenate || style.zone.is_some())
                        && let Some(s) = text.and_then(|t| t.spans.get(run.span? as usize))
                    {
                        segment.flag("bold", s.marks.bold).flag("italic", s.marks.italic);
                    }
                }
                for key in ["href", "pageLink", "lang"] {
                    segment.0.shift_remove(key);
                }
            }
            let stop = from + piece.utf16_len();
            // The note that a use calls is not part of it, nor is the hyphen
            // of a divided word.
            let apart = space || segment.0.contains_key("footnoteId");
            if let Some((r, term)) = terms.iter().find(|(r, _)| !apart && r.start < stop && from < r.end) {
                let mut term = term.clone();
                let last = r.end.min(stop).min(line.plain.end);
                if r.start > from || last < stop {
                    term["from"] = (r.start.max(from) - from).into();
                    term["to"] = last.saturating_sub(from).into();
                }
                segment.set("gloss", term);
            }
            segment.some("kunten", kunten);
            // A blank in the base of a reading is part of it.
            let within = space
                .then(|| line.reading_index(run))
                .flatten()
                .filter(|&i| base == Some(i) && at < line.text.trim_end().utf16_len());
            if within.is_some()
                && let Some(first) = out.last_mut()
            {
                let text = first.0["text"].as_str().unwrap_or_default().to_owned() + piece;
                let whole = first.0["width"].as_f64().unwrap_or_default() + width;
                first.set("text", text).set("width", whole);
                continue;
            }
            if space {
                segment.flag("autospace", run.cell.has(Cell::GAP));
            } else {
                cell::write(&mut segment, run);
                cell::laid(&mut segment, run, piece, lying);
                cell::beside(&mut segment, run, piece);
                if let Some((text, signs)) = cell::lengthened(line, piece, end - piece.utf16_len()) {
                    segment.set("text", text).set("kashida", signs);
                }
                // A reading stands over all the faces of its characters.
                if let Some(i) = line.reading_index(run) {
                    if base == Some(i)
                        && let Some(first) = out.last_mut()
                    {
                        let text = first.0["text"].as_str().unwrap_or_default().to_owned() + piece;
                        let whole = first.0["width"].as_f64().unwrap_or_default() + width;
                        first.set("text", text).set("width", whole);
                        continue;
                    }
                    base = Some(i);
                    let reading = &line.readings()[i];
                    let span = text.and_then(|t| t.spans.get(reading.span as usize));
                    segment.set("ruby", cell::ruby(sheet, reading, style, span));
                }
            }
            // A mark that sets the direction has no glyph. It goes with the
            // word after it.
            let sign = turn.take().filter(|_| !space && !segment.0.contains_key("kashida"));
            if let Some(sign) = sign {
                segment.set("text", format!("{sign}{piece}"));
            }
            segment.flag("labelTab", tab || pad || entry && piece == LABEL_SPACE);
            if tab {
                let stop = halt((line, reach), from);
                if stop.is_none() {
                    segment.0.shift_remove("rtl");
                    segment.0.shift_remove("level");
                }
                segment.some("tab", stop.filter(|_| piece == "\t"));
            }
            // The first of two scripts that share one place advances nothing.
            let shares = width == 0. && !piece.is_empty() && segment.0.contains_key("script");
            segment.flag("stacked", shares);
            let rule = line.tabs().iter().find(|t| tab && t.offset == from).and_then(ruled);
            let Some([before, rule, after]) = rule else {
                // The characters of two scripts that a face sets apart are
                // one piece under the same marks.
                let same = n > 0 && runs[n - 1].span == run.span && runs[n - 1].text.end == run.text.start;
                // A repeated hyphen has a separate advance but belongs
                // to the continued word, including its link. Leave the
                // logical range untouched (the mark owns no source unit).
                let repeat = line.repeated_hyphen
                    && n == 1
                    && runs[0].text == (0..1)
                    && run.text.start == 1
                    && at - piece.utf16_len() == begins;
                if (repeat || same && line.cells && segment.0.contains_key("cjkMarks"))
                    && let Some(last) = out.last_mut().filter(|last| alike(last, &segment))
                {
                    let text = last.0["text"].as_str().unwrap_or_default().to_owned() + piece;
                    let whole = last.0["width"].as_f64().unwrap_or_default() + width;
                    last.set("text", text).set("width", whole);
                    if repeat {
                        let last = out.len() - 1;
                        pens[last] = pens[last].min(pen);
                        joined = None;
                    }
                    continue;
                }
                // The letters of a word join over a change of style.
                let touches = |r: &&GlyphRun| r.text.start == run.text.end && !run.space && !r.space;
                // Those of small capitals are measured alone in 1.x.
                let small = text.and_then(|t| {
                    let i = t.spans.partition_point(|s| s.range.end <= from);
                    t.spans.get(i).filter(|s| s.range.start <= from)
                });
                let small = small.is_some_and(|s| {
                    s.marks.small_caps || matches!(&s.role, Inline::Mark(name) if &**name == "smallcaps")
                });
                let begins_word = !small && (joined.is_some() || at == ends && runs.get(n + 1).is_some_and(touches));
                let part = begins_word.then(|| Word::new(out.len(), from..stop, &segment)).flatten();
                if let (Some(word), Some(part)) = (joined.as_mut(), &part)
                    && word.join(part, &segment, &mut out)
                {
                    let last = out.len() - 1;
                    word.write(&mut out[last], text, style);
                    pens[last] = pen.min(pens[last]);
                    continue;
                }
                // The characters of one font can be in several files. In a line
                // of cells only those with equal boxes share a piece.
                let placed = |r: &GlyphRun| r.cell.has(Cell::PLACED) || r.cell.has(Cell::STRETCHED);
                // A tab field uses the word solver even for ideographs.
                // Its unplaced cells still share a segment on equal advances.
                let resumes = same
                    && at - piece.utf16_len() == begins
                    && ![run, runs[n - 1]].into_iter().any(|r| r.space || placed(r))
                    && (line.cells || field_cells || run.font != runs[n - 1].font)
                    && fonts.one_cut(run.font, runs[n - 1].font);
                let count = out.len();
                if let Some(last) =
                    out.last_mut().filter(|last| resumes && (!(line.cells || field_cells) || boxes(last, &segment)))
                    && let Some(whole) = resumed(last, &segment, (from..stop, line.plain.end), text, style)
                {
                    joined = begins_word.then(|| Word::new(count - 1, whole, last)).flatten();
                    continue;
                }
                joined = part;
                out.push(segment);
                pens.push(pen);
                continue;
            };
            // The rule of a tab parts the room before it from the one after.
            segment.set("width", before.0);
            let mut drawn = Record::default();
            drawn.set("kind", "text").set("text", "").set("width", rule.0).set("leader", "rule");
            drawn.flag("rtl", style.rtl);
            out.extend([segment, drawn]);
            pens.extend([before.1, rule.1]);
            if after.0 > 0.01 {
                let mut rest = Record::default();
                rest.set("kind", "space")
                    .set("text", "")
                    .set("width", after.0)
                    .set("labelTab", true)
                    .flag("rtl", style.rtl);
                out.push(rest);
                pens.push(after.1);
            }
        }
    }
    if verse && out.is_empty() {
        let mut blank = Record::default();
        blank.set("kind", "text").set("text", "").set("width", 0).set("inserted", true);
        out.push(blank);
    }
    if closed(line, text)
        && let [.., space, _] = &mut out[..]
        && space.0.get("kind").is_some_and(|k| k == "space")
    {
        space.set("labelTab", true);
    }
    callouts(&mut out, sheet, f, line);
    // The number of a code line comes after its text, piece by piece.
    pens.extend((pens.len()..out.len()).map(|n| 1e9 + n as f64));
    let mirrored = sheet.axes.0[0] < 0.;
    let order = if mirrored || line.runs.iter().any(|r| r.level > 0) {
        paint_order(pens.len(), mirrored, |i| pens[i])
    } else {
        None
    };
    (out.into_iter().map(Value::from).collect(), order)
}

/// Indices in visual order. A zero-width space stays with the word
/// before it, including on a page painted from the opposite edge.
pub(super) fn paint_order(n: usize, mirrored: bool, at: impl Fn(usize) -> f64) -> Option<Vec<usize>> {
    let cmp = |a, b| if mirrored { at(b).total_cmp(&at(a)) } else { at(a).total_cmp(&at(b)) };
    if (1..n).all(|i| !cmp(i - 1, i).is_gt()) {
        return None;
    }
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by(|&a, &b| cmp(a, b));
    Some(order)
}

/// The widths and the left edges of the room before the rule of a tab, of the
/// rule and of the room after it.
fn ruled(tab: &crate::TabPlacement) -> Option<[(f64, f64); 3]> {
    let rule = tab.leader.as_ref().filter(|l| l.kind == TabLeaderKind::Rule)?;
    let (before, after) = (rule.start - tab.start, tab.end - rule.start - rule.width);
    // In a line that runs to the left the first room is at the right.
    let mirrored = (rule.x - tab.x - before).abs() > 0.01;
    let ends = if mirrored { (rule.x + rule.width, tab.x) } else { (tab.x, rule.x + rule.width) };
    Some([(before, ends.0), (rule.width, rule.x), (after, ends.1)])
}

/// Whether the mark at the end of a proof ends the line, at its far side.
fn closed(line: &Line, text: Option<&Text>) -> bool {
    let last = line.runs.iter().rev().find(|r| !r.text.is_empty());
    let span = last.filter(|_| line.last).and_then(|r| text?.spans.get(r.span? as usize));
    span.zip(text).is_some_and(|(s, text)| match &s.role {
        // One of several words follows the text as it is.
        Inline::Mark(name) => {
            name.as_ref() == "proof-end"
                && !text.value.encode_utf16().skip(s.range.start).take(s.range.len()).any(|u| u == u16::from(b' '))
        }
        Inline::Math(_) => text.original_range(s.range.clone()).is_some_and(|r| r.is_empty()),
        _ => false,
    })
}

/// Where each character of a chip stands in the manuscript, from the start of
/// its mark. Spaces that are set as one stand where the first of them does.
fn letters(book: &Snapshot, f: &Fragment, (text, span): (&Text, &Span), chip: &Chip) -> Option<Vec<usize>> {
    const OPEN: &str = ":chip[";
    let Inline::Object(_, label) = &span.role else { return None };
    let mut range = book.source(f.block)?;
    if text.editing && f.generated.as_ref().is_some_and(|g| matches!(g.kind, GeneratedKind::Exercise(_))) {
        let ex = book.exercises().at(f.block)?;
        range.end = book.chapter(f.block.chapter)?.range(ex.end.saturating_sub(1))?.end;
        if label.is_empty() {
            return Some(vec![]);
        }
    }
    let own = range.units(book.document(), text.original_range(span.range.clone())?)?;
    let source = book.document().chapter(own.chapter)?.source.slice(own.bytes()).ok()?;
    // A word to mark in an exercise is a label without a mark of its own.
    let start = match source.strip_prefix(OPEN) {
        Some(s) if s.starts_with(&**label) => OPEN.len(),
        _ if source.starts_with(&**label) && !label.is_empty() => 0,
        _ => return None,
    };
    // The places of the label as it is set, with its spaces joined.
    let mut set = vec![];
    let mut at = start;
    let mut space = None;
    for c in label.chars() {
        if c.is_whitespace() {
            space = space.or(Some(at)).filter(|_| !set.is_empty());
        } else {
            set.extend(space.take());
            set.extend((0..c.len_utf16()).map(|n| at + n));
        }
        at += c.len_utf16();
    }
    let words = label_text(label);
    let places: Option<Vec<_>> = (0..words.units()).map(|i| set.get(words.original(i)?).copied()).collect();
    places.filter(|p| p.len() == chip.text().utf16_len())
}

/// A note call or the label of a reference whose signs are runs of their own,
/// as one word.
fn noted(
    sheet: Sheet<'_>,
    placed: &PlacedLine,
    runs: &[&GlyphRun],
    text: Option<&Text>,
    style: &ParagraphStyle,
) -> Option<(Record, usize)> {
    let first = runs[0];
    let span = text?.spans.get(first.span? as usize)?;
    let refers = matches!(span.role, Inline::Reference(_));
    if !refers && !matches!(span.role, Inline::Footnote(_)) || first.text.is_empty() {
        return None;
    }
    let count = runs.iter().take_while(|r| r.span == first.span && !r.text.is_empty()).count();
    if count < 2 {
        return None;
    }
    // Keep breakable labels and changes in cap height as individual
    // segments. They share a destination, but have different advances.
    if refers
        && runs[..count]
            .iter()
            .any(|r| r.small_caps != first.small_caps || r.space || placed.line.text[r.text.clone()].contains(' '))
    {
        return None;
    }
    let mut out = Record::default();
    let words: String = runs[..count].iter().map(|r| &placed.line.text[r.text.clone()]).collect();
    out.set("kind", "text").set("text", words);
    out.set("width", runs[..count].iter().map(|r| r.advance).sum::<f64>());
    // A call with a stop runs as the text around it does.
    let outer = runs[..count].iter().min_by_key(|r| r.level).unwrap_or(&first);
    out.0.extend(look(sheet, placed, outer, text, style).0);
    out.0.shift_remove("scriptContext");
    out.some("lang", span.attrs.get("lang").map(String::as_str));
    Some((out, count))
}

/// Between the number of an entry and its words.
const LABEL_SPACE: &str = "\u{2002}";

/// The stop of the tab at a place of the text.
///
/// The end of an indented paragraph is the stop at its end. The first line of
/// a hanging indent goes from side to side, and so does the stop.
fn halt((line, reach): (&Line, f64), at: usize) -> Option<Value> {
    let tab = line.tabs().iter().find(|t| t.offset == at)?;
    let align = match tab.align {
        TabAlign::End => "end",
        TabAlign::Center => "center",
        TabAlign::Decimal => "decimal",
        TabAlign::Start => "start",
    };
    let at = if tab.align == TabAlign::End { tab.at.min(reach) } else { tab.at };
    Some(json!({"align":align,"at":at}))
}

fn room(width: f64) -> Record {
    let mut out = Record::default();
    out.set("kind", "space").set("text", " ").set("width", width);
    out
}

/// The words of a run, its spaces, and the stretches of a word that lead to
/// different places or are in different languages.
fn pieces<'a>(
    words: &'a str,
    start: usize,
    text: Option<&Text>,
    (entry, wide): (bool, bool),
    parted: Parted,
) -> Vec<&'a str> {
    let stop = start + words.utf16_len();
    let near = text.map_or(&[][..], |t| {
        let from = t.spans.partition_point(|s| s.range.end <= start);
        let to = t.spans.partition_point(|s| s.range.start < stop);
        &t.spans[from..to.max(from)]
    });
    // Most words are one piece.
    let whole = |c: char| matches!(c, ' ' | '\u{a0}' | '\u{2002}') || wide && spacious(c);
    if near.len() < 2 && !words.contains(whole) {
        return vec![words];
    }
    let spans = || near.iter().filter(|s| s.range.start < stop && s.range.end > start);
    let mut targets = spans().filter_map(Span::hyperlink);
    let first = targets.next();
    let several = targets.any(|l| Some(l) != first);
    let apart = |link: &str| apart(link, parted);
    let belongs = |at: usize| {
        let span = spans().find(|s| s.range.contains(&at))?;
        Some((span.attrs.get("lang"), span.hyperlink().filter(|l| several || apart(l))))
    };
    // Such a space is a letter of the label of a reference.
    let joined = |at: usize| {
        let refers = |s: &&Span| matches!(s.role, Inline::Reference(_)) && s.range.contains(&at);
        // So is one of a caesura.
        let gap = |s: &&Span| matches!(&s.role, Inline::Mark(name) if &**name == "fixed-gap") && s.range.contains(&at);
        spans().any(|s| gap(&s)) || text.zip(spans().find(refers)).is_some_and(|(t, s)| lettered(t, s, at))
    };
    let mut out = vec![];
    let (mut from, mut at) = (0, start);
    let mut last = None;
    // The spans follow one another: what a character belongs to is read once.
    let (mut until, mut owner) = (0, None);
    for (i, c) in words.char_indices() {
        let kind = match c {
            ' ' if !joined(at) => 1,
            '\u{a0}' if text.is_some_and(|t| t.numbered(at)) => 1,
            '\u{2002}' if entry => 2,
            c if wide && spacious(c) => 3,
            _ => 0,
        };
        if at >= until {
            owner = belongs(at);
            let next = near.iter().find(|s| s.range.end > at);
            until = next.map_or(stop, |s| if s.range.start > at { s.range.start } else { s.range.end });
        }
        let now = (kind, owner);
        if last.as_ref().is_some_and(|l| *l != now || kind == 1) {
            out.push(&words[from..i]);
            from = i;
        }
        last = Some(now);
        at += c.len_utf16();
    }
    if from < words.len() {
        out.push(&words[from..]);
    }
    out
}

/// The marks of direction of the author.
fn directs(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{61c}')
}

/// A letter that is written to the left.
/// The spaces of a set width where a line can end.
fn spacious(c: char) -> bool {
    matches!(c, '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200a}' | '\u{205f}')
}

/// Links from the index to a page.
const PAGE: &str = "#index-mark-";
/// The same to a page of the longer book of the document.
const BOOK_PAGE: &str = "#index-mark-page-";

/// The links whose area ends inside a word, where their own words do.
#[derive(Clone, Copy, PartialEq)]
enum Parted {
    No,
    /// The stop after a citation is not part of its link.
    Citations,
    /// So it is with every link between ideographs.
    Links,
}

/// True for a text whose words are measured apart where their look changes.
fn formatted(text: &Text, style: &ParagraphStyle) -> bool {
    let plain = |s: &Span| {
        let m = &s.marks;
        let role = match &s.role {
            Inline::Text | Inline::Link(_) => true,
            Inline::Code => style.inline_code.is_none(),
            Inline::Mark(name) => name.as_ref() == "mark",
            _ => false,
        };
        role && !m.bold && !m.italic && !m.small_caps && m.character.is_none()
    };
    style.rtl
        || style.text.tracking != 0.
        || style.text.word_spacing != 0.
        || style.zone.is_some()
        || !text.spans.iter().all(plain)
}

fn apart(link: &str, parted: Parted) -> bool {
    link.starts_with(PAGE) || parted == Parted::Links || parted == Parted::Citations && link.starts_with("#ref-")
}

/// The bytes of a range of UTF-16 units.
fn units(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let mut at = 0;
    let mut places = text.char_indices().map(|(i, c)| {
        at += c.len_utf16();
        (i, at - c.len_utf16())
    });
    let first = places.find(|p| p.1 == range.start)?.0;
    Some(first..places.find(|p| p.1 >= range.end).map_or(text.len(), |p| p.0))
}

/// What the words take from their own span and not from the whole run.
fn owned(
    out: &mut Record,
    sheet: Sheet<'_>,
    (span, text): (&Span, &Text),
    range: Range<usize>,
    style: &ParagraphStyle,
    parted: Parted,
) {
    out.some("lang", span.attrs.get("lang").map(String::as_str));
    // The words of a label after its first one.
    out.flag("refContinues", matches!(span.role, Inline::Reference(_)) && range.start > span.range.start);
    // What stands beside a number of the index is not part of it.
    let inner = out.0.get("href").and_then(Value::as_str).map(|l| apart(l, parted));
    match (inner, span.hyperlink()) {
        (Some(_), Some(link)) => _ = out.set("href", link),
        (Some(true), None) => _ = out.0.shift_remove("href"),
        _ => (),
    }
    let to_page = |v: &Value| v.as_str().is_some_and(|l| l.starts_with(PAGE));
    if out.0.get("href").is_some_and(to_page) {
        out.0.shift_remove("href");
        let page = |l: &str| match l.strip_prefix(BOOK_PAGE) {
            Some(page) => page.parse().ok(),
            None => sheet.book.reference_location(&l[1..]).map(|l| l.page),
        };
        out.some("pageLink", span.hyperlink().and_then(page));
    }
    let named = style.character(span);
    if let Some(words) = named.filter(|n| n.uppercase).and_then(|_| text.value.get(units(&text.value, range)?))
        && out.0["text"] != words
    {
        out.set("sourceText", words);
    }
    if let Some(tracking) = named.and_then(|n| n.tracking) {
        let size = named.and_then(|n| n.size).map_or(style.text.size, |s| s.pixels(style.text.size));
        out.some("tracking", Some(tracking.pixels(size) - style.text.tracking).filter(|n| *n != 0.));
    }
}

/// The number of a callout of a listing, without the marks around it.
pub(super) fn number(line: &std::sync::Arc<Line>) -> Option<String> {
    let chip = line.runs.iter().find_map(|r| r.chip.as_ref())?;
    Some(chip.label.as_ref()?.text().trim().trim_matches(['(', ')', '[', ']']).to_owned())
}

/// The numbers that stand beside a row of a listing, at the end of the line.
fn callouts(out: &mut Vec<Record>, sheet: Sheet<'_>, f: &Fragment, line: &Line) {
    let Some(row) = &line.listing else { return };
    // An empty row has no words.
    if line.text.is_empty() {
        out.retain(|s| s.0.contains_key("inserted"));
    }
    let id = sheet.book.block(f.block).and_then(|b| b.attrs.get("id")).map(|id| id.trim()).filter(|id| !id.is_empty());
    let mut pen: f64 = line.runs.iter().map(|r| r.start + r.advance).fold(0., f64::max);
    for number in row.callouts.iter() {
        let Some((run, chip)) = number.runs.iter().find_map(|r| Some((r, r.chip.as_ref()?))) else { continue };
        let start = number.offset + run.start - line.offset;
        let mut gap = Record::default();
        gap.set("kind", "text").set("text", "").set("width", start - pen).set("inserted", true);
        let mut mark = Record::default();
        mark.set("text", "").set("width", run.advance).set("inserted", true);
        chip::segment(&mut mark, sheet, chip, line.base_color, None);
        mark.set("kind", "text");
        let n = self::number(number).unwrap_or_default();
        let mut told = Record::default();
        told.set("number", n.parse::<u64>().unwrap_or(0)).set("label", n.as_str());
        told.some("href", id.map(|id| format!("#{id}-{n}-item")));
        mark.set("codeCallout", told);
        out.extend([gap, mark]);
        pen = start + run.advance;
    }
}

pub(super) fn look(
    sheet: Sheet<'_>,
    placed: &PlacedLine,
    run: &GlyphRun,
    text: Option<&Text>,
    style: &ParagraphStyle,
) -> Record {
    let line = &placed.line;
    let mut out = Record::default();
    let base = &style.text;
    let span = run.span.and_then(|n| text?.spans.get(n as usize));
    // A named style with a weight of its own is no emphasis.
    let refers = |s: &Span| matches!(s.role, Inline::Reference(_));
    let told = |s: &Span| s.marks.bold || refers(s) && style.references.0;
    // Bold words in a text that is bold itself look like the rest of it.
    let bold = run.weight == base.weight && run.weight == base.bold_weight && span.is_some_and(told)
        || run.weight != base.weight
            && span.is_none_or(|s| s.marks.bold || run.weight == base.bold_weight && s.marks.character.is_none());
    // Letters without a slanted face are set in the bold one for emphasis.
    let other = style.emphasis != crate::Emphasis::Italic;
    let heavy = bold && run.weight != base.weight && (other || !run.italic && !base.italic);
    let heavy = heavy && span.is_some_and(|s| s.marks.italic && !s.marks.bold);
    let bold = bold && !heavy;
    // The slant of a named style is no emphasis either.
    let slanted = span.is_some_and(|s| !s.marks.italic && style.character(s).is_some_and(|c| c.italic));
    // Nor is an Arabic word that stands in a slanted text.
    let plain = |s: &Span| !s.marks.italic || style.emphasis != crate::Emphasis::Italic;
    let stands = base.italic && !run.italic && span.is_none_or(plain);
    let mut italic = heavy || run.italic != base.italic && !slanted && !stands;
    // Emphasis that is no slant is told by the marks of the author.
    if let Some(span) = span.filter(|_| other) {
        italic = span.marks.italic;
    }
    out.flag("bold", bold).flag("italic", italic);
    let mut ink = if bold {
        base.bold_color
    } else if italic {
        base.italic_color
    } else {
        base.color
    };
    if let Some(span) = span {
        out.flag("inserted", span.attrs.contains_key(crate::style::annotations::INSERTED));
        named(&mut out, sheet.book, span);
        if matches!(span.role, Inline::Reference(_)) {
            ink = base.reference_color;
        }
    }
    if let Some(text) = text {
        out.some("href", run.hyperlink(text));
    }
    // A joint or a tab has no ink, and no need of the face that knows it.
    let joint = |c| matches!(c, '\t' | '\u{2060}'..='\u{2064}' | '\u{feff}' | '\u{200b}'..='\u{200f}');
    let words = &line.text[run.text.clone()];
    let bare = run.font != run.asked && !words.is_empty() && words.chars().all(joint);
    let asked = bare.then(|| GlyphRun { font: run.asked, ..run.clone() });
    let shown = asked.as_ref().unwrap_or(run);
    let heavy = bold || italic && style.emphasis == crate::Emphasis::Bold;
    let weight = if heavy { base.bold_weight } else { base.weight };
    let inherits = || {
        span.is_none_or(|s| {
            !matches!(s.role, Inline::Code | Inline::Object(..) | Inline::Math(_))
                && style.character(s).is_none_or(|c| c.family.is_none())
        })
    };
    let named_face = span
        .and_then(|s| style.character(s))
        .and_then(|c| c.family.as_deref())
        .filter(|_| {
            base.fallback.is_empty()
                || !base
                    .fallback
                    .iter()
                    .any(|name| sheet.book.fonts().select(name, shown.weight, shown.italic).is_some())
        })
        .and_then(|name| super::block::requested_face(sheet.book, shown, name));
    if let Some(font) = named_face {
        out.set("fontString", font);
    } else if !faced(sheet.book, shown, base, weight, base.italic != (italic && !other), inherits) {
        out.set("fontString", face(sheet.book, shown));
    }
    let lowered = span.is_some_and(|s| s.script() == Some("sub"));
    if let Some(shift) = shifted(line, run, lowered) {
        out.set("script", if shift > 0. { "sub" } else { "sup" }).set("baselineShift", shift);
    }
    // The call of a line of ideographs can stand at the side of its characters.
    if !run.script_size
        && let Some(call) = span.filter(|s| matches!(s.role, Inline::Footnote(_)))
    {
        let (over, shift) = style.call_position(call);
        if !over && shift != 0. {
            out.set("baselineShift", shift);
        }
    }
    // A link in a named style has its colour.
    let dyed = span.is_some_and(|s| style.character(s).is_some_and(|c| c.color.is_some()));
    if run.color != ink && (!run.linked || dyed) {
        out.set("color", hex(run.color));
    }
    // The digits between ideographs are always shaped so. A wide space has
    // no ink that depends on it.
    let call = span.is_some_and(|s| matches!(s.role, Inline::Footnote(_) | Inline::Reference(_)));
    if let Some(script) = run.script_context.filter(|_| !line.cells && !call && !words.trim().is_empty()) {
        let script = if &script == b"Zyyy" { b"Hani" } else { &script };
        out.some("scriptContext", std::str::from_utf8(script).ok());
    }
    out.flag("rtl", run.rtl());
    // 1.x numbers the levels only in lines with letters that run the other way.
    if run.level > 1 && (style.rtl || line.runs.iter().any(GlyphRun::rtl)) {
        out.set("level", run.level);
    }
    out
}

fn named(out: &mut Record, book: &Snapshot, span: &Span) {
    match &span.role {
        Inline::Reference(key) => {
            if let Some((key, named)) = book.given_name(key) {
                out.set("refResourceId", key).set("refAnchor", true).some("refPageIndex", named.place.page);
                return;
            }
            let key = book.reference_key(key).unwrap_or(key);
            out.set("refResourceId", key);
            if !span.attrs.is_empty() {
                use crate::style::annotations::{REF_ANCHOR, REF_PAGE};
                out.flag("refAnchor", span.attrs.contains_key(REF_ANCHOR))
                    .some("refPageIndex", span.attrs.get(REF_PAGE).and_then(|v| v.parse::<usize>().ok()));
            }
            let place = book.reference_target(key).map(|t| &t.kind);
            if matches!(place, Some(ReferenceKind::Heading(_) | ReferenceKind::Anchor)) {
                out.set("refAnchor", true).some("refPageIndex", book.reference_location(key).map(|l| l.page));
            }
        }
        Inline::Footnote(key) => {
            out.set("footnoteId", key.as_ref());
        }
        _ => (),
    }
}

/// How far a raised or lowered run stands from the baseline of its line.
pub(super) fn shifted(line: &Line, run: &GlyphRun, lowered: bool) -> Option<f64> {
    let g = line.glyphs.get(run.glyphs.start).filter(|_| run.script_size)?;
    // On a vertical line the origin of a digit is at the side of its cell
    // or of its letters: there the shift comes from its size.
    let shift = if line.writing.vertical() {
        run.size / 0.583 * if lowered { 0.15 } else { -0.333 }
    } else {
        g.origin.y - line.baseline
    };
    Some(shift).filter(|n| *n != 0.)
}
