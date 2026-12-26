use super::{Record, Sheet, hex, rect, segment};
use crate::{
    Color, Inline, ParagraphStyle, Snapshot, WordDivision,
    markup::{Span, Text},
    vdt::{Fragment, GeneratedKind, LineRole, NoteCode, Page, PlacedLine, Role},
};
use serde_json::{Value, json};
use std::ops::Range;

/// The text of a block and the places where 1.x counts its characters in
/// another way: a printed reference or note call is one character there.
#[derive(Default)]
pub(super) struct Words<'a> {
    pub text: Option<&'a Text>,
    folds: Vec<Range<usize>>,
    /// The place of text that the book writes.
    pub made: Option<(Range<usize>, Made)>,
    /// The uses of the entries of the glossary, and what each one is.
    pub terms: Vec<(Range<usize>, Value)>,
}

/// Where the text that the book writes is said to come from.
#[derive(Clone, Copy)]
pub(super) enum Made {
    /// Every character.
    Whole(usize),
    /// Those that are not in the manuscript.
    Part(usize),
    /// The number of a note, of this length, and then its words.
    Note { start: usize, label: usize, words: usize },
}

impl<'a> Words<'a> {
    pub fn new(text: Option<&'a Text>) -> Self {
        let mut folds: Vec<Range<usize>> = vec![];
        let mut last: Option<&Span> = None;
        for span in text.iter().flat_map(|t| t.spans.iter()) {
            if !matches!(span.role, Inline::Reference(_) | Inline::Footnote(_)) || span.range.is_empty() {
                last = None;
                continue;
            }
            match folds.last_mut().filter(|_| last.is_some_and(|l| l.role == span.role)) {
                Some(fold) => fold.end = span.range.end,
                None => folds.push(span.range.clone()),
            }
            last = Some(span);
        }
        folds.retain(|f| f.len() > 1);
        Self { text, folds, made: None, terms: vec![] }
    }

    /// The offset of a boundary as 1.x counts it.
    pub fn plain(&self, at: usize) -> usize {
        let before = self.folds.iter().take_while(|f| f.start < at);
        at - before.map(|f| at.min(f.end) - f.start - 1).sum::<usize>()
    }

    /// Where each character comes from in the chapter. Those that the book
    /// adds have the place where it adds them.
    pub fn map(&self, prefix: usize, base: usize, made: Option<Made>) -> Vec<usize> {
        let Some(text) = self.text else { return vec![] };
        let at = |i: usize| match (made, text.original_range(i..i + 1)) {
            (Some(Made::Whole(place)), _) | (Some(Made::Part(place)), None) => place,
            (Some(Made::Note { start, label, words }), _) => {
                if i < label {
                    start
                } else {
                    words
                }
            }
            (_, own) => base + own.map_or(0, |r| r.start),
        };
        let mut folds = self.folds.iter().peekable();
        let mut out = vec![];
        let mut i = prefix;
        while i < text.units() {
            out.push(at(i));
            while folds.next_if(|f| f.end <= i).is_some() {}
            i = folds.peek().filter(|f| f.start == i).map_or(i + 1, |f| f.end);
        }
        out
    }
}

pub(super) fn divided(line: &crate::Line) -> Option<&'static str> {
    line.word_divided.map(|d| if d == WordDivision::Syllable { "syllable" } else { "character" })
}

