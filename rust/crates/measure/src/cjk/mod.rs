//! Rust CJK Horizontal & Vertical Paragraph Composer (#2406 Phase 3B).
//!
//! Direct port of `packages/postext/src/measure/cjk/cjkCompose/*`, sharing
//! `WordMeasureCache` and `ShaperRegistry` with the rich/RTL measurer and
//! emitting flat TypedArray output buffers over the WASM C ABI.

pub mod classes;
mod division;
use division::{ANY, Cut};
pub use division::{Overflow, Part};
pub mod kunten;
pub mod layout;
pub mod notes;
pub mod punct;
pub mod ruby;
mod spacing;
pub use spacing::LabelSpacing;
pub mod units;

use crate::word_measure::{FontSpec, WordMeasureCache};
use postext_shaping::ShaperRegistry;

use self::classes::{CjkLineBreakLevel, CjkRegion};
use self::layout::{
    CJK_LINE_FLAG_LOOSE, EmitBuffers, LineRange, break_opportunities, break_units, compose_with_readings,
    keep_all_breaks, paragraph_start_indent, title_breaks,
};
use self::punct::CjkCompositionCfg;
use self::units::{
    CjkDashMetrics, CjkRouteMode, CjkSpanIn, CjkUnit, UnitKind, build_with_objects, prepare_with_labels,
};

/// Sentinel returned when a paragraph has no non-space units (empty result).
pub const CJK_EMPTY_SENTINEL: u32 = 0xFFFF_FFFF;

/// All parameters for a single CJK paragraph composition call.
pub struct CjkParams<'a> {
    pub fonts: &'a [FontSpec<'a>],
    pub dash_metrics: &'a [CjkDashMetrics],
    pub measures: &'a [f64],
    pub indents: &'a [f64],
    pub raw_indent_0: f64,
    pub composition: CjkCompositionCfg,
    pub level: CjkLineBreakLevel,
    pub vert_region: CjkRegion,
    pub upright_digits: u8,
    pub route: CjkRouteMode,
    pub justify: bool,
    pub letter_spacing_px: f64,
    pub em: f64,
    pub tracking_cap: f64,
    pub normal_space: f64,
    pub runt_penalty: f64,
    pub looseness: i32,
    pub label_length: usize,
}

/// Additional measurements for one native paragraph. All offsets are
/// in UTF-16 and all slices are sorted in source order. The original
/// host ABI uses empty slices and retains its fallback behaviour.
#[derive(Clone, Copy, Default)]
pub struct Prepared<'a> {
    /// Indivisible inline boxes at complete span starts and their advances in pixels.
    pub objects: &'a [(u32, f64)],
    /// Runs shaped with the language and fallback faces of the document.
    pub words: &'a [crate::rich::WordAdvance],
    /// Extended grapheme ends. May be empty for simple BMP text.
    pub clusters: &'a [u32],
    /// Independent base and pronunciation measurements, one entry per annotated span.
    pub readings: &'a [ruby::Base],
    /// Contiguous premeasured portions of the requested runs.
    pub divisions: &'a [Part],
    /// Addresses that the caller could not cut in a line, by start and line,
    /// in the order asked. `None` for a caller that divides them by itself.
    pub whole: Option<&'a [(u32, u32)]>,
    /// Raised figures, note calls and reference labels in text order.
    pub apart: &'a [units::Apart],
    /// Space after the label of a bibliography entry, whether another space
    /// opens the line, and the column where the text starts.
    pub label: Option<(u32, bool, f64)>,
    /// Book titles without brackets of their own, in text order.
    pub titles: &'a [(u32, u32)],
    /// Notes folded into two rows, in text order.
    pub notes: &'a [notes::Note],
    /// Letters of a note that a line keeps on either side of a break.
    pub note_min: usize,
    /// Kanbun marks, in text order.
    pub kunten: &'a [kunten::Kunten],
    /// Select the Latin script for standalone Latin-1 punctuation and
    /// digits in horizontal text, as for an isolated eight-bit string.
    pub latin_cells: bool,
}

