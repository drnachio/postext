//! Music scores between the engine and a host that can engrave them: the
//! scores still to draw go out, the drawn systems come back.
use super::commands::{bad, number, text};
use postext_engine::{EngravedSystem, Engraving, Result, Snapshot};
use serde_json::{Value, json};
use std::sync::Arc;

/// What the composed document waits for.
pub(crate) fn requests(view: &Snapshot) -> Value {
    describe(&view.score_requests())
}

pub(crate) fn describe(list: &[postext_engine::ScoreRequest]) -> Value {
    Value::Array(
        list.iter()
            .map(|r| {
                json!({"format":r.format.as_ref(),"source":r.source.as_ref(),"width":r.width,"staffSize":r.staff_size,
                    "musicFont":r.music_font.as_ref(),"textFont":r.text_font.as_ref(),"spacing":r.spacing,
                    "barNumbers":r.bar_numbers.as_ref()})
            })
            .collect(),
    )
}

/// The drawings a host hands back, in pixels of the page.
pub(crate) fn read(command: &Value) -> Result<Vec<Engraving>> {
    let list = |v: &Value, k: &str| v[k].as_array().cloned().ok_or_else(|| bad(k));
    let length = |v: &Value, k: &str| number(v, k).and_then(|n| if n > 0. { Ok(n) } else { Err(bad(k)) });
    list(command, "scores")?
        .iter()
        .map(|v| {
            let systems = list(v, "systems")?
                .iter()
                .map(|s| {
                    let (width, height) = (length(s, "width")?, length(s, "height")?);
                    Ok(EngravedSystem { width, height, svg: text(s, "svg")?.into() })
                })
                .collect::<Result<_>>()?;
            Ok(Engraving {
                format: text(v, "format")?.into(),
                source: text(v, "source")?.into(),
                width: length(v, "width")?,
                staff_size: length(v, "staffSize")?,
                systems,
                title: v["title"].as_str().map(Arc::from),
                composer: v["composer"].as_str().map(Arc::from),
            })
        })
        .collect()
}
