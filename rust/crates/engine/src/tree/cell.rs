//! What the composer of ideographs did to a piece of a line, the marks beside
//! its characters, its reading, and the letters of Arabic made longer.
use super::{Record, Sheet, block::face, hex, styled};
use crate::tree::value::{Value, json};
use crate::{
    GlyphRun, Inline, Line, ParagraphStyle,
    markup::Span,
    paragraph::{Cell, Reading, RubyPosition, decor::eastern, ruby_style},
    quality::vowel,
};
use crate::{source::byte_of, utf16::Utf16 as _};
use postext_measure::cjk::classes::upright_digit_candidates;

/// The room of the characters of a run and the place of their glyphs.
pub(super) fn write(out: &mut Record, run: &GlyphRun) {
    ink(out, run);
    let cell = run.cell;
    if cell.tracking != 0. {
        let own = out.0.get("tracking").and_then(Value::as_f64).unwrap_or_default();
        out.set("tracking", own + f64::from(cell.tracking));
    }
    out.flag("hangs", cell.has(Cell::HANGS));
}

/// Positioned ink is shared by body text and design text.
pub(super) fn ink(out: &mut Record, run: &GlyphRun) {
    let cell = run.cell;
    // The call of a note has a cell of its own, but it is no digit of the text.
    out.flag("tcy", cell.has(Cell::COMBINED) && !run.script_size);
    out.some("inkOffset", cell.has(Cell::PLACED).then_some(cell.ink));
    out.some("inkScale", cell.has(Cell::STRETCHED).then_some(run.scale.x));
    if cell.has(Cell::SHIFTED) {
        out.set("baselineShift", cell.shift);
    }
}

/// How the author turned characters. Only a vertical line shows it.
pub(super) fn turned(out: &mut Record, line: &Line, span: &Span) {
    let Inline::Mark(name) = &span.role else { return };
    match name.as_ref() {
        "tcy" if line.writing.vertical() => _ = out.set("tcy", true),
        way @ ("upright" | "sideways") => _ = out.set("orientation", way),
        _ => (),
    }
}

/// The numbers of `piece` with up to `limit` digits, apart from the words
/// that they touch.
pub(super) fn numbers(piece: &str, limit: u8) -> impl Iterator<Item = &str> {
    let digits = limit > 0 && piece.bytes().any(|b| b.is_ascii_digit());
    let units: Vec<u16> = if digits { piece.encode_utf16().collect() } else { vec![] };
    let mut cuts = vec![];
    for (at, len) in upright_digit_candidates(&units, limit) {
        cuts.extend([at, at + usize::from(len)].into_iter().filter_map(|unit| byte_of(piece, unit)));
    }
    cuts.push(piece.len());
    let mut from = 0;
    cuts.into_iter().filter_map(move |to| {
        let part = &piece[from..to];
        from = to;
        (!part.is_empty() || piece.is_empty()).then_some(part)
    })
}

/// A short number among the words of a vertical line that lie on their side
/// lies as they do. Its segment read alone would stand upright.
pub(super) fn laid(out: &mut Record, run: &GlyphRun, words: &str, limit: u8) {
    let number = !words.is_empty() && words.len() <= usize::from(limit) && words.bytes().all(|b| b.is_ascii_digit());
    let own = ["orientation", "tcy", "script", "refResourceId"].iter().any(|k| out.0.contains_key(k));
    if number && !own && !run.cell.has(Cell::COMBINED) {
        out.set("orientation", "sideways");
    }
}

/// The marks that stand beside the characters of a run.
pub(super) fn beside(out: &mut Record, run: &GlyphRun, words: &str) {
    let Some(look) = run.decor.as_ref().and_then(|d| d.look.as_ref()) else { return };
    let at = |over: bool| if over { "over" } else { "under" };
    let mut marks = Record::default();
    if let Some(dots) = look.dots.as_ref().filter(|d| !d.eastern || words.chars().any(eastern)) {
        let fill = if dots.open { "open" } else { "filled" };
        marks.set("dots", json!({"style":dots.shape.name(),"fill":fill,"position":at(dots.over)}));
    }
    marks.some("properName", look.name).some("bookTitle", look.title);
    if let Some(side) = &look.side {
        marks.set("sideline", json!({"id":side.id,"style":side.shape.name(),"position":at(side.over)}));
    }
    if !marks.0.is_empty() {
        out.set("cjkMarks", marks);
    }
}