/// Additional input when a native caller supplies Western word divisions.
/// Offsets are sorted UTF-16 positions in the paragraph.
#[derive(Clone, Copy, Default)]
pub struct LineOptions<'a> {
    /// Authored U+200B boundaries projected into the visible string.
    pub zero_width_breaks: &'a [u32],
    /// Boundaries between design text placeholders.
    pub number_seams: &'a [u32],
    /// Previous line starts that must survive a newly divided run.
    pub openings: &'a [u32],
    /// Space withheld for fitting, not for justification or placement.
    pub reserve: f64,
}

/// Outcome of an optional request to lengthen a column.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Balance {
    /// The chosen lines are in the output.
    Complete,
    /// The next eighth-em trial needs its own dictionary divisions.
    Retry(u8),
    /// The trial fits without a loose line or an isolated last character.
    Fits,
}

/// Reusable Rust CJK paragraph composer holding all scratch and output arenas.
pub struct CjkComposer {
    units: Vec<CjkUnit>,
    overflow: Option<Overflow>,
    balance: Balance,
    scratch_units: Vec<CjkUnit>,
    level_breaks: Vec<u8>,
    titled_breaks: Vec<u8>,
    keep_all_breaks_buf: Vec<u8>,
    noted_breaks: Vec<u8>,
    measures_work: Vec<f64>,
    indents_work: Vec<f64>,
    ranges: Vec<LineRange>,
    try_ranges: Vec<LineRange>,
    pub out: EmitBuffers,
    /// Kanbun marks against their characters, in text order.
    pub kunten: Vec<kunten::Placed>,
    try_out: EmitBuffers,
}

impl Default for CjkComposer {
    fn default() -> Self {
        Self::new()
    }
}

impl CjkComposer {
    pub fn new() -> Self {
        Self {
            units: Vec::new(),
            overflow: None,
            balance: Balance::Complete,
            scratch_units: Vec::new(),
            level_breaks: Vec::new(),
            titled_breaks: Vec::new(),
            keep_all_breaks_buf: Vec::new(),
            noted_breaks: Vec::new(),
            measures_work: Vec::new(),
            indents_work: Vec::new(),
            ranges: Vec::new(),
            try_ranges: Vec::new(),
            out: EmitBuffers::new(),
            kunten: Vec::new(),
            try_out: EmitBuffers::new(),
        }
    }

    /// Composes a CJK paragraph into `self.out`.
    /// Returns:
    /// - `0` if any construct requires JS fallback
    /// - `CJK_EMPTY_SENTINEL` (`0xFFFF_FFFF`) if the paragraph produces 0 lines
    /// - `line_count >= 1` on success
    pub fn compose(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        text: &[u16],
        spans: &[CjkSpanIn],
        params: &CjkParams<'_>,
    ) -> u32 {
        self.compose_with_objects(reg, word_cache, text, spans, params, &[])
    }

    /// Compose with atomic inline boxes. Supply a sorted slice of
    /// (UTF-16 start, advance in pixels) pairs. Each offset must start
    /// a distinct one-unit span. Other spans use normal shaping.
    pub fn compose_with_objects(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        text: &[u16],
        spans: &[CjkSpanIn],
        params: &CjkParams<'_>,
        objects: &[(u32, f64)],
    ) -> u32 {
        self.compose_prepared(reg, word_cache, text, spans, params, Prepared { objects, ..Default::default() })
    }

    /// Compose with document-specific advances and cluster boundaries.
    pub fn compose_prepared(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        text: &[u16],
        spans: &[CjkSpanIn],
        params: &CjkParams<'_>,
        prepared: Prepared<'_>,
    ) -> u32 {
        self.compose_with_labels(reg, word_cache, text, spans, params, prepared, &[])
    }

    /// Compose a prepared paragraph with text labels on atomic spans.
    /// The sparse list is sorted by UTF-16 start, like the objects.
    /// A box without a label (for example a swatch) takes no automatic
    /// Han–Latin spacing of its own.
    #[allow(clippy::too_many_arguments)]
    pub fn compose_with_labels(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        text: &[u16],
        spans: &[CjkSpanIn],
        params: &CjkParams<'_>,
        prepared: Prepared<'_>,
        labels: &[LabelSpacing],
    ) -> u32 {
        self.compose_lines(reg, word_cache, text, spans, params, prepared, labels, LineOptions::default())
    }

