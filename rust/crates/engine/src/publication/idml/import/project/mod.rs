//! Adopt a converted book with the same stable paths as the bundle
//! writer. No intermediate ZIP or JSON representation of the book.
mod defaults;
use super::Book;
use crate::{
    CONFIG_VERSION, CancellationToken, Chapter, Document, Error, OpenOptions, Result,
    publication::names::{Ids, chapter_paths, slug},
};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

struct Assets {
    stored: IndexMap<String, Arc<[u8]>>,
    files: BTreeMap<String, Arc<[u8]>>,
    resources: Ids,
    faces: Ids,
}
impl Assets {
    fn link(&mut self, spec: &Value, path: String) -> Result<Value> {
        let id = key(spec, "fileId")?;
        let data = self.stored.get(id).ok_or_else(|| Error::Resource(format!("Missing imported file {id}")))?;
        if self.files.insert(path.clone(), data.clone()).is_some() {
            return Err(Error::InvalidPath(path));
        }
        Ok(path.into())
    }
    fn resource(&mut self, mut spec: Value) -> Result<Value> {
        let item = spec.as_object_mut().ok_or_else(|| Error::Manifest("Expected an imported resource".into()))?;
        item.remove("createdAt");
        item.remove("updatedAt");
        let bitmap = item.remove("bitmap");
        let svg = item.remove("svg");
        let (source, ext) = match (key(&spec, "kind")?, bitmap.as_ref(), svg.as_ref()) {
            ("table", None, None) => return Ok(spec),
            ("bitmap", Some(image), None) => {
                let ext = match key(image, "format")? {
                    "jpeg" => "jpg",
                    fmt @ ("gif" | "webp" | "png") => fmt,
                    fmt => return Err(Error::Unsupported(format!("Imported bitmap format {fmt}"))),
                };
                (image, ext)
            }
            ("svg", None, Some(image)) => (image, "svg"),
            (kind, _, _) => return Err(Error::Manifest(format!("Invalid imported resource {kind}"))),
        };
        let name = self.resources.take(&slug(key(&spec, "id")?, "resource"));
        spec["file"] = self.link(source, format!("resources/{name}.{ext}"))?;
        for field in ["width", "height", "resolution", "fileResolution"] {
            if source[field].as_f64().is_some_and(|v| v != 0.) {
                spec[field] = source[field].clone()
            }
        }
        Ok(spec)
    }
    fn fonts(&mut self, families: Value, cancel: &CancellationToken) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        let families =
            families.as_array().ok_or_else(|| Error::Configuration("Expected custom font families".into()))?;
        for family in families {
            let name = key(family, "name")?;
            let mut variants = Vec::new();
            if family["redistributable"] == false {
                return Err(Error::InvalidFont(format!("Font family {name} cannot be redistributed")));
            }
            let faces =
                family["variants"].as_array().ok_or_else(|| Error::InvalidFont(format!("Missing faces for {name}")))?;
            for v in faces {
                cancel.check()?;
                let format = key(v, "format")?;
                if !matches!(format, "ttf" | "otf" | "woff2") {
                    return Err(Error::InvalidFont(format!("Unsupported font format {format}")));
                }
                let weight = v["weight"].as_u64().ok_or_else(|| Error::InvalidFont("Expected a font weight".into()))?;
                let style = key(v, "style")?;
                let file = v["fileName"].as_str().unwrap_or_default();
                let stem = file.rsplit_once('.').filter(|(_, end)| !end.is_empty()).map_or(file, |(s, _)| s);
                let mut base = Chapter::slug(stem);
                if base.is_empty() {
                    base = slug(&format!("{name}-{weight}-{style}"), "font")
                }
                let prefix = self.faces.take(&base);
                let path = self.link(v, format!("fonts/{prefix}.{format}"))?;
                variants.push(json!({"weight":weight,"style":style,"file":path}));
            }
            let fallback = family["fallback"].as_str().filter(|s| !s.is_empty());
            if !variants.is_empty() || fallback.is_some() {
                let mut f = json!({"name":name,"variants":variants});
                if let Some(s) = fallback {
                    f["fallback"] = json!(s)
                }
                out.push(f)
            }
        }
        Ok(out)
    }
}
fn key<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().filter(|s| !s.is_empty()).ok_or_else(|| Error::Manifest(format!("Missing imported {k}")))
}
impl Book {
    /// Adopt this conversion as an editable Postext project. Use
    /// [Document::to_bundle] only when a portable ZIP is needed.
    /// Inspect the report and missing links before consuming the book.
    pub fn into_project(self) -> Result<Document> {
        self.into_project_with(&OpenOptions::default(), &CancellationToken::new())
    }
    /// Adopt this book using the caller's edition selection, byte limits
    /// and cancellation token. The result shares asset buffers and uses
    /// the normal project resolver and version checks. Missing imported
    /// payloads, invalid paths and font restrictions abort the conversion.
    pub fn into_project_with(self, options: &OpenOptions, cancel: &CancellationToken) -> Result<Document> {
        cancel.check()?;
        if self.chapters.is_empty() || self.name.trim().is_empty() || self.locale.trim().is_empty() {
            return Err(Error::Manifest("A project needs a title, locale and at least one chapter".into()));
        }
        let mut chapters = Vec::with_capacity(self.chapters.len());
        for (i, c) in self.chapters.into_iter().enumerate() {
            cancel.check()?;
            let title = if c.title.is_empty() { Chapter::title_from(&c.markdown, i + 1) } else { c.title };
            chapters.push(Chapter::new("", title, c.markdown));
        }
        let mut config = Value::Object(self.config);
        chapter_paths(&mut chapters, &config, cancel)?;
        let mut assets =
            Assets { stored: self.files, files: BTreeMap::new(), resources: Ids::default(), faces: Ids::default() };
        let mut resources = Vec::with_capacity(self.resources.len());
        for spec in self.resources {
            cancel.check()?;
            resources.push(assets.resource(spec)?)
        }
        let mut manifest = json!({"version":2,"configVersion":CONFIG_VERSION,"id":slug(&self.name,"bundle"),"name":self.name,"locale":self.locale});
        manifest["chapters"] =
            Value::Array(chapters.iter().map(|c| json!({"title":&*c.title,"file":&*c.file})).collect());
        if let Some(custom) = config.as_object_mut().and_then(|v| v.remove("customFonts")) {
            let fonts = assets.fonts(custom, cancel)?;
            if !fonts.is_empty() {
                manifest["fonts"] = Value::Array(fonts)
            }
        }
        if !resources.is_empty() {
            manifest["resources"] = Value::Array(resources)
        }
        defaults::compact(&mut config);
        manifest["config"] = config;
        options.import_parts(manifest, chapters, assets.files, cancel)
    }
}
