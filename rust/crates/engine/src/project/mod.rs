//! Immutable publications, edition selection and explicit resource access.
mod bundle_media;
mod catalog;
mod codes;
#[cfg(feature = "raster")]
mod contours;
#[cfg(feature = "publication")]
mod cover;
#[cfg(not(target_arch = "wasm32"))]
mod design;
mod diagrams;
mod directory;
mod entries;
mod families;
pub(crate) use families::cuts;
mod files;
pub(crate) mod resolution;
pub(crate) use entries::{media_entry, video_format, whole_numbers};
mod layers;
mod locale;
pub(crate) use locale::{continued, label_key};
mod manifest;
mod migrate;
#[cfg(any(feature = "publication", not(target_arch = "wasm32")))]
mod over;
mod parts;
mod pictures;
mod placement;
mod reader;
pub(crate) use pictures::decode_url;
pub use pictures::picture_path;
pub(crate) use placement::Placement;
mod resource_text;
pub use reader::ProjectReader;
pub use resource_text::{ResourceField, ResourceTarget};
mod revision;
mod signals;

use crate::sequence::Sequence;
use crate::{Diagnostic, Error, Offset, Position, Result, Source, SourceRange};
pub(crate) use files::Archive;
pub use files::ResourceProvider;
use files::{Files, path};
pub(crate) use layers::base as factory_settings;
pub use layers::merge_config;
pub(crate) use layers::{atom as atomic_setting, with_defaults};
use manifest::{array, extend};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::{Arc, OnceLock};

/// Most recent editorial configuration understood by this reader.
pub const CONFIG_VERSION: u64 = 29;

/// Independent bounds on compressed and decoded input.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Maximum ZIP size, in bytes.
    pub archive_bytes: usize,
    /// Maximum number of entries or provider files.
    pub files: usize,
    /// Maximum uncompressed bytes for one file.
    pub file_bytes: usize,
    /// Maximum total uncompressed bytes.
    pub total_bytes: usize,
    /// Maximum size of preset.json.
    pub manifest_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            archive_bytes: 512 << 20,
            files: 65_535,
            file_bytes: 256 << 20,
            total_bytes: 1 << 30,
            manifest_bytes: 16 << 20,
        }
    }
}

/// Project opening policy. Unset language means the manifest's own, then English.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpenOptions {
    /// Requested BCP 47 content locale.
    pub locale: Option<String>,
    /// Input budgets.
    pub limits: Limits,
    /// Optional reader settings below the manifest and language layers.
    pub base: Option<Value>,
    /// Fields under the front matter of the first chapter: `title`,
    /// `author` and the others that a host keeps apart from the text.
    pub metadata: Option<Value>,
}

impl OpenOptions {
    /// Open shared ZIP bytes. Decode the directory, preset and selected
    /// chapters now. Other files are verified and cached upon first use.
    pub fn open(&self, bytes: Arc<[u8]>) -> Result<Document> {
        self.from_provider(Arc::new(Archive::open(bytes, self.limits)?))
    }