/// The reading of the characters of a segment.
pub(super) fn ruby(
    sheet: Sheet<'_>,
    reading: &Reading,
    style: &ParagraphStyle,
    span: Option<&crate::markup::Span>,
) -> Record {
    let mut out = Record::default();
    out.set("text", reading.text.as_ref());
    let own = ruby_style(style, "ruby").ok().map(|s| s.text);
    if let Some(t) = &own {
        out.set("fontString", styled(sheet.book, t, t.weight, t.italic, t.size));
        // A colour of the settings is told even when it is that of the text.
        let asked = [&style.cjk["ruby"]["color"], &style.cjk["annotationColor"]];
        out.some("color", asked.iter().any(|c| !c.is_null()).then(|| hex(t.color)));
    }
    if let Some(span) = span {
        use crate::style::annotations::{READING_FONT, READING_INK};
        if let Some(font) = span.attrs.get(READING_FONT) {
            out.set("fontString", font);
        }
        if let Some(color) = span.attrs.get(READING_INK) {
            out.set("color", color);
        }
    }
    out.set("baseWidth", reading.exchange_base_width).set("rtWidth", reading.reading_width);
    let side = match reading.position {
        RubyPosition::Over => "over",
        RubyPosition::Under => "under",
        RubyPosition::Right => "right",
    };
    out.set("position", side).flag("group", reading.group);
    out.some("id", reading.japanese.then_some(reading.id)).flag("jukugo", reading.jukugo);
    let runs = reading.runs.iter().map(|r| {
        let mut run = Record::default();
        run.set("text", r.line.text.as_ref()).set("dx", r.dx).set("dy", r.dy);
        run.some("fontString", r.line.runs.first().map(|g| face(sheet.book, g))).flag("upright", r.upright);
        Value::from(run)
    });
    out.set("runs", runs.collect::<Vec<_>>());
    out
}

/// A piece of the text with the signs that make its letters longer, and the
/// places of these. `at` is where it stands in the line.
pub(crate) fn lengthened(line: &Line, piece: &str, at: usize) -> Option<(String, Vec<usize>)> {
    let end = at + piece.utf16_len();
    let own: Vec<_> =
        line.kashida.iter().flat_map(|k| k.iter()).map(|&k| k as usize).filter(|k| *k > at && *k <= end).collect();
    if own.is_empty() {
        return None;
    }
    let (mut text, mut unit, mut signs) =
        (String::with_capacity(piece.len() + 2 * own.len()), at, own.iter().peekable());
    for c in piece.chars() {
        while signs.next_if(|k| **k <= unit).is_some() {
            text.push('\u{640}');
        }
        text.push(c);
        unit += c.len_utf16();
    }
    text.extend(signs.map(|_| '\u{640}'));
    Some((text, own.iter().enumerate().map(|(n, k)| k - at + n).collect()))
}

/// Whether the word of a run has a vowel mark, also in a part of it with
/// another style.
fn vocalised(line: &str, run: std::ops::Range<usize>) -> bool {
    let joins = |c: char| c.is_alphabetic() || vowel(c);
    let own = &line[run.clone()];
    let (mut from, mut to) = (run.start, run.end);
    if own.starts_with(joins) {
        from = line[..from].trim_end_matches(joins).len();
    }
    if own.ends_with(joins) {
        to = line.len() - line[to..].trim_start_matches(joins).len();
    }
    line[from..to].chars().any(vowel)
}

/// How far the words with vowel marks reach over and under the baseline.
pub(super) fn vowels(line: &Line) -> Option<Value> {
    if line.writing.vertical() || !line.text.chars().any(vowel) {
        return None;
    }
    let mut reach = [0f64; 2];
    // A word is what stands between two spaces in one style, also when its
    // signs come from another font.
    let whole = |run: &GlyphRun| {
        let mut word = run.text.clone();
        let own = || line.runs.iter().filter(|r| !r.space && r.span == run.span);
        while let Some(next) = own().find(|r| r.text.start == word.end && !r.text.is_empty()) {
            word.end = next.text.end;
        }
        while let Some(last) = own().find(|r| r.text.end == word.start && !r.text.is_empty()) {
            word.start = last.text.start;
        }
        word
    };
    for run in line.runs.iter() {
        if let Some(ink) = run.ink.filter(|_| vocalised(&line.text, whole(run))) {
            reach = [reach[0].max(line.baseline - ink.y), reach[1].max(ink.bottom() - line.baseline)];
        }
    }
    let round = |n: f64| (n * 1000. - 1e-6).round() / 1000.; // Half of a thousandth goes down, as in 1.x.
    (reach != [0.; 2]).then(|| json!({"above":round(reach[0]),"below":round(reach[1])}))
}
