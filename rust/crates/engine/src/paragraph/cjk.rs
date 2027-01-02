//! CJK punctuation, kinsoku, grid and vertical runs. The shared solver
//! already computes the final inline advance including automatic gaps.
pub(super) mod division;
mod labels;
use super::ink::{Context, Ink, LineSpec, Piece};
use super::{Cell, Line, Widths};
use crate::{Alignment, ParagraphStyle, Result, Typesetter};
use postext_measure::cjk::{CJK_EMPTY_SENTINEL, layout::*, units::ORIENT_NONE};
use postext_measure::{
    CjkComposer, CjkCompositionCfg, CjkDashMetrics, CjkHanging, CjkLineBreakLevel, CjkParaStartBracket, CjkParams,
    CjkPunctWidth, CjkRegion, CjkRouteMode, CjkSpanIn,
};
use postext_shaping::Direction;
use std::sync::Arc;
use unicode_script::{Script, UnicodeScript};

pub(super) fn region(style: &ParagraphStyle) -> CjkRegion {
    let cjk = &style.cjk;
    let vertical = style.writing.vertical().then(|| cjk["verticalRegion"].as_str()).flatten();
    named_region(vertical.or_else(|| cjk["region"].as_str()))
}

fn named_region(region: Option<&str>) -> CjkRegion {
    match region {
        Some("japan" | "ja") => CjkRegion::Japan,
        Some("taiwan") => CjkRegion::Taiwan,
        Some("hongkong" | "hong-kong" | "hongKong") => CjkRegion::HongKong,
        _ => CjkRegion::Mainland,
    }
}

pub(crate) fn upright_digits(style: &ParagraphStyle) -> u8 {
    style.cjk["uprightDigits"].as_u64().unwrap_or(2).min(4) as u8
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    Words,
    /// A plain word with shared punctuation. It needs CJK breaks only
    /// if its measurements send it through the formatted word breaker.
    Mixed,
    Quoted,
    Cells,
}

// A passage quoting a few CJK characters still breaks at its words.
// A word space is a run that touches no CJK cell. Web spaces adjacent
// to such cells are part of the CJK composer's spacing rules.
pub(super) fn route(text: &str, style: &ParagraphStyle, plain: bool) -> Route {
    // A row of dashes alone is one rule in Chinese and Japanese.
    let row = text.trim();
    if style.fallback_script == Some(*b"Hani")
        && row.chars().nth(1).is_some()
        && (row.chars().all(|c| c == '\u{2014}') || row.chars().all(|c| c == '\u{2015}'))
    {
        return Route::Cells;
    }
    route_for(text, style.writing.vertical(), style.rtl, plain)
}

/// The same language and spacing classifier governs unbounded design lines.
pub fn design_cells(text: &str, vertical: bool) -> bool {
    route_for(text, vertical, false, false) == Route::Cells
}

fn route_for(text: &str, vertical: bool, rtl: bool, plain: bool) -> Route {
    use postext_measure::cjk::classes::is_cjk_code_point;
    use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
    if text.is_ascii() || !text.chars().any(|c| c >= '\u{1100}' && is_cjk_code_point(c as u32, false)) {
        return Route::Words;
    }
    let mut letters = 0;
    let mut spaces = 0;
    let mut pending = false;
    let mut last_cjk = false;
    let mut sequence = false;
    let mut previous_cjk = false;
    let mut quoted = false;
    let (mut wide, mut mark) = (false, false);
    for c in text.chars() {
        if super::canvas::ideograph(c) {
            wide = true;
            quoted |= mark;
            letters += 1;
            sequence |= previous_cjk;
            (previous_cjk, pending, last_cjk) = (true, false, true);
            continue;
        }
        if c.is_ascii_whitespace() {
            pending = true;
            (wide, mark) = (false, false);
            previous_cjk = false;
            continue;
        }
        if !c.is_ascii() && c.general_category_group() == GeneralCategoryGroup::Mark {
            continue;
        }
        let cp = c as u32;
        let cjk = !c.is_ascii() && is_cjk_code_point(cp, false);
        if !quoted && !c.is_ascii() {
            wide |= cjk;
            mark |= !cjk && postext_measure::cjk::classes::is_cjk_grapheme(cp, false);
            quoted = wide && mark;
        }
        let hangul = cjk && !vertical && c.script() == Script::Hangul;
        let cell = cjk && !hangul;
        if cell
            && (matches!(
                c.script(),
                Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul | Script::Bopomofo
            ) || matches!(cp, 0x3005..=0x3007 | 0x30fc..=0x30ff | 0xff66..=0xff9f))
        {
            letters += 1;
        }
        if pending && !last_cjk && !cell {
            spaces += 1;
        }
        sequence |= cjk && previous_cjk;
        previous_cjk = cjk;
        pending = false;
        last_cjk = cell;
    }
    if pending && !last_cjk {
        spaces += 1;
    }
    // Cell advances and kinsoku depend on the script mix. The line
    // direction is resolved after the composer chooses those breaks.
    if letters > spaces {
        Route::Cells
    } else if sequence || !plain || vertical || rtl {
        Route::Quoted
    } else if quoted {
        Route::Mixed
    } else {
        // The horizontal plain breaker leaves isolated characters
        // inside a word (e.g. 第12回) together.
        Route::Words
    }
}