pub(super) fn write(
    sheet: Sheet<'_>,
    f: &Fragment,
    placed: &PlacedLine,
    words: &Words<'_>,
    style: &ParagraphStyle,
) -> Value {
    let Sheet { book, axes, .. } = sheet;
    let line = &placed.line;
    let mut out = Record::default();
    let mut bounds = placed.exchange_bounds(axes);
    if let Some(row) = &line.listing {
        let end = |l: &std::sync::Arc<crate::Line>| {
            Some(l.offset - line.offset + l.runs.last().map(|r| r.start + r.advance)?)
        };
        let ends = row.callouts.iter().filter_map(end);
        bounds.width = ends.fold(bounds.width, f64::max);
    }
    out.set("text", book.exchange_line_text(f, placed)).set("bbox", rect(bounds));
    out.set("baseline", bounds.y + placed.exchange_baseline(book.fonts()));
    out.set("hyphenated", line.hyphenated);
    out.flag("hardHyphen", line.hard_hyphen && line.hyphenated).flag("repeatedHyphen", line.repeated_hyphen);
    let (segments, order) = segment::write(sheet, f, placed, words, style);
    out.set("segments", segments).some("order", order);
    let forced = placed.role == LineRole::Body && breaks(words.text, line.plain.end);
    out.set("isLastLine", line.last && !(forced && line.space_ratio.is_some())).flag("hardBreak", forced);
    out.some("justifiedSpaceRatio", line.space_ratio);
    let set = !line.tabs().is_empty() || line.listing.is_some();
    out.flag("ragged", line.ragged_space_ratio.is_some() || line.cjk_loose || set);
    out.flag("cjkLoose", line.cjk_loose).flag("cjkComposed", line.cells);
    out.some("raggedSpaceRatio", line.ragged_space_ratio);
    out.flag("wordOverflow", line.word_overflow).flag("numberOverflow", line.number_overflow);
    out.some("wordDivided", divided(line));
    if line.tracking != 0. {
        out.set("letterSpacing", line.tracking);
    }
    out.set("plainStart", words.plain(line.plain.start)).set("plainEnd", words.plain(line.plain.end));
    // Neither a line of fields nor one of code is stretched to the measure.
    out.flag("tabbed", !line.tabs().is_empty());
    if let Some((span, _)) = &words.made {
        // The lines that only leave room for a code follow the words.
        let blank = line.text.is_empty() && f.generated.as_ref().is_some_and(|g| g.code.is_some());
        out.set("sourceStart", if blank { span.end } else { span.start }).set("sourceEnd", span.end);
    } else if let Some(span) = book.exchange_line_source(f, placed).filter(|_| placed.role != LineRole::Marker) {
        out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
    }
    if let Some(row) = &line.listing {
        let mut row_ = Record::default();
        // The label of the rest of a row is the mark of its turn.
        let number = row.label.as_ref().filter(|_| row.number.is_some());
        row_.set("line", row.row).some("number", number.map(|l| l.text.trim().to_owned()));
        row_.flag("continued", row.continued).flag("wrapped", row.wrapped).flag("highlight", row.highlight.is_some());
        row_.flag("clipped", row.clipped.is_some());
        let callouts: Vec<u64> =
            row.callouts.iter().filter_map(segment::number).filter_map(|n| n.parse().ok()).collect();
        if !callouts.is_empty() {
            row_.set("callouts", callouts);
        }
        out.set("codeLine", row_);
    }
    if let Some(GeneratedKind::Index(entry)) = f.generated.as_ref().map(|g| &g.kind) {
        let first = entry.terms.iter().find(|t| line.plain.contains(&t.range.start));
        out.some("indexLevel", first.map(|t| t.level));
    }
    if placed.role == LineRole::Body {
        out.some(
            "measure",
            measure(
                sheet.page,
                f,
                placed,
                style,
                bounds.x,
                (book.block(f.block).is_some_and(|b| b.verse), axes.0[0] < 0.),
            ),
        );
    }
    if let Some(code) = f.generated.as_ref().and_then(|g| g.code.as_deref()) {
        if !line.text.is_empty() && line.measure < f.bounds.width - 0.01 {
            out.set("measure", json!({"x":bounds.x,"width":line.measure,"wrap":true}));
        }
        if f.first_line == 0 && f.lines.first().is_some_and(|l| std::ptr::eq(l, placed)) {
            let at = f.bounds.x + code.offset;
            // A mirrored page counts it from the other side.
            let dx = if axes.0[0] < 0. {
                axes.bounds(crate::Rect { x: at, width: code.side, ..f.bounds }).x - bounds.x
            } else {
                at - placed.bounds.x
            };
            out.set("qr", symbol(code, dx, style));
        }
    }
    match pair(book, f, placed, words) {
        Some(pair) => _ = out.set("verse", pair),
        None => _ = out.some("verseLine", verse(book, f, placed, words, style)),
    }
    drawings(&mut out, placed, underlined(book), style.text.color);
    out.into()
}

