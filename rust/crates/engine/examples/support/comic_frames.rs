//! Project native frames to the public 1.x chapter transcript.
#[path = "comic_sheets.rs"]
mod sheets;
use super::{
    point, samples,
    sheet_view::{View, frame, show},
};
use postext_engine::{
    Document, Rect, Result,
    comics::{Picture, Script, Sheet},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn plates(v: &Value, rec: &mut super::Recorder, count: usize, suite: &str) -> Result<Value> {
    let doc = Document::markdown(v["text"].as_str().unwrap());
    let chapter = doc.parse(0)?;
    let scripts: Vec<_> = chapter.comics().map(|(index, c)| (chapter.range(index).unwrap().start.utf16, c)).collect();
    let pictures = v["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let p = Picture::read(v).unwrap();
            (p.id.to_string(), p)
        })
        .collect();
    let mut views =
        v["views"].as_array().unwrap().iter().map(|q| View::new(q, &v["settings"])).collect::<Result<Vec<_>>>()?;
    let bench = sheets::Bench { scripts: &scripts, pictures: &pictures, rec, count };
    match suite {
        "--spreads" => return bench.spreads(&views, v["key"].as_str().unwrap().starts_with("drawing/")),
        "--transfers" => return bench.transfers(&views[0]),
        "--outlines" | "--strokes" => return bench.outlines(&mut views, suite == "--strokes"),
        "" | "--plates" => {}
        _ => return Err(postext_engine::Error::Layout("unknown sheet suite".into())),
    }
    let placed = samples(rec, count, "frames", || {
        views
            .iter_mut()
            .map(|view| {
                scripts.iter().enumerate().map(|(i, (_, s))| view.place(s, i, &pictures)).collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()
    })?;
    Ok(placed
        .iter()
        .zip(views)
        .map(|(pages, view)| {
            pages
                .iter()
                .zip(&scripts)
                .map(|(sheet, (base, s))| show(sheet, base + view.offset, view.index, s.is_spread()))
                .collect::<Value>()
        })
        .collect())
}
