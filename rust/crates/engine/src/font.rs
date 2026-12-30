//! Font registration and identity in the native API.
//!
//! The application chooses the faces available to each engine. No font
//! directory or network service is consulted implicitly. Font identifiers
//! index a particular library and its derived snapshots.
#[cfg(feature = "bundled-fonts")]
mod bundled;

pub(crate) mod collection;
pub(crate) mod color;
mod custom;
pub(crate) mod instances;
mod licence;
mod slices;
pub use collection::FontCollection;

use crate::{Error, Result};
use postext_shaping::ttf_parser::{Face, Permissions, Tag};
use postext_shaping::{PreparedFace, Variation};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// One face instance in a particular font library. Re-registering a face
/// never mutates the bytes or axes attached to an existing identifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct FontId(pub(crate) u32);

impl FontId {
    /// Zero-based index in this snapshot's font library.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Application-defined name and OpenType settings for one face.
#[derive(Clone, Debug, PartialEq)]
pub struct FontDescriptor {
    /// Family as referenced by editorial styles.
    pub family: Arc<str>,
    /// Weight on the usual 1 to 1000 scale.
    pub weight: u16,
    /// Whether this face is used for italic emphasis.
    pub italic: bool,
    /// Face within a collection. Use zero for ordinary OpenType files.
    pub index: u32,
    /// Variation coordinates. Keys are OpenType tags such as *b"wght".
    pub axes: BTreeMap<[u8; 4], f32>,
    /// The characters that this file answers for, as pairs of the first and
    /// the last. Empty stands for all of them. See [Self::unicode_range].
    pub ranges: Arc<[(u32, u32)]>,
    /// Explicit permission to redistribute the original font file.
    /// This does not override restrictions in the font itself.
    pub redistributable: bool,
}

impl FontDescriptor {
    /// Read family, weight and slant from an OpenType, TrueType or WOFF2
    /// face. The caller still controls registration and redistribution.
    /// Prefer the typographic family to legacy style-linked family names.
    pub fn inspect(input: impl Into<Arc<[u8]>>, index: u32) -> Result<Self> {
        use postext_shaping::ttf_parser::name_id;
        let bytes = sfnt(input.into())?;
        let font = Face::parse(&bytes, index).map_err(|_| Error::InvalidFont("invalid face or index".into()))?;
        let family = [name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY]
            .into_iter()
            .find_map(|id| {
                font.names()
                    .into_iter()
                    .filter(|n| n.name_id == id)
                    .filter_map(|n| n.to_string().filter(|s| !s.trim().is_empty()).map(|s| (n.language_id, s)))
                    .min_by_key(|(language, _)| *language != 0x0409)
                    .map(|(_, s)| s)
            })
            .ok_or_else(|| Error::InvalidFont("missing family name".into()))?;
        Ok(Self { index, ..Self::new(family).style(font.weight().to_number(), font.is_italic() || font.is_oblique()) })
    }

    /// The regular face of a named family, with no file redistribution.
    pub fn new(family: impl Into<Arc<str>>) -> Self {
        Self {
            family: family.into(),
            weight: 400,
            italic: false,
            index: 0,
            axes: BTreeMap::new(),
            ranges: Arc::default(),
            redistributable: false,
        }
    }
    /// Choose a weight and slant without modifying another registration.
    pub fn style(mut self, weight: u16, italic: bool) -> Self {
        self.weight = weight;
        self.italic = italic;
        self
    }
    /// Instance coordinate for a variable font.
    pub fn axis(mut self, tag: [u8; 4], coordinate: f32) -> Self {
        self.axes.insert(tag, coordinate);
        self
    }
    /// One of the files that a family is split over, with the characters of a
    /// CSS `unicode-range`. The files of one weight and slant are one face for
    /// the text: each character takes the last of them that has it.
    pub fn unicode_range(mut self, css: &str) -> Self {
        self.ranges = slices::ranges(css);
        self
    }
}

impl From<&str> for FontDescriptor {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl From<String> for FontDescriptor {
    fn from(name: String) -> Self {
        Self::new(name)
    }
}

/// Font metrics in design units. The descender is normally negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontMetrics {
    /// Design units per em.
    pub units_per_em: u16,
    /// Distance from baseline to ascent.
    pub ascender: i16,
    /// Signed offset below the baseline.
    pub descender: i16,
    /// Recommended additional leading.
    pub line_gap: i16,
    /// Height of a lowercase x when the OS/2 table provides it.
    pub x_height: Option<i16>,
    /// Capital height, when present.
    pub cap_height: Option<i16>,
    /// Total number of glyphs.
    pub glyphs: u16,
}

/// Embedding restrictions recorded in a font. These flags describe technical
/// metadata. Applications still need permission for their intended use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Embedding {
    /// Outline embedding is permitted by the known flags.
    pub outlines: bool,
    /// The face may be subset when embedded.
    pub subset: bool,
    /// Editable embedding is permitted by the known flags.
    pub editable: bool,
}

