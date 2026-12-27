//! Direct OpenType shaping. Shaping produces font units and UTF-16 clusters.
//! Page composition converts these into positioned glyphs in document pixels.
use crate::{Error, FontDescriptor, FontId, FontLibrary, Result};
use postext_measure::{FaceSlot, WordMeasureCache};
use postext_shaping::{BufferClusterLevel, BufferFlags, Direction, ShaperRegistry, script_from_tag};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Direction of a single directional run, after paragraph bidi resolution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RunDirection {
    /// Horizontal text moving right.
    #[default]
    LeftToRight,
    /// Horizontal text moving left.
    RightToLeft,
    /// Vertical text advancing downwards.
    TopToBottom,
    /// Vertical text advancing upwards.
    BottomToTop,
}

impl From<RunDirection> for Direction {
    fn from(value: RunDirection) -> Self {
        match value {
            RunDirection::LeftToRight => Self::LeftToRight,
            RunDirection::RightToLeft => Self::RightToLeft,
            RunDirection::TopToBottom => Self::TopToBottom,
            RunDirection::BottomToTop => Self::BottomToTop,
        }
    }
}

/// OpenType settings for one shaping request.
#[derive(Clone, Debug, Default)]
pub struct ShapeOptions {
    /// Physical direction of the run.
    pub direction: RunDirection,
    /// ISO 15924 script tag, or infer the script from the source.
    pub script: Option<[u8; 4]>,
    /// BCP 47 language passed to the shaper.
    pub language: String,
    /// Ordered, global feature settings. For example, use the four-byte
    /// tag for 'liga' with value zero to disable standard ligatures.
    pub features: Vec<([u8; 4], u32)>,
}

/// One glyph in visual order, in the unscaled OpenType coordinate system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShapedGlyph {
    /// Glyph index in the selected font instance. Zero means missing.
    pub id: u16,
    /// Start of its cluster in UTF-16 code units within the supplied text.
    pub cluster: u32,
    /// Horizontal pen advance.
    pub x_advance: i32,
    /// Vertical pen advance, with positive y upwards.
    pub y_advance: i32,
    /// Horizontal displacement before drawing.
    pub x_offset: i32,
    /// Vertical displacement before drawing.
    pub y_offset: i32,
}

impl From<&[i32; 6]> for ShapedGlyph {
    fn from(v: &[i32; 6]) -> Self {
        Self { id: v[0] as u16, cluster: v[1] as u32, x_advance: v[2], y_advance: v[3], x_offset: v[4], y_offset: v[5] }
    }
}

/// A reusable worker for direct shaping or paragraph measurement. A worker
/// owns its scratch, cache and variation instances. Font bytes can be shared.
pub struct Typesetter {
    pub(crate) fonts: FontLibrary,
    pub(crate) registry: ShaperRegistry,
    slots: Vec<FaceSlot>,
    /// The instances of variable faces, whose identifiers are not in a row.
    varied: BTreeMap<FontId, FaceSlot>,
    features: BTreeMap<Vec<([u8; 4], u32)>, u32>,
    input: Vec<u16>,
    output: Vec<i32>,
    pub(crate) words: WordMeasureCache,
    pub(crate) cascades: crate::paragraph::faces::Cache,
}

impl Default for Typesetter {
    fn default() -> Self {
        Self::new(FontLibrary::new())
    }
}

impl Typesetter {
    /// Borrow shared font data at negligible cost by cloning a FontLibrary.
    /// The shaping registry instantiates faces lazily.
    pub fn new(fonts: FontLibrary) -> Self {
        Self {
            fonts,
            registry: ShaperRegistry::new(),
            slots: vec![],
            varied: BTreeMap::new(),
            features: BTreeMap::new(),
            input: vec![],
            output: vec![],
            words: WordMeasureCache::new(),
            cascades: Default::default(),
        }
    }

    /// The faces visible to this worker.
    pub fn fonts(&self) -> &FontLibrary {
        &self.fonts
    }

    /// Register another face in this worker.
    pub fn register_font(
        &mut self,
        descriptor: impl Into<FontDescriptor>,
        input: impl Into<Arc<[u8]>>,
    ) -> Result<FontId> {
        let face = self.fonts.register(descriptor, input)?;
        self.cascades = Default::default();
        Ok(face)
    }

    /// Reclaim word measurement caches and large scratch buffers. Font ids
    /// and all retained display lists stay valid.
    pub fn clear_cache(&mut self) {
        self.words.clear();
        self.cascades = Default::default();
        self.input = vec![];
        self.output = vec![];
        self.registry = ShaperRegistry::new();
        self.slots.clear();
        self.varied.clear();
        self.features.clear();
    }

