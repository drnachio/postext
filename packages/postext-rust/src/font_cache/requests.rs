//! Match a book to its external cache before any directory or service
//! lookup. Keep explicit downloads independent of the bundled library.
use super::{BTreeSet, Cut, Document, FontCache, FontLibrary};
use std::collections::BTreeMap;

fn supplied(doc: &Document, library: &FontLibrary) -> BTreeSet<String> {
    let mut known: BTreeSet<_> = doc.fonts().iter().map(|f| f.family.to_lowercase()).collect();
    known.extend(library.iter().map(|(_, face)| face.descriptor().family.to_lowercase()));
    for font in doc.config()["customFonts"].as_array().into_iter().flatten() {
        if let (Some(name), Some(_)) = (font["name"].as_str(), font["fallback"].as_str()) {
            known.insert(name.trim().to_lowercase());
        }
    }
    known
}

impl FontCache {
    /// Families supplied by neither the document nor the library that a
    /// catalogue may know. Explicit downloads include bundled families too.
    pub fn missing(doc: &Document, library: &FontLibrary) -> Vec<String> {
        let mut known = supplied(doc, library);
        doc.font_families().into_iter().filter(|name| known.insert(name.to_lowercase())).collect()
    }

    /// Weights and slants to look for in each family of a document.
    pub fn cuts(doc: &Document) -> Vec<Cut> {
        doc.font_weights().into_iter().flat_map(|w| [(w, false), (w, true)]).collect()
    }

    /// Families and cuts to look up when composing this book. Leave out
    /// complete bundled families before querying the catalogue. A variable
    /// instance still needs its own file, even at a familiar weight.
    pub fn requests(doc: &Document, library: &FontLibrary) -> BTreeMap<String, BTreeSet<Cut>> {
        let mut known = supplied(doc, library);
        let mut requested = doc.font_requests();
        requested.retain(|name, _| known.insert(name.to_lowercase()));
        #[cfg(feature = "bundled-fonts")]
        if !requested.is_empty()
            && let Ok(bundled) = FontLibrary::bundled()
        {
            let varied = doc.variable_families();
            requested.retain(|name, cuts| {
                varied.contains(&name.to_lowercase())
                    || !cuts.iter().all(|cut| {
                        bundled.iter().any(|(_, face)| {
                            let f = face.descriptor();
                            f.family.eq_ignore_ascii_case(name) && (f.weight, f.italic) == *cut
                        })
                    })
            });
        }
        requested
    }
}

#[cfg(all(test, feature = "bundled-fonts"))]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ordinary_documents_need_no_catalogue_even_with_an_empty_cache() {
        let doc = Document::markdown("# Title\n\nEmphasis in *italics* and **bold**.");
        let library = FontLibrary::new();
        assert_eq!(FontCache::missing(&doc, &library), ["EB Garamond", "Open Sans"]);
        assert!(FontCache::requests(&doc, &library).is_empty());
    }

    #[test]
    fn requested_extra_faces_variable_files_and_external_families_still_reach_the_cache() {
        let asks = |config| {
            let doc = Document::markdown("Text").with_config(config).unwrap();
            FontCache::requests(&doc, &FontLibrary::new())
        };
        let heavy = asks(json!({"bodyText":{"fontWeight":600}}));
        assert!(heavy["EB Garamond"].contains(&(600, false)));
        assert!(heavy["Open Sans"].contains(&(600, true)));
        let script = asks(json!({"headings":{"fontFamily":"Open Sans@wdth=80"}}));
        assert!(script.contains_key("Open Sans"));
        let custom = asks(json!({"bodyText":{"fontFamily":"Local Serif"}}));
        assert!(custom["Local Serif"].contains(&(400, false)));
        let own = asks(json!({"bodyText":{"fontFamily":"Local Serif"},
            "customFonts":[{"name":"Local Serif","fallback":"EB Garamond"}]}));
        assert!(!own.contains_key("Local Serif"));
    }
}