    /// Result of a column balancing request, if any.
    pub fn balance(&self) -> Balance {
        self.balance
    }

    /// Keep the completed lines of a failed trial. Dividing a later run
    /// can change the nearest legal break in the middle of a group.
    pub fn retain_line_starts(&self, openings: &mut Vec<u32>) {
        openings.clear();
        openings.extend(self.ranges.iter().skip(1).map(|r| self.units[r.start].text_start));
    }

    /// Compose with source boundaries and an optional balancing reserve.
    #[allow(clippy::too_many_arguments)]
    pub fn compose_lines(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        text: &[u16],
        spans: &[CjkSpanIn],
        params: &CjkParams<'_>,
        prepared: Prepared<'_>,
        labels: &[LabelSpacing],
        options: LineOptions<'_>,
    ) -> u32 {
        self.overflow = None;
        self.balance = Balance::Complete;
        let c = &params.composition;
        let ok = build_with_objects(
            reg,
            word_cache,
            text,
            spans,
            params.fonts,
            params.dash_metrics,
            params.letter_spacing_px,
            c.vertical,
            params.vert_region,
            params.upright_digits,
            c.enclosed_as_cjk,
            params.route,
            &mut self.units,
            prepared,
            options.zero_width_breaks,
        );
        if !ok {
            return 0;
        }
        units::set_apart(&mut self.units, prepared.apart);

        prepare_with_labels(
            &mut self.units,
            &mut self.scratch_units,
            text,
            params.dash_metrics,
            c,
            params.letter_spacing_px,
            params.label_length,
            labels,
            options.number_seams,
        );

        if let Some(label) = prepared.label {
            units::set_label(&mut self.units, label);
        }

        if !self.apply_divisions(prepared.divisions, text, c.enclosed_as_cjk) {
            return 0;
        }
        let Some(readings) = ruby::Plan::new(prepared.readings, &mut self.units, text) else {
            return 0;
        };
        if !prepared.kunten.is_empty() {
            readings.freeze(&mut self.units);
        }
        let reading = |u: &CjkUnit| readings.reading(u);
        kunten::size(&mut self.units, prepared.kunten, params.letter_spacing_px, reading, &mut self.kunten);
        let has_non_space = self.units.iter().any(|u| u.kind != UnitKind::Space);
        if !has_non_space {
            return CJK_EMPTY_SENTINEL;
        }

        if !prepared.notes.is_empty() {
            notes::rows(&mut self.units, params.level, text, c.enclosed_as_cjk);
        }

        // Break opportunities -> titleBreaks -> noteBreaks -> keepAllBreaks.
        break_opportunities(&self.units, params.level, text, c.enclosed_as_cjk, &mut self.level_breaks);

        let has_inserted = spans.iter().any(|s| s.inserted);
        let may_have_title = has_inserted
            || !prepared.titles.is_empty()
            || text.iter().any(|&ch| matches!(ch, 0x300A | 0x3008 | 0xFE3D | 0xFE3F));
        let has_titled = if may_have_title && c.title_min_chars > 1 {
            title_breaks(
                &self.units,
                (spans, prepared.titles),
                text,
                &self.level_breaks,
                c.title_min_chars,
                &mut self.titled_breaks,
            )
        } else {
            false
        };

        let has_noted = !prepared.notes.is_empty() && {
            let src = if has_titled { &self.titled_breaks } else { &self.level_breaks };
            notes::keep(&self.units, src, prepared.note_min, &mut self.noted_breaks)
        };
        let has_titled = if has_noted {
            std::mem::swap(&mut self.titled_breaks, &mut self.noted_breaks);
            true
        } else {
            has_titled
        };

        if c.keep_all {
            let src = if has_titled { &self.titled_breaks } else { &self.level_breaks };
            keep_all_breaks(&self.units, src, &mut self.keep_all_breaks_buf);
        }

        // Paragraph-start opening bracket indent adjustment (JLReq §3.1.5).
        self.measures_work.clear();
        self.measures_work.extend_from_slice(params.measures);
        self.indents_work.clear();
        self.indents_work.extend_from_slice(params.indents);
        let first_indent = paragraph_start_indent(&mut self.units, params.raw_indent_0, c);
        let delta_indent = first_indent - params.raw_indent_0;
        if delta_indent != 0.0 && !self.indents_work.is_empty() && !self.measures_work.is_empty() {
            self.indents_work[0] += delta_indent;
            self.measures_work[0] -= delta_indent;
        }

        division::force(&self.units, &mut self.level_breaks, prepared.divisions, options.openings);
        if has_titled {
            division::force(&self.units, &mut self.titled_breaks, prepared.divisions, options.openings);
        }
        if c.keep_all {
            division::force(&self.units, &mut self.keep_all_breaks_buf, prepared.divisions, options.openings);
        }
        let active_breaks: &[u8] = if c.keep_all {
            &self.keep_all_breaks_buf
        } else if has_titled {
            &self.titled_breaks
        } else {
            &self.level_breaks
        };
        let emergency: Option<&[u8]> = if c.keep_all || has_titled { Some(&self.level_breaks) } else { None };

        let mut cut = Cut { whole: prepared.whole, asked: None };
        if !break_units(
            &self.units,
            active_breaks,
            emergency,
            &self.measures_work,
            options.reserve,
            text,
            params.dash_metrics,
            c,
            None,
            None,
            &mut self.ranges,
            &mut cut,
        ) {
            self.overflow = self.overrun(cut.asked, options.reserve);
            return 0;
        }

        let Some(mut summary) = compose_with_readings(
            reg,
            word_cache,
            &self.units,
            &self.ranges,
            spans,
            text,
            params.fonts,
            params.dash_metrics,
            &self.measures_work,
            &self.indents_work,
            c,
            params.justify,
            params.letter_spacing_px,
            params.em,
            params.tracking_cap,
            params.normal_space,
            &readings,
            &mut self.out,
        ) else {
            return 0;
        };

        if options.reserve > 0. {
            if !summary.any_loose && !summary.last_line_one_char {
                self.balance = Balance::Fits;
            }
            return self.ranges.len() as u32;
        }

        // A trial keeps the addresses as they are cut.
        let mut trial = Cut { whole: prepared.whole.map(|_| ANY), asked: None };
        let mut accepted_line_count = self.ranges.len();
        let has_fit = !c.is_plain();

        // 孤字 (avoidRunts): JLReq push-in first.
        if params.runt_penalty > 0.0 && summary.last_line_one_char && has_fit && c.is_jlreq() && self.ranges.len() >= 2
        {
            if !break_units(
                &self.units,
                active_breaks,
                emergency,
                &self.measures_work,
                0.0,
                text,
                params.dash_metrics,
                c,
                None,
                Some(self.ranges.len() - 2),
                &mut self.try_ranges,
                &mut trial,
            ) {
                return 0;
            }
            if self.try_ranges.len() == self.ranges.len() - 1 {
                let Some(try_sum) = compose_with_readings(
                    reg,
                    word_cache,
                    &self.units,
                    &self.try_ranges,
                    spans,
                    text,
                    params.fonts,
                    params.dash_metrics,
                    &self.measures_work,
                    &self.indents_work,
                    c,
                    params.justify,
                    params.letter_spacing_px,
                    params.em,
                    params.tracking_cap,
                    params.normal_space,
                    &readings,
                    &mut self.try_out,
                ) else {
                    return 0;
                };
                if !try_sum.any_loose && !try_sum.last_line_one_char {
                    std::mem::swap(&mut self.out, &mut self.try_out);
                    summary = try_sum;
                    accepted_line_count = self.try_ranges.len();
                }
            }
        }

        // 孤字 (avoidRunts): push-out.
        if params.runt_penalty > 0.0
            && (params.justify || !c.grid_full_lines)
            && summary.last_line_one_char
            && self.ranges.len() >= 2
        {
            let li = self.ranges.len() - 2;
            let above = self.ranges[li];
            let mut at = above.end.saturating_sub(1);
            while at > above.start && active_breaks[at] == 0 {
                at -= 1;
            }
            if at > above.start {
                if !break_units(
                    &self.units,
                    active_breaks,
                    emergency,
                    &self.measures_work,
                    0.0,
                    text,
                    params.dash_metrics,
                    c,
                    Some((li, at)),
                    None,
                    &mut self.try_ranges,
                    &mut trial,
                ) {
                    return 0;
                }
                if self.try_ranges.len() == self.ranges.len() {
                    let Some(try_sum) = compose_with_readings(
                        reg,
                        word_cache,
                        &self.units,
                        &self.try_ranges,
                        spans,
                        text,
                        params.fonts,
                        params.dash_metrics,
                        &self.measures_work,
                        &self.indents_work,
                        c,
                        params.justify,
                        params.letter_spacing_px,
                        params.em,
                        params.tracking_cap,
                        params.normal_space,
                        &readings,
                        &mut self.try_out,
                    ) else {
                        return 0;
                    };
                    let li_loose = (self.try_out.lines_u32[li * 3 + 2] & CJK_LINE_FLAG_LOOSE) != 0;
                    if !li_loose && !try_sum.last_line_one_char {
                        std::mem::swap(&mut self.out, &mut self.try_out);
                        accepted_line_count = self.try_ranges.len();
                    }
                }
            }
        }

        // Column balancing looseness (> 0).
        if params.looseness > 0 {
            // A cut made at the original measure does not necessarily fit
            // a narrower trial. Resolve it again with that trial's reserve.
            if !prepared.divisions.is_empty() || prepared.whole.is_some_and(|v| !v.is_empty()) {
                self.balance = Balance::Retry(1);
                return accepted_line_count as u32;
            }
            let target = accepted_line_count + params.looseness as usize;
            for step in 1..=16 {
                if !break_units(
                    &self.units,
                    active_breaks,
                    emergency,
                    &self.measures_work,
                    (f64::from(step) * params.em) / 8.0,
                    text,
                    params.dash_metrics,
                    c,
                    None,
                    None,
                    &mut self.try_ranges,
                    &mut trial,
                ) {
                    // A narrower trial may put an uncut Western word
                    // past the measure. Preserve the accepted paragraph
                    // when only the balancing attempt needs a new cut.
                    if prepared.whole.is_some() {
                        self.balance = Balance::Retry(step as u8);
                        break;
                    }
                    return 0;
                }
                if self.try_ranges.len() < target {
                    continue;
                }
                if self.try_ranges.len() > target {
                    break;
                }
                let Some(try_sum) = compose_with_readings(
                    reg,
                    word_cache,
                    &self.units,
                    &self.try_ranges,
                    spans,
                    text,
                    params.fonts,
                    params.dash_metrics,
                    &self.measures_work,
                    &self.indents_work,
                    c,
                    params.justify,
                    params.letter_spacing_px,
                    params.em,
                    params.tracking_cap,
                    params.normal_space,
                    &readings,
                    &mut self.try_out,
                ) else {
                    return 0;
                };
                if !try_sum.any_loose && !try_sum.last_line_one_char {
                    std::mem::swap(&mut self.out, &mut self.try_out);
                    accepted_line_count = self.try_ranges.len();
                    break;
                }
            }
        }

        accepted_line_count as u32
    }
}