/// One validated face. Its original SFNT bytes remain available to renderers.
#[derive(Clone)]
pub struct FontFace {
    descriptor: FontDescriptor,
    bytes: Arc<[u8]>,
    metrics: FontMetrics,
    central_baseline: f64,
    // The editorial metric uses the same fixed-size measurement as
    // an edition's exchange VDT. Keep the physical measurement public.
    composition_center: f64,
    // A named-only file probe can measure glyph zero if 中 is missing.
    replacement_center: bool,
    embedding: Embedding,
    postscript: Option<Arc<str>>,
    rules: [Option<(f64, f64)>; 2],
    prepared: Arc<OnceLock<Option<PreparedFace>>>,
    space: Arc<OnceLock<Option<f64>>>,
    drawings: Arc<OnceLock<Option<color::Drawings>>>,
    // Only requested when a consumer keys the pixels of a template.
    ink: OnceLock<u64>,
    /// The least and the greatest weight it answers for.
    weights: (u16, u16),
    /// The axes of weight and optical size that follow the text.
    free: [Option<instances::Axis>; 2],
}

impl std::fmt::Debug for FontFace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontFace")
            .field("descriptor", &self.descriptor)
            .field("metrics", &self.metrics)
            .field("bytes", &self.bytes.len())
            .field("embedding", &self.embedding)
            .finish_non_exhaustive()
    }
}

pub(crate) const MAX_FACE_BYTES: usize = 128 << 20;

/// The OpenType bytes of a face file, unpacked if it is a WOFF2.
pub(crate) fn sfnt(input: Arc<[u8]>) -> Result<Arc<[u8]>> {
    if input.len() > MAX_FACE_BYTES {
        return Err(Error::Limit("font size"));
    }
    if !input.starts_with(b"wOF2") {
        return Ok(input);
    }
    let size = input.get(16..20).ok_or_else(|| Error::InvalidFont("truncated WOFF2 header".into()))?;
    if u32::from_be_bytes(size.try_into().unwrap()) as usize > MAX_FACE_BYTES {
        return Err(Error::Limit("decoded font size"));
    }
    let data = wuff::decompress_woff2(&input).map_err(|_| Error::InvalidFont("invalid WOFF2".into()))?;
    if data.len() > MAX_FACE_BYTES {
        return Err(Error::Limit("decoded font size"));
    }
    Ok(data.into())
}

fn parse<'a>(descriptor: &FontDescriptor, bytes: &'a [u8]) -> Result<Face<'a>> {
    let mut font =
        Face::parse(bytes, descriptor.index).map_err(|_| Error::InvalidFont(descriptor.family.to_string()))?;
    for (tag, value) in &descriptor.axes {
        let axis = font.variation_axes().into_iter().find(|a| a.tag == Tag::from_bytes(tag));
        if !value.is_finite()
            || !axis.is_some_and(|a| (a.min_value..=a.max_value).contains(value))
            || font.set_variation(Tag::from_bytes(tag), *value).is_none()
        {
            return Err(Error::InvalidFont(format!(
                "{} has no such coordinate for {}",
                descriptor.family,
                String::from_utf8_lossy(tag)
            )));
        }
    }
    Ok(font)
}

impl FontFace {
    fn decode(descriptor: FontDescriptor, bytes: Arc<[u8]>) -> Result<Self> {
        if descriptor.family.trim().is_empty() || !(1..=1000).contains(&descriptor.weight) {
            return Err(Error::InvalidFont("a family name and weight from 1 to 1000 are required".into()));
        }
        let bytes = sfnt(bytes)?;
        let font = parse(&descriptor, &bytes)?;
        if let Some(own) = slices::restricted(&font, &descriptor, &bytes) {
            return Self::read(&parse(&descriptor, &own)?, descriptor.clone(), own.clone());
        }
        Self::read(&font, descriptor.clone(), bytes.clone())
    }

