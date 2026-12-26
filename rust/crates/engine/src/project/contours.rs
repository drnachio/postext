//! The outlines of pictures with transparency, for the text that runs round
//! them. The layout reads sizes only, so the project traces the pictures
//! when it opens, and only those that a contour wrap can use.
use super::{Files, Resource, manifest::array};
use crate::{CancellationToken, publication::raster::codec};
use serde_json::{Value, json};

/// The most rows that a picture is cut into.
const ROWS: usize = 256;
const THRESHOLD: f64 = 0.5;

/// Whether a frame of a page template wraps its text by contour. Any picture
/// of the book can then stand beside the text.
fn frames(config: &Value) -> bool {
    let any = |v: &Value| array(&v["frames"]).iter().any(|f| f["wrap"] == "contour");
    array(&config["pageTemplates"])
        .iter()
        .any(|t| any(t) || any(&t["variants"]["recto"]) || any(&t["variants"]["verso"]))
}

/// The file and the threshold of a picture whose shape is its opacity.
fn wanted<'a>(spec: &'a Value, all: bool, types: &Value) -> Option<(&'a str, f64)> {
    let c = &spec["contour"];
    if spec["kind"] != "bitmap" || c["alpha"] == false || crate::layout::outlined(spec) {
        return None;
    }
    let wrap = spec["placement"]["wrap"]
        .as_str()
        .or_else(|| array(types).iter().find(|t| t["id"] == spec["typeId"])?["defaultPlacement"]["wrap"].as_str());
    (all || c.is_object() || wrap == Some("contour"))
        .then(|| Some((spec["file"].as_str()?, c["threshold"].as_f64().unwrap_or(THRESHOLD).clamp(0., 1.))))?
}

/// The left and right edge of the opaque pixels in each row.
fn trace(bytes: &[u8], threshold: f64) -> Option<(usize, Vec<f64>)> {
    let picture = codec::translucent(bytes)?;
    let (width, height) = (picture.width as usize, picture.height as usize);
    let rows = height.min(ROWS);
    let least = (threshold * 255.).ceil().max(1.) as u8;
    let round = |v: usize| (v as f64 / width as f64 * 10_000.).round() / 10_000.;
    let mut spans = Vec::with_capacity(rows * 2);
    for r in 0..rows {
        let (mut from, mut to) = (width, 0);
        for y in r * height / rows..(r + 1) * height / rows {
            let line = &picture.rgba.as_chunks::<4>().0[y * width..][..width];
            let seen = |p: &[u8; 4]| p[3] >= least;
            if let Some(x) = line[..from].iter().position(seen) {
                from = x;
            }
            if let Some(x) = line[to..].iter().rposition(seen) {
                to += x + 1;
            }
        }
        spans.extend(if to > from { [round(from), round(to)] } else { [-1., -1.] });
    }
    Some((rows, spans))
}

/// Give each picture that needs one its outline. A picture without
/// transparency, or that cannot be read, keeps its box.
pub(super) fn apply(resources: &mut [Resource], config: &Value, files: &Files, cancel: &CancellationToken) {
    let all = frames(config);
    let asked: Vec<_> = resources
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let (file, threshold) = wanted(&r.spec, all, &config["resourceTypes"])?;
            Some((i, file.to_owned(), threshold))
        })
        .collect();
    let found = crate::parallel::map(
        &asked,
        crate::parallel::workers(),
        || (),
        |(), (_, file, threshold)| {
            cancel.check().ok()?;
            trace(&files.read(file).ok()?, *threshold)
        },
    );
    for ((i, file, threshold), shape) in asked.iter().zip(found) {
        let Some((rows, spans)) = shape else { continue };
        let spec = &mut resources[*i].spec;
        if !spec["contour"].is_object() {
            spec["contour"] = json!({});
        }
        let id = spec["bitmap"]["fileId"].as_str().unwrap_or(file).to_owned();
        spec["contour"]["traced"] = json!({"fileId":id,"threshold":threshold,"rows":rows,"spans":spans});
    }
}
