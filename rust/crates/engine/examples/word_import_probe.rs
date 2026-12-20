//! Native-only Word import and review probe. Input is a stream of case
//! identifiers and, for review, the original chapters. Expected text and
//! expected changes are deliberately not passed to either operation.
#[cfg(feature = "publication")]
#[path = "support/word.rs"]
mod shared;
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::Document;
    use postext_engine::publication::word::{ChapterMode, Import, ImportOptions, Revision, WordDocument, WordVariant};
    use serde_json::{Value, json};
    use shared::{edits, project};
    use std::{
        env, fs,
        io::{self, BufRead},
        path::PathBuf,
        sync::Arc,
        time::Instant,
    };
    fn review(r: &Revision) -> Value {
        let (variant, writer, design) = match r.variant {
            WordVariant::Semantic => ("semantic", "semantic", Some("plain")),
            WordVariant::Formatted => ("formatted", "semantic", Some("book")),
            WordVariant::Facsimile => ("facsimile", "formatted", None),
        };
        let chapters = r
            .document
            .chapters()
            .map(|c| json!({"id":&*c.file,"title":&*c.title,"markdown":c.source.text()}))
            .collect::<Vec<_>>();
        let edits = edits(r);
        let comments = r
            .comments
            .iter()
            .map(|c| {
                let mut item = json!({"start":c.start.utf16,"end":c.end.utf16,"text":c.text});
                if let Some(target) = &c.resource {
                    item["resourceId"] = target.id.as_ref().into();
                    item["field"] = target.field.to_string().into();
                } else {
                    item["chapter"] = c.chapter.as_str().into();
                }
                if let Some(author) = &c.author {
                    item["author"] = author.as_str().into();
                }
                item
            })
            .collect::<Vec<_>>();
        let mut value = json!({"variant":variant,"writer":writer,"exportId":r.export_id,"chapters":chapters,"edits":edits,"comments":comments,"changed":r.changed()});
        if let Some(d) = design {
            value["design"] = d.into();
        }
        value
    }
    let root = PathBuf::from(env::args_os().nth(1).ok_or("missing input directory")?);
    let bench = env::args().any(|s| s == "--bench");
    let single = ImportOptions { chapters: ChapterMode::Single, ..Default::default() };
    let chapters = |book: &Import| -> Vec<_> {
        book.chapters.iter().map(|c| json!({"title":&*c.title,"markdown":c.source.text()})).collect()
    };
    let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.;
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line?)?;
        let id = input["id"].as_str().ok_or("id required")?;
        // Placement controls include decimal widths, e.g. 0.4.
        if !id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            || !id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        {
            return Err("invalid control id".into());
        }
        let bytes: Arc<[u8]> = fs::read(root.join(format!("{id}.docx")))?.into();
        let read = || WordDocument::open(bytes.clone());
        let original = input["chapters"].as_array().map(|r| project(r)).transpose()?;
        let merge = |source: &Document| read()?.apply(source);
        let a = Instant::now();
        let doc = match read() {
            Ok(doc) => doc,
            Err(e) => {
                println!("{}", json!({"id":id,"error":e.to_string()}));
                continue;
            }
        };
        let b = Instant::now();
        let one = doc.import(&single)?;
        let c = Instant::now();
        let split = doc.import(&ImportOptions::default())?;
        let d = Instant::now();
        let outcome = original.as_ref().map(merge).transpose();
        let e = Instant::now();
        let pictures = one
            .pictures
            .iter()
            .map(|p| {
                let mut item = json!({"id":p.id,"path":p.path});
                if let Some(alt) = &p.alt {
                    item["alt"] = alt.as_str().into();
                }
                item
            })
            .collect::<Vec<_>>();
        let tables = one.tables.iter().map(|t| json!({"id":t.id,"model":t.model})).collect::<Vec<_>>();
        let mut row = json!({"id":id,"blocks":doc.block_count(),"title":doc.title(),"author":doc.author(),
            "single":chapters(&one),"split":chapters(&split),"pictures":pictures,"tables":tables,
            "skipped":one.skipped_pictures,"headingNotes":one.dropped_heading_notes});
        let mut times = json!({"id":id,"bytes":bytes.len(),"read":ms(a,b),"single":ms(b,c),"split":ms(c,d)});
        match outcome {
            Ok(Some(result)) => {
                times["apply"] = ms(d, e).into();
                row["result"] = review(&result);
                row["diagnostics"] = json!(result.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>());
            }
            Err(err) => row["reviewError"] = err.to_string().into(),
            Ok(None) => {}
        }
        if bench
            && matches!(
                id,
                "marks-semantic"
                    | "marks-formatted"
                    | "marks-facsimile"
                    | "edit-01-marks-formatted"
                    | "postext-old-lantern"
                    | "eq-integral-formatted"
                    | "eq-repeat-semantic"
                    | "eq-matrix-formatted"
            )
        {
            let mut samples = Vec::new();
            for _ in 0..101 {
                let t = Instant::now();
                let doc = read()?;
                let t1 = Instant::now();
                let fresh = doc.import(&single)?;
                let t2 = Instant::now();
                let mut sample = vec![ms(t, t1), ms(t1, t2)];
                if let Some(source) = &original {
                    let applied = merge(source)?;
                    sample.push(ms(t2, Instant::now()));
                    assert_eq!(review(&applied), row["result"]);
                }
                assert_eq!(chapters(&fresh), row["single"].as_array().unwrap().as_slice());
                samples.push(sample);
            }
            times["samples"] = json!(samples);
        }
        let book = split.into_document("en", json!({}))?;
        assert_eq!(book.resources().len(), one.pictures.len() + one.tables.len());
        row["times"] = times;
        println!("{row}");
    }
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication to run the DOCX probe");
}
