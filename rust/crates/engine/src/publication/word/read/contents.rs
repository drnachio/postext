//! Materialize the converted book through the regular project reader.
//! All keys are generated locally. A relationship never supplies a path
//! for writing a chapter or for opening a local file.
use super::{Arc, Document, Error, Import, Index, Picture, Result, Value};
use crate::{
    BlockKind, CONFIG_VERSION, CancellationToken, Chapter, OpenOptions, Parser,
    math::numbering::advance_heading,
    media::{ImageInfo, svg_size},
};
use serde_json::json;
use std::collections::btree_map::Entry;

// Remember the first unused suffix for each literal stem. Imported file
// names (unlike Word resource IDs) treat "title-2" as its own stem.
fn unique(base: String, taken: &mut Index<usize>) -> String {
    let mut i = match taken.entry(base.clone()) {
        Entry::Vacant(slot) => {
            slot.insert(2);
            return base;
        }
        Entry::Occupied(slot) => *slot.get(),
    };
    loop {
        let candidate = format!("{base}-{i}");
        i += 1;
        if let Entry::Vacant(slot) = taken.entry(candidate.clone()) {
            slot.insert(2);
            taken.insert(base, i);
            return candidate;
        }
    }
}

fn slug(name: &str, fallback: &str) -> String {
    let key = Chapter::slug(name);
    if key.is_empty() { fallback.to_owned() } else { key }
}

// Chapter file numbers follow the first numbered H1 in each chapter.
// Unnumbered front matter inherits zero, later unnumbered sections keep
// the last file number. Count all H1s when advancing to the next chapter.
fn chapter_paths(chapters: &mut [Chapter], config: &Value, cancel: &CancellationToken) -> Result<()> {
    let mut parser = Parser::new();
    let mut counters = [0; 6];
    let mut number = 0_u32;
    let mut file_numbers = Vec::with_capacity(chapters.len());
    let mut digits = chapters.len().to_string().len().max(2);
    for (i, c) in chapters.iter().enumerate() {
        cancel.check()?;
        let parsed = parser.read(i, &c.source, config)?;
        let mut first = true;
        for block in parsed.blocks() {
            if let BlockKind::Heading(1) = block.kind
                && advance_heading(&mut counters, 1, block, config)
                && first
            {
                number = counters[0];
                first = false;
            }
        }
        digits = digits.max(number.to_string().len());
        file_numbers.push(number);
    }
    let mut taken = Index::new();
    for (chapter, n) in chapters.iter_mut().zip(file_numbers) {
        let key = unique(format!("{n:0digits$}-{}", slug(&chapter.title, "chapter")), &mut taken);
        chapter.file = format!("chapters/{key}.md").into();
    }
    Ok(())
}

impl Import {
    /// Build a project in memory including the original picture bytes
    /// and editable table cells. Config uses the current Postext schema.
    /// This consumes the imported resources and performs no filesystem I/O.
    pub fn into_document(self, locale: &str, config: Value) -> Result<Document> {
        self.build(None, locale, config, &CancellationToken::new())
    }

    /// Create a named, portable Postext project with canonical chapter
    /// numbers, resource paths, original image bytes and editable tables.
    /// Use the tracking config from [WordDocument::inspect](super::WordDocument::inspect)
    /// to retain imported typography. No fonts or file handles are required.
    pub fn into_project(self, name: &str, locale: &str, config: Value) -> Result<Document> {
        self.into_project_with(name, locale, config, &CancellationToken::new())
    }

    /// Create the same project with cooperative cancellation.
    pub fn into_project_with(
        self,
        name: &str,
        locale: &str,
        config: Value,
        cancel: &CancellationToken,
    ) -> Result<Document> {
        self.build(Some(name), locale, config, cancel)
    }

