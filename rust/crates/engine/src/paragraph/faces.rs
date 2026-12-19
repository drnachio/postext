use crate::{Error, FontId, Result, TextStyle, Typesetter};
use postext_measure::{FaceSlot, FontSpec, MAX_FONT_STACK};

/// The first four emphasis slots share the legacy order. The second
/// four use the same faces at the script size.
/// Keep font handles outside the shaper so snapshots have stable identities.
pub(super) struct Faces {
    pub specs: [FontSpec; 8],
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

impl Faces {
    pub fn new(worker: &mut Typesetter, style: &TextStyle) -> Result<Self> {
        let first =
            worker.fonts.iter().next().map(|(id, _)| id).ok_or_else(|| Error::MissingFont(style.family.to_string()))?;
        let mut ids = [[first; MAX_FONT_STACK]; 4];
        let lang = worker.registry.intern_language(style.shaping_language());
        let features = worker.intern_features(&style.features);
        let mut specs = [FontSpec::new(&[], style.size, lang); 8];
        let mut substituted = false;
        for slot in 0..4 {
            let (weight, slant) = style.variant(slot);
            let mut n = 0;
            let mut push = |id: FontId| {
                if n < MAX_FONT_STACK && !ids[slot][..n].contains(&id) {
                    ids[slot][n] = id;
                    n += 1;
                }
            };
            if let Some(id) = worker.fonts.select(&style.family, weight, slant) {
                push(id)
            } else {
                substituted = true
            }
            for family in style.fallback.iter() {
                if let Some(id) = worker.fonts.select(family, weight, slant) {
                    push(id)
                }
            }
            for (_, face) in worker.fonts.iter() {
                if let Some(id) = worker.fonts.select(&face.descriptor().family, weight, slant) {
                    push(id)
                }
            }
            let mut faces = [FaceSlot::default(); MAX_FONT_STACK];
            for (dest, &id) in faces.iter_mut().zip(&ids[slot][..n]) {
                *dest = worker.slot(id)?;
                dest.feat_id = features;
            }
            specs[slot] = FontSpec::new(&faces[..n], style.size, lang);
            specs[slot + 4] = FontSpec::new(&faces[..n], style.size * 0.583, lang);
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
