//! Explicit faces used on both sides of the layout differential.
use postext_engine::{FontDescriptor, FontLibrary, Result};
use std::path::Path;
pub fn fonts() -> Result<FontLibrary> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/postext-cli/fonts");
    let mut fonts = FontLibrary::new();
    for (name, file) in [("EB Garamond", "EBGaramond"), ("Open Sans", "OpenSans")] {
        for (weight, italic) in [(400, false), (400, true), (700, false), (700, true), (600, false)] {
            if name == "EB Garamond" && weight == 600 {
                continue;
            }
            let path = dir.join(format!("{file}-{weight}{}.ttf", if italic { "i" } else { "" }));
            let data = std::fs::read(path).map_err(|e| postext_engine::Error::Resource(e.to_string()))?;
            let mut face = FontDescriptor::new(name).style(weight, italic);
            face.redistributable = true;
            fonts.register(face, data)?;
        }
    }
    Ok(fonts)
}
pub fn px(n: f64) -> i64 {
    (n * 100.0 + 0.5).floor() as i64
}
