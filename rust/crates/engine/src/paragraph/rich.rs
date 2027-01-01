use super::ink::{Context, Ink, LineSpec, Piece};
use super::{Input, Line, Widths};
use crate::{Alignment, Error, Result, Typesetter};
use postext_measure::rich::{
    NativeBreaks, Opportunity, RichParagraphMeasurer, RichParams,
    tokenize::{ends_in_geminate, is_breaking_space_u16},
};
use postext_measure::rich::{NativeLayout, NativeParagraph, WordAdvance};
use std::sync::Arc;

/// A break at a slash or a discretionary source character need not
/// insert a hyphen. A URL may break at a dash without repeating it.
pub(super) fn division(
    input: &Input,
    line: &postext_measure::rich::LineWork,
    at: usize,
    undivided: bool,
    inserted: bool,
) -> (bool, bool) {
    let divided = !line.is_last_line && input.after_joined_dash(at)
        || line.hyphenated
            && !(undivided
                && !line.hard_hyphen
                && !inserted
                && (input.authored_break(at) || at > 0 && input.units[at - 1] == u16::from(b'/')));
    (divided, line.hard_hyphen && !input.inside_address(at))
}

/// Whether a word is longer than any address, a file written in the text,
/// or has so many breaks that its parts take as long to measure: hundreds of
/// marks one after another. Chinese and Japanese have no words here, and the
/// scripts of Southeast Asia, without spaces either, have very long ones.
fn endless(input: &Input) -> bool {
    let joined = |u: &u16| matches!(u, 0x21..=0x7e | 0xa1..=0x1fff | 0x200b..=0x2027 | 0x2030..=0x205e | 0x2060);
    let mut from = 0;
    input.units.len() > 256
        && input.units.split(|u| !joined(u)).any(|word| {
            let start = from;
            from += word.len() + 1;
            let before = |at: usize| input.breaks.partition_point(|b| (b.at as usize) < at);
            word.len() > 2048
                || word.len() > 256
                    && word.len() * (before(start + word.len()) - before(start)) > 120_000
                    && !word.iter().any(|u| (0xe00..0x1100).contains(u) || (0x1780..0x1800).contains(u))
        })
}

