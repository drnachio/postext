//! OpenType text shaping, glyph metrics, outlines, and colour glyph painting
//! over `rustybuzz` + `ttf-parser` (#2405).
//!
//! Owns a persistent registry of font faces (sharing one `Arc<[u8]>` byte buffer
//! per font file across default and variable-font instances) with cached
//! `ShapePlan`s and per-glyph ink extents, plus a reusable `UnicodeBuffer`.

pub mod paint;
mod pairs;
#[cfg(feature = "recall")]
mod recall;

use std::str::FromStr;
use std::sync::Arc;

use rustybuzz::ttf_parser::{GlyphId, Tag};
pub use rustybuzz::{
    BufferClusterLevel, BufferFlags, Direction, Feature, Language, Script, ShapePlan, UnicodeBuffer, Variation,
    ttf_parser,
};

pub use paint::{OutlineOutput, PaintOutput, outline_glyph, paint_glyph};

/// Character class flags matching `harfbuzz.ts` (`HB_CLASS_INVISIBLE`, `HB_CLASS_SPACE`).
pub const CLASS_INVISIBLE: u8 = 1;
pub const CLASS_SPACE: u8 = 2;

/// Maximum cached `ShapePlan`s per font instance before eviction.
const MAX_PLANS_PER_FONT: usize = 32;

/// Maximum Unicode scalar values supplied as pre/post shaping context
/// (matches HarfBuzz `CONTEXT_LENGTH = 5`).
const CONTEXT_LEN: usize = 5;

/// Result of [`ShaperRegistry::measure_utf16`], in font units (y up).
/// Ink fields are `f64::NAN` when ink was not requested or the run has no outline.
#[derive(Clone, Copy, Debug)]
pub struct MeasureResult {
    pub advance: f64,
    pub ink_left: f64,
    pub ink_right: f64,
    pub ink_top: f64,
    pub ink_bottom: f64,
}

/// A variation axis range from the face's `fvar` table.
#[derive(Clone, Copy, Debug)]
pub struct AxisRange {
    pub tag: u32,
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

#[derive(Clone, Copy, Default)]
struct CachedExtent {
    /// 0 = unknown, 1 = non-empty outline, 2 = empty/missing.
    state: u8,
    x_bearing: i32,
    y_bearing: i32,
    width: i32,
    height: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PlanKey {
    direction: Direction,
    script: Option<Script>,
    lang_id: u32,
    feat_id: u32,
}

struct FaceEntry {
    bytes: Arc<[u8]>,
    face_index: u32,
    upem: u32,
}

/// A validated face with an immutable set of variation coordinates.
/// Cloning a prepared face shares its bytes and OpenType layout tables.
/// Language ids, shaping plans and glyph caches stay local to each registry.
#[derive(Clone)]
pub struct PreparedFace(Arc<FaceData>);

struct FaceData {
    // Drop the dependent view before its immutable backing allocation.
    // These private fields must always be moved together.
    face: rustybuzz::Face<'static>,
    /// Glyph positions of this instance, where the ones of the file do not
    /// serve it.
    _positions: Option<Arc<[u8]>>,
    bytes: Arc<[u8]>,
    index: u32,
}

impl FaceData {
    fn new(bytes: Arc<[u8]>, index: u32, axes: &[Variation]) -> Option<Self> {
        // SAFETY: the immutable Arc allocations cannot move. FaceData takes
        // ownership of the same handles and drops the parsed view first.
        // No public method exposes the lifetime extension, the face, or
        // mutable byte access.
        let held = |b: &Arc<[u8]>| -> &'static [u8] { unsafe { core::slice::from_raw_parts(b.as_ptr(), b.len()) } };
        let mut face = rustybuzz::Face::from_slice(held(&bytes), index)?;
        let mut positions = None;
        if !axes.is_empty() {
            face.set_variations(axes);
            positions = pairs::positions(&face).map(Arc::from);
        }
        if let Some(own) = positions.as_ref().and_then(|p| pairs::with_positions(&face, held(p))) {
            face = rustybuzz::Face::from_face(own);
            face.set_variations(axes);
        }
        Some(Self { face, _positions: positions, bytes, index })
    }
}

impl PreparedFace {
    /// Prepare one collection entry. May be passed to any number of workers.
    /// The caller can drop the original byte handle immediately.
    pub fn new(bytes: Arc<[u8]>, index: u32, axes: &[Variation]) -> Option<Self> {
        Some(Self(Arc::new(FaceData::new(bytes, index, axes)?)))
    }
    /// Nominal horizontal advance in font units, before shaping, ligatures
    /// or pair adjustments. A missing character is distinct from a glyph
    /// with zero advance. Reuses this instance's parsed cmap and hmtx.
    pub fn nominal_advance(&self, character: char) -> Option<u16> {
        let face = self.view();
        let id = face.glyph_index(character)?;
        if id.0 == 0 {
            return None;
        }
        face.glyph_hor_advance(id)
    }
    fn view(&self) -> &rustybuzz::Face<'_> {
        &self.0.face
    }
}

struct FontEntry {
    data: PreparedFace,
    upem: u32,
    plans: Vec<(PlanKey, ShapePlan)>,
    extents: Vec<CachedExtent>,
    #[cfg(feature = "recall")]
    coverage: recall::Coverage,
}

impl FontEntry {
    fn new(data: PreparedFace) -> Self {
        let upem = data.view().units_per_em().max(0) as u32;
        Self {
            data,
            upem,
            plans: Vec::new(),
            extents: Vec::new(),
            #[cfg(feature = "recall")]
            coverage: recall::Coverage::default(),
        }
    }

