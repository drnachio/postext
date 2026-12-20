//! Per-environment `NativeEngine` state backing all WASM-compatible ABI exports
//! and Rayon parallel entrypoints (#2409).

use postext_bidi::{Isolate, WorkBuf as BidiWorkBuf};
use postext_colorlut::AxisTable;
use postext_hyphen::HyphenDict;
use postext_kashida::{KashidaPoint, WorkBuf as KashidaWorkBuf};
use postext_layout::FlowRunOutput;
use postext_linebreak::{Breaker, Items, Options as LbOptions};
use postext_measure::{
    AmLineIn, AmSegIn, ArabicMarksBatch, CjkComposer, CjkDashMetrics, CjkSpanIn, FontSpec, GlyphFallbackScanner,
    RichParagraphMeasurer, SpanIn, WordMeasureCache,
};
use postext_parse::{ChapterArena, ChapterParser, arena::META_LEN, code::TokenBuffer};
use postext_shaping::{OutlineOutput, PaintOutput, ShaperRegistry};
use postext_wordseg::{WordSegDict, WorkBuf as WordSegWorkBuf};

use crate::heap::{BackingStore, INITIAL_HEAP_BYTES, LinearHeap, LinearSlot};
use crate::parallel::FontStore;

pub const RP_PARAMS_U32_LEN: usize = 14;
pub const RP_PARAMS_F64_LEN: usize = 15;
pub const RP_STAGE_INFO_LEN: usize = 9;
pub const RP_OUT_INFO_LEN: usize = 10;
pub const CJK_PARAMS_U32_LEN: usize = 8;
pub const CJK_PARAMS_F64_LEN: usize = 8;
pub const CJK_STAGE_INFO_LEN: usize = 9;
pub const CJK_OUT_INFO_LEN: usize = 5;

pub struct LbCtx {
    pub breaker: Breaker,
    pub items: Items,
    pub options: LbOptions,
    pub staged_items: LinearSlot,
    pub staged_widths: LinearSlot,
    pub staged_avoid: LinearSlot,
    pub staged_fixed: LinearSlot,
    pub staged_edges: LinearSlot,
    pub breaks: LinearSlot,
}

impl LbCtx {
    pub fn new() -> Self {
        Self {
            breaker: Breaker::new(),
            items: Items::default(),
            options: LbOptions::default(),
            staged_items: LinearSlot::empty(),
            staged_widths: LinearSlot::empty(),
            staged_avoid: LinearSlot::empty(),
            staged_fixed: LinearSlot::empty(),
            staged_edges: LinearSlot::empty(),
            breaks: LinearSlot::empty(),
        }
    }
}

impl Default for LbCtx {
    fn default() -> Self {
        Self::new()
    }
}

pub struct BidiState {
    pub text: LinearSlot,
    pub isolates_raw: LinearSlot,
    pub isolates: Vec<Isolate>,
    pub classes: LinearSlot,
    pub levels: LinearSlot,
    pub line_out: LinearSlot,
    pub order_out: LinearSlot,
    pub classes_vec: Vec<u8>,
    pub levels_vec: Vec<u8>,
    pub line_vec: Vec<u8>,
    pub order_vec: Vec<u32>,
    pub work: BidiWorkBuf,
}

pub struct ColorLutState {
    pub lut: LinearSlot,
    pub lut_size: usize,
    pub lut_channels: usize,
    pub table: Option<AxisTable>,
    pub rgba: LinearSlot,
    pub out: LinearSlot,
    pub alpha: LinearSlot,
}

pub struct CompressState {
    pub input: LinearSlot,
    pub output: LinearSlot,
    pub last_err: u32,
}

pub struct HyphenState {
    pub dicts: Vec<Option<HyphenDict>>,
    pub raw: LinearSlot,
    pub word: LinearSlot,
    pub points: Vec<u8>,
    pub breaks_vec: Vec<u16>,
    pub breaks: LinearSlot,
}

pub struct KashidaState {
    pub text: LinearSlot,
    pub points: Vec<KashidaPoint>,
    pub out_raw: LinearSlot,
    pub out_vec: Vec<u32>,
    pub work: KashidaWorkBuf,
}