pub(super) fn set(
    worker: &mut Typesetter,
    rich: &mut RichParagraphMeasurer,
    ink: &mut Ink,
    ctx: &Context<'_>,
    widths: &Widths<'_>,
    lines: &mut Vec<Arc<Line>>,
    trial: super::shorten::Trial<'_>,
) -> Result<Option<bool>> {
    let p = ctx.style;
    let input = ctx.input;
    // A plain Latin-1 slash pair consists of two independently
    // measured words even when both fit on the same line.
    if !input.slash_breaks
        && !input.breaks.is_empty()
        && input.units.contains(&u16::from(b'/'))
        && input.plain_words(ctx.text, p)
        && input.breaks.iter().any(|b| {
            let at = b.at as usize;
            b.bare
                && at > 0
                && at < input.units.len()
                && input.units[at - 1] == u16::from(b'/')
                && !input.inside_address(at - 1)
                && char::from_u32(u32::from(input.units[at])).is_some_and(super::slash::plain_after)
        })
    {
        return Ok(None);
    }
    if (input.hang_spaces || !input.costs.is_empty() || p.stacks.is_some()) && !p.optimal {
        return Ok(None);
    }
    let space = ctx.faces.space;
    let ragged = p.align != Alignment::Justify;
    let (preset, count, length) = p.kashida.unwrap_or_default();
    // 1.x measures text without a language by the parts between all the
    // breaks of Unicode, also where no line of the paragraph can end.
    let plain = match input.standalone {
        Some(super::standalone::Kind::Plain) => true,
        Some(super::standalone::Kind::Styled) => false,
        None if p.optimal => super::unstyled(ctx.text, p),
        None => p.stacks.is_none() && super::plain_greedy(ctx.text, p),
    };
    // Plain greedy lines have the same tolerance with any language.
    // The usual first and subsequent measures fit on the stack.
    let ease = if plain && !p.optimal { super::fit::EPSILON } else { 0. };
    let pair;
    let adjusted;
    let sizes: &[f64] = match widths.sizes.as_slice() {
        sizes if ease == 0. => sizes,
        [first, rest] => {
            pair = [first + ease, rest + ease];
            &pair
        }
        sizes => {
            adjusted = sizes.iter().map(|w| w + ease).collect::<Vec<_>>();
            &adjusted
        }
    };
    let mut options = RichParams {
        fonts: &ctx.faces.specs,
        face_reads_script_mask: super::script::mask(worker, ctx),
        widths: sizes,
        indents: &widths.indents,
        uniform_from: Some((widths.sizes.len() - 1) as u32),
        avoid_hyphen_at_lines: widths.avoid,
        hyphen_dict: None,
        hyphen_left_min: 2,
        hyphen_right_min: 2,
        hyphen_min_word_len: 5,
        should_hyphenate: false,
        greedy: !p.optimal,
        ragged,
        base_rtl: p.rtl,
        arabic_numbers: p.arabic_numbers,
        script_context_enabled: p.script_context,
        has_measure_lang: !p.text.shaping_language().is_empty(),
        own_pieces: !p.text.shaping_language().is_empty(),
        fallback_script: super::script::fallback(ctx),
        slash_breaks: input.slash_breaks,
        kashida_enabled: p.kashida.is_some() && !ragged,
        kashida_preset: preset,
        kashida_per_word: count,
        kashida_max_length_px: length,
        letter_spacing_px: p.text.tracking,
        word_spacing_px: p.text.word_spacing,
        normal_space_width: if ragged { 0.0 } else { space },
        space_width: space,
        max_stretch_ratio: if ragged { 1.0 } else { p.max_space },
        min_shrink_ratio: if ragged { 1.0 } else { p.min_space },
        runt_penalty: p.runt.0,
        runt_min_width: if p.runt.0 > 0.0 { p.runt.1 * space } else { 0.0 },
        runt_graded: p.runt.2,
        looseness: widths.looseness,
        tracking_per_char: if ragged { 0.0 } else { p.justify_tracking },
        ragged_stretch: if ragged { 3.0 * p.text.size } else { 0.0 },
        hyphenation_zone: p.zone,
        ladder_run: if p.ladder.1 > 0.0 { p.ladder.0 } else { 0 },
        ladder_demerits: p.ladder.1,
        last_word_demerits: p.last_word_cost,
        extra_hyphen_penalty: p.hyphen_cost,
    };
    // A contextual word takes the formatted breaker even without
    // explicit markup. Its terminal space belongs to the source gap.
    let mut groups = input.groups.clone();
    for (i, group) in groups.iter_mut().enumerate() {
        group.reads_script = super::script::group_mask(worker, ctx, i + 1);
    }
    let reads = options.face_reads_script_mask != 0 || groups.iter().any(|g| g.reads_script != 0);
    let contextual = !p.rtl && reads && super::script::needs_context(&input.units);
    if p.text.host_shaping
        && !contextual
        && input.plain_greedy(ctx.text, p)
        && (1..input.units.len()).any(|at| super::dash::host_numeric(&input.units, at))
    {
        return Ok(None);
    }
    if reads && super::script::labelled(worker, ctx) {
        return Ok(None);
    }
    // Text without a style, and without a cut of the dictionary, is measured
    // by the parts between its other breaks. A slash or a typed U+200B at a
    // line's end divides no word there.
    // Words that come from a list are measured with the word they touch.
    // Tracking takes the breaker of words, which divides every compound.
    let compounds = input.whole_compounds && p.text.tracking == 0.;
    let undivided = !contextual
        && !input.units.iter().any(|&u| super::input::word_list(u))
        && (compounds || !input.divided(p) && input.plain_words(ctx.text, p));
    // The parts of a word are measured from its start, in the square of its
    // length. Those of a pasted file are measured one by one.
    let endless = !contextual && endless(input);
    options.own_pieces &= !(undivided && p.optimal || endless);
    let retain = !input.character_spaces.is_empty();
    let isolates = super::direction::isolates(ctx);
    let labels = if options.tracking_per_char > 0. { input.labels() } else { vec![] };
    let stacks = p.stacks.map(|stacks| super::stacks::Paragraph { stacks, input });
    // Script-sensitive words take the formatted path, even without marks.
    let mut parts = if p.text.host_shaping && plain && !contextual {
        super::dash::parts(&input.units, &input.breaks, ragged && p.optimal)
    } else {
        vec![]
    };
    // Greedy tokens have no internal segments. Use the plain Unicode
    // walker where it must expose both sides of a closed dash.
    if !p.optimal && parts.iter().any(|&at| super::dash::protected(&input.units, at as usize)) {
        return Ok(None);
    }
    if input.standalone == Some(super::standalone::Kind::Plain) && p.text.host_shaping && !contextual {
        // A question mark ends a segment even inside an address. Numeric
        // compounds have a segment ending at their typed hyphen as well.
        for at in 1..input.units.len() {
            if (input.units[at - 1] == u16::from(b'?') && !is_breaking_space_u16(input.units[at])
                || super::dash::host_numeric(&input.units, at))
                && input.breaks.binary_search_by_key(&(at as u32), |b| b.at).is_err()
            {
                parts.push(at as u32);
            }
        }
        parts.sort_unstable();
        parts.dedup();
    }
    if !input.halves.is_empty() {
        parts.extend(&input.halves);
        parts.sort_unstable();
        parts.dedup();
    }
    let mut points = std::borrow::Cow::from(&input.breaks);
    if !parts.is_empty() {
        let points = points.to_mut();
        points.extend(parts.iter().map(|&at| Opportunity { at, bare: true }));
        points.sort_unstable_by_key(|b| b.at);
    }
    let breaks = NativeBreaks {
        edges: stacks.as_ref().map(|s| s as _),
        isolates: &isolates,
        points: &points,
        fixed: if retain && !options.greedy { &input.character_spaces } else { &input.fixed },
        objects: &input.advances,
        costs: &input.costs,
        labels: &labels,
        rigid: &input.rigid,
        label: input.label.map(|(at, right)| (at, right, p.indent)),
        stacked: &input.stacked,
        separate_pieces: endless
            || undivided && p.optimal
            // Tracked text and text with an address are measured by whole words.
            || p.text.host_shaping
                // Rules on where a line ends take the breaker of whole words.
                && plain
                && p.text.tracking == 0.
                && input.addresses.is_empty()
                && !contextual
                && !p.rtl
                && ctx.text.spans.len() == 1
                && ctx.text.spans.iter().all(|s| s.marks == Default::default() && s.role == crate::Inline::Text),
    };
    let cells = super::vertical::Cells::new(ctx);
    // A word with a fallback U+3000 often needs a shaped advance.
    // Supply it once, before the first optimal trial. An indivisible
    // word wider than every available measure already rules out that
    // trial. Its internal space can hang only on the plain path.
    let prepared = !cells.is_empty()
        || input.hang_spaces
        || !input.boundaries.is_empty()
        || input.has_over()
        || input.standalone.is_some() && !input.kept.is_empty();
    let supplied = if prepared { exceptional_words(worker, ink, ctx, &options, &cells)? } else { vec![] };
    if input.hang_spaces && !supplied.is_empty() && options.tracking_per_char == 0. {
        let widest = widths.sizes.iter().copied().fold(0., f64::max);
        if supplied.iter().any(|w| {
            let at = w.start as usize;
            let word = &input.units[at..at + w.len as usize];
            w.width > widest + 0.5
                && word.contains(&0x3000)
                && word.iter().all(|&u| u == 0x3000 || (u < 128 && (u as u8).is_ascii_alphanumeric()))
        }) {
            return Ok(None);
        }
    }
    let native = NativeParagraph { breaks, words: &supplied, retain_spaces: retain, groups: &groups };
    let mut fallback = false;
    let kept = |b: &&Opportunity| {
        b.bare && input.units[b.at as usize - 1] == u16::from(b'-') && !input.inside_address(b.at as usize)
    };
    let mut closed: Vec<_> =
        if compounds && !options.greedy { input.breaks.iter().filter(kept).map(|b| b.at).collect() } else { vec![] };
    if !parts.is_empty() {
        closed.extend(parts);
        closed.sort_unstable();
    }
    let leads = super::repeat::leads(worker, ink, ctx)?;
    let classes = postext_measure::rich::BreakClasses { leads: &leads, closed: &closed, ..input.break_classes() };
    let openings = input.openings();
    let marked_spaces =
        rich.formatted_exchange() && (p.zone.is_some() || p.hyphenate || ctx.text.value.contains('\u{ad}'));
    let measured = match rich.measure_classified(
        &mut worker.registry,
        &mut worker.words,
        &input.units,
        &input.spans,
        &options,
        NativeLayout { paragraph: native, boundaries: &openings, inline: &input.inline },
        classes,
    ) {
        Some(m) => m,
        None if prepared && !retain => return Ok(None),
        None if retain && !options.greedy => {
            // Plain optimal text groups character spaces with their neighbours.
            // A word wider than an empty line retries in the greedy walker,
            // which can end a line immediately after a character space.
            options.greedy = true;
            fallback = true;
            let Some(m) = rich.measure_classified(
                &mut worker.registry,
                &mut worker.words,
                &input.units,
                &input.spans,
                &options,
                NativeLayout {
                    paragraph: NativeParagraph { breaks: NativeBreaks { fixed: &input.fixed, ..breaks }, ..native },
                    boundaries: &openings,
                    inline: &input.inline,
                },
                classes,
            ) else {
                return Ok(None);
            };
            m
        }
        None => {
            let words = exceptional_words(worker, ink, ctx, &options, &cells)?;
            if words.is_empty() {
                return Ok(None);
            }
            let Some(m) = rich.measure_classified(
                &mut worker.registry,
                &mut worker.words,
                &input.units,
                &input.spans,
                &options,
                NativeLayout {
                    paragraph: NativeParagraph { words: &words, ..native },
                    boundaries: &openings,
                    inline: &input.inline,
                },
                classes,
            ) else {
                return Ok(None);
            };
            m
        }
    };
    // A generated label must fit the exact box. The generic rich
    // kernel allows half a pixel of overhang, which can accept a
    // frame too narrow for the last number during a fit search.
    if ctx.label.is_some()
        && measured.lines.iter().enumerate().any(|(i, line)| line.content_width > widths.at(i).0 + 1e-8)
    {
        return Ok(None);
    }
    if !trial.paint(&measured, ctx, marked_spaces && options.greedy, undivided) {
        return Ok(Some(measured.runt));
    }
    let greedy = options.greedy && input.plain_greedy(ctx.text, p);
    let divided = input.divided(p);
    // Words measured whole across the cuts of the dictionary keep no
    // space at a line's end.
    let divisible = greedy && divided;
    let mut at = 0;
    let mut pieces: Vec<Piece> = Vec::new();
    let mut direction = super::direction::Cache::default();
    let mut levels = (!input.code.is_empty() && measured.lines.len() > 1).then(|| direction.prepare(ctx)).flatten();
    for (i, line) in measured.lines.iter().enumerate() {
        pieces.clear();
        while at < input.units.len() && is_breaking_space_u16(input.units[at]) {
            at += 1
        }
        // Tracking was part of the breaker's trial. Restore natural
        // advances before splitting vertical cells or merging runs.
        let loose = ctx.loose_ratio(line.is_last_line, line.space_ratio).is_some();
        let mut removed = 0.;
        let mut positions = postext_measure::rich::tracking_counts(&input.stacked);
        let segments = &measured.segments[line.seg_start..line.seg_start + line.seg_count];
        for (j, seg) in segments.iter().enumerate() {
            // A word ending at a closed dash can have a replacement
            // string for kashida without a generated hyphen.
            let hyphen = seg.text_in_out
                && j + 1 == segments.len()
                && line.hyphenated
                && !line.hard_hyphen
                && seg.text_len != 0
                && measured.text.get(seg.text_start as usize + (seg.text_len - 1) as usize) == Some(&u16::from(b'-'));
            let k = seg.kashida_start as usize;
            let additions = &measured.kashida[k..k + seg.kashida_count as usize];
            if !seg.text_in_out {
                at = seg.text_start as usize
            }
            let length = (seg.text_len as usize)
                .checked_sub(additions.len() + usize::from(hyphen))
                .ok_or_else(|| Error::Layout("invalid generated segment".into()))?;
            let mut end = at + length;
            // The hyphen stands for the raised dot of `l·l`.
            end += usize::from(hyphen && ends_in_geminate(input.units.get(at..=end).unwrap_or_default()));
            if end > input.units.len() {
                return Err(Error::Layout("segment outside input".into()));
            }
            let slot = if seg.is_space && !(marked_spaces && options.greedy) { 0 } else { seg.font_slot as usize };
            let level = seg.level | u8::from(seg.rtl);
            let mut piece = Piece::new(at..end, slot, level, seg.is_space, seg.width);
            // A word with an ideograph or its marks is shaped alone.
            let alone = seg.script_context != 0 && super::script::ideographic(&input.units[at..end]);
            piece.context_script = if alone { 0 } else { super::script::tag(seg.script_context) };
            if loose && line.letter_spacing != 0. && !seg.is_space && !input.fixed(at) {
                use postext_measure::rich::tokenize::joining_script_in;
                if !joining_script_in(&input.units[at..end]) {
                    let count = classes
                        .graphemes(&input.units[at..at + length], at)
                        .map(|n| n + usize::from(hyphen || length == 0))
                        .ok_or_else(|| Error::Layout("unmeasured justification tracking".into()))?;
                    let count = positions(at as u32, length as u32, count);
                    let extra = line.letter_spacing * count as f64;
                    removed += extra;
                    piece.width -= extra;
                }
            }
            piece.rotation = u8::from(p.writing.vertical());
            if length == 0 && !hyphen && classes.leads.iter().any(|l| l.0 as usize == at) {
                pieces.push(super::repeat::head(&piece, piece.width));
                continue;
            }
            piece.hyphen = hyphen;
            piece.kashida = additions.to_vec();
            if input.hang_spaces && input.units[at..end].contains(&0x3000) {
                super::ideographic::split(worker, ink, ctx, &mut pieces, piece)?;
            } else if input.example(at).is_some() || !cells.split(worker, ink, ctx, &piece, &mut pieces)? {
                Piece::append(&mut pieces, piece, input);
            }
            at = end;
        }
        if pieces.is_empty() {
            continue;
        }
        if options.greedy {
            super::ideographic::join(ctx, &mut pieces);
        }
        ink.split_hyphen(worker, ctx, &mut pieces)?;
        // The breaker loses its place in the text after a line that ends
        // inside framed code, so its levels do not hold on the next ones.
        if let Some(levels) = &mut levels {
            levels.apply(worker, ink, ctx, &mut pieces)?;
        }
        let grown = if p.rtl && !p.script_context && line.space_ratio.is_none() {
            super::direction::exact(worker, ink, ctx, &mut pieces)?
        } else {
            0.
        };
        let width = widths.at(i).0;
        let (hyphenated, hard) = division(input, line, at, undivided, pieces.last().is_some_and(|p| p.hyphen));
        let mut output = ink.line(
            worker,
            ctx,
            LineSpec {
                pieces: &pieces,
                width,
                indent: line.indent,
                natural: line.content_width - removed + grown,
                ratio: line.space_ratio.map(|ratio| {
                    let gaps = pieces.iter().filter(|p| p.space).count();
                    if ease > 0. && gaps > 0 { ratio - ease / gaps as f64 / space } else { ratio }
                }),
                tracking: if loose { 0. } else { line.letter_spacing },
                hyphenated,
                hard,
                last: line.is_last_line,
            },
        )?;
        if contextual || divisible {
            Arc::make_mut(&mut output).formatted_fallback = true;
        } else if fallback {
            Arc::make_mut(&mut output).plain_fallback = true;
        }
        lines.push(output);
    }
    Ok(Some(measured.runt))
}