#[cfg(test)]
mod tests {
    use super::classes::{CjkClass, CjkLineBreakLevel, CjkRegion, cjk_break_allowed, cjk_class_of, is_vertical_cell};
    use super::layout::{CJK_LINE_FLAG_IS_LAST, CJK_SEG_FLAG_HANGS, CJK_SEG_FLAG_HAS_INK_OFFSET};
    use super::punct::{CjkCompositionCfg, CjkHanging, CjkParaStartBracket, CjkPunctWidth, PunctBox, compress_pair};
    use super::units::{CjkDashMetrics, CjkRouteMode, CjkSpanIn, ORIENT_NONE};
    use super::{CjkComposer, CjkParams};
    use crate::word_measure::{FontSpec, WordMeasureCache};
    use postext_shaping::ShaperRegistry;

    fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn base_cfg(region: CjkRegion, vertical: bool) -> CjkCompositionCfg {
        CjkCompositionCfg {
            region,
            punctuation_width: CjkPunctWidth::Fullwidth,
            compress_adjacent: false,
            trim_line_start: false,
            hanging: CjkHanging::None,
            latin_spacing_is_px: false,
            latin_spacing_val: 0.0,
            vertical,
            space_after_question: false,
            para_start_bracket: CjkParaStartBracket::None,
            keep_all: false,
            title_min_chars: 2,
            enclosed_as_cjk: true,
            latin_spacing_edge_western: false,
            grid_full_lines: false,
        }
    }

