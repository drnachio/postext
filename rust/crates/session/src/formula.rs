//! Standalone formula conversion without opening a chapter.
use crate::{
    Reply,
    commands::{bad, flag, number, text},
};
use postext_engine::{
    Result,
    math::{Formula, MathOptions},
};
use serde_json::{Value, json};

pub(super) fn query(request: &Value) -> Result<Reply> {
    let source = text(request, "tex")?;
    let display = flag(request, "display", false)?;
    let op = text(request, "format")?;
    match op {
        "mathml" => {
            let (formula, error) = Formula::preview(source, display)?;
            let mut output = json!({
                "mathml":formula.mathml(), "labels":formula.labels(),
                "unknownMacros":formula.unknown_macros(), "unsupported":formula.unsupported()
            });
            if let Some(message) = error {
                output["error"] = message.into();
            }
            Ok(Reply::json(output))
        }
        "drawing" => {
            let options = MathOptions {
                em: number(request, "em")?,
                line_height: request.get("lineBoxPx").map(|_| number(request, "lineBoxPx")).transpose()?,
                measure: request.get("containerWidthPx").map(|_| number(request, "containerWidthPx")).transpose()?,
            };
            Ok(Reply { status: crate::JSON, bytes: Formula::preview_bytes(source, display, options)? })
        }
        #[cfg(any(feature = "web", feature = "publication"))]
        "omml" => {
            let font = request.get("font").map(|_| text(request, "font")).transpose()?;
            let size = request
                .get("size")
                .map(|_| u16::try_from(crate::commands::index(request, "size")?).map_err(|_| bad("size")))
                .transpose()?;
            let xml = postext_engine::publication::word::tex_to_omml_with_style(source, display, font, size)?;
            Ok(Reply::json(xml.into()))
        }
        _ => Err(bad("format")),
    }
}
