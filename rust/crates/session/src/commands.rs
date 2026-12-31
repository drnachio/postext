//! Decode the small control object. Source, fonts and files are the
//! unmodified bytes after that object. Never interpret a host path.
#[cfg(feature = "publication")]
use super::output;
use super::{Host, Reply, VERSION, inspect, interaction};
use postext_engine::{
    BookContext, BookStart, Chapter, Document, Error, FontDescriptor, Limits, OpenOptions, Result, Session,
};
use serde_json::{Value, json};
use std::sync::Arc;

pub(crate) fn bad(key: &str) -> Error {
    Error::Configuration(format!("missing or invalid {key}"))
}
pub(crate) fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().ok_or_else(|| bad(k))
}
pub(crate) fn index(v: &Value, k: &str) -> Result<usize> {
    v[k].as_u64().and_then(|n| u32::try_from(n).ok()).map(|n| n as usize).ok_or_else(|| bad(k))
}
pub(crate) fn integer(v: &Value, k: &str, otherwise: usize) -> Result<usize> {
    if v.get(k).is_some() { index(v, k) } else { Ok(otherwise) }
}
pub(crate) fn flag(v: &Value, k: &str, otherwise: bool) -> Result<bool> {
    v.get(k).map_or(Ok(otherwise), |x| x.as_bool().ok_or_else(|| bad(k)))
}
pub(crate) fn number(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad(k))
}
pub(crate) fn utf8(data: &[u8]) -> Result<&str> {
    std::str::from_utf8(data).map_err(|_| Error::Manifest("text must be UTF-8".into()))
}
pub(crate) fn view(session: &Session) -> Result<&postext_engine::Snapshot> {
    session.snapshot().ok_or_else(|| Error::Layout("compose before querying a snapshot".into()))
}
fn unknown_keys(items: &[postext_engine::config::UnknownKey]) -> Reply {
    Reply::json(Value::Array(
        items.iter().map(|w| json!({"path":w.path,"key":w.key,"suggestion":w.suggestion})).collect(),
    ))
}

/// What every build of this protocol has.
const FEATURES: &[&str] = &[
    "equations",
    "composedModules",
    "contentsEntries",
    "pageDesigns",
    "contentInConfig",
    "mediaNotices",
    "contentNotices",
    "sliceNotices",
    "furnitureNotices",
    "overlapNotices",
    "calloutOverflow",
    "markupNotices",
    "textNotices",
    "videoArtwork",
    "bundleMedia",
    "frameText",
    "calloutFields",
    "columnGroups",
    "sideColumns",
    "paragraphOpenings",
    "tabStops",
    "rubyReadings",
    "previewGlyphs",
    "referencePlacement",
    "runLinks",
    "accessibleObjects",
    "wordDivisions",
    "unknownConfigKeys",
    "fontMatching",
    "requestedFonts",
    "fontRanges",
    "caretAt",
    "musicScores",
    "scoreSystem",
    "diagramPreview",
    "diagramRender",
    "diagramParse",
    "printedExerciseStyles",
    "citedNames",
    "formatCsl",
    "wordListBreaks",
    "measureParagraph",
    "usesCjkCells",
    "hyphenate",
    "documentTree",
    "closeDocument",
    "treeChanges",
    "bookContext",
    "storyJumps",
    "placeInBook",
    "editingLayout",
];

/// The staged file with what a longer book gives to the project.
const BOOK: &str = "book.json";

impl Host {
    fn clear_exports(&mut self) {
        #[cfg(feature = "publication")]
        {
            self.scholarly = None;
            self.word = None;
            self.companions.clear();
            self.export_diagnostics.clear();
            self.epub_report = Value::Null;
        }
    }

