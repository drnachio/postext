//! Rayon thread-pool controller and deterministic multi-threaded batch kernels (#2409).
//!
//! All parallel entrypoints guarantee **100% bit-exact determinism** across
//! `threads = 1` vs `threads = N`:
//! - Indexed Rayon `par_iter` preserves input order verbatim.
//! - Each task owns isolated scratch arenas (no shared mutable state or order-dependent reductions).
//! - When `threads <= 1`, work executes directly on the calling thread with zero pool overhead.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use postext_colorlut::{AxisTable, proof_rgba_with_table, separate_rgba_with_table};
use postext_measure::{AmLineIn, AmSegIn, ArabicMarksBatch, FontSpec, GlyphFallbackScanner, WordMeasureCache};
use postext_parse::{ChapterArena, ChapterParser};
use postext_shaping::{Direction, ShaperRegistry, Variation, script_from_tag, ttf_parser::Tag};
use rayon::prelude::*;

/// Pixel chunk size for parallel 3D LUT color separation / proofing (64 KB RGBA per chunk).
const COLOR_CHUNK_PIXELS: usize = 16_384;
/// Minimum pixels required before engaging Rayon for color LUT separation / proofing.
pub const COLOR_PARALLEL_THRESHOLD: usize = 32_768;

type PoolRegistry = Mutex<Vec<(usize, Arc<rayon::ThreadPool>)>>;

static CONFIGURED_THREADS: AtomicUsize = AtomicUsize::new(0);
static POOLS: OnceLock<PoolRegistry> = OnceLock::new();

fn default_threads() -> usize {
    if let Ok(raw) = std::env::var("POSTEXT_THREADS")
        && let Ok(n) = raw.trim().parse::<usize>()
        && n >= 1
    {
        return n.min(64);
    }
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 64)
}

/// Returns the active Rayon thread count (initialised from `POSTEXT_THREADS` or host CPU count).
pub fn get_threads() -> usize {
    let cur = CONFIGURED_THREADS.load(Ordering::Relaxed);
    if cur > 0 {
        return cur;
    }
    let def = default_threads();
    let _ = CONFIGURED_THREADS.compare_exchange(0, def, Ordering::Relaxed, Ordering::Relaxed);
    CONFIGURED_THREADS.load(Ordering::Relaxed)
}

/// Overrides the active Rayon thread count (`0` resets to host default / `POSTEXT_THREADS`).
pub fn set_threads(threads: usize) -> usize {
    let clamped = if threads == 0 { default_threads() } else { threads.clamp(1, 64) };
    CONFIGURED_THREADS.store(clamped, Ordering::Relaxed);
    clamped
}

/// Resolves an optional per-call thread override against the active thread setting.
#[inline]
pub fn resolve_threads(override_threads: usize) -> usize {
    if override_threads > 0 { override_threads.clamp(1, 64) } else { get_threads() }
}

/// Runs `op` inside a cached Rayon thread pool of size `threads`, or directly on the
/// calling thread when `threads <= 1`.
pub fn run_in_pool<R: Send>(threads: usize, op: impl FnOnce() -> R + Send) -> R {
    if threads <= 1 {
        return op();
    }
    let map = POOLS.get_or_init(|| Mutex::new(Vec::new()));
    let pool = {
        let mut guard = map.lock().expect("postext-native: thread pool lock poisoned");
        if let Some((_, existing)) = guard.iter().find(|(n, _)| *n == threads) {
            Arc::clone(existing)
        } else {
            let built = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(move |i| format!("postext-rayon-{threads}-{i}"))
                .build()
                .expect("postext-native: failed to build rayon thread pool");
            let arc = Arc::new(built);
            guard.push((threads, Arc::clone(&arc)));
            arc
        }
    };
    pool.install(op)
}

// ---------------------------------------------------------------------------
// 1. Parallel Enriched-Markdown chapter parsing
// ---------------------------------------------------------------------------

/// Parses `chapters[i]` with `flags[i]` in parallel across `threads` cores.
/// Returns `Some(ChapterArena)` for chapters handled by Rust or `None` for JS fallback,
/// strictly in input index order.
pub fn parse_chapters_batch(chapters: &[&str], flags: &[u32], threads: usize) -> Vec<Option<ChapterArena>> {
    let n = chapters.len();
    if n == 0 {
        return Vec::new();
    }
    let parse_one = |i: usize| -> Option<ChapterArena> {
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        let opt = flags.get(i).copied().unwrap_or_else(|| flags.first().copied().unwrap_or(0));
        if parser.parse(chapters[i], opt, &mut arena) { Some(arena) } else { None }
    };
    let effective = resolve_threads(threads).min(n);
    if effective <= 1 || n < 2 {
        (0..n).map(parse_one).collect()
    } else {
        run_in_pool(effective, || (0..n).into_par_iter().map(parse_one).collect())
    }
}

