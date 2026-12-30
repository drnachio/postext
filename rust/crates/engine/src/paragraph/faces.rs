use crate::{Error, FontId, FontLibrary, Result, TextStyle, Typesetter};
use postext_measure::{FaceSlot, FontSpec, MAX_FONT_STACK, rich::tokenize::NATIVE_FONT_SLOTS};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

/// One handle per requested style, shared across every size. Registry
/// handles are local to the typesetter. A fresh worker starts empty.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Request {
    family: Arc<str>,
    fallback: Arc<[Arc<str>]>,
    weight: u16,
    italic: bool,
    features: u32,
    /// The size, when a face of the library has optical sizes.
    size: Option<u64>,
}

pub(super) struct Cascade {
    ids: Vec<FontId>,
    slots: Vec<FaceSlot>,
    substituted: bool,
    /// The place of the face that sets each character asked for: a font split
    /// over files has more than a hundred to look in.
    chosen: Mutex<BTreeMap<char, usize>>,
}

/// The four variants of a family in a library with few families, whose
/// fonts fit in the inline prefix.
#[derive(Clone)]
struct Compact {
    family: Arc<str>,
    fallback: Arc<[Arc<str>]>,
    variants: [(u16, bool); 4],
    features: u32,
    size: Option<u64>,
    ids: Ids,
    slots: [[FaceSlot; MAX_FONT_STACK]; 4],
    counts: [usize; 4],
    substituted: bool,
}

#[derive(Default)]
pub(crate) struct Cache {
    pub(super) scripts: super::script::Probes,
    families: Option<Families>,
    compact: bool,
    resolved: BTreeMap<Request, Arc<Cascade>>,
    inline: Vec<Arc<Compact>>,
}

/// Preserve the order of the first occurrence of each family. Later
/// variants can improve the match without moving the family.
struct Families {
    names: BTreeMap<String, usize>,
    first: Vec<FontId>,
    variants: Vec<(usize, FontId)>,
    equivalent: Vec<usize>,
}

impl Families {
    fn new(fonts: &FontLibrary) -> Self {
        let mut names = BTreeMap::new();
        let mut first = Vec::new();
        let mut variants = Vec::new();
        let mut equivalent = Vec::with_capacity(fonts.len());
        let mut shared = BTreeMap::new();
        for (id, face) in fonts.iter() {
            let d = face.descriptor();
            let pos = names.entry(d.family.to_ascii_lowercase()).or_insert_with(|| {
                first.push(id);
                first.len() - 1
            });
            if first[*pos] != id {
                variants.push((*pos, id));
            }
            // A later alias with the very same SFNT allocation and face
            // index cannot add coverage. Never use allocation order as a
            // preference, or coalesce potentially different variations.
            let origin = if d.axes.is_empty() {
                *shared.entry((face.bytes().as_ptr(), d.index)).or_insert(id.index())
            } else {
                id.index()
            };
            equivalent.push(origin);
        }
        Self { names, first, variants, equivalent }
    }

    fn choices(&self, fonts: &FontLibrary, request: &Request) -> (Vec<FontId>, bool) {
        let mut best = self.first.clone();
        let rank = |id| fonts.matching().rank(fonts.get(id).unwrap(), request.weight, request.italic);
        for &(pos, id) in &self.variants {
            if rank(id) < rank(best[pos]) {
                best[pos] = id;
            }
        }
        let find = |name: &str| {
            let key = crate::font::instances::first(name).to_ascii_lowercase();
            self.names.get(&key).map(|&i| best[i])
        };
        let primary = find(&request.family);
        let mut named = request.fallback.iter().map(AsRef::as_ref).filter_map(find).peekable();
        let implicit = fonts.fallback().implicit(primary.is_some() || named.peek().is_some());
        let explicit = named.chain(fonts.symbol_family().and_then(find));
        let registered = implicit.then_some(best.iter().copied().filter(|&id| ordinary(fonts, id)));
        let mut seen = vec![false; self.equivalent.len()];
        let mut ids = Vec::with_capacity(best.len());
        let chosen = primary.into_iter().chain(explicit).chain(registered.into_iter().flatten());
        for id in chosen.flat_map(|id| fonts.cut(id)) {
            let index = self.equivalent[id.index()];
            if !seen[index] {
                ids.push(fonts.varied(id, request.weight, request.size.map(f64::from_bits)));
                seen[index] = true;
            }
        }
        (ids, primary.is_none())
    }
}