    fn read(font: &Face<'_>, descriptor: FontDescriptor, bytes: Arc<[u8]>) -> Result<Self> {
        let metrics = FontMetrics {
            units_per_em: font.units_per_em(),
            ascender: font.ascender(),
            descender: font.descender(),
            line_gap: font.line_gap(),
            x_height: font.x_height(),
            cap_height: font.capital_height(),
            glyphs: font.number_of_glyphs(),
        };
        let outlines = font.is_outline_embedding_allowed() && font.permissions() != Some(Permissions::Restricted);
        let embedding = Embedding {
            outlines,
            subset: outlines && font.is_subsetting_allowed(),
            editable: outlines && matches!(font.permissions(), Some(Permissions::Editable | Permissions::Installable)),
        };
        let postscript = font
            .names()
            .into_iter()
            .filter(|n| n.name_id == postext_shaping::ttf_parser::name_id::POST_SCRIPT_NAME)
            .find_map(|n| n.to_string())
            .map(Arc::from);
        // The underline is given by its top edge. Values that no text could
        // use mean that the font does not set them.
        let em = f64::from(font.units_per_em());
        let line =
            |m: postext_shaping::ttf_parser::LineMetrics| (f64::from(m.position) / em, f64::from(m.thickness) / em);
        let underline = font
            .underline_metrics()
            .map(line)
            .filter(|&(top, size)| size > 0. && size <= 0.25 && (-0.5..0.).contains(&top))
            .map(|(top, size)| (top - size / 2., size));
        let strike =
            font.strikeout_metrics().map(line).filter(|&(at, size)| size > 0. && size <= 0.25 && at > 0. && at <= 1.);
        // Use the physical outline of a glyph common to the CJK
        // repertoires. Neither a missing character nor a small substitute
        // should determine the central axis of the face.
        let upem = f64::from(metrics.units_per_em);
        let probe = font.glyph_index('中');
        let ideograph = probe.and_then(|id| font.glyph_bounding_box(id));
        let central_baseline = ideograph
            .filter(|b| f64::from(b.y_max) - f64::from(b.y_min) > upem * 0.6)
            .map(|b| (f64::from(b.y_max) + f64::from(b.y_min)) / (2. * upem))
            .filter(|y| (0.25..=0.5).contains(y))
            .map_or(Self::DEFAULT_CENTRAL_BASELINE, |y| (y * 1000.).round() / 1000.);
        // Match measureCentralBaseline's order of operations at 100 px.
        // For example, 840 and -79 at 1000 upem give an exact 0.3805
        // in design units but a value just below the tie at 100 px.
        let scale = 100. / upem;
        let replacement_center = probe.is_none();
        let measured = if replacement_center {
            font.glyph_bounding_box(postext_shaping::ttf_parser::GlyphId(0))
        } else {
            ideograph
        };
        let composition_center = measured
            .map(|b| (f64::from(b.y_max) * scale, f64::from(b.y_min) * scale))
            .filter(|(top, bottom)| top - bottom > 60.)
            .map(|(top, bottom)| (top + bottom) / 2. / 100.)
            .filter(|y| (0.25..=0.5).contains(y))
            .map_or(Self::DEFAULT_CENTRAL_BASELINE, |y| (y * 1000.).round() / 1000.);
        let (weights, free) = instances::ranges(font, &descriptor);
        Ok(Self {
            weights,
            free,
            descriptor,
            bytes,
            metrics,
            central_baseline,
            composition_center,
            replacement_center,
            embedding,
            postscript,
            rules: [underline, strike],
            prepared: Arc::default(),
            space: Arc::default(),
            drawings: Arc::default(),
            ink: OnceLock::new(),
        })
    }

    /// Identity of the registered file and cut for a local paint cache.
    pub(crate) fn paint_key(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        *self.ink.get_or_init(|| {
            let mut ink = DefaultHasher::new();
            let d = &self.descriptor;
            d.family.hash(&mut ink);
            ink.write_u16(d.weight);
            ink.write_u8(d.italic.into());
            ink.write_u32(d.index);
            ink.write_u64(d.axes.len() as u64);
            for (tag, number) in &d.axes {
                ink.write(tag);
                ink.write_u32(number.to_bits());
            }
            ink.write_u64(d.ranges.len() as u64);
            for &(start, end) in d.ranges.iter() {
                ink.write_u32(start);
                ink.write_u32(end);
            }
            ink.write(&self.bytes);
            ink.finish()
        })
    }