    #[test]
    fn label_edges_use_graphemes_and_the_configured_western_rule() {
        use super::{LabelSpacing, spacing::Edge::*};
        let mut c = base_cfg(CjkRegion::Japan, false);
        c.latin_spacing_val = 0.25;
        for (clusters, sides) in [
            (vec!["本", "x"], [Han, Latin]),
            (vec!["e\u{301}", "本"], [Latin, Han]),
            (vec!["1", "2"], [Latin, Latin]),
            (vec!["𠀀"], [Han, Han]),
            (vec!["「", "x", "」"], [Other, Other]),
            (vec![], [Other, Other]),
        ] {
            let item = LabelSpacing::new(4, clusters.into_iter(), &c);
            assert_eq!(item.start, 4);
            assert_eq!([item.side(false), item.side(true)], sides);
        }
        let edge = |config: &CjkCompositionCfg| LabelSpacing::new(2, ["\"", "x", "\""].into_iter(), config);
        assert_eq!(edge(&c).side(true), Other);
        c.latin_spacing_edge_western = true;
        assert_eq!(edge(&c).side(true), Latin);
        assert_eq!(edge(&c).side(false), Latin);
        let item = LabelSpacing::new(2, ["\u{a0}", "x", "\u{202f}"].into_iter(), &c);
        assert_eq!([item.side(false), item.side(true)], [Other, Other]);
        let item = LabelSpacing::new(2, ["\"", "本", "\""].into_iter(), &c);
        assert_eq!([item.side(false), item.side(true)], [Other, Other]);
    }

