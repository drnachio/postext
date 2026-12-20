use crate::{Error, FontId, Result, TextStyle, Typesetter};
use postext_measure::{FaceSlot, FontSpec, MAX_FONT_STACK, rich::tokenize::NATIVE_FONT_SLOTS};

/// The first four emphasis slots share the legacy order. The second
/// four use the same faces at the script size. The corresponding
/// synthetic small-cap slots use the same font IDs at 70% size.
/// Keep font handles outside the shaper so snapshots have stable identities.
pub(super) struct Faces {
    pub specs: [FontSpec; NATIVE_FONT_SLOTS],
    pub ids: [[FontId; MAX_FONT_STACK]; 4],
    pub substituted: bool,
    pub space: f64,
}

impl TextStyle {
    /// Requested variant before installed faces or fallback scripts are chosen.
    pub(super) fn variant(&self, slot: usize) -> (u16, bool) {
        (if slot & 1 == 1 { self.bold_weight } else { self.weight }, slot & 2 != 0 || self.italic)
    }
}

// Keep the first distinct match for each fallback. Stop requesting
// families as soon as the shaper's fixed-size stack has been filled.
fn stack(
    fonts: &crate::FontLibrary,
    style: &TextStyle,
    weight: u16,
    italic: bool,
    ids: &mut [FontId; MAX_FONT_STACK],
) -> (usize, bool) {
    let primary = fonts.select(&style.family, weight, italic);
    let explicit = style.fallback.iter().map(AsRef::as_ref);
    let registered = fonts.iter().map(|(_, f)| f.descriptor().family.as_ref());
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

impl Faces {
    pub fn new(worker: &mut Typesetter, style: &TextStyle) -> Result<Self> {
        let first =
            worker.fonts.iter().next().map(|(id, _)| id).ok_or_else(|| Error::MissingFont(style.family.to_string()))?;
        let mut ids = [[first; MAX_FONT_STACK]; 4];
        let lang = worker.registry.intern_language(style.shaping_language());
        let features = worker.intern_features(&style.features);
        let mut specs = [FontSpec::new(&[], style.size, lang); NATIVE_FONT_SLOTS];
        let mut substituted = false;
        for slot in 0..4 {
            let (weight, slant) = style.variant(slot);
            let (n, missing) = stack(&worker.fonts, style, weight, slant, &mut ids[slot]);
            substituted |= missing;
            let mut faces = [FaceSlot::default(); MAX_FONT_STACK];
            for (dest, &id) in faces.iter_mut().zip(&ids[slot][..n]) {
                *dest = worker.slot(id)?;
                dest.feat_id = features;
            }
            specs[slot] = FontSpec::new(&faces[..n], style.size, lang);
            specs[slot + 4] = FontSpec::new(&faces[..n], style.size * 0.583, lang);
            for base in [slot, slot + 4] {
                let scaled = base | usize::from(super::capitals::SMALL);
                specs[scaled] = specs[base];
                specs[scaled].px *= 0.7;
            }
        }
        let m = worker
            .words
            .measure(&mut worker.registry, &specs[0], &[32], false, false)
            .ok_or_else(|| Error::Layout("cannot measure the word space".into()))?;
        let space = (m.advance + style.tracking + style.word_spacing).max(0.5);
        Ok(Self { specs, ids, substituted, space })
    }

    pub fn choose(&self, worker: &Typesetter, slot: usize, text: &str) -> FontId {
        let spec = &self.specs[slot];
        let read = |face: &FaceSlot, c: char| worker.registry.has_glyph(face.font_id, c as u32);
        let ignore = |c: char| matches!(c,'\u{200c}'|'\u{200d}'|'\u{fe00}'..='\u{fe0f}'|'\u{e0100}'..='\u{e01ef}');
        for (i, face) in spec.faces[..spec.face_count as usize].iter().enumerate() {
            if text.chars().all(|c| ignore(c) || read(face, c)) {
                return self.ids[slot & 3][i];
            }
        }
        if let Some(c) = text.chars().next() {
            for (i, face) in spec.faces[..spec.face_count as usize].iter().enumerate() {
                if read(face, c) {
                    return self.ids[slot & 3][i];
                }
            }
        }
        self.ids[slot & 3][0]
    }
}