    // The registration fixes the bytes, index and axes. Copy-on-write
    // library changes keep this slot only for the same immutable instance.
    pub(crate) fn prepared(&self) -> Result<PreparedFace> {
        self.prepared
            .get_or_init(|| {
                let axes: Vec<_> = self
                    .descriptor
                    .axes
                    .iter()
                    .map(|(tag, &value)| Variation { tag: Tag::from_bytes(tag), value })
                    .collect();
                PreparedFace::new(self.bytes.clone(), self.descriptor.index, &axes)
            })
            .clone()
            .ok_or_else(|| Error::InvalidFont(self.descriptor.family.to_string()))
    }
    /// Registered family, style, axes and distribution policy.
    pub fn descriptor(&self) -> &FontDescriptor {
        &self.descriptor
    }
    /// Decoded OpenType data, shared with the shaper.
    pub fn bytes(&self) -> &Arc<[u8]> {
        &self.bytes
    }
    /// PostScript name from the name table, when present.
    pub fn postscript_name(&self) -> Option<&str> {
        self.postscript.as_deref()
    }
    /// Vertical centre in ems above the horizontal baseline when a face
    /// lacks a representative ideograph.
    pub const DEFAULT_CENTRAL_BASELINE: f64 = 0.38;
    /// Centre of a full-size ideograph above the horizontal baseline,
    /// in ems. A vertical line places this axis halfway across its pitch.
    /// The value is rounded to a thousandth of an em.
    pub fn central_baseline(&self) -> f64 {
        self.central_baseline
    }
    /// Intrinsic metrics in design units.
    pub fn metrics(&self) -> FontMetrics {
        self.metrics
    }
    /// Middle over the baseline and thickness of the underline and of the
    /// strikeout, in ems, when the font sets them.
    pub(crate) fn rules(&self) -> [Option<(f64, f64)>; 2] {
        self.rules
    }
    /// The least and the greatest weight that it can set.
    #[cfg(feature = "publication")]
    pub(crate) fn weights(&self) -> (u16, u16) {
        self.weights
    }
    /// Embedded OS/2 flags used by exporters and preflight.
    pub fn embedding(&self) -> Embedding {
        self.embedding
    }
    /// Test nominal coverage. Actual glyph substitution depends on shaping.
    pub fn covers(&self, c: char) -> bool {
        parse(&self.descriptor, &self.bytes).is_ok_and(|f| f.glyph_index(c).is_some())
    }
    /// Advance of a word space, in ems.
    pub(crate) fn space(&self) -> Option<f64> {
        let read = || {
            let face = self.open().ok()?;
            Some(f64::from(face.glyph_hor_advance(face.glyph_index(' ')?)?) / f64::from(face.units_per_em()))
        };
        *self.space.get_or_init(read)
    }
    /// Interpret this exact variation instance for a native renderer.
    pub fn open(&self) -> Result<Face<'_>> {
        parse(&self.descriptor, &self.bytes)
    }
}

/// How a paragraph resolves a character that its primary face lacks.
///
/// All policies use only bytes registered by the book or application.
/// [crate::EngineOptions::strict_fonts] independently controls whether
/// missing glyphs and substituted families prevent publication.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontFallback {
    /// After declared families, try the remaining registered families
    /// in registration order. This is the coverage-oriented default.
    #[default]
    Registered,
    /// Use the primary, named fallbacks and document symbol family only.
    /// Require at least one of those families to be available. A permissive
    /// proof shows missing glyphs in the first selected face.
    Declared,
    /// Stay within the declared stack when a requested text family exists.
    /// If none is available, allow a proof with the registered families.
    /// The document's symbol family remains available in either case.
    Requested,
}

impl FontFallback {
    /// Whether a family outside the document's list may join this stack.
    pub(crate) fn implicit(self, text_present: bool) -> bool {
        match self {
            Self::Registered => true,
            Self::Declared => false,
            Self::Requested => !text_present,
        }
    }
}

/// How static faces within one family are ordered after matching slant.
/// Both policies keep the earliest registration for equal candidates.
/// The available fallback families are configured by [FontFallback].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontMatching {
    /// Minimize absolute weight distance. This is the original SDK contract.
    #[default]
    Nearest,
    /// Use the static weight order of CSS Fonts 4 and Postext publication hosts.
    /// A registered variation instance has the weight of its descriptor.
    Css,
}