    fn glyph_extents_cached(&mut self, gid: u16) -> Option<[i32; 4]> {
        let idx = usize::from(gid);
        if idx >= self.extents.len() {
            let new_len = (idx + 1).next_power_of_two().max(64);
            self.extents.resize(new_len, CachedExtent::default());
        }
        let slot = &mut self.extents[idx];
        if slot.state == 0 {
            if let Some(ext) = compute_glyph_extents(self.data.view(), GlyphId(gid)) {
                if ext[2] == 0 && ext[3] == 0 {
                    slot.state = 2;
                } else {
                    slot.state = 1;
                    slot.x_bearing = ext[0];
                    slot.y_bearing = ext[1];
                    slot.width = ext[2];
                    slot.height = ext[3];
                }
            } else {
                slot.state = 2;
            }
        }
        if slot.state == 1 { Some([slot.x_bearing, slot.y_bearing, slot.width, slot.height]) } else { None }
    }
}

/// Computes `hb_glyph_extents_t`-compatible bounds `[x_bearing, y_bearing, width, height]`
/// in font units (where `height = y_min - y_max` is negative for upward glyphs).
pub fn compute_glyph_extents(face: &rustybuzz::Face<'_>, gid: GlyphId) -> Option<[i32; 4]> {
    let ttfp: &ttf_parser::Face<'_> = face;
    // Fast path matching HarfBuzz `hb_ot_get_glyph_extents` for static TrueType
    // `glyf` tables, falling back to full outline bounding box for variable
    // fonts (`gvar`/`CFF2`), `CFF`, or glyphs without a stored header bbox.
    let bbox = if !ttfp.is_variable() {
        ttfp.tables().glyf.and_then(|g| g.bbox(gid)).or_else(|| ttfp.glyph_bounding_box(gid))
    } else {
        ttfp.glyph_bounding_box(gid)
    };
    if let Some(r) = bbox {
        return Some([
            i32::from(r.x_min),
            i32::from(r.y_max),
            i32::from(r.x_max) - i32::from(r.x_min),
            i32::from(r.y_min) - i32::from(r.y_max),
        ]);
    }
    // Check COLR clip box or PNG bitmap strike for colour fonts.
    if let Some(colr) = ttfp.tables().colr
        && let Some(cb) = colr.clip_box(gid, ttfp.variation_coordinates())
    {
        return Some([
            cb.x_min.round() as i32,
            cb.y_max.round() as i32,
            (cb.x_max - cb.x_min).round() as i32,
            (cb.y_min - cb.y_max).round() as i32,
        ]);
    }
    if let Some(img) = ttfp.glyph_raster_image(gid, u16::MAX)
        && img.format == ttf_parser::RasterImageFormat::PNG
        && img.pixels_per_em > 0
    {
        let scale = f32::from(ttfp.units_per_em()) / f32::from(img.pixels_per_em);
        return Some([
            (f32::from(img.x) * scale).round() as i32,
            ((f32::from(img.y) + f32::from(img.height)) * scale).round() as i32,
            (f32::from(img.width) * scale).round() as i32,
            (-f32::from(img.height) * scale).round() as i32,
        ]);
    }
    None
}

/// Persistent face/font/language/feature registry for WASM and native callers.
#[derive(Default)]
pub struct ShaperRegistry {
    faces: Vec<Option<FaceEntry>>,
    free_faces: Vec<u32>,
    fonts: Vec<Option<FontEntry>>,
    free_fonts: Vec<u32>,
    languages: Vec<Language>,
    lang_tags: Vec<String>,
    feature_sets: Vec<Vec<Feature>>,
    buf: Option<UnicodeBuffer>,
    #[cfg(feature = "recall")]
    recall: recall::Recall,
}

impl ShaperRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a font face from owned bytes. Returns `face_id` (`>= 1`) or `0`
    /// if the bytes do not parse as a valid font at `face_index`.
    pub fn create_face(&mut self, bytes: Vec<u8>, face_index: u32) -> u32 {
        self.create_face_shared(Arc::from(bytes), face_index)
    }