    /// Open a virtual project. The callback also supplies preset.json.
    pub fn from_provider(&self, provider: Arc<dyn ResourceProvider>) -> Result<Document> {
        let files = Arc::new(Files::new(provider, self.limits));
        let preset = files.read("preset.json")?;
        if preset.len() > self.limits.manifest_bytes {
            return Err(Error::Limit("manifest size"));
        }
        let manifest: Value = serde_json::from_slice(preset.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&preset))
            .map_err(|e| Error::Manifest(e.to_string()))?;
        self.resolve(Arc::new(manifest), files, None, &crate::CancellationToken::new())
    }

    /// The sources of an edition, or those that the caller has ready.
    fn chapters(
        &self,
        edition: &locale::Edition<'_>,
        files: &Files,
        supplied: Option<Vec<Chapter>>,
        cancel: &crate::CancellationToken,
    ) -> Result<Vec<Chapter>> {
        let prepared = supplied.is_some();
        let mut chapters = supplied.unwrap_or_default();
        let mut at = 0;
        let mut source_bytes = 0usize;
        let mut add = |title: &str, file: &str| -> Result<()> {
            cancel.check()?;
            let file = path(file)?;
            if file == "preset.json" {
                return Err(Error::InvalidPath(file.to_owned()));
            }
            if prepared {
                if !chapters.get(at).is_some_and(|c| c.file.as_ref() == file && c.title.as_ref() == title) {
                    return Err(Error::Manifest(format!("chapter {} does not match the selected edition", at + 1)));
                }
                at += 1;
                return Ok(());
            }
            let bytes = files.read(file)?;
            source_bytes = source_bytes
                .checked_add(bytes.len())
                .filter(|&n| n <= self.limits.total_bytes)
                .ok_or(Error::Limit("chapter bytes"))?;
            let text = std::str::from_utf8(&bytes).map_err(|_| Error::Manifest(format!("invalid UTF-8 in {file}")))?;
            chapters.push(Chapter::new(file, title, text));
            Ok(())
        };
        if let Some(file) = edition.chapters.as_str() {
            add("", file)?;
        } else {
            for ch in array(edition.chapters) {
                add(ch["title"].as_str().unwrap(), ch["file"].as_str().unwrap())?;
            }
        }
        if prepared && at != chapters.len() {
            return Err(Error::Manifest("extra chapters outside the selected edition".into()));
        }
        Ok(chapters)
    }

    fn resolve(
        &self,
        manifest: Arc<Value>,
        files: Arc<Files>,
        supplied: Option<Vec<Chapter>>,
        cancel: &crate::CancellationToken,
    ) -> Result<Document> {
        cancel.check()?;
        let version = manifest::validate(&manifest)?;
        if version > CONFIG_VERSION {
            return Err(Error::Version(format!("configuration {version}")));
        }
        let edition = locale::edition(&manifest, self.locale.as_deref());
        let prepared = supplied.is_some();
        let chapters = self.chapters(&edition, &files, supplied, cancel)?;
        let mut diagnostics = vec![];
        let wording = edition.wording;
        #[cfg_attr(not(feature = "raster"), expect(unused_mut))]
        let mut resources = manifest::resources(&manifest, wording, &mut diagnostics);
        let resource_map = resources.iter().enumerate().map(|(i, r)| (r.id().to_owned(), i)).collect();
        let base = self.base.clone().unwrap_or_else(|| layers::base(&edition.config_tag));
        if !base.is_object() {
            return Err(Error::Configuration("base must be an object".into()));
        }
        let mut config = layers::resolve(base, &manifest["config"], &wording["config"], version);
        migrate::apply(&mut config, version, &chapters);
        let fonts = manifest::fonts(&manifest, &mut config, &mut diagnostics);
        if let Some(types) = config.get_mut("resourceTypes").and_then(Value::as_array_mut) {
            let mut ids = BTreeSet::new();
            let mut names = BTreeSet::new();
            types.retain(|t| {
                let Some(id) = t["id"].as_str() else { return true };
                if !ids.insert(id.to_owned()) {
                    diagnostics
                        .push(Diagnostic::warning("duplicate-type", format!("Resource type {id} is listed twice")));
                    return false;
                }
                if let Some(name) = t["name"].as_str().map(str::trim).filter(|s| !s.is_empty())
                    && !names.insert(name.to_owned())
                {
                    diagnostics
                        .push(Diagnostic::warning("ambiguous-type", format!("Several types share the name {name}")));
                }
                true
            });
        }
        #[cfg(feature = "raster")]
        contours::apply(&mut resources, &config, &files, cancel);
        let mut edition_meta = Value::Object(Default::default());
        for key in ["name", "description", "identifier", "coverMarkdown", "start", "view"] {
            if let Some(value) = manifest.get(key) {
                edition_meta[key] = value.clone();
            }
            if let Some(value) = wording.get(key) {
                if key == "view" && edition_meta[key].is_object() {
                    extend(&mut edition_meta[key], value);
                } else if !value.as_str().is_some_and(|s| s.trim().is_empty()) {
                    edition_meta[key] = value.clone();
                }
            }
        }
        if let Some(fields) = &self.metadata {
            if !fields.is_object() {
                return Err(Error::Configuration("metadata must be an object".into()));
            }
            edition_meta["front"] = fields.clone();
        }
        let meta = Project {
            retained: Arc::default(),
            overlays: BTreeMap::new(),
            tag: edition.tag,
            meta: edition_meta,
            config: config.into(),
            manifest: manifest.clone().into(),
            version,
            resources: resources.into(),
            resource_map,
            fonts,
            files,
            limits: self.limits,
            diagnostics,
            manifest_modified: false,
            bundle_media: false,
            synthetic: prepared,
            originals: if prepared {
                Some(Arc::new(parts::Originals::new(&chapters, &manifest, cancel)?))
            } else {
                None
            },
            engravings: Arc::default(),
            context: None,
            editing: false,
            type_patches: OnceLock::new(),
            #[cfg(feature = "raster")]
            svg_text_files: OnceLock::new(),
            styles: OnceLock::new(),
            unknown_keys: OnceLock::new(),
            settings: OnceLock::new(),
            content_review: OnceLock::new(),
            project_fonts: OnceLock::new(),
        };
        Ok(Document::assemble(meta, chapters))
    }
}