    #[test]
    fn vertical_chinese_grid_and_kinsoku_pushout() {
        // 5 ideographs + period = 6 em, measure = 5 em -> '。' cannot start line 2 (gb),
        // so push-out moves the 5th char + '。' onto line 2 (4 chars line 1, 2 chars line 2).
        let text = utf16("紅樓夢好讀。");
        let spans = [CjkSpanIn {
            start: 0,
            len: text.len() as u32,
            font_slot: 0,
            bold: false,
            italic: false,
            caption_label: false,
            inserted: false,
            orient: ORIENT_NONE,
            style_key: 0,
        }];
        let dm = [CjkDashMetrics { em: 10.0, ..Default::default() }];
        let fonts: [FontSpec; 0] = [];
        let measures = [50.0];
        let indents = [0.0];
        let params = CjkParams {
            fonts: &fonts,
            dash_metrics: &dm,
            measures: &measures,
            indents: &indents,
            raw_indent_0: 0.0,
            composition: base_cfg(CjkRegion::Taiwan, true),
            level: CjkLineBreakLevel::Gb,
            vert_region: CjkRegion::Taiwan,
            upright_digits: 2,
            route: CjkRouteMode::Chinese,
            justify: true,
            letter_spacing_px: 0.0,
            em: 10.0,
            tracking_cap: 5.0,
            normal_space: 0.0,
            runt_penalty: 0.0,
            looseness: 0,
            label_length: 0,
        };
        let mut reg = ShaperRegistry::new();
        let mut wc = WordMeasureCache::new();
        let mut composer = CjkComposer::new();
        let lines = composer.compose(&mut reg, &mut wc, &text, &spans, &params);
        assert_eq!(lines, 2);
        // Line 1: 4 chars (紅樓夢好) justified across 50px; Line 2: 2 chars (讀。) 20px.
        let l0_seg_start = composer.out.lines_u32[0] as usize;
        let l0_seg_count = composer.out.lines_u32[1] as usize;
        let l0_chars: u32 = (0..l0_seg_count).map(|k| composer.out.segs_u32[(l0_seg_start + k) * 3 + 1]).sum();
        assert_eq!(l0_chars, 4);
        assert!((composer.out.lines_f64[1] - 50.0).abs() < 1e-6);

        let l1_seg_start = composer.out.lines_u32[3] as usize;
        let l1_seg_count = composer.out.lines_u32[4] as usize;
        let l1_chars: u32 = (0..l1_seg_count).map(|k| composer.out.segs_u32[(l1_seg_start + k) * 3 + 1]).sum();
        assert_eq!(l1_chars, 2);
        assert!((composer.out.lines_f64[5] - 20.0).abs() < 1e-6);
        assert_ne!(composer.out.lines_u32[5] & CJK_LINE_FLAG_IS_LAST, 0);

        // A measured label occupies one cell with its own advance.
        // Its text still spans all six UTF-16 units.
        let code = utf16("ab📚cd");
        assert_eq!(composer.compose_with_objects(&mut reg, &mut wc, &code, &spans, &params, &[(0, 31.)]), 1);
        assert_eq!(composer.out.segs_u32[1], 6);
        assert_eq!(composer.out.lines_f64[1], 31.);
        let cut = [CjkSpanIn { len: 3, ..spans[0] }];
        assert_eq!(composer.compose_with_objects(&mut reg, &mut wc, &code, &cut, &params, &[(0, 31.)]), 0);
    }

