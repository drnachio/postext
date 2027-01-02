//! General Unicode path for clusters outside the word cache's verified
//! repertoire and emergency breaks. Never divide the letters of a joining
//! word or split a grapheme just to make a run fit.
use super::ink::{Context, Ink, LineSpec, Piece};
use super::{Line, Widths, WordDivision};
use crate::utf16::Utf16 as _;
use crate::{Alignment, Error, Languages, Result, Typesetter};
use postext_measure::rich::tokenize::{is_breaking_space_u16, joining_script_in};
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// The Unicode and tab solvers share segmentation and hyphenation
/// scratch across lines and paragraphs owned by this composer.
pub(super) struct Segmentation<'a> {
    pub rich: &'a mut postext_measure::RichParagraphMeasurer,
    pub lang: &'a mut Languages,
    pub direction: &'a mut super::direction::Cache,
}

#[derive(Clone)]
pub(super) struct Unit {
    pub piece: Piece,
    pub end: Option<bool>,
    pub number: bool,
    pub composite: bool,
}
/// Whether a letter or a digit follows this grapheme, which is one too.
fn between_letters(grapheme: &str, next: &[u16]) -> bool {
    let next = char::decode_utf16(next.iter().copied()).next().and_then(|c| c.ok());
    [grapheme.chars().next(), next].iter().all(|c| c.is_some_and(char::is_alphanumeric))
}

pub(super) fn units(
    worker: &mut Typesetter,
    segmentation: &mut Segmentation<'_>,
    ink: &mut Ink,
    ctx: &Context<'_>,
    wrap_code: bool,
) -> Result<Vec<Unit>> {
    let input = ctx.input;
    let text = String::from_utf16(&input.units).map_err(|_| Error::InvalidPosition)?;
    let host = ctx.style.text.host_shaping
        && input.addresses.is_empty()
        && ctx.input.plain_greedy(ctx.text, ctx.style)
        && !(super::script::mask(worker, ctx) != 0 && super::script::needs_context(&input.units));
    let first_fit = ctx.style.text.host_shaping && !ctx.style.optimal && !host;
    let starts = |at: usize| input.spans.binary_search_by_key(&(at as u32), |s| s.start).is_ok();
    // Unicode divides Korean between any two syllables.
    let whole = super::cjk::keeps_words(ctx.style);
    let mut breaks = segmentation.lang.line_breaks(&text)?.into_iter().peekable();
    let mut discretionary = input.breaks.iter().peekable();
    let levels = segmentation.direction.paragraph(ctx);
    let mut result: Vec<Unit> = vec![];
    let mut a = 0;
    for g in text.graphemes(true) {
        let b = a + g.utf16_len();
        let slot = input.spans.partition_point(|s| (s.start + s.len) as usize <= a);
        let font = input.spans.get(slot).map_or(0, |s| s.font_slot as usize);
        // The room after the number of a note is no space of its line.
        let made = input.character_space(a) || input.fixed.binary_search(&(a as u32)).is_ok();
        let space = is_breaking_space_u16(input.units[a]) && !made;
        let level = levels[a];
        // Sideways Arabic and Hebrew keep their joining forms when a
        // supplementary scalar sends this line to the general solver.
        let rotation = u8::from(
            ctx.style.writing.vertical()
                && (level & 1 != 0
                    || !postext_measure::cjk::classes::is_vertical_cell(g.chars().next().unwrap() as u32)),
        );
        let end = if let Some(bp) = discretionary.next_if(|p| p.at as usize == b) {
            Some(!bp.bare)
        } else if input.boundaries.binary_search(&(b as u32)).is_ok()
            || (input.hang_spaces && input.units[b - 1] == 0x3000)
            || (host && super::dash::host_numeric(&input.units, b))
            // Unicode keeps a stop with the word before it even over a
            // space. A typed space divides whatever follows it.
            || (space
                && input.units[b - 1] == 0x20
                && input.units.get(b).is_some_and(|&u| u != 9 && !is_breaking_space_u16(u))
                && !input.leads_after_box(b))
        {
            Some(false)
        } else if input.character_space(b) || (input.hang_spaces && input.units.get(b) == Some(&0x3000)) {
            None
        } else if breaks.peek().is_some_and(|p| p.at.utf16 == b)
            // 1.x takes either side of a dash in text without a style.
            && (host || !super::dash::protected(&input.units, b))
            // A formula stays with the word that it touches.
            && (space || !super::dash::formula(&input.units, b))
            // No line of formatted text ends before a dash.
            && !(first_fit && super::dash::opens(&input.units, b))
            // Nor after one that another style begins or ends with.
            && !(first_fit
                && !ctx.style.dashes
                && matches!(input.units[b - 1], 0x2013 | 0x2014)
                && [b - 1, b].iter().any(|&at| starts(at)))
            && !input.leads_after_box(b)
            && (host
                || ctx.style.dashes
                || !matches!(input.units[b - 1], 0x2013 | 0x2014)
                || super::dash::division(input, b).is_some())
            && (space || !input.inside_address(b))
            // A word keeps together where its style changes after a hyphen.
            && !(input.units[b - 1] == u16::from(b'-')
                && input.spans.binary_search_by_key(&(b as u32), |s| s.start).is_ok())
            && (space || host || !super::dash::closed(&input.units, b))
            && (space || !whole || !between_letters(g, &input.units[b..]))
            // The slash policy already supplied all ordinary opportunities.
            && input.units[b - 1] != u16::from(b'/')
        {
            Some(false)
        } else {
            None
        };
        while breaks.peek().is_some_and(|p| p.at.utf16 <= b) {
            breaks.next();
        }
        while discretionary.peek().is_some_and(|p| p.at as usize <= b) {
            discretionary.next();
        }
        if let Some(ex) = input.example(a) {
            if a == ex.units.start {
                if wrap_code {
                    // The Unicode fallback can be selected by an unrelated
                    // word. Keep the same measured opportunities within an
                    // example and remove the last one at the closing edge.
                    for (units, width) in ex.words() {
                        let piece = Piece::new(units, font, level, false, width);
                        result.push(Unit { piece, end: Some(false), number: false, composite: false });
                    }
                } else {
                    let piece = Piece::new(ex.units.clone(), font, level, false, 0.);
                    result.push(Unit { piece, end: None, number: false, composite: false });
                }
            }
            if b == ex.units.end
                && let Some(last) = result.last_mut()
            {
                last.end = end
            }
            a = b;
            continue;
        }
        if let Some(last) = result.last_mut()
            && last.end.is_none()
            && input.units[a] != 9
            && input.units[last.piece.units.start] != 9
            && last.piece.slot == font
            && last.piece.level == level
            && last.piece.space == space
            && last.piece.rotation == rotation
            && input.spans.get(slot).is_some_and(|s| s.start as usize != a)
        {
            last.piece.units.end = b;
            last.end = end;
        } else {
            let mut piece = Piece::new(a..b, font, level, space, 0.0);
            piece.rotation = rotation;
            result.push(Unit { piece, end, number: false, composite: false });
        }
        a = b;
    }
    super::number::group_words(&mut result, ctx, host);
    let mut contexts = postext_measure::rich::tokenize::ScriptResolver::new(&input.units, super::script::fallback(ctx));
    if ctx.style.fallback_script == Some(*b"Hani") && super::script::mask(worker, ctx) != 0 {
        result = result.into_iter().flat_map(|u| super::script::divided(input, u)).collect();
    }
    for u in &mut result {
        if wrap_code && !input.code.is_empty() && input.example(u.piece.units.start).is_some() {
            continue;
        }
        if input.over(u.piece.units.start).is_some() {
            continue;
        }
        super::script::assign(worker, ctx, &mut u.piece, &mut contexts);
        u.piece.width =
            if input.units[u.piece.units.start] == 9 { ctx.faces.space } else { ink.measure(worker, ctx, &u.piece)? };
    }
    for &at in &input.stacked {
        let j = result.partition_point(|u| u.piece.units.start < at as usize);
        if j > 0 && j < result.len() {
            let (left, right) = result.split_at_mut(j);
            let first = &mut left[j - 1];
            let second = &mut right[0];
            first.end = None;
            second.piece.width = first.piece.width.max(second.piece.width);
            first.piece.width = 0.;
        }
    }
    Ok(result)
}