    /// Register immutable decoded data shared with snapshots and other workers.
    /// No borrowed face can outlive the owning handle.
    pub fn create_face_shared(&mut self, bytes: Arc<[u8]>, face_index: u32) -> u32 {
        let upem = match ttf_parser::Face::parse(&bytes, face_index) {
            Ok(f) => u32::from(f.units_per_em()),
            Err(_) => return 0,
        };
        let entry = FaceEntry { bytes, face_index, upem };
        if let Some(id) = self.free_faces.pop() {
            self.faces[(id - 1) as usize] = Some(entry);
            id
        } else {
            self.faces.push(Some(entry));
            self.faces.len() as u32
        }
    }

    pub fn destroy_face(&mut self, face_id: u32) {
        if let Some(slot) = face_id.checked_sub(1).and_then(|i| self.faces.get_mut(i as usize))
            && slot.take().is_some()
        {
            self.free_faces.push(face_id);
        }
    }

    pub fn face_upem(&self, face_id: u32) -> u32 {
        face_id.checked_sub(1).and_then(|i| self.faces.get(i as usize)).and_then(|s| s.as_ref()).map_or(0, |f| f.upem)
    }

    /// Creates a font handle sharing `face_id`'s underlying byte buffer with zero
    /// byte duplication. Returns `font_id` (`>= 1`) or `0` on failure.
    pub fn create_font(&mut self, face_id: u32) -> u32 {
        let (bytes, face_index) =
            match face_id.checked_sub(1).and_then(|i| self.faces.get(i as usize)).and_then(|s| s.as_ref()) {
                Some(f) => (Arc::clone(&f.bytes), f.face_index),
                None => return 0,
            };
        let Some(data) = PreparedFace::new(bytes, face_index, &[]) else {
            return 0;
        };
        self.create_prepared_font(data)
    }

    /// Create an independent handle reusing a prepared face. Changing
    /// its axes later leaves all other handles and registries intact.
    pub fn create_prepared_font(&mut self, face: PreparedFace) -> u32 {
        let entry = FontEntry::new(face);
        if let Some(id) = self.free_fonts.pop() {
            self.fonts[(id - 1) as usize] = Some(entry);
            id
        } else {
            self.fonts.push(Some(entry));
            self.fonts.len() as u32
        }
    }

    pub fn destroy_font(&mut self, font_id: u32) {
        if let Some(slot) = font_id.checked_sub(1).and_then(|i| self.fonts.get_mut(i as usize))
            && slot.take().is_some()
        {
            self.free_fonts.push(font_id);
            #[cfg(feature = "recall")]
            self.recall.clear();
        }
    }

