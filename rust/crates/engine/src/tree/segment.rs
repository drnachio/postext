//! The pieces of a line.
use super::{Record, Sheet, annotation::Marks, block::face, chip, font, hex, math};
use crate::paragraph::{Chip, chip::label_text, decor::marked_by_style, joins};
use crate::{
    GlyphRun, Inline, Line, ParagraphStyle, Snapshot, TabAlign,
    exercises::print::SLOT,
    markup::{Span, Text},
    style::annotations::{MARK, MARK_STYLE},
    vdt::{Fragment, GeneratedKind, LineRole, PlacedLine, ReferenceKind},
};
use serde_json::{Value, json};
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
        row: bool,
        marks: &Marks<'_>,
    ) -> Self {
        let mut out = Self { slack: 0., ratio: 1., own: vec![], label: None };
        if line.tracking != 0. {
            out.ratio = line.space_ratio.unwrap_or(1.);
            return out;
        }
        if line.space_ratio.is_none() && line.advance >= line.natural - 1e-6 {
            return out;
        }
        // The room after the head of an entry is justified as one more space.
        if row
            && let Some(ratio) = line.space_ratio.filter(|r| *r > 0.)
            && line.text.matches(LABEL_SPACE).count() == 1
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
            .filter(|r| !marks.folded(r))
            .map(|r| (r, line.text[r.text.clone()].matches(' ').count()))
            .filter(|(_, n)| *n > 0)
            .collect();
        let count: usize = spaced.iter().map(|(_, n)| n).sum();
        if count == 0 {
            return out;
        }
        out.slack = (line.natural - line.advance) / count as f64;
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
            let own = |r: &GlyphRun| Some((r.glyphs.start, natural_space(book, style, span(r), look(r))?));
            let own: Vec<_> = spaced.iter().filter_map(|(r, _)| own(r)).collect();
            if own.len() == spaced.len() {
                let room: f64 =
                    spaced.iter().zip(&own).map(|((r, n), (_, w))| painted(line, r, ' ') - w * *n as f64).sum();
                out.slack += room / count as f64;
                out.own = own;
            }
        }
        out
    }

    fn width(&self, run: &GlyphRun, painted: f64) -> f64 {
        match self.own.iter().find(|(at, _)| *at == run.glyphs.start) {
            Some((_, own)) => own + self.slack,
            None => painted / self.ratio + self.slack,
        }
    }
}

/// The width of a space in a paragraph, in an emphasis or in a named style.
fn natural_space(book: &Snapshot, style: &ParagraphStyle, span: Option<&Span>, look: (bool, bool)) -> Option<f64> {
    let named = span.and_then(|s| style.character(s));
    let (bold, italic) = look;
    let base = &style.text;
    let family = named.and_then(|n| n.family.as_deref()).unwrap_or(&base.family);
    let size = named.and_then(|n| n.size).map_or(base.size, |s| s.pixels(base.size));
    let weight = if bold { base.bold_weight } else { named.and_then(|n| n.weight).unwrap_or(base.weight) };
    let italic = italic || base.italic || named.is_some_and(|n| n.italic);
    let tracking = named.and_then(|n| n.tracking).map_or(base.tracking, |s| s.pixels(size));
    let more = named.and_then(|n| n.word_spacing).map_or(0., |s| s.pixels(size));
    let face = book.fonts().get(book.fonts().select(family, weight, italic)?)?.open().ok()?;
    let units = face.glyph_hor_advance(face.glyph_index(' ')?)?;
    Some(f64::from(units) * size / f64::from(face.units_per_em()) + tracking + base.word_spacing + more)
}

/// The room that the spaces of one kind take in a run.
fn painted(line: &Line, run: &GlyphRun, space: char) -> f64 {
    let mut at = line.text[..run.text.start].encode_utf16().count();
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
            own += natural_space(book, style, span, look)? * count as f64;
            set += painted(line, run, ' ');
        }
    }
    (own > 0. && set < own * (1. - 1e-4)).then(|| set / own)
}

