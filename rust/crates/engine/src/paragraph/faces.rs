use crate::{Error, FontId, FontLibrary, Result, TextStyle, Typesetter};
use postext_measure::{FaceSlot, FontSpec, MAX_FONT_STACK, rich::tokenize::NATIVE_FONT_SLOTS};
use std::collections::BTreeMap;
use std::sync::Arc;

/// One handle per requested style, shared across every size. Registry
/// handles are local to the typesetter. A fresh worker starts empty.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Request {
    family: Arc<str>,
    fallback: Arc<[Arc<str>]>,
    weight: u16,
    italic: bool,
    features: u32,
}

pub(super) struct Cascade {
    ids: Vec<FontId>,
    slots: Vec<FaceSlot>,
    substituted: bool,
}

#[derive(Default)]
pub(crate) struct Cache {
    pub(super) scripts: super::script::Probes,
    families: Option<Families>,
    compact: bool,
    resolved: BTreeMap<Request, Arc<Cascade>>,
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
        let rank = |id| fonts.matching().rank(fonts.get(id).unwrap().descriptor(), request.weight, request.italic);
        for &(pos, id) in &self.variants {
            if rank(id) < rank(best[pos]) {
                best[pos] = id;
            }
        }
        let find = |name: &str| {
            let key = name.trim().trim_matches(['\'', '"']).to_ascii_lowercase();
            self.names.get(&key).map(|&i| best[i])
        };
        let primary = find(&request.family);
        let explicit = request.fallback.iter().map(AsRef::as_ref).chain(fonts.symbol_family()).filter_map(find);
        let registered = (fonts.fallback() == crate::FontFallback::Registered).then_some(best.iter().copied());
        let mut seen = vec![false; self.equivalent.len()];
        let mut ids = Vec::with_capacity(best.len());
        for id in primary.into_iter().chain(explicit).chain(registered.into_iter().flatten()) {
            let index = self.equivalent[id.index()];
            if !seen[index] {
                ids.push(id);
                seen[index] = true;
            }
        }
        (ids, primary.is_none())
    }
}