/// A chapter with exact source and its declared title. Source offsets restart
/// at zero for each chapter. The title may be empty in an untitled edition.
#[derive(Clone, Debug)]
pub struct Chapter {
    /// Project-relative filename.
    pub file: Arc<str>,
    /// Title from the selected edition.
    pub title: Arc<str>,
    /// Original Markdown with versioned changes.
    pub source: Source,
}

impl Chapter {
    /// Create an in-memory chapter. The book constructor validates the path.
    pub fn new(file: impl Into<Arc<str>>, title: impl Into<Arc<str>>, markdown: impl Into<Arc<str>>) -> Self {
        Self { file: file.into(), title: title.into(), source: Source::new(markdown) }
    }
}

/// A declared project face. Decoding the file is a separate operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontVariant {
    /// Logical typeface name.
    pub family: String,
    /// OpenType weight from 1 to 1000.
    pub weight: u16,
    /// Italic face.
    pub italic: bool,
    /// Project-relative source.
    pub file: String,
    /// Whether the author permits redistribution.
    pub redistributable: bool,
    /// Explicit substitute when the face is not packed.
    pub fallback: Option<String>,
}

/// Localized resource metadata. Binary data stays in the provider.
#[derive(Clone, Debug)]
pub struct Resource {
    spec: Value,
    codes: Option<Arc<codes::Codes>>,
}

impl Resource {
    /// Unique edition-local identifier.
    pub fn id(&self) -> &str {
        self.spec["id"].as_str().unwrap()
    }
    /// A resource that the text declares by itself.
    #[cfg(feature = "publication")]
    pub(crate) fn local(spec: Value) -> Option<Self> {
        spec["id"].is_string().then_some(Self { spec, codes: None })
    }
    /// The resource as the project declares it, in the words of the edition.
    pub(crate) fn spec(&self) -> &Value {
        &self.spec
    }
    /// Resource class, for instance figure or table.
    pub fn type_id(&self) -> &str {
        self.spec["typeId"].as_str().unwrap_or("")
    }
    pub(crate) fn placement<'a>(&'a self, doc: &'a Document, field: &str) -> &'a Value {
        self.placement_in(doc).get(field)
    }
    /// Optional associated project file.
    pub fn file(&self) -> Option<&str> {
        self.spec["file"]
            .as_str()
            .or_else(|| self.spec["bitmap"]["fileId"].as_str())
            .or_else(|| self.spec["svg"]["fileId"].as_str())
    }
    /// Full declaration, including unknown extensions, models and accessibility data.
    pub fn metadata(&self) -> &Value {
        &self.spec
    }
}

#[derive(Clone)]
struct Project {
    retained: Arc<[Chapter]>,
    overlays: BTreeMap<Arc<str>, Arc<Value>>,
    tag: String,
    meta: Value,
    config: Arc<Value>,
    manifest: Manifest,
    originals: Option<Arc<parts::Originals>>,
    version: u64,
    resources: Arc<Vec<Resource>>,
    resource_map: BTreeMap<String, usize>,
    fonts: Vec<FontVariant>,
    files: Arc<Files>,
    limits: Limits,
    diagnostics: Vec<Diagnostic>,
    synthetic: bool,
    manifest_modified: bool,
    bundle_media: bool,
    engravings: Arc<[crate::Engraving]>,
    context: Option<Arc<crate::BookContext>>,
    // A view option. Never persisted in the project or its editions.
    editing: bool,
    type_patches: catalog::Patches,
    #[cfg(feature = "raster")]
    svg_text_files: OnceLock<Arc<BTreeSet<String>>>,
    styles: OnceLock<Arc<crate::Styles>>,
    unknown_keys: OnceLock<Arc<[crate::config::UnknownKey]>>,
    settings: OnceLock<Arc<[crate::config::SettingNotice]>>,
    content_review: OnceLock<Arc<crate::config::ContentReview>>,
    project_fonts: OnceLock<crate::FontLibrary>,
}