impl Cache {
    fn wide(&mut self, fonts: &FontLibrary) -> bool {
        // An explicitly requested emphasis face can populate the index
        // even in a small library. Ordinary text still fits inline.
        if self.compact || fonts.len() <= MAX_FONT_STACK && !fonts.sliced() {
            return false;
        }
        if self.families.is_some() {
            return true;
        }
        // A cut can have more files than the inline prefix has places.
        if fonts.sliced() {
            self.families = Some(Families::new(fonts));
            return true;
        }
        // A library with many styles can still have just one family.
        // Keep this path free of heap allocations.
        let mut names = [""; MAX_FONT_STACK];
        let mut n = 0;
        for (_, face) in fonts.iter() {
            let name = face.descriptor().family.as_ref();
            if names[..n].iter().any(|k| k.eq_ignore_ascii_case(name)) {
                continue;
            }
            if n == MAX_FONT_STACK {
                self.families = Some(Families::new(fonts));
                return true;
            }
            names[n] = name;
            n += 1;
        }
        self.compact = true;
        false
    }
}

fn resolve(worker: &mut Typesetter, request: Request) -> Result<Arc<Cascade>> {
    if let Some(result) = worker.cascades.resolved.get(&request) {
        return Ok(result.clone());
    }
    let families = worker.cascades.families.get_or_insert_with(|| Families::new(&worker.fonts));
    let (ids, substituted) = families.choices(&worker.fonts, &request);
    if ids.is_empty() {
        return Err(Error::MissingFont(request.family.to_string()));
    }
    let mut slots = Vec::with_capacity(ids.len());
    for id in &ids {
        let mut face = worker.slot(*id)?;
        face.feat_id = request.features;
        slots.push(face);
    }
    let result = Arc::new(Cascade { ids, slots, substituted, chosen: Default::default() });
    // A long session can see a different family list at every edit.
    // Keep storage bounded even as its styles change.
    let cache = &mut worker.cascades.resolved;
    if cache.len() >= 128 {
        cache.clear();
    }
    cache.insert(request, result.clone());
    Ok(result)
}

/// Standalone clients may supply an entirely different font shorthand
/// for emphasis. Such a face owns its weight, slant, size and fallbacks.
pub(super) struct Variant {
    pub family: Arc<str>,
    pub fallback: Arc<[Arc<str>]>,
    pub weight: u16,
    pub italic: bool,
    pub px: f64,
}

/// Own the four emphasis variants on the caller's stack. This keeps
/// one immutable borrow across measurement, breaking and final ink
/// without borrowing the typesetter while it shapes the paragraph.
#[derive(Default)]
pub(super) struct Stacks {
    pub requested: Option<Arc<[Option<Variant>; 4]>>,
    extended: [Option<Arc<Cascade>>; 4],
    // The same four variants for each named character style.
    more: Vec<[Option<Arc<Cascade>>; 4]>,
}

type Slots<'a> = [FontSpec<'a>; NATIVE_FONT_SLOTS];
type Ids = [[FontId; MAX_FONT_STACK]; 4];