/// The author ends a line of the paragraph here.
fn breaks(text: Option<&Text>, at: usize) -> bool {
    text.is_some_and(|t| t.value.encode_utf16().nth(at) == Some(0x2028))
}

/// The code beside a note, from the start of its first line.
fn symbol(code: &NoteCode, dx: f64, style: &ParagraphStyle) -> Record {
    let size = code.symbol.size();
    let row = |y| (0..size).map(|x| if code.symbol.dark(x, y) { '1' } else { '0' }).collect::<String>();
    let mut out = Record::default();
    out.set("dx", dx).set("dy", 0).set("side", code.side).set("text", code.text.as_ref()).set("size", size);
    out.set("rows", (0..size).map(row).collect::<Vec<_>>());
    out.set("quietZone", code.quiet_zone).set("moduleSize", code.module_size);
    out.some("color", (code.color != style.text.color).then(|| hex(code.color)));
    out
}

/// The span of a line that is not set in the whole width of its paragraph,
/// or that starts at the other side of the page.
fn measure(
    page: &Page,
    f: &Fragment,
    placed: &PlacedLine,
    style: &ParagraphStyle,
    x: f64,
    (verse, mirrored): (bool, bool),
) -> Option<Value> {
    let line = &placed.line;
    if style.rtl != mirrored {
        return Some(json!({"x":x,"width":line.measure}));
    }
    let at = f.lines.iter().filter(|l| l.role == LineRole::Body).position(|l| std::ptr::eq(l, placed));
    let first = f.first_line == 0 && at == Some(0);
    // In a composed page only a frame that the text goes round narrows it.
    let whole = page.composed.as_ref().is_some_and(|c| !c.frames.iter().any(|b| b.pushes));
    if whole || verse || line.listing.is_some() || matches!(f.role, Role::Heading(_)) {
        return None;
    }
    if style.writing.vertical() && page.composed.is_none() {
        return None;
    }
    let cap = f.opening.as_ref().and_then(|o| o.initial.as_ref()).filter(|c| at.is_some_and(|n| n < c.sink));
    let room = cap.map_or(0., |c| c.room);
    let start = style.inset + room + if first { style.first_indent } else { style.indent };
    // Nor is the space after an initial that is a word of its own.
    let start = if first && cap.is_some() && line.offset - start < style.text.size { line.offset } else { start };
    let whole = f.bounds.width - start - style.end_inset.unwrap_or(style.inset);
    let short = !mirrored && (line.offset - start).abs() > 0.01 || (line.measure - whole).abs() > 0.01;
    short.then(|| json!({"x":x,"width":line.measure,"wrap":true}))
}

/// The line of a poem that is set in halves: which of its lines it is, and
/// whether it holds both halves, one of them, or a line that has no halves.
fn pair(book: &Snapshot, f: &Fragment, placed: &PlacedLine, words: &Words<'_>) -> Option<Value> {
    let model = book.block(f.block).filter(|b| b.verse)?.model.as_ref()?;
    let halves = &book.styles().settings["bodyText"]["verse"]["layout"];
    if model["paired"] != true && !(model["auto"] == true && halves == "bayt") {
        return None;
    }
    let at = placed.line.plain.start;
    let (mut start, mut bayt) = (0, 0);
    for row in words.text?.value.split('\n') {
        let written = row.split('\t').filter(|h| !h.trim().is_empty()).count();
        let end = start + row.encode_utf16().count();
        if at <= end {
            let first = row.split('\t').next().map_or(0, |h| h.encode_utf16().count());
            let part = match written {
                0 | 1 => "single",
                _ if placed.line.text.contains('\t') => "bayt",
                _ if at - start > first => "ajuz",
                _ => "sadr",
            };
            return Some(json!({"bayt":bayt,"part":part}));
        }
        bayt += usize::from(written > 0);
        start = end + 1;
    }
    None
}

