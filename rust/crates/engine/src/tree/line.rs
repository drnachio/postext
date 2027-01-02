use super::{Record, Sheet, cell, decor, hex, rect, segment};
use crate::tree::value::{Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    Inline, ParagraphStyle, Snapshot, SourceRange, WordDivision,
    markup::{Span, Text},
    vdt::{Fragment, GeneratedKind, LineRole, NoteCode, Page, PlacedLine, Role},
};
use std::ops::Range;

/// The text of a block and the places where 1.x counts its characters in
/// another way: a printed reference or note call is one character there.
#[derive(Default)]
pub(super) struct Words<'a> {
    pub text: Option<&'a Text>,
    pub unplaced: Option<crate::paragraph::Objects<'a>>,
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
    /// A number and title preceding the exercise's own instruction.
    Instruction(usize),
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
        Self { text, folds, ..Self::default() }
    }

    /// A slot containing resolved text counts every printed character of
    /// a reference. Ordinary flow uses one character for the entire call.
    pub fn expanded(text: &'a Text) -> Self {
        Self { text: Some(text), ..Self::default() }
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
            (Some(Made::Instruction(place)), Some(source)) if source.is_empty() => place,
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
        let mut out = Vec::with_capacity(text.units().saturating_sub(prefix));
        let mut i = prefix;
        while i < text.units() {
            while folds.next_if(|f| f.end <= i).is_some() {}
            let direct = text.direct(i).filter(|_| matches!(made, None | Some(Made::Part(_) | Made::Instruction(_))));
            if let Some((from, count)) = direct {
                let end = folds.peek().map_or(i + count, |f| f.start.min(i + count));
                if end > i {
                    out.extend((from..from + end - i).map(|n| base + n));
                    i = end;
                    continue;
                }
            }
            out.push(at(i));
            i = folds.peek().filter(|f| f.start == i).map_or(i + 1, |f| f.end);
        }
        out
    }
}