fn level(style: &ParagraphStyle) -> CjkLineBreakLevel {
    match style.cjk["lineBreak"].as_str() {
        Some("none") => CjkLineBreakLevel::None,
        Some("basic") => CjkLineBreakLevel::Basic,
        Some("strict") => CjkLineBreakLevel::Strict,
        Some("ja-strict") => CjkLineBreakLevel::JaStrict,
        Some("ja-very-strict") => CjkLineBreakLevel::JaVeryStrict,
        Some("ja-loose") => CjkLineBreakLevel::JaLoose,
        _ => CjkLineBreakLevel::Gb,
    }
}

/// Whether a line never ends between two letters, as in Korean.
pub(super) fn keeps_words(style: &ParagraphStyle) -> bool {
    style.cjk["wordBreak"] == "keep-all" || style.cjk["keepAll"] == true
}

// A word that quotes CJK can offer a break at a typographic mark
// such as ” even when the characters on either side are Western.
// Only the word in this style run counts. Cache its range so a row
// of punctuation costs one scan for the whole word.
#[derive(Default)]
struct QuotedWord {
    units: std::ops::Range<usize>,
    wide: bool,
}

impl QuotedWord {
    fn mark(
        &mut self,
        input: &super::Input,
        at: usize,
        end: usize,
        cp: u32,
        previous: Option<u32>,
        enclosed: bool,
    ) -> bool {
        use postext_measure::cjk::classes::{is_cjk_grapheme, is_word_inner_mark};
        use postext_measure::rich::tokenize::is_breaking_space_u16;
        if !is_cjk_grapheme(cp, enclosed) {
            return false;
        }
        let text = &input.units;
        if !self.units.contains(&at) {
            let i = input.spans.partition_point(|s| (s.start + s.len) as usize <= at);
            let Some(span) = input.spans.get(i) else { return false };
            let stop = |u: &u16| *u == 0xfffc || is_breaking_space_u16(*u);
            let start = span.start as usize;
            let limit = (span.start + span.len) as usize;
            if at < start || end > limit {
                return false;
            }
            let a = text[start..at].iter().rposition(stop).map_or(start, |n| start + n + 1);
            let b = text[end..limit].iter().position(stop).map_or(limit, |n| end + n);
            self.units = a..b;
            self.wide = super::script::ideographic(&text[a..b]);
        }
        if !self.wide || end > self.units.end {
            return false;
        }
        let prev = previous.filter(|_| at > self.units.start);
        let next = char::decode_utf16(text[end..self.units.end].iter().copied()).next().and_then(|v| v.ok());
        !is_word_inner_mark(cp, prev, next.map(u32::from), enclosed)
    }
}

/// In a paragraph that quotes CJK text, let the ordinary word
/// solver break between cells under the same punctuation rules as
/// the CJK composer. An orientation change alone is not a break.
pub(super) fn quote_breaks(input: &mut super::Input, style: &ParagraphStyle) {
    use postext_measure::cjk::classes::{CjkClass, cjk_break_allowed, cjk_class_of, is_cjk_code_point};
    use postext_measure::rich::tokenize::is_breaking_space_u16;
    let keep_all = keeps_words(style);
    if input.clusters.is_empty() {
        return;
    }
    let level = level(style);
    let enclosed = style.cjk["enclosedAsCjk"] != false;
    let mut previous: Option<(u32, bool, bool)> = None;
    let mut after_pair = false;
    let mut word = QuotedWord::default();
    let mut at = 0;
    let mut clusters = input.clusters.iter().copied().peekable();
    while let Some(mut edge) = clusters.next() {
        if at >= edge {
            continue;
        }
        let units = &input.units[at as usize..edge as usize];
        if is_breaking_space_u16(units[0]) || units[0] == 0xfffc {
            previous = None;
        } else {
            let Some(Ok(ch)) = char::decode_utf16(units.iter().copied()).next() else { return };
            let b = ch as u32;
            let right = is_cjk_code_point(b, enclosed);
            let mark = !right && word.mark(input, at as usize, edge as usize, b, previous.map(|p| p.0), enclosed);
            // The cell composer consumes ——, ――, …… and ⋯⋯ from
            // left to right. A pair has two advances but one break
            // class. Never consume a mark from the next style run.
            let pair = mark
                && units.len() == 1
                && postext_measure::cjk::classes::is_pairable_code(units[0])
                && word.units.contains(&(edge as usize))
                && input.units[edge as usize] == units[0]
                && clusters.next_if_eq(&(edge + 1)).is_some();
            if pair {
                edge += 1;
            }
            if let Some((a, left, before_mark)) = previous
                && {
                    let inside = word.units.start < at as usize && word.units.contains(&(at as usize));
                    let left = left || before_mark && inside;
                    let right = right || mark && inside;
                    // A vertical word containing an upright dash has to
                    // reach the word solver as two measured runs. Otherwise
                    // its horizontal advance would decide the break.
                    let dash = |cp, end| style.writing.vertical()
                        && matches!(cp, 0x2013 | 0x2014)
                        && input.breaks.binary_search_by_key(&end, |p| p.at).is_ok();
                    if dash(a, at) {
                        true
                    } else if !(left || right) || dash(b, edge) {
                        false
                    } else {
                        // Western dashes keep their explicit hard break.
                        let before = cjk_class_of(a, enclosed);
                        let after = cjk_class_of(b, enclosed);
                        let protected = keep_all
                            && (a == 0x2015 && !after_pair
                                || matches!(b, 0x2013..=0x2015) && !pair
                                || before.letter_edge() && after.letter_edge());
                        !protected && cjk_break_allowed(before, left, after, right, level, Some(a), Some(b))
                    }
                }
                && input.orientation(at as usize).is_none_or(|(r, _)| r.start == at as usize)
                // Within an example the label solver owns breaks. Adjacent
                // quotations still have their normal cell opportunities.
                && input.example(at as usize).is_none()
                && input.example(at as usize - 1).is_none()
            {
                if keep_all && cjk_class_of(a, enclosed) == CjkClass::Closing && ch.script() == Script::Hangul {
                    // Keep the particle with the word. The public break
                    // trace counted this joint, so retain its address as
                    // a forbidden break without introducing a cell (#2869).
                    if input.standalone.is_some() && style.optimal {
                        input.halves.push(at);
                        input.boundaries.push(at);
                    }
                } else {
                    input.boundaries.push(at);
                }
            }
            previous = Some((b, right, mark));
            after_pair = pair;
        }
        at = edge;
    }
    if input.boundaries.is_empty() {
        return;
    }
    let mut spans = Vec::with_capacity(input.spans.len() + input.boundaries.len());
    let mut edges = input.boundaries.iter().copied().peekable();
    for &span in &input.spans {
        let mut start = span.start;
        let end = start + span.len;
        while let Some(at) = edges.next_if(|&at| at < end) {
            if at > start {
                spans.push(postext_measure::SpanIn { start, len: at - start, ..span });
                start = at;
            }
        }
        spans.push(postext_measure::SpanIn { start, len: end - start, ..span });
    }
    input.spans = spans;
}

