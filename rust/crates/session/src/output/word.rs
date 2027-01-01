//! Adapt an editor's chapter keys to the native Word writer. Rebuilding
//! review metadata must not require compressing and unpacking a DOCX.
use super::Delivery;
use crate::commands::{bad, flag, text};
use postext_engine::{
    CancellationToken, Error, ExportOptions, Format, Result, Session,
    publication::word::{ChapterIdentity, Editor, FontBinding},
};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
struct Parts {
    body: String,
    styles: String,
    footnotes: Vec<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rebuilt {
    map: Value,
    parts: Parts,
    media: usize,
    first_fragments: Vec<usize>,
}

fn font_plan(editor: &mut Editor, session: &Session, plan: &Value, options: &ExportOptions) -> Result<()> {
    for entry in plan["bindings"].as_array().ok_or_else(|| bad("Word font bindings"))? {
        let weight = crate::commands::index(entry, "weight")?;
        if !(1..=1000).contains(&weight) {
            return Err(bad("Word font weight"));
        }
        editor.bindings.push(FontBinding {
            family: text(entry, "family")?.to_owned(),
            weight: weight as u16,
            italic: flag(entry, "italic", false)?,
            word_family: text(entry, "wordFamily")?.to_owned(),
            word_bold: flag(entry, "wordBold", false)?,
            word_italic: flag(entry, "wordItalic", false)?,
        });
    }
    let faces = plan["faces"].as_array().ok_or_else(|| bad("Word font faces"))?;
    if !options.embed_fonts && !faces.is_empty() {
        return Err(bad("embedding disabled"));
    }
    let mut fonts = postext_engine::FontLibrary::new();
    let mut remaining = options.max_bytes;
    for (i, face) in faces.iter().enumerate() {
        let mut d = postext_engine::FontDescriptor::new(text(face, "family")?);
        let slot = text(face, "slot")?;
        if !matches!(slot, "regular" | "bold" | "italic" | "boldItalic") {
            return Err(bad("Word font slot"));
        }
        d.italic = matches!(slot, "italic" | "boldItalic");
        d.weight = if matches!(slot, "bold" | "boldItalic") { 700 } else { 400 };
        d.redistributable = flag(face, "redistributable", false)?;
        let bytes = session.document().file(&format!("word-fonts/{i}.ttf"))?;
        remaining = remaining.checked_sub(bytes.len()).ok_or(Error::Limit("Word font files"))?;
        let id = fonts.register(d, bytes)?;
        editor.faces.push(fonts.get(id).ok_or_else(|| bad("Word font"))?.clone());
    }
    Ok(())
}

pub(super) type Draft = Option<Box<postext_engine::publication::word::PreparedDocument>>;

#[cfg(feature = "raster")]
pub(super) fn supply(draft: &mut Draft, req: &Value, payload: &[u8]) -> Result<Delivery> {
    let pending = draft.as_mut().ok_or_else(|| bad("prepare Word first"))?;
    pending.supply(crate::commands::index(req, "index")?, payload)?;
    Ok(Delivery { epub_report: Value::Null, bytes: vec![], files: vec![], diagnostics: vec![] })
}

#[cfg(not(feature = "raster"))]
pub(super) fn supply(_: &mut Draft, _: &Value, _: &[u8]) -> Result<Delivery> {
    Err(Error::Unsupported("Word previews require raster support".into()))
}

pub(super) fn deliver(
    session: &Session,
    format: Format,
    options: ExportOptions,
    req: &Value,
    cancel: &CancellationToken,
    draft: &mut Draft,
    payload: &[u8],
) -> Result<Delivery> {
    let settings = &req["word"];
    let mut editor = Editor::default();
    for c in settings["chapters"].as_array().ok_or_else(|| bad("chapters"))? {
        editor.chapters.push(ChapterIdentity {
            id: text(c, "id")?.to_owned(),
            title: c.get("title").map(|_| text(c, "title").map(str::to_owned)).transpose()?,
        });
    }
    editor.created_at =
        settings.get("createdAt").map(|_| text(settings, "createdAt").map(str::to_owned)).transpose()?;
    if let Some(keys) = settings.get("files") {
        for (i, key) in keys.as_array().ok_or_else(|| bad("Word picture handles"))?.iter().enumerate() {
            let id = key.as_str().ok_or_else(|| bad("Word picture handle"))?;
            if editor.files.insert(id.into(), format!("word-art/{i}").into()).is_some() {
                return Err(bad("duplicate Word picture handle"));
            }
        }
    }
    if let Some(plan) = settings.get("fonts") {
        font_plan(&mut editor, session, plan, &options)?;
    }
    if req["op"] == "wordRebuild" {
        use postext_engine::publication::word::{ReadOptions, WordDocument};
        let word = WordDocument::open_with(payload, &ReadOptions::default(), cancel)?;
        let bytes = word
            .rebuild_review(session.document(), &editor, &options, flag(req, "suppliedCitations", false)?, cancel)?
            .unwrap_or_else(|| b"null".to_vec());
        if bytes.len() > options.max_bytes {
            return Err(Error::Limit("publication bytes"));
        }
        return Ok(Delivery { epub_report: Value::Null, bytes, files: vec![], diagnostics: vec![] });
    }
    let source = session.manuscript()?;
    let source = if flag(req, "suppliedCitations", false)? { source.with_supplied_citations()? } else { source };
    if req["op"] == "wordPrepare" {
        #[cfg(not(feature = "raster"))]
        {
            let _ = draft;
            return Err(Error::Unsupported("Word previews require raster support".into()));
        }
        #[cfg(feature = "raster")]
        {
            let prepared = editor.prepare(&source, format, &options, cancel)?;
            let mut files = vec![];
            let mut sizes = vec![];
            for (i, (svg, width, height)) in prepared.previews().enumerate() {
                files.push(postext_engine::Companion {
                    name: format!("preview-{i}.svg"),
                    mime: "image/svg+xml",
                    bytes: svg.to_vec(),
                });
                sizes.push([width, height]);
            }
            let bytes = serde_json::to_vec(&sizes).map_err(|e| Error::Export(e.to_string()))?;
            *draft = Some(Box::new(prepared));
            return Ok(Delivery { epub_report: Value::Null, bytes, files, diagnostics: vec![] });
        }
    }
    if req["op"] == "wordDocument" {
        return editor.export(&source, format, &options, cancel).map(Into::into);
    }
    let review = editor.review(&source, format, &options, cancel)?;
    let result = Rebuilt {
        map: review.map,
        parts: Parts { body: review.body, styles: review.styles, footnotes: review.footnotes },
        media: review.media,
        first_fragments: review.first_fragments,
    };
    let bytes = serde_json::to_vec(&result).map_err(|e| Error::Export(e.to_string()))?;
    if bytes.len() > options.max_bytes {
        return Err(Error::Limit("publication bytes"));
    }
    Ok(Delivery { epub_report: Value::Null, bytes, files: vec![], diagnostics: review.diagnostics })
}