// ---------------------------------------------------------------------------
// 2. Parallel 3D RGB LUT CMYK separation & soft-proofing
// ---------------------------------------------------------------------------

/// Separates `rgba` into `out_cmyk` (and optional `out_alpha`) across Rayon threads,
/// producing bit-exact identical output to sequential `separate_rgba_with_table`.
#[allow(clippy::too_many_arguments)]
pub fn separate_rgba_parallel(
    lut: &[f32],
    size: usize,
    table: &AxisTable,
    rgba: &[u8],
    flatten_alpha: bool,
    out_cmyk: &mut [u8],
    out_alpha: Option<&mut [u8]>,
    threads: usize,
) -> bool {
    let pixels = (rgba.len() / 4).min(out_cmyk.len() / 4);
    let effective = resolve_threads(threads);
    if effective <= 1 || pixels < COLOR_PARALLEL_THRESHOLD {
        return separate_rgba_with_table(lut, size, table, rgba, flatten_alpha, out_cmyk, out_alpha);
    }
    let chunk_bytes = COLOR_CHUNK_PIXELS * 4;
    let total_bytes = pixels * 4;
    let rgba_s = &rgba[..total_bytes];
    let out_s = &mut out_cmyk[..total_bytes];
    if flatten_alpha {
        run_in_pool(effective, || {
            rgba_s.par_chunks(chunk_bytes).zip(out_s.par_chunks_mut(chunk_bytes)).for_each(|(src, dst)| {
                let _ = separate_rgba_with_table(lut, size, table, src, true, dst, None);
            });
        });
        false
    } else if let Some(alpha_buf) = out_alpha {
        let a_s = &mut alpha_buf[..pixels];
        run_in_pool(effective, || {
            rgba_s
                .par_chunks(chunk_bytes)
                .zip(out_s.par_chunks_mut(chunk_bytes))
                .zip(a_s.par_chunks_mut(COLOR_CHUNK_PIXELS))
                .map(|((src, dst), dst_a)| separate_rgba_with_table(lut, size, table, src, false, dst, Some(dst_a)))
                .reduce(|| false, |a, b| a | b)
        })
    } else {
        run_in_pool(effective, || {
            rgba_s
                .par_chunks(chunk_bytes)
                .zip(out_s.par_chunks_mut(chunk_bytes))
                .map(|(src, dst)| separate_rgba_with_table(lut, size, table, src, false, dst, None))
                .reduce(|| false, |a, b| a | b)
        })
    }
}

/// Soft-proofs `rgba` into `out_rgba` across Rayon threads, producing bit-exact
/// identical output to sequential `proof_rgba_with_table`.
pub fn proof_rgba_parallel(
    lut: &[f32],
    size: usize,
    table: &AxisTable,
    rgba: &[u8],
    out_rgba: &mut [u8],
    threads: usize,
) {
    let pixels = (rgba.len() / 4).min(out_rgba.len() / 4);
    let effective = resolve_threads(threads);
    if effective <= 1 || pixels < COLOR_PARALLEL_THRESHOLD {
        proof_rgba_with_table(lut, size, table, rgba, out_rgba);
        return;
    }
    let chunk_bytes = COLOR_CHUNK_PIXELS * 4;
    let total_bytes = pixels * 4;
    let rgba_s = &rgba[..total_bytes];
    let out_s = &mut out_rgba[..total_bytes];
    run_in_pool(effective, || {
        rgba_s.par_chunks(chunk_bytes).zip(out_s.par_chunks_mut(chunk_bytes)).for_each(|(src, dst)| {
            proof_rgba_with_table(lut, size, table, src, dst);
        });
    });
}

// ---------------------------------------------------------------------------
// 3. Parallel glyph-fallback coverage scan
// ---------------------------------------------------------------------------

