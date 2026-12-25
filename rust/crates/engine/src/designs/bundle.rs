//! Design files: a `.postext` archive with a design and no chapters.
use super::{Design, DesignPart, list, without_own};
use crate::project::{CONFIG_VERSION, Chapter, Document, OpenOptions};
use crate::{Error, Result};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A design with the files that it needs.
#[derive(Clone, Debug)]
pub struct DesignFile {
    /// Its name in the language asked for.
    pub name: String,
    /// The parts and their settings. The files have their path in `files`.
    pub design: Design,
    /// Fonts and colour profiles.
    pub files: BTreeMap<String, Arc<[u8]>>,
    /// Whether the archive was a book and its whole design was taken.
    pub from_book: bool,
    /// What the file left out: fonts that may not travel, for example.
    pub warnings: Vec<String>,
}

impl DesignFile {
    /// Take some parts of the design of a book, with their files.
    pub fn of(book: &Document, parts: &[DesignPart]) -> Result<Self> {
        let config = book.config();
        let mut design = Design::extract(&without_own(config), parts);
        drop_defaults(&mut design.config, book);
        let mut files = BTreeMap::new();
        let mut warnings = Vec::new();
        if let Some(families) = design.config.get_mut("customFonts").and_then(Value::as_array_mut) {
            families.retain_mut(|family| {
                if family["redistributable"] != false {
                    return true;
                }
                let name = family["name"].as_str().unwrap_or_default();
                warnings.push(format!("{name}: font files left out (the family is not redistributable)"));
                family["variants"] = json!([]);
                family["fallback"].is_string()
            });
        }
        for name in design.files() {
            files.insert(name.to_owned(), book.file(name)?);
        }
        Ok(Self { name: book.name().to_owned(), design, files, from_book: true, warnings })
    }

    /// Read a design file, or the whole design of a book.
    pub fn open(bytes: Arc<[u8]>, locale: Option<&str>) -> Result<Self> {
        let options = OpenOptions { locale: locale.map(Into::into), base: Some(json!({})), ..OpenOptions::default() };
        let doc = options.open(bytes)?;
        let marker = &doc.manifest()["design"];
        if marker.is_null() {
            return Self::of(&doc, DesignPart::ALL);
        }
        let thumbnail = doc.manifest()["thumbnail"].as_str();
        for name in doc.file_names()? {
            let known = name == "preset.json" || Some(name.as_str()) == thumbnail;
            if !known && !name.starts_with("fonts/") && !name.starts_with("profiles/") {
                return Err(Error::Archive(format!("a design file holds fonts and profiles only, not {name}")));
            }
        }
        let mut parts: Vec<_> =
            list(marker, "parts").iter().filter_map(|name| DesignPart::parse(name.as_str()?)).collect();
        if parts.is_empty() {
            return Err(Error::Manifest("the design file names no part".into()));
        }
        // The rules of composition were in the text part before 1.80.
        let composition = Design::extract(doc.config(), &[DesignPart::Composition]);
        if parts.contains(&DesignPart::Text) && composition.config.as_object().is_some_and(|c| !c.is_empty()) {
            parts.push(DesignPart::Composition);
        }
        Ok(Self { from_book: false, ..Self::of(&doc, &parts)? })
    }

    /// Write the file. The same design always gives the same bytes. The
    /// identifier is made of the name when there is none.
    pub fn to_bundle(&self, id: Option<&str>, description: Option<&str>, locale: Option<&str>) -> Result<Vec<u8>> {
        let mut files: BTreeMap<String, Arc<[u8]>> = BTreeMap::new();
        // Two files with one name keep apart by a number.
        let mut taken = BTreeSet::new();
        let mut store = |id: &str, folder: &str, name: &str, ext: &str| -> Option<String> {
            let data = self.files.get(id)?;
            let base = Some(Chapter::slug(name)).filter(|s| !s.is_empty()).unwrap_or_else(|| "file".into());
            let free = |n: usize| if n == 1 { base.clone() } else { format!("{base}-{n}") };
            let path = (1..).map(|n| format!("{folder}/{}.{ext}", free(n))).find(|path| taken.insert(path.clone()))?;
            files.insert(path.clone(), data.clone());
            Some(path)
        };
        let mut config = self.design.config.clone();
        let mut fonts = Vec::new();
        for mut family in take(&mut config, "customFonts") {
            let mut variants = Vec::new();
            for variant in list(&family, "variants") {
                let id = variant["fileId"].as_str().unwrap_or_default();
                let (stem, ext) = id.rsplit('/').next().unwrap_or(id).rsplit_once('.').unwrap_or((id, "ttf"));
                if let Some(file) = store(id, "fonts", stem, ext) {
                    variants.push(json!({"weight": variant["weight"], "style": variant["style"], "file": file}));
                }
            }
            family["variants"] = Value::Array(variants);
            fonts.push(family);
        }
        for path in ["/print/customProfile", "/print/imageColor/assignedRgbProfile"] {
            let Some(profile) = config.pointer_mut(path).filter(|profile| profile.is_object()) else { continue };
            let id = profile["fileId"].as_str().unwrap_or_default().to_owned();
            let name = profile["name"].as_str().unwrap_or("profile").to_owned();
            if let Some(file) = store(&id, "profiles", &name, "icc") {
                profile["fileId"] = file.into();
            }
        }
        let mut manifest = Map::new();
        let slug = Chapter::slug(&self.name);
        let id = id.map_or(if slug.is_empty() { "design" } else { &slug }, |id| id);
        for (key, value) in
            [("id", Some(id)), ("name", Some(&self.name)), ("description", description), ("locale", locale)]
        {
            if let Some(value) = value {
                manifest.insert(key.into(), value.into());
            }
        }
        let parts: Vec<_> = self.design.parts.iter().map(|part| part.name()).collect();
        let mut rest = json!({"version": 2, "configVersion": CONFIG_VERSION, "design": {"parts": parts}, "chapters": [],
            "config": config, "fonts": fonts});
        crate::project::whole_numbers(&mut rest);
        manifest.extend(rest.as_object().cloned().unwrap_or_default());
        files.insert(
            "preset.json".into(),
            serde_json::to_vec_pretty(&manifest).map_err(|e| Error::Manifest(e.to_string()))?.into(),
        );
        OpenOptions::default().from_provider(Arc::new(files))?.to_bundle()
    }
}

fn take(config: &mut Value, key: &str) -> Vec<Value> {
    let taken = config.as_object_mut().and_then(|object| object.shift_remove(key));
    match taken {
        Some(Value::Array(list)) => list,
        _ => Vec::new(),
    }
}

/// A setting with the value that it has anyway is no choice of the design:
/// it would put the default palette over the colours of another book.
fn drop_defaults(config: &mut Value, book: &Document) {
    let defaults = crate::style::defaults();
    let base = crate::project::factory_settings(book.locale());
    if let Some(object) = config.as_object_mut() {
        object.retain(|key, value| defaults.get(key) != Some(value) && base.get(key) != Some(value));
    }
}