/// All font slots in one slice. The paragraph's own need no allocation.
pub(super) struct Specs<'a> {
    own: Slots<'a>,
    all: Vec<FontSpec<'a>>,
}
impl<'a> std::ops::Deref for Specs<'a> {
    type Target = [FontSpec<'a>];
    fn deref(&self) -> &Self::Target {
        if self.all.is_empty() { &self.own } else { &self.all }
    }
}

pub(super) struct Faces<'a> {
    pub specs: Specs<'a>,
    /// The family's perpendicular distance in ems, before emphasis or fallback.
    pub central_em: f64,
    pub ids: Ids,
    more: Vec<(Ids, Option<u16>, Option<&'a str>)>,
    stacks: &'a Stacks,
    pub substituted: bool,
    pub space: f64,
    /// The space of a text in cells, which the setting for word spaces
    /// leaves as it is.
    pub cell_space: f64,
}

impl crate::ParagraphStyle {
    /// Slots represent author marks. The two high slant slots may
    /// request the upright face when the paragraph is already italic.
    pub(super) fn variant(&self, slot: usize) -> (u16, bool) {
        let emphasized = slot & 2 != 0;
        if self.leans() {
            return (if slot & 1 != 0 { self.text.bold_weight } else { self.text.weight }, !emphasized);
        }
        let strong = slot & 1 != 0 || (emphasized && self.emphasis == crate::Emphasis::Bold);
        let italic = self.text.italic ^ (emphasized && self.emphasis == crate::Emphasis::Italic);
        (if strong { self.text.bold_weight } else { self.text.weight }, italic)
    }
}

/// Whether a face can stand in for others. A family of `fontVariations` has
/// the characters of its base.
fn ordinary(fonts: &FontLibrary, id: FontId) -> bool {
    fonts.get(id).is_some_and(|f| !f.descriptor().family.contains('@'))
}

/// The size of a text, when it takes part in the choice of its faces.
fn optical(fonts: &FontLibrary, size: f64) -> Option<u64> {
    fonts.optical().then_some(size.to_bits())
}

// Allocation-free resolution when every family fits in the inline prefix.
fn stack(
    fonts: &crate::FontLibrary,
    style: &TextStyle,
    weight: u16,
    italic: bool,
    ids: &mut [FontId; MAX_FONT_STACK],
) -> (usize, bool) {
    let px = Some(style.size);
    let primary = fonts.select_at(&style.family, weight, italic, px);
    let select = |family: &str| fonts.select_at(family, weight, italic, px);
    let mut named = style.fallback.iter().map(AsRef::as_ref).filter_map(select).peekable();
    let implicit = fonts.fallback().implicit(primary.is_some() || named.peek().is_some());
    let registered = fonts
        .iter()
        .take(if implicit { fonts.len() } else { 0 })
        .filter(|&(id, _)| ordinary(fonts, id))
        .filter_map(|(_, f)| select(&f.descriptor().family));
    let rest = named.chain(fonts.symbol_family().and_then(select)).chain(registered);
    let mut n = 0;
    for id in primary.into_iter().chain(rest) {
        if !ids[..n].contains(&id) {
            ids[n] = id;
            n += 1;
            if n == ids.len() {
                break;
            }
        }
    }
    (n, primary.is_none())
}

/// The four variants of one text style at each of its sizes.
struct Family<'a> {
    text: &'a TextStyle,
    first: FontId,
    variants: [(u16, bool); 4],
    lang: u32,
    features: u32,
}