    fn font(&mut self, command: &Value, bytes: &[u8]) -> Result<Reply> {
        let index = integer(command, "index", 0)? as u32;
        let data: Arc<[u8]> = bytes.into();
        let mut face = if let Some(family) = command["family"].as_str() {
            let mut face = FontDescriptor::new(family);
            face.index = index;
            face
        } else {
            FontDescriptor::inspect(data.clone(), index)?
        };
        let weight = integer(command, "weight", usize::from(face.weight))?;
        if !(1..=1000).contains(&weight) {
            return Err(bad("weight"));
        }
        face.weight = weight as u16;
        face.italic = flag(command, "italic", face.italic)?;
        face.redistributable = flag(command, "redistributable", false)?;
        if command.get("unicodeRange").is_some() {
            face = face.unicode_range(text(command, "unicodeRange")?);
        }
        if let Some(axes) = command.get("axes") {
            for (tag, n) in axes.as_object().ok_or_else(|| bad("axes"))? {
                let key = tag.as_bytes().try_into().map_err(|_| bad("axis name"))?;
                let value = n.as_f64().ok_or_else(|| bad("axis coordinate"))? as f32;
                if !value.is_finite() || !tag.is_ascii() {
                    return Err(bad("font axis"));
                }
                face = face.axis(key, value);
            }
        }
        let id = self.engine.register_font(face, data)?;
        self.paragraphs = None;
        Ok(Reply::json(json!(id.index())))
    }
    fn file(&mut self, command: &Value, bytes: &[u8]) -> Result<Reply> {
        let name = text(command, "name")?;
        if name.split('/').any(|s| matches!(s, "" | "." | "..")) || name.contains(['\\', ':', '\0']) {
            return Err(Error::InvalidPath(name.into()));
        }
        let limits = Limits::default();
        let old = self.files.get(name);
        let retained = self.file_bytes - old.map_or(0, |v| v.len());
        if (old.is_none() && self.files.len() >= limits.files)
            || bytes.len() > limits.file_bytes
            || bytes.len() > limits.total_bytes.saturating_sub(retained)
        {
            return Err(Error::Limit("session files"));
        }
        self.file_bytes = retained + bytes.len();
        self.files.insert(name.into(), bytes.into());
        Ok(Reply::json(json!(self.files.len())))
    }
    fn open(&mut self, command: &Value, data: &[u8]) -> Result<Reply> {
        let cfg = command.get("config");
        if cfg.is_some_and(|c| !c.is_object()) {
            return Err(bad("config"));
        }
        let options = OpenOptions {
            locale: command.get("locale").map(|_| text(command, "locale").map(str::to_owned)).transpose()?,
            base: cfg.cloned(),
            metadata: command.get("metadata").cloned(),
            ..OpenOptions::default()
        };
        let default_kind =
            if data.starts_with(b"PK\x03\x04") || data.starts_with(b"PK\x05\x06") { "bundle" } else { "markdown" };
        let kind = command["kind"].as_str().unwrap_or(default_kind);
        let bundle_media = flag(command, "bundleMedia", false)?;
        if bundle_media && !matches!(kind, "project" | "bundle") {
            return Err(bad("bundleMedia requires a project or bundle"));
        }
        if options.metadata.is_some() && !matches!(kind, "project" | "bundle") {
            return Err(bad("metadata requires a project or bundle"));
        }
        if kind == "idml" {
            #[cfg(feature = "idml-import")]
            {
                let (doc, details) = crate::idml::open(command, data, &self.files, &options)?;
                return self.admit(command, doc, Some(details));
            }
            #[cfg(not(feature = "idml-import"))]
            return Err(Error::Unsupported("enable idml-import".into()));
        }
        if !self.files.is_empty() && kind != "project" {
            return Err(Error::Manifest("staged files require project mode with preset.json".into()));
        }
        let document = match kind {
            "bundle" => options.open(data.into())?,
            "project" if data.is_empty() => {
                let mut files = self.files.clone();
                let context = files.remove(BOOK).map(|bytes| BookContext::read(&bytes)).transpose()?;
                let document = self.reader.open(options, Arc::new(files))?;
                if context.is_some() { document.into_context(context) } else { document }
            }
            "markdown" => Document::book(
                command["name"].as_str().unwrap_or("Untitled"),
                options.locale.as_deref().unwrap_or("en"),
                vec![Chapter::new("document.md", "", utf8(data)?)],
                cfg.cloned().unwrap_or_else(|| json!({})),
            )?,
            _ => return Err(bad("kind or project data")),
        };
        let document = if bundle_media { document.resolve_bundle_media()? } else { document };
        self.admit(command, document, None)
    }

