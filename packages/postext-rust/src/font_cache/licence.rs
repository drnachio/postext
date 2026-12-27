//! Which of the downloaded families a publication can carry.
use super::{CachedFamily, Cut};
use crate::engine::{Document, FontDescriptor};
use std::collections::BTreeSet;

impl CachedFamily {
    /// The descriptor of one of its files. Google Fonts has only families
    /// with an open licence, which a publication can carry. For the others the
    /// record of Fontsource or the file has to name one.
    pub(super) fn descriptor(&self, cut: Cut, bytes: &[u8]) -> FontDescriptor {
        let mut face = FontDescriptor::new(self.name.as_str()).style(cut.0, cut.1);
        face.redistributable = !self.is_fontsource() || self.meta["license"].as_str().is_some_and(open);
        if face.redistributable { face } else { face.with_stated_licence(bytes) }
    }
}

/// Whether every part of an SPDX expression is an open licence.
fn open(licence: &str) -> bool {
    const OPEN: [&str; 9] =
        ["OFL-", "Apache-2.0", "UFL-", "MIT", "BSD-", "CC0-", "CC-BY-4.0", "Unlicense", "Bitstream-Vera"];
    licence.split(" AND ").all(|part| OPEN.iter().any(|known| part.trim().starts_with(known)))
}

/// Families that a book keeps to itself, in lower case.
pub(super) fn closed(doc: &Document) -> BTreeSet<String> {
    let fonts = doc.config()["customFonts"].as_array().into_iter().flatten();
    let fonts = fonts.filter(|font| font["redistributable"] == false).filter_map(|font| font["name"].as_str());
    fonts.map(|name| name.trim().to_lowercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_unknown_licence_is_not_open() {
        for (licence, expected) in [
            ("OFL-1.1", true),
            ("OFL-1.1 AND CC-BY-4.0", true),
            ("CC0-1.0", true),
            ("OFL-1.1 AND Proprietary", false),
            ("CC-BY-NC-4.0", false),
            ("", false),
        ] {
            assert_eq!(open(licence), expected, "{licence}");
        }
        let family = |meta| CachedFamily { name: "Probe".into(), dir: Default::default(), meta };
        let face = |meta| family(meta).descriptor((700, true), b"no font").redistributable;
        assert!(face(json!({"available": true})));
        assert!(!face(json!({"available": true, "files": {}})));
        assert!(face(json!({"available": true, "files": {}, "license": "MIT"})));
    }
}