// A CJK word with a legal cut is measured as the sum of its cells
// and embedded non-CJK runs, including punctuation glued to a cell.
// The cut policy stays in quote_breaks. Contextual shaping at paint
// time may select a different form for that same punctuation.
pub(super) fn quoted_width(
    worker: &mut Typesetter,
    ink: &mut Ink,
    ctx: &Context<'_>,
    p: &Piece,
) -> Result<Option<f64>> {
    let input = ctx.input;
    let range = &p.units;
    if input.boundaries.is_empty()
        || range.len() < 2
        || ctx.style.writing.vertical()
        || (input.boundaries.binary_search(&(range.start as u32)).is_err()
            && input.boundaries.binary_search(&(range.end as u32)).is_err())
    {
        return Ok(None);
    }
    // A legal cut before an opening mark does not turn a Korean
    // word on either side into a row of cells. Shape the word as a
    // run so quotes and parenthesised numbers retain their advances.
    if keeps_words(ctx.style)
        && char::decode_utf16(input.units[range.clone()].iter().copied())
            .any(|c| c.is_ok_and(|ch| ch.script() == Script::Hangul))
    {
        return Ok(None);
    }
    cells_width(worker, ink, ctx, p)
}

/// A word with CJK characters as the sum of its cells and of the runs
/// between them. None if it has no cell.
pub(super) fn cells_width(worker: &mut Typesetter, ink: &mut Ink, ctx: &Context<'_>, p: &Piece) -> Result<Option<f64>> {
    use postext_measure::cjk::classes::is_cjk_here;
    let input = ctx.input;
    let range = &p.units;
    let edges = &input.clusters;
    let first = edges.partition_point(|&e| e as usize <= range.start);
    let last = edges.partition_point(|&e| e as usize <= range.end);
    if last < first + 2 || edges[last - 1] as usize != range.end {
        return Ok(None);
    }
    let start = |i: usize| if i == 0 { 0 } else { edges[i - 1] as usize };
    if start(first) != range.start {
        return Ok(None);
    }
    let scalar = |i: usize| {
        let end = *edges.get(i)? as usize;
        char::decode_utf16(input.units[start(i)..end].iter().copied()).next()?.ok().map(u32::from)
    };
    let enclosed = ctx.style.cjk["enclosedAsCjk"] != false;
    let mut width = 0.;
    let mut run = range.start;
    let mut add = |from, to| ink.measure(worker, ctx, &Piece::new(from..to, p.slot, p.level, false, 0.));
    for i in first..last {
        let Some(cp) = scalar(i) else { return Ok(None) };
        if !is_cjk_here(cp, i.checked_sub(1).and_then(scalar), scalar(i + 1), enclosed) {
            continue;
        }
        let at = start(i);
        if run < at {
            width += add(run, at)?;
        }
        run = start(i + 1);
        width += add(at, run)?;
    }
    if run == range.start {
        return Ok(None);
    }
    if run < range.end {
        width += add(run, range.end)?;
    }
    Ok(Some(width))
}

/// Whether a CJK character stands on either side of a cut. Cells meet at
/// their own widths, without the kerning of the face.
pub(super) fn meets_cell(ctx: &Context<'_>, cut: usize) -> bool {
    use postext_measure::cjk::classes::is_cjk_here;
    let units = &ctx.input.units;
    let scalar = |range: std::ops::Range<usize>, last: bool| {
        let mut all = char::decode_utf16(units.get(range)?.iter().copied());
        let ch = if last { all.last() } else { all.next() };
        ch?.ok().map(u32::from)
    };
    let before = scalar(cut.saturating_sub(2)..cut, true);
    let after = scalar(cut..(cut + 2).min(units.len()), false);
    let enclosed = ctx.style.cjk["enclosedAsCjk"] != false;
    before.is_some_and(|cp| is_cjk_here(cp, None, after, enclosed))
        || after.is_some_and(|cp| is_cjk_here(cp, before, None, enclosed))
}