    pub fn font_upem(&self, font_id: u32) -> u32 {
        self.font(font_id).map_or(0, |f| f.upem)
    }

    /// Applies variation axis coordinates to `font_id` and invalidates its
    /// cached shape plans and glyph extents.
    pub fn set_variations(&mut self, font_id: u32, variations: &[Variation]) -> bool {
        #[cfg(feature = "recall")]
        self.recall.clear();
        let Some(font) = self.font_mut(font_id) else {
            return false;
        };
        let old = &font.data.0;
        let Some(next) = FaceData::new(old.bytes.clone(), old.index, variations) else {
            return false;
        };
        font.data = PreparedFace(Arc::new(next));
        font.plans.clear();
        font.extents.clear();
        true
    }

    /// Intern a BCP 47 tag. Case and underscore-separated locale spellings
    /// share a key. An absent language uses the font default (id zero).
    pub fn intern_language(&mut self, tag: &str) -> u32 {
        let tag = tag.trim();
        if tag.is_empty() {
            return 0;
        }
        let normalized;
        let tag = if tag.contains('_') {
            normalized = tag.replace('_', "-");
            normalized.as_str()
        } else {
            tag
        };
        // Most lookups repeat a previous paragraph's language.
        if let Some(pos) = self.lang_tags.iter().position(|t| t.eq_ignore_ascii_case(tag)) {
            return (pos + 1) as u32;
        }
        let lower = tag.to_ascii_lowercase();
        let Ok(lang) = Language::from_str(&lower) else {
            return 0;
        };
        self.languages.push(lang);
        self.lang_tags.push(lower);
        self.languages.len() as u32
    }

    /// Interns a list of global `(tag_u32, value)` OpenType features and returns
    /// a non-zero `feat_id` (`0` if empty).
    pub fn intern_features(&mut self, features: &[(u32, u32)]) -> u32 {
        if features.is_empty() {
            return 0;
        }
        let parsed: Vec<Feature> = features.iter().map(|&(tag, value)| Feature::new(Tag(tag), value, ..)).collect();
        self.feature_sets.push(parsed);
        self.feature_sets.len() as u32
    }

    /// Returns whether `font_id` maps Unicode code point `cp` to a glyph.
    pub fn has_glyph(&self, font_id: u32, cp: u32) -> bool {
        let Some(font) = self.font(font_id) else {
            return false;
        };
        let find = || char::from_u32(cp).and_then(|ch| font.data.view().glyph_index(ch)).is_some();
        #[cfg(feature = "recall")]
        return font.coverage.has(cp, find);
        #[cfg(not(feature = "recall"))]
        find()
    }

    /// Batch cmap lookup for `face_id`: writes `1` if mapped, `0` otherwise.
    pub fn cmap_batch(&self, face_id: u32, cps: &[u32], out: &mut [u8]) {
        let face_entry = face_id.checked_sub(1).and_then(|i| self.faces.get(i as usize)).and_then(|s| s.as_ref());
        let parsed = face_entry.and_then(|f| ttf_parser::Face::parse(&f.bytes, f.face_index).ok());
        let n = cps.len().min(out.len());
        match parsed {
            Some(face) => {
                for i in 0..n {
                    out[i] = u8::from(char::from_u32(cps[i]).and_then(|ch| face.glyph_index(ch)).is_some());
                }
            }
            None => {
                for b in &mut out[..n] {
                    *b = 0;
                }
            }
        }
    }

    /// Returns the variation axes of `face_id`'s `fvar` table.
    pub fn variation_axes(&self, face_id: u32) -> Vec<AxisRange> {
        let Some(face_entry) = face_id.checked_sub(1).and_then(|i| self.faces.get(i as usize)).and_then(|s| s.as_ref())
        else {
            return Vec::new();
        };
        let Ok(face) = ttf_parser::Face::parse(&face_entry.bytes, face_entry.face_index) else {
            return Vec::new();
        };
        face.variation_axes()
            .into_iter()
            .map(|a| AxisRange { tag: a.tag.0, min: a.min_value, default: a.def_value, max: a.max_value })
            .collect()
    }

