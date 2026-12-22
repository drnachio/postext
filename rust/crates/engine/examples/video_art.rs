//! Inspect real video assets, clipped drawing and in-memory exports.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    Document, Engine, OpenOptions, Rect, ResourceProvider, Result, Snapshot,
    vdt::{Image, Object},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead};
use std::sync::{Arc, Mutex};

const STILL: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");
const MOVIE: &[u8] = include_bytes!("../../../../cookbook/pendulum-lab-video-players/assets/pendulum-small.mp4");

struct Store {
    files: BTreeMap<String, Arc<[u8]>>,
    reads: Mutex<Vec<String>>,
}
impl ResourceProvider for Store {
    fn file_size(&self, key: &str) -> Result<Option<usize>> {
        self.files.file_size(key)
    }
    fn read(&self, key: &str) -> Result<Arc<[u8]>> {
        self.reads.lock().unwrap().push(key.to_owned());
        self.files.read(key)
    }
}
fn source(row: &Value) -> Result<(Document, Arc<Store>)> {
    let manifest = json!({"name":"Puerto","id":"puerto","version":1,"configVersion":postext_engine::CONFIG_VERSION,
        "locale":"es","markdown":"one.md","config":row["config"],"resources":[row["resource"]]});
    let store = Arc::new(Store {
        files: BTreeMap::from([
            ("one.md".into(), Arc::from(row["markdown"].as_str().unwrap().as_bytes())),
            ("preset.json".into(), Arc::from(manifest.to_string().as_bytes())),
            ("lamp.png".into(), Arc::from(STILL)),
            ("reel.mp4".into(), Arc::from(MOVIE)),
        ]),
        reads: Mutex::default(),
    });
    let doc = OpenOptions::default().from_provider(store.clone())?;
    let doc = if row["compact"] == true { doc.resolve_bundle_media()? } else { doc };
    Ok((doc, store))
}

fn artwork(view: &Snapshot) -> (usize, &Image, Rect) {
    view.pages()
        .enumerate()
        .find_map(|(page, p)| {
            p.fragments.iter().find_map(|f| match f.object.as_deref() {
                Some(Object::Image(img)) if img.id.as_ref() == "ship" => {
                    Some((page, img, f.transform.bounds(img.bounds)))
                }
                _ => None,
            })
        })
        .unwrap()
}
fn box_value(r: Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}
#[path = "support/video_ink.rs"]
mod video_ink;
use video_ink::items;
fn review(view: &Snapshot) -> Result<Value> {
    let (page, img, rect) = artwork(view);
    let list = view.display_list(page)?;
    let clipped = view.display_region(page, Rect::new(rect.x + rect.width / 2., rect.y + rect.height / 2., 2., 2.))?;
    let outside = view.display_region(page, Rect::new(-8., -8., 1., 1.))?;
    assert!(outside.commands.is_empty());
    let drawings = items(&list);
    assert_eq!(items(&clipped), drawings);
    let body = box_value(Rect::new(0., 0., img.bounds.width, img.bounds.height));
    let video = img.video.as_ref().unwrap();
    let triangle = video.play_mark.as_ref().map(|m| m.triangle().map(|p| [p.x, p.y]).to_vec()).unwrap_or_default();
    let runs = video
        .qr
        .as_ref()
        .map(|q| q.runs().map(|r| json!({"x":r.x,"y":r.y,"w":r.width,"h":r.height})).collect::<Vec<_>>())
        .unwrap_or_default();
    #[cfg(feature = "publication")]
    let data = video.exchange();
    #[cfg(not(feature = "publication"))]
    let data = Value::Null;
    Ok(json!({"page":page,"pages":view.page_count(),"body":body,"placed":box_value(rect),
        "file":img.file.as_deref(),"alt":img.alt.as_ref(),"video":data,"triangle":triangle,"runs":runs,"items":drawings}))
}

#[cfg(feature = "publication")]
#[path = "support/video_export.rs"]
mod video_export;