impl Family<'_> {
    fn extend(&self, worker: &mut Typesetter, stacks: &mut [Option<Arc<Cascade>>; 4]) -> Result<()> {
        for (extension, (weight, italic)) in stacks.iter_mut().zip(self.variants) {
            let request = Request {
                family: self.text.family.clone(),
                fallback: self.text.fallback.clone(),
                weight,
                italic,
                features: self.features,
                size: optical(&worker.fonts, self.text.size),
            };
            *extension = Some(resolve(worker, request)?);
        }
        Ok(())
    }

    /// Fonts of the four variants when every family fits inline.
    fn compact(&self, worker: &mut Typesetter) -> Result<Arc<Compact>> {
        let style = self.text;
        let size = optical(&worker.fonts, style.size);
        let known = |c: &Compact| {
            c.variants == self.variants
                && c.features == self.features
                && c.size == size
                && c.family == style.family
                && c.fallback == style.fallback
        };
        if let Some(found) = worker.cascades.inline.iter().find(|c| known(c)) {
            return Ok(found.clone());
        }
        let mut new = Compact {
            family: style.family.clone(),
            fallback: style.fallback.clone(),
            variants: self.variants,
            features: self.features,
            size,
            ids: [[self.first; MAX_FONT_STACK]; 4],
            slots: Default::default(),
            counts: [0; 4],
            substituted: false,
        };
        for (slot, (weight, slant)) in self.variants.into_iter().enumerate() {
            let (n, missing) = stack(&worker.fonts, style, weight, slant, &mut new.ids[slot]);
            if n == 0 {
                return Err(Error::MissingFont(style.family.to_string()));
            }
            new.substituted |= missing;
            new.counts[slot] = n;
            for (dest, &id) in new.slots[slot].iter_mut().zip(&new.ids[slot][..n]) {
                *dest = worker.slot(id)?;
                dest.feat_id = self.features;
            }
        }
        let new = Arc::new(new);
        let inline = &mut worker.cascades.inline;
        if inline.len() >= 64 {
            inline.clear();
        }
        inline.push(new.clone());
        Ok(new)
    }

    /// Returns whether any variant falls back to another family.
    fn fill<'a>(
        &self,
        worker: &mut Typesetter,
        stacks: &'a [Option<Arc<Cascade>>; 4],
        specs: &mut Slots<'a>,
        ids: &mut Ids,
    ) -> Result<bool> {
        let style = self.text;
        let compact = if stacks.iter().any(Option::is_none) { Some(self.compact(worker)?) } else { None };
        let mut substituted = compact.as_ref().is_some_and(|c| c.substituted);
        if let Some(c) = &compact {
            *ids = c.ids;
        }
        for (slot, extension) in stacks.iter().enumerate() {
            let base = if let Some(full) = extension {
                substituted |= full.substituted;
                let n = full.ids.len().min(MAX_FONT_STACK);
                ids[slot][..n].copy_from_slice(&full.ids[..n]);
                FontSpec::borrowed(&full.slots, style.size, self.lang)
            } else {
                let c = compact.as_ref().expect("inline fonts");
                FontSpec::new(&c.slots[slot][..c.counts[slot]], style.size, self.lang)
            };
            specs[slot] = base;
            specs[slot + 4] = base.with_size(style.size * 0.583);
            for size_slot in [slot, slot + 4] {
                let scaled = size_slot | usize::from(super::capitals::SMALL);
                specs[scaled] = base.with_size(specs[size_slot].px * super::capitals::RATIO);
            }
        }
        Ok(substituted)
    }
}