    /// Returns cached `[x_bearing, y_bearing, width, height]` in font units.
    pub fn glyph_extents(&mut self, font_id: u32, gid: u16) -> Option<[i32; 4]> {
        self.font_mut(font_id)?.glyph_extents_cached(gid)
    }

    /// Outlines `gid` of `font_id` into `out`.
    pub fn glyph_outline(&self, font_id: u32, gid: u16, out: &mut OutlineOutput) -> usize {
        let Some(font) = self.font(font_id) else {
            out.clear();
            return 0;
        };
        outline_glyph(font.data.view(), GlyphId(gid), out)
    }

    /// Paints colour glyph `gid` of `font_id` into `out`.
    pub fn paint_glyph(
        &self,
        font_id: u32,
        gid: u16,
        palette: u16,
        foreground_rgba: u32,
        out: &mut PaintOutput,
    ) -> usize {
        let Some(font) = self.font(font_id) else {
            out.clear();
            return 0;
        };
        paint_glyph(font.data.view(), GlyphId(gid), palette, foreground_rgba, out)
    }

    /// Shapes `text[from..to]` (with `text[..from]` as pre-context and `text[to..]`
    /// as post-context) and writes 6 `i32`s per glyph into `out`:
    /// `[gid, cluster, x_advance, y_advance, x_offset, y_offset]`.
    #[allow(clippy::too_many_arguments)]
    pub fn shape_utf16(
        &mut self,
        font_id: u32,
        text: &[u16],
        from: usize,
        to: usize,
        direction: Direction,
        script: Option<Script>,
        lang_id: u32,
        feat_id: u32,
        cluster_level: BufferClusterLevel,
        flags: BufferFlags,
        replace_ctrl: bool,
        out: &mut Vec<i32>,
    ) -> usize {
        out.clear();
        #[cfg(feature = "recall")]
        if script.is_some() && recall::asked(text, from, to, cluster_level, flags) {
            let key = recall::Key { font: font_id, direction, script, language: lang_id, features: feat_id };
            if let Some(glyphs) = self.recall.find(&key, text) {
                out.extend_from_slice(glyphs);
                return glyphs.len() / 6;
            }
        }
        let Some(glyph_buf) = self.run_shape_utf16(
            font_id,
            text,
            from,
            to,
            direction,
            script,
            lang_id,
            feat_id,
            cluster_level,
            flags,
            replace_ctrl,
        ) else {
            return 0;
        };
        let infos = glyph_buf.glyph_infos();
        let positions = glyph_buf.glyph_positions();
        let n = infos.len();
        out.reserve(n * 6);
        for i in 0..n {
            let info = &infos[i];
            let pos = &positions[i];
            out.push(info.glyph_id as i32);
            out.push(info.cluster as i32);
            out.push(pos.x_advance);
            out.push(pos.y_advance);
            out.push(pos.x_offset);
            out.push(pos.y_offset);
        }
        self.buf = Some(glyph_buf.clear());
        n
    }