pub(super) struct Split {
    pub head: Piece,
    pub rest: Piece,
    pub division: Option<WordDivision>,
}

/// Split a single overwide word at an extended grapheme boundary.
pub(super) fn emergency(
    worker: &mut Typesetter,
    lang: &mut Languages,
    ink: &mut Ink,
    ctx: &Context<'_>,
    token: &Unit,
    width: f64,
    plain: bool,
) -> Result<Option<Split>> {
    let piece = &token.piece;
    let raw = &ctx.input.units[piece.units.clone()];
    // Nothing fits a line without room. Its words stay whole.
    if width <= 0.01 || ctx.input.example(piece.units.start).is_some() {
        return Ok(None);
    }
    // The words of a reference label and the mark of a note are whole too.
    let within = |a: &postext_measure::cjk::units::Apart| {
        a.start as usize <= piece.units.start && piece.units.end <= a.end as usize
    };
    if ctx.input.apart.iter().any(|a| a.whole && within(a)) {
        return Ok(None);
    }
    let initial = super::script::mixed(worker, ctx, piece);
    if raw.iter().copied().any(super::number::group) {
        // Only a group wider than a whole line may part at this space.
        // Consume its single source unit without inserting a hyphen.
        let mut best = None;
        for i in 1..raw.len().saturating_sub(1) {
            if super::number::group(raw[i]) && !super::number::group(raw[i - 1]) {
                let mut head = piece.clone();
                head.units.end = piece.units.start + i;
                super::script::fragment(ctx, piece, &mut head, initial);
                head.width = ink.measure(worker, ctx, &head)?;
                if head.width > width {
                    break;
                }
                best = Some(head);
            }
        }
        if let Some(head) = best {
            let mut rest = piece.clone();
            rest.units.start = head.units.end + 1;
            super::script::fragment(ctx, piece, &mut rest, initial);
            rest.width = ink.measure(worker, ctx, &rest)?;
            return Ok(Some(Split { head, rest, division: None }));
        }
    }
    if token.number || joining_script_in(raw) || raw.contains(&0x2060) {
        return Ok(None);
    }
    let mut end = piece.units.start;
    let mut sum = 0.0;
    let mut fitted = 0;
    let text = String::from_utf16(raw).map_err(|_| Error::InvalidPosition)?;
    if !plain && !(token.end.is_some() && text.ends_with('/')) && super::number::protected(&text) {
        return Ok(None);
    }
    // A short side cannot offer an ordinary break. When even a fresh
    // line is too narrow, take the last complete prefix at a single
    // slash in preference to a syllable or generated hyphen.
    let slashed = !plain && text.contains('/');
    if slashed && ctx.input.slash_breaks && !ctx.input.inside_address(piece.units.start) {
        let mut best = None;
        for i in super::slash::emergency(raw) {
            let at = piece.units.start + i;
            if !ctx.input.clusters.is_empty() && ctx.input.clusters.binary_search(&(at as u32)).is_err() {
                continue;
            }
            let mut head = piece.clone();
            head.units.end = at;
            super::script::fragment(ctx, piece, &mut head, initial);
            head.width = ink.measure(worker, ctx, &head)?;
            if head.width > width {
                break;
            }
            best = Some(head);
        }
        if let Some(head) = best {
            let mut rest = piece.clone();
            rest.units.start = head.units.end;
            super::script::fragment(ctx, piece, &mut rest, initial);
            rest.width = ink.measure(worker, ctx, &rest)?;
            return Ok(Some(Split { head, rest, division: None }));
        }
    }
    // A formatted word asks for a real syllable even on a ragged line.
    // The plain emergency walker splits at graphemes without inserting
    // ink. A dictionary exception supplied by the author still applies.
    let mut candidates = Vec::new();
    if (!plain || ctx.style.rules.has_overrides()) && text.chars().any(char::is_alphabetic) {
        let divided = lang.hyphenate(&text, &ctx.style.dictionary, &ctx.style.rules)?;
        let mut at = piece.units.start;
        for c in divided.chars() {
            if matches!(c, '\u{ad}' | '\u{200b}') {
                if c == '\u{ad}'
                    && at > piece.units.start
                    && at < piece.units.end
                    && (ctx.input.clusters.is_empty() || ctx.input.clusters.binary_search(&(at as u32)).is_ok())
                {
                    candidates.push((at, c == '\u{ad}'));
                }
            } else {
                at += c.len_utf16();
            }
        }
    }
    for g in text.graphemes(true) {
        let start = end;
        let to = start + g.utf16_len();
        let mut part = piece.clone();
        part.units = start..to;
        sum += ink.measure(worker, ctx, &part)?;
        // A detached full-em space fits after a kerned stem whenever
        // the complete prefix fits. Isolated letter advances may put
        // the same prefix just beyond the measure.
        if sum > width && !plain && (g == "\u{3000}" || ctx.input.standalone.is_some()) {
            part.units.start = piece.units.start;
            sum = ink.measure(worker, ctx, &part)?;
        }
        if sum > width && end > piece.units.start {
            break;
        }
        end = to;
        fitted += g.len();
    }
    // The letters up to a discretionary may fit while the required
    // mark does not. Leave a non-empty tail in that same syllable.
    if end == piece.units.end
        && !plain
        && token.end == Some(true)
        && let Some(g) = text.graphemes(true).next_back()
    {
        end -= g.utf16_len();
        fitted -= g.len();
    }
    if end == piece.units.end || end <= piece.units.start {
        return Ok(None);
    }
    let mut first = None;
    for (boundary, mark) in candidates.into_iter().rev() {
        if boundary > end {
            continue;
        }
        let mut trial = piece.clone();
        trial.units.end = boundary;
        trial.hyphen = mark;
        super::script::fragment(ctx, piece, &mut trial, initial);
        trial.width = ink.measure(worker, ctx, &trial)?;
        if trial.width <= width {
            first = Some(trial);
            end = boundary;
            break;
        }
    }
    let mut division = None;
    let first = if let Some(head) = first {
        division = head.hyphen.then_some(WordDivision::Syllable);
        head
    } else if !plain
        && (token.composite
            // The formatted API marks an emergency cut even inside a
            // mixed identifier. Protected numbers were handled above.
            || ctx.input.standalone.is_some()
            // Words that the dictionary divides show every cut.
            || ctx.input.divided(ctx.style) && (ctx.style.align == Alignment::Justify || ctx.style.zone.is_some())
            // A generated counter can be glued to a word. When even
            // the letters before the protected space do not fit, take
            // a complete grapheme with its mark. Numbers stay whole.
            || raw.iter().copied().any(super::number::group)
                && (ctx.label.is_some_and(|(end,_)| (ctx.input.map[piece.units.start] as usize)<end)
                    || ctx.text.original_range(ctx.input.plain(piece.units.clone())).is_some_and(|r| r.is_empty()))
            || slashed
            || initial != 0
            || matches!(raw.last(), Some(0x2013 | 0x2014))
            || (!ctx.style.dashes && raw.iter().any(|u| matches!(u, 0x2013 | 0x2014)))
            || ctx.input.inside_address(piece.units.start)
            || text.graphemes(true).all(|g| {
                g.starts_with(char::is_alphabetic) || matches!(g, "." | "," | "-" | "\u{2011}" | "–" | "—" | "\u{3000}")
            }))
    {
        // Normally keep a formatted word intact if even its first
        // grapheme with the division mark cannot fit.
        let mut trial = piece.clone();
        let mut at = end;
        for g in text[..fitted].graphemes(true).rev() {
            if ctx.input.units[at] != b'-' as u16 {
                trial.units.end = at;
                // A word can end in one or more full-em spaces.
                // Keep the mark between letters, never beside the cell.
                // Nor does one stand beside an ideograph or a Korean syllable.
                let wide =
                    |u: u16| u == 0x3000 || postext_measure::cjk::classes::is_cjk_code_point(u32::from(u), false);
                trial.hyphen = ctx.input.units[at - 1] != b'-' as u16
                    && !wide(ctx.input.units[at - 1])
                    && !wide(ctx.input.units[at]);
                trial.context_script = piece.context_script;
                super::script::fragment(ctx, piece, &mut trial, initial);
                trial.width = if trial.hyphen {
                    ink.marked_width(worker, ctx, &trial)?
                } else {
                    ink.measure(worker, ctx, &trial)?
                };
                if trial.width <= width {
                    first = Some(trial);
                    break;
                }
            }
            at -= g.utf16_len();
        }
        let unmarked = first.is_none() && ctx.style.subcolumn && width < ctx.style.text.size;
        if unmarked {
            // A whole word here can cover a second column. Keep one
            // complete grapheme without adding an overhanging mark.
            let Some(g) = text.graphemes(true).next() else { return Ok(None) };
            let mut head = piece.clone();
            head.units.end = head.units.start + g.utf16_len();
            head.hyphen = false;
            super::script::fragment(ctx, piece, &mut head, initial);
            head.width = ink.measure(worker, ctx, &head)?;
            first = Some(head);
        }
        let Some(head) = first else { return Ok(None) };
        end = head.units.end;
        division = (unmarked || head.hyphen).then_some(WordDivision::Character);
        head
    } else {
        let mut head = piece.clone();
        head.units.end = end;
        head.width = ink.measure(worker, ctx, &head)?;
        head
    };
    let mut rest = piece.clone();
    rest.units.start = end;
    super::script::fragment(ctx, piece, &mut rest, initial);
    // What is left of an endless word is measured once it is near a line.
    let left = piece.width - first.width;
    let endless = rest.units.len() > 1024 && left > 2. * width;
    rest.width = if endless { left } else { ink.measure(worker, ctx, &rest)? };
    Ok(Some(Split { head: first, rest, division }))
}

