//! Unified Rust rich/RTL paragraph measurement, line breaking, BiDi line
//! ordering, and Arabic kashida justification (#2406 Phase 3A).
//!
//! Runs the entire hot path of `measureRichBlock` / `measureRichSnippet` in
//! a single WASM call over flat TypedArray buffers, sharing `WordMeasureCache`
//! with the Arabic marks pass.

pub mod bidi;
mod boxes;
use boxes::Boxes;
pub use boxes::{InlineWord, NativeLayout, project_inline_direction};
use std::ops::Range;
pub mod kashida;
pub mod tokenize;

/// A discretionary opportunity in the UTF-16 input. Positions must be
/// sorted. Bare breaks leave the source text untouched at the line end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opportunity {
    pub at: u32,
    pub bare: bool,
}

/// Extra classification for a subset of the supplied opportunities.
/// Both lists contain sorted UTF-16 offsets in the paragraph.
/// Unlisted marked breaks use the dictionary zone. Unlisted bare
/// breaks retain the compound penalty, except for closed dashes.
#[derive(Clone, Copy, Debug, Default)]
pub struct BreakClasses<'a> {
    /// Marked breaks that were present in the source.
    pub authored: &'a [u32],
    /// Bare breaks with no cost or consecutive hyphen penalty.
    pub free: &'a [u32],
    /// Optional sorted exclusive ends of extended grapheme clusters
    /// in the projected text, for tracking across discretionary cuts.
    pub cluster_ends: &'a [u32],
    /// Sorted breaks after which the next line opens with the hyphen of
    /// its compound, with the width that this adds.
    pub leads: &'a [(u32, f64)],
    /// Sorted places that part a word for its measure only: no line ends
    /// there.
    pub closed: &'a [u32],
}

impl BreakClasses<'_> {
    fn lead(&self, at: u32) -> f64 {
        self.leads.binary_search_by_key(&at, |l| l.0).map_or(0., |i| self.leads[i].1)
    }

    /// Extended graphemes of `part`, which starts at `start`.
    pub fn graphemes(&self, part: &[u16], start: usize) -> Option<usize> {
        // The marks of the scripts from Devanagari on belong to their letter.
        let marked =
            !self.cluster_ends.is_empty() && part.iter().any(|&c| c >= 0x0900 && crate::glyph_fallback::skipped(c));
        let count = if marked { None } else { simple_grapheme_count(part) };
        count.or_else(|| {
            let from = if start == 0 { 0 } else { self.cluster_ends.binary_search(&(start as u32)).ok()? + 1 };
            let to = self.cluster_ends.binary_search(&((start + part.len()) as u32)).ok()? + 1;
            to.checked_sub(from)
        })
    }
}

/// What an item of the line breaker shows on its line.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    /// UTF-16 interval of the input.
    Text(u32, u32),
    Space,
    /// The end of the paragraph.
    End,
    Nothing,
}

/// The edges a paragraph gives to its lines at each break, for the rules
/// that compare a line with the one before.
pub trait Edges: std::fmt::Debug {
    fn write(&self, parts: &mut dyn Iterator<Item = Part>, rules: &mut Rules);
}

/// Count the tracking positions shared by a subscript and superscript.
/// Feed each intact text run in order, as UTF-16 offsets. The first
/// advances nothing. The second takes the longer run's character count.
/// Use the same rule to fit a line, to paint it and to undo tracking on
/// a loose line. No lookahead or lookup is needed on ordinary paragraphs.
pub fn tracking_counts(stacked: &[u32]) -> impl FnMut(u32, u32, usize) -> usize + '_ {
    let mut previous = None;
    move |start, len, count| {
        if let Some((at, first)) = previous.take()
            && at == start
        {
            return count.max(first);
        }
        if !stacked.is_empty() && stacked.binary_search(&(start + len)).is_ok() {
            previous = Some((start + len, count));
            return 0;
        }
        count
    }
}

/// Extra input from the native parser. Old projects can specify the
/// independent syllable metrics of the historical plain-text path.
#[derive(Clone, Copy, Debug)]
pub struct NativeBreaks<'a> {
    pub points: &'a [Opportunity],
    pub separate_pieces: bool,
    /// Start of the second adjacent script set over the first.
    pub stacked: &'a [u32],
    /// Fixed mark-to-text gaps which must not justify or break.
    pub fixed: &'a [u32],
    /// Replacement units with a premeasured, indivisible inline advance.
    pub objects: &'a [(u32, f64)],
    /// Extra demerits of a break at a space, by its position.
    pub costs: &'a [(u32, f64)],
    /// Compares the edges of the lines, if the paragraph avoids stacks.
    pub edges: Option<&'a dyn Edges>,
    /// Passages with a direction of their own.
    pub isolates: &'a [postext_bidi::Isolate],
    /// Those which set words of their own. Their line takes no tracking.
    pub labels: &'a [u32],
    /// Intervals of generated labels, in order, whose letters are never
    /// made longer to fill a line.
    pub rigid: &'a [Range<u32>],
    /// Marker-to-text tab, its right-alignment flag and the text stop.
    pub label: Option<(u32, bool, f64)>,
}

impl NativeBreaks<'_> {
    fn rigid(&self, start: u32) -> bool {
        self.rigid.get(self.rigid.partition_point(|r| r.end <= start)).is_some_and(|r| r.start <= start)
    }
}

/// Advance of one already shaped, indivisible word in a native paragraph.
/// The interval is in UTF-16 units of the input, before any break.
#[derive(Clone, Copy, Debug)]
pub struct WordAdvance {
    pub start: u32,
    pub len: u32,
    /// Includes the tracking of the original word, in layout pixels.
    pub width: f64,
    /// Extended grapheme count, for additional justification tracking.
    pub graphemes: u32,
}

/// Extra native word advances in increasing start order. A word must
/// coincide with a whole token after style and direction boundaries.
#[derive(Clone, Copy, Debug)]
pub struct NativeParagraph<'a> {
    pub breaks: NativeBreaks<'a>,
    pub words: &'a [WordAdvance],
    /// Count a breakable character space (e.g. U+2003) as part of the
    /// preceding word when packing a plain greedy line.
    pub retain_spaces: bool,
    /// Runs in another face. Each entry owns the next group of font slots.
    pub groups: &'a [tokenize::SlotGroup],
}

impl<'a> NativeParagraph<'a> {
    fn word(self, start: u32) -> Option<&'a WordAdvance> {
        let i = self.words.binary_search_by_key(&start, |w| w.start).ok()?;
        Some(&self.words[i])
    }
    /// Whether what starts here keeps its width on a tracked line.
    fn fixed(self, start: u32) -> bool {
        self.breaks.objects.binary_search_by_key(&start, |o| o.0).is_ok()
            || self.word(start).is_some_and(|w| w.graphemes == 0)
    }
}

/// A borrowed composition. All offsets are valid only until the measurer
/// is used again. The native entry point does not build the host ABI arrays.
pub struct Measured<'a> {
    pub lines: &'a [LineWork],
    pub segments: &'a [SegWork],
    pub text: &'a [u16],
    pub order: &'a [u32],
    pub kashida: &'a [u32],
    pub runt: bool,
}

use postext_bidi::{WorkBuf as BidiWorkBuf, resolve_paragraph};
use postext_hyphen::HyphenDict;
pub use postext_linebreak::Rules;
use postext_linebreak::{Breaker, ItemKind, Items, KP_INFINITY, LoosenessMode, Options, adjust_line};
use postext_shaping::ShaperRegistry;

use crate::word_measure::{FontSpec, WordMeasureCache};
use bidi::{BidiLineScratch, apply_line_directions};
use kashida::{KashidaLineScratch, KashidaPointCache, justify_lines_with_kashida, mark_kashida_capacity};
use tokenize::{
    SC_NONE, SpanIn, Token, TokenizeConfig, TokenizeScratch, joining_script_in, measure_script_text_width,
    needs_bidi_u16, simple_grapheme_count, tokenize_prepared,
};

const SAME_RATIO: f64 = 1e-9;
const HYPHEN_PENALTY: f64 = 50.0;
const MAX_STRETCH: f64 = 9_007_199_254_740_991.0; // Number.MAX_SAFE_INTEGER

// Line flags bitmask (matches `packages/postext/src/measure/rich/measureWasm.ts`).
pub const LINE_FLAG_HYPHENATED: u32 = 1 << 0;
pub const LINE_FLAG_HARD_HYPHEN: u32 = 1 << 1;
pub const LINE_FLAG_IS_LAST: u32 = 1 << 2;
pub const LINE_FLAG_HAS_SPACE_RATIO: u32 = 1 << 3;
pub const LINE_FLAG_HAS_LIMIT_RATIO: u32 = 1 << 4;
pub const LINE_FLAG_HAS_LETTER_SPACING: u32 = 1 << 5;
pub const LINE_FLAG_REVERSED_ORDER: u32 = 1 << 6;
pub const LINE_FLAG_HAS_KASHIDA: u32 = 1 << 7;

// Segment flags bitmask (matches `packages/postext/src/measure/rich/measureWasm.ts`).
pub const SEG_FLAG_IS_SPACE: u32 = 1 << 0;
pub const SEG_FLAG_BOLD: u32 = 1 << 1;
pub const SEG_FLAG_ITALIC: u32 = 1 << 2;
pub const SEG_FLAG_RTL: u32 = 1 << 3;
pub const SEG_FLAG_TEXT_IN_OUT: u32 = 1 << 4;

// `postext_linebreak::items::flag` constants (mirrors `rust/crates/linebreak/src/items.rs`).
const KP_FLAG_FLAGGED: u8 = 1;
const KP_FLAG_ZONED: u8 = 2;
const KP_FLAG_WORD_SPACE: u8 = 8;
const KP_FLAG_NO_TRACKING: u8 = 4;

// An explicit joint between two tokens occupies a penalty item. Count
// the same item on a one-line shortcut and on a fixed-break replay.
fn joint_before(tokens: &[Token], i: usize, boundaries: &[u32]) -> bool {
    !boundaries.is_empty()
        && i > 0
        && !tokens[i].is_space
        && !tokens[i - 1].is_space
        && boundaries.binary_search(&tokens[i].start).is_ok()
}

/// Computes `(justifiedSpaceRatio, justifiedSpaceLimitRatio)` matching
/// `ratiosOf` in `packages/postext/src/measure/spaceRatios.ts` bit-for-bit.
#[inline]
pub fn justified_space_ratios(
    room: f64,
    own_spaces: f64,
    space_count: u32,
    normal_space_width: f64,
) -> (Option<f64>, Option<f64>) {
    if !normal_space_width.is_finite() || normal_space_width <= 0.0 || space_count == 0 {
        return (None, None);
    }
    let sc = f64::from(space_count);
    let ratio = room / sc / normal_space_width;
    let limit = 1.0 + (room - own_spaces) / (sc * normal_space_width);
    if (limit - ratio).abs() > SAME_RATIO { (Some(ratio), Some(limit)) } else { (Some(ratio), None) }
}

/// Internal segment working record during line reconstruction, BiDi, and kashida.
#[derive(Clone, Copy, Default)]
pub struct SegWork {
    pub is_space: bool,
    /// Its letters are never made longer.
    pub rigid: bool,
    pub bold: bool,
    pub italic: bool,
    pub font_slot: u8,
    pub text_start: u32,
    pub text_len: u32,
    pub text_in_out: bool,
    pub width: f64,
    pub script_context: u8,
    pub rtl: bool,
    pub level: u8,
    pub kashida_start: u32,
    pub kashida_count: u32,
}