    /// Shapes `text[from..to]` with `MonotoneCharacters` (replacing `< 0x20` with
    /// space, matching `HarfBuzz.measure`), sums advances + letter/word spacing,
    /// and optionally computes the tight ink bounding box using cached glyph extents.
    #[allow(clippy::too_many_arguments)]
    pub fn measure_utf16(
        &mut self,
        font_id: u32,
        text: &[u16],
        from: usize,
        to: usize,
        direction: Direction,
        script: Option<Script>,
        lang_id: u32,
        feat_id: u32,
        letter_spacing: f64,
        word_spacing: f64,
        classes: Option<&[u8]>,
        ink: bool,
    ) -> MeasureResult {
        let level = BufferClusterLevel::MonotoneCharacters;
        #[cfg(feature = "recall")]
        let kept = recall::clusters(text, from, to, letter_spacing != 0.0 || word_spacing != 0.0);
        #[cfg(feature = "recall")]
        let level = kept.unwrap_or(level);
        let Some(glyph_buf) = self.run_shape_utf16(
            font_id,
            text,
            from,
            to,
            direction,
            script,
            lang_id,
            feat_id,
            level,
            BufferFlags::empty(),
            true,
        ) else {
            return MeasureResult {
                advance: 0.0,
                ink_left: f64::NAN,
                ink_right: f64::NAN,
                ink_top: f64::NAN,
                ink_bottom: f64::NAN,
            };
        };

        #[cfg(feature = "recall")]
        if kept.is_some() && script.is_some() {
            let key = recall::Key { font: font_id, direction, script, language: lang_id, features: feat_id };
            self.recall.keep(key, text, &glyph_buf);
        }
        let infos = glyph_buf.glyph_infos();
        let positions = glyph_buf.glyph_positions();
        let n = infos.len();

        // Fast path: advance-only with no letter/word spacing and no ink box.
        if !ink && letter_spacing == 0.0 && word_spacing == 0.0 {
            let mut total = 0_i32;
            for pos in positions {
                total += pos.x_advance;
            }
            self.buf = Some(glyph_buf.clear());
            return MeasureResult {
                advance: f64::from(total),
                ink_left: f64::NAN,
                ink_right: f64::NAN,
                ink_top: f64::NAN,
                ink_bottom: f64::NAN,
            };
        }

        let mut pen = 0.0_f64;
        let mut spacing = 0.0_f64;
        let mut clusters = 0_u32;
        let mut spaces = 0_u32;
        let mut previous = u32::MAX;
        let mut left = f64::INFINITY;
        let mut right = f64::NEG_INFINITY;
        let mut top = f64::NEG_INFINITY;
        let mut bottom = f64::INFINITY;

        let font_idx = (font_id - 1) as usize;
        for i in 0..n {
            let info = &infos[i];
            let pos = &positions[i];
            let cluster = info.cluster;
            if cluster != previous {
                spacing = f64::from(clusters) * letter_spacing + f64::from(spaces) * word_spacing;
                previous = cluster;
                let cls = classes.and_then(|c| c.get(cluster as usize).copied()).unwrap_or(0);
                if (cls & CLASS_INVISIBLE) == 0 {
                    clusters += 1;
                }
                if (cls & CLASS_SPACE) != 0 {
                    spaces += 1;
                }
            }
            if ink
                && let Some(Some(font)) = self.fonts.get_mut(font_idx)
                && let Some(ext) = font.glyph_extents_cached(info.glyph_id as u16)
            {
                let pen_i = pen + spacing + f64::from(pos.x_offset);
                let dy_i = f64::from(pos.y_offset);
                let xb = f64::from(ext[0]);
                let yb = f64::from(ext[1]);
                let w = f64::from(ext[2]);
                let h = f64::from(ext[3]);
                let gl = pen_i + xb;
                let gr = gl + w;
                let gt = dy_i + yb;
                let gb = gt + h;
                if gl < left {
                    left = gl;
                }
                if gr > right {
                    right = gr;
                }
                if gt > top {
                    top = gt;
                }
                if gb < bottom {
                    bottom = gb;
                }
            }
            pen += f64::from(pos.x_advance);
        }

        self.buf = Some(glyph_buf.clear());
        let advance = pen + f64::from(clusters) * letter_spacing + f64::from(spaces) * word_spacing;
        if !ink || left.is_infinite() {
            MeasureResult { advance, ink_left: f64::NAN, ink_right: f64::NAN, ink_top: f64::NAN, ink_bottom: f64::NAN }
        } else {
            MeasureResult { advance, ink_left: left, ink_right: right, ink_top: top, ink_bottom: bottom }
        }
    }

    /// Fast scalar total x-advance in font units for `text[from..to]`.
    #[allow(clippy::too_many_arguments)]
    pub fn measure_advance_utf16(
        &mut self,
        font_id: u32,
        text: &[u16],
        from: usize,
        to: usize,
        direction: Direction,
        script: Option<Script>,
        lang_id: u32,
        feat_id: u32,
    ) -> i32 {
        let Some(glyph_buf) = self.run_shape_utf16(
            font_id,
            text,
            from,
            to,
            direction,
            script,
            lang_id,
            feat_id,
            BufferClusterLevel::MonotoneCharacters,
            BufferFlags::empty(),
            true,
        ) else {
            return 0;
        };
        let mut total = 0_i32;
        for pos in glyph_buf.glyph_positions() {
            total += pos.x_advance;
        }
        self.buf = Some(glyph_buf.clear());
        total
    }