/// The manifest of a project.
#[derive(Clone)]
struct Manifest {
    /// As it was read, for this project or for the one before.
    read: Arc<Value>,
    /// The start of this project, when it is not in there.
    start: Option<Value>,
    whole: OnceLock<Value>,
}

impl From<Arc<Value>> for Manifest {
    fn from(read: Arc<Value>) -> Self {
        Self { read, start: None, whole: OnceLock::new() }
    }
}

impl Manifest {
    fn get(&self) -> &Value {
        let Some(start) = &self.start else { return &self.read };
        self.whole.get_or_init(|| {
            let mut whole = (*self.read).clone();
            whole["start"] = start.clone();
            whole
        })
    }
    fn get_mut(&mut self) -> &mut Value {
        if self.start.is_some() {
            *self = Arc::new(self.get().clone()).into();
        }
        Arc::make_mut(&mut self.read)
    }
}

/// An immutable publication. Cloning and retaining an old revision share the
/// project, chapter tree, source buffers and resource cache.
#[derive(Clone)]
pub struct Document {
    project: Arc<Project>,
    chapters: Sequence<Chapter>,
    revision: u64,
    pub(crate) glossary: Arc<OnceLock<crate::markup::BookGlossary>>,
}

impl std::fmt::Debug for Document {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Document")
            .field("name", &self.name())
            .field("locale", &self.locale())
            .field("chapters", &self.chapter_count())
            .field("revision", &self.revision)
            .finish_non_exhaustive()
    }
}

/// Whether two settings are the same. Those of one book have their fields in
/// the same order, which needs no look in a table.
fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let ordered = x.len() == y.len() && x.iter().zip(y).all(|((k, v), (l, w))| k == l && alike(v, w));
            ordered || a == b
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| alike(v, w)),
        _ => a == b,
    }
}

impl Document {
    fn assemble(project: Project, chapters: Vec<Chapter>) -> Self {
        Self {
            project: Arc::new(project),
            chapters: Sequence::from_items(chapters.into_iter().map(|c| {
                let n = c.source.len();
                (c, n)
            })),
            revision: 0,
            glossary: Arc::default(),
        }
    }

    /// A single Markdown source without external resources.
    pub fn markdown(markdown: impl Into<Arc<str>>) -> Self {
        Self::book("Untitled", "en", vec![Chapter::new("document.md", "", markdown)], json!({}))
            .expect("static project paths and settings")
    }

