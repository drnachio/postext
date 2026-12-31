//! The document of a cover. It has the fonts, resources and metadata of its
//! book and the pictures that the cover draws.
use super::over::layered;
use super::{Arc, Chapter, Document, Resource, Result};
use serde_json::Value;

impl Document {
    pub(crate) fn for_cover(
        &self,
        markdown: String,
        config: Value,
        metadata: Value,
        pictures: Vec<(Value, String)>,
    ) -> Result<Self> {
        let doc = self.with_config(config)?;
        let mut project = Arc::unwrap_or_clone(doc.project);
        let mut files = Vec::new();
        #[cfg(feature = "raster")]
        project.svg_text_files.take();
        for (spec, svg) in pictures {
            let name = spec["svg"]["fileId"].as_str().unwrap_or_default().to_owned();
            files.push((name, Arc::from(svg.into_bytes())));
            let id = spec["id"].as_str().unwrap_or_default().to_owned();
            let resource = Resource { spec, codes: None };
            let resources = Arc::make_mut(&mut project.resources);
            if let Some(at) = project.resource_map.get(&id) {
                resources[*at] = resource;
            } else {
                project.resource_map.insert(id, resources.len());
                resources.push(resource);
            }
        }
        project.files = layered(&project, files);
        project.retained = Arc::default();
        project.overlays.clear();
        project.originals = None;
        project.synthetic = true;
        let out = Self::assemble(project, vec![Chapter::new("cover.md", "", markdown)]);
        if metadata.as_object().is_some_and(|fields| !fields.is_empty()) {
            return out.with_chapter_metadata(0, metadata);
        }
        Ok(out)
    }
}