/// The line of a poem that is set as it is written: its stanza, its place in
/// the poem, and where it starts.
fn verse(
    book: &Snapshot,
    f: &Fragment,
    placed: &PlacedLine,
    words: &Words<'_>,
    style: &ParagraphStyle,
) -> Option<Value> {
    let block = book.block(f.block).filter(|b| b.verse)?;
    let model = block.model.as_ref().filter(|m| m["paired"] == false)?;
    let row = |text: &Text, at: usize| {
        let units = text.value.encode_utf16().take(at);
        units.filter(|&c| c == u16::from(b'\n')).count()
    };
    let text = words.text?;
    let own = row(text, placed.line.plain.start);
    let mut before = 0;
    let mut id = f.block;
    while id.index > 0 {
        id.index -= 1;
        let Some(b) = book.block(id) else { break };
        let Some(m) = b.model.as_ref().filter(|_| b.verse) else { continue };
        if model["stanza"].as_u64() <= m["stanza"].as_u64() {
            break;
        }
        before += m["lines"].as_array().map_or(0, Vec::len);
        if m["stanza"] == 0 {
            break;
        }
    }
    let written = &model["lines"][own];
    let turned = |l: &PlacedLine| l.line.joined && !(written[1] == true && own > 0);
    let first = f.lines.iter().find(|l| std::ptr::eq(*l, placed)).is_none_or(|l| l.line.plain.start == 0)
        || row(text, placed.line.plain.start.saturating_sub(1)) != own;
    let turnover = !first && (turned(placed) || own == row(text, placed.line.plain.start - 1));
    let mut out = Record::default();
    out.set("stanza", model["stanza"].clone()).set("line", before + own).set("turnover", turnover);
    if first && (written[0].as_f64().is_some_and(|n| n > 0.) || written[1] == true) {
        // A line without an indent stands where the poem starts.
        let level = |l: &&PlacedLine| {
            let w = &model["lines"][row(text, l.line.plain.start)];
            w[0].as_f64() == Some(0.) && w[1] != true
        };
        let start = f.lines.iter().find(level).map_or(0., |l| l.line.offset);
        out.set("indent", placed.line.offset - start);
        out.flag("stepped", written[1] == true && own > 0);
    }
    let last = model["last"] != true && f.last && f.lines.last().is_some_and(|l| std::ptr::eq(l, placed));
    out.flag("stanzaEnd", last).flag("empty", written[2] == true);
    out.some("spaceRatio", segment::tightened(book, &placed.line, text, style));
    Some(out.into())
}

fn underlined(book: &Snapshot) -> bool {
    let line = book.styles().settings["links"]["style"]["underline"].as_str();
    matches!(line, Some("solid" | "dotted" | "dashed"))
}

/// The bands and the rules that go with the letters, from the start of the
/// line and from its baseline.
fn drawings(out: &mut Record, placed: &PlacedLine, underlined: bool, ink: Color) {
    use crate::LineMarkKind::{Emphasis, Highlight};
    let line = &placed.line;
    let base = line.baseline;
    let bands: Vec<_> = line
        .highlights()
        .iter()
        .filter(|m| m.kind == Highlight)
        .map(|m| {
            let b = m.bounds;
            json!({"x":b.x,"y":b.y - base,"width":b.width,"height":b.height,"color":hex(m.color),
                "radiusLeft":0,"radiusRight":0})
        })
        .collect();
    if !bands.is_empty() {
        out.set("highlights", bands);
    }
    let marks: Vec<_> = line
        .marks()
        .iter()
        .map(|m| {
            let b = m.bounds;
            let mut mark = Record::default();
            mark.set("x", b.x).set("y", b.center().y - base);
            // Without one it has the colour of the text.
            mark.some("color", (m.color != ink).then(|| hex(m.color)));
            if m.kind == Emphasis {
                mark.set("kind", "dot").set("size", b.height).set("thickness", m.stroke.unwrap_or(0.));
            } else {
                mark.set("kind", "line").set("length", b.width).set("thickness", m.stroke.unwrap_or(b.height));
            }
            mark.flag("underLink", m.linked);
            Value::from(mark)
        })
        .collect();
    if !marks.is_empty() {
        out.set("marks", marks);
    }
    // 1.x writes them only when the links of the book have a line of their own.
    let links: Vec<_> = line
        .link_underlines()
        .iter()
        .map(|u| json!({"x":u.start,"y":u.y - base,"length":u.length,"thickness":u.thickness}))
        .collect();
    if underlined && !links.is_empty() {
        out.set("linkUnderlines", links);
    }
}