    #[test]
    fn hanging_punctuation_force_vertical() {
        // 4 chars + '。' with measure = 40px and hanging = Force: '。' hangs on line 1!
        let text = utf16("紅樓夢好。續");
        let spans = [CjkSpanIn {
            start: 0,
            len: text.len() as u32,
            font_slot: 0,
            bold: false,
            italic: false,
            caption_label: false,
            inserted: false,
            orient: ORIENT_NONE,
            style_key: 0,
        }];
        let dm = [CjkDashMetrics { em: 10.0, ..Default::default() }];
        let mut cfg = base_cfg(CjkRegion::Mainland, true);
        cfg.hanging = CjkHanging::Force;
        let params = CjkParams {
            fonts: &[],
            dash_metrics: &dm,
            measures: &[40.0],
            indents: &[0.0],
            raw_indent_0: 0.0,
            composition: cfg,
            level: CjkLineBreakLevel::Gb,
            vert_region: CjkRegion::Mainland,
            upright_digits: 2,
            route: CjkRouteMode::Chinese,
            justify: false,
            letter_spacing_px: 0.0,
            em: 10.0,
            tracking_cap: 5.0,
            normal_space: 0.0,
            runt_penalty: 0.0,
            looseness: 0,
            label_length: 0,
        };
        let mut reg = ShaperRegistry::new();
        let mut wc = WordMeasureCache::new();
        let mut composer = CjkComposer::new();
        let lines = composer.compose(&mut reg, &mut wc, &text, &spans, &params);
        assert_eq!(lines, 2);
        // Line 1 width excludes hung mark (40px), last seg of line 1 has HANGS flag.
        assert!((composer.out.lines_f64[1] - 40.0).abs() < 1e-6);
        let l0_seg_start = composer.out.lines_u32[0] as usize;
        let l0_seg_count = composer.out.lines_u32[1] as usize;
        let last_seg_flags = composer.out.segs_u32[(l0_seg_start + l0_seg_count - 1) * 3 + 2];
        assert_ne!(last_seg_flags & CJK_SEG_FLAG_HANGS, 0);
    }

