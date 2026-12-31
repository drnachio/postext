use crate::{Engine, FontDescriptor, FontLibrary, Result};
use std::sync::OnceLock;

fn library() -> Result<FontLibrary> {
    let mut fonts = FontLibrary::new();
    macro_rules! family{
        ($label:literal,$file:literal, $(($weight:literal,$italic:literal,$suffix:literal)),+)=>{
            $(
                let mut descriptor=FontDescriptor::new($label).style($weight,$italic);
                descriptor.redistributable=true;
                let data:&[u8]=include_bytes!(concat!("../../../../../packages/postext-cli/fonts/",$file,"-",stringify!($weight),$suffix,".ttf"));
                fonts.register(descriptor,data)?;
            )+
        };
    }
    family!("EB Garamond", "EBGaramond", (400, false, ""), (400, true, "i"), (700, false, ""), (700, true, "i"));
    family!(
        "Open Sans",
        "OpenSans",
        (400, false, ""),
        (400, true, "i"),
        (700, false, ""),
        (700, true, "i"),
        (600, false, "")
    );
    Ok(fonts)
}

impl FontLibrary {
    /// EB Garamond and Open Sans in the same order as the command line.
    /// The standard faces share immutable storage. Registration is local
    /// to the returned library. Include the two SIL Open Font License files
    /// when redistributing the embedded fonts with an application.
    pub fn bundled() -> Result<Self> {
        static FACES: OnceLock<Result<FontLibrary>> = OnceLock::new();
        FACES.get_or_init(library).clone()
    }
}
impl Engine {
    /// Fill gaps in the host registry with the standard families for
    /// one document. If an absent private family names a registered
    /// replacement, keep the name free for that replacement. An implicit
    /// family of the same name must not shadow it during composition.
    /// Call on a clone to keep the application's original registry.
    pub fn add_bundled_fallbacks(&mut self, document: &crate::Document) -> Result<()> {
        let standard = FontLibrary::bundled()?;
        let mut reserved = std::collections::BTreeSet::new();
        for entry in document.config()["customFonts"].as_array().into_iter().flatten() {
            if entry["redistributable"] != false {
                continue;
            }
            let (Some(name), Some(other)) = (entry["name"].as_str(), entry["fallback"].as_str()) else {
                continue;
            };
            let name = name.trim();
            if !standard.family(name).is_empty()
                && self.fonts().family(name).is_empty()
                && !self.fonts().family(other.trim()).is_empty()
            {
                reserved.insert(name.to_ascii_lowercase());
            }
        }
        if reserved.is_empty() {
            self.add_font_fallbacks(&standard);
        } else {
            let mut remaining = FontLibrary::new();
            for (_, face) in standard.iter() {
                if !reserved.contains(&face.descriptor.family.to_ascii_lowercase()) {
                    remaining.push(face.clone());
                }
            }
            self.add_font_fallbacks(&remaining);
        }
        Ok(())
    }

    /// Create an offline engine with the bundled faces. This does not open
    /// any operating-system font directories. See [FontLibrary::bundled].
    pub fn with_bundled_fonts() -> Result<Self> {
        Ok(Self::with_fonts(FontLibrary::bundled()?))
    }
}
