//! The print covers of 1.x, and what the engine paints from them.
#![cfg(feature = "publication")]
#[path = "common/covers.rs"]
mod covers;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use postext_engine::cover::{Guide, Panel, SheetKind};
use postext_engine::{Chapter, Document, Engine, Format, OpenOptions, Result, Snapshot};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
static STORED: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../migration/covers/covers.json")).unwrap());

fn book(name: &str, version: &Value) -> Document {
    let book = &STORED["books"][name];
    let mut files: Vec<(String, Arc<[u8]>)> = book["files"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, data)| (name.clone(), STANDARD.decode(data.as_str().unwrap()).unwrap().into()))
        .collect();
    files.push(("cover.md".into(), book["cover"].as_str().unwrap().as_bytes().into()));
    let mut manifest = book["manifest"].clone();
    manifest["config"]["production"]["versions"] = json!([version]);
    let chapter = Chapter::new("a.md", "A", book["chapter"].as_str().unwrap());
    OpenOptions::default().from_parts(manifest, vec![chapter], files.into_iter().collect()).unwrap()
}

fn kind(name: &str) -> SheetKind {
    match name {
        "jacket" => SheetKind::Jacket,
        "endpaperFront" => SheetKind::EndpaperFront,
        "endpaperBack" => SheetKind::EndpaperBack,
        _ => SheetKind::Cover,
    }
}

/// Drawings without their own pictures and the names of their clips.
fn plain(svg: &str) -> String {
    let mut out = String::new();
    for (i, part) in svg.split("base64,").enumerate() {
        out += if i == 0 { part } else { &part[part.find('"').unwrap()..] };
    }
    let mut end = String::new();
    let mut rest = out.as_str();
    while let Some(at) = rest.find("mc") {
        let name = rest[at + 2..].trim_start_matches("lip");
        let digits = name.len() - name.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 {
            end += &rest[..at + 2];
            rest = &rest[at + 2..];
        } else {
            end += &rest[..at];
            end += "clip";
            rest = &name[digits..];
        }
    }
    end + rest
}

fn blank(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

fn same(path: &str, a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            assert!((x.as_f64().unwrap() - y.as_f64().unwrap()).abs() < 1e-6, "{path}: {a} {b}");
        }
        (Value::Object(x), Value::Object(y)) => {
            for key in x.keys().chain(y.keys()) {
                // 1.x counts UTF-16 units, the engine bytes.
                if key == "sourceStart" || key == "sourceEnd" {
                    continue;
                }
                same(&format!("{path}.{key}"), &a[key], &b[key]);
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}");
            for (i, (x, y)) in x.iter().zip(y).enumerate() {
                same(&format!("{path}[{i}]"), x, y);
            }
        }
        (Value::String(x), Value::String(y)) if path.contains(".files.") => assert_eq!(plain(x), plain(y), "{path}"),
        (Value::String(x), Value::String(y)) if path.ends_with(".markdown") => {
            assert_eq!(blank(x), blank(y), "{path}");
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}

#[test]
fn covers_equal_the_stored_ones() {
    let cases = STORED["cases"].as_array().unwrap();
    assert!(cases.len() > 20);
    for case in cases {
        let doc = book(case["book"].as_str().unwrap(), &case["version"]);
        let pages = case["pages"].as_u64().unwrap() as usize;
        let cover = doc.cover_for(None, kind(case["sheet"].as_str().unwrap()), pages).unwrap();
        let key = &case["cover"]["key"];
        same(key.as_str().unwrap(), &case["cover"], &covers::write(key, &cover));
    }
}

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    engine.register_font("Open Sans", FACE).unwrap();
    engine
}

fn paperback(engine: &Engine) -> Result<Snapshot> {
    let version = json!({"id": "v", "binding": "perfect", "flaps": true, "isbn": "978-84-376-0494-7",
        "spineOverride": 15});
    engine.compose(&book("design-mirror", &version))
}

#[test]
fn a_sheet_is_composed_and_written_as_any_page() -> Result<()> {
    let engine = engine();
    let view = paperback(&engine)?;
    let cover = view.cover(Some("v"), SheetKind::Cover)?;
    let sheet = engine.compose(&cover.document)?;
    assert_eq!(cover.sheet.spine, 15.);
    let front = cover.panel(&sheet, Panel::Front).unwrap();
    let dots = sheet.styles().page.dpi / 25.4;
    assert!((front.width / dots - 148.).abs() < 0.01 && (front.height / dots - 220.).abs() < 0.01, "{front:?}");
    assert!(cover.guides().iter().any(|(guide, _)| *guide == Guide::Safe));
    let svg = sheet.export(Format::Svg)?.bytes;
    assert!(svg.starts_with(b"<"));
    // Another version or sheet is an error and never the first one.
    assert!(view.cover(Some("other"), SheetKind::Cover).is_err());
    assert!(view.cover(Some("v"), SheetKind::Jacket).is_err());
    Ok(())
}

#[cfg(all(feature = "raster", feature = "pdf"))]
#[test]
fn shadows_gradients_and_pictures_reach_every_writer() -> Result<()> {
    let engine = engine();
    let view = paperback(&engine)?;
    let cover = view.cover(None, SheetKind::Cover)?;
    let sheet = engine.compose(&cover.document)?;
    use postext_engine::{CancellationToken, ExportOptions};
    let cancel = CancellationToken::new();
    let options = ExportOptions { dpi: 40., ..Default::default() };
    let front = ExportOptions { region: cover.panel(&sheet, Panel::Front), ..options.clone() };
    let png = sheet.export_with(Format::Png, &front, &cancel, |_| {})?.bytes;
    let size = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    // 148 by 220 mm at 40 dpi.
    assert!(size(16).abs_diff(233) <= 1 && size(20).abs_diff(346) <= 1, "{} {}", size(16), size(20));
    let out = sheet.export_with(Format::Pdf, &options, &cancel, |_| {})?;
    assert!(out.bytes.starts_with(b"%PDF"));
    let shapes = |kind: &str| String::from_utf8_lossy(&out.bytes).matches(kind).count();
    // Drawings stay as paths, with their bitmaps inside.
    assert!(shapes("/Subtype /Form") > 3 && shapes("/Subtype /Image") > 2);
    assert!(out.diagnostics.iter().all(|d| d.code != "pdfRasterizedSvg"), "{:?}", out.diagnostics);
    let proof = cover.proof(&sheet, &ExportOptions { dpi: 40., ..Default::default() }, true, &cancel)?;
    let red = proof.rgba.as_chunks::<4>().0.iter().filter(|p| p[0] > 200 && p[1] < 80 && p[2] < 80).count();
    assert!(red > 100, "{red}");
    Ok(())
}