/// The runs of a text that hold a stretch of it: a highlight, a line
/// through or under the words, and a named style.
pub(super) fn passages(out: &mut Record, text: &Text, range: Range<usize>, word: bool, style: &ParagraphStyle) {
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
    let mut passage = |key: &str, i: usize, same: &dyn Fn(&Span) -> bool, style: Option<&str>| {
        let (from, to) = (text.spans[start(i, same)].range.start, stop(i, same));
        let mut part = Record::default();
        part.set("id", start(i, same)).some("style", style);
        if style.is_some() {
            part.flag("start", from >= range.start).flag("end", to <= range.end);
        }
        if from > range.start || to < range.end {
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
    let (text, terms) = (words.text, &words.terms);
    let line = &placed.line;
    let code = line.listing.is_some();
    let made = f.generated.as_ref().map(|g| &g.kind);
    let entry = matches!(made, Some(GeneratedKind::BibliographyEntry(_)));
    let head = match made {
        Some(GeneratedKind::Index(e)) => e.head.as_ref().map_or(0, |h| h.encode_utf16().count()),
        _ => 0,
    };
    let row = matches!(made, Some(GeneratedKind::Glossary(_)));
    let mut runs: Vec<&GlyphRun> = line.runs.iter().collect();
    runs.sort_by_key(|r| (r.text.start, r.text.end));
    let marks = Marks::of(line, text, style);
    let spaces = Spaces::of(sheet.book, line, text, style, row, &marks);
    // The language that a container gives to its words.
    let passage = sheet.book.block(f.block).and_then(|b| b.language.as_deref()).filter(|l| {
        let own = made.is_none() && !code && !matches!(f.role, crate::vdt::Role::Note(_));
        own && !crate::language::tag::same(l, &sheet.book.styles().body.text.language)
    });
    let mut out: Vec<Record> = vec![];
    let mut pens = vec![];
    // The room at both sides of a leader is a space of its own.
    let mut edge: Option<(f64, bool)> = None;
    // A contents row ends with its page and its subtitle.
    let (tail, second) = match made {
        Some(GeneratedKind::Contents(e)) if e.level > 0 => {
            let units = |s: &str| 1 + s.encode_utf16().count();
            let end = text.map_or(usize::MAX, Text::units);
            let second = end.saturating_sub(e.subtitle.as_deref().map_or(0, units));
            let label = e.label.as_deref().filter(|s| !s.is_empty()).map_or(0, units);
            (second.saturating_sub(label), second)
        }
        _ => (usize::MAX, usize::MAX),
    };
    let mut code_box = None;
    let base = &style.text;
    let formatted =
        f.lines.iter().flat_map(|l| l.line.runs.iter()).any(|r| r.italic != base.italic || r.weight != base.weight);
    let parted = formatted && made.is_none();
    let verse = placed.role == LineRole::Body && sheet.book.block(f.block).is_some_and(|b| b.verse);
    let mut done = 0;
    for (n, &run) in runs.iter().enumerate() {
        if n < done {
            continue;
        }
        let end = if style.rtl { run.start } else { run.start + run.advance };
        // So is the one before the page of a contents row without a leader.
        let apart = |before: &GlyphRun| {
            let gap = line.text.get(before.text.end..run.text.start);
            matches!(made, Some(GeneratedKind::Contents(_)))
                && gap.is_some_and(|s| !s.is_empty() && s.trim().is_empty())
        };
        let apart = n > 0 && apart(runs[n - 1]);
        if let Some((from, _)) = edge.filter(|&(_, leader)| leader || apart || run.is_leader()) {
            let gap = if style.rtl { from - run.start - run.advance } else { run.start - from };
            if gap > 0.01 {
                let mut space = room(gap);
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
                segment.set("kind", "chip").set("text", line.exchange_code_text(i).unwrap_or_default());
                segment.set("width", example.frame.advance());
                segment.set("chip", chip::framed(sheet, &example.frame, Some((&**line, runs)), Some(style.text.color)));
                if let Some(text) = text {
                    let at = marks.plain(line.text[..example.text.start].encode_utf16().count());
                    let end = at + line.text[example.text.clone()].encode_utf16().count();
                    segment.some("href", run.hyperlink(text));
                    passages(&mut segment, text, at..end, true, style);
                }
                out.push(segment);
                pens.push(example.start);
            }
            continue;
        }
        // A folded note and a call over the line are one segment each.
        let whole = marks.stretch(&runs[n..]).map(|end| (marks.fold(sheet, &runs[n..n + end], style), end));
        if let Some((segment, end)) = whole.or_else(|| marks.call(sheet, placed, &runs[n..], style)) {
            done = n + end;
            let last = runs[done - 1];
            edge = Some((if style.rtl { last.start } else { last.start + last.advance }, false));
            out.push(segment);
            pens.push(run.start);
            continue;
        }
        let words = &line.text[run.text.clone()];
        let mut look = look(sheet, placed, run, text, style);
        // They have a face of their own, as the leader does.
        let mut at = line.text[..run.text.start].encode_utf16().count();
        let place = marks.plain(at);
        let leads = tail != usize::MAX && run.is_leader();
        if leads || place >= tail {
            let plain: &[&str] =
                if leads || place < second { &["bold", "italic", "rtl", "level"] } else { &["bold", "italic"] };
            for key in plain {
                look.0.remove(*key);
            }
            look.set("fontString", face(sheet.book, run)).set("color", hex(run.color));
        }
        // The letter above a group of the index has a face of its own.
        if head > line.plain.start && look.0.remove("bold").is_some() {
            look.set("fontString", face(sheet.book, run)).set("color", hex(run.color));
        }
        let glyphs = &line.glyphs[run.glyphs.clone()];
        if run.chip.is_some() || run.equation.is_some() || words.is_empty() {
            let mut segment = Record::default();
            segment.set("kind", "text").set("text", words).set("width", run.advance);
            segment.0.extend(look.0);
            if line.cells && run.space {
                // The room beside a character with marks, or between scripts.
                segment.0.retain(|key, _| key == "text" || key == "width");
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
            if let Some(equation) = &run.equation {
                segment.set("kind", "math").set("mathRender", math::write(equation));
                // The formula has no face of its own.
                segment.0.remove("fontString");
            }
            if let Some(chip) = &run.chip {
                chip::segment(&mut segment, sheet, chip, run.color);
                let place = chip.attrs.get(SLOT).zip(sheet.book.exercises().at(f.block));
                if let Some((label, (slot, e))) = segment.0.get_mut("chip").zip(place) {
                    label["exercise"] = json!({"ex":((f.block.chapter as u64) << 24) + e.id as u64,"slot":slot});
                }
                let span = run.span.and_then(|n| text?.spans.get(n as usize));
                let own = f.generated.is_none() && placed.role == LineRole::Body;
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
                let follows = n > 0 && runs[n - 1].is_leader() && (runs[n - 1].start - run.start).abs() > 1e-9;
                if let Some(before) = out.last_mut().filter(|_| follows) {
                    let text = pattern.unwrap_or(".").chars().cycle().take(count(before) + glyphs.len());
                    let width = before.0["width"].as_f64().unwrap_or_default() + run.advance;
                    before.set("text", text.collect::<String>()).set("width", width);
                    continue;
                }
                let text = pattern.unwrap_or(".").chars().cycle().take(glyphs.len());
                segment.set("leader", "text").set("text", text.collect::<String>());
            }
            out.push(segment);
            pens.push(run.start);
            continue;
        }
        if marks.adds(at) {
            let mut segment = Record::default();
            segment.set("kind", "text").set("text", words).set("width", run.advance).set("inserted", true);
            segment.0.extend(look.0);
            out.push(segment);
            pens.push(run.start);
            continue;
        }
        let mut start = at;
        let parts = marks.cut(words, at).into_iter().flat_map(|part| {
            let from = marks.plain(start);
            start += part.encode_utf16().count();
            pieces(part, from, text, entry || row, parted)
        });
        for piece in parts {
            let end = at + piece.encode_utf16().count();
            let own = glyphs.iter().filter(|g| (at..end).contains(&(g.cluster as usize)));
            let (mut width, mut pen) = (0., f64::INFINITY);
            for g in own {
                width += g.advance;
                pen = pen.min(g.pen);
            }
            // The stop that a tab leads to is where the next words start.
            if width == 0.
                && words.trim().is_empty()
                && let Some(next) = runs.get(n + 1).filter(|_| !style.rtl)
            {
                width = next.start - run.start;
            }
            let from = marks.plain(at);
            let kunten = marks.kunten(sheet, at, style);
            at = end;
            // A listing keeps its spaces within the words.
            let space = piece == " " && !code;
            // An em space parts a box from what follows it.
            let after = piece == "\u{2003}" && n > 0 && runs[n - 1].chip.is_some();
            let blank = space || after || piece == "\t" || row && piece == LABEL_SPACE;
            let mut segment = Record::default();
            segment.set("kind", if blank { "space" } else { "text" }).set("text", piece);
            let label = spaces.label.filter(|_| piece == LABEL_SPACE);
            segment.set("width", if space { spaces.width(run, width) } else { label.unwrap_or(width) });
            segment.0.extend(look.0.clone());
            if let Some(text) = text {
                let first = text.spans.iter().find(|s| s.range.contains(&from));
                if let Some(first) = first {
                    owned(&mut segment, sheet, (first, text), from..from + piece.encode_utf16().count(), style, parted);
                }
                passages(&mut segment, text, from..from + piece.encode_utf16().count(), !space, style);
            }
            if let Some(lang) = passage.filter(|_| !segment.0.contains_key("lang")) {
                segment.set("lang", lang);
            }
            if space {
                for key in ["href", "pageLink", "lang"] {
                    segment.0.remove(key);
                }
            }
            let stop = from + piece.encode_utf16().count();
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
            segment.flag("labelTab", piece == "\t" || entry && piece == LABEL_SPACE);
            if let Some(tab) = line.tabs().iter().find(|t| piece == "\t" && t.offset == from) {
                let align = match tab.align {
                    TabAlign::End => "end",
                    TabAlign::Center => "center",
                    TabAlign::Decimal => "decimal",
                    TabAlign::Start => "start",
                };
                segment.set("tab", json!({"align":align,"at":tab.at}));
            }
            out.push(segment);
            pens.push(pen);
        }
    }
    if verse && out.is_empty() {
        let mut blank = Record::default();
        blank.set("kind", "text").set("text", "").set("width", 0).set("inserted", true);
        out.push(blank);
    }
    callouts(&mut out, sheet, f, line);
    pens.resize(out.len(), f64::INFINITY);
    let mut order: Vec<_> = (0..out.len()).collect();
    if line.runs.iter().any(|r| r.level > 0) || sheet.axes.0[0] < 0. {
        order.sort_by(|&a, &b| pens[a].total_cmp(&pens[b]));
        // The page is mirrored: its lines are painted from their start.
        if sheet.axes.0[0] < 0. {
            order.reverse();
        }
    }
    let same = order.iter().enumerate().all(|(i, &n)| i == n);
    (out.into_iter().map(Value::from).collect(), (!same).then_some(order))
}

/// Where each character of a chip stands in the manuscript, from the start of
/// its mark. A label whose spaces are joined has no such places.
fn letters(book: &Snapshot, f: &Fragment, (text, span): (&Text, &Span), chip: &Chip) -> Option<Vec<usize>> {
    const OPEN: &str = ":chip[";
    let Inline::Object(_, label) = &span.role else { return None };
    if label.contains("  ") || label.chars().any(|c| c != ' ' && c.is_whitespace()) {
        return None;
    }
    let own = book.source_units(f.block, text.original_range(span.range.clone())?)?;
    let source = book.document().chapter(own.chapter)?.source.slice(own.bytes()).ok()?;
    source.strip_prefix(OPEN).filter(|s| s.starts_with(&**label))?;
    let start = OPEN.len() + label.len() - label.trim_start().len();
    let words = label_text(label);
    let places: Option<Vec<_>> = (0..words.units()).map(|i| Some(start + words.original(i)?)).collect();
    places.filter(|p| p.len() == chip.text().encode_utf16().count())
}

/// Between the number of an entry and its words.
const LABEL_SPACE: &str = "\u{2002}";

fn room(width: f64) -> Record {
    let mut out = Record::default();
    out.set("kind", "space").set("text", " ").set("width", width);
    out
}

/// The words of a run, its spaces, and the stretches of a word that lead to
/// different places or are in different languages.
fn pieces<'a>(words: &'a str, start: usize, text: Option<&Text>, entry: bool, formatted: bool) -> Vec<&'a str> {
    let stop = start + words.encode_utf16().count();
    let spans =
        || text.into_iter().flat_map(|t| t.spans.iter()).filter(|s| s.range.start < stop && s.range.end > start);
    let mut targets = spans().filter_map(Span::hyperlink);
    let first = targets.next();
    let several = targets.any(|l| Some(l) != first);
    // In a formatted text the stop after a citation is not part of its link.
    let cited = formatted && first.is_some_and(|l| l.starts_with("#ref-"));
    let belongs = |at: usize| {
        let span = spans().find(|s| s.range.contains(&at))?;
        Some((
            span.attrs.get("lang"),
            span.hyperlink().filter(|l| several || apart(l) || cited && l.starts_with("#ref-")),
        ))
    };
    // Such a space is a letter of the label of a reference.
    let joined = |at: usize| {
        let refers = |s: &&Span| matches!(s.role, Inline::Reference(_)) && s.range.contains(&at);
        let label = text.zip(spans().find(refers));
        label.is_some_and(|(t, s)| units(&t.value, s.range.clone()).is_some_and(|r| joins(&t.value[r], s, at)))
    };
    let mut out = vec![];
    let (mut from, mut at) = (0, start);
    let mut last = None;
    for (i, c) in words.char_indices() {
        let kind = match c {
            ' ' if !joined(at) => 1,
            '\u{2002}' if entry => 2,
            _ => 0,
        };
        let now = (kind, belongs(at));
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

/// Links from the index to a page.
const PAGE: &str = "#index-mark-";

/// True for the links that the book makes on its own words.
fn apart(link: &str) -> bool {
    link.starts_with(PAGE) || link.starts_with("#gls-")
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
    parted: bool,
) {
    out.some("lang", span.attrs.get("lang").map(String::as_str));
    // The words of a label after its first one.
    out.flag("refContinues", matches!(span.role, Inline::Reference(_)) && range.start > span.range.start);
    // What stands beside a number of the index is not part of it.
    let inner = out.0.get("href").and_then(Value::as_str).map(|l| parted && l.starts_with("#ref-") || apart(l));
    match (inner, span.hyperlink()) {
        (Some(_), Some(link)) => _ = out.set("href", link),
        (Some(true), None) => _ = out.0.remove("href"),
        _ => (),
    }
    let to_page = |v: &Value| v.as_str().is_some_and(|l| l.starts_with(PAGE));
    if out.0.get("href").is_some_and(to_page) {
        out.0.remove("href");
        out.some("pageLink", span.hyperlink().and_then(|l| sheet.book.reference_location(&l[1..])).map(|l| l.page));
    }
    let named = style.character(span);
    if let Some(words) = named.filter(|n| n.uppercase).and_then(|_| text.value.get(units(&text.value, range)?))
        && out.0["text"] != words
    {
        out.set("sourceText", words);
    }
    if let Some(tracking) = named.and_then(|n| n.tracking) {
        let size = named.and_then(|n| n.size).map_or(style.text.size, |s| s.pixels(style.text.size));
        out.set("tracking", tracking.pixels(size) - style.text.tracking);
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
    if line.text.is_empty() && !row.callouts.is_empty() {
        out.clear();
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
        chip::segment(&mut mark, sheet, chip, line.base_color);
        mark.set("kind", "text");
        let n = self::number(number).unwrap_or_default();
        mark.some("href", id.map(|id| format!("#{id}-{n}-item")));
        mark.set("codeCallout", json!({"number":n.parse::<u64>().unwrap_or(0),"label":n}));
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
    // The slant of a named style is no emphasis either.
    let slanted = span.is_some_and(|s| !s.marks.italic && style.character(s).is_some_and(|c| c.italic));
    let italic = run.italic != base.italic && !slanted;
    out.flag("bold", bold).flag("italic", italic);
    let mut ink = if bold {
        base.bold_color
    } else if italic {
        base.italic_color
    } else {
        base.color
    };
    if let Some(span) = span {
        named(&mut out, sheet.book, span);
        if matches!(span.role, Inline::Reference(_)) {
            ink = base.reference_color;
        }
    }
    if let Some(text) = text {
        out.some("href", run.hyperlink(text));
    }
    let own = face(sheet.book, run);
    let weight = if bold { base.bold_weight } else { base.weight };
    if own != font(&base.family, weight, base.italic != italic, base.size) {
        out.set("fontString", own);
    }
    if run.script_size
        && let Some(g) = line.glyphs.get(run.glyphs.start)
    {
        // On a vertical line the origin of a digit is at the side of its cell
        // or of its letters: there the shift comes from its size.
        let lowered = span.is_some_and(|s| matches!(&s.role, Inline::Mark(name) if name.as_ref() == "sub"));
        let shift = if line.writing.vertical() {
            run.size / 0.583 * if lowered { 0.15 } else { -0.333 }
        } else {
            g.origin.y - line.baseline
        };
        if shift != 0. {
            out.set("script", if shift > 0. { "sub" } else { "sup" }).set("baselineShift", shift);
        }
    }
    // A link in a named style has its colour.
    let dyed = span.is_some_and(|s| style.character(s).is_some_and(|c| c.color.is_some()));
    if run.color != ink && (!run.linked || dyed) {
        out.set("color", hex(run.color));
    }
    out.flag("rtl", run.rtl());
    if run.level > 1 {
        out.set("level", run.level);
    }
    out
}

fn named(out: &mut Record, book: &Snapshot, span: &Span) {
    match &span.role {
        Inline::Reference(key) => {
            let key = book.reference_key(key).unwrap_or(key);
            out.set("refResourceId", key);
            let place = book.reference_target(key).map(|t| &t.kind);
            out.flag("refAnchor", matches!(place, Some(ReferenceKind::Heading(_) | ReferenceKind::Anchor)));
        }
        Inline::Footnote(key) => {
            out.set("footnoteId", key.as_ref());
        }
        _ => (),
    }
}