    fn admit(&mut self, command: &Value, document: Document, import: Option<Value>) -> Result<Reply> {
        let mut engine = self.engine.clone();
        // Keep host registrations and their stable IDs on the host. A
        // document gets only the bundled families missing from that set.
        if flag(command, "bundledFallbacks", false)? {
            #[cfg(feature = "bundled-fonts")]
            engine.add_bundled_fallbacks(&document)?;
            #[cfg(not(feature = "bundled-fonts"))]
            return Err(Error::Unsupported("this build has no bundled fonts".into()));
        }
        let policy = engine.options_mut();
        policy.max_pages = integer(command, "maxPages", policy.max_pages)?;
        policy.max_passes = integer(command, "maxPasses", policy.max_passes)?;
        policy.strict_fonts = flag(command, "strictFonts", policy.strict_fonts)?;
        policy.project_fonts = flag(command, "projectFonts", policy.project_fonts)?;
        if command.get("fontMatching").is_some() {
            use postext_engine::FontMatching;
            engine.set_font_matching(match text(command, "fontMatching")? {
                "nearest" => FontMatching::Nearest,
                "css" => FontMatching::Css,
                _ => return Err(bad("fontMatching")),
            });
        }
        if command.get("fontFallback").is_some() {
            use postext_engine::FontFallback;
            engine.set_font_fallback(match text(command, "fontFallback")? {
                "registered" => FontFallback::Registered,
                "requested" => FontFallback::Requested,
                "declared" => FontFallback::Declared,
                _ => return Err(bad("fontFallback")),
            });
        }
        let document = document.into_editing(flag(command, "editing", false)?);
        let session = engine.session_after(document, self.last.take())?;
        let book = session.document();
        let mut info = json!({"name":book.name(),"locale":book.locale(),"chapters":book.chapter_count(),
            "revision":book.revision(),"fonts":session.fonts().len(),"configVersion":book.config_version(),
            "dpi":session.styles().page.dpi});
        if let Some(details) = import {
            info["idml"] = details;
        }
        let reply = Reply::json(info);
        if reply.bytes.len() > super::MAX_OUTPUT {
            return Err(Error::Limit("session output"));
        }
        self.active = Some(session);
        self.held = None;
        self.files.clear();
        self.file_bytes = 0;
        Ok(reply)
    }

