//! Materialize the converted book through the regular project reader.
//! All keys are generated locally. A relationship never supplies a path
//! for writing a chapter or for opening a local file.
use super::{Arc, Document, Error, Import, Index, Picture, Result, Value};
use crate::{CONFIG_VERSION, OpenOptions};
use serde_json::json;

impl Import {
    /// Build a project in memory including the original picture bytes
    /// and editable table cells. Config uses the current Postext schema.
    /// This consumes the imported resources and performs no filesystem I/O.
    pub fn into_document(self, locale: &str, config: Value) -> Result<Document> {
        if locale.trim().is_empty() || self.chapters.is_empty() {
            return Err(Error::Manifest("a book needs a language and at least one chapter".into()));
        }
        if !config.is_object() {
            return Err(Error::Configuration("expected an object".into()));
        }
        let mut files = Index::<Arc<[u8]>>::new();
        let mut chapters = Vec::with_capacity(self.chapters.len());
        for c in self.chapters {
            chapters.push(json!({"title": &*c.title, "file": &*c.file}));
            if files.insert(c.file.to_string(), Arc::from(c.source.text().as_bytes())).is_some() {
                return Err(Error::InvalidPath(c.file.to_string()));
            }
        }
        let mut resources = Vec::with_capacity(self.pictures.len() + self.tables.len());
        for (i, picture) in self.pictures.into_iter().enumerate() {
            let ext = extension(&picture.path);
            let name = format!("resources/image-{}.{ext}", i + 1);
            let mut item = json!({"id":picture.id,"kind":if ext=="svg" {"svg"}else{"bitmap"},
                "typeId":"figure","file":name,"placement":{"position":"here"}});
            if let Some((w, h)) = picture.dimensions() {
                if ext == "svg" {
                    item["width"] = w.into();
                    item["height"] = h.into();
                } else {
                    let resolution =
                        picture.width.filter(|w| *w > 0).map(|size| w as f64 * 914400.0 / size as f64).unwrap_or(96.);
                    item["bitmap"] = json!({"width":w,"height":h,"resolution":resolution,"fileId":name,"format":ext});
                }
            }
            if let Some(alt) = picture.alt {
                item["alt"] = alt.into();
            }
            if let Some(caption) = picture.caption {
                item["caption"] = caption.into();
            }
            files.insert(name, picture.bytes);
            resources.push(item);
        }
        for table in self.tables {
            let mut item = json!({"id":table.id,"kind":"table","typeId":"table","placement":{"position":"here"}});
            item["table"] = json!({});
            item["table"]["model"] = table.model;
            if let Some(caption) = table.caption {
                item["caption"] = caption.into();
            }
            resources.push(item);
        }
        let name = self.title.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Untitled");
        let mut spec = json!({"version":2,"id":"word-import","locale":locale,"name":name,"configVersion":CONFIG_VERSION,"chapters":chapters});
        spec["config"] = config;
        if let Some(author) = self.author {
            spec["author"] = author.into();
        }
        spec["resources"] = Value::Array(resources);
        let bytes = serde_json::to_vec(&spec).map_err(|e| Error::Manifest(e.to_string()))?;
        if files.insert("preset.json".into(), bytes.into()).is_some() {
            return Err(Error::InvalidPath("preset.json".into()));
        }
        OpenOptions::default().from_provider(Arc::new(files))
    }
}
pub(super) fn extension(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpeg",
        "gif" => "gif",
        "webp" => "webp",
        "svg" => "svg",
        _ => "bin",
    }
}
impl Picture {
    /// Encoded dimensions obtained from the same header reader as
    /// preflight, otherwise the placed size expressed at 96 dpi.
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        if let Some(size) = crate::media::ImageInfo::read(&self.bytes).and_then(|i| i.pixels) {
            return Some(size);
        }
        let at_96 = |n: u64| (n as f64 / 9525.).round().clamp(1., u32::MAX as f64) as u32;
        Some((at_96(self.width.filter(|n| *n > 0)?), at_96(self.height.filter(|n| *n > 0)?)))
    }
}
