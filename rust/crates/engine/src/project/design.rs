//! Set a book with the design of another for one build.
use super::{Arc, BTreeMap, Document, Files, FontVariant, ResourceProvider, Result, array};
use crate::designs::{DesignFile, DesignPart};

/// Files of a design beside those of the book. A save does not list them.
struct Layer {
    book: Arc<Files>,
    files: BTreeMap<String, Arc<[u8]>>,
}

impl ResourceProvider for Layer {
    fn read(&self, path: &str) -> Result<Arc<[u8]>> {
        self.files.get(path).map_or_else(|| self.book.read(path), |data| Ok(data.clone()))
    }

    fn file_size(&self, path: &str) -> Result<Option<usize>> {
        self.files.get(path).map_or_else(|| self.book.size(path), |data| Ok(Some(data.len())))
    }

    fn paths(&self) -> Result<Vec<String>> {
        Ok(self.book.paths()?.into_iter().collect())
    }
}

/// Where a file of the design is read. Its `fonts/a.ttf` is not that of
/// the book.
fn moved(name: &str) -> String {
    format!("design/{name}")
}

impl Document {
    /// Set the book with a design, or with some of its parts. The fonts and
    /// colour profiles of the design come with it. As with
    /// [Document::with_config], a save keeps the design of the project.
    pub fn with_design(&self, file: &DesignFile, parts: Option<&[DesignPart]>) -> Result<Self> {
        let mut design = file.design.clone();
        let families = design.config.get_mut("customFonts").and_then(|v| v.as_array_mut());
        for variant in families.into_iter().flatten().filter_map(|f| f["variants"].as_array_mut()).flatten() {
            if let Some(name) = variant["fileId"].as_str().map(moved) {
                variant["fileId"] = name.into();
            }
        }
        for path in ["/print/customProfile", "/print/imageColor/assignedRgbProfile"] {
            if let Some(profile) = design.config.pointer_mut(path)
                && let Some(name) = profile["fileId"].as_str().map(moved)
            {
                profile["fileId"] = name.into();
            }
        }
        let mut doc = self.with_config(design.apply(self.config(), parts))?;
        let project = Arc::make_mut(&mut doc.project);
        // A family of the design takes the place of that of the book.
        let mut added = Vec::new();
        for family in array(&project.config["customFonts"]) {
            for variant in array(&family["variants"]) {
                let Some(name) = variant["fileId"].as_str().filter(|name| name.starts_with("design/")) else {
                    continue;
                };
                added.push(FontVariant {
                    family: family["name"].as_str().unwrap_or_default().into(),
                    weight: variant["weight"].as_u64().map_or(400, |n| n.min(1000) as u16),
                    italic: variant["style"] == "italic",
                    file: name.into(),
                    redistributable: family["redistributable"] != false,
                    fallback: family["fallback"].as_str().map(Into::into),
                });
            }
        }
        project.fonts.retain(|font| added.iter().all(|new| new.family != font.family));
        project.fonts.extend(added);
        project.project_fonts = Default::default();
        let files = file.files.iter().map(|(name, data)| (moved(name), data.clone())).collect();
        project.files = Arc::new(Files::new(Arc::new(Layer { book: project.files.clone(), files }), project.limits));
        Ok(doc)
    }
}