impl FontMatching {
    // Smaller tuples are better. Group zero always contains an exact hit.
    // The distance stays unsigned even at the edges of the descriptor range.
    #[inline]
    pub(crate) fn rank(self, face: &FontFace, weight: u16, italic: bool) -> (bool, u8, u16) {
        let w = weight.clamp(face.weights.0, face.weights.1);
        let group = match self {
            Self::Nearest => 0,
            Self::Css if weight < 400 => u8::from(w > weight),
            Self::Css if weight > 500 => u8::from(w < weight),
            Self::Css if w > 500 => 2,
            Self::Css => u8::from(w < weight),
        };
        (face.descriptor.italic != italic, group, w.abs_diff(weight))
    }
}

/// Immutable shared backing, copied on a change to the set of fonts.
/// Registrations are ordered, independent of OS font configuration.
#[derive(Clone, Default, Debug)]
pub struct FontLibrary {
    faces: Arc<Vec<FontFace>>,
    policy: FontFallback,
    matching: FontMatching,
    pub(crate) symbols: Option<Arc<str>>,
    instances: Option<Arc<instances::Instances>>,
    /// The faces with an axis that follows the text.
    variable: Arc<[FontId]>,
    /// CSS pixels in a pixel of the layout. Zero stands for one.
    optical: f64,
    /// Whether a face has an axis of optical size that follows the text.
    sized: bool,
    /// The faces of each family, by its name in lowercase.
    families: Arc<BTreeMap<String, Vec<FontId>>>,
    /// Whether some family is split over files by ranges of characters.
    sliced: bool,
}

