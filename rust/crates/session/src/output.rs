pub(crate) mod html;
mod idml;
#[cfg(feature = "pdf")]
mod pdf;
mod scholarly;
mod scorm;
mod word;
use crate::commands::{bad, flag, integer, number, text, view};
use postext_engine::{
    CancellationToken, Error, ExportOptions, Format, Metadata, Publication, Rect, Result, Session, publication::braille,
};
use serde_json::Value;

pub(super) struct Delivery {
    pub bytes: Vec<u8>,
    pub files: Vec<postext_engine::Companion>,
    pub diagnostics: Vec<postext_engine::Diagnostic>,
    pub epub_report: Value,
}
impl From<Publication> for Delivery {
    fn from(file: Publication) -> Self {
        Self {
            bytes: file.bytes,
            files: file.files,
            diagnostics: file.diagnostics,
            epub_report: file.weight.map_or(Value::Null, |report| report.to_json()),
        }
    }
}

pub(crate) fn pending() -> bool {
    #[cfg(all(feature = "deferred-writers", target_arch = "wasm32"))]
    return crate::ffi::writers_pending();
    #[cfg(not(all(feature = "deferred-writers", target_arch = "wasm32")))]
    false
}

const FORMATS: &[(&str, Format)] = &[
    #[cfg(feature = "pdf")]
    ("pdf", Format::Pdf),
    ("html", Format::Html),
    ("html-flow", Format::HtmlReflowable),
    ("idml", Format::Idml),
    ("docx", Format::Docx),
    ("docx-semantic", Format::DocxSemantic),
    ("docx-facsimile", Format::DocxFacsimile),
    ("epub", Format::Epub),
    ("epub-fixed", Format::EpubFixed),
    ("svg", Format::Svg),
    ("brf", Format::Brf),
    ("pef", Format::Pef),
    ("jats", Format::Jats),
    ("bits", Format::Bits),
    #[cfg(feature = "course")]
    ("scorm", Format::Scorm),
    #[cfg(feature = "raster")]
    ("png", Format::Png),
    #[cfg(feature = "raster")]
    ("jpeg", Format::Jpeg),
    #[cfg(feature = "raster")]
    ("webp", Format::WebP),
];

pub fn formats() -> Vec<&'static str> {
    FORMATS.iter().map(|e| e.0).collect()
}

pub fn manuscript_formats() -> Vec<&'static str> {
    FORMATS.iter().filter(|e| e.1.supports_manuscript()).map(|e| e.0).collect()
}

fn metadata(v: &Value) -> Result<Metadata> {
    if !v.is_object() {
        return Err(bad("metadata"));
    }
    let optional = |k| v.get(k).map_or(Ok(String::new()), |_| text(v, k).map(str::to_owned));
    let list = |k: &str| -> Result<Vec<String>> {
        let Some(value) = v.get(k) else { return Ok(vec![]) };
        value
            .as_array()
            .ok_or_else(|| bad(k))?
            .iter()
            .map(|s| s.as_str().map(str::to_owned).ok_or_else(|| bad(k)))
            .collect()
    };
    Ok(Metadata {
        title: optional("title")?,
        subtitle: optional("subtitle")?,
        language: optional("language")?,
        identifier: optional("identifier")?,
        date: optional("date")?,
        modified: optional("modified")?,
        publisher: optional("publisher")?,
        rights: optional("rights")?,
        description: optional("description")?,
        creators: list("creators")?,
        subjects: list("subjects")?,
    })
}

fn braille_options(v: &Value) -> Result<braille::Options> {
    if !v.is_object() {
        return Err(bad("braille"));
    }
    let settings = braille::Options::from_settings(v);
    for (key, valid) in [
        ("code", settings.code.is_some()),
        ("grade", settings.grade.is_some()),
        ("mathCode", settings.math_code.is_some()),
        ("cellsPerLine", settings.cells_per_line.is_some()),
        ("linesPerPage", settings.lines_per_page.is_some()),
    ] {
        if v.get(key).is_some() && !valid {
            return Err(bad(key));
        }
    }
    flag(v, "duplex", false)?;
    flag(v, "omitImplicitTitle", false)?;
    Ok(settings)
}

// Word review copies contain the author's source by default. A misplaced
// or misspelled privacy option must never silently select that default.
fn word_options(req: &Value, editor: bool) -> Result<postext_engine::publication::word::Options> {
    for k in req.as_object().ok_or_else(|| bad("export"))?.keys() {
        if editor && k == "suppliedCitations" {
            continue;
        }
        if !matches!(
            k.as_str(),
            "op" | "version" | "revision" | "format" | "word" | "metadata" | "embedFonts" | "maxBytes"
        ) {
            return Err(bad(k));
        }
    }
    let mut options = postext_engine::publication::word::Options::default();
    if let Some(settings) = req.get("word") {
        for k in settings.as_object().ok_or_else(|| bad("word"))?.keys() {
            match k.as_str() {
                "chapters" | "createdAt" | "fonts" | "files" if editor => (),
                "includeSource" if !editor => options.include_source = flag(settings, k, options.include_source)?,
                "exportId" => options.export_id = Some(text(settings, k)?.to_owned()),
                _ => return Err(bad(k)),
            }
        }
    }
    Ok(options)
}