    /// Shapes a batch of words in `text` given by `[start_0, end_0, start_1, end_1, ...]`
    /// and writes each word's total advance in font units into `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn measure_words_batch_utf16(
        &mut self,
        font_id: u32,
        text: &[u16],
        ranges: &[u32],
        direction: Direction,
        script: Option<Script>,
        lang_id: u32,
        feat_id: u32,
        out: &mut Vec<i32>,
    ) -> usize {
        let count = ranges.len() / 2;
        out.clear();
        out.reserve(count);
        for i in 0..count {
            let from = (ranges[i * 2] as usize).min(text.len());
            let to = (ranges[i * 2 + 1] as usize).min(text.len());
            let adv = self.measure_advance_utf16(font_id, text, from, to, direction, script, lang_id, feat_id);
            out.push(adv);
        }
        count
    }

    #[allow(clippy::too_many_arguments)]
    fn run_shape_utf16(
        &mut self,
        font_id: u32,
        text: &[u16],
        from: usize,
        to: usize,
        direction: Direction,
        script: Option<Script>,
        lang_id: u32,
        feat_id: u32,
        cluster_level: BufferClusterLevel,
        flags: BufferFlags,
        replace_ctrl: bool,
    ) -> Option<rustybuzz::GlyphBuffer> {
        let font_idx = font_id.checked_sub(1)? as usize;
        if !matches!(self.fonts.get(font_idx), Some(Some(_))) {
            return None;
        }

        let mut buf = self.buf.take().unwrap_or_default();
        buf.set_cluster_level(cluster_level);
        buf.set_flags(flags);

        let len = text.len();
        let start = from.min(len);
        let end = to.min(len).max(start);

        // Pre-context: up to CONTEXT_LEN scalar values immediately before `start`.
        if start > 0 {
            let pre = decode_utf16_tail(&text[..start], CONTEXT_LEN, replace_ctrl);
            buf.set_pre_context(&pre);
        }

        // Active slice: exact UTF-16 code-unit offsets as clusters.
        add_utf16_slice(&mut buf, text, start, end, replace_ctrl);

        // Post-context MUST be set AFTER all `add()` calls (`UnicodeBuffer::add`
        // resets post-context length to 0).
        if end < len {
            let post = decode_utf16_head(&text[end..], CONTEXT_LEN, replace_ctrl);
            buf.set_post_context(&post);
        }

        buf.guess_segment_properties();
        buf.set_direction(direction);
        if let Some(s) = script {
            buf.set_script(s);
        }
        let lang_opt = lang_id.checked_sub(1).and_then(|i| self.languages.get(i as usize));
        if let Some(lang) = lang_opt {
            buf.set_language(lang.clone());
        }

        let resolved_script = match buf.script() {
            s if s == rustybuzz::script::UNKNOWN => None,
            s => Some(s),
        };
        let key = PlanKey { direction, script: resolved_script, lang_id, feat_id };
        let features: &[Feature] =
            feat_id.checked_sub(1).and_then(|i| self.feature_sets.get(i as usize)).map_or(&[], Vec::as_slice);

        let font = self.fonts[font_idx].as_mut()?;
        let plan_idx = if let Some(idx) = font.plans.iter().position(|(k, _)| *k == key) {
            idx
        } else {
            if font.plans.len() >= MAX_PLANS_PER_FONT {
                font.plans.clear();
            }
            let plan = ShapePlan::new(font.data.view(), direction, resolved_script, lang_opt, features);
            font.plans.push((key, plan));
            font.plans.len() - 1
        };
        let plan = &font.plans[plan_idx].1;
        Some(rustybuzz::shape_with_plan(font.data.view(), plan, buf))
    }

    fn font(&self, font_id: u32) -> Option<&FontEntry> {
        font_id.checked_sub(1).and_then(|i| self.fonts.get(i as usize))?.as_ref()
    }

    fn font_mut(&mut self, font_id: u32) -> Option<&mut FontEntry> {
        font_id.checked_sub(1).and_then(|i| self.fonts.get_mut(i as usize))?.as_mut()
    }
}

