//! CJK punctuation, kinsoku, grid and vertical runs. The shared solver
//! already computes the final inline advance including automatic gaps.
use super::ink::{Context, Ink, LineSpec, Piece};
use super::{Line, Widths};
use crate::{Alignment, ParagraphStyle, Result, Typesetter};
use postext_measure::cjk::{CJK_EMPTY_SENTINEL, classes::is_cjk_grapheme, layout::*, units::ORIENT_NONE};
use postext_measure::{
    CjkComposer, CjkCompositionCfg, CjkDashMetrics, CjkHanging, CjkLineBreakLevel, CjkParaStartBracket, CjkParams,
    CjkPunctWidth, CjkRegion, CjkRouteMode, CjkSpanIn,
};
use postext_shaping::Direction;
use std::sync::Arc;
use unicode_script::{Script, UnicodeScript};

pub(super) fn applies(text: &str, style: &ParagraphStyle) -> bool {
    !style.rtl
        && !text.is_ascii()
        && text.chars().any(|c| {
            is_cjk_grapheme(c as u32, false)
                && matches!(
                    c.script(),
                    Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul | Script::Bopomofo
                )
        })
}
fn dash_metrics(worker: &mut Typesetter, ctx: &Context<'_>, slot: usize) -> CjkDashMetrics {
    let spec = &ctx.faces.specs[slot];
    let face = spec.faces[0];
    let scale = spec.px / f64::from(face.upem);
    let measure = |worker: &mut Typesetter, c| {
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
    let dash = measure(worker, 0x2014);
    let bar = measure(worker, 0x2015);
    let valid = dash.ink_left.is_finite();
    let bar_valid = bar.ink_left.is_finite();
    CjkDashMetrics {
        em: spec.px,
        central_baseline: spec.px
            * worker
                .fonts
                .get(ctx.faces.ids[slot & 3][0])
                .map_or(crate::FontFace::DEFAULT_CENTRAL_BASELINE, crate::FontFace::central_baseline),
        em_has_ink: valid,
        em_ink_start: dash.ink_left * scale,
        em_ink_end: dash.ink_right * scale,
        em_has_box: valid,
        em_box_ascent: dash.ink_top * scale,
        em_box_descent: -dash.ink_bottom * scale,
        bar_has_ink: bar_valid,
        bar_ink_start: bar.ink_left * scale,
        bar_ink_end: bar.ink_right * scale,
        bar_has_box: bar_valid,
        bar_box_ascent: bar.ink_top * scale,
        bar_box_descent: -bar.ink_bottom * scale,
    }
}

pub(super) fn set(
    worker: &mut Typesetter,
    cjk: &mut CjkComposer,
    direction: &mut super::direction::Cache,
    ink: &mut Ink,
    ctx: &Context<'_>,
    widths: &Widths<'_>,
    lines: &mut Vec<Arc<Line>>,
) -> Result<Option<bool>> {
    let p = ctx.style;
    let v = &p.cjk;
    let input = ctx.input;
    let vertical = p.writing.vertical();
    let em = p.text.size;
    let spans: Vec<_> = input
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
            inserted: false,
            orient: ORIENT_NONE,
            style_key: i as u32,
        })
        .collect();
    let region = match v["region"].as_str() {
        Some("japan" | "ja") => CjkRegion::Japan,
        Some("taiwan") => CjkRegion::Taiwan,
        Some("hongkong" | "hong-kong" | "hongKong") => CjkRegion::HongKong,
        _ => CjkRegion::Mainland,
    };
    let level = match v["lineBreak"].as_str() {
        Some("none") => CjkLineBreakLevel::None,
        Some("basic") => CjkLineBreakLevel::Basic,
        Some("strict") => CjkLineBreakLevel::Strict,
        Some("ja-strict") => CjkLineBreakLevel::JaStrict,
        Some("ja-very-strict") => CjkLineBreakLevel::JaVeryStrict,
        Some("ja-loose") => CjkLineBreakLevel::JaLoose,
        _ => CjkLineBreakLevel::Gb,
    };
    let composition = CjkCompositionCfg {
        region,
        vertical,
        punctuation_width: match v["punctuationWidth"].as_str() {
            Some("fullwidth") => CjkPunctWidth::Fullwidth,
            Some("halfwidth") => CjkPunctWidth::Halfwidth,
            Some("line-end-half") => CjkPunctWidth::LineEndHalf,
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
    };
    let mut metrics = [CjkDashMetrics::default(); postext_measure::rich::tokenize::NATIVE_FONT_SLOTS];
    let mut present = 1u16;
    for span in &input.spans {
        present |= 1u16 << span.font_slot;
    }
    for (i, metric) in metrics.iter_mut().enumerate() {
        if present & (1u16 << i) != 0 {
            *metric = dash_metrics(worker, ctx, i);
        }
    }
    let params = CjkParams {
        fonts: &ctx.faces.specs,
        dash_metrics: &metrics,
        measures: &widths.sizes,
        indents: &widths.indents,
        raw_indent_0: widths.indents[0],
        composition,
        level,
        vert_region: region,
        upright_digits: v["uprightDigits"].as_u64().unwrap_or(2).min(4) as u8,
        route: if region == CjkRegion::Japan { CjkRouteMode::Dashes } else { CjkRouteMode::Chinese },
        justify: p.align == Alignment::Justify,
        letter_spacing_px: p.text.tracking,
        em,
        tracking_cap: em * 0.5,
        normal_space: ctx.faces.space,
        runt_penalty: p.runt.0,
        looseness: widths.looseness,
        label_length: 0,
    };
    let count = cjk.compose_with_objects(
        &mut worker.registry,
        &mut worker.words,
        &input.units,
        &spans,
        &params,
        &input.advances,
    );
    if count == 0 {
        return Ok(None);
    }
    if count == CJK_EMPTY_SENTINEL {
        return Ok(Some(false));
    }
    let mut levels = direction.prepare(ctx);
    let out = &cjk.out;
    let mut pieces = vec![];
    let mut at = 0;
    let start = lines.len();
    for i in 0..count as usize {
        pieces.clear();
        let loc = &out.lines_u32[i * 3..];
        let dim = &out.lines_f64[i * 4..];
        for index in loc[0] as usize..(loc[0] + loc[1]) as usize {
            let seg = &out.segs_u32[3 * index..];
            let f = &out.segs_f64[5 * index..];
            let flags = seg[2];
            // The kernel uses the same flag for inserted gaps and for
            // authored aki spaces. Only inserted gaps are source-less.
            if flags & CJK_SEG_FLAG_AUTOSPACE != 0 && seg[1] == 0 {
                let piece = Piece::new(at..at, 0, 0, true, f[0]);
                pieces.push(piece);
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
            piece.rotation = u8::from(vertical && flags & CJK_SEG_FLAG_ORIENT_SIDEWAYS != 0);
            piece.combined = flags & CJK_SEG_FLAG_TCY != 0;
            piece.extra_tracking = f[1];
            piece.ink = f[2];
            if flags & CJK_SEG_FLAG_HAS_INK_SCALE != 0 {
                piece.scale = f[3]
            }
            piece.shift = f[4];
            pieces.push(piece);
            at = end;
        }
        if pieces.is_empty() {
            continue;
        }
        if let Some(directions) = &mut levels {
            directions.apply(worker, ink, ctx, &mut pieces)?;
        }
        let mut line = ink.line(
            worker,
            ctx,
            LineSpec {
                pieces: &pieces,
                width: widths.at(i).0,
                indent: dim[0],
                natural: dim[1],
                ratio: None,
                tracking: 0.0,
                hyphenated: false,
                hard: false,
                last: loc[2] & CJK_LINE_FLAG_IS_LAST != 0,
            },
        )?;
        if loc[2] & CJK_LINE_FLAG_HAS_SPACE_RATIO != 0 {
            Arc::make_mut(&mut line).space_ratio = Some(dim[2])
        }
        lines.push(line);
    }
    Ok(Some(false))
}
