use crate::{
    Reply,
    commands::{bad, flag, integer, number, text},
};
use postext_engine::{CancellationToken, Companion, Error, ExportOptions, Format, Rect, Result, Snapshot};
use serde_json::Value;

const FORMATS: &[(&str, Format)] = &[
    ("html", Format::Html),
    ("html-flow", Format::HtmlReflowable),
    ("epub", Format::Epub),
    ("epub-fixed", Format::EpubFixed),
    ("svg", Format::Svg),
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

pub fn export(view: &Snapshot, req: &Value, companions: &mut Vec<Companion>) -> Result<Reply> {
    let name = text(req, "format")?;
    let (_, format) =
        FORMATS.iter().find(|f| f.0 == name).ok_or_else(|| Error::Unsupported(format!("export format {name}")))?;
    let mut options = ExportOptions::default();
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
    let publication = view.export_with(*format, &options, &CancellationToken::new(), |_| {})?;
    *companions = publication.files;
    Ok(Reply::binary(publication.bytes))
}