/// The space between two paragraphs of a quotation stands where the first one
/// ends, not in the empty line that parts them.
pub(super) fn quoted(map: &mut [usize], book: &Snapshot, span: SourceRange) {
    let source = book.document().chapter(span.chapter).and_then(|c| c.source.slice(span.bytes()).ok());
    let source: Vec<u16> = source.unwrap_or_default().encode_utf16().collect();
    let stop = |from: usize| source.iter().skip(from).position(|&c| c == u16::from(b'\n')).map(|n| from + n);
    let empty = |at: usize| {
        // The space can stand at either end of the empty line.
        let start = source[..at].iter().rposition(|&c| c == u16::from(b'\n')).map_or(0, |n| n + 1);
        let line = &source[start..stop(at).unwrap_or(source.len())];
        let (first, rest) = line.split_first()?;
        (*first == u16::from(b'>') && String::from_utf16_lossy(rest).trim().is_empty()).then_some(())
    };
    for i in 1..map.len() {
        let place = |n: usize| map[n].checked_sub(span.start.utf16).filter(|&at| at < source.len());
        if let (Some(before), Some(at)) = (place(i - 1), place(i))
            && empty(at).is_some()
            && let Some(end) = stop(before).filter(|&end| end < at)
        {
            map[i] = span.start.utf16 + end;
        }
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
    if line.is_on_path() {
        out.set("textPath", super::path_text::write(book, line));
    }
    out.set("baseline", bounds.y + placed.exchange_baseline(book.fonts()));
    content(&mut out, sheet, f, placed, words, style);
    out.set("plainStart", words.plain(line.plain.start)).set("plainEnd", words.plain(line.plain.end));
    if let Some(spaces) = line.hanging_spaces.as_deref() {
        out.set("hangingSpaces", json!({"count":spaces.source.len(),"advance":spaces.advance}));
    }
    out.flag("tabbed", !line.tabs().is_empty());
    if let Some((span, made)) = &words.made {
        // The lines that only leave room for a code follow the words.
        let blank = line.text.is_empty() && f.generated.as_ref().is_some_and(|g| g.code.is_some());
        let (mut from, mut to) = (if blank { span.end } else { span.start }, span.end);
        if let Made::Note { label, words: own, .. } = *made
            && !blank
        {
            // Each line of a note, from its first character to the next line.
            let units = words.text.map_or(0, |t| t.units());
            let at = |i: usize| if i < label.max(1) { span.start } else { own };
            from = at(line.plain.start);
            if line.plain.end < units {
                to = at(line.plain.end);
            }
        }
        out.set("sourceStart", from).set("sourceEnd", to);
    } else if let Some(span) = book.exchange_line_source(f, placed).filter(|_| placed.role != LineRole::Marker) {
        // A line that starts with the title, after those of its number, has
        // the marks of the heading.
        let mut start = span.start.utf16;
        if matches!(f.role, Role::Heading(_))
            && let Some(own) = book.source(f.block).map(|s| s.start.utf16)
            && start > own
            && let Some(at) = f.lines.iter().position(|l| std::ptr::eq(l, placed))
            && let Some(before) = at.checked_sub(1).map(|n| &f.lines[n]).filter(|l| l.role == placed.role)
            && book.exchange_line_source(f, before).is_some_and(|s| s.end.utf16 == own)
        {
            start = own;
        }
        out.set("sourceStart", start).set("sourceEnd", span.end.utf16);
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
    decor::write(&mut out, sheet, placed, words.text, style.text.color);
    if let Some(text) = words.text.filter(|_| line.text.contains('\u{a0}')) {
        patterned(&mut out, line, text);
    }
    out.into()
}

/// The blanks in the call or in the number of a note, which the line holds
/// together, are written as in their pattern.
fn patterned(out: &mut Record, line: &crate::Line, text: &Text) {
    let call = |r: &&crate::GlyphRun| {
        let span = r.span.and_then(|n| text.spans.get(n as usize));
        span.is_some_and(|s| matches!(s.role, Inline::Footnote(_)) || text.numbered(s.range.start))
    };
    let held: Vec<_> = line.runs.iter().filter(call).map(|r| r.text.clone()).collect();
    let own = |(at, c): (usize, char)| c == '\u{a0}' && held.iter().any(|r| r.contains(&at));
    let places: Vec<bool> = line.text.char_indices().map(own).collect();
    let words = out.0["text"].as_str().unwrap_or_default();
    let words = words.chars().enumerate().map(|(i, c)| if places.get(i) == Some(&true) { ' ' } else { c });
    out.set("text", words.collect::<String>());
    for s in out.0["segments"].as_array_mut().into_iter().flatten() {
        let blank = s["kind"] == "space" && s["text"] == "\u{a0}";
        if let Some(text) = s["text"].as_str().filter(|_| blank || s.get("footnoteId").is_some()) {
            s["text"] = text.replace('\u{a0}', " ").into();
        }
    }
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
    if style.rtl != mirrored && !style.writing.vertical() {
        return Some(json!({"x":x,"width":line.measure}));
    }
    let at = f.lines.iter().filter(|l| l.role == LineRole::Body).position(|l| std::ptr::eq(l, placed));
    let first = f.first_line == 0 && at == Some(0);
    // In a composed page only a frame that the text goes round narrows it.
    let whole = page.composed.as_ref().is_some_and(|c| !c.frames.iter().any(|b| b.pushes));
    let titled = matches!(f.role, Role::Heading(_)) && page.composed.is_none();
    if whole || verse || line.listing.is_some() || titled {
        return None;
    }
    if style.writing.vertical() && page.composed.is_none() {
        return None;
    }
    let cap = f.opening.as_ref().and_then(|o| o.initial.as_ref()).filter(|c| at.is_some_and(|n| n < c.sink));
    let room = cap.map_or(0., |c| c.room);
    let extent = if style.writing.vertical() { f.bounds.height } else { f.bounds.width };
    let start = style.inset + room + style.line_indent(first, extent);
    // Nor is the space after an initial that is a word of its own.
    let start = if first && cap.is_some() && line.offset - start < style.text.size { line.offset } else { start };
    let whole = extent - start - style.end_inset.unwrap_or(style.inset);
    // The blank half of an opening bracket hangs in the indent.
    let bracket = line.text.starts_with(['「', '『', '（', '〈', '《', '【', '〔', '［', '｛', '〖', '〘', '“', '‘']);
    let hung = start - line.offset;
    // The line may have that half as well.
    let own = [whole, whole + hung].iter().any(|w| (line.measure - w).abs() < 0.01);
    if bracket && hung > 0. && hung < style.text.size && own {
        return None;
    }
    let moved = if line.cells { line.offset - start } else { (line.offset - start).abs() };
    let short = !mirrored && moved > 0.01 || (line.measure - whole).abs() > 0.01;
    // Beside an initial that fills the measure there is none.
    let short = short && (cap.is_none() || line.measure > 0.01);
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
        let end = start + row.utf16_len();
        if at <= end {
            let first = row.split('\t').next().map_or(0, |h| h.utf16_len());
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
    let block = book.block(f.block).filter(|b| b.verse && placed.role == LineRole::Body)?;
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
        // A line without an indent stands where the poem starts. The rest of
        // one that turned over in the column before stands further in.
        let level = |l: &&PlacedLine| {
            let start = l.line.plain.start;
            let own = row(text, start);
            let w = &model["lines"][own];
            w[0].as_f64() == Some(0.) && w[1] != true && (start == 0 || row(text, start - 1) != own)
        };
        let edge = |l: &PlacedLine| if style.rtl { -l.line.offset - l.line.advance } else { l.line.offset };
        let stepped = written[1] == true && own > 0;
        // The part of a stanza in a frame may have no such line.
        let step = crate::layout::Verse::resolve(book.styles(), block, style).and_then(|v| match v.settings {
            crate::paragraph::verse::VerseSettings::Lines(s) => Some(s.indent_step),
            _ => None,
        });
        let base = f.lines.iter().find(level).map(edge);
        let indent = match (base, step, written[0].as_f64()) {
            (None, Some(step), Some(n)) if written[1] != true => n * step,
            _ => edge(placed) - base.unwrap_or(0.),
        };
        out.set("indent", indent).flag("stepped", stepped);
    }
    let last = model["last"] != true && f.last && f.lines.last().is_some_and(|l| std::ptr::eq(l, placed));
    out.flag("stanzaEnd", last).flag("empty", written[2] == true);
    out.some("spaceRatio", segment::tightened(book, &placed.line, text, style));
    Some(out.into())
}

/// The same logical segments and line properties before or after placement.
pub(super) fn content(
    out: &mut Record,
    sheet: Sheet<'_>,
    f: &Fragment,
    placed: &PlacedLine,
    words: &Words<'_>,
    style: &ParagraphStyle,
) {
    let line = &placed.line;
    out.set("hyphenated", line.hyphenated);
    out.flag("hardHyphen", line.hard_hyphen && line.hyphenated).flag("repeatedHyphen", line.repeated_hyphen);
    out.flag("givenBreakHyphen", line.given_hyphen);
    let (segments, order) = segment::write(sheet, f, placed, words, style);
    out.set("segments", segments).some("order", order);
    let forced = placed.role == LineRole::Body && breaks(words.text, line.plain.end);
    // Each line of the words under a title of the contents ends by itself.
    let under = match f.generated.as_ref().map(|g| &g.kind) {
        Some(GeneratedKind::Contents(e)) => e.subtitle.as_deref().map_or(0, |s| s.utf16_len()),
        _ => 0,
    };
    let under = under > 0 && words.text.is_some_and(|t| line.plain.end + 1 + under >= t.units());
    out.set("isLastLine", line.last && !(forced && line.space_ratio.is_some()) || under).flag("hardBreak", forced);
    out.some("justifiedSpaceRatio", line.space_ratio);
    let set = !line.tabs().is_empty() && style.align == crate::Alignment::Justify || line.listing.is_some();
    out.flag("ragged", line.ragged_space_ratio.is_some() || line.cjk_loose || set);
    out.flag("cjkLoose", line.cjk_loose).flag("cjkComposed", line.cells);
    out.some("raggedSpaceRatio", line.ragged_space_ratio);
    out.flag("wordOverflow", line.word_overflow).flag("numberOverflow", line.number_overflow);
    out.some("wordDivided", divided(line));
    out.some("kashida", line.kashida.as_ref().map(|k| k.len())).some("markInk", cell::vowels(line));
    if line.tracking != 0. {
        out.set("letterSpacing", line.tracking);
    }
}