/// Internal line working record.
#[derive(Clone, Copy, Default)]
pub struct LineWork {
    pub seg_start: usize,
    pub seg_count: usize,
    pub indent: f64,
    pub content_width: f64,
    pub hyphenated: bool,
    pub hard_hyphen: bool,
    pub is_last_line: bool,
    pub space_ratio: Option<f64>,
    pub limit_ratio: Option<f64>,
    pub letter_spacing: f64,
    pub order_start: usize,
    pub order_count: usize,
    pub reversed_order: bool,
    pub kashida_count: u32,
}

/// Parallel metadata for each Knuth–Plass item.
#[derive(Clone, Copy)]
struct ItemMeta {
    token_idx: i32,
    sub_start: u32,
    sub_end: u32,
    bare: bool,
    free_joint: bool,
    has_post_shift: bool,
    dot: f64,
}

/// All scalar & slice parameters for one rich paragraph measurement call.
pub struct RichParams<'a> {
    pub fonts: &'a [FontSpec<'a>],
    pub face_reads_script_mask: u8,
    pub widths: &'a [f64],
    pub indents: &'a [f64],
    pub uniform_from: Option<u32>,
    pub avoid_hyphen_at_lines: &'a [u32],
    pub hyphen_dict: Option<&'a HyphenDict>,
    pub hyphen_left_min: usize,
    pub hyphen_right_min: usize,
    pub hyphen_min_word_len: usize,
    pub should_hyphenate: bool,
    pub greedy: bool,
    pub ragged: bool,
    pub base_rtl: bool,
    pub arabic_numbers: bool,
    pub script_context_enabled: bool,
    pub has_measure_lang: bool,
    pub own_pieces: bool,
    pub fallback_script: u8,
    pub slash_breaks: bool,
    pub kashida_enabled: bool,
    pub kashida_preset: u32,
    pub kashida_per_word: u32,
    pub kashida_max_length_px: f64,
    pub letter_spacing_px: f64,
    pub word_spacing_px: f64,
    pub normal_space_width: f64,
    pub space_width: f64,
    pub max_stretch_ratio: f64,
    pub min_shrink_ratio: f64,
    pub runt_penalty: f64,
    pub runt_min_width: f64,
    pub runt_graded: bool,
    pub looseness: i32,
    pub tracking_per_char: f64,
    pub ragged_stretch: f64,
    pub hyphenation_zone: Option<f64>,
    pub ladder_run: u32,
    pub ladder_demerits: f64,
    pub last_word_demerits: f64,
    pub extra_hyphen_penalty: f64,
}

mod exchange;

/// Persistent reusable state & flat output arenas for rich paragraph measurement.
#[derive(Default)]
pub struct RichParagraphMeasurer {
    bidi_work: BidiWorkBuf,
    bidi_levels: Vec<u8>,
    bidi_classes: Vec<u8>,
    tok_scratch: TokenizeScratch,
    kashida_cache: KashidaPointCache,
    kashida_scratch: KashidaLineScratch,
    bidi_line_scratch: BidiLineScratch,
    breaker: Breaker,
    kp_items: Items,
    kp_meta: Vec<ItemMeta>,
    kp_opts: Options,
    exchange: Option<Box<exchange::Exchange>>,
    lines: Vec<LineWork>,
    segs: Vec<SegWork>,
    rest_boxes: Vec<usize>,
    rest_cuts: Vec<u32>,
    rest_widths: Vec<f64>,
    rest_mark_buf: Vec<u16>,

    // Flat output buffers read directly from JS via WASM memory views.
    pub out_lines_u32: Vec<u32>,
    pub out_lines_f64: Vec<f64>,
    pub out_segs_u32: Vec<u32>,
    pub out_segs_f64: Vec<f64>,
    pub out_text: Vec<u16>,
    pub out_kashida: Vec<u32>,
    pub out_order: Vec<u32>,
    pub out_breaks: Vec<u32>,
    pub out_last_line_runt: bool,
    pub out_line_count: u32,
}