    /// Build a project entirely in memory. The caller supplies both a
    /// served edition and a default text language through `locale`. The
    /// project records this default so reopening it preserves the layout.
    /// A locale or dictionary in the settings takes precedence.
    /// Use [OpenOptions::from_provider] for assets and edition metadata.
    pub fn book(name: &str, locale: &str, chapters: Vec<Chapter>, mut config: Value) -> Result<Self> {
        if chapters.is_empty() || name.trim().is_empty() || locale.trim().is_empty() {
            return Err(Error::Manifest("a book needs a name, language and chapter".into()));
        }
        if !config.is_object() {
            return Err(Error::Configuration("expected an object".into()));
        }
        let mut names = BTreeSet::new();
        for chapter in &chapters {
            let file = path(&chapter.file)?;
            if file != &*chapter.file || file == "preset.json" || !names.insert(file) {
                return Err(Error::InvalidPath(chapter.file.to_string()));
            }
        }
        // A manifest locale alone selects files. Preserve the author's
        // text default as the lowest-priority layout setting. In
        // particular it must not override a chapter's spoken language.
        let body = &config["bodyText"];
        let hyphen = &body["hyphenation"];
        if (body.is_null() || body.is_object())
            && (hyphen.is_null() || hyphen.is_object())
            && [&config["locale"], &hyphen["tag"], &hyphen["locale"]].into_iter().all(Value::is_null)
        {
            config["bodyText"]["hyphenation"]["locale"] = Value::from(locale.trim());
        }
        let specs: Vec<_> = chapters.iter().map(|c| json!({"file":&*c.file, "title":&*c.title})).collect();
        let manifest = json!({"id":"book", "name":name, "version":2, "locale":locale,
            "configVersion":CONFIG_VERSION, "config":config, "chapters":specs});
        let mut config = layers::resolve(layers::base(locale), &config, &Value::Null, CONFIG_VERSION);
        migrate::apply(&mut config, CONFIG_VERSION, &chapters);
        let limits = Limits::default();
        let provider: BTreeMap<String, Arc<[u8]>> = BTreeMap::new();
        let project = Project {
            retained: Arc::default(),
            overlays: BTreeMap::new(),
            tag: locale.to_owned(),
            meta: json!({"name":name}),
            config: config.into(),
            manifest: Arc::new(manifest).into(),
            version: CONFIG_VERSION,
            resources: Arc::default(),
            resource_map: BTreeMap::new(),
            fonts: vec![],
            files: Arc::new(Files::new(Arc::new(provider), limits)),
            diagnostics: vec![],
            limits,
            manifest_modified: false,
            bundle_media: false,
            synthetic: true,
            originals: None,
            engravings: Arc::default(),
            context: None,
            editing: false,
            type_patches: OnceLock::new(),
            #[cfg(feature = "raster")]
            svg_text_files: OnceLock::new(),
            styles: OnceLock::new(),
            unknown_keys: OnceLock::new(),
            settings: OnceLock::new(),
            content_review: OnceLock::new(),
            project_fonts: OnceLock::new(),
        };
        Ok(Self::assemble(project, chapters))
    }

    /// Open a .postext archive, copying its bytes once. For shared input use
    /// [OpenOptions::open] with an Arc.
    pub fn from_bundle(input: &[u8]) -> Result<Self> {
        let options = OpenOptions::default();
        if input.len() > options.limits.archive_bytes {
            return Err(Error::Limit("archive size"));
        }
        options.open(input.into())
    }

    /// Project title in the selected edition.
    pub fn name(&self) -> &str {
        self.project.meta["name"].as_str().unwrap()
    }
    /// Language actually served, which can differ from the requested language.
    pub fn locale(&self) -> &str {
        &self.project.tag
    }
    // Replacement settings supplied through with_config may omit the
    // stored language. A direct caller still supplied a text default.
    pub(crate) fn default_text_language(&self) -> &str {
        if self.project.synthetic {
            self.locale()
        } else {
            crate::style::defaults()["bodyText"]["hyphenation"]["locale"].as_str().expect("factory hyphenation locale")
        }
    }
    /// Edition-specific name, identifiers, start state, cover file and view.
    pub fn metadata(&self) -> &Value {
        &self.project.meta
    }
    /// Current preset, including resource wording edits, other editions
    /// and unrecognized fields. [Document::file] retains the original bytes.
    pub fn manifest(&self) -> &Value {
        self.project.manifest.get()
    }

    /// Keep typed spaces and empty paragraphs for selection and caret placement.
    /// This mode belongs to the view. Saving the project preserves the manuscript
    /// and opening it again defaults to print layout.
    pub fn into_editing(mut self, editing: bool) -> Self {
        if self.project.editing != editing {
            Arc::make_mut(&mut self.project).editing = editing;
            self.glossary = Arc::default();
            self.revision += 1;
        }
        self
    }

    /// Whether this view keeps whitespace typed by the author.
    pub fn editing(&self) -> bool {
        self.project.editing
    }
    /// Resolved settings including historical pins for the selected content.
    pub fn config(&self) -> &Value {
        &self.project.config
    }
    /// Unrecognized settings in the selected edition. Text revisions reuse
    /// these findings. Replacing the configuration starts a new review.
    pub fn unknown_config_keys(&self) -> &[crate::config::UnknownKey] {
        self.project.unknown_keys.get_or_init(|| crate::config::unknown_keys(self.config()).into())
    }
    /// Settings of the selected edition that are not used as written, with
    /// the value in effect. Kept until the configuration is replaced.
    pub fn setting_notices(&self) -> &[crate::config::SettingNotice] {
        self.project.settings.get_or_init(|| crate::config::setting_notices(self.config()).into())
    }
    pub(crate) fn content_review(
        &self,
        front: &Value,
        previous: Option<&crate::Snapshot>,
    ) -> Arc<crate::config::ContentReview> {
        let prior = previous.filter(|old| std::ptr::eq(old.document.config(), self.config()));
        crate::config::ContentReview::resolve(
            self.config(),
            self.metadata(),
            front,
            &self.project.content_review,
            prior.map(|s| &s.content_review),
        )
    }