// A vertical word can contain individual cells. In any other mode
// this path runs only after ordinary measurement declined the paragraph.
// Keep all ordinary words in the shared cache. Measure exceptional tokens
// with the same face selection, cluster shaping and tracking as final ink.
fn exceptional_words(
    worker: &mut Typesetter,
    ink: &mut Ink,
    ctx: &Context<'_>,
    opts: &RichParams<'_>,
    cells: &super::vertical::Cells,
) -> Result<Vec<WordAdvance>> {
    use postext_measure::rich::tokenize::{joining_script_in, needs_bidi_u16};
    use unicode_segmentation::UnicodeSegmentation;
    let input = ctx.input;
    let mut result = vec![];
    let mut pieces = vec![];
    for span in &input.spans {
        if input.example(span.start as usize).is_some() {
            continue;
        }
        let mut start = span.start as usize;
        let end = start + span.len as usize;
        let slot = usize::from(span.font_slot);
        let face = &ctx.faces.specs[slot];
        while start < end {
            if is_breaking_space_u16(input.units[start]) {
                start += 1;
                continue;
            }
            let a = start;
            while start < end && !is_breaking_space_u16(input.units[start]) {
                start += 1;
            }
            let raw = &input.units[a..start];
            if input.over(a).is_some() {
                result.push(WordAdvance { start: a as u32, len: raw.len() as u32, width: 0., graphemes: 0 });
                continue;
            }
            if (cells.is_empty() && raw.iter().all(|u| *u < 128)) || joining_script_in(raw) || needs_bidi_u16(raw) {
                continue;
            }
            if input.advances.binary_search_by_key(&(a as u32), |v| v.0).is_ok() {
                continue;
            }
            let point = input.breaks.partition_point(|p| p.at as usize <= a);
            if input.breaks.get(point).is_some_and(|p| (p.at as usize) < start) {
                continue;
            }
            let mut piece = Piece::new(a..start, slot, 0, false, 0.);
            piece.rotation = u8::from(ctx.style.writing.vertical());
            pieces.clear();
            let with_cells = cells.split(worker, ink, ctx, &piece, &mut pieces)?;
            let quoted = if with_cells { None } else { super::cjk::quoted_width(worker, ink, ctx, &piece)? };
            // Reference labels arrive fully resolved at the unplaced API.
            // Shape the caller's spaces, even if a temporary NBSP keeps
            // them inside one word. An authored NBSP keeps its own width.
            let restored = input.standalone.is_some()
                && input.kept.get(input.kept.partition_point(|&u| u < a)).is_some_and(|&u| u < start);
            if !with_cells && quoted.is_none() && !restored {
                let tracking = opts.tracking_per_char > 0. || ctx.spacing(slot).0 != 0.;
                if raw.iter().all(|u| *u < 128)
                    // The table answers for one letter only once it has met
                    // it alone. Its width must not depend on that.
                    || raw.len() > 1
                        && (!tracking || input.break_classes().graphemes(raw, a).is_some())
                        && worker.words.measure(&mut worker.registry, face, raw, false, false).is_some()
                {
                    continue;
                }
            }
            let text = String::from_utf16(raw).map_err(|_| Error::InvalidPosition)?;
            let width = if let Some(width) = quoted {
                width
            } else if with_cells {
                pieces.iter().map(|p| p.width).sum()
            } else {
                ink.measure(worker, ctx, &piece)?
            };
            let combined = pieces.iter().filter(|p| p.combined).map(|p| p.units.len() - 1).sum::<usize>();
            result.push(WordAdvance {
                start: a as u32,
                len: raw.len() as u32,
                width,
                graphemes: text.graphemes(true).count().saturating_sub(combined).max(1) as u32,
            });
        }
    }
    Ok(result)
}