    pub(crate) fn slot(&mut self, id: FontId) -> Result<FaceSlot> {
        let dense = !id.is_instance();
        let known = if dense { self.slots.get(id.index()) } else { self.varied.get(&id) };
        if let Some(slot) = known.filter(|s| s.font_id != 0) {
            return Ok(*slot);
        }
        let font = self.fonts.get(id).ok_or_else(|| Error::InvalidFont("unknown face handle".into()))?;
        let font_id = self.registry.create_prepared_font(font.prepared()?);
        let slot = FaceSlot { font_id, upem: font.metrics().units_per_em.into(), feat_id: 0 };
        if !dense {
            self.varied.insert(id, slot);
            return Ok(slot);
        }
        if self.slots.len() <= id.index() {
            self.slots.resize(id.index() + 1, FaceSlot::default());
        }
        self.slots[id.index()] = slot;
        Ok(slot)
    }

    pub(crate) fn intern_features(&mut self, features: &[([u8; 4], u32)]) -> u32 {
        if features.is_empty() {
            return 0;
        }
        if let Some(&id) = self.features.get(features) {
            return id;
        }
        let tags: Vec<_> = features.iter().map(|(tag, value)| (u32::from_be_bytes(*tag), *value)).collect();
        let id = self.registry.intern_features(&tags);
        self.features.insert(features.to_vec(), id);
        id
    }

    /// Look up a character in the selected face, without a system fallback.
    pub fn has_glyph(&mut self, font: FontId, c: char) -> Result<bool> {
        let slot = self.slot(font)?;
        Ok(self.registry.has_glyph(slot.font_id, c as u32))
    }

    /// Shape a complete single-script run, returning glyphs in visual order.
    /// The caller can retain the result while the next run is shaped.
    pub fn shape(&mut self, font: FontId, text: &str, options: &ShapeOptions) -> Result<Vec<ShapedGlyph>> {
        let mut result = Vec::new();
        self.shape_into(font, text, options, &mut result)?;
        Ok(result)
    }

    /// As in [Self::shape], reusing the caller's result allocation.
    pub fn shape_into(
        &mut self,
        font: FontId,
        text: &str,
        options: &ShapeOptions,
        result: &mut Vec<ShapedGlyph>,
    ) -> Result<()> {
        self.shape_with_clusters(font, text, [false; 2], options, BufferClusterLevel::MonotoneCharacters, result)
    }

    /// Shape with the cluster policy used by composed text. A base and
    /// its combining marks share a UTF-16 cluster. For raw per-character
    /// clusters use [Self::shape_into].
    pub fn shape_graphemes_into(
        &mut self,
        font: FontId,
        text: &str,
        options: &ShapeOptions,
        result: &mut Vec<ShapedGlyph>,
    ) -> Result<()> {
        self.shape_within(font, text, [false; 2], options, result)
    }

    /// Shape a run whose word goes on before or after it. Its letters join
    /// what is there, which is not part of the result.
    pub(crate) fn shape_within(
        &mut self,
        font: FontId,
        text: &str,
        joined: [bool; 2],
        options: &ShapeOptions,
        result: &mut Vec<ShapedGlyph>,
    ) -> Result<()> {
        self.shape_with_clusters(font, text, joined, options, BufferClusterLevel::MonotoneGraphemes, result)
    }

    fn shape_with_clusters(
        &mut self,
        font: FontId,
        text: &str,
        [before, after]: [bool; 2],
        options: &ShapeOptions,
        clusters: BufferClusterLevel,
        result: &mut Vec<ShapedGlyph>,
    ) -> Result<()> {
        if text.len() > u32::MAX as usize {
            return Err(Error::Limit("run length"));
        }
        let slot = self.slot(font)?;
        let lang = self.registry.intern_language(&options.language);
        let feature = self.intern_features(&options.features);
        let script = options
            .script
            .map(|tag| {
                script_from_tag(u32::from_be_bytes(tag))
                    .ok_or_else(|| Error::Configuration("invalid script tag".into()))
            })
            .transpose()?;
        const JOINER: u16 = 0x200d;
        self.input.clear();
        self.input.extend(before.then_some(JOINER));
        self.input.extend(text.encode_utf16());
        let start = usize::from(before);
        let end = self.input.len();
        self.input.extend(after.then_some(JOINER));
        self.registry.shape_utf16(
            slot.font_id,
            &self.input,
            start,
            end,
            options.direction.into(),
            script,
            lang,
            feature,
            clusters,
            BufferFlags::empty(),
            false,
            &mut self.output,
        );
        result.clear();
        result.extend(self.output.as_chunks::<6>().0.iter().map(ShapedGlyph::from));
        result.iter_mut().for_each(|g| g.cluster -= start as u32);
        Ok(())
    }
}