impl RichParagraphMeasurer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Request the standalone API's decomposition and optional fixed
    /// breakpoints. Call once per paragraph. Page composition leaves this
    /// disabled and works entirely in the breaker's item coordinates.
    pub fn exchange_breaks(&mut self, plain: bool, fixed: &[u32], small: u8) {
        let ex = self.exchange.get_or_insert_with(Default::default);
        ex.plain = plain;
        ex.small = small;
        ex.fixed.clear();
        ex.fixed.extend_from_slice(fixed);
        self.out_breaks.clear();
    }

    /// The plain exchange reports each measured interval, including
    /// unused discretionary hyphens in a word that fits.
    pub fn plain_exchange(&self) -> bool {
        self.exchange.as_ref().is_some_and(|ex| ex.plain)
    }

    /// The formatted exchange retains the face of a greedy word separator.
    pub fn formatted_exchange(&self) -> bool {
        self.exchange.as_ref().is_some_and(|ex| !ex.plain)
    }

    pub fn clear_caches(&mut self) {
        self.kashida_cache.clear();
    }

    /// Runs the full rich/RTL paragraph measurement pipeline.
    ///
    /// Returns:
    /// - `0`: paragraph could not be handled on the fast path (caller falls back to TS).
    /// - `u32::MAX`: paragraph is valid and empty (`lines: []`).
    /// - `n > 0`: `n` lines written into `out_lines_*`, `out_segs_*`, `out_text`, `out_kashida`, `out_order`, `out_breaks`.
    pub fn measure(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        plain_text: &[u16],
        spans: &[SpanIn],
        params: &RichParams<'_>,
    ) -> u32 {
        self.measure_inner(reg, word_cache, plain_text, spans, params, None)
    }

    /// Compose using explicit passage opportunities and return native records.
    /// None requests a more general (e.g. emergency) setting of this paragraph.
    pub fn measure_native(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        plain_text: &[u16],
        spans: &[SpanIn],
        params: &RichParams<'_>,
        breaks: NativeBreaks<'_>,
    ) -> Option<Measured<'_>> {
        self.measure_prepared(
            reg,
            word_cache,
            plain_text,
            spans,
            params,
            NativeParagraph { breaks, words: &[], retain_spaces: false, groups: &[] },
        )
    }

    /// Use the same breaker and reconstruction for words shaped outside
    /// the cache's verified domain. No text is replaced by placeholders.
    pub fn measure_prepared(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        plain_text: &[u16],
        spans: &[SpanIn],
        params: &RichParams<'_>,
        native: NativeParagraph<'_>,
    ) -> Option<Measured<'_>> {
        self.measure_at_boundaries(reg, word_cache, plain_text, spans, params, native, &[])
    }

    /// Allow a break with zero penalty at an explicitly listed token
    /// boundary. A change of face or direction alone remains unbreakable.
    /// The caller supplies sorted UTF-16 offsets and splits the spans
    /// there, for example between CJK cells quoted in Western prose.
    #[allow(clippy::too_many_arguments)]
    pub fn measure_at_boundaries(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        plain_text: &[u16],
        spans: &[SpanIn],
        params: &RichParams<'_>,
        native: NativeParagraph<'_>,
        boundaries: &[u32],
    ) -> Option<Measured<'_>> {
        self.measure_layout(
            reg,
            word_cache,
            plain_text,
            spans,
            params,
            NativeLayout { paragraph: native, boundaries, inline: &[] },
        )
    }

    /// Compose pre-shaped spans without changing their source intervals.
    /// Each run of inline words must match one complete span, with its own
    /// signed fixed joins. A malformed sequence requests fallback.
    pub fn measure_layout(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        plain_text: &[u16],
        spans: &[SpanIn],
        params: &RichParams<'_>,
        layout: NativeLayout<'_>,
    ) -> Option<Measured<'_>> {
        self.measure_classified(reg, word_cache, plain_text, spans, params, layout, BreakClasses::default())
    }

    /// Compose pre-shaped spans with explicit free joints and
    /// author-supplied discretionary marks for optimal line breaking.
    #[allow(clippy::too_many_arguments)]
    pub fn measure_classified(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        plain_text: &[u16],
        spans: &[SpanIn],
        params: &RichParams<'_>,
        layout: NativeLayout<'_>,
        classes: BreakClasses<'_>,
    ) -> Option<Measured<'_>> {
        let n = self.measure_inner(reg, word_cache, plain_text, spans, params, Some((layout, classes)));
        if n == 0 {
            return None;
        }
        Some(Measured {
            lines: if n == u32::MAX { &[] } else { &self.lines },
            segments: if n == u32::MAX { &[] } else { &self.segs },
            text: &self.out_text,
            order: &self.out_order,
            kashida: &self.out_kashida,
            runt: self.out_last_line_runt,
        })
    }

    fn measure_inner(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        plain_text: &[u16],
        spans: &[SpanIn],
        params: &RichParams<'_>,
        prepared: Option<(NativeLayout<'_>, BreakClasses<'_>)>,
    ) -> u32 {
        let (native, boundaries, boxes, classes) = match prepared {
            Some((layout, classes)) => (Some(layout.paragraph), layout.boundaries, Boxes(layout.inline), classes),
            None => (None, &[][..], Boxes(&[]), BreakClasses::default()),
        };
        let breaks = native.map(|n| n.breaks);
        self.out_lines_u32.clear();
        self.out_lines_f64.clear();
        self.out_segs_u32.clear();
        self.out_segs_f64.clear();
        self.out_text.clear();
        self.out_kashida.clear();
        self.out_order.clear();
        self.out_breaks.clear();
        self.out_last_line_runt = false;
        self.out_line_count = 0;

        if params.widths.is_empty() || params.indents.is_empty() || params.fonts.is_empty() {
            return 0;
        }

        if boxes.0.windows(2).any(|p| p[0].start.saturating_add(p[0].len) > p[1].start) {
            return 0;
        }
        // 1. Resolve paragraph BiDi levels if RTL base or any RTL/bidi char present.
        let has_bidi = params.base_rtl || needs_bidi_u16(plain_text);
        // The label owns its internal BiDi ordering and kashida. Give
        // the surrounding paragraph one class per complete label.
        let mut projected;
        let plain_text = if has_bidi && !boxes.0.is_empty() {
            projected = plain_text.to_vec();
            if !project_inline_direction(&mut projected, boxes.0) {
                return 0;
            }
            projected.as_slice()
        } else {
            plain_text
        };
        let mut par_level = 0_u8;
        let mut bidi_uniform = true;
        if has_bidi {
            par_level = resolve_paragraph(
                plain_text,
                if params.base_rtl { 1 } else { 0 },
                native.map_or(&[], |n| n.breaks.isolates),
                params.arabic_numbers,
                &mut self.bidi_work,
                &mut self.bidi_classes,
                &mut self.bidi_levels,
            );
            bidi_uniform = (par_level == 0 || par_level == 1) && self.bidi_levels.iter().all(|&lv| lv == par_level);
        } else {
            self.bidi_levels.clear();
            self.bidi_classes.clear();
        }

        // 2. Tokenize, measure words, and apply TeX/Liang hyphenation.
        let tok_cfg = TokenizeConfig {
            fonts: params.fonts,
            face_reads_script_mask: params.face_reads_script_mask,
            should_hyphenate: params.should_hyphenate,
            hyphen_dict: params.hyphen_dict,
            hyphen_left_min: params.hyphen_left_min,
            hyphen_right_min: params.hyphen_right_min,
            hyphen_min_word_len: params.hyphen_min_word_len,
            letter_spacing_px: params.letter_spacing_px,
            word_spacing_px: params.word_spacing_px,
            script_context_enabled: params.script_context_enabled,
            has_measure_lang: params.has_measure_lang,
            own_pieces: params.own_pieces,
            fallback_script: params.fallback_script,
            slash_breaks: params.slash_breaks,
            bidi_levels: if has_bidi { Some(&self.bidi_levels) } else { None },
            bidi_uniform,
        };
        self.tok_scratch.keep_space_runs = self.formatted_exchange();
        self.tok_scratch.small_caps = self.exchange.as_ref().map_or(0, |ex| ex.small);
        if !tokenize_prepared(reg, word_cache, plain_text, spans, &tok_cfg, &mut self.tok_scratch, prepared) {
            return 0;
        }

        if self.tok_scratch.tokens.is_empty() {
            return u32::MAX;
        }

        // Two adjacent scripts share a pen. The first run still emits
        // glyphs and owns its source, but only the wider advance contributes.
        if let Some(native) = breaks {
            let tokens = &mut self.tok_scratch.tokens;
            // The label, en-space and optional leading space are kept as
            // real text. Use their shaped advances to position the tab
            // before passing widths to either line breaker.
            if let Some((at, right, stop)) = native.label
                && stop.is_finite()
                && stop >= 0.0
                && let Ok(gap) = tokens.binary_search_by_key(&at, |t| t.start)
                && gap > usize::from(right)
            {
                let label: f64 = tokens[usize::from(right)..gap].iter().map(|t| t.width).sum();
                if right {
                    tokens[0].width = (stop - tokens[gap].width - label).max(0.0);
                } else {
                    tokens[gap].width = tokens[gap].width.max(stop - label);
                }
            }
            for &at in native.stacked {
                let j = tokens.partition_point(|t| t.start < at);
                if j > 0
                    && j < tokens.len()
                    && tokens[j].start == at
                    && tokens[j - 1].start + tokens[j - 1].len == at
                    && (tokens[j - 1].font_slot & tokens[j].font_slot & 4) != 0
                    && tokens[j - 1].bp_count == 0
                    && tokens[j].bp_count == 0
                {
                    tokens[j].width = tokens[j].width.max(tokens[j - 1].width);
                    tokens[j - 1].width = 0.0;
                }
            }
        }

        // 3. Greedy path OR Knuth–Plass optimal path.
        self.lines.clear();
        self.segs.clear();
        let mut single_line = false;

        if params.greedy {
            if !self.layout_greedy(plain_text, params, native.is_some_and(|p| p.retain_spaces), boundaries, boxes) {
                return 0;
            }
        } else {
            let trace = self.exchange.as_ref().is_some_and(|ex| {
                ex.small != 0
                    || !ex.fixed.is_empty()
                    || ex.plain && (!classes.closed.is_empty() || native.is_some_and(|p| p.retain_spaces))
            });
            single_line = !trace && self.try_single_line(plain_text, params, boxes, boundaries);

            if !single_line {
                // 4. Kashida capacity marking (for justified Arabic paragraphs).
                if params.kashida_enabled
                    && has_bidi
                    && !mark_kashida_capacity(
                        reg,
                        word_cache,
                        &mut self.kashida_cache,
                        params.fonts,
                        plain_text,
                        &mut self.tok_scratch.tokens,
                        params.kashida_preset,
                        params.kashida_per_word,
                        params.kashida_max_length_px,
                    )
                {
                    return 0;
                }
                if let Some(native) = native.filter(|n| !n.breaks.rigid.is_empty()) {
                    let tokens = self.tok_scratch.tokens.iter_mut();
                    tokens.filter(|t| native.breaks.rigid(t.start)).for_each(|t| t.kashida = 0.);
                }

                // 5. Build Knuth–Plass Items directly in Rust.
                if !self.build_kp_items(plain_text, params, native, boundaries, boxes, classes) {
                    return 0;
                }

                // 6. Run Knuth–Plass DP solver directly on `self.kp_items`.
                self.fill_kp_options(params);
                if let Some(ex) = &mut self.exchange {
                    let spaces = native.filter(|p| p.retain_spaces).map_or(&[][..], |p| p.breaks.fixed);
                    ex.map(
                        &self.kp_items,
                        &self.kp_meta,
                        &self.tok_scratch.tokens,
                        spaces,
                        &mut self.kp_opts.fixed_breaks,
                    );
                }
                if let Some(edges) = native.and_then(|n| n.breaks.edges) {
                    let tokens = &self.tok_scratch.tokens;
                    let mut parts = self.kp_meta.iter().enumerate().map(|(i, m)| match self.kp_items.kind[i] {
                        ItemKind::Box => {
                            let start = tokens[m.token_idx as usize].start;
                            Part::Text(start + m.sub_start, start + m.sub_end)
                        }
                        ItemKind::Glue if m.token_idx >= 0 => Part::Space,
                        ItemKind::Penalty if self.kp_items.penalty[i] <= -KP_INFINITY => Part::End,
                        _ => Part::Nothing,
                    });
                    edges.write(&mut parts, &mut self.kp_opts.rules);
                }
                let breaks = self.breaker.breakpoints(&self.kp_items, &self.kp_opts);
                if breaks.is_empty() {
                    return 0;
                }
                self.out_breaks.extend_from_slice(breaks);

                // 7. Reconstruct lines, apply ownPieces rest widths, tracking, and space ratios.
                if !self.reconstruct_lines(reg, word_cache, plain_text, params, native, boxes, classes) {
                    return 0;
                }

                // 8. Check overfull line (same fallback-to-greedy rule as TS `hasOverfullLine`).
                for (li, line) in self.lines.iter().enumerate() {
                    let lw = params.widths[li.min(params.widths.len() - 1)];
                    let mut w = 0.0_f64;
                    for seg in &self.segs[line.seg_start..line.seg_start + line.seg_count] {
                        if params.ragged || !seg.is_space {
                            w += seg.width;
                        }
                    }
                    if w > lw + 0.5 {
                        return 0;
                    }
                }
            }
        }

        // 9. Apply UAX #9 BiDi line directions & visual ordering.
        if has_bidi
            && !apply_line_directions(
                reg,
                word_cache,
                params.fonts,
                plain_text,
                par_level,
                &self.bidi_levels,
                &self.bidi_classes,
                bidi_uniform,
                &self.out_text,
                &mut self.out_order,
                &mut self.lines,
                &mut self.segs,
                &mut self.bidi_line_scratch,
            )
        {
            return 0;
        }

        if let Some(native) = native.filter(|n| !n.breaks.rigid.is_empty()) {
            // A word that ends with a hyphen has its text elsewhere.
            let segs = self.segs.iter_mut().filter(|s| !s.text_in_out);
            segs.for_each(|s| s.rigid = native.breaks.rigid(s.text_start));
        }

        // 10. Apply Arabic kashida justification (skipped on single-line fast path, matching TS).
        if !single_line
            && params.kashida_enabled
            && has_bidi
            && !justify_lines_with_kashida(
                reg,
                word_cache,
                &mut self.kashida_cache,
                params.fonts,
                params.face_reads_script_mask,
                params.script_context_enabled,
                params.has_measure_lang,
                plain_text,
                &mut self.out_text,
                &mut self.out_kashida,
                &mut self.lines,
                &mut self.segs,
                params.widths,
                params.normal_space_width,
                params.kashida_preset,
                params.kashida_per_word,
                params.kashida_max_length_px,
                &mut self.kashida_scratch,
            )
        {
            return 0;
        }

        // 11. Runt check (`isRuntLastLine`) — Knuth–Plass path only.
        if !params.greedy && params.runt_min_width > 0.0 && self.lines.len() >= 2 {
            let last = &self.lines[self.lines.len() - 1];
            if !last.hyphenated && last.content_width < params.runt_min_width {
                self.out_last_line_runt = true;
            }
        }

        if !params.greedy
            && !single_line
            && let Some(ex) = &self.exchange
        {
            ex.write(&mut self.out_breaks);
        }

        // 12. Serialize compact flat output buffers for JS.
        if breaks.is_none() {
            self.serialize_outputs();
        } else {
            self.out_line_count = self.lines.len() as u32;
        }
        self.out_line_count
    }

    /// Reuse the token measurements at every unselected discretionary cut.
    fn unbroken(segs: &mut Vec<SegWork>, scratch: &TokenizeScratch, tokens: &[Token], plain_text: &[u16]) {
        for t in tokens {
            if t.is_space {
                segs.push(SegWork {
                    rigid: false,
                    is_space: true,
                    bold: false,
                    italic: false,
                    font_slot: t.font_slot,
                    text_start: t.start,
                    text_len: t.len,
                    text_in_out: false,
                    width: t.width,
                    script_context: SC_NONE,
                    rtl: false,
                    level: 0,
                    kashida_start: 0,
                    kashida_count: 0,
                });
                continue;
            }
            if t.bp_count > 0 {
                let b0 = t.bp_start as usize;
                let b1 = b0 + usize::from(t.bp_count);
                let mut prev_ci = 0_u32;
                let mut prev_w = 0.0_f64;
                for bp in &scratch.bps[b0..b1] {
                    segs.push(SegWork {
                        rigid: false,
                        is_space: false,
                        bold: t.bold,
                        italic: t.italic,
                        font_slot: t.font_slot,
                        text_start: t.start + prev_ci,
                        text_len: bp.char_index - prev_ci,
                        text_in_out: false,
                        width: bp.width_before - prev_w,
                        script_context: scratch.part_script(plain_text, t, prev_ci, bp.char_index),
                        rtl: false,
                        level: 0,
                        kashida_start: 0,
                        kashida_count: 0,
                    });
                    prev_ci = bp.char_index;
                    prev_w = bp.width_before;
                }
                segs.push(SegWork {
                    rigid: false,
                    is_space: false,
                    bold: t.bold,
                    italic: t.italic,
                    font_slot: t.font_slot,
                    text_start: t.start + prev_ci,
                    text_len: t.len - prev_ci,
                    text_in_out: false,
                    width: t.width - prev_w,
                    script_context: scratch.part_script(plain_text, t, prev_ci, t.len),
                    rtl: false,
                    level: 0,
                    kashida_start: 0,
                    kashida_count: 0,
                });
            } else {
                segs.push(SegWork {
                    rigid: false,
                    is_space: false,
                    bold: t.bold,
                    italic: t.italic,
                    font_slot: t.font_slot,
                    text_start: t.start,
                    text_len: t.len,
                    text_in_out: false,
                    width: t.width,
                    script_context: t.script_context,
                    rtl: false,
                    level: 0,
                    kashida_start: 0,
                    kashida_count: 0,
                });
            }
        }
    }

    fn layout_greedy(
        &mut self,
        plain_text: &[u16],
        params: &RichParams<'_>,
        retain_spaces: bool,
        boundaries: &[u32],
        boxes: Boxes<'_>,
    ) -> bool {
        let authored = |start: u32, len: u32| {
            retain_spaces && tokenize::is_character_space_run(&plain_text[start as usize..(start + len) as usize])
        };
        let tokens = &self.tok_scratch.tokens;
        let n = tokens.len();
        let mut tok_idx = 0usize;
        let mut li = 0usize;

        while tok_idx < n {
            let line_indent = params.indents[li.min(params.indents.len() - 1)];
            let line_max_width = params.widths[li.min(params.widths.len() - 1)];

            while tok_idx < n && tokens[tok_idx].is_space {
                tok_idx += 1;
            }
            if tok_idx >= n {
                break;
            }

            let seg_start = self.segs.len();
            let first_token = tok_idx;
            let mut line_width = 0.0_f64;

            while tok_idx < n {
                let tok = tokens[tok_idx];
                let suffix = if retain_spaces && !tok.is_space {
                    tokens.get(tok_idx + 1).filter(|s| s.is_space && authored(s.start, s.len)).map_or(0., |s| s.width)
                } else {
                    0.
                };
                if line_width + tok.width + suffix <= line_max_width {
                    self.segs.push(SegWork {
                        rigid: false,
                        is_space: tok.is_space,
                        bold: if tok.is_space { false } else { tok.bold },
                        italic: if tok.is_space { false } else { tok.italic },
                        font_slot: tok.font_slot,
                        text_start: tok.start,
                        text_len: tok.len,
                        text_in_out: false,
                        width: tok.width,
                        script_context: if tok.is_space { SC_NONE } else { tok.script_context },
                        rtl: false,
                        level: 0,
                        kashida_start: 0,
                        kashida_count: 0,
                    });
                    line_width += tok.width;
                    tok_idx += 1;
                    continue;
                }

                // Overflow: bail on hyphenated/compound splits, dashes, or empty-line overwide words.
                if !tok.is_space {
                    if tok.bp_count > 0 {
                        return false;
                    }
                    let slice = &plain_text[tok.start as usize..(tok.start + tok.len) as usize];
                    if slice.iter().any(|&c| c == 0x2013 || c == 0x2014) {
                        return false;
                    }
                }
                let line_len = self.segs.len() - seg_start;
                if line_len == 0 {
                    // Single token wider than the line: bail to TS for emergencySplit / wordOverflow.
                    return false;
                }

                // Glued non-space tokens touching at a span or BiDi cut stay together.
                if !tok.is_space {
                    let mut glued = 0usize;
                    while glued < line_len && !self.segs[self.segs.len() - 1 - glued].is_space {
                        if !boundaries.is_empty() && boundaries.binary_search(&tokens[tok_idx - glued].start).is_ok() {
                            break;
                        }
                        glued += 1;
                    }
                    if glued > 0 {
                        if glued >= line_len {
                            return false;
                        }
                        // Check none of the glued tokens had break points or dashes that greedy would split at.
                        for g in 0..glued {
                            let gt = tokens[tok_idx - 1 - g];
                            if gt.bp_count > 0 {
                                return false;
                            }
                            let gslice = &plain_text[gt.start as usize..(gt.start + gt.len) as usize];
                            if gslice.iter().any(|&c| c == 0x2013 || c == 0x2014) {
                                return false;
                            }
                        }
                        for _ in 0..glued {
                            self.segs.pop();
                        }
                        tok_idx -= glued;
                    }
                }
                break;
            }

            if self.segs.len() == seg_start {
                break;
            }
            while self.segs.len() > seg_start
                && self.segs.last().is_some_and(|s| s.is_space && !authored(s.text_start, s.text_len))
            {
                self.segs.pop();
            }

            // The greedy walk above uses one segment per token to back
            // off a glued tail. Expand the intervals only after the fit.
            if self.plain_exchange() {
                let set = &tokens[first_token..first_token + self.segs.len() - seg_start];
                if set.iter().any(|t| t.bp_count > 0) {
                    self.segs.truncate(seg_start);
                    Self::unbroken(&mut self.segs, &self.tok_scratch, set, plain_text);
                }
            }

            // An authored space travels with the word it follows. Once
            // the line ends are known, keep its actual advance out of
            // the stretch and shrink budget for normal separators.
            if retain_spaces {
                for s in &mut self.segs[seg_start..] {
                    if s.is_space && authored(s.text_start, s.text_len) {
                        s.is_space = false;
                    }
                }
            }
            boxes.unite(&mut self.segs, seg_start);
            let mut peek = tok_idx;
            while peek < n && tokens[peek].is_space {
                peek += 1;
            }
            let is_last_line = peek >= n;

            let mut content_width = 0.0_f64;
            let mut word_width = 0.0_f64;
            let mut own_spaces = 0.0_f64;
            let mut space_count = 0_u32;
            for seg in &self.segs[seg_start..] {
                content_width += seg.width;
                if seg.is_space {
                    space_count += 1;
                    own_spaces += seg.width;
                } else {
                    word_width += seg.width;
                }
            }
            let (space_ratio, limit_ratio) = if !params.ragged && !is_last_line {
                justified_space_ratios(line_max_width - word_width, own_spaces, space_count, params.normal_space_width)
            } else {
                (None, None)
            };

            self.lines.push(LineWork {
                seg_start,
                seg_count: self.segs.len() - seg_start,
                indent: line_indent,
                content_width,
                hyphenated: false,
                hard_hyphen: false,
                is_last_line,
                space_ratio,
                limit_ratio,
                letter_spacing: 0.0,
                order_start: 0,
                order_count: 0,
                reversed_order: false,
                kashida_count: 0,
            });
            li += 1;
        }
        true
    }

    fn try_single_line(
        &mut self,
        plain_text: &[u16],
        params: &RichParams<'_>,
        boxes: Boxes<'_>,
        boundaries: &[u32],
    ) -> bool {
        if params.looseness != 0 {
            return false;
        }
        let available = params.widths[0];
        let mut total_width = 0.0_f64;
        let mut item_count = 0_u32;
        let tokens = &self.tok_scratch.tokens;
        for (i, t) in tokens.iter().enumerate() {
            total_width += t.width;
            if t.is_space {
                item_count += 1;
            } else {
                item_count += u32::from(t.bp_count) * 2 + 1 + u32::from(joint_before(tokens, i, boundaries));
            }
        }
        if total_width > available - 1e-6 {
            return false;
        }
        if params.runt_penalty > 0.0 && total_width > 0.0 && total_width < params.runt_min_width {
            return false;
        }

        self.segs.clear();
        Self::unbroken(&mut self.segs, &self.tok_scratch, &self.tok_scratch.tokens, plain_text);
        while self.segs.last().is_some_and(|s| s.is_space) {
            self.segs.pop();
        }
        boxes.unite(&mut self.segs, 0);
        let mut content_width = 0.0_f64;
        for s in &self.segs {
            content_width += s.width;
        }
        if content_width > available + 1e-6 {
            self.segs.clear();
            return false;
        }

        self.lines.push(LineWork {
            seg_start: 0,
            seg_count: self.segs.len(),
            indent: params.indents[0],
            content_width,
            hyphenated: false,
            hard_hyphen: false,
            is_last_line: true,
            space_ratio: None,
            limit_ratio: None,
            letter_spacing: 0.0,
            order_start: 0,
            order_count: 0,
            reversed_order: false,
            kashida_count: 0,
        });
        self.out_breaks.push(item_count + 1);
        true
    }

    fn build_kp_items(
        &mut self,
        plain_text: &[u16],
        params: &RichParams<'_>,
        native: Option<NativeParagraph<'_>>,
        boundaries: &[u32],
        boxes: Boxes<'_>,
        classes: BreakClasses<'_>,
    ) -> bool {
        self.kp_items.clear();
        self.kp_meta.clear();

        let stretch_per_space = params.space_width * (params.max_stretch_ratio - 1.0);
        let shrink_per_space = params.space_width * (1.0 - params.min_shrink_ratio);
        let need_chars = params.tracking_per_char > 0.0;
        let mut positions = tracking_counts(native.map_or(&[], |n| n.breaks.stacked));

        for (ti, t) in self.tok_scratch.tokens.iter().enumerate() {
            let ti_i32 = ti as i32;
            // Small caps are separate face runs. A dictionary point on
            // their boundary belongs to neither run's internal cuts.
            let small = self.tok_scratch.small_caps;
            if small != 0
                && ti > 0
                && !t.is_space
                && let Some(prev) = self.tok_scratch.tokens.get(ti - 1)
                && !prev.is_space
                && prev.font_slot ^ t.font_slot == small
                && let Some(points) = native.map(|n| n.breaks.points)
                && let Ok(i) = points.binary_search_by_key(&t.start, |p| p.at)
                && !points[i].bare
            {
                self.kp_items.push(
                    ItemKind::Penalty,
                    prev.hyphen_width,
                    0.,
                    0.,
                    HYPHEN_PENALTY,
                    KP_FLAG_FLAGGED | KP_FLAG_ZONED,
                    1.,
                    0.,
                    0.,
                );
                self.kp_meta.push(ItemMeta {
                    token_idx: ti_i32 - 1,
                    sub_start: 0,
                    sub_end: 0,
                    bare: false,
                    free_joint: false,
                    has_post_shift: false,
                    dot: 0.,
                });
            }
            if joint_before(&self.tok_scratch.tokens, ti, boundaries) {
                // A public trace can retain an item boundary even when
                // the language forbids breaking between these words.
                let cost = if classes.closed.binary_search(&t.start).is_ok() { KP_INFINITY } else { 0. };
                self.kp_items.push(ItemKind::Penalty, 0., 0., 0., cost, 0, 0., 0., 0.);
                self.kp_meta.push(ItemMeta {
                    token_idx: -1,
                    sub_start: 0,
                    sub_end: 0,
                    bare: true,
                    free_joint: false,
                    has_post_shift: false,
                    dot: 0.,
                });
            }
            if t.is_space {
                let fixed = boxes.gap(t.start);
                let costs = native.map_or(&[][..], |n| n.breaks.costs);
                let cost = costs.get(costs.partition_point(|&(at, _)| at < t.start));
                let cost = cost.filter(|&&(at, _)| at < t.start + t.len).map_or(0., |c| c.1);
                self.kp_items.push(
                    ItemKind::Glue,
                    t.width,
                    if fixed { 0. } else { stretch_per_space },
                    if fixed { 0. } else { shrink_per_space },
                    cost,
                    if fixed { 0 } else { KP_FLAG_WORD_SPACE },
                    0.0,
                    0.0,
                    0.0,
                );
                self.kp_meta.push(ItemMeta {
                    token_idx: ti_i32,
                    sub_start: 0,
                    sub_end: t.len,
                    bare: false,
                    free_joint: false,
                    has_post_shift: false,
                    dot: 0.,
                });
                continue;
            }

            let word = &plain_text[t.start as usize..(t.start + t.len) as usize];
            let framed = boxes.contains(t.start);
            let still = framed || native.is_some_and(|n| n.breaks.labels.binary_search(&t.start).is_ok());
            let atomic = framed || native.is_some_and(|n| n.fixed(t.start)) || joining_script_in(word);

            if t.bp_count > 0 {
                let b0 = t.bp_start as usize;
                let b1 = b0 + usize::from(t.bp_count);
                let mut prev_ci = 0_u32;
                let mut prev_w = 0.0_f64;

                for bp in &self.tok_scratch.bps[b0..b1] {
                    let ci = bp.char_index;
                    let chars = if atomic || !need_chars {
                        0.0
                    } else {
                        let Some(gc) =
                            classes.graphemes(&word[prev_ci as usize..ci as usize], (t.start + prev_ci) as usize)
                        else {
                            return false;
                        };
                        gc as f64
                    };
                    self.kp_items.push(ItemKind::Box, bp.width_before - prev_w, 0.0, 0.0, 0.0, 0, chars, 0.0, 0.0);
                    self.kp_meta.push(ItemMeta {
                        token_idx: ti_i32,
                        sub_start: prev_ci,
                        sub_end: ci,
                        bare: false,
                        free_joint: false,
                        has_post_shift: false,
                        dot: 0.,
                    });

                    let pen_w = if bp.bare { 0.0 } else { t.hyphen_width - bp.dot };
                    let pen_chars = if bp.bare { 0.0 } else { 1.0 };
                    // A free joint divides the word in the VDT without
                    // contributing to the consecutive syllable penalty.
                    let at = t.start + ci;
                    let free_joint = bp.bare
                        && (matches!(word[..ci as usize].last(), Some(0x2013 | 0x2014))
                            || classes.free.binary_search(&at).is_ok());
                    let closed = bp.bare && classes.closed.binary_search(&at).is_ok();
                    let pen_flags = if free_joint || closed {
                        0
                    } else if bp.bare || classes.authored.binary_search(&at).is_ok() {
                        KP_FLAG_FLAGGED
                    } else {
                        KP_FLAG_FLAGGED | KP_FLAG_ZONED
                    };
                    let lead = if bp.bare { classes.lead(at) } else { 0. };
                    let post_w = if bp.has_rest_shift { bp.rest_shift } else { 0.0 } + lead;
                    self.kp_items.push(
                        ItemKind::Penalty,
                        pen_w,
                        0.0,
                        0.0,
                        match (closed, free_joint) {
                            (true, _) => KP_INFINITY,
                            (_, true) => 0.,
                            _ => HYPHEN_PENALTY,
                        },
                        pen_flags,
                        pen_chars,
                        post_w,
                        f64::from(u8::from(lead > 0.)),
                    );
                    self.kp_meta.push(ItemMeta {
                        token_idx: ti_i32,
                        sub_start: 0,
                        sub_end: 0,
                        bare: bp.bare,
                        free_joint,
                        has_post_shift: bp.has_rest_shift,
                        dot: bp.dot,
                    });

                    prev_ci = ci;
                    prev_w = bp.width_before;
                }

                let tail_chars = if atomic || !need_chars {
                    0.0
                } else {
                    let Some(gc) = classes.graphemes(&word[prev_ci as usize..], (t.start + prev_ci) as usize) else {
                        return false;
                    };
                    gc as f64
                };
                self.kp_items.push(ItemKind::Box, t.width - prev_w, 0.0, 0.0, 0.0, 0, tail_chars, 0.0, 0.0);
                self.kp_meta.push(ItemMeta {
                    token_idx: ti_i32,
                    sub_start: prev_ci,
                    sub_end: t.len,
                    bare: false,
                    free_joint: false,
                    has_post_shift: false,
                    dot: 0.,
                });
            } else {
                let chars = if atomic || !need_chars {
                    0.0
                } else {
                    let Some(gc) = classes
                        .graphemes(word, t.start as usize)
                        .or_else(|| native?.word(t.start).map(|w| w.graphemes as usize))
                    else {
                        return false;
                    };
                    positions(t.start, t.len, gc) as f64
                };
                let flags = if still { KP_FLAG_NO_TRACKING } else { 0 };
                self.kp_items.push(ItemKind::Box, t.width, t.kashida, 0.0, 0.0, flags, chars, 0.0, 0.0);
                self.kp_meta.push(ItemMeta {
                    token_idx: ti_i32,
                    sub_start: 0,
                    sub_end: t.len,
                    bare: false,
                    free_joint: false,
                    has_post_shift: false,
                    dot: 0.,
                });
            }
        }

        // Closing glue + forced break penalty.
        self.kp_items.push(ItemKind::Glue, 0.0, MAX_STRETCH, 0.0, 0.0, 0, 0.0, 0.0, 0.0);
        self.kp_meta.push(ItemMeta {
            token_idx: -1,
            sub_start: 0,
            sub_end: 0,
            bare: false,
            free_joint: false,
            has_post_shift: false,
            dot: 0.,
        });
        self.kp_items.push(ItemKind::Penalty, 0.0, 0.0, 0.0, -KP_INFINITY, 0, 0.0, 0.0, 0.0);
        self.kp_meta.push(ItemMeta {
            token_idx: -1,
            sub_start: 0,
            sub_end: 0,
            bare: false,
            free_joint: false,
            has_post_shift: false,
            dot: 0.,
        });

        true
    }

    fn fill_kp_options(&mut self, params: &RichParams<'_>) {
        let o = &mut self.kp_opts;
        o.widths.clear();
        o.widths.extend_from_slice(params.widths);
        o.uniform_from = params.uniform_from;
        o.normal_space_width = params.space_width;
        o.max_stretch_ratio = params.max_stretch_ratio;
        o.runt_penalty = params.runt_penalty;
        o.runt_min_width = params.runt_min_width;
        o.runt_graded = params.runt_graded;
        o.avoid_hyphen_at_lines.clear();
        o.avoid_hyphen_at_lines.extend_from_slice(params.avoid_hyphen_at_lines);
        o.fixed_breaks.clear();
        o.looseness = params.looseness;
        o.looseness_mode = LoosenessMode::default();
        o.tracking_per_char = params.tracking_per_char;
        o.ragged_stretch = params.ragged_stretch;
        o.hyphenation_zone = params.hyphenation_zone;
        o.rules.ladder_run = params.ladder_run;
        o.rules.ladder_demerits = params.ladder_demerits;
        o.rules.last_word_demerits = params.last_word_demerits;
        o.rules.extra_hyphen_penalty = params.extra_hyphen_penalty;
        o.rules.stack_demerits = None;
    }

    #[allow(clippy::too_many_arguments)]
    fn reconstruct_lines(
        &mut self,
        reg: &mut ShaperRegistry,
        word_cache: &mut WordMeasureCache,
        plain_text: &[u16],
        params: &RichParams<'_>,
        native: Option<NativeParagraph<'_>>,
        boxes: Boxes<'_>,
        classes: BreakClasses<'_>,
    ) -> bool {
        let break_count = self.out_breaks.len();
        let mut line_start = 0usize;

        for li in 0..break_count {
            let break_at = self.out_breaks[li] as usize;
            let is_last_line = li + 1 == break_count;
            let line_indent = params.indents[li.min(params.indents.len() - 1)];
            let line_max_width = params.widths[li.min(params.widths.len() - 1)];

            let break_kind = self.kp_items.kind[break_at];
            let break_flags = self.kp_items.flags[break_at];
            let break_meta = self.kp_meta[break_at];
            let hyphenated =
                break_kind == ItemKind::Penalty && ((break_flags & KP_FLAG_FLAGGED) != 0 || break_meta.free_joint);

            // `ownPieces` rest-piece measurement when the previous line broke inside a word (#770).
            self.rest_boxes.clear();
            self.rest_cuts.clear();
            self.rest_widths.clear();
            let mut dot = break_meta.dot;
            if line_start > 0 {
                let before_idx = line_start - 1;
                if self.kp_items.kind[before_idx] == ItemKind::Penalty && self.kp_meta[before_idx].has_post_shift {
                    let tok_idx = self.kp_meta[before_idx].token_idx;
                    let mut j = line_start;
                    while j < break_at && self.kp_meta[j].token_idx == tok_idx {
                        if self.kp_items.kind[j] == ItemKind::Box {
                            self.rest_boxes.push(j);
                            self.rest_cuts.push(self.kp_meta[j].sub_end);
                        }
                        j += 1;
                    }
                    // A rest that ends in `l·l` again loses the dot before
                    // it is measured.
                    if break_meta.dot > 0.
                        && j == break_at
                        && break_meta.token_idx == tok_idx
                        && let Some(cut) = self.rest_cuts.last_mut()
                    {
                        *cut -= 1;
                        dot = 0.;
                    }
                    if !self.rest_boxes.is_empty() {
                        let tok = self.tok_scratch.tokens[tok_idx as usize];
                        let from = self.kp_meta[self.rest_boxes[0]].sub_start;
                        if !measure_rest_pieces(
                            reg,
                            word_cache,
                            params.fonts,
                            plain_text,
                            &tok,
                            self.tok_scratch.initial(&tok),
                            classes,
                            from,
                            &self.rest_cuts,
                            &mut self.rest_mark_buf,
                            &mut self.rest_widths,
                        ) {
                            return false;
                        }
                    }
                }
            }

            let seg_start = self.segs.len();
            let mut rest_cursor = 0usize;
            // A repeated hyphen is a segment without text.
            let before = line_start.checked_sub(1).map(|i| self.kp_meta[i]).filter(|m| m.bare && m.token_idx >= 0);
            if let Some(m) = before
                && !classes.leads.is_empty()
            {
                let tok = self.tok_scratch.tokens[m.token_idx as usize];
                let at = tok.start + self.kp_meta[line_start].sub_start;
                let width = classes.lead(at);
                if width > 0. {
                    self.segs.push(SegWork {
                        rigid: false,
                        is_space: false,
                        bold: tok.bold,
                        italic: tok.italic,
                        font_slot: tok.font_slot,
                        text_start: at,
                        text_len: 0,
                        text_in_out: false,
                        width,
                        script_context: SC_NONE,
                        rtl: false,
                        level: 0,
                        kashida_start: 0,
                        kashida_count: 0,
                    });
                }
            }

            for j in line_start..break_at {
                let meta = self.kp_meta[j];
                if meta.token_idx < 0 {
                    continue;
                }
                let tok = self.tok_scratch.tokens[meta.token_idx as usize];
                match self.kp_items.kind[j] {
                    ItemKind::Box => {
                        let w = if rest_cursor < self.rest_boxes.len() && self.rest_boxes[rest_cursor] == j {
                            let rw = self.rest_widths[rest_cursor];
                            rest_cursor += 1;
                            rw
                        } else {
                            self.kp_items.width[j]
                        };
                        self.segs.push(SegWork {
                            rigid: false,
                            is_space: false,
                            bold: tok.bold,
                            italic: tok.italic,
                            font_slot: tok.font_slot,
                            text_start: tok.start + meta.sub_start,
                            text_len: meta.sub_end - meta.sub_start,
                            text_in_out: false,
                            width: w,
                            script_context: self.tok_scratch.part_script(
                                plain_text,
                                &tok,
                                meta.sub_start,
                                meta.sub_end,
                            ),
                            rtl: false,
                            level: 0,
                            kashida_start: 0,
                            kashida_count: 0,
                        });
                    }
                    ItemKind::Glue => {
                        self.segs.push(SegWork {
                            rigid: false,
                            is_space: true,
                            bold: false,
                            italic: false,
                            font_slot: tok.font_slot,
                            text_start: tok.start,
                            text_len: tok.len,
                            text_in_out: false,
                            width: self.kp_items.width[j],
                            script_context: SC_NONE,
                            rtl: false,
                            level: 0,
                            kashida_start: 0,
                            kashida_count: 0,
                        });
                    }
                    ItemKind::Penalty => {}
                }
            }

            // Trim trailing spaces on this line.
            while self.segs.len() > seg_start && self.segs[self.segs.len() - 1].is_space {
                self.segs.pop();
            }

            // Append '-' to last text segment if hyphenated (and not a hard hyphen).
            let mut divided = None;
            if hyphenated && !break_meta.bare && self.segs.len() > seg_start {
                let last_idx = self.segs.len() - 1;
                if !self.segs[last_idx].is_space {
                    let hyphen_w = if break_meta.token_idx >= 0 {
                        self.tok_scratch.tokens[break_meta.token_idx as usize].hyphen_width
                    } else {
                        0.0
                    };
                    let last = &mut self.segs[last_idx];
                    let out_start = self.out_text.len() as u32;
                    if params.tracking_per_char > 0. && !last.text_in_out {
                        let a = last.text_start as usize;
                        let head = classes.graphemes(&plain_text[a..a + last.text_len as usize], a);
                        divided = head.map(|n| n + usize::from(break_meta.dot <= 0.));
                    }
                    if last.text_in_out {
                        let a = last.text_start as usize;
                        let b = a + last.text_len as usize;
                        self.out_text.extend_from_within(a..b);
                    } else {
                        let a = last.text_start as usize;
                        let b = a + last.text_len as usize;
                        self.out_text.extend_from_slice(&plain_text[a..b]);
                    }
                    if break_meta.dot > 0. {
                        self.out_text.pop();
                        last.text_len -= 1;
                    }
                    self.out_text.push(b'-' as u16);
                    last.text_start = out_start;
                    last.text_len += 1;
                    last.text_in_out = true;
                    last.width += hyphen_w - dot;
                }
            }

            boxes.unite(&mut self.segs, seg_start);
            // Line justification tracking (`lineTracking` + `trackSegments`).
            let tracking = if params.tracking_per_char > 0.0 {
                compute_line_tracking(&self.kp_items, line_start, break_at, line_max_width, params.tracking_per_char)
            } else {
                0.0
            };
            if tracking != 0.0 {
                let mut positions = tracking_counts(native.map_or(&[], |n| n.breaks.stacked));
                for seg in &mut self.segs[seg_start..] {
                    let fixed = || boxes.contains(seg.text_start) || native.is_some_and(|n| n.fixed(seg.text_start));
                    if seg.is_space || (!seg.text_in_out && fixed()) {
                        continue;
                    }
                    let slice = if seg.text_in_out {
                        &self.out_text[seg.text_start as usize..(seg.text_start + seg.text_len) as usize]
                    } else {
                        &plain_text[seg.text_start as usize..(seg.text_start + seg.text_len) as usize]
                    };
                    if joining_script_in(slice) {
                        continue;
                    }
                    let count = if seg.text_len == 0 {
                        Some(1)
                    } else if seg.text_in_out {
                        divided.or_else(|| simple_grapheme_count(slice))
                    } else {
                        classes.graphemes(slice, seg.text_start as usize)
                    };
                    let Some(gc) = count else {
                        return false;
                    };
                    let count = if seg.text_in_out { gc } else { positions(seg.text_start, seg.text_len, gc) };
                    seg.width += tracking * count as f64;
                }
            }

            let mut content_width = 0.0_f64;
            let mut word_width = 0.0_f64;
            let mut own_spaces = 0.0_f64;
            let mut space_count = 0_u32;
            for seg in &self.segs[seg_start..] {
                content_width += seg.width;
                if seg.is_space {
                    space_count += 1;
                    own_spaces += seg.width;
                } else {
                    word_width += seg.width;
                }
            }

            let (space_ratio, limit_ratio) = if !params.ragged && !is_last_line {
                justified_space_ratios(line_max_width - word_width, own_spaces, space_count, params.normal_space_width)
            } else {
                (None, None)
            };

            self.lines.push(LineWork {
                seg_start,
                seg_count: self.segs.len() - seg_start,
                indent: line_indent,
                content_width,
                hyphenated,
                hard_hyphen: hyphenated && break_meta.bare && !break_meta.free_joint,
                is_last_line,
                space_ratio,
                limit_ratio,
                letter_spacing: tracking,
                order_start: 0,
                order_count: 0,
                reversed_order: false,
                kashida_count: 0,
            });

            line_start = break_at + 1;
        }

        true
    }

    fn serialize_outputs(&mut self) {
        let line_count = self.lines.len();
        let seg_count = self.segs.len();
        self.out_lines_u32.reserve(line_count * 6);
        self.out_lines_f64.reserve(line_count * 5);
        self.out_segs_u32.reserve(seg_count * 5);
        self.out_segs_f64.reserve(seg_count);

        for line in &self.lines {
            let mut flags = 0_u32;
            if line.hyphenated {
                flags |= LINE_FLAG_HYPHENATED;
            }
            if line.hard_hyphen {
                flags |= LINE_FLAG_HARD_HYPHEN;
            }
            if line.is_last_line {
                flags |= LINE_FLAG_IS_LAST;
            }
            if line.space_ratio.is_some() {
                flags |= LINE_FLAG_HAS_SPACE_RATIO;
            }
            if line.limit_ratio.is_some() {
                flags |= LINE_FLAG_HAS_LIMIT_RATIO;
            }
            if line.letter_spacing != 0.0 {
                flags |= LINE_FLAG_HAS_LETTER_SPACING;
            }
            if line.reversed_order {
                flags |= LINE_FLAG_REVERSED_ORDER;
            }
            if line.kashida_count > 0 {
                flags |= LINE_FLAG_HAS_KASHIDA;
            }
            self.out_lines_u32.push(line.seg_start as u32);
            self.out_lines_u32.push(line.seg_count as u32);
            self.out_lines_u32.push(line.order_start as u32);
            self.out_lines_u32.push(line.order_count as u32);
            self.out_lines_u32.push(flags);
            self.out_lines_u32.push(line.kashida_count);

            self.out_lines_f64.push(line.indent);
            self.out_lines_f64.push(line.content_width);
            self.out_lines_f64.push(line.space_ratio.unwrap_or(0.0));
            self.out_lines_f64.push(line.limit_ratio.unwrap_or(0.0));
            self.out_lines_f64.push(line.letter_spacing);
        }

        for seg in &self.segs {
            let mut flags = (u32::from(seg.level) << 8) | (u32::from(seg.script_context) << 16);
            if seg.is_space {
                flags |= SEG_FLAG_IS_SPACE;
            }
            if seg.bold {
                flags |= SEG_FLAG_BOLD;
            }
            if seg.italic {
                flags |= SEG_FLAG_ITALIC;
            }
            if seg.rtl {
                flags |= SEG_FLAG_RTL;
            }
            if seg.text_in_out {
                flags |= SEG_FLAG_TEXT_IN_OUT;
            }
            self.out_segs_u32.push(seg.text_start);
            self.out_segs_u32.push(seg.text_len);
            self.out_segs_u32.push(seg.kashida_start);
            self.out_segs_u32.push(seg.kashida_count);
            self.out_segs_u32.push(flags);
            self.out_segs_f64.push(seg.width);
        }

        self.out_line_count = line_count as u32;
    }
}