#[cfg(feature = "publication")]
fn publish(engine: &Engine, row: &Value, iterations: usize, idml_only: bool) -> Result<Value> {
    use postext_engine::Format;
    let mut output = vec![];
    for (name, format) in [
        ("svg", Format::Svg),
        ("png", Format::Png),
        ("pdf", Format::Pdf),
        ("html", Format::Html),
        ("html-flow", Format::HtmlReflowable),
        ("epub", Format::Epub),
        ("epub-fixed", Format::EpubFixed),
        ("docx", Format::Docx),
        ("facsimile", Format::DocxFacsimile),
        ("idml", Format::Idml),
        ("jats", Format::Jats),
        ("scorm", Format::Scorm),
    ] {
        if idml_only && name != "idml" {
            continue;
        }
        let (doc, store) = source(row)?;
        let view = engine.compose(&doc)?;
        let mut rec = timings::Recorder::default();
        let mut status = Value::Null;
        for i in 0..iterations + 5 {
            let result = rec.time("export", || view.export(format));
            let report = match result {
                Ok(book) => {
                    json!({"bytes":book.bytes.len(),"issues":book.diagnostics.iter().map(|d|d.code).collect::<Vec<_>>(),
                    "files":book.files.len()})
                }
                Err(e) => json!({"error":e.to_string()}),
            };
            if i == 0 {
                status = report;
            } else {
                assert_eq!(report, status);
            }
            if i == 4 {
                rec = timings::Recorder::default();
            }
        }
        video_export::write(&view, row["key"].as_str().unwrap(), name, format)?;
        let reads = store.reads.lock().unwrap().clone();
        output.push(json!({"format":name,"result":status,"reads":reads,
            "ms":rec.samples["export"],"requests":rec.requests["export"],"bytes":rec.bytes["export"]}));
    }
    Ok(output.into())
}

fn probe(engine: &Engine, row: &Value, iterations: usize) -> Result<Value> {
    let (doc, store) = source(row)?;
    let view = engine.compose(&doc)?;
    let control = review(&view)?;
    let mut rec = timings::Recorder::default();
    for i in 0..iterations + 5 {
        let next = rec.time("compose", || engine.compose(&doc))?;
        let (page, _, rect) = artwork(&next);
        let full = rec.time("display", || next.display_list(page))?;
        let partial = rec.time("clip", || next.display_region(page, rect))?;
        let replayed = rec.time("replay", || {
            let mut count = 0usize;
            full.replay_expanded(|command| {
                std::hint::black_box(command);
                count += 1;
                Ok::<_, postext_engine::Error>(())
            })?;
            Ok::<_, postext_engine::Error>(count)
        })?;
        assert!(replayed >= full.commands.len());
        assert_eq!(items(&full), items(&partial));
        if i == 4 {
            rec = timings::Recorder::default();
        }
        if i == iterations + 4 {
            assert_eq!(review(&next)?, control);
        }
    }
    let reads = store.reads.lock().unwrap().clone();
    assert_eq!(reads, ["preset.json", "one.md"]);
    let report = json!({"key":row["key"],"control":control,"ms":rec.samples,"requests":rec.requests,"bytes":rec.bytes});
    #[cfg(feature = "publication")]
    let mut report = report;
    #[cfg(feature = "publication")]
    if std::env::args().any(|a| a == "--idml-only") {
        report["exports"] = publish(engine, row, iterations, true)?;
    } else if matches!(
        row["key"].as_str(),
        Some(
            "compact-empty-local"
                | "compact-poster-local"
                | "expanded-empty-watch"
                | "expanded-poster-watch"
                | "cw-empty"
        )
    ) && std::env::args().any(|a| a == "--publish")
    {
        report["exports"] = publish(engine, row, iterations, false)?;
    }
    Ok(report)
}

fn main() -> Result<()> {
    #[cfg(not(feature = "publication"))]
    if std::env::args().any(|flag| matches!(flag.as_str(), "--idml-only" | "--publish")) {
        return Err(postext_engine::Error::Unsupported("publication feature required".into()));
    }
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, &include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf")[..])?;
    }
    let samples = if std::env::args().any(|s| s == "--smoke") { 2 } else { 101 };
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        println!("{}", probe(&engine, &row, samples)?);
    }
    Ok(())
}