impl<'a> Faces<'a> {
    pub fn new(
        worker: &mut Typesetter,
        paragraph: &crate::ParagraphStyle,
        groups: &[crate::style::SlotType<'a>],
        stacks: &'a mut Stacks,
    ) -> Result<Self> {
        let style = &paragraph.text;
        let first =
            worker.fonts.iter().next().map(|(id, _)| id).ok_or_else(|| Error::MissingFont(style.family.to_string()))?;
        let none = [[first; MAX_FONT_STACK]; 4];
        let mut ids = none;
        let lang = worker.registry.intern_language(style.shaping_language());
        let features = worker.intern_features(&style.features);
        let blank = [FontSpec::new(&[], style.size, lang); NATIVE_FONT_SLOTS];
        let mut own = blank;
        let variants = std::array::from_fn(|slot| paragraph.variant(slot));
        let texts = groups
            .iter()
            .map(|g| {
                let mut text = style.clone();
                if let Some(family) = g.style.and_then(|s| s.family.as_ref()) {
                    text.set_family(family);
                }
                if let Some(size) = g.style.and_then(|s| s.size) {
                    text.size = size.pixels(style.size).max(1.);
                }
                text
            })
            .collect::<Vec<_>>();
        let family = Family { text: style, first, variants, lang, features };
        let named = groups
            .iter()
            .zip(&texts)
            .map(|(g, text)| {
                let mut variants = variants;
                // A strong word keeps the strong weight of the text.
                for slot in [0, 2] {
                    variants[slot].0 = g.style.and_then(|s| s.weight).unwrap_or(variants[slot].0);
                }
                let own = g.style.is_some_and(|s| s.family.is_some());
                let features = if own { worker.intern_features(&text.features) } else { features };
                let lang = g.language.map_or(lang, |tag| worker.registry.intern_language(tag));
                Family { text, first, variants, lang, features }
            })
            .collect::<Vec<_>>();
        stacks.more.resize_with(groups.len(), Default::default);
        if worker.cascades.wide(&worker.fonts) {
            family.extend(worker, &mut stacks.extended)?;
            for (family, extension) in named.iter().zip(&mut stacks.more) {
                family.extend(worker, extension)?;
            }
        }
        if let Some(requested) = &stacks.requested {
            for (slot, style) in requested.iter().enumerate() {
                if let Some(style) = style {
                    let request = Request {
                        family: style.family.clone(),
                        fallback: style.fallback.clone(),
                        weight: style.weight,
                        italic: style.italic,
                        features,
                        size: optical(&worker.fonts, style.px),
                    };
                    stacks.extended[slot] = Some(resolve(worker, request)?);
                }
            }
        }
        let stacks = &*stacks;
        let mut substituted = family.fill(worker, &stacks.extended, &mut own, &mut ids)?;
        if let Some(requested) = &stacks.requested {
            for (slot, spec) in own.iter_mut().enumerate() {
                if let Some(face) = &requested[slot & 3] {
                    *spec = spec.with_size(spec.px * face.px / style.size);
                }
            }
        }
        let mut specs = Specs { own, all: vec![] };
        let mut more = vec![];
        if !groups.is_empty() {
            specs.all.extend_from_slice(&own);
        }
        for ((family, extension), g) in named.iter().zip(&stacks.more).zip(groups) {
            let (mut own, mut ids) = (blank, none);
            substituted |= family.fill(worker, extension, &mut own, &mut ids)?;
            specs.all.extend_from_slice(&own);
            more.push((ids, g.style.and_then(|s| s.weight), g.language));
        }
        let m = worker
            .words
            .measure(&mut worker.registry, &specs[0], &[32], false, false)
            .ok_or_else(|| Error::Layout("cannot measure the word space".into()))?;
        let cell_space = m.advance + style.tracking;
        let space = (cell_space + style.word_spacing).max(0.5);
        let central_em = if paragraph.writing.vertical() { worker.fonts.family_center(ids[0][0]) } else { 0. };
        Ok(Self { specs, ids, more, stacks, substituted, space, cell_space, central_em })
    }

    fn group(slot: usize) -> Option<usize> {
        (slot / NATIVE_FONT_SLOTS).checked_sub(1)
    }

    /// The whole cascade of a slot, when it is longer than the inline fonts.
    fn cascade(&self, slot: usize) -> Option<&Cascade> {
        let own = Self::group(slot).map_or(&self.stacks.extended, |i| &self.stacks.more[i]);
        own[slot & 3].as_deref()
    }

    /// The fonts of a slot, in the order of preference.
    pub fn stack(&self, slot: usize) -> &[FontId] {
        let ids = Self::group(slot).map_or(&self.ids, |i| &self.more[i].0);
        self.cascade(slot).map_or(ids[slot & 3].as_slice(), |s| s.ids.as_slice())
    }

    /// The language that a slot shapes its words in.
    pub fn language<'s>(&'s self, style: &'s TextStyle, slot: usize) -> &'s str {
        Self::group(slot).and_then(|i| self.more[i].2).unwrap_or(style.shaping_language())
    }

    /// Weight and slant requested by a slot.
    pub fn variant(&self, style: &crate::ParagraphStyle, slot: usize) -> (u16, bool) {
        if Self::group(slot).is_none()
            && let Some(face) = self.stacks.requested.as_ref().and_then(|v| v[slot & 3].as_ref())
        {
            return (face.weight, face.italic);
        }
        let (weight, italic) = style.variant(slot);
        let own = Self::group(slot).filter(|_| slot & 1 == 0).and_then(|i| self.more[i].1);
        (own.unwrap_or(weight), italic)
    }

    /// Size of the text that a raised run or a small capital belongs to.
    pub fn size(&self, slot: usize) -> f64 {
        self.specs[slot & !12].px
    }

    pub fn choose(&self, worker: &Typesetter, slot: usize, text: &str) -> FontId {
        let find = || self.specs[slot].cluster_face(&worker.registry, text.chars().map(u32::from));
        let mut letters = text.chars();
        let place = match (self.cascade(slot), letters.next(), letters.next()) {
            (Some(cascade), Some(c), None) => {
                *cascade.chosen.lock().unwrap_or_else(PoisonError::into_inner).entry(c).or_insert_with(find)
            }
            _ => find(),
        };
        self.stack(slot)[place]
    }
}