// The fast rich solver declines some overflows before a closed
// dash, a mixed-style word or a grapheme. Keep its justification
// policy even on earlier lines now reconstructed by this breaker.
fn justify(
    worker: &mut Typesetter,
    rich: &mut postext_measure::RichParagraphMeasurer,
    ctx: &Context<'_>,
    pieces: &mut [Piece],
    measure: f64,
) {
    use postext_measure::rich::kashida::{LineOptions, LinePiece};
    let Some((preset, per_word, max_length)) = ctx.style.kashida else { return };
    let options = LineOptions {
        fonts: &ctx.faces.specs,
        has_language: !ctx.style.text.shaping_language().is_empty(),
        measure,
        space: ctx.faces.space,
        preset,
        per_word,
        max_length,
    };
    let input = pieces.iter().map(|p| LinePiece {
        // A label takes its room and offers no letters.
        units: if ctx.input.is_rigid(p.units.start) { p.units.end..p.units.end } else { p.units.clone() },
        font: p.slot,
        width: p.width,
        space: p.space,
        hyphen: p.hyphen,
    });
    if let Some(changes) = rich.justify_line(&mut worker.registry, &mut worker.words, &ctx.input.units, input, options)
    {
        for (piece, (width, additions)) in pieces.iter_mut().zip(changes.pieces()) {
            if !additions.is_empty() {
                piece.kashida.extend_from_slice(additions);
                piece.width = width;
            }
        }
    }
}

