//! Repeat the publication probes directly through Cargo. Input preparation,
//! composition and byte comparisons are outside the measured interval.
#[cfg(all(feature = "publication", not(target_arch = "wasm32")))]
#[path = "support/allocations.rs"]
mod allocations;

#[cfg(all(feature = "publication", not(target_arch = "wasm32")))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{
        CancellationToken, Chapter, Document, Edit, Engine, ExportOptions, FontDescriptor, Format, Metadata,
        OpenOptions,
    };
    use serde_json::{Value, json};
    use std::{env, fs, path::PathBuf, time::Instant};

    let dir = PathBuf::from(env::args_os().nth(1).ok_or("missing reader input directory")?);
    let smoke = env::args_os().any(|a| a == "--smoke");
    let file: Value = serde_json::from_slice(&fs::read(dir.join("reader.json"))?)?;
    let mut engine = Engine::new();
    for (i, font) in file["descriptors"].as_array().ok_or("missing faces")?.iter().enumerate() {
        let mut face = FontDescriptor::new(font["family"].as_str().ok_or("missing family")?).style(
            u16::try_from(font["weight"].as_u64().ok_or("missing weight")?)?,
            font["italic"].as_bool().ok_or("missing style")?,
        );
        face.redistributable = false;
        engine.register_font(face, fs::read(dir.join(format!("font-{i}")))?)?;
    }
    let cancel = CancellationToken::new();
    let mut rows = vec![];
    for (i, sample) in file["fixtures"].as_array().ok_or("missing inputs")?.iter().enumerate() {
        let key = sample["key"].as_str().ok_or("missing key")?;
        assert!(!key.is_empty() && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'));
        let v = &sample["metadata"];
        let field = |k: &str| v[k].as_str().unwrap().to_string();
        let data = fs::read(dir.join(format!("source-{i}")))?;
        let doc = if sample["archive"] == true {
            OpenOptions { locale: Some(field("language")), ..Default::default() }.open(data.into())?
        } else {
            Document::book(
                "Untitled",
                &field("language"),
                vec![Chapter::new("document.md", "", String::from_utf8(data)?)],
                sample["config"].clone(),
            )?
        };
        let options = ExportOptions {
            embed_fonts: false,
            metadata: Metadata {
                title: field("title"),
                identifier: field("identifier"),
                language: field("language"),
                creators: serde_json::from_value(v["creators"].clone())?,
                modified: field("modified"),
                ..Default::default()
            },
            ..Default::default()
        };
        let change = &sample["edit"];
        let offset = |name: &str| usize::try_from(change[name].as_u64().unwrap()).unwrap();
        let mut session = engine.session(doc)?;
        let original = session.compose()?;
        let edited = session
            .edit(Edit::new(
                &original,
                0,
                offset("start")..offset("end"),
                change["text"].as_str().ok_or("missing edit")?,
            ))?
            .snapshot;
        let fresh = engine.compose(edited.document())?;
        assert!(fresh.pages().eq(edited.pages()));
        assert_eq!(fresh.diagnostics(), edited.diagnostics());
        for (rev, view) in [&original, &edited].into_iter().enumerate() {
            let id = format!("{key}-{rev}");
            for (file, format) in
                [("flow.epub", Format::Epub), ("flow.html", Format::HtmlReflowable), ("fixed.html", Format::Html)]
            {
                let expected = fs::read(dir.join(&id).join(file))?;
                let run = |snapshot: &postext_engine::Snapshot| snapshot.export_with(format, &options, &cancel, |_| {});
                assert!(run(view)?.bytes == expected, "binding difference in {id}/{file}");
                if rev == 1 {
                    assert!(run(&fresh)?.bytes == expected, "fresh difference in {id}/{file}");
                }
                let mut row = json!({"id":id,"file":file,"bytes":expected.len()});
                if !smoke {
                    let mut times = [0.; 101];
                    let mut requests = [0; 101];
                    let mut sizes = [0; 101];
                    for n in -4i32..101 {
                        let before = allocations::totals();
                        let start = Instant::now();
                        let output = run(view)?;
                        let ms = start.elapsed().as_secs_f64() * 1000.;
                        let after = allocations::totals();
                        assert!(output.bytes == expected, "{id}/{file} changed");
                        if let Ok(index) = usize::try_from(n) {
                            times[index] = ms;
                            requests[index] = after.0 - before.0;
                            sizes[index] = after.1 - before.1;
                        }
                    }
                    times.sort_by(f64::total_cmp);
                    requests.sort_unstable();
                    sizes.sort_unstable();
                    row["ms"] = json!([times[50], times[95], times[99]]);
                    row["requests"] = requests[50].into();
                    row["allocatedBytes"] = sizes[50].into();
                }
                rows.push(row);
            }
        }
    }
    println!("{}", json!({"iterations":if smoke{1}else{101},"results":rows}));
    Ok(())
}

#[cfg(any(not(feature = "publication"), target_arch = "wasm32"))]
fn main() {
    eprintln!("Use the native publication feature");
}