    fn build(
        mut self,
        named: Option<&str>,
        locale: &str,
        config: Value,
        cancel: &CancellationToken,
    ) -> Result<Document> {
        cancel.check()?;
        if locale.trim().is_empty() || self.chapters.is_empty() {
            return Err(Error::Manifest("a book needs a language and at least one chapter".into()));
        }
        if !config.is_object() {
            return Err(Error::Configuration("expected an object".into()));
        }
        if let Some(name) = named {
            if name.trim().is_empty() {
                return Err(Error::Manifest("a book needs a name".into()));
            }
            chapter_paths(&mut self.chapters, &config, cancel)?;
        }
        let mut files = Index::<Arc<[u8]>>::new();
        let mut taken = Index::new();
        let mut chapters = Vec::with_capacity(self.chapters.len());
        for c in self.chapters {
            cancel.check()?;
            chapters.push(json!({"title": &*c.title, "file": &*c.file}));
            if files.insert(c.file.to_string(), Arc::from(c.source.text().as_bytes())).is_some() {
                return Err(Error::InvalidPath(c.file.to_string()));
            }
        }
        let mut resources = Vec::with_capacity(self.pictures.len() + self.tables.len());
        for (i, picture) in self.pictures.into_iter().enumerate() {
            cancel.check()?;
            let ext = extension(&picture.path);
            let name = if named.is_some() {
                let key = unique(slug(&picture.id, "resource"), &mut taken);
                let suffix = if ext == "jpeg" { "jpg" } else { ext };
                format!("resources/{key}.{suffix}")
            } else {
                format!("resources/image-{}.{ext}", i + 1)
            };
            let mut item = json!({"id":picture.id,"kind":if ext=="svg" {"svg"}else{"bitmap"},
                "typeId":"figure","file":name});
            if named.is_some() {
                picture.describe(&mut item, ext);
            } else if let Some((w, h)) = picture.dimensions() {
                if ext == "svg" {
                    item["width"] = w.into();
                    item["height"] = h.into();
                } else {
                    let resolution =
                        picture.width.filter(|w| *w > 0).map(|size| w as f64 * 914400.0 / size as f64).unwrap_or(96.);
                    item["bitmap"] = json!({"width":w,"height":h,"resolution":resolution,"fileId":name,"format":ext});
                }
            }
            if named.is_none() {
                item["placement"] = json!({"position":"here"});
            }
            if let Some(alt) = picture.alt {
                item[if named.is_some() { "altText" } else { "alt" }] = alt.into();
            }
            if let Some(caption) = picture.caption {
                item["caption"] = caption.into();
            }
            files.insert(name, picture.bytes);
            resources.push(item);
        }
        for table in self.tables {
            cancel.check()?;
            let mut item = json!({"id":table.id,"kind":"table","typeId":"table"});
            if named.is_none() {
                item["placement"] = json!({"position":"here"});
            }
            item["table"] = json!({});
            item["table"]["model"] = table.model;
            if let Some(caption) = table.caption {
                item["caption"] = caption.into();
            }
            resources.push(item);
        }
        let name =
            named.or_else(|| self.title.as_deref().map(str::trim).filter(|s| !s.is_empty())).unwrap_or("Untitled");
        let id = if named.is_some() { slug(name, "bundle") } else { "word-import".to_string() };
        let mut spec =
            json!({"version":2,"id":id,"locale":locale,"name":name,"configVersion":CONFIG_VERSION,"chapters":chapters});
        spec["config"] = config;
        if named.is_none()
            && let Some(author) = self.author
        {
            spec["author"] = author.into();
        }
        if named.is_none() || !resources.is_empty() {
            spec["resources"] = Value::Array(resources);
        }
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
    fn describe(&self, item: &mut Value, ext: &str) {
        if ext == "svg" {
            if let Some((w, h)) = svg_size(&self.bytes) {
                item["width"] = w.into();
                item["height"] = h.into();
            }
        } else if let Some((w, h)) = ImageInfo::read(&self.bytes).and_then(|i| i.pixels) {
            item["width"] = w.into();
            item["height"] = h.into();
            if let Some(res) = self.resolution(w) {
                item["fileResolution"] = res.into();
            }
        }
    }

    /// Horizontal pixels per inch at the imported Word extent. Without
    /// an extent, use the physical density declared by the bitmap.
    pub fn resolution(&self, pixel_width: u32) -> Option<f64> {
        if let Some(width) = self.width.filter(|&n| n > 0 && pixel_width > 0) {
            let ppi = (f64::from(pixel_width) / (width as f64 / 914_400.) * 100.).round() / 100.;
            return (ppi > 0.).then_some(ppi);
        }
        ImageInfo::resolution(&self.bytes).map(|p| p.0)
    }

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
