//! Load the project and apply only this document's font and layout policy.
use super::{BOOK, bad, flag, integer, text, utf8};
use crate::{Host, Reply};
use postext_engine::{BookContext, Chapter, Document, Error, OpenOptions, Result};
use serde_json::{Value, json};
use std::sync::Arc;

impl Host {
    pub(super) fn open(&mut self, command: &Value, data: &[u8]) -> Result<Reply> {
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
        let document = if command.get("idmlConditions").is_some() {
            if command.get("htmlVersions").is_some() {
                return Err(bad("conflicting publication variants"));
            }
            #[cfg(feature = "publication")]
            {
                match text(command, "idmlConditions")? {
                    "active" => document,
                    "all" => {
                        let mut config = document.config().clone();
                        if postext_engine::publication::idml::every_version(&mut config) {
                            document.with_config(config)?
                        } else {
                            document
                        }
                    }
                    _ => return Err(bad("idmlConditions")),
                }
            }
            #[cfg(not(feature = "publication"))]
            return Err(Error::Unsupported("IDML publication".into()));
        } else {
            document
        };
        let document = document.into_editing(flag(command, "editing", false)?);
        #[cfg(feature = "publication")]
        let (document, series) = if let Some(list) = command.get("htmlVersions") {
            let (first, series) = crate::output::html::Series::start(&engine, &document, list)?;
            (first, Some(Box::new(series)))
        } else {
            (document, None)
        };
        #[cfg(not(feature = "publication"))]
        if command.get("htmlVersions").is_some() {
            return Err(Error::Unsupported("HTML publication".into()));
        }
        let session = engine.session_after(document, self.last.take())?;
        let book = session.document();
        let mut info = json!({"name":book.name(),"locale":book.locale(),"chapters":book.chapter_count(),
            "revision":book.revision(),"fonts":session.fonts().len(),"configVersion":book.config_version(),
            "dpi":session.styles().page.dpi});
        if let Some(details) = import {
            info["idml"] = details;
        }
        let reply = Reply::json(info);
        if reply.bytes.len() > crate::MAX_OUTPUT {
            return Err(Error::Limit("session output"));
        }
        #[cfg(feature = "publication")]
        {
            self.html = series;
        }
        self.active = Some(session);
        self.held = None;
        self.files.clear();
        self.file_bytes = 0;
        Ok(reply)
    }
}
