//! Generate and time the Word interoperability controls without a host runtime.
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Chapter, Document, Engine, ExportOptions, FontDescriptor, Format};
    use serde_json::{Value, json};
    use std::{
        env, fs,
        io::{self, BufRead},
        path::{Path, PathBuf},
        sync::Arc,
        time::Instant,
    };
    let out = PathBuf::from(env::args_os().nth(1).ok_or("missing output directory")?);
    fs::create_dir(&out)?;
    let bench = env::args().any(|a| a == "--bench");
    let inspect = env::args().any(|a| a == "--inspect");
    let font: Arc<[u8]> =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/web/public/fonts/Lora-Regular.ttf"))?.into();
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans", "Source Code Pro", "Courier New", "monospace"] {
        for weight in [400, 600, 700] {
            for italic in [false, true] {
                engine.register_font(FontDescriptor::new(family).style(weight, italic), font.clone())?;
            }
        }
    }
    let mut times: Vec<Value> = vec![];
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line?)?;
        let id = input["id"].as_str().ok_or("missing id")?;
        assert!(
            id.starts_with(|c: char| c.is_ascii_alphanumeric())
                && id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.'))
        );
        let v = input["variant"].as_str().ok_or("missing variant")?;
        let chapters = input["chapters"]
            .as_array()
            .ok_or("missing chapters")?
            .iter()
            .map(|c| {
                Chapter::new(
                    c["id"].as_str().unwrap(),
                    c["title"].as_str().unwrap_or_default(),
                    c["markdown"].as_str().unwrap(),
                )
            })
            .collect();
        let now = Instant::now();
        let doc = if let Some(files) = input["files"].as_object() {
            use base64::{Engine as _, engine::general_purpose::STANDARD};
            use postext_engine::{CONFIG_VERSION, OpenOptions};
            let mut entries = std::collections::BTreeMap::<String, Arc<[u8]>>::new();
            for (file, data) in files {
                entries.insert(file.clone(), STANDARD.decode(data.as_str().ok_or("media encoding")?)?.into());
            }
            let mut items = vec![];
            for c in input["chapters"].as_array().unwrap() {
                let file = c["id"].as_str().unwrap();
                items.push(json!({"file":file,"title":c["title"]}));
                entries.insert(file.into(), Arc::from(c["markdown"].as_str().unwrap().as_bytes()));
            }
            let preset = json!({"name":input["title"],"id":"word-proof","version":2,"configVersion":CONFIG_VERSION,"locale":"en-us",
                 "config":input["config"],"chapters":items,"resources":input["resources"]});
            entries.insert("preset.json".into(), serde_json::to_vec(&preset)?.into());
            OpenOptions::default().from_provider(Arc::new(entries))?
        } else {
            Document::book(input["title"].as_str().unwrap(), "en-us", chapters, input["config"].clone())?
        }
        // Both paths consume the host's resolved, direct settings. A
        // project still supplies its files and localized resource types.
        .with_config(input["config"].clone())?;
        let manuscript = doc.manuscript()?;
        if inspect && v == "semantic" {
            if id == "body-semantic" {
                fs::write(out.join("settings.json"), serde_json::to_vec(doc.resolved_styles()?.settings.as_ref())?)?;
            }
            let chapter = manuscript.chapter(0).unwrap();
            let mut rows = vec![];
            for (i, b) in chapter.blocks().enumerate() {
                let r = chapter.range(i).unwrap();
                let spans = b
                    .text
                    .runs()
                    .map(|(s, t)| json!([t, format!("{:?}", s.role), s.range, s.replacement, format!("{:?}", s.attrs)]))
                    .collect::<Vec<_>>();
                let offsets = (0..b.text.units()).map(|i| b.text.original(i)).collect::<Vec<_>>();
                rows.push(json!([
                    format!("{:?}", b.kind),
                    [r.start.utf16, r.end.utf16],
                    b.footnote.as_deref(),
                    format!("{:?}", b.attrs),
                    b.text.value.as_ref(),
                    spans,
                    offsets
                ]));
            }
            eprintln!("{}", json!([id, rows]));
        }
        let mut options = ExportOptions::default();
        options.metadata.title = input["title"].as_str().unwrap_or_default().into();
        options.metadata.creators = vec![input["author"].as_str().unwrap_or_default().into()];
        options.metadata.modified = input["date"].as_str().unwrap_or_default().into();
        options.word.export_id = input["exportId"].as_str().map(str::to_owned);
        let format = match v {
            "semantic" => Format::DocxSemantic,
            "formatted" => Format::Docx,
            "facsimile" => Format::DocxFacsimile,
            _ => return Err("unknown variant".into()),
        };
        let mut views = vec![];
        if v == "facsimile" {
            if doc.chapter_count() == 1 {
                views.push(engine.compose(&doc)?);
            } else {
                for c in doc.chapters() {
                    let volume = Document::book(
                        input["title"].as_str().unwrap(),
                        "en-us",
                        vec![c.clone()],
                        input["config"].clone(),
                    )?
                    .with_config(input["config"].clone())?;
                    views.push(engine.compose(&volume)?);
                }
            }
        }
        let layout = now.elapsed().as_secs_f64() * 1000.;
        let cancel = CancellationToken::new();
        let write = || {
            if v == "facsimile" {
                postext_engine::publication::word::facsimile(&views, &options, &cancel, |_| {})
            } else {
                manuscript.export_with(format, &options, &cancel, |_| {})
            }
        };
        let now = Instant::now();
        let result = write()?;
        let publish = now.elapsed().as_secs_f64() * 1000.;
        let bytes = result.bytes;
        fs::write(out.join(format!("{id}.docx")), &bytes)?;
        let mut stat = json!({"id":id,"bytes":bytes.len(),"layout":layout,"publish":publish,"warnings":result.diagnostics.iter().map(|d|d.code).collect::<Vec<_>>()});
        assert_eq!(write()?.bytes, bytes);
        if bench
            && [
                "eq-inline-",
                "eq-repeat-",
                "marks-",
                "pic-png-",
                "tbl-body-",
                "tbl-group-",
                "tbl-tall-",
                "tbl-image-svg-",
                "note-body-auto-ccw-",
                "figure-note-body-auto-cw-",
            ]
            .iter()
            .any(|prefix| id.starts_with(prefix))
        {
            let mut samples = vec![];
            for _ in 0..101 {
                let now = Instant::now();
                let sample = write()?;
                let elapsed = now.elapsed().as_secs_f64() * 1000.;
                assert_eq!(sample.bytes, bytes);
                let read = Instant::now();
                let parsed = postext_engine::publication::word::WordDocument::open(sample.bytes)?;
                let open = read.elapsed().as_secs_f64() * 1000.;
                let apply = Instant::now();
                let revision = parsed.apply(&doc)?;
                let back = apply.elapsed().as_secs_f64() * 1000.;
                assert!(!revision.changed());
                samples.push([elapsed, open, back]);
            }
            stat["samples"] = json!(samples);
        }
        times.push(stat);
    }
    println!("{}", json!({"engine":"rust","times":times}));
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {}