    #[test]
    fn adjacent_punctuation_compression_and_line_start_trim() {
        let mut cfg = base_cfg(CjkRegion::Mainland, true);
        cfg.compress_adjacent = true;
        cfg.trim_line_start = true;
        let mut a = PunctBox::create(0x3002, CjkClass::Stop, 10.0, 10.0, &cfg);
        let mut b = PunctBox::create(0x300D, CjkClass::Closing, 10.0, 10.0, &cfg);
        compress_pair(&mut a, &mut b, false);
        // 。」 compresses to 1.5 em total (a gives up 0.5 em at end).
        assert!((a.cut() + b.cut() - 5.0).abs() < 1e-9);

        // Full vertical compose with line-start opening bracket trim: 「紅樓夢」
        let text = utf16("「紅樓夢」");
        let spans = [CjkSpanIn {
            start: 0,
            len: text.len() as u32,
            font_slot: 0,
            bold: false,
            italic: false,
            caption_label: false,
            inserted: false,
            orient: ORIENT_NONE,
            style_key: 0,
        }];
        let dm = [CjkDashMetrics { em: 10.0, ..Default::default() }];
        let params = CjkParams {
            fonts: &[],
            dash_metrics: &dm,
            measures: &[100.0],
            indents: &[0.0],
            raw_indent_0: 0.0,
            composition: cfg,
            level: CjkLineBreakLevel::Gb,
            vert_region: CjkRegion::Mainland,
            upright_digits: 2,
            route: CjkRouteMode::Chinese,
            justify: false,
            letter_spacing_px: 0.0,
            em: 10.0,
            tracking_cap: 5.0,
            normal_space: 0.0,
            runt_penalty: 0.0,
            looseness: 0,
            label_length: 0,
        };
        let mut reg = ShaperRegistry::new();
        let mut wc = WordMeasureCache::new();
        let mut composer = CjkComposer::new();
        let lines = composer.compose(&mut reg, &mut wc, &text, &spans, &params);
        assert_eq!(lines, 1);
        // 「 trimmed 5px at start, 」 trimmed 5px at end -> total 40px.
        assert!((composer.out.lines_f64[1] - 40.0).abs() < 1e-6);
        let s0_flags = composer.out.segs_u32[2];
        assert_ne!(s0_flags & CJK_SEG_FLAG_HAS_INK_OFFSET, 0);
        assert!((composer.out.segs_f64[2] + 5.0).abs() < 1e-6);
    }

    #[test]
    fn japanese_kinsoku_small_kana_and_uax50() {
        assert!(is_vertical_cell('漢' as u32));
        assert!(is_vertical_cell('。' as u32));
        assert!(!is_vertical_cell('A' as u32));
        assert_eq!(cjk_class_of('っ' as u32, true), CjkClass::Ideograph);
        // Small kana 'っ' cannot start a line under ja-very-strict, CAN under ja-strict.
        assert!(!cjk_break_allowed(
            CjkClass::Ideograph,
            true,
            CjkClass::Ideograph,
            true,
            CjkLineBreakLevel::JaVeryStrict,
            Some('ち' as u32),
            Some('っ' as u32),
        ));
        assert!(cjk_break_allowed(
            CjkClass::Ideograph,
            true,
            CjkClass::Ideograph,
            true,
            CjkLineBreakLevel::JaStrict,
            Some('ち' as u32),
            Some('っ' as u32),
        ));
    }

    #[test]
    fn paragraph_start_bracket_half_and_flush() {
        let text = utf16("「こんにちは」");
        let spans = [CjkSpanIn {
            start: 0,
            len: text.len() as u32,
            font_slot: 0,
            bold: false,
            italic: false,
            caption_label: false,
            inserted: false,
            orient: ORIENT_NONE,
            style_key: 0,
        }];
        let dm = [CjkDashMetrics { em: 10.0, ..Default::default() }];
        let mut cfg = base_cfg(CjkRegion::Japan, true);
        cfg.para_start_bracket = CjkParaStartBracket::Half;
        let params = CjkParams {
            fonts: &[],
            dash_metrics: &dm,
            measures: &[90.0],
            indents: &[10.0],
            raw_indent_0: 10.0,
            composition: cfg,
            level: CjkLineBreakLevel::JaStrict,
            vert_region: CjkRegion::Japan,
            upright_digits: 2,
            route: CjkRouteMode::Dashes,
            justify: false,
            letter_spacing_px: 0.0,
            em: 10.0,
            tracking_cap: 5.0,
            normal_space: 0.0,
            runt_penalty: 0.0,
            looseness: 0,
            label_length: 0,
        };
        let mut reg = ShaperRegistry::new();
        let mut wc = WordMeasureCache::new();
        let mut composer = CjkComposer::new();
        let lines = composer.compose(&mut reg, &mut wc, &text, &spans, &params);
        assert_eq!(lines, 1);
        // Half pattern: bracket trimmed to 5px, indent becomes 10 - 5 = 5px!
        assert!((composer.out.lines_f64[0] - 5.0).abs() < 1e-6);
    }
}