// The solver flags explicit orientations and combined cells. Its
// ordinary western words still need horizontal shaping and a quarter
// turn. A solver segment is one word or a sequence of like cells.
fn turn_segment(flags: u32, text: &[u16], at: usize, end: usize, enclosed: bool) -> bool {
    if flags & (CJK_SEG_FLAG_ORIENT_UPRIGHT | CJK_SEG_FLAG_TCY) != 0 {
        return false;
    }
    if flags & (CJK_SEG_FLAG_ORIENT_SIDEWAYS | CJK_SEG_FLAG_HAS_INK_SCALE) != 0 {
        return true;
    }
    let Some(Ok(c)) = char::decode_utf16(text[at..end].iter().copied()).next() else { return false };
    !super::vertical::stands_upright(u32::from(c), text, at, at + c.len_utf16(), enclosed)
}

// The language policy and punctuation region can disagree. A Korean
// paragraph keeps proportional marks even in a Japanese page template.
pub(crate) fn mark_routing(language: &str, units: &[u16]) -> CjkRouteMode {
    let tag = language.trim().split(['-', '_']).next().unwrap_or_default();
    if tag.eq_ignore_ascii_case("zh") {
        return CjkRouteMode::Chinese;
    }
    if tag.eq_ignore_ascii_case("ja") {
        return CjkRouteMode::Dashes;
    }
    if tag.eq_ignore_ascii_case("ko") {
        return CjkRouteMode::None;
    }
    let mut mode = CjkRouteMode::Chinese;
    for &unit in units {
        match unit {
            // Kana take precedence in a paragraph with both scripts.
            0x3040..=0x30ff | 0x31f0..=0x31ff | 0xff66..=0xff9f => return CjkRouteMode::Dashes,
            0x1100..=0x11ff | 0x3130..=0x318f | 0xa960..=0xa97f | 0xac00..=0xd7ff => mode = CjkRouteMode::None,
            _ => {}
        }
    }
    mode
}

pub(crate) fn dash_metrics(
    worker: &mut Typesetter,
    spec: &postext_measure::FontSpec<'_>,
    center: f64,
) -> CjkDashMetrics {
    let em = |c| if worker.fonts.sliced() { spec.cluster_face(&worker.registry, [c].into_iter()) } else { 0 };
    let faces = [0x2014, 0x2015].map(|c| spec.stack()[em(c)]);
    let measure = |worker: &mut Typesetter, c: u16| {
        let face = faces[usize::from(c == 0x2015)];
        worker.registry.measure_utf16(
            face.font_id,
            &[c],
            0,
            1,
            Direction::LeftToRight,
            None,
            spec.lang_id,
            face.feat_id,
            0.0,
            0.0,
            None,
            true,
        )
    };
    let [dash_scale, bar_scale] = faces.map(|face| spec.px / f64::from(face.upem));
    let dash = measure(worker, 0x2014);
    let bar = measure(worker, 0x2015);
    let valid = dash.ink_left.is_finite();
    let bar_valid = bar.ink_left.is_finite();
    CjkDashMetrics {
        em: spec.px,
        // compute_dash_rule applies the actual em once.
        central_baseline: center,
        em_has_ink: valid,
        em_ink_start: dash.ink_left * dash_scale,
        em_ink_end: dash.ink_right * dash_scale,
        em_has_box: valid,
        em_box_ascent: dash.ink_top * dash_scale,
        em_box_descent: -dash.ink_bottom * dash_scale,
        bar_has_ink: bar_valid,
        bar_ink_start: bar.ink_left * bar_scale,
        bar_ink_end: bar.ink_right * bar_scale,
        bar_has_box: bar_valid,
        bar_box_ascent: bar.ink_top * bar_scale,
        bar_box_descent: -bar.ink_bottom * bar_scale,
    }
}