/// Computes `lineTracking` matching `packages/postext/src/knuthPlass/tracking.ts`.
fn compute_line_tracking(
    items: &Items,
    line_start: usize,
    break_at: usize,
    line_width: f64,
    tracking_per_char: f64,
) -> f64 {
    let mut width = 0.0_f64;
    let mut stretch = 0.0_f64;
    let mut shrink = 0.0_f64;
    let mut chars = 0.0_f64;
    let mut spaces = 0_u32;
    for j in line_start..break_at {
        match items.kind[j] {
            ItemKind::Box => {
                width += items.width[j];
                if items.flags[j] & KP_FLAG_NO_TRACKING != 0 {
                    return 0.;
                }
                stretch += items.stretch[j];
                chars += items.chars[j];
            }
            ItemKind::Glue => {
                width += items.width[j];
                stretch += items.stretch[j];
                shrink += items.shrink[j];
                if (items.flags[j] & KP_FLAG_WORD_SPACE) != 0 {
                    spaces += 1;
                }
            }
            ItemKind::Penalty => {}
        }
    }
    if items.kind[break_at] == ItemKind::Penalty {
        width += items.width[break_at];
        chars += items.chars[break_at];
    }
    if line_start > 0 && items.kind[line_start - 1] == ItemKind::Penalty {
        width += items.post_width[line_start - 1];
        chars += items.post_chars[line_start - 1];
    }
    adjust_line(line_width - width, stretch, shrink, chars, tracking_per_char, spaces > 0).tracking
}