    pub(super) fn dispatch(&mut self, command: &Value, payload: &[u8]) -> Result<Reply> {
        let op = text(command, "op")?;
        if let Some(v) = command.get("version")
            && v != VERSION
        {
            return Err(Error::Version("session protocol".into()));
        }
        if op == "idmlMembers" {
            #[cfg(feature = "idml-import")]
            return crate::idml::members(payload);
            #[cfg(not(feature = "idml-import"))]
            return Err(Error::Unsupported("enable idml-import".into()));
        }
        if op == "openCompact" {
            return self.archive.open(payload);
        }
        if !payload.is_empty()
            && !(op == "export" && command["epub"]["coverData"] == true)
            && !matches!(
                op,
                "font"
                    | "file"
                    | "open"
                    | "edit"
                    | "preview"
                    | "diagramPreview"
                    | "diagramRender"
                    | "diagramParse"
                    | "scoreSystem"
                    | "scholarlyFigure"
                    | "wordPreview"
                    | "placeInBook"
                    | "usesCjkCells"
                    | "wordListBreaks"
                    | "hyphenate"
            )
        {
            return Err(bad("unexpected binary data"));
        }
        if matches!(
            op,
            "compactInfo" | "compactPage" | "compactBlock" | "compactField" | "compactDocument" | "closeCompact"
        ) {
            return self.archive.request(op, command);
        }
        if op == "contentInConfig" {
            if let Some(config) = command.get("config") {
                if !config.is_object()
                    || command.get("metadata").is_some_and(|v| !v.is_object())
                    || command.get("revision").is_some()
                {
                    return Err(bad("supply configuration and optional metadata or a composed revision"));
                }
                let items = postext_engine::config::content_in_config(config, &command["metadata"]);
                return Ok(Reply::json(inspect::design::findings(&items)));
            }
            if command.get("metadata").is_some() {
                return Err(bad("metadata requires a configuration"));
            }
        }
        if op == "unknownConfigKeys"
            && let Some(config) = command.get("config")
        {
            if !config.is_object() || command.get("revision").is_some() {
                return Err(bad("supply a config object or a document revision"));
            }
            return Ok(unknown_keys(&postext_engine::config::unknown_keys(config)));
        }
        if op == "capabilities" {
            #[cfg(feature = "publication")]
            let formats =
                if output::pending() { (vec![], vec![]) } else { (output::formats(), output::manuscript_formats()) };
            #[cfg(not(feature = "publication"))]
            let formats = (Vec::<&str>::new(), Vec::<&str>::new());
            let mut all = json!({"version":VERSION,"build":env!("POSTEXT_BUILD"),"compactVdt":1,"idmlImport":cfg!(feature="idml-import"),
                "braillePages":cfg!(any(feature = "web", feature = "publication")),
                "epubReport":cfg!(feature="publication"),"pageDocument":true,
                "epubCoverData":cfg!(feature="publication"),"courseOptions":cfg!(feature="course"),
                "formats":formats.0,"manuscriptFormats":formats.1,
                "bundledFallbacks":cfg!(feature="bundled-fonts"),
                "bundledFonts":cfg!(feature="bundled-fonts"),"pressProfiles":cfg!(feature="press-profiles"),
                "maxInput":super::MAX_INPUT,"maxHeader":super::MAX_HEADER});
            #[cfg(feature = "publication")]
            if output::pending() {
                all["writersPending"] = true.into();
            }
            for name in FEATURES {
                all[name] = true.into();
            }
            return Ok(Reply::json(all));
        }
        if op == "setHyphenationRules" {
            let settings = &command["settings"];
            if !settings.is_object() {
                return Err(bad("hyphenation settings"));
            }
            let mut rules = postext_engine::Hyphenation::from_settings(settings);
            if let Some(names) = settings.get("names") {
                for name in names.as_array().ok_or_else(|| bad("names"))? {
                    rules.protect_name(name.as_str().ok_or_else(|| bad("name"))?);
                }
            }
            self.word_rules = rules.into();
            return Ok(Reply::json(Value::Null));
        }
        if op == "formatCsl" {
            return crate::citation::format(command);
        }
        if op == "diagramParse" {
            let format = text(command, "format")?;
            return Ok(Reply::json(postext_engine::diagrams::parse(utf8(payload)?, format)?));
        }
        if op == "scoreSystem" {
            let fonts = self.active.as_ref().map_or_else(|| self.engine.fonts(), Session::fonts);
            return Ok(Reply::json(crate::scores::draw(fonts, command, utf8(payload)?)?));
        }
        if op == "measureParagraph" || op == "diagramRender" {
            let bundled = flag(command, "bundledFallbacks", false)?;
            if self.paragraphs.as_ref().is_none_or(|(has, _)| *has != bundled) {
                let mut engine = self.engine.clone();
                engine.set_font_matching(postext_engine::FontMatching::Css);
                engine.set_font_fallback(postext_engine::FontFallback::Requested);
                if bundled {
                    #[cfg(feature = "bundled-fonts")]
                    engine.add_font_fallbacks(&postext_engine::FontLibrary::bundled()?);
                    #[cfg(not(feature = "bundled-fonts"))]
                    return Err(Error::Unsupported("this build has no bundled fonts".into()));
                }
                let session = postext_engine::paragraph::ParagraphSession::new(&engine)?;
                self.paragraphs = Some((bundled, Box::new(session)));
            }
            let (_, desk) = self.paragraphs.as_mut().expect("paragraph worker was initialized");
            if op == "diagramRender" {
                let input = serde_json::from_slice(payload).map_err(|_| bad("diagram"))?;
                return Ok(Reply::json(desk.render_diagram(&input)?));
            }
            return Ok(Reply { status: super::JSON, bytes: desk.measure_bytes(command, self.word_rules.clone())? });
        }
        if op == "hyphenate" {
            let input = std::str::from_utf8(payload).map_err(|_| bad("UTF-8 hyphenation text"))?;
            let locale = text(command, "locale")?;
            let limits;
            let rules = if command["dictionaryOnly"] == true {
                limits = self.word_rules.limits();
                &limits
            } else {
                &self.word_rules
            };
            let divided = self.engine.languages().hyphenate(input, locale, rules)?;
            return Ok(Reply::json(Value::String(divided)));
        }
        if op == "usesCjkCells" {
            let input = std::str::from_utf8(payload).map_err(|_| bad("UTF-8 design text"))?;
            return Ok(Reply::json(
                postext_engine::paragraph::design_cells(input, flag(command, "vertical", false)?).into(),
            ));
        }
        if op == "wordListBreaks" {
            let input = std::str::from_utf8(payload).map_err(|_| bad("UTF-8 word list text"))?;
            let languages = self.engine.languages();
            if let Some(scripts) = command.get("scripts") {
                for script in scripts.as_array().ok_or_else(|| bad("scripts"))? {
                    languages.prepare_word_list(script.as_str().ok_or_else(|| bad("script"))?)?;
                }
            }
            let breaks: Vec<_> = languages.word_breaks(input)?.into_iter().map(|p| p.utf16).collect();
            return Ok(Reply::json(json!(breaks)));
        }
        if op == "closeDocument" {
            self.last = self.active.take().map(Session::into_workbench).or(self.last.take());
            self.held = None;
            self.files.clear();
            self.file_bytes = 0;
            self.clear_exports();
            return Ok(Reply::json(Value::Null));
        }
        if matches!(op, "font" | "file" | "open" | "bundledFonts") {
            if self.active.is_some() {
                return Err(bad("session already has a document"));
            }
            return match op {
                "open" => self.open(command, payload),
                "font" => self.font(command, payload),
                "file" => self.file(command, payload),
                #[cfg(feature = "bundled-fonts")]
                "bundledFonts" if self.engine.fonts().is_empty() => {
                    self.engine = postext_engine::Engine::with_bundled_fonts()?;
                    self.paragraphs = None;
                    Ok(Reply::json(json!(self.engine.fonts().len())))
                }
                _ => Err(Error::Unsupported("load bundled fonts before registering other faces".into())),
            };
        }
        let session = self.active.as_mut().ok_or_else(|| bad("open a document first"))?;
        if let Some(rev) = command.get("revision")
            && rev.as_u64() != Some(session.document().revision())
        {
            return Err(Error::StaleRevision);
        }
        match op {
            "unknownConfigKeys" => Ok(unknown_keys(session.document().unknown_config_keys())),
            "diagramPreview" => {
                let resource = serde_json::from_slice(payload).map_err(|_| bad("diagram resource"))?;
                Ok(Reply::json(session.preview_diagram(
                    resource,
                    number(command, "width")?,
                    flag(command, "fit", true)?,
                )?))
            }
            "engrave" => {
                session.engrave(super::scores::read(command)?);
                let revision = session.document().revision();
                self.clear_exports();
                Ok(Reply::json(json!({"revision":revision})))
            }
            "compose" => Ok(Reply::json(inspect::summary(&session.compose()?))),
            "edit" | "preview" => {
                let reply = interaction::edit(session, command, payload, op == "preview", self.held.as_mut())?;
                if op == "edit" {
                    self.clear_exports()
                }
                Ok(Reply::json(reply))
            }
            "placeInBook" => {
                if command.get("revision").is_none() {
                    return Err(bad("revision"));
                }
                let start = match &command["start"] {
                    Value::Null => None,
                    v if v.is_object() => BookStart::read(v),
                    _ => return Err(bad("start")),
                };
                let context = if payload.is_empty() { None } else { Some(BookContext::read(payload)?) };
                let (view, composed) = session.place_in_book(start.as_ref(), context)?;
                if let Some(held) = &mut self.held {
                    held.replaced(&view, composed);
                }
                self.clear_exports();
                let mut reply = inspect::summary(&view);
                reply["composed"] = composed.into();
                Ok(Reply::json(reply))
            }
            "source" => {
                let c = session.document().chapter(index(command, "chapter")?).ok_or(Error::InvalidPosition)?;
                let start = integer(command, "start", 0)?;
                let end = integer(command, "end", c.source.len().utf8)?;
                Ok(Reply::binary(c.source.slice(start..end)?.into_owned().into_bytes()))
            }
            "bundle" => Ok(Reply::binary(session.document().to_bundle()?)),
            #[cfg(any(feature = "web", feature = "publication"))]
            "braillePages" => crate::braille::pages(session, command),
            #[cfg(feature = "publication")]
            "export" | "wordScores" | "wordMap" | "wordDocument" | "wordPrepare" | "wordPreview" | "wordFinish"
            | "scholarlyRecord" | "scholarlyFigures" | "scholarlyFigure" => {
                if output::pending() {
                    return Err(Error::Unsupported("load the publication module before exporting".into()));
                }
                if op == "wordScores" {
                    return Ok(Reply::json(super::scores::describe(&session.manuscript()?.word_scores()?)));
                }
                if op == "scholarlyFigures" {
                    let book = session.manuscript()?;
                    let book =
                        if flag(command, "suppliedCitations", false)? { book.with_supplied_citations()? } else { book };
                    let prepared = Box::new(book.prepare_scholarly());
                    let ids = json!(prepared.figures());
                    self.scholarly = Some(prepared);
                    return Ok(Reply::json(ids));
                }
                if op == "scholarlyFigure" {
                    let book = self.scholarly.as_mut().ok_or_else(|| bad("prepare figures first"))?;
                    let pixels = if command.get("width").is_some() || command.get("height").is_some() {
                        let dimension = |k| integer(command, k, 0)?.try_into().map_err(|_| bad(k));
                        Some((dimension("width")?, dimension("height")?))
                    } else {
                        None
                    };
                    book.supply(index(command, "index")?, text(command, "format")?, pixels, payload)?;
                    return Ok(Reply::json(Value::Null));
                }
                let publication = output::export(session, command, &mut self.scholarly, &mut self.word, payload)?;
                if op == "wordPreview" {
                    return Ok(Reply::json(Value::Null));
                }
                self.companions = publication.files;
                self.export_diagnostics = publication.diagnostics;
                self.epub_report = publication.epub_report;
                Ok(if matches!(op, "scholarlyRecord" | "wordMap" | "wordPrepare") {
                    Reply { status: crate::JSON, bytes: publication.bytes }
                } else {
                    Reply::binary(publication.bytes)
                })
            }
            #[cfg(feature = "publication")]
            "epubReport" => Ok(Reply::json(self.epub_report.clone())),
            #[cfg(feature = "publication")]
            "exportDiagnostics" => Ok(Reply::json(inspect::diagnostics(&self.export_diagnostics))),
            #[cfg(feature = "publication")]
            "companion" => self
                .companions
                .get(index(command, "index")?)
                .map(|f| Reply::binary(f.bytes.clone()))
                .ok_or(Error::InvalidPosition),
            #[cfg(feature = "publication")]
            "companions" => Ok(Reply::json(Value::Array(
                self.companions.iter().map(|f| json!({"name":f.name,"mime":f.mime,"size":f.bytes.len()})).collect(),
            ))),
            #[cfg(not(feature = "publication"))]
            "export" | "wordScores" | "wordMap" | "wordDocument" | "wordPrepare" | "wordPreview" | "wordFinish"
            | "scholarlyRecord" | "exportDiagnostics" | "epubReport" | "companion" | "companions" => {
                Err(Error::Unsupported("session built without publication".into()))
            }
            "citedNames" => {
                let names: std::collections::BTreeSet<_> = view(session)?
                    .citations()
                    .into_iter()
                    .flat_map(|e| e.context().references().names())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                Ok(Reply::json(json!(names)))
            }
            "printedExerciseStyles" => Ok(Reply::json(json!({"styles":view(session)?.printed_exercise_styles()}))),
            "documentTree" | "pageTree" | "treeChanges" => {
                super::tree::write(view(session)?, command, op, &mut self.held)
            }
            "frameTextAt" | "hit" | "caretAt" | "caret" | "move" | "select" | "annotation" | "offset" | "nearest"
            | "carets" => Ok(Reply::json(interaction::query(view(session)?, op, command)?)),
            _ => Ok(Reply::json(inspect::query(view(session)?, op, command)?)),
        }
    }
}
