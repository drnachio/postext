use super::LetterOptions;
use crate::{Error, FontId, Result, Typesetter};
use postext_measure::FontSpec;

pub(super) struct Faces {
    pub fonts: [FontSpec<'static>; 8],
    pub ids: [FontId; 4],
    pub space: f64,
}
impl Faces {
    pub fn new(worker: &mut Typesetter, options: LetterOptions<'_>) -> Result<Self> {
        let style = options.style;
        if !(0.01..=1e6).contains(&style.size) || !(0.01..=1e6).contains(&(style.line_height * style.size)) {
            return Err(Error::Layout("invalid lettering size".into()));
        }
        let language = options.language.map_or(0, |tag| worker.registry.intern_language(tag));
        let mut fonts = [FontSpec::new(&[], style.size, language); 8];
        let mut ids = [FontId(0); 4];
        for i in 0..4 {
            let weight = if i & 1 != 0 { style.weight.max(700) } else { style.weight };
            let italic = style.italic.unwrap_or(false) ^ (i & 2 != 0);
            let id = worker
                .fonts
                .select_at(&style.family, weight, italic, Some(style.size))
                .ok_or_else(|| Error::MissingFont(style.family.to_string()))?;
            ids[i] = id;
            let face = worker.slot(id)?;
            fonts[i] = FontSpec::new(&[face], style.size, language);
            fonts[i + 4] = fonts[i].with_size(style.size * 0.583);
        }
        let space = worker
            .words
            .measure(&mut worker.registry, &fonts[0], &[32], false, false)
            .ok_or_else(|| Error::Layout("missing lettering space".into()))?
            .advance;
        Ok(Self { fonts, ids, space })
    }
}
