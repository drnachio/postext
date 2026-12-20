//! Validate transport fields. The writer owns all editorial choices.
use crate::commands::{bad, flag, text};
use postext_engine::{
    Result,
    publication::idml::{LineBreaks, Options, Spreads, TextMode},
};
use serde_json::Value;

pub(super) fn decode(req: &Value) -> Result<Options> {
    let mut options = Options::default();
    for k in req.as_object().ok_or_else(|| bad("export"))?.keys() {
        if !matches!(
            k.as_str(),
            "op" | "version" | "revision" | "format" | "idml" | "metadata" | "embedFonts" | "maxBytes"
        ) {
            return Err(bad(k));
        }
    }
    let Some(settings) = req.get("idml") else { return Ok(options) };
    for k in settings.as_object().ok_or_else(|| bad("idml"))?.keys() {
        match k.as_str() {
            "images" => {
                options.link_images = match text(settings, k)? {
                    "embed" => false,
                    "link" => true,
                    _ => return Err(bad(k)),
                }
            }
            "lineBreaks" => {
                options.line_breaks = match text(settings, k)? {
                    "keep" => LineBreaks::Keep,
                    "reflow" => LineBreaks::Reflow,
                    _ => return Err(bad(k)),
                }
            }
            "text" => {
                options.text = match text(settings, k)? {
                    "thread" => TextMode::Thread,
                    "frames" => TextMode::Frames,
                    _ => return Err(bad(k)),
                }
            }
            "spreads" => {
                options.spreads = match text(settings, k)? {
                    "auto" => Spreads::Auto,
                    "single" => Spreads::Single,
                    "facing" => Spreads::Facing,
                    _ => return Err(bad(k)),
                }
            }
            "styleNames" => {
                for (role, name) in settings[k].as_object().ok_or_else(|| bad(k))? {
                    let name = name.as_str().filter(|v| !v.trim().is_empty()).ok_or_else(|| bad(k))?;
                    options.style_names.insert(role.clone(), name.into());
                }
            }
            "originals" => options.originals = flag(settings, k, options.originals)?,
            "forms" => options.forms = flag(settings, k, options.forms)?,
            "inlineObjects" => options.inline_objects = flag(settings, k, options.inline_objects)?,
            _ => return Err(bad(k)),
        }
    }
    Ok(options)
}