pub struct Woff2State {
    pub input: LinearSlot,
    pub output: LinearSlot,
}

pub struct WordSegState {
    pub dicts: Vec<Option<WordSegDict>>,
    pub alpha: LinearSlot,
    pub words: LinearSlot,
    pub text: LinearSlot,
    pub work: WordSegWorkBuf,
    pub breaks_vec: Vec<u32>,
    pub breaks: LinearSlot,
}

pub struct ShapingState {
    pub reg: ShaperRegistry,
    pub store: FontStore,
    pub bytes_in: LinearSlot,
    pub text_u16: LinearSlot,
    pub classes: LinearSlot,
    pub tags_u32: LinearSlot,
    pub vals_u32: LinearSlot,
    pub vals_f32: LinearSlot,
    pub ranges_u32: LinearSlot,
    pub cps_u32: LinearSlot,
    pub cmap_out: LinearSlot,
    pub cmap_vec: Vec<u8>,
    pub shape_out: LinearSlot,
    pub shape_vec: Vec<i32>,
    pub batch_out: LinearSlot,
    pub batch_vec: Vec<i32>,
    pub measure_out_off: u32,
    pub extents_out_off: u32,
    pub axes_tags: LinearSlot,
    pub axes_vals: LinearSlot,
    pub outline: OutlineOutput,
    pub outline_cmds: LinearSlot,
    pub outline_coords: LinearSlot,
    pub paint: PaintOutput,
    pub paint_ops: LinearSlot,
    pub paint_floats: LinearSlot,
    pub paint_stops: LinearSlot,
    pub paint_path_cmds: LinearSlot,
    pub paint_path_coords: LinearSlot,
    pub paint_blobs: LinearSlot,
}

pub struct MeasureState {
    pub gf: GlyphFallbackScanner,
    pub gf_missing: LinearSlot,
    pub word_cache: WordMeasureCache,
    pub am_batch: ArabicMarksBatch,
    pub rp: RichParagraphMeasurer,
    pub cjk: CjkComposer,
    pub u16_in: LinearSlot,
    pub u32_in: LinearSlot,
    pub f64_in: LinearSlot,
    pub fonts_u32: LinearSlot,
    pub fonts_f64: LinearSlot,
    pub fonts_parsed: Vec<FontSpec<'static>>,
    pub rp_fonts_parsed: Vec<FontSpec<'static>>,
    pub cjk_fonts_parsed: Vec<FontSpec<'static>>,
    pub am_lines_u32: LinearSlot,
    pub am_lines_f64: LinearSlot,
    pub am_segs_u32: LinearSlot,
    pub am_segs_f64: LinearSlot,
    pub am_lines_parsed: Vec<AmLineIn>,
    pub am_segs_parsed: Vec<AmSegIn>,
    pub am_mark_ink: LinearSlot,
    pub am_cand_u32: LinearSlot,
    pub am_cand_f64: LinearSlot,
    pub am_cand_u32_vec: Vec<u32>,
    pub am_cand_f64_vec: Vec<f64>,
    pub rp_spans_u32: LinearSlot,
    pub rp_spans_parsed: Vec<SpanIn>,
    pub rp_widths: LinearSlot,
    pub rp_indents: LinearSlot,
    pub rp_avoid: LinearSlot,
    pub rp_params_u32_off: u32,
    pub rp_params_f64_off: u32,
    pub rp_stage_info_off: u32,
    pub rp_out_info_off: u32,
    pub rp_out_lines_u32: LinearSlot,
    pub rp_out_lines_f64: LinearSlot,
    pub rp_out_segs_u32: LinearSlot,
    pub rp_out_segs_f64: LinearSlot,
    pub rp_out_text: LinearSlot,
    pub rp_out_kashida: LinearSlot,
    pub rp_out_order: LinearSlot,
    pub rp_out_breaks: LinearSlot,
    pub cjk_spans_u32: LinearSlot,
    pub cjk_spans_parsed: Vec<CjkSpanIn>,
    pub cjk_measures: LinearSlot,
    pub cjk_indents: LinearSlot,
    pub cjk_dash_f64: LinearSlot,
    pub cjk_dash_parsed: Vec<CjkDashMetrics>,
    pub cjk_params_u32_off: u32,
    pub cjk_params_f64_off: u32,
    pub cjk_stage_info_off: u32,
    pub cjk_out_info_off: u32,
    pub cjk_out_lines_u32: LinearSlot,
    pub cjk_out_lines_f64: LinearSlot,
    pub cjk_out_segs_u32: LinearSlot,
    pub cjk_out_segs_f64: LinearSlot,
    pub cjk_out_text: LinearSlot,
}

