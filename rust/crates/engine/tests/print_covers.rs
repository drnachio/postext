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
    from_case(&STORED["books"][name], version)
}

fn from_case(book: &Value, version: &Value) -> Document {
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
        let name = key.as_str().unwrap();
        let actual = covers::write(key, &cover);
        if matches!(kind(case["sheet"].as_str().unwrap()), SheetKind::EndpaperFront | SheetKind::EndpaperBack) {
            // #2840. The stored 1.x drawing, including its fallback at
            // the origin, is still correct for an explicit sheet design.
            let mut sample = STORED["books"][case["book"].as_str().unwrap()].clone();
            let base = sample["manifest"]["config"]["cover"].clone();
            sample["manifest"]["config"]["cover"]["sheets"]["endpapers"] = base;
            let explicit = from_case(&sample, &case["version"])
                .cover_for(None, kind(case["sheet"].as_str().unwrap()), pages)
                .unwrap();
            same(name, &case["cover"], &covers::write(key, &explicit));
            // In the inherited design only `one`, its three dependants
            // and `seven` hang from the absent front. Check every other
            // frame, notice and drawing against the original.
            let mut expected = case["cover"].clone();
            let absent = ["one", "two", "three", "four", "seven"];
            let removed = |item: &Value| item["name"].as_str().is_some_and(|name| absent.contains(&name));
            let frames = expected["template"]["frames"].as_array_mut().unwrap();
            assert_eq!(frames.iter().filter(|f| removed(f)).count(), absent.len());
            frames.retain(|f| !removed(f));
            expected["issues"].as_array_mut().unwrap().retain(|notice| match notice["kind"].as_str() {
                Some("coverTextBoxAnchor" | "coverTextBoxNext") => !removed(notice),
                Some("coverSlotRepeated") => notice["slot"] != "one",
                _ => true,
            });
            expected["markdown"] = "::::page{template=\"postext-cover\"}\n::::".into();
            same(name, &expected, &actual);
        } else {
            same(name, &case["cover"], &actual);
        }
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

/// A shared design cannot put front and spine boxes at (0,0) on
/// both endpapers. Only the inherited design is panel-dependent.
#[test]
fn inherited_boxes_follow_the_panels_of_the_sheet() -> Result<()> {
    let source = r#":::frame{slot="sub"}
Dependent
:::
:::frame{slot="hand"}
Hand placed
:::
:::frame{slot="title"}
Outer title
:::
:::frame{slot="leaf" sheet="endpapers"}
Leaf only
:::
:::frame{slot="missing"}
Typo
:::"#;
    for name in ["design-plain", "design-rtl"] {
        let mut sample = STORED["books"][name].clone();
        sample["cover"] = source.into();
        let item = |name: &str, to: Option<&str>| {
            let mut b = json!({"name":name,"rect":{"x":2,"y":3,"width":44,"height":20}});
            if let Some(to) = to {
                b["anchor"] = json!({"to":to,"edge":"top"});
            }
            b
        };
        let boxes = json!([
            item("sub", Some("title")),
            item("hand", None),
            item("leaf", Some("flyleaf")),
            item("title", Some("front")),
            item("bad", Some("typo"))
        ]);
        let version = json!({"id":"v","binding":"case-flat","flaps":true});
        let config = &mut sample["manifest"]["config"];
        config["cover"] = json!({"textBoxes":boxes});
        let doc = from_case(&sample, &version);
        for kind in [SheetKind::Cover, SheetKind::Jacket, SheetKind::EndpaperFront, SheetKind::EndpaperBack] {
            let end = matches!(kind, SheetKind::EndpaperFront | SheetKind::EndpaperBack);
            let result = doc.cover_for(None, kind, 200)?;
            let chapter = result.document.chapter(0).unwrap();
            let text = chapter.source.text();
            assert!(text.contains("Hand placed"));
            assert_eq!(text.contains("Leaf only"), end);
            assert_eq!(text.contains("Dependent"), !end);
            assert_eq!(text.contains("Outer title"), !end);
            assert_eq!(result.notices.iter().filter(|n| n.kind == "coverTextBoxAnchor").count(), 1);
            assert_eq!(result.notices.iter().filter(|n| n.kind == "coverSlotUnknown").count(), 1);
        }
        let mut directed = sample.clone();
        let body = format!("{source}\n:::frame{{slot=title sheet=endpapers}}\nExplicit request\n:::");
        directed["cover"] = body.clone().into();
        let leaf = from_case(&directed, &version).cover_for(None, SheetKind::EndpaperBack, 200)?;
        let issue = leaf.notices.iter().find(|n| n.kind == "coverSlotUnknown" && n.data["slot"] == "title").unwrap();
        assert_eq!(issue.data["sourceStart"], body.rfind(":::frame").unwrap());
        assert!(!leaf.document.chapter(0).unwrap().source.text().contains("Explicit request"));

        // A bad anchor in a design supplied for this very sheet still
        // uses the author's fallback rectangle and raises the warning.
        sample["manifest"]["config"]["cover"]["sheets"]["endpapers"] = json!({"textBoxes":boxes});
        let own = from_case(&sample, &version).cover_for(None, SheetKind::EndpaperBack, 200)?;
        assert!(own.document.chapter(0).unwrap().source.text().contains("Outer title"));
        assert_eq!(own.notices.iter().filter(|n| n.kind == "coverTextBoxAnchor").count(), 2);
    }
    Ok(())
}