// This is the single gateway used by the package splitter. Keep the
// guard in the caller, outside the functions loaded on demand.
#[cfg_attr(all(feature = "deferred-writers", target_arch = "wasm32"), inline(never))]
pub fn export(
    session: &Session,
    req: &Value,
    prepared: &mut Option<Box<postext_engine::publication::scholarly::Prepared>>,
    draft: &mut word::Draft,
    series: Option<&html::Series>,
    payload: &[u8],
) -> Result<Delivery> {
    if (series.is_some() || req.get("html").is_some())
        && (req["op"] != "export" || !matches!(req["format"].as_str(), Some("html" | "html-flow")))
    {
        return Err(bad("html format"));
    }
    if req["op"] == "wordFinish" {
        return draft.take().ok_or_else(|| bad("prepare Word first"))?.write(&CancellationToken::new()).map(Into::into);
    }
    if req["op"] == "wordPreview" {
        return word::supply(draft, req, payload);
    }
    let name = text(req, "format")?;
    let (_, format) =
        FORMATS.iter().find(|f| f.0 == name).ok_or_else(|| Error::Unsupported(format!("export format {name}")))?;
    let mut options = ExportOptions::default();
    let editor = matches!(req["op"].as_str(), Some("wordMap" | "wordRebuild" | "wordDocument" | "wordPrepare"));
    if editor && !matches!(*format, Format::Docx | Format::DocxSemantic) {
        return Err(bad("editable Word format"));
    }
    if matches!(format, Format::Docx | Format::DocxSemantic | Format::DocxFacsimile) {
        options.word = word_options(req, editor)?;
    } else if req.get("word").is_some() {
        return Err(bad("word format"));
    }
    if *format == Format::Idml {
        options.idml = idml::decode(req)?;
        // An IDML font companion is a standalone redistributable file.
        // Match the CLI's explicit opt-in for these companions.
        options.embed_fonts = false;
    } else if req.get("idml").is_some() {
        return Err(bad("idml format"));
    }
    if let Some(v) = req.get("metadata") {
        options.metadata = metadata(v)?;
    }
    if let Some(settings) = req.get("html") {
        html::decode(settings, &mut options)?;
    }
    if let Some(settings) = req.get("scorm") {
        if *format != Format::Scorm {
            return Err(bad("scorm format"));
        }
        scorm::decode(session.document(), settings, &mut options)?;
    }
    if let Some(settings) = req.get("epub") {
        if !matches!(format, Format::Epub | Format::EpubFixed) {
            return Err(bad("epub format"));
        }
        for (key, value) in settings.as_object().ok_or_else(|| bad("epub"))? {
            match key.as_str() {
                "coverFile" => options.cover = Some(session.document().file(text(settings, key)?)?),
                "coverData" if value == true && !payload.is_empty() && settings.get("coverFile").is_none() => {
                    options.cover = Some(payload.into());
                }
                "coverShowsFirstPage" => options.cover_shows_first_page = value.as_bool().ok_or_else(|| bad(key))?,
                "kindlePanelView" => options.kindle_panel_view = value.as_bool().ok_or_else(|| bad(key))?,
                _ => return Err(bad(key)),
            }
        }
    }
    if let Some(settings) = req.get("pdf") {
        if *format != Format::Pdf && req["scholarly"]["withPdf"] != true {
            return Err(bad("pdf format"));
        }
        #[cfg(feature = "pdf")]
        {
            options.pdf = pdf::decode(session, settings)?;
        }
        #[cfg(not(feature = "pdf"))]
        {
            let _ = settings;
            return Err(Error::Unsupported("PDF publication".into()));
        }
    }
    if let Some(v) = req.get("braille") {
        options.braille = braille_options(v)?;
    }
    options.page = integer(req, "page", 0)?;
    options.embed_fonts = flag(req, "embedFonts", options.embed_fonts)?;
    let quality = integer(req, "quality", options.quality as usize)?;
    if !(1..=100).contains(&quality) {
        return Err(bad("quality"));
    }
    options.quality = quality as u8;
    if req.get("dpi").is_some() {
        options.dpi = number(req, "dpi")?
    }
    if let Some(r) = req.get("region") {
        options.region = Some(Rect::new(number(r, "x")?, number(r, "y")?, number(r, "width")?, number(r, "height")?));
    }
    options.max_bytes = integer(req, "maxBytes", options.max_bytes)?.min(super::MAX_OUTPUT);
    let token = CancellationToken::new();
    if editor {
        return word::deliver(session, *format, options, req, &token, draft, payload);
    }
    if req.get("scholarly").is_some() || req["op"] == "scholarlyRecord" {
        return scholarly::export(session, *format, options, req, &token, prepared).map(Into::into);
    }
    if let Some(series) = series {
        return series.write(session, *format, &options, &token).map(Into::into);
    }
    if format.supports_manuscript() && session.snapshot().is_none() {
        return session.manuscript()?.export_with(*format, &options, &token, |_| {}).map(Into::into);
    }
    view(session)?.export_with(*format, &options, &token, |_| {}).map(Into::into)
}