/// Converts a 4-byte ASCII ISO 15924 script tag (`0` = none) into `Option<Script>`.
pub fn script_from_tag(tag: u32) -> Option<Script> {
    if tag == 0 { None } else { Script::from_iso15924_tag(Tag(tag)) }
}

/// Decodes `text[start..end]` as UTF-16, pushing each Unicode scalar value with
/// its UTF-16 code-unit offset as its cluster.
fn add_utf16_slice(buf: &mut UnicodeBuffer, text: &[u16], start: usize, end: usize, replace_ctrl: bool) {
    let mut i = start;
    while i < end {
        let cluster = i as u32;
        let u = text[i];
        i += 1;
        let ch = if (0xD800..=0xDBFF).contains(&u) && i < end {
            let lo = text[i];
            if (0xDC00..=0xDFFF).contains(&lo) {
                i += 1;
                let cp = 0x10000 + (((u32::from(u) - 0xD800) << 10) | (u32::from(lo) - 0xDC00));
                char::from_u32(cp).unwrap_or('\u{FFFD}')
            } else {
                '\u{FFFD}'
            }
        } else if (0xD800..=0xDFFF).contains(&u) {
            '\u{FFFD}'
        } else if replace_ctrl && u < 0x20 {
            ' '
        } else {
            char::from_u32(u32::from(u)).unwrap_or('\u{FFFD}')
        };
        buf.add(ch, cluster);
    }
}

/// Decodes up to `max_chars` Unicode scalar values from the start of a UTF-16 slice.
fn decode_utf16_head(slice: &[u16], max_chars: usize, replace_ctrl: bool) -> String {
    let mut out = String::with_capacity(max_chars * 3);
    let mut i = 0;
    let mut count = 0;
    while i < slice.len() && count < max_chars {
        let u = slice[i];
        i += 1;
        let ch = if (0xD800..=0xDBFF).contains(&u) && i < slice.len() {
            let lo = slice[i];
            if (0xDC00..=0xDFFF).contains(&lo) {
                i += 1;
                let cp = 0x10000 + (((u32::from(u) - 0xD800) << 10) | (u32::from(lo) - 0xDC00));
                char::from_u32(cp).unwrap_or('\u{FFFD}')
            } else {
                '\u{FFFD}'
            }
        } else if (0xD800..=0xDFFF).contains(&u) {
            '\u{FFFD}'
        } else if replace_ctrl && u < 0x20 {
            ' '
        } else {
            char::from_u32(u32::from(u)).unwrap_or('\u{FFFD}')
        };
        out.push(ch);
        count += 1;
    }
    out
}

/// Decodes up to `max_chars` Unicode scalar values from the end of a UTF-16 slice.
fn decode_utf16_tail(slice: &[u16], max_chars: usize, replace_ctrl: bool) -> String {
    let mut chars = [char::REPLACEMENT_CHARACTER; CONTEXT_LEN];
    let limit = max_chars.min(CONTEXT_LEN);
    let mut count = 0;
    let mut i = slice.len();
    while i > 0 && count < limit {
        i -= 1;
        let u = slice[i];
        let ch = if (0xDC00..=0xDFFF).contains(&u) && i > 0 {
            let hi = slice[i - 1];
            if (0xD800..=0xDBFF).contains(&hi) {
                i -= 1;
                let cp = 0x10000 + (((u32::from(hi) - 0xD800) << 10) | (u32::from(u) - 0xDC00));
                char::from_u32(cp).unwrap_or('\u{FFFD}')
            } else {
                '\u{FFFD}'
            }
        } else if (0xD800..=0xDFFF).contains(&u) {
            '\u{FFFD}'
        } else if replace_ctrl && u < 0x20 {
            ' '
        } else {
            char::from_u32(u32::from(u)).unwrap_or('\u{FFFD}')
        };
        chars[count] = ch;
        count += 1;
    }
    let mut out = String::with_capacity(count * 3);
    for c in chars[..count].iter().rev() {
        out.push(*c);
    }
    out
}

#[cfg(test)]
mod tests;
