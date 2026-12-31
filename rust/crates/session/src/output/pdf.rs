//! Decode PDF boundary values. All targeting and validation policy
//! stays in the same writer used by an in-process Rust caller.
use crate::commands::bad;
use postext_engine::{
    Result, Session,
    publication::pdf::{ColorSpace, Options},
};
use serde_json::Value;

pub(super) fn decode(session: &Session, v: &Value) -> Result<Options> {
    let mut o = Options::default();
    for (k, v) in v.as_object().ok_or_else(|| bad("pdf"))? {
        let flag = || v.as_bool().ok_or_else(|| bad(k));
        let text = || v.as_str().ok_or_else(|| bad(k));
        match k.as_str() {
            "accessible" => o.accessible = Some(flag()?),
            "outlines" => o.outlines = Some(flag()?),
            "pageNegative" => o.page_negative = flag()?,
            "viewerActions" => o.viewer_actions = Some(flag()?),
            "colorSpace" => {
                o.color_space = Some(match text()? {
                    "rgb" => ColorSpace::Rgb,
                    "grayscale" => ColorSpace::Grayscale,
                    "cmyk" => ColorSpace::Cmyk,
                    _ => return Err(bad(k)),
                })
            }
            "archiveSources" => {
                o.archive_sources = Some(serde_json::from_value(v.clone()).map_err(|_| bad(k))?);
            }
            "profileFile" => o.output_profile = Some(session.document().file(text()?)?),
            "conformance" => {
                o.conformance = Some(
                    v.as_array()
                        .ok_or_else(|| bad(k))?
                        .iter()
                        .map(|s| s.as_str().map(str::to_owned).ok_or_else(|| bad(k)))
                        .collect::<Result<_>>()?,
                )
            }
            _ => return Err(bad(k)),
        }
    }
    Ok(o)
}