impl Cache {
    fn wide(&mut self, fonts: &FontLibrary) -> bool {
        if fonts.len() <= MAX_FONT_STACK || self.compact {
            return false;
        }
        if self.families.is_some() {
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
    let families = worker.cascades.families.as_ref().expect("wide font library");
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
    let result = Arc::new(Cascade { ids, slots, substituted });
    // A long session can see a different family list at every edit.
    // Keep storage bounded even as its styles change.
    let cache = &mut worker.cascades.resolved;
    if cache.len() >= 128 {
        cache.clear();
    }
    cache.insert(request, result.clone());
    Ok(result)
}

/// Own the four emphasis variants on the caller's stack. This keeps
/// one immutable borrow across measurement, breaking and final ink
/// without borrowing the typesetter while it shapes the paragraph.
#[derive(Default)]
pub(super) struct Stacks {
    extended: [Option<Arc<Cascade>>; 4],
}

pub(super) struct Faces<'a> {
    pub specs: [FontSpec<'a>; NATIVE_FONT_SLOTS],
    /// The family's perpendicular distance in ems, before emphasis or fallback.
    pub central_em: f64,
    pub ids: [[FontId; MAX_FONT_STACK]; 4],
    stacks: &'a Stacks,
    pub substituted: bool,
    pub space: f64,
}

impl TextStyle {
    /// Requested variant before installed faces or fallback scripts are chosen.
    pub(super) fn variant(&self, slot: usize) -> (u16, bool) {
        (if slot & 1 == 1 { self.bold_weight } else { self.weight }, slot & 2 != 0 || self.italic)
    }
}

// Allocation-free resolution when every family fits in the inline prefix.
fn stack(
    fonts: &crate::FontLibrary,
    style: &TextStyle,
    weight: u16,
    italic: bool,
    ids: &mut [FontId; MAX_FONT_STACK],
) -> (usize, bool) {
    let primary = fonts.select(&style.family, weight, italic);
    let explicit = style.fallback.iter().map(AsRef::as_ref).chain(fonts.symbol_family());
    let implicit = if fonts.fallback() == crate::FontFallback::Registered { fonts.len() } else { 0 };
    let registered = fonts.iter().take(implicit).map(|(_, f)| f.descriptor().family.as_ref());
    let rest = explicit.chain(registered).filter_map(|family| fonts.select(family, weight, italic));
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

impl<'a> Faces<'a> {
    pub fn new(worker: &mut Typesetter, paragraph: &crate::ParagraphStyle, stacks: &'a mut Stacks) -> Result<Self> {
        let style = &paragraph.text;
        let first =
            worker.fonts.iter().next().map(|(id, _)| id).ok_or_else(|| Error::MissingFont(style.family.to_string()))?;
        let mut ids = [[first; MAX_FONT_STACK]; 4];
        let lang = worker.registry.intern_language(style.shaping_language());
        let features = worker.intern_features(&style.features);
        let mut specs = [FontSpec::new(&[], style.size, lang); NATIVE_FONT_SLOTS];
        let mut substituted = false;
        let wide = worker.cascades.wide(&worker.fonts);
        if wide {
            for (slot, extension) in stacks.extended.iter_mut().enumerate() {
                let (weight, slant) = style.variant(slot);
                let request = Request {
                    family: style.family.clone(),
                    fallback: style.fallback.clone(),
                    weight,
                    italic: slant,
                    features,
                };
                *extension = Some(resolve(worker, request)?);
            }
        }
        for (slot, extension) in stacks.extended.iter().enumerate() {
            let base = if let Some(full) = extension {
                substituted |= full.substituted;
                let n = full.ids.len().min(MAX_FONT_STACK);
                ids[slot][..n].copy_from_slice(&full.ids[..n]);
                FontSpec::borrowed(&full.slots, style.size, lang)
            } else {
                let (weight, slant) = style.variant(slot);
                let (n, missing) = stack(&worker.fonts, style, weight, slant, &mut ids[slot]);
                if n == 0 {
                    return Err(Error::MissingFont(style.family.to_string()));
                }
                substituted |= missing;
                let mut faces = [FaceSlot::default(); MAX_FONT_STACK];
                for (dest, &id) in faces.iter_mut().zip(&ids[slot][..n]) {
                    *dest = worker.slot(id)?;
                    dest.feat_id = features;
                }
                FontSpec::new(&faces[..n], style.size, lang)
            };
            specs[slot] = base;
            specs[slot + 4] = base.with_size(style.size * 0.583);
            for size_slot in [slot, slot + 4] {
                let scaled = size_slot | usize::from(super::capitals::SMALL);
                specs[scaled] = base.with_size(specs[size_slot].px * 0.7);
            }
        }
        let m = worker
            .words
            .measure(&mut worker.registry, &specs[0], &[32], false, false)
            .ok_or_else(|| Error::Layout("cannot measure the word space".into()))?;
        let space = (m.advance + style.tracking + style.word_spacing).max(0.5);
        let central_em = if paragraph.writing.vertical() {
            // Match the regular family measurement of 中. Resolve it once
            // per paragraph, even when the first run uses a different face.
            let fonts = &worker.fonts;
            let base = fonts.get(ids[0][0]).expect("resolved face");
            let d = base.descriptor();
            let regular = if d.weight == 400 && !d.italic {
                base
            } else {
                fonts.select(&d.family, 400, false).and_then(|id| fonts.get(id)).unwrap_or(base)
            };
            regular.central_baseline()
        } else {
            0.
        };
        Ok(Self { specs, ids, stacks, substituted, space, central_em })
    }

    pub fn choose(&self, worker: &Typesetter, slot: usize, text: &str) -> FontId {
        let spec = &self.specs[slot];
        let ids = self.stacks.extended[slot & 3].as_ref().map_or(self.ids[slot & 3].as_slice(), |s| s.ids.as_slice());
        ids[spec.cluster_face(&worker.registry, text.chars().map(u32::from))]
    }
}