/// A line that would end at a space which resists a break, or as the line
/// above ends, does so at an earlier space when that leaves it full enough.
fn back_off(
    ctx: &Context<'_>,
    tokens: &[Unit],
    start: usize,
    z: usize,
    width: f64,
    above: Option<(&super::stacks::Paragraph<'_>, &super::stacks::Edge)>,
) -> usize {
    let space = |i: usize| tokens.get(i).is_some_and(|t| t.piece.space);
    let after = |mut i: usize| {
        while space(i) {
            i += 1;
        }
        i
    };
    let resists = |from: usize, to: usize| {
        from < to && ctx.input.resists(tokens[from].piece.units.start..tokens[to - 1].piece.units.end)
    };
    let mut end = z;
    while end > start && space(end - 1) {
        end -= 1;
    }
    let faulty = |to: usize, after: usize| {
        let runs = || tokens[start..to].iter().map(|t| (t.piece.units.clone(), t.piece.space));
        resists(to, after) || above.is_some_and(|(p, edge)| p.line_end(runs()).stacks(edge))
    };
    if end == start || end == z && !space(z) || !faulty(end, after(z)) {
        return z;
    }
    let Some(k) = (start + 1..end).rev().find(|&k| space(k) && !space(k - 1) && !faulty(k, after(k))) else {
        return z;
    };
    let natural = tokens[start..k].iter().map(|t| t.piece.width).sum::<f64>();
    let gaps = tokens[start..k].iter().filter(|t| t.piece.space).map(|t| t.piece.width);
    let full = if ctx.style.align == Alignment::Justify {
        let count = gaps.clone().count() as f64;
        count > 0. && (gaps.sum::<f64>() + width - natural) / (count * ctx.faces.space) <= ctx.style.max_space
    } else {
        natural >= width / 2.
    };
    if full { k } else { z }
}

pub(super) fn set(
    worker: &mut Typesetter,
    mut segmentation: Segmentation<'_>,
    ink: &mut Ink,
    ctx: &Context<'_>,
    widths: &Widths<'_>,
    lines: &mut Vec<Arc<Line>>,
    split_words: bool,
) -> Result<(bool, bool)> {
    let mut tokens = units(worker, &mut segmentation, ink, ctx, true)?;
    let mut plan = super::planned::ends(worker, ink, ctx, widths, &tokens)?;
    let mut runt = false;
    let narrowest = widths.sizes.iter().copied().fold(f64::INFINITY, f64::min);
    // A paragraph with a word that the dictionary divides is set word by
    // word, unless it keeps the compounds of postext 1.4. The ragged words
    // of a drawn part have no zone and are cut between letters.
    let drawn = ctx.style.hyphenate && ctx.style.align != Alignment::Justify && ctx.style.zone.is_none();
    let by_words = ctx.input.divided(ctx.style)
        && !drawn
        && !(super::keeps_compounds(ctx.style) && super::repeat::compound(&ctx.text.value));
    let plain = !(widths.whole_words && narrowest <= 0.01)
        && !by_words
        && ctx.input.addresses.is_empty()
        && ctx.input.costs.is_empty()
        && ctx.style.stacks.is_none()
        && ctx.input.plain_words(ctx.text, ctx.style)
        && !(super::script::mask(worker, ctx) != 0 && super::script::needs_context(&ctx.input.units))
        && !tokens.iter().any(|t| {
            t.piece.width > narrowest
                && (t.number
                    || t.composite
                    || super::script::mixed(worker, ctx, &t.piece) != 0
                    || ctx.input.units[t.piece.units.clone()].iter().copied().any(super::number::group))
        });
    let stacks = ctx.style.stacks.map(|stacks| super::stacks::Paragraph { stacks, input: ctx.input });
    let mut above = None;
    // A language's own shaping measures a word whole, and its two
    // sides again at the cut a line uses.
    // So does the breaker of words with a style, or with rules on where a
    // line ends, in the text that has no language of its own. The rest of a
    // word is there as wide as the word without its head.
    let keep_parts = ctx.input.standalone == Some(super::standalone::Kind::Plain)
        && ctx.style.text.host_shaping
        && !ctx.style.optimal;
    let whole = !keep_parts
        && ctx.style.text.host_shaping
        && !ctx.style.optimal
        && !ctx.style.writing.vertical()
        && !(ctx.style.stacks.is_none() && ctx.input.plain_greedy(ctx.text, ctx.style));
    let divided_words = !ctx.style.optimal && ctx.input.divided(ctx.style) || whole;
    // The hyphen or dash inside a word is such a cut as well, except in
    // text of one style without a language, set part by part.
    let first_fit = ctx.style.text.host_shaping && !ctx.style.optimal && !ctx.input.plain_greedy(ctx.text, ctx.style);
    let shaped = !ctx.style.optimal
        && !ctx.style.writing.vertical()
        && !(ctx.style.text.shaping_language().is_empty() && ctx.input.plain_words(ctx.text, ctx.style));
    let host = ctx.style.text.host_shaping;
    let dash = |units: &[u16]| shaped && units.iter().any(|c| *c == 0x2D || (0x2010..=0x2015).contains(c));
    // So is a slash, or a typed U+200B.
    let joined = |word: &std::ops::Range<usize>| {
        let units = &ctx.input.units[word.clone()];
        units.contains(&u16::from(b'/'))
            || dash(units)
            || (word.start + 1..word.end).any(|at| ctx.input.joint(at) == Some(false) && ctx.input.authored_break(at))
    };
    // The plain path has one style. Measure its fallback space once
    // and avoid storing an extra advance on every ordinary word.
    let gap = if plain
        && ctx.input.hang_spaces
        && let Some(at) = ctx.input.units.iter().position(|&c| c == 0x3000)
    {
        ink.measure(worker, ctx, &Piece::new(at..at + 1, 0, 0, false, 0.))?
    } else {
        0.
    };
    let trim = |p: &Piece| {
        if gap > 0. && !p.hyphen && ctx.input.units[p.units.end - 1] == 0x3000 { gap } else { 0. }
    };
    let first_line = lines.len();
    let mut start = 0;
    let mut n = 0;
    let mut left = 0.;
    let mut forced = false;
    let mut syllables = 0;
    let mut fitting: Option<super::fit::Word> = None;
    let tolerance = if plain { super::fit::EPSILON } else { 1e-8 };
    let mut pieces = vec![];
    while start < tokens.len() {
        if tokens[start].piece.space {
            start += 1;
            continue;
        }
        let (width, indent) = widths.at(n);
        let mut adjustment = 0.;
        let number = tokens[start].number;
        let item = &mut tokens[start].piece;
        if fitting.is_none()
            && split_words
            && plain
            && !number
            && !ctx.style.rules.has_overrides()
            && item.width > width + tolerance + trim(item)
        {
            fitting = super::fit::Word::prepare(worker, ink, ctx, item)?;
        }
        if let Some(word) = &mut fitting {
            let (end, reserved) = word.take(width);
            let mut first = item.clone();
            first.units.end = end;
            first.width = ink.measure(worker, ctx, &first)?;
            forced = true;
            if end < item.units.end {
                item.units.start = end;
                lines.push(ink.line(
                    worker,
                    ctx,
                    LineSpec {
                        pieces: std::slice::from_ref(&first),
                        width,
                        indent,
                        natural: reserved,
                        ratio: None,
                        tracking: 0.,
                        hyphenated: false,
                        hard: false,
                        last: false,
                    },
                )?);
                n += 1;
                continue;
            }
            // The final suffix can share a line with subsequent words.
            // Keep the remaining width calculation distinct from ink.
            adjustment = reserved - first.width;
            *item = first;
            fitting = None;
        }
        // The hyphen that opens the line takes its room from it.
        let lead = super::repeat::mark(worker, ink, ctx, &tokens[start].piece)?;
        let mut z = start;
        let carried = std::mem::take(&mut left);
        let mut sum = adjustment + carried + lead.as_ref().map_or(0., |p| p.width);
        let mut last = None;
        let mut fallback = None;
        // The last break that adds no hyphen, and the last syllable of a word
        // that another run touches: 1.x sends such a group down as a whole.
        let mut bare = None;
        let mut within = None;
        let mut room = width - sum;
        let mut prefix = start;
        let mut before = sum;
        if let Some((end, hyphen)) = plan.as_mut().and_then(Iterator::next) {
            z = end;
            last = Some((end, hyphen, false));
        }
        while plan.is_none() && z < tokens.len() {
            let item = &tokens[z];
            // Compare a shaped prefix with the available measure. Adding
            // individual syllable advances would drop kerning at joints
            // which remain inside this line.
            let at = item.piece.units.start;
            let extend = (!plain || divided_words)
                && z > start
                && !item.piece.space
                && (whole || ctx.input.breaks.binary_search_by_key(&(at as u32), |b| b.at).is_ok())
                && tokens[z - 1].piece.joins(&item.piece, ctx.input)
                && (whole || shaped || !ctx.input.inside_address(at));
            if first_fit
                && z > start
                && !item.piece.space
                && !tokens[z - 1].piece.space
                && !tokens[z - 1].piece.joins(&item.piece, ctx.input)
            {
                let syllable = last.filter(|l| l.1).or(fallback);
                within = syllable.or(within);
                last = last.filter(|l| !l.1).or(bare);
                fallback = None;
            }
            let next = if z > start
                && let Some(join) = ctx.input.code_join(at)
            {
                sum + join + item.piece.width
            } else if extend
                && (divided_words
                    || ctx.style.zone.is_some()
                    // The kerning of a URL that continues here is measured
                    // from this line's first character, including a leading
                    // dot. The final segment uses this same advance.
                    || shaped && ctx.input.inside_address(at)
                    || joined(&(tokens[prefix].piece.units.start..item.piece.units.end)))
            {
                let mut joined = item.piece.clone();
                joined.units.start = tokens[prefix].piece.units.start;
                before + ink.measure(worker, ctx, &joined)?
            } else {
                if !extend {
                    prefix = z;
                    before = sum;
                }
                sum + item.piece.width
            };
            if !item.piece.space && next > width + tolerance + trim(&item.piece) {
                break;
            }
            // The zone is the gap left by moving the entire word.
            // Ignore the spaces immediately before it.
            if item.piece.space && z > start && !tokens[z - 1].piece.space {
                room = width - sum;
            }
            sum = next;
            z += 1;
            if let Some(hyphen) = item.end {
                let dictionary = hyphen && !ctx.input.authored_break(item.piece.units.end);
                if hyphen {
                    let mut with = item.piece.clone();
                    with.hyphen = true;
                    let added = ink.measure(worker, ctx, &with)? - item.piece.width;
                    let mut over = sum + added - width - if host { tolerance } else { 0. };
                    if over > 0. && host && plain && !whole {
                        // 1.x takes the mark where the syllables of the line,
                        // closer together in their whole words, leave it room.
                        for pair in tokens[start..z].windows(2).filter(|p| p[0].end == Some(true)) {
                            let mut both = pair[0].piece.clone();
                            both.units.end = pair[1].piece.units.end;
                            let apart = pair[0].piece.width + pair[1].piece.width;
                            let kern = apart - ink.measure(worker, ctx, &both)?;
                            over -= if kern > tolerance { kern } else { 0. };
                        }
                    }
                    if over > 0. {
                        continue;
                    }
                }
                if dictionary && ctx.style.zone.is_some_and(|zone| syllables >= 2 || room <= zone) {
                    // A word wider than an empty line may still be
                    // divided. Prefer any regular break, even earlier
                    // in the word. Emergency cuts reset the run.
                    fallback = Some((z, true, false));
                } else {
                    last = Some((z, hyphen, dictionary));
                    if !hyphen {
                        bare = last;
                    }
                }
            }
        }
        let mut division = None;
        let mut divided = false;
        let used_fallback = last.is_none() && fallback.is_some();
        let last = last.or(fallback).or(within);
        pieces.clear();
        let mut dictionary = false;
        let mut hyphen = false;
        // The syllables of a word can fit where none of them fits with its mark.
        let mark_overflows =
            !plain && z > start && z < tokens.len() && last.is_none() && tokens[z - 1].end == Some(true);
        let mut parts = Vec::new();
        let several = mark_overflows && z > start + 1;
        if (z == start || mark_overflows) && split_words && by_words && (several || ctx.style.zone.is_some()) {
            parts = super::forced::rejoin(worker, ink, ctx, &mut tokens, start)?;
        }
        // A style boundary inside a word is not an ordinary breakpoint.
        // If that word opens the line, try a syllable of the next run
        // in the remaining measure before breaking at the style change.
        let glued = if z > start
            && z < tokens.len()
            && split_words
            && !plain
            && plan.is_none()
            && last.is_none()
            && !mark_overflows
            && ctx.input.standalone.is_some()
            && !tokens[z].piece.space
            && !tokens[z - 1].piece.space
            && tokens[z].piece.slot != tokens[z - 1].piece.slot
            && ctx.input.stacked.is_empty()
        {
            emergency(worker, segmentation.lang, ink, ctx, &tokens[z], width - sum, false)?
                .filter(|cut| matches!(cut.division, Some(WordDivision::Syllable)))
        } else {
            None
        };
        if let Some(cut) = glued {
            for token in &tokens[start..z] {
                Piece::append(&mut pieces, token.piece.clone(), ctx.input);
            }
            forced = true;
            hyphen = cut.head.hyphen;
            divided = true;
            division = cut.division;
            pieces.push(cut.head);
            tokens[z].piece = cut.rest;
            start = z;
        } else if (z == start || mark_overflows)
            && split_words
            && let Some(cut) = emergency(
                worker,
                segmentation.lang,
                ink,
                ctx,
                &tokens[start],
                width - lead.as_ref().map_or(0., |p| p.width),
                plain,
            )?
        {
            forced |= !number;
            hyphen = cut.head.hyphen;
            divided = !plain;
            division = cut.division;
            pieces.push(cut.head);
            tokens[start].piece = cut.rest;
            // A line no wider than the zone takes no dictionary break.
            if ctx.style.zone.map_or(several, |zone| widths.at(n + 1).0 > zone) {
                super::forced::reopen(worker, ink, ctx, &mut tokens, start, parts)?;
            }
        } else {
            if z < tokens.len() {
                if let Some((end, h, chosen)) = last {
                    if used_fallback {
                        division = Some(WordDivision::Syllable);
                    }
                    dictionary = chosen;
                    z = end;
                    hyphen = h
                } else {
                    forced |= z != start || !number;
                    z = z.max(start + 1);
                    // The parts of a word stay together on a line without room.
                    while width <= 0.01 && z < tokens.len() && !tokens[z].piece.space && tokens[z - 1].end == Some(true)
                    {
                        z += 1;
                    }
                }
                if plan.is_none() && !hyphen && (!ctx.input.costs.is_empty() || above.is_some()) {
                    z = back_off(ctx, &tokens, start, z, width, stacks.as_ref().zip(above.as_ref()));
                }
            }
            // If a line cannot hold both scripts, back off before the pair.
            // At the start of the line even an oversized pair stays whole.
            if !ctx.input.stacked.is_empty()
                && z > start
                && z < tokens.len()
                && ctx.input.stacked.binary_search(&(tokens[z].piece.units.start as u32)).is_ok()
            {
                if z == start + 1 {
                    z += 1;
                } else {
                    z -= 1;
                }
            }
            for token in &tokens[start..z] {
                let piece = token.piece.clone();
                if let Some(previous) = pieces.last_mut()
                    && let Some(join) = ctx.input.code_join(piece.units.start)
                {
                    previous.units.end = piece.units.end;
                    previous.width += join + piece.width;
                } else if whole || ctx.input.breaks.binary_search_by_key(&(piece.units.start as u32), |b| b.at).is_ok()
                {
                    Piece::append(&mut pieces, piece, ctx.input);
                } else {
                    pieces.push(piece);
                }
            }
            // In the formatted fallback for an overwide dictionary
            // word, each intact word on the line is a single measured
            // box. Keep real divisions, but drop its unused joints.
            let greedy_words = ctx.style.optimal && by_words && plan.is_none();
            if greedy_words || !ctx.input.boundaries.is_empty() {
                for part in &mut pieces {
                    if !ctx.input.inside_address(part.units.start) {
                        part.cuts.clear();
                    }
                }
            }
            // Greedy formatted words retain the kerning across unused
            // joints. Only the chosen break separates measured chunks.
            for part in pieces.iter_mut().filter(|p| {
                !p.cuts.is_empty()
                    && (ctx.input.inside_address(p.units.start)
                        || divided_words
                        || (!plain && !keep_parts && (ctx.style.zone.is_some() || joined(&p.units))))
            }) {
                part.cuts.clear();
                part.width = ink.measure(worker, ctx, part)?;
            }
            start = z;
            while pieces.last().is_some_and(|p| p.space) {
                pieces.pop();
            }
            // What is left of a word that 1.x measured whole is as wide as the
            // word without its head.
            if whole && let Some(p) = pieces.first_mut() {
                p.width += carried;
            }
            let joined = |i: usize| tokens[i - 1].piece.joins(&tokens[i].piece, ctx.input);
            if whole && z < tokens.len() && joined(z) {
                let to = (z..tokens.len()).find(|&i| !joined(i)).unwrap_or(tokens.len());
                if let Some(head) = pieces.last() {
                    let mut word = head.clone();
                    word.units.end = tokens[to - 1].piece.units.end;
                    let mut rest = word.clone();
                    rest.units.start = head.units.end;
                    // A word can span three or more lines. A correction
                    // already charged to its current head belongs to the
                    // preceding cut, not to the next one.
                    let charged = if pieces.len() == 1 && ctx.input.standalone.is_some() { carried } else { 0. };
                    left =
                        ink.measure(worker, ctx, &word)? - (head.width - charged) - ink.measure(worker, ctx, &rest)?;
                }
            }
            if hyphen && let Some(p) = pieces.last_mut() {
                p.hyphen = true;
                if host && !whole {
                    // The parts were measured one by one, and the hyphen is another.
                    let mut bare = p.clone();
                    bare.hyphen = false;
                    p.width += ink.measure(worker, ctx, p)? - ink.measure(worker, ctx, &bare)?;
                } else {
                    p.width = ink.measure(worker, ctx, p)?;
                }
                if !keep_parts {
                    p.cuts.clear();
                }
            }
        }
        syllables = if dictionary { syllables + 1 } else { 0 };
        if pieces.is_empty() {
            continue;
        }
        if let Some(mark) = lead {
            pieces.insert(0, mark);
        }
        super::ideographic::join(ctx, &mut pieces);
        ink.split_hyphen(worker, ctx, &mut pieces)?;
        let is_last = start == tokens.len();
        if !is_last && ctx.style.align == Alignment::Justify && ctx.style.kashida.is_some() {
            justify(worker, segmentation.rich, ctx, &mut pieces, width);
        }
        above = stacks.as_ref().map(|s| s.line_end(pieces.iter().map(|p| (p.units.clone(), p.space))));
        let mut natural = pieces.iter().map(|p| p.width).sum::<f64>() + adjustment;
        // The fit can borrow the last gap, but only on the line where
        // it was needed. Never stretch an ordinary internal gap here.
        let mut hanging_advance = 0.;
        if gap > 0. && natural > width + tolerance && natural - gap <= width + tolerance {
            hanging_advance = trim(pieces.last().unwrap());
            natural -= hanging_advance;
        }
        let width = width + hanging_advance;
        let spaces = pieces.iter().filter(|p| p.space).count();
        let ratio = if !is_last && ctx.style.align == Alignment::Justify && spaces != 0 {
            let ink_width = pieces.iter().filter(|p| !p.space).map(|p| p.width).sum::<f64>();
            Some((width - ink_width) / spaces as f64 / ctx.faces.space)
        } else {
            None
        };
        let at = pieces.last().unwrap().units.end;
        let joint = if !hyphen
            && !is_last
            && at == tokens[start].piece.units.start
            // A line can end between the parts of framed code at no cost.
            && ctx.input.example(at).is_none_or(|code| code.units.start == at)
            && (!plain || divided_words || ctx.input.word_end(at))
        {
            ctx.input.joint(at)
        } else {
            None
        };
        let spec = LineSpec {
            pieces: &pieces,
            width,
            indent,
            natural,
            ratio,
            tracking: 0.0,
            hyphenated: hyphen || divided || joint.is_some(),
            hard: joint == Some(true) || divided && at > 0 && ctx.input.units[at - 1] == u16::from(b'-'),
            last: is_last,
        };
        let mut output = ink.line(worker, ctx, spec)?;
        if let Some(kind) = division {
            Arc::make_mut(&mut output).word_divided = Some(kind);
        }
        if hanging_advance > 0. {
            Arc::make_mut(&mut output).hanging_advance = hanging_advance;
        }
        runt = plan.is_some() && is_last && n > 0 && natural < super::planned::least(ctx);
        lines.push(output);
        n += 1;
    }
    if (!plain || divided_words) && ctx.input.plain_greedy(ctx.text, ctx.style) {
        for line in &mut lines[first_line..] {
            Arc::make_mut(line).formatted_fallback = true;
        }
    }
    if (forced || ctx.input.hang_spaces) && plain && ctx.style.optimal {
        for line in &mut lines[first_line..] {
            Arc::make_mut(line).plain_fallback = true;
        }
    }
    Ok((runt, forced))
}
