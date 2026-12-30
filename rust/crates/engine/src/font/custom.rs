//! What `customFonts` says of the families of a book: which ones it keeps to
//! itself, and the open family that stands in for one without files.
use super::FontLibrary;
use crate::Diagnostic;
use serde_json::Value;
use std::sync::Arc;

impl FontLibrary {
    /// Apply the declarations to the faces of a book. A family without files,
    /// or without italics, takes those of its fallback under its own name.
    pub(crate) fn declare(&mut self, config: &Value, diagnostics: &mut Vec<Diagnostic>) {
        for font in config["customFonts"].as_array().into_iter().flatten() {
            let Some(name) = font["name"].as_str().map(str::trim).filter(|name| !name.is_empty()) else { continue };
            let of = |family: &str, name: &str| family.eq_ignore_ascii_case(name);
            if font["redistributable"] == false
                && self.faces.iter().any(|f| f.descriptor.redistributable && of(&f.descriptor.family, name))
            {
                for face in Arc::make_mut(&mut self.faces).iter_mut().filter(|f| of(&f.descriptor.family, name)) {
                    face.descriptor.redistributable = false;
                }
                self.renew();
            }
            let Some(other) = font["fallback"].as_str().map(str::trim).filter(|other| !of(other, name)) else {
                continue;
            };
            let own: Vec<_> = self.iter().map(|(_, f)| &f.descriptor).filter(|d| of(&d.family, name)).collect();
            let (whole, slanted) = (own.is_empty(), own.iter().any(|d| d.italic));
            let mut stand: Vec<_> = self.iter().map(|(_, f)| f.clone()).collect();
            stand.retain(|f| of(&f.descriptor.family, other) && (whole || !slanted && f.descriptor.italic));
            if whole && !stand.is_empty() {
                let message = format!("no file of the font family \"{name}\": it is set in its fallback, {other}");
                diagnostics.push(Diagnostic::info("fontStandIn", message).with("family", name).with("fallback", other));
            }
            for mut face in stand {
                face.descriptor.family = name.into();
                // A copy may have been used by a previous document already.
                face.ink.take();
                self.push(face);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FontDescriptor;
    use serde_json::json;

    const TEXT: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

    fn library() -> FontLibrary {
        let mut fonts = FontLibrary::new();
        for (family, italic) in [("Open", false), ("Open", true), ("Upright", false)] {
            let mut face = FontDescriptor::new(family).style(400, italic);
            face.redistributable = true;
            fonts.register(face, TEXT).unwrap();
        }
        fonts
    }

    fn faces(fonts: &FontLibrary, name: &str) -> Vec<(bool, bool)> {
        let own = fonts.iter().map(|(_, f)| f.descriptor()).filter(|d| &*d.family == name);
        own.map(|d| (d.italic, d.redistributable)).collect()
    }

    #[test]
    fn a_family_without_files_is_set_in_its_fallback() {
        let mut fonts = library();
        let ink = |fonts: &FontLibrary, name| fonts.get(fonts.select(name, 400, false).unwrap()).unwrap().paint_key();
        let registered = ink(&fonts, "Open");
        let mut told = vec![];
        let config = json!({"customFonts": [
            {"name": "Mine", "redistributable": false, "fallback": "open"},
            {"name": "Upright", "redistributable": false, "fallback": "Open"},
            {"name": "Lost", "fallback": "Nowhere"}, {"name": "Open", "fallback": "Open"},
            null, 3, {"name": null, "fallback": "Open"}, {"name": " ", "fallback": "Open"}, {"name": "Bare"}
        ]});
        fonts.declare(&config, &mut told);
        // The faces of the fallback are open, those of the family are not.
        assert_eq!(faces(&fonts, "Mine"), [(false, true), (true, true)]);
        assert_eq!(faces(&fonts, "Upright"), [(false, false), (true, true)]);
        assert_eq!(faces(&fonts, "Open"), [(false, true), (true, true)]);
        assert_eq!(fonts.len(), 6);
        assert_ne!(ink(&fonts, "Mine"), registered);
        assert_eq!(ink(&fonts, "Open"), registered);
        assert_eq!(told.len(), 1);
        // Without declarations nothing is copied.
        let (one, mut two) = (library(), FontLibrary::new());
        two.add_fallbacks(&one);
        two.declare(&json!({"customFonts": {"name": "Open"}}), &mut told);
        assert!(two.same_catalog(&one));
    }
}