pub struct ParseState {
    pub utf8_in: LinearSlot,
    pub parser: ChapterParser,
    pub tokens: TokenBuffer,
    pub token_words: LinearSlot,
    pub arena: ChapterArena,
    pub blocks: LinearSlot,
    pub spans: LinearSlot,
    pub attrs: LinearSlot,
    pub smap: LinearSlot,
    pub issues: LinearSlot,
    pub strings: LinearSlot,
    pub meta_off: u32,
}

pub struct LayoutState {
    pub flow_blocks_u32: LinearSlot,
    pub flow_blocks_f64: LinearSlot,
    pub flow_out: FlowRunOutput,
    pub flow_slices_u32: LinearSlot,
    pub flow_slices_f64: LinearSlot,
    pub flow_cursor_u32_off: u32,
    pub flow_cursor_f64_off: u32,
    pub balance_f64: LinearSlot,
    pub orient_seg_counts: LinearSlot,
    pub orient_in_offsets: LinearSlot,
    pub orient_in_lens: LinearSlot,
    pub orient_in_data: LinearSlot,
    pub orient_out_status: LinearSlot,
    pub orient_out_offsets: LinearSlot,
    pub orient_out_lens: LinearSlot,
    pub orient_out_data: LinearSlot,
    pub orient_status_vec: Vec<u32>,
    pub orient_offsets_vec: Vec<u32>,
    pub orient_lens_vec: Vec<u32>,
    pub orient_data_vec: Vec<u32>,
    pub vdt_bytes_in: LinearSlot,
    pub vdt_bytes_out: LinearSlot,
    pub vdt_bytes_out_vec: Vec<u8>,
    pub vdt_i32_in: LinearSlot,
    pub vdt_i32_out: LinearSlot,
    pub vdt_i32_out_vec: Vec<i32>,
    pub vdt_last_hash: u64,
}

/// Complete per-JS-environment native engine instance.
pub struct NativeEngine {
    pub heap: LinearHeap,
    #[cfg(feature = "session")]
    pub(crate) sessions: crate::sessions::Channels,
    pub lb: Vec<Option<LbCtx>>,
    pub bidi: BidiState,
    pub colorlut: ColorLutState,
    pub compress: CompressState,
    pub hyphen: HyphenState,
    pub kashida: KashidaState,
    pub woff2: Woff2State,
    pub wordseg: WordSegState,
    pub shaping: ShapingState,
    pub measure: MeasureState,
    pub parse: ParseState,
    pub layout: LayoutState,
}