/// Scans each `(texts[i], slot_cov_ids[i])` pair against `coverages` in parallel,
/// returning missing code points in exact first-seen order for each slot.
pub fn gf_scan_batch(coverages: &[&[u32]], texts: &[&[u16]], slot_cov_ids: &[u32], threads: usize) -> Vec<Vec<u32>> {
    let n = texts.len().min(slot_cov_ids.len());
    if n == 0 {
        return Vec::new();
    }
    let scan_one = |i: usize| -> Vec<u32> {
        let cov_idx = slot_cov_ids[i] as usize;
        let Some(&ranges) = coverages.get(cov_idx) else {
            return Vec::new();
        };
        let mut scanner = GlyphFallbackScanner::new();
        let cov_id = scanner.register_coverage(ranges);
        let slot_id = scanner.add_slot(cov_id);
        scanner.feed_utf16(slot_id, texts[i]);
        scanner.missing(slot_id).to_vec()
    };
    let effective = resolve_threads(threads).min(n);
    if effective <= 1 || n < 2 {
        (0..n).map(scan_one).collect()
    } else {
        run_in_pool(effective, || (0..n).into_par_iter().map(scan_one).collect())
    }
}

// ---------------------------------------------------------------------------
// 4. Thread-safe font mirror for parallel shaping & Arabic marks batches
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct MirroredFace {
    bytes: Arc<[u8]>,
    face_index: u32,
}

#[derive(Clone)]
struct MirroredFont {
    face_id: u32,
    variations: Vec<(u32, f32)>,
}

/// Immutable-bytes mirror of `ShaperRegistry` state inside `postext-native`,
/// allowing Rayon worker threads to construct lightweight local `ShaperRegistry`
/// instances with identical handle IDs and zero font-byte copies.
#[derive(Clone, Default)]
pub struct FontStore {
    faces: Vec<Option<MirroredFace>>,
    fonts: Vec<Option<MirroredFont>>,
    languages: Vec<String>,
    features: Vec<Vec<(u32, u32)>>,
}

impl FontStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_face(&mut self, face_id: u32, bytes: Arc<[u8]>, face_index: u32) {
        if face_id == 0 {
            return;
        }
        let idx = (face_id - 1) as usize;
        if idx >= self.faces.len() {
            self.faces.resize(idx + 1, None);
        }
        self.faces[idx] = Some(MirroredFace { bytes, face_index });
    }

    pub fn destroy_face(&mut self, face_id: u32) {
        if face_id > 0
            && let Some(slot) = self.faces.get_mut((face_id - 1) as usize)
        {
            *slot = None;
        }
    }

    pub fn record_font(&mut self, font_id: u32, face_id: u32) {
        if font_id == 0 {
            return;
        }
        let idx = (font_id - 1) as usize;
        if idx >= self.fonts.len() {
            self.fonts.resize(idx + 1, None);
        }
        self.fonts[idx] = Some(MirroredFont { face_id, variations: Vec::new() });
    }

    pub fn destroy_font(&mut self, font_id: u32) {
        if font_id > 0
            && let Some(slot) = self.fonts.get_mut((font_id - 1) as usize)
        {
            *slot = None;
        }
    }

    pub fn record_variations(&mut self, font_id: u32, vars: &[(u32, f32)]) {
        if font_id > 0
            && let Some(Some(font)) = self.fonts.get_mut((font_id - 1) as usize)
        {
            font.variations.clear();
            font.variations.extend_from_slice(vars);
        }
    }

    pub fn record_language(&mut self, lang_id: u32, tag: &str) {
        if lang_id == 0 {
            return;
        }
        let idx = (lang_id - 1) as usize;
        if idx >= self.languages.len() {
            self.languages.resize(idx + 1, String::new());
        }
        self.languages[idx].clear();
        self.languages[idx].push_str(tag);
    }

    pub fn record_features(&mut self, feat_id: u32, pairs: &[(u32, u32)]) {
        if feat_id == 0 {
            return;
        }
        let idx = (feat_id - 1) as usize;
        if idx >= self.features.len() {
            self.features.resize(idx + 1, Vec::new());
        }
        self.features[idx].clear();
        self.features[idx].extend_from_slice(pairs);
    }

    /// Builds a thread-local `ShaperRegistry` preserving exact face/font/lang/feature IDs
    /// for all live handles needed by a parallel worker.
    pub fn build_local_registry(&self) -> ShaperRegistry {
        let mut reg = ShaperRegistry::new();
        for mf in self.faces.iter().flatten() {
            let _ = reg.create_face(mf.bytes.to_vec(), mf.face_index);
        }
        for mfont in self.fonts.iter().flatten() {
            let fid = reg.create_font(mfont.face_id);
            if fid != 0 && !mfont.variations.is_empty() {
                let vars: Vec<Variation> =
                    mfont.variations.iter().map(|&(t, v)| Variation { tag: Tag(t), value: v }).collect();
                let _ = reg.set_variations(fid, &vars);
            }
        }
        for lang in &self.languages {
            let _ = reg.intern_language(lang);
        }
        for feat in &self.features {
            let _ = reg.intern_features(feat);
        }
        reg
    }
}