#[allow(clippy::too_many_arguments)]
fn measure_rest_pieces(
    reg: &mut ShaperRegistry,
    cache: &mut WordMeasureCache,
    fonts: &[FontSpec],
    plain_text: &[u16],
    tok: &Token,
    initial: u8,
    classes: BreakClasses<'_>,
    from: u32,
    cuts: &[u32],
    mark_buf: &mut Vec<u16>,
    out_widths: &mut Vec<f64>,
) -> bool {
    let Some(font) = fonts.get(usize::from(tok.font_slot)) else {
        return false;
    };
    let word = &plain_text[tok.start as usize..(tok.start + tok.len) as usize];
    let mut before = 0.0_f64;
    for &to in cuts {
        let slice = &word[from as usize..to as usize];
        let script = if initial == SC_NONE {
            tok.script_context
        } else {
            tokenize::piece_script_u16(word, from as usize..to as usize, initial)
        };
        let base = if script != SC_NONE {
            let Some(w) = measure_script_text_width(reg, cache, font, slice, script, tok.script_rtl, mark_buf) else {
                return false;
            };
            w
        } else {
            let Some(w) = cache.piece_advance(reg, font, slice, tok.script_rtl) else {
                return false;
            };
            w
        };
        let tr = if tok.own_spacing == 0.0 {
            0.0
        } else {
            let Some(gc) = classes.graphemes(slice, (tok.start + from) as usize) else {
                return false;
            };
            tok.own_spacing * (gc as f64)
        };
        let up_to = base + tr;
        out_widths.push(up_to - before);
        before = up_to;
    }
    true
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::word_measure::FaceSlot;

    fn load_font(reg: &mut ShaperRegistry, rel: &str, px: f64) -> FontSpec<'static> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let base = if env!("CARGO_PKG_NAME") == "postext" { dir } else { dir.join("../../..") };
        let bytes = std::fs::read(base.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let face_id = reg.create_face(bytes, 0);
        assert_ne!(face_id, 0);
        let upem = reg.face_upem(face_id);
        let font_id = reg.create_font(face_id);
        assert_ne!(font_id, 0);
        FontSpec::new(&[FaceSlot { font_id, upem, feat_id: 0 }], px, 0)
    }

    #[test]
    fn a_cell_cannot_supply_a_word_the_word_breaker_declines() {
        let mut registry = ShaperRegistry::new();
        let font =
            load_font(&mut registry, "packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf", 20.);
        let ideograph = '本' as u16;
        for word_first in [true, false] {
            let mut cache = WordMeasureCache::new();
            if word_first {
                assert!(cache.measure(&mut registry, &font, &[ideograph], false, false).is_none());
            }
            assert_eq!(cache.measure_single_bmp(&mut registry, &font, ideograph), Some(20.));
            for ink in [false, true] {
                assert!(cache.measure(&mut registry, &font, &[ideograph], false, ink).is_none());
            }
            assert_eq!(cache.measure_single_bmp(&mut registry, &font, ideograph), Some(20.));
        }
    }

    #[test]
    fn a_devanagari_vowel_sign_counts_with_its_letter() {
        let word: Vec<u16> = "किताब".encode_utf16().collect();
        let classes = BreakClasses { authored: &[], free: &[], cluster_ends: &[2, 4, 5], ..Default::default() };
        assert_eq!(classes.graphemes(&word, 0), Some(3));
        assert_eq!(classes.graphemes(&word[2..], 2), Some(2));
        assert_eq!(classes.graphemes(&word[1..], 1), None);
    }

    #[test]
    fn extended_words_use_the_entire_stack_and_the_exact_instance_size() {
        let mut registry = ShaperRegistry::new();
        let latin = load_font(&mut registry, "packages/postext-cli/fonts/EBGaramond-400.ttf", 24.);
        let arabic =
            load_font(&mut registry, "packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf", 24.);
        let mut slots = [latin.faces[0]; 7];
        slots[6] = arabic.faces[0];
        let tail = FontSpec::borrowed(&slots, 24., 0);
        let short = FontSpec::new(&slots, 24., 0);
        let small = tail.with_size(16.);
        assert_eq!(tail.faces, short.faces);
        assert_eq!(tail.stack(), &slots);
        assert_eq!(short.stack(), &slots[..4]);
        assert_ne!(short.key_hash, tail.key_hash);
        assert_ne!(tail.key_hash, small.key_hash);
        assert_eq!(tail.key_hash, small.with_size(24.).key_hash);
        let mut moved = slots;
        moved.swap(4, 6);
        assert_ne!(tail.key_hash, FontSpec::borrowed(&moved, 24., 0).key_hash);
        assert_ne!(tail.key_hash, FontSpec::borrowed(&slots, 24., 1).key_hash);
        moved = slots;
        moved[6].feat_id = 4;
        assert_ne!(tail.key_hash, FontSpec::borrowed(&moved, 24., 0).key_hash);

        let mut words = WordMeasureCache::new();
        let text: Vec<_> = "السلام".encode_utf16().collect();
        let mut measure = |spec: &FontSpec| {
            let m = words.measure(&mut registry, spec, &text, true, true).unwrap();
            (m.advance, m.ascent, m.descent)
        };
        let missing = measure(&short);
        let covered = measure(&tail);
        assert_ne!(missing, covered);
        assert_eq!(covered, measure(&arabic));
        assert_eq!(measure(&small), measure(&arabic.with_size(16.)));
        assert_ne!(measure(&small), covered);
        assert_eq!(missing, measure(&short));
        assert_eq!(covered, measure(&tail));
    }

    #[test]
    fn staged_and_cluster_boundaries_do_not_share_a_cache_entry() {
        let mut registry = ShaperRegistry::new();
        let primary =
            load_font(&mut registry, "packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf", 24.);
        let complete = load_font(&mut registry, "packages/postext-cli/fonts/EBGaramond-400.ttf", 24.);
        let ordered = [primary.faces[0], complete.faces[0]];
        let native = FontSpec::new(&ordered, 24., 0);
        let staged = FontSpec::staged(&ordered, 24., 0);
        assert_ne!(native.key_hash, staged.key_hash);
        let mut words = WordMeasureCache::new();
        let mut width =
            |font: &FontSpec, text: &[u16]| words.measure(&mut registry, font, text, false, false).unwrap().advance;
        let marked = [65, 0x0300];
        let nominal = width(&primary, &[65]) + width(&complete, &[0x0300]);
        assert_eq!(width(&staged, &marked), nominal);
        let all = width(&complete, &marked);
        assert_ne!(nominal, all);
        assert_eq!(width(&native, &marked), all);
        assert_eq!(width(&staged, &marked), nominal);
    }

    #[test]
    fn native_pieces_charge_each_ideographic_cell_on_its_own_face() {
        let mut reg = ShaperRegistry::new();
        let latin = load_font(&mut reg, "packages/postext-cli/fonts/EBGaramond-400.ttf", 12.);
        let jp = load_font(&mut reg, "packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf", 12.);
        let stack = [latin.faces[0], jp.faces[0]];
        let native = FontSpec::new(&stack, 12., 0);
        let staged = FontSpec::staged(&stack, 12., 0);
        let mut words = WordMeasureCache::new();
        let mut width = |font: &FontSpec, text: &str, rtl: bool| {
            words.piece_advance(&mut reg, font, &text.encode_utf16().collect::<Vec<_>>(), rtl)
        };
        let s = "try\u{3000}blue";
        assert!(width(&staged, s, false).is_none());
        for (text, expected) in
            [(s, 44.916), ("try\u{3000}\u{3000}", 37.032), ("\u{3000}blue", 31.884), ("try", 13.032)]
        {
            assert!((width(&native, text, false).unwrap() - expected).abs() < 1e-8);
        }
        assert!(width(&staged, s, false).is_none());
        assert!(width(&native, s, true).is_none());
        assert!(width(&native, "try\u{3000}\u{301}", false).is_none());
        assert!(width(&native, "try\u{3000}\u{1f30f}", false).is_none());
    }

    fn base_params<'a>(
        fonts: &'a [FontSpec<'a>],
        widths: &'a [f64],
        indents: &'a [f64],
        space_w: f64,
    ) -> RichParams<'a> {
        RichParams {
            fonts,
            face_reads_script_mask: 0,
            widths,
            indents,
            uniform_from: Some(widths.len().saturating_sub(1) as u32),
            avoid_hyphen_at_lines: &[],
            hyphen_dict: None,
            hyphen_left_min: 2,
            hyphen_right_min: 2,
            hyphen_min_word_len: 5,
            should_hyphenate: false,
            greedy: false,
            ragged: false,
            base_rtl: false,
            arabic_numbers: false,
            script_context_enabled: false,
            has_measure_lang: false,
            own_pieces: false,
            fallback_script: 0,
            slash_breaks: false,
            kashida_enabled: false,
            kashida_preset: 0,
            kashida_per_word: 1,
            kashida_max_length_px: 0.0,
            letter_spacing_px: 0.0,
            word_spacing_px: 0.0,
            normal_space_width: space_w,
            space_width: space_w,
            max_stretch_ratio: 1.5,
            min_shrink_ratio: 0.8,
            runt_penalty: 0.0,
            runt_min_width: 0.0,
            runt_graded: false,
            looseness: 0,
            tracking_per_char: 0.0,
            ragged_stretch: 0.0,
            hyphenation_zone: None,
            ladder_run: 0,
            ladder_demerits: 0.0,
            last_word_demerits: 0.0,
            extra_hyphen_penalty: 0.0,
        }
    }

    #[test]
    fn justified_space_ratios_identical_vs_distinct() {
        let (r1, l1) = justified_space_ratios(20.0, 16.0, 4, 4.0);
        assert_eq!(r1, Some(1.25));
        assert_eq!(l1, None);
        let (r2, l2) = justified_space_ratios(20.0, 14.0, 4, 4.0);
        assert_eq!(r2, Some(1.25));
        assert!(l2.is_some());
        assert!((l2.unwrap() - 1.375).abs() < 1e-12);
    }

    #[test]
    fn retaining_a_character_space_charges_it_to_the_preceding_word() {
        let mut reg = ShaperRegistry::new();
        let fonts = [load_font(&mut reg, "packages/postext-cli/fonts/EBGaramond-400.ttf", 12.)];
        let mut cache = WordMeasureCache::new();
        let mut m = RichParagraphMeasurer::new();
        let text: Vec<u16> = "echo red\u{2002}blue\u{2002}ink now.".encode_utf16().collect();
        let spans = [SpanIn { start: 0, len: text.len() as u32, bold: false, italic: false, font_slot: 0 }];
        let breaks = NativeBreaks {
            points: &[],
            fixed: &[],
            stacked: &[],
            objects: &[],
            costs: &[],
            edges: None,
            isolates: &[],
            labels: &[],
            rigid: &[],
            label: None,
            separate_pieces: false,
        };
        let mut params = base_params(&fonts, &[48.], &[0.], 2.4);
        params.greedy = true;
        for retain_spaces in [true, false, true] {
            let paragraph = NativeParagraph { breaks, words: &[], retain_spaces, groups: &[] };
            let layout = NativeLayout { paragraph, boundaries: &[], inline: &[] };
            let r = m.measure_layout(&mut reg, &mut cache, &text, &spans, &params, layout).unwrap();
            let l = &r.lines[0];
            let segs = &r.segments[l.seg_start..l.seg_start + l.seg_count];
            assert_eq!(segs.iter().filter(|s| s.is_space).count(), 1);
            let last = segs.last().unwrap();
            assert_eq!(last.text_start + last.text_len, if retain_spaces { 9 } else { 8 });
            if retain_spaces {
                assert_eq!(last.text_start, 8);
                assert!(!last.is_space);
                assert!((last.width - 6.).abs() < 1e-8);
                assert!((l.space_ratio.unwrap() - 2.415).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn only_a_retained_em_space_joins_its_word_in_the_same_span() {
        let mut reg = ShaperRegistry::new();
        let fonts = [load_font(&mut reg, "packages/postext-cli/fonts/EBGaramond-400.ttf", 12.)];
        let mut cache = WordMeasureCache::new();
        let mut m = RichParagraphMeasurer::new();
        let text: Vec<u16> = "CAT\u{2003}DOG".encode_utf16().collect();
        let span = |start, len| SpanIn { start, len, bold: false, italic: false, font_slot: 0 };
        let params = base_params(&fonts, &[180.], &[0.], 2.4);
        for (fixed, split, expected) in [(true, false, 4), (true, true, 3), (false, false, 3)] {
            let breaks = NativeBreaks {
                points: &[],
                fixed: if fixed { &[3] } else { &[] },
                stacked: &[],
                objects: &[],
                costs: &[],
                edges: None,
                isolates: &[],
                labels: &[],
                rigid: &[],
                label: None,
                separate_pieces: false,
            };
            let paragraph = NativeParagraph { breaks, words: &[], retain_spaces: fixed, groups: &[] };
            let layout = NativeLayout { paragraph, boundaries: &[], inline: &[] };
            let spans = if split { vec![span(0, 3), span(3, 4)] } else { vec![span(0, 7)] };
            let result = m.measure_layout(&mut reg, &mut cache, &text, &spans, &params, layout).unwrap();
            assert_eq!(result.segments[0].text_len, expected, "fixed={fixed} split={split}");
        }
    }

    #[test]
    fn inline_words_own_edges_at_breaks_but_share_them_on_a_line() {
        let mut reg = ShaperRegistry::new();
        let fonts = [load_font(&mut reg, "packages/postext-cli/fonts/EBGaramond-400.ttf", 16.)];
        let mut cache = WordMeasureCache::new();
        let mut m = RichParagraphMeasurer::new();
        let text: Vec<u16> = "📚 a-b".encode_utf16().collect();
        let spans = [SpanIn { start: 0, len: 6, bold: false, italic: false, font_slot: 0 }];
        let breaks = NativeBreaks {
            points: &[],
            fixed: &[],
            stacked: &[],
            objects: &[],
            costs: &[],
            edges: None,
            isolates: &[],
            labels: &[],
            rigid: &[],
            label: None,
            separate_pieces: false,
        };
        let paragraph = NativeParagraph { breaks, words: &[], retain_spaces: false, groups: &[] };
        let a = InlineWord { start: 0, len: 2, width: 20., join: Some(-4.) };
        let b = InlineWord { start: 3, len: 2, width: 20., join: Some(-6.) };
        let c = InlineWord { start: 5, len: 1, width: 20., join: None };
        let mut run = |inline: &[InlineWord], width: f64, greedy: bool| {
            let widths = [width];
            let mut params = base_params(&fonts, &widths, &[0.], 4.);
            params.ragged = true;
            params.ragged_stretch = 60.;
            params.greedy = greedy;
            let layout = NativeLayout { paragraph, boundaries: &[], inline };
            let measured = m.measure_layout(&mut reg, &mut cache, &text, &spans, &params, layout)?;
            Some(
                measured
                    .lines
                    .iter()
                    .map(|line| {
                        assert!(!line.hyphenated && !line.hard_hyphen);
                        assert_eq!(line.seg_count, 1);
                        let seg = measured.segments[line.seg_start];
                        assert!(!seg.is_space && !seg.text_in_out);
                        assert_eq!(seg.width, line.content_width);
                        (seg.text_start, seg.text_len, seg.width)
                    })
                    .collect::<Vec<_>>(),
            )
        };
        for greedy in [false, true] {
            assert_eq!(run(&[a, b, c], 53., greedy), Some(vec![(0, 6, 50.)]));
            assert_eq!(run(&[a, b, c], 35., greedy), Some(vec![(0, 2, 20.), (3, 3, 34.)]));
            assert_eq!(run(&[a, b, c], 25., greedy), Some(vec![(0, 2, 20.), (3, 2, 20.), (5, 1, 20.)]));
        }
        for invalid in [
            InlineWord { len: 0, ..a },
            InlineWord { len: 1, ..a },
            InlineWord { len: 4, ..a },
            InlineWord { len: u32::MAX, ..a },
            InlineWord { width: f64::NAN, ..a },
            InlineWord { width: -1., ..a },
            InlineWord { join: Some(-25.), ..a },
            InlineWord { join: Some(f64::INFINITY), ..a },
            InlineWord { join: None, ..a },
        ] {
            assert!(run(&[invalid, b, c], 55., true).is_none());
        }
        assert!(run(&[a, c, b], 55., true).is_none());
        assert!(run(&[a, b], 55., true).is_none());
        assert_eq!(run(&[a, b, c], 55., true), Some(vec![(0, 6, 50.)]));
    }

    #[test]
    fn inline_direction_and_justification_are_local_to_the_box() {
        let mut reg = ShaperRegistry::new();
        let fonts = [load_font(&mut reg, "packages/postext-cli/fonts/EBGaramond-400.ttf", 16.)];
        let mut cache = WordMeasureCache::new();
        let mut m = RichParagraphMeasurer::new();
        let text: Vec<u16> = "A x(שלום) b long".encode_utf16().collect();
        let spans = [(0, 2), (2, 9), (11, 5)].map(|(start, len)| SpanIn {
            start,
            len,
            bold: false,
            italic: false,
            font_slot: 0,
        });
        let breaks = NativeBreaks {
            points: &[],
            fixed: &[],
            stacked: &[],
            objects: &[],
            costs: &[],
            edges: None,
            isolates: &[],
            labels: &[],
            rigid: &[],
            label: None,
            separate_pieces: false,
        };
        let words = [
            WordAdvance { start: 0, len: 1, width: 10., graphemes: 1 },
            WordAdvance { start: 12, len: 4, width: 44., graphemes: 4 },
        ];
        let paragraph = NativeParagraph { breaks, words: &words, retain_spaces: false, groups: &[] };
        let inline = [
            InlineWord { start: 2, len: 7, width: 20., join: Some(-4.) },
            InlineWord { start: 10, len: 1, width: 12., join: None },
        ];
        let mut params = base_params(&fonts, &[45.], &[0.], 4.);
        params.greedy = true;
        params.ragged = false;
        params.normal_space_width = 4.;
        let layout = NativeLayout { paragraph, boundaries: &[], inline: &inline };
        let p = m.measure_layout(&mut reg, &mut cache, &text, &spans, &params, layout).unwrap();
        assert_eq!(p.lines.len(), 2);
        let line = &p.lines[0];
        assert_eq!(line.seg_count, 3);
        assert_eq!(line.space_ratio, Some((45. - 10. - 28.) / 4.));
        let code = p.segments[2];
        assert_eq!((code.text_start, code.text_len, code.width), (2, 9, 28.));
    }

    #[test]
    fn only_a_listed_boundary_separates_adjacent_boxes_without_a_hyphen() {
        let mut reg = ShaperRegistry::new();
        let fonts = [load_font(&mut reg, "packages/postext-cli/fonts/EBGaramond-400.ttf", 24.)];
        let mut cache = WordMeasureCache::new();
        let mut m = RichParagraphMeasurer::new();
        let text: Vec<u16> = "ABC".encode_utf16().collect();
        let spans = [0, 1, 2].map(|start| SpanIn { start, len: 1, bold: false, italic: false, font_slot: 0 });
        let mut params = base_params(&fonts, &[40.], &[0.], 4.);
        params.ragged = true;
        params.ragged_stretch = 60.;
        let breaks = NativeBreaks {
            points: &[],
            fixed: &[],
            stacked: &[],
            objects: &[],
            costs: &[],
            edges: None,
            isolates: &[],
            labels: &[],
            rigid: &[],
            label: None,
            separate_pieces: false,
        };
        let words = [0, 1, 2].map(|start| WordAdvance { start, len: 1, width: 20., graphemes: 1 });
        let native = NativeParagraph { breaks, words: &words, retain_spaces: false, groups: &[] };
        for greedy in [false, true] {
            params.greedy = greedy;
            let mut measure = |at: &[u32]| {
                m.measure_at_boundaries(&mut reg, &mut cache, &text, &spans, &params, native, at).map(|p| {
                    assert_eq!(p.segments.len(), 3);
                    p.lines
                        .iter()
                        .map(|l| {
                            assert!(!l.hyphenated && !l.hard_hyphen);
                            l.seg_count
                        })
                        .collect::<Vec<_>>()
                })
            };
            assert_eq!(measure(&[1]), Some(vec![1, 2]));
            assert_eq!(measure(&[2]), Some(vec![2, 1]));
            assert_eq!(measure(&[]), None);
        }
    }

    #[test]
    fn native_words_are_whole_scalar_runs_with_trusted_metrics_only_for_this_call() {
        let mut reg = ShaperRegistry::new();
        let fonts = [load_font(&mut reg, "packages/postext-cli/fonts/EBGaramond-400.ttf", 16.)];
        let mut cache = WordMeasureCache::new();
        let mut m = RichParagraphMeasurer::new();
        let text: Vec<u16> = "📚 a📚".encode_utf16().collect();
        let spans = [SpanIn { start: 0, len: text.len() as u32, bold: false, italic: false, font_slot: 0 }];
        let params = base_params(&fonts, &[300.], &[0.], 4.);
        let breaks = NativeBreaks {
            points: &[],
            fixed: &[],
            stacked: &[],
            objects: &[],
            costs: &[],
            edges: None,
            isolates: &[],
            labels: &[],
            rigid: &[],
            label: None,
            separate_pieces: false,
        };
        let a = WordAdvance { start: 0, len: 2, width: 18., graphemes: 1 };
        let b = WordAdvance { start: 3, len: 3, width: 29., graphemes: 2 };
        assert_eq!(m.measure(&mut reg, &mut cache, &text, &spans, &params), 0);
        let mut run = |text: &[u16], words: &[WordAdvance], breaks: NativeBreaks<'_>| {
            let native = NativeParagraph { breaks, words, retain_spaces: false, groups: &[] };
            m.measure_prepared(&mut reg, &mut cache, text, &spans, &params, native).map(|r| {
                r.segments
                    .iter()
                    .filter(|s| !s.is_space)
                    .map(|s| (s.text_start, s.text_len, s.width))
                    .collect::<Vec<_>>()
            })
        };
        let valid = Some(vec![(0, 2, 18.), (3, 3, 29.)]);
        assert_eq!(run(&text, &[a, b], breaks), valid);
        for bad in [
            WordAdvance { start: 1, ..a },
            WordAdvance { len: 1, ..a },
            WordAdvance { len: 3, ..a },
            WordAdvance { width: f64::NAN, ..a },
            WordAdvance { width: -1., ..a },
            WordAdvance { graphemes: 0, ..a },
            WordAdvance { graphemes: 2, ..a },
        ] {
            assert!(run(&text, &[bad, b], breaks).is_none());
        }
        let mut unpaired = text.clone();
        unpaired[4] = 0x0062;
        assert!(run(&unpaired, &[a, b], breaks).is_none());
        assert!(run(&text, &[b, a], breaks).is_none());
        assert!(run(&text, &[a, a, b], breaks).is_none());
        assert!(run(&text, &[a, b], NativeBreaks { points: &[Opportunity { at: 4, bare: true }], ..breaks }).is_none());
        assert_eq!(run(&text, &[a, b], breaks), valid);
        // The host entry point must still decline, even with a warm cache.
        assert_eq!(m.measure(&mut reg, &mut cache, &text, &spans, &params), 0);
    }

    #[test]
    fn latin_single_line_and_hyphenated_multiline() {
        let mut reg = ShaperRegistry::new();
        let font = load_font(&mut reg, "packages/postext-cli/fonts/EBGaramond-400.ttf", 16.0);
        let mut cache = WordMeasureCache::new();
        let mut rp = RichParagraphMeasurer::new();
        let sp_w = cache.measure(&mut reg, &font, &[0x20], false, false).unwrap().advance;

        // Single-line fast path
        let short: Vec<u16> = "Hello world".encode_utf16().collect();
        let spans = [SpanIn { start: 0, len: short.len() as u32, bold: false, italic: false, font_slot: 0 }];
        let fonts = [font];
        let widths = [300.0];
        let indents = [0.0];
        let params = base_params(&fonts, &widths, &indents, sp_w);
        assert_eq!(rp.measure(&mut reg, &mut cache, &short, &spans, &params), 1);
        assert_eq!(rp.out_breaks.len(), 1);

        // Multi-line justified with TeX/Liang hyphenation
        let dict = HyphenDict::from_patterns("hy1phen1a1tion\npa1ra1graph\n");
        let long: Vec<u16> =
            "A paragraph with hyphenation and several words to wrap cleanly across lines.".encode_utf16().collect();
        let long_spans = [SpanIn { start: 0, len: long.len() as u32, bold: false, italic: false, font_slot: 0 }];
        let narrow = [130.0];
        let mut p2 = base_params(&fonts, &narrow, &indents, sp_w);
        p2.should_hyphenate = true;
        p2.hyphen_dict = Some(&dict);
        let n_lines = rp.measure(&mut reg, &mut cache, &long, &long_spans, &p2);
        assert!(n_lines >= 3, "expected >=3 lines, got {n_lines}");
        // Last line must be flagged is_last_line
        let last_flags = rp.out_lines_u32[(n_lines as usize - 1) * 6 + 4];
        assert_ne!(last_flags & LINE_FLAG_IS_LAST, 0);
    }

    #[test]
    fn justification_of_a_broken_line_is_transactional_and_reuses_the_paragraph_worker() {
        use kashida::{LineOptions, LinePiece};
        let mut reg = ShaperRegistry::new();
        let fonts = [load_font(
            &mut reg,
            "packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf",
            25.,
        )];
        let mut words = WordMeasureCache::new();
        let mut worker = RichParagraphMeasurer::new();
        let text = "تنبع الأنهار".encode_utf16().collect::<Vec<_>>();
        let mut advance = |a, b| words.measure(&mut reg, &fonts[0], &text[a..b], true, false).unwrap().advance;
        let (a, space, b) = (advance(0, 4), advance(4, 5), advance(5, text.len()));
        let mut justify = |slot, end, extra: f64| {
            let pieces = [
                LinePiece { units: 0..4, font: 0, width: a, space: false, hyphen: false },
                LinePiece { units: 4..5, font: 0, width: space, space: true, hyphen: false },
                LinePiece { units: 5..end, font: slot, width: b, space: false, hyphen: false },
            ];
            let options = LineOptions {
                fonts: &fonts,
                has_language: true,
                measure: a + space + b + extra,
                space,
                preset: 0,
                per_word: 1,
                max_length: 15.,
            };
            worker
                .justify_line(&mut reg, &mut words, &text, pieces, options)
                .map(|r| r.pieces().map(|(width, positions)| (width, positions.to_vec())).collect::<Vec<_>>())
        };
        let good = justify(0, text.len(), 14.).unwrap();
        assert_eq!(good.len(), 3);
        assert!(good.iter().any(|r| !r.1.is_empty()));
        assert!(justify(0, text.len() + 1, 14.).is_none());
        assert!(justify(1, text.len(), 14.).is_none());
        assert!(justify(0, text.len(), f64::INFINITY).is_none());
        assert_eq!(justify(0, text.len(), 0.).unwrap(), [(a, vec![]), (space, vec![]), (b, vec![])]);
        assert_eq!(justify(0, text.len(), 14.).unwrap(), good);
    }

    #[test]
    fn arabic_rtl_kashida_and_greedy() {
        let mut reg = ShaperRegistry::new();
        let font = load_font(&mut reg, "packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf", 18.0);
        let mut cache = WordMeasureCache::new();
        let mut rp = RichParagraphMeasurer::new();
        let sp_w = cache.measure(&mut reg, &font, &[0x20], false, false).unwrap().advance;

        let text: Vec<u16> = "بسم الله الرحمن الرحيم الحمد لله رب العالمين".encode_utf16().collect();
        let spans = [SpanIn { start: 0, len: text.len() as u32, bold: false, italic: false, font_slot: 0 }];
        let fonts = [font];
        let widths = [180.0];
        let indents = [0.0];
        let mut params = base_params(&fonts, &widths, &indents, sp_w);
        params.base_rtl = true;
        params.script_context_enabled = true;
        params.kashida_enabled = true;
        params.kashida_max_length_px = 18.0;

        let n_kp = rp.measure(&mut reg, &mut cache, &text, &spans, &params);
        assert!(n_kp >= 2, "expected >=2 RTL lines, got {n_kp}");
        // Uniform RTL lines set reversed_order flag when seg_count > 1.
        let l0_flags = rp.out_lines_u32[4];
        assert_ne!(l0_flags & LINE_FLAG_REVERSED_ORDER, 0);

        // Greedy path on same RTL paragraph.
        params.greedy = true;
        let n_greedy = rp.measure(&mut reg, &mut cache, &text, &spans, &params);
        assert!(n_greedy >= 2, "expected >=2 greedy RTL lines, got {n_greedy}");
        assert!(rp.out_breaks.is_empty());
    }
}