impl NativeEngine {
    pub fn new(store: Box<dyn BackingStore>) -> Self {
        let mut heap = LinearHeap::new(store);
        let measure_out_off = heap.alloc_fixed(5 * 8);
        let extents_out_off = heap.alloc_fixed(4 * 4);
        let rp_params_u32_off = heap.alloc_fixed(RP_PARAMS_U32_LEN * 4);
        let rp_params_f64_off = heap.alloc_fixed(RP_PARAMS_F64_LEN * 8);
        let rp_stage_info_off = heap.alloc_fixed(RP_STAGE_INFO_LEN * 4);
        let rp_out_info_off = heap.alloc_fixed(RP_OUT_INFO_LEN * 4);
        let cjk_params_u32_off = heap.alloc_fixed(CJK_PARAMS_U32_LEN * 4);
        let cjk_params_f64_off = heap.alloc_fixed(CJK_PARAMS_F64_LEN * 8);
        let cjk_stage_info_off = heap.alloc_fixed(CJK_STAGE_INFO_LEN * 4);
        let cjk_out_info_off = heap.alloc_fixed(CJK_OUT_INFO_LEN * 4);
        let prs_meta_off = heap.alloc_fixed(META_LEN * 4);
        let flow_cursor_u32_off = heap.alloc_fixed(5 * 4);
        let flow_cursor_f64_off = heap.alloc_fixed(2 * 8);

        Self {
            heap,
            #[cfg(feature = "session")]
            sessions: Default::default(),
            lb: Vec::new(),
            bidi: BidiState {
                text: LinearSlot::empty(),
                isolates_raw: LinearSlot::empty(),
                isolates: Vec::new(),
                classes: LinearSlot::empty(),
                levels: LinearSlot::empty(),
                line_out: LinearSlot::empty(),
                order_out: LinearSlot::empty(),
                classes_vec: Vec::new(),
                levels_vec: Vec::new(),
                line_vec: Vec::new(),
                order_vec: Vec::new(),
                work: BidiWorkBuf::new(),
            },
            colorlut: ColorLutState {
                lut: LinearSlot::empty(),
                lut_size: 0,
                lut_channels: 0,
                table: None,
                rgba: LinearSlot::empty(),
                out: LinearSlot::empty(),
                alpha: LinearSlot::empty(),
            },
            compress: CompressState { input: LinearSlot::empty(), output: LinearSlot::empty(), last_err: 0 },
            hyphen: HyphenState {
                dicts: Vec::new(),
                raw: LinearSlot::empty(),
                word: LinearSlot::empty(),
                points: Vec::new(),
                breaks_vec: Vec::new(),
                breaks: LinearSlot::empty(),
            },
            kashida: KashidaState {
                text: LinearSlot::empty(),
                points: Vec::new(),
                out_raw: LinearSlot::empty(),
                out_vec: Vec::new(),
                work: KashidaWorkBuf::new(),
            },
            woff2: Woff2State { input: LinearSlot::empty(), output: LinearSlot::empty() },
            wordseg: WordSegState {
                dicts: Vec::new(),
                alpha: LinearSlot::empty(),
                words: LinearSlot::empty(),
                text: LinearSlot::empty(),
                work: WordSegWorkBuf::new(),
                breaks_vec: Vec::new(),
                breaks: LinearSlot::empty(),
            },
            shaping: ShapingState {
                reg: ShaperRegistry::new(),
                store: FontStore::new(),
                bytes_in: LinearSlot::empty(),
                text_u16: LinearSlot::empty(),
                classes: LinearSlot::empty(),
                tags_u32: LinearSlot::empty(),
                vals_u32: LinearSlot::empty(),
                vals_f32: LinearSlot::empty(),
                ranges_u32: LinearSlot::empty(),
                cps_u32: LinearSlot::empty(),
                cmap_out: LinearSlot::empty(),
                cmap_vec: Vec::new(),
                shape_out: LinearSlot::empty(),
                shape_vec: Vec::new(),
                batch_out: LinearSlot::empty(),
                batch_vec: Vec::new(),
                measure_out_off,
                extents_out_off,
                axes_tags: LinearSlot::empty(),
                axes_vals: LinearSlot::empty(),
                outline: OutlineOutput::default(),
                outline_cmds: LinearSlot::empty(),
                outline_coords: LinearSlot::empty(),
                paint: PaintOutput::default(),
                paint_ops: LinearSlot::empty(),
                paint_floats: LinearSlot::empty(),
                paint_stops: LinearSlot::empty(),
                paint_path_cmds: LinearSlot::empty(),
                paint_path_coords: LinearSlot::empty(),
                paint_blobs: LinearSlot::empty(),
            },
            measure: MeasureState {
                gf: GlyphFallbackScanner::new(),
                gf_missing: LinearSlot::empty(),
                word_cache: WordMeasureCache::new(),
                am_batch: ArabicMarksBatch::new(),
                rp: RichParagraphMeasurer::new(),
                cjk: CjkComposer::new(),
                u16_in: LinearSlot::empty(),
                u32_in: LinearSlot::empty(),
                f64_in: LinearSlot::empty(),
                fonts_u32: LinearSlot::empty(),
                fonts_f64: LinearSlot::empty(),
                fonts_parsed: Vec::new(),
                rp_fonts_parsed: Vec::new(),
                cjk_fonts_parsed: Vec::new(),
                am_lines_u32: LinearSlot::empty(),
                am_lines_f64: LinearSlot::empty(),
                am_segs_u32: LinearSlot::empty(),
                am_segs_f64: LinearSlot::empty(),
                am_lines_parsed: Vec::new(),
                am_segs_parsed: Vec::new(),
                am_mark_ink: LinearSlot::empty(),
                am_cand_u32: LinearSlot::empty(),
                am_cand_f64: LinearSlot::empty(),
                am_cand_u32_vec: Vec::new(),
                am_cand_f64_vec: Vec::new(),
                rp_spans_u32: LinearSlot::empty(),
                rp_spans_parsed: Vec::new(),
                rp_widths: LinearSlot::empty(),
                rp_indents: LinearSlot::empty(),
                rp_avoid: LinearSlot::empty(),
                rp_params_u32_off,
                rp_params_f64_off,
                rp_stage_info_off,
                rp_out_info_off,
                rp_out_lines_u32: LinearSlot::empty(),
                rp_out_lines_f64: LinearSlot::empty(),
                rp_out_segs_u32: LinearSlot::empty(),
                rp_out_segs_f64: LinearSlot::empty(),
                rp_out_text: LinearSlot::empty(),
                rp_out_kashida: LinearSlot::empty(),
                rp_out_order: LinearSlot::empty(),
                rp_out_breaks: LinearSlot::empty(),
                cjk_spans_u32: LinearSlot::empty(),
                cjk_spans_parsed: Vec::new(),
                cjk_measures: LinearSlot::empty(),
                cjk_indents: LinearSlot::empty(),
                cjk_dash_f64: LinearSlot::empty(),
                cjk_dash_parsed: Vec::new(),
                cjk_params_u32_off,
                cjk_params_f64_off,
                cjk_stage_info_off,
                cjk_out_info_off,
                cjk_out_lines_u32: LinearSlot::empty(),
                cjk_out_lines_f64: LinearSlot::empty(),
                cjk_out_segs_u32: LinearSlot::empty(),
                cjk_out_segs_f64: LinearSlot::empty(),
                cjk_out_text: LinearSlot::empty(),
            },
            parse: ParseState {
                utf8_in: LinearSlot::empty(),
                parser: ChapterParser::new(),
                tokens: TokenBuffer::default(),
                token_words: LinearSlot::empty(),
                arena: ChapterArena::new(),
                blocks: LinearSlot::empty(),
                spans: LinearSlot::empty(),
                attrs: LinearSlot::empty(),
                smap: LinearSlot::empty(),
                issues: LinearSlot::empty(),
                strings: LinearSlot::empty(),
                meta_off: prs_meta_off,
            },
            layout: LayoutState {
                flow_blocks_u32: LinearSlot::empty(),
                flow_blocks_f64: LinearSlot::empty(),
                flow_out: FlowRunOutput::default(),
                flow_slices_u32: LinearSlot::empty(),
                flow_slices_f64: LinearSlot::empty(),
                flow_cursor_u32_off,
                flow_cursor_f64_off,
                balance_f64: LinearSlot::empty(),
                orient_seg_counts: LinearSlot::empty(),
                orient_in_offsets: LinearSlot::empty(),
                orient_in_lens: LinearSlot::empty(),
                orient_in_data: LinearSlot::empty(),
                orient_out_status: LinearSlot::empty(),
                orient_out_offsets: LinearSlot::empty(),
                orient_out_lens: LinearSlot::empty(),
                orient_out_data: LinearSlot::empty(),
                orient_status_vec: Vec::new(),
                orient_offsets_vec: Vec::new(),
                orient_lens_vec: Vec::new(),
                orient_data_vec: Vec::new(),
                vdt_bytes_in: LinearSlot::empty(),
                vdt_bytes_out: LinearSlot::empty(),
                vdt_bytes_out_vec: Vec::new(),
                vdt_i32_in: LinearSlot::empty(),
                vdt_i32_out: LinearSlot::empty(),
                vdt_i32_out_vec: Vec::new(),
                vdt_last_hash: 0,
            },
        }
    }

    pub fn new_vec() -> Self {
        Self::new(Box::new(crate::heap::VecBacking::new(INITIAL_HEAP_BYTES)))
    }
}