    /// Resolve editorial settings once for this edition. Editing Markdown
    /// shares the same settings. An independent edition owns its own cache.
    pub fn resolved_styles(&self) -> Result<Arc<crate::Styles>> {
        let slot = &self.project.styles;
        if let Some(styles) = slot.get() {
            return Ok(styles.clone());
        }
        let value = Arc::new(crate::Styles::for_document(self)?);
        Ok(slot.get_or_init(|| value).clone())
    }
    /// Take what an older document resolved from the same settings. True if
    /// its styles serve here.
    pub(crate) fn settle_as(&self, old: &Self) -> bool {
        let languages = self.default_text_language() == old.default_text_language();
        let (own, old) = (&*self.project, &*old.project);
        if !Arc::ptr_eq(&own.config, &old.config) && !alike(&own.config, &old.config) {
            return false;
        }
        if let Some(keys) = old.unknown_keys.get() {
            let _ = own.unknown_keys.set(keys.clone());
        }
        if let Some(notices) = old.settings.get() {
            let _ = own.settings.set(notices.clone());
        }
        if let Some(styles) = old.styles.get().filter(|_| languages) {
            let start = crate::BookStart::read(&own.meta["start"]).unwrap_or_default();
            let same = *styles.start == start;
            let styles = if same { styles.clone() } else { Arc::new((**styles).clone().starting(start.into())) };
            let _ = own.styles.set(styles);
        }
        languages
    }
    pub(crate) fn cached_fonts(&self) -> &OnceLock<crate::FontLibrary> {
        &self.project.project_fonts
    }
    /// Original editorial rule version. Zero identifies an unstamped project.
    pub fn config_version(&self) -> u64 {
        self.project.version
    }
    /// Input diagnostics, separate from composition and publication findings.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.project.diagnostics
    }
    /// Declared project fonts in manifest order.
    pub fn fonts(&self) -> &[FontVariant] {
        &self.project.fonts
    }
    /// Localized, disambiguated resources in source order.
    pub fn resources(&self) -> &[Resource] {
        &self.project.resources
    }
    /// Localized resource type for the current edition. A direct settings
    /// override without a catalog inherits the built-in labels. An explicit
    /// catalog (including an empty one) always controls which types exist.
    pub fn resource_type(&self, id: &str) -> Option<&Value> {
        self.config()
            .get("resourceTypes")
            .unwrap_or_else(|| layers::resource_types(self.locale()))
            .as_array()?
            .iter()
            .find(|t| t["id"] == id)
    }
    /// Resolve a reference by id without reading the media.
    pub fn resource(&self, id: &str) -> Option<&Resource> {
        self.project.resource_map.get(id).map(|&i| &self.project.resources[i])
    }
    /// One file can belong to several figures and is written only once
    /// in an EPUB. An opt-out on any of them keeps its words as text.
    #[cfg(feature = "raster")]
    pub(crate) fn outline_svg_words(&self, file: Option<&str>) -> bool {
        if self.config()["diagramStyle"]["inlineFonts"] == false {
            return false;
        }
        let Some(file) = file else { return true };
        let keep = self.project.svg_text_files.get_or_init(|| {
            Arc::new(
                self.resources()
                    .iter()
                    .filter(|r| r.spec()["inlineFonts"] == false || r.spec()["svg"]["inlineFonts"] == false)
                    .filter_map(|r| r.file().map(str::to_owned))
                    .collect(),
            )
        });
        !keep.contains(file)
    }
    /// Original file bytes. For edited Markdown use [Chapter::source].
    pub fn file(&self, name: &str) -> Result<Arc<[u8]>> {
        if let Some(originals) = &self.project.originals
            && let Some(data) = originals.get(path(name)?, self.project.limits)?
        {
            return Ok(data);
        }
        self.project.files.read(name)
    }
    /// Whether no provider has the file. It is not read when its size is known.
    pub(crate) fn lacks(&self, name: &str) -> bool {
        matches!(self.project.files.check_member(name), Err(Error::Resource(_)))
            && matches!(self.file(name), Err(Error::Resource(_)))
    }
    /// Optional cover source.
    pub fn cover(&self) -> Result<Option<Source>> {
        self.metadata()["coverMarkdown"]
            .as_str()
            .map(|name| {
                let bytes = self.file(name)?;
                Ok(Source::new(std::str::from_utf8(&bytes).map_err(|_| Error::Resource(name.into()))?))
            })
            .transpose()
    }
    /// Version local to this chain of edits.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Number of chapters in the selected edition.
    pub fn chapter_count(&self) -> usize {
        self.chapters.len()
    }
    /// All chapters in logical order.
    pub fn chapters(&self) -> impl Iterator<Item = &Chapter> {
        self.chapters.iter()
    }
    /// Look up one chapter in logarithmic time.
    pub fn chapter(&self, index: usize) -> Option<&Chapter> {
        self.chapters.get(index)
    }
    /// Length of earlier chapters, without synthetic separators.
    pub fn chapter_start(&self, index: usize) -> Result<Offset> {
        if index > self.chapter_count() {
            return Err(Error::InvalidPosition);
        }
        Ok(self.chapters.prefix(index))
    }
    /// Convert a chapter position to both units.
    pub fn offset(&self, position: Position) -> Result<Offset> {
        self.chapter(position.chapter).ok_or(Error::InvalidPosition)?.source.at_byte(position.byte)
    }
    /// Validate a chapter range and compute its offsets in both units.
    pub fn range(&self, chapter: usize, bytes: Range<usize>) -> Result<SourceRange> {
        if bytes.start > bytes.end {
            return Err(Error::InvalidPosition);
        }
        let source = &self.chapter(chapter).ok_or(Error::InvalidPosition)?.source;
        Ok(SourceRange { chapter, start: source.at_byte(bytes.start)?, end: source.at_byte(bytes.end)? })
    }
    /// Edit one chapter. The new revision shares all unchanged chapters.
    /// The project retains the rule pins resolved when it was opened.
    pub fn replace(&self, index: usize, bytes: Range<usize>, text: &str) -> Result<Self> {
        let mut chapter = self.chapter(index).ok_or(Error::InvalidPosition)?.clone();
        chapter.source = chapter.source.replace(bytes, text)?;
        let len = chapter.source.len();
        if len.utf8 > self.project.limits.file_bytes {
            return Err(Error::Limit("chapter bytes"));
        }
        let chapters = self.chapters.splice(index..index + 1, Sequence::from_items([(chapter, len)]));
        if chapters.extent().utf8 > self.project.limits.total_bytes {
            return Err(Error::Limit("chapter bytes"));
        }
        Ok(Self { project: self.project.clone(), chapters, revision: self.revision + 1, glossary: Arc::default() })
    }
    /// Deterministic ZIP with all project files and the current Markdown.
    /// Preserve the source manifest and untouched editions byte for byte.
    pub fn to_bundle(&self) -> Result<Vec<u8>> {
        files::pack(&self.files()?, self.project.limits)
    }

    /// Materialize a save or unpack operation. Includes all locales, extra
    /// attachments and current Markdown, even for chapters omitted from a build.
    /// Use [Document::file] instead to fetch individual original assets lazily.
    pub fn files(&self) -> Result<BTreeMap<String, Arc<[u8]>>> {
        let mut files = self.project.files.collect()?;
        if self.project.synthetic || self.project.manifest_modified {
            let bytes = self.manifest().to_string().into_bytes();
            if bytes.len() > self.project.limits.manifest_bytes {
                return Err(Error::Limit("manifest size"));
            }
            files.insert("preset.json".into(), bytes.into());
        }
        let mut seen = BTreeSet::new();
        for chapter in self.chapters().chain(self.project.retained.iter()) {
            let bytes: Arc<[u8]> = chapter.source.text().as_bytes().into();
            if !seen.insert(chapter.file.as_ref()) && files.get(&*chapter.file) != Some(&bytes) {
                return Err(Error::Archive(format!("conflicting edits to {}", chapter.file)));
            }
            files.insert(chapter.file.to_string(), bytes);
        }
        Ok(files)
    }
}