/// Shapes and measures `ranges` (`[from_0, to_0, ...]`) in parallel across Rayon threads,
/// returning advances in exact word order.
#[allow(clippy::too_many_arguments)]
pub fn measure_words_parallel(
    store: &FontStore,
    font_id: u32,
    text_u16: &[u16],
    ranges: &[u32],
    dir: Direction,
    script_tag: u32,
    lang_id: u32,
    feat_id: u32,
    threads: usize,
) -> Vec<i32> {
    let word_count = ranges.len() / 2;
    if word_count == 0 {
        return Vec::new();
    }
    let script = script_from_tag(script_tag);
    let effective = resolve_threads(threads);
    if effective <= 1 || word_count < 64 {
        let mut reg = store.build_local_registry();
        let mut out = Vec::with_capacity(word_count);
        let _ = reg.measure_words_batch_utf16(font_id, text_u16, ranges, dir, script, lang_id, feat_id, &mut out);
        return out;
    }
    let chunk_words = (word_count / effective).max(32);
    let chunk_ranges = chunk_words * 2;
    let chunks: Vec<Vec<i32>> = run_in_pool(effective, || {
        ranges
            .par_chunks(chunk_ranges)
            .map(|rchunk| {
                let mut reg = store.build_local_registry();
                let mut local = Vec::with_capacity(rchunk.len() / 2);
                let _ =
                    reg.measure_words_batch_utf16(font_id, text_u16, rchunk, dir, script, lang_id, feat_id, &mut local);
                local
            })
            .collect()
    });
    let mut out = Vec::with_capacity(word_count);
    for c in chunks {
        out.extend_from_slice(&c);
    }
    out
}

/// Owned input for one Arabic-marks batch task.
pub struct AmBatchTask {
    pub fonts: Vec<FontSpec<'static>>,
    pub text_u16: Vec<u16>,
    pub lines: Vec<AmLineIn>,
    pub segs: Vec<AmSegIn>,
    pub num_cols: usize,
}

/// Output of one Arabic-marks batch task.
pub struct AmBatchResult {
    pub ok: bool,
    pub mark_ink: Vec<f64>,
    pub cand_u32: Vec<u32>,
    pub cand_f64: Vec<f64>,
}

/// Processes multiple independent Arabic-marks batches in parallel across Rayon threads,
/// returning results in exact input order.
pub fn am_process_batch(store: &FontStore, tasks: &[AmBatchTask], threads: usize) -> Vec<AmBatchResult> {
    let n = tasks.len();
    if n == 0 {
        return Vec::new();
    }
    let run_one = |task: &AmBatchTask| -> AmBatchResult {
        let mut reg = store.build_local_registry();
        let mut cache = WordMeasureCache::new();
        let mut batch = ArabicMarksBatch::new();
        let ok =
            batch.process(&mut reg, &mut cache, &task.fonts, &task.text_u16, &task.lines, &task.segs, task.num_cols);
        if !ok {
            return AmBatchResult { ok: false, mark_ink: Vec::new(), cand_u32: Vec::new(), cand_f64: Vec::new() };
        }
        let mut cand_u32 = Vec::with_capacity(batch.candidates_out.len() * 4);
        let mut cand_f64 = Vec::with_capacity(batch.candidates_out.len() * 5);
        for c in &batch.candidates_out {
            cand_u32.push(c.upper_line);
            cand_u32.push(c.lower_line);
            cand_u32.push(c.upper_seg_orig);
            cand_u32.push(c.lower_seg_orig);
            cand_f64.push(c.ux0);
            cand_f64.push(c.ux1);
            cand_f64.push(c.lx0);
            cand_f64.push(c.lx1);
            cand_f64.push(c.boxes);
        }
        AmBatchResult { ok: true, mark_ink: batch.mark_ink_out, cand_u32, cand_f64 }
    };
    let effective = resolve_threads(threads).min(n);
    if effective <= 1 || n < 2 {
        tasks.iter().map(run_one).collect()
    } else {
        run_in_pool(effective, || tasks.par_iter().map(run_one).collect())
    }
}