/// The same punctuation and inter-script spacing policies apply to
/// paragraphs and to final design lines on a comic page.
pub(crate) fn composition(p: &ParagraphStyle, vertical: bool) -> CjkCompositionCfg {
    let v = &p.cjk;
    CjkCompositionCfg {
        region: named_region(v["region"].as_str()),
        vertical,
        punctuation_width: match v["punctuationWidth"].as_str() {
            Some("fullwidth") => CjkPunctWidth::Fullwidth,
            Some("halfwidth") => CjkPunctWidth::Halfwidth,
            Some("lineEndHalf") => CjkPunctWidth::LineEndHalf,
            _ => CjkPunctWidth::Kaiming,
        },
        compress_adjacent: v["compressAdjacent"] != false,
        trim_line_start: v["trimLineStart"] != false,
        hanging: match v["hangingPunctuation"].as_str() {
            Some("allow") => CjkHanging::Allow,
            Some("force") => CjkHanging::Force,
            _ => CjkHanging::None,
        },
        latin_spacing_is_px: v["latinSpacing"]["unit"] == "px",
        latin_spacing_val: v["latinSpacing"]["value"].as_f64().unwrap_or(0.25),
        space_after_question: v["spaceAfterQuestion"] == true,
        para_start_bracket: match v["paragraphStartBracket"].as_str() {
            Some("indent") => CjkParaStartBracket::Indent,
            Some("half") => CjkParaStartBracket::Half,
            Some("flush") => CjkParaStartBracket::Flush,
            _ => CjkParaStartBracket::None,
        },
        keep_all: v["wordBreak"] == "keep-all" || v["keepAll"] == true,
        title_min_chars: v["titleMinChars"].as_u64().unwrap_or(2).min(1000) as usize,
        enclosed_as_cjk: v["enclosedAsCjk"] != false,
        latin_spacing_edge_western: v["latinSpacingEdge"] == "western",
        grid_full_lines: v["grid"]["enabled"] == true && v["grid"]["fullLines"] == true,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn set(
    worker: &mut Typesetter,
    cjk: &mut CjkComposer,
    direction: &mut super::direction::Cache,
    lang: &mut crate::Languages,
    ink: &mut Ink,
    ctx: &Context<'_>,
    widths: &Widths<'_>,
    seeds: &[super::ruby::Seed],
    marks: &[super::ruby::Marks],
    lines: &mut Vec<Arc<Line>>,
    capture: Option<&mut super::standalone::Capture>,
) -> Result<Option<bool>> {
    let p = ctx.style;
    let input = ctx.input;
    let vertical = p.writing.vertical();
    let em = p.text.size;
    let direct =
        capture.as_ref().is_some_and(|o| o.cells) && !postext_measure::rich::tokenize::needs_bidi_u16(&input.units);
    let merge = direct && capture.as_ref().is_some_and(|o| !o.linked);
    let mut spans: Vec<_> = input
        .spans
        .iter()
        .enumerate()
        .map(|(i, s)| CjkSpanIn {
            start: s.start,
            len: s.len,
            font_slot: s.font_slot,
            bold: s.bold,
            italic: s.italic,
            caption_label: false,
            inserted: input.bracket(s.start as usize).is_some(),
            orient: input.orientation(s.start as usize).map_or(ORIENT_NONE, |(_, kind)| *kind),
            // Adjacent unadorned spans of the same style may share a cell run.
            style_key: if merge { u32::from(s.font_slot) } else { i as u32 },
        })
        .collect();
    if vertical {
        super::vertical::lay_numbers(ctx, &mut spans);
    }
    let region = region(p);
    let level = level(p);
    let composition = composition(p, vertical);
    let mut own = [CjkDashMetrics::default(); postext_measure::rich::tokenize::NATIVE_FONT_SLOTS];
    let mut all = vec![];
    let metrics = if ctx.faces.specs.len() > own.len() {
        all.resize(ctx.faces.specs.len(), CjkDashMetrics::default());
        all.as_mut_slice()
    } else {
        &mut own
    };
    let mut present = [1u64, 0, 0, 0];
    for span in &input.spans {
        present[usize::from(span.font_slot >> 6)] |= 1 << (span.font_slot & 63);
    }
    let center = if vertical { ctx.faces.central_em } else { worker.fonts.family_center(ctx.faces.ids[0][0]) };
    for (i, metric) in metrics.iter_mut().enumerate() {
        if present[i >> 6] & (1 << (i & 63)) != 0 {
            *metric = dash_metrics(worker, &ctx.faces.specs[i], center);
        }
    }
    let params = CjkParams {
        fonts: &ctx.faces.specs,
        dash_metrics: metrics,
        measures: &widths.sizes,
        indents: &widths.indents,
        raw_indent_0: widths.indents[0],
        composition,
        level,
        vert_region: region,
        upright_digits: upright_digits(p),
        route: mark_routing(
            if input.standalone.is_some() { p.cjk["language"].as_str().unwrap_or_default() } else { &p.text.language },
            &input.units,
        ),
        justify: p.align == Alignment::Justify,
        letter_spacing_px: p.text.tracking,
        em,
        tracking_cap: if p.justify_tracking > 0. { p.justify_tracking.min(em * 0.5) } else { em * 0.5 },
        normal_space: ctx.faces.cell_space,
        runt_penalty: p.runt.0,
        looseness: widths.looseness,
        label_length: ctx.text.label,
    };
    // A word selected by an author can include ideographs, combining
    // marks and multiple faces. Keep its actual horizontal advance
    // even outside the simple-word cache's domain.
    let mut words = Vec::new();
    for s in &spans {
        if s.orient != postext_measure::cjk::units::ORIENT_SIDEWAYS {
            continue;
        }
        let a = s.start as usize;
        let mut piece = Piece::new(a..a + s.len as usize, s.font_slot as usize, 0, false, 0.);
        piece.rotation = 1;
        let graphemes = if input.clusters.is_empty() {
            s.len
        } else {
            (input.clusters.partition_point(|&e| e <= s.start + s.len)
                - input.clusters.partition_point(|&e| e <= s.start)) as u32
        };
        words.push(postext_measure::rich::WordAdvance {
            start: s.start,
            len: s.len,
            width: ink.measure(worker, ctx, &piece)?,
            graphemes,
        });
    }
    if input.units.len() > input.clusters.len() && !input.clusters.is_empty() {
        use postext_measure::cjk::classes::{cjk_class_of, is_cjk_grapheme, is_vertical_cell, vertical_cell_ems};
        let enclosed = composition.enclosed_as_cjk;
        let mut start = 0;
        for &until in &input.clusters {
            let at = start;
            start = until as usize;
            if start <= at + 1 {
                continue;
            }
            let Some(Ok(cp)) = char::decode_utf16(input.units[at..start].iter().copied()).next() else {
                continue;
            };
            let cp = cp as u32;
            if !is_cjk_grapheme(cp, enclosed) {
                continue;
            }
            let Some(s) = spans.get(spans.partition_point(|s| s.start + s.len <= at as u32)) else {
                continue;
            };
            if s.orient != ORIENT_NONE || s.start + s.len < until {
                continue;
            }
            let slot = s.font_slot as usize;
            let width = if vertical && is_vertical_cell(cp) {
                ctx.faces.specs[slot].px * vertical_cell_ems(region, cjk_class_of(cp, enclosed)) + p.text.tracking
            } else {
                let mut piece = Piece::new(at..start, slot, 0, false, 0.);
                piece.rotation = 1;
                ink.measure(worker, ctx, &piece)?
            };
            words.push(postext_measure::rich::WordAdvance {
                start: at as u32,
                len: until - at as u32,
                width,
                graphemes: 1,
            });
        }
        words.sort_unstable_by_key(|w| w.start);
    }
    let readings = super::ruby::measures(worker, ink, ctx, seeds)?;
    let kunten = super::ruby::Marks::measured(marks, input, p);
    let labels = labels::prepare(input, &mut spans, &params.composition);
    let latin_cells = !vertical && p.script_context && !p.text.host_shaping && !p.rtl;
    use postext_measure::cjk::{Balance, LineOptions};
    // Use the visible string for both the cell solver and the fallback
    // shaper. A merged cell can then never read a hidden character in
    // place of the last visible one in its source range.
    let mut boundaries = Vec::new();
    if capture.is_some() && !input.hidden.is_empty() {
        boundaries.extend(input.breaks.iter().filter(|b| b.bare && input.authored_break(b.at as usize)).map(|b| b.at));
    }
    let seams = capture.as_ref().map_or(&[][..], |o| o.number_seams.as_slice());
    let mut compose = |cjk: &mut CjkComposer, reserve: f64| -> Result<_> {
        let mut divisions = division::Divisions::default();
        loop {
            let n = cjk.compose_lines(
                &mut worker.registry,
                &mut worker.words,
                &input.units,
                &spans,
                &params,
                postext_measure::cjk::Prepared {
                    objects: &labels.advances,
                    words: &words,
                    clusters: &input.clusters,
                    readings: &readings,
                    divisions: &divisions.parts,
                    whole: Some(&divisions.whole),
                    apart: &input.apart,
                    label: input.label.map(|(at, right)| (at, right, p.indent)),
                    titles: &input.titles,
                    notes: &input.notes,
                    note_min: p.annotations.as_ref().map_or(2, |a| a.least),
                    kunten: &kunten,
                    latin_cells,
                },
                &labels.edges,
                LineOptions {
                    reserve,
                    openings: &divisions.openings,
                    number_seams: seams,
                    zero_width_breaks: &boundaries,
                },
            );
            if n != 0 {
                return Ok(Some((n, divisions)));
            }
            let Some(overrun) = cjk.overflow() else {
                return Ok(None);
            };
            if !overrun.address {
                cjk.retain_line_starts(&mut divisions.openings);
            }
            if !divisions.divide(worker, lang, ink, ctx, overrun, |line| widths.at(line).0 - reserve)? {
                return Ok(None);
            }
        }
    };
    let Some((mut count, mut divisions)) = compose(cjk, 0.)? else {
        return Ok(None);
    };
    if let Balance::Retry(first) = cjk.balance() {
        let target = count as usize + params.looseness as usize;
        let mut previous = std::mem::take(&mut cjk.out);
        let mut previous_marks = std::mem::take(&mut cjk.kunten);
        for step in first..=16 {
            let Some((n, trial)) = compose(cjk, f64::from(step) * em / 8.)? else { break };
            if n as usize > target {
                break;
            }
            if n as usize == target && cjk.balance() == Balance::Fits {
                count = n;
                divisions = trial;
                std::mem::swap(&mut previous, &mut cjk.out);
                std::mem::swap(&mut previous_marks, &mut cjk.kunten);
                break;
            }
        }
        cjk.out = previous;
        cjk.kunten = previous_marks;
    }
    if count == CJK_EMPTY_SENTINEL {
        return Ok(Some(false));
    }
    if direct
        && let Some(output) = capture
        && output.cells(ctx, &cjk.out, count as usize, &divisions, widths)
    {
        return Ok(Some(false));
    }
    let cells = if vertical { super::vertical::Cells::new(ctx) } else { Default::default() };
    let mut levels = direction.prepare(ctx);
    let out = &cjk.out;
    let mut pieces = vec![];
    // The blank after the number of a note keeps its width.
    let kept = |at: usize| input.fixed.contains(&(at as u32));
    let mut at = 0;
    let start = lines.len();
    for i in 0..count as usize {
        pieces.clear();
        let mut spaces = 0usize;
        let loc = &out.lines_u32[i * 3..];
        let dim = &out.lines_f64[i * 4..];
        for index in loc[0] as usize..(loc[0] + loc[1]) as usize {
            let seg = &out.segs_u32[3 * index..];
            let f = &out.segs_f64[5 * index..];
            let flags = seg[2];
            // The kernel uses the same flag for inserted gaps and for
            // authored aki spaces. Only inserted gaps are source-less.
            if flags & CJK_SEG_FLAG_AUTOSPACE != 0 && flags & CJK_SEG_FLAG_MOVE == 0 && seg[1] == 0 {
                let mut piece = Piece::new(at..at, 0, 0, true, f[0]);
                piece.cell.marks = Cell::GAP;
                pieces.push(piece);
                continue;
            }
            if flags & CJK_SEG_FLAG_MOVE != 0 {
                pieces.push(Piece::new(at..at, 0, 0, false, f[0]));
                continue;
            }
            if flags & CJK_SEG_FLAG_TEXT_IN_OUT == 0 {
                at = seg[0] as usize
            }
            let end = at + seg[1] as usize;
            if end > input.units.len() || end < input.units.len() && (0xdc00..=0xdfff).contains(&input.units[end]) {
                lines.truncate(start);
                return Ok(None);
            }
            let slot = usize::from(flags & CJK_SEG_FLAG_BOLD != 0) + 2 * usize::from(flags & CJK_SEG_FLAG_ITALIC != 0);
            let slot = input
                .spans
                .get(input.spans.partition_point(|s| (s.start + s.len) as usize <= at))
                .map_or(slot, |s| usize::from(s.font_slot));
            let mut piece = Piece::new(at..end, slot, 0, flags & CJK_SEG_FLAG_IS_SPACE != 0, f[0]);
            piece.combined = flags & CJK_SEG_FLAG_TCY != 0;
            // Each isolated Latin-1 segment is an eight-bit shaping
            // request even when its neighbours stand in Han cells.
            let latin = latin_cells && input.units[at..end].iter().all(|&u| u <= 0xff);
            let digits = vertical
                && p.script_context
                && !p.text.host_shaping
                && !p.rtl
                && input.units[at..end].iter().all(|u| (0x30..=0x39).contains(u));
            if latin || digits {
                piece.context_script = u32::from_be_bytes(*b"Latn");
            }
            if vertical {
                piece.rotation = u8::from(turn_segment(flags, &input.units, at, end, composition.enclosed_as_cjk));
            }
            piece.extra_tracking = f[1];
            piece.ink = f[2];
            let mut placed = flags & CJK_SEG_FLAG_HAS_INK_OFFSET != 0;
            if flags & CJK_SEG_FLAG_HAS_INK_SCALE != 0 {
                piece.scale = f[3]
            }
            if !out.readings.is_empty()
                && let Ok(i) = out.readings.binary_search_by_key(&(at as u32), |p| p.start)
            {
                let p = out.readings[i];
                piece.ink = p.inset;
                if p.tracking > 0. {
                    piece.extra_tracking = p.tracking;
                }
                placed = p.inset > 1e-9;
            }
            piece.shift = f[4];
            let mark = |on: bool, mark: u8| if on { mark } else { 0 };
            piece.cell = Cell {
                tracking: piece.extra_tracking as f32,
                ink: piece.ink as f32,
                shift: piece.shift as f32,
                marks: mark(placed, Cell::PLACED)
                    | mark(flags & CJK_SEG_FLAG_HAS_INK_SCALE != 0, Cell::STRETCHED)
                    | mark(flags & CJK_SEG_FLAG_HAS_BASELINE_SHIFT != 0, Cell::SHIFTED)
                    | mark(flags & CJK_SEG_FLAG_AUTOSPACE != 0, Cell::GAP)
                    | mark(flags & CJK_SEG_FLAG_HANGS != 0, Cell::HANGS)
                    | mark(flags & CJK_SEG_FLAG_TCY != 0, Cell::COMBINED),
            };
            if flags & (CJK_SEG_FLAG_UPPER_ROW | CJK_SEG_FLAG_LOWER_ROW) != 0 {
                let half = ctx.faces.specs[piece.slot].px / 2.;
                piece.row = if flags & CJK_SEG_FLAG_UPPER_ROW != 0 { half } else { -half };
            } else if piece.space && flags & CJK_SEG_FLAG_AUTOSPACE == 0 && !kept(piece.units.start) {
                spaces += 1;
            }
            // The kernel gives a label as one piece, with the width of its
            // upright number.
            if vertical
                && !piece.combined
                && input.label.is_some_and(|(gap, _)| end <= gap as usize)
                && cells.split(worker, ink, ctx, &piece, &mut pieces)?
            {
                at = end;
                continue;
            }
            // So does it give a word with a short number or a sign that
            // stands upright in it, as `F-16` and `210×280`.
            if piece.rotation == 1
                && !piece.combined
                && input.example(at).is_none()
                && cells.stand(worker, ink, ctx, &piece, &mut pieces)?
            {
                at = end;
                continue;
            }
            if flags & (CJK_SEG_FLAG_HAS_INK_SCALE | CJK_SEG_FLAG_ORIENT_SIDEWAYS) != 0
                || !ink.cell_pieces(worker, ctx, &mut piece, &mut pieces)?
            {
                pieces.push(piece);
            }
            at = end;
        }
        if pieces.is_empty() {
            continue;
        }
        let adjustment = labels::join(input, &mut pieces);
        let cut = divisions.at(at);
        if cut == Some(false)
            && let Some(last) = pieces.last_mut()
        {
            last.hyphen = true;
        }
        if let Some(directions) = &mut levels {
            directions.apply(worker, ink, ctx, &mut pieces)?;
        }
        // A line without room between ideographs is filled by its spaces.
        let natural = dim[1] + adjustment;
        let last = loc[2] & CJK_LINE_FLAG_IS_LAST != 0;
        let loose = loc[2] & CJK_LINE_FLAG_LOOSE != 0
            || loc[2] & CJK_LINE_FLAG_HAS_SPACE_RATIO != 0 && Line::loose_ratio(p.align, last, Some(dim[2])).is_some();
        // A bracket that opens the paragraph takes part of its indent, and
        // the line is that much longer.
        let width = widths.at(i).0 + widths.at(i).1 - dim[0];
        let room = width - natural;
        if p.align == Alignment::Justify && !last && !loose && room > 0.01 && spaces > 0 {
            let between = |s: &&mut Piece| s.space && s.row == 0. && !s.units.is_empty() && !kept(s.units.start);
            // The spaces between characters are all set alike, also those of
            // another face.
            let own: f64 = pieces.iter_mut().filter(between).map(|s| s.width).sum();
            let alike = loc[2] & CJK_LINE_FLAG_HAS_SPACE_RATIO == 0;
            let share = |s: &Piece| if alike { own / spaces as f64 } else { s.width } + room / spaces as f64;
            pieces.iter_mut().filter(between).for_each(|s| s.width = share(s));
        }
        let justified =
            vertical && p.align == Alignment::Justify && !last && loc[2] & CJK_LINE_FLAG_HAS_SPACE_RATIO == 0;
        let labelled = if justified && !loose { label_line(input, &pieces, composition.enclosed_as_cjk) } else { None };
        let natural = natural - labelled.map_or(0., |w| (w - ctx.faces.space) * spaces as f64);
        let asked = labelled.map(|w| w / ctx.faces.space);
        if Line::loose_ratio(p.align, false, asked).is_some() {
            // It would ask for too much space: it stays ragged.
            pieces.iter_mut().filter(|s| s.space).for_each(|s| s.width = ctx.faces.space);
        }
        let mut line = ink.line(
            worker,
            ctx,
            LineSpec {
                pieces: &pieces,
                width,
                indent: dim[0],
                natural,
                ratio: None,
                tracking: 0.0,
                hyphenated: cut.is_some() || divisions.joint(at),
                hard: cut == Some(true),
                last,
            },
        )?;
        super::ruby::attach(&mut line, ctx, seeds, &readings, &out.readings);
        super::ruby::attach_kunten(&mut line, ctx, marks, &cjk.kunten);
        let set = Arc::make_mut(&mut line);
        set.cells = true;
        if loc[2] & CJK_LINE_FLAG_HAS_SPACE_RATIO != 0 {
            // A line that asks for too much space stays ragged.
            set.ragged_space_ratio = Line::loose_ratio(p.align, set.last, Some(dim[2]));
            set.space_ratio = set.ragged_space_ratio.is_none().then_some(dim[2]);
        } else if asked.is_some() {
            set.ragged_space_ratio = Line::loose_ratio(p.align, false, asked);
            set.space_ratio = asked.filter(|_| set.ragged_space_ratio.is_none());
        }
        if loc[2] & CJK_LINE_FLAG_LOOSE != 0 {
            Arc::make_mut(&mut line).cjk_loose = true;
        }
        lines.push(line);
    }
    Ok(Some(false))
}

/// The spaces of a line without ideographs whose only upright cells are the
/// numbers of references. A label is a word of the line, whatever stands in it.
fn label_line(input: &super::Input, pieces: &[Piece], enclosed: bool) -> Option<f64> {
    use postext_measure::cjk::classes::is_cjk_grapheme;
    let label = |at: usize| input.apart.iter().any(|a| a.whole && (a.start as usize..a.end as usize).contains(&at));
    let mut labels = pieces.iter().filter(|p| !p.space && label(p.units.start)).peekable();
    labels.peek()?;
    let western = |p: &Piece| {
        let mut text = char::decode_utf16(input.units[p.units.clone()].iter().copied());
        label(p.units.start) || !p.combined && text.all(|c| c.is_ok_and(|c| !is_cjk_grapheme(u32::from(c), enclosed)))
    };
    let spaces = |p: &&Piece| p.space && p.row == 0. && !p.units.is_empty();
    let space = pieces.iter().find(spaces)?.width;
    pieces.iter().all(|p| !p.units.is_empty() && western(p)).then_some(space)
}

#[test]
fn paragraph_language_routes_shared_strokes_ahead_of_script_heuristics() {
    use CjkRouteMode::{Chinese, Dashes, None};
    for (language, text, expected) in [
        (" Zh_Hant ", "の―", Chinese),
        ("ja-JP", "한―", Dashes),
        ("KO_kr", "の―", None),
        ("en", "漢—", Chinese),
        ("en", "カ한—", Dashes),
        ("en", "한ﾉ—", Dashes),
        ("en", "ᄀ—", None),
        ("en", "한—", None),
        ("en", "ㄱ—", None),
    ] {
        assert_eq!(mark_routing(language, &text.encode_utf16().collect::<Vec<_>>()), expected, "{language} {text}");
    }
}