impl FontLibrary {
    // A snapshot pins the copy-on-write face vector. Two equally long
    // catalogs may still resolve the same family to different font data.
    pub(crate) fn same_catalog(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.faces, &other.faces)
            && self.policy == other.policy
            && self.matching == other.matching
            && self.symbols == other.symbols
    }

    /// Whether every identifier stands for the same face in both, and a text
    /// finds the same faces.
    pub(crate) fn serves_as(&self, other: &Self) -> bool {
        let same = |a: &FontFace, b: &FontFace| {
            Arc::ptr_eq(&a.bytes, &b.bytes)
                && a.descriptor == b.descriptor
                && a.weights == b.weights
                && a.free == b.free
        };
        self.faces.len() == other.faces.len()
            && (Arc::ptr_eq(&self.faces, &other.faces) || self.faces.iter().zip(&*other.faces).all(|(a, b)| same(a, b)))
            && self.policy == other.policy
            && self.matching == other.matching
            && self.symbols == other.symbols
            && self.optical == other.optical
            && !self.crowded()
    }

    /// An empty set, populated explicitly by the application and its projects.
    pub fn new() -> Self {
        Self::default()
    }
    /// Coverage policy used by paragraphs set with this library.
    pub fn fallback(&self) -> FontFallback {
        self.policy
    }
    /// Configure future workers. Existing sessions retain their own choice.
    pub fn set_fallback(&mut self, policy: FontFallback) {
        self.policy = policy;
    }
    /// Weight matching used for direct lookups and paragraph shaping.
    pub fn matching(&self) -> FontMatching {
        self.matching
    }
    /// Change the policy for new workers without changing face identities.
    pub fn set_matching(&mut self, policy: FontMatching) {
        self.matching = policy;
    }
    /// Additional family requested by the current publication.
    pub fn symbol_family(&self) -> Option<&str> {
        self.symbols.as_deref()
    }
    /// Register SFNT, TTC or WOFF2 data. Byte-identical registrations with
    /// the same descriptor share an identity. Errors leave the set unchanged.
    pub fn register(&mut self, descriptor: impl Into<FontDescriptor>, input: impl Into<Arc<[u8]>>) -> Result<FontId> {
        let descriptor = descriptor.into();
        let data = input.into();
        let face = FontFace::decode(descriptor, data)?;
        let known = |id: &&FontId| {
            let f = &self.faces[id.index()];
            f.descriptor == face.descriptor && (Arc::ptr_eq(&f.bytes, &face.bytes) || f.bytes == face.bytes)
        };
        if let Some(id) = self.family(&face.descriptor.family).iter().find(known) {
            return Ok(*id);
        }
        let id = FontId(u32::try_from(self.faces.len()).map_err(|_| Error::Limit("font count"))?);
        self.push(face);
        Ok(id)
    }
    fn push(&mut self, face: FontFace) {
        self.list(self.faces.len(), &face);
        Arc::make_mut(&mut self.faces).push(face);
        self.renew();
    }
    fn list(&mut self, index: usize, face: &FontFace) {
        let name = face.descriptor.family.to_ascii_lowercase();
        Arc::make_mut(&mut self.families).entry(name).or_default().push(FontId(index as u32));
        self.sliced |= !face.descriptor.ranges.is_empty();
    }
    /// The faces of a family, in the order they were registered.
    fn family(&self, name: &str) -> &[FontId] {
        self.families.get(&name.to_ascii_lowercase()).map_or(&[], Vec::as_slice)
    }
    /// Add all faces from families not yet registered. A book's family
    /// stays together, even when an application font has a closer weight.
    /// Faces share their decoded OpenType bytes with the original library.
    pub fn add_fallbacks(&mut self, other: &Self) {
        if self.is_empty() {
            self.faces = other.faces.clone();
            self.families = other.families.clone();
            self.sliced = other.sliced;
        } else if !other.is_empty() {
            let present: std::collections::BTreeSet<_> =
                self.iter().map(|(_, f)| f.descriptor.family.to_ascii_lowercase()).collect();
            for face in other.faces.iter().filter(|f| !present.contains(&f.descriptor.family.to_ascii_lowercase())) {
                self.list(self.faces.len(), face);
                Arc::make_mut(&mut self.faces).push(face.clone());
            }
        }
        self.renew();
    }

    /// Borrow an instance by its handle.
    pub fn get(&self, id: FontId) -> Option<&FontFace> {
        if id.is_instance() { self.instance(id) } else { self.faces.get(id.index()) }
    }
    /// Whether both sets are copies of one, without comparing the faces.
    #[cfg(feature = "raster")]
    pub(crate) fn same_faces(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.faces, &other.faces)
    }
    /// Stable registration order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (FontId, &FontFace)> {
        self.faces.iter().enumerate().map(|(i, f)| (FontId(i as u32), f))
    }
    /// Number of registered instances.
    pub fn len(&self) -> usize {
        self.faces.len()
    }
    /// Whether any instance is available.
    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }
    /// Vertical centre in ems of a family, measured in its regular cut. A cut
    /// without 中 is measured in the empty glyph that it shows for it, as
    /// Postext 1.x does.
    pub(crate) fn family_center(&self, id: FontId) -> f64 {
        let Some(base) = self.get(id) else { return FontFace::DEFAULT_CENTRAL_BASELINE };
        let d = base.descriptor();
        if !self.sliced && d.weight == 400 && !d.italic {
            return base.composition_center;
        }
        let cut = self.select_cut(&d.family, 400, false, None);
        let mut cut = cut.into_iter().filter_map(|id| self.get(id));
        let first = cut.next().unwrap_or(base);
        let shown = |f: &&FontFace| !f.replacement_center;
        Some(first).filter(shown).or_else(|| cut.find(shown)).unwrap_or(first).composition_center
    }

    /// Match a named family. Prefer the requested slant and then apply
    /// [Self::matching]. A tie is resolved by registration order, but for the
    /// files of a font split by ranges, whose last one is given. A variable
    /// face is given at the weight, unless its descriptor sets that axis.
    pub fn select(&self, family: &str, weight: u16, italic: bool) -> Option<FontId> {
        self.select_at(family, weight, italic, None)
    }

    /// The same for a text of a size, which a face with optical sizes follows.
    pub(crate) fn select_at(&self, family: &str, weight: u16, italic: bool, px: Option<f64>) -> Option<FontId> {
        self.matched(family, weight, italic).map(|id| self.varied(id, weight, px))
    }

    fn matched(&self, family: &str, weight: u16, italic: bool) -> Option<FontId> {
        let name = instances::first(family);
        let mut best = None;
        for &id in self.family(name) {
            let face = &self.faces[id.index()];
            let rank = self.matching.rank(face, weight, italic);
            // The last file of a cut is the first that a character asks.
            let after = |held: FontId| self.sliced && face.joins(&self.faces[held.index()]);
            if best.is_none_or(|(key, held)| rank < key || rank == key && after(held)) {
                best = Some((rank, id));
            }
        }
        best.map(|(_, id)| id)
    }
}
