//! Read inputs from the independent citation controls. The processor sees
//! only the item list, style, locale, options, clusters and selection.
#[cfg(not(feature = "csl"))]
fn main() {}
#[cfg(feature = "csl")]
fn main() {
    use postext_engine::citations::csl::{Cite, Cluster, Options, Processor};
    use serde_json::{Value, json};
    use std::{io::BufRead, time::Instant};
    let mut samples = json!({});
    let sources = std::env::args().any(|a| a == "--sources");
    let mut parser = postext_engine::Parser::new();
    let timed = std::env::args().any(|a| a == "--timings");
    fn text(v: &Value) -> String {
        v.as_str().unwrap_or("").into()
    }
    for line in std::io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let name = row["name"].as_str().unwrap();
        let options = &row["options"];
        let style = options["style"].as_str().unwrap();
        let tag = options["locale"].as_str().unwrap();
        let opts = Options {
            collapse_ranges: options["collapseRanges"].as_bool(),
            unnumbered_notes: options["unnumberedNotes"] == true,
        };
        let context = if sources {
            let root =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../cookbook").canonicalize().unwrap();
            let chapters = row["sources"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let path = root.join(f.as_str().unwrap()).canonicalize().unwrap();
                    assert!(path.starts_with(&root) && path.extension().is_some_and(|s| s == "md"));
                    let source = postext_engine::Source::new(std::fs::read_to_string(path).unwrap());
                    parser.read(i, &source, &Value::Null).unwrap()
                })
                .collect::<Vec<_>>();
            Some(postext_engine::citations::csl::Context::from_chapters(&chapters).unwrap())
        } else {
            None
        };
        let items = options["items"].as_array().map(Vec::as_slice).unwrap_or_default();
        let ids = row["ids"].as_array().map(|a| a.iter().map(text).collect::<Vec<_>>());
        let clusters = row["clusters"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|c| Cluster {
                items: c["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| Cite {
                        id: text(&v["id"]),
                        locator: text(&v["locator"]),
                        label: text(&v["label"]),
                        prefix: text(&v["prefix"]),
                        suffix: text(&v["suffix"]),
                        suppress_author: v["suppressAuthor"] == true,
                    })
                    .collect(),
                narrative: c["mode"] == "narrative",
                note_index: c["noteIndex"].as_u64().unwrap_or(0) as usize,
            })
            .collect::<Vec<_>>();
        let run = || -> postext_engine::Result<(Value, [f64; 4])> {
            let begin = Instant::now();
            let p = Processor::new(style, tag)?.with_options(opts);
            let created = Instant::now();
            let out = if let Some(ctx) = &context {
                ctx.format(&p, false, &postext_engine::CancellationToken::new())?
            } else {
                p.process(items, &clusters, ids.as_deref())?
            };
            let processed = Instant::now();
            let citations = out.citations.iter().map(|v| v.html()).collect::<Vec<_>>();
            let bib = out.bibliography;
            let entries = bib
                .entries
                .into_iter()
                .map(|v| {
                    let mut record = json!({"id":v.id,"html":v.html()});
                    if !v.label.is_empty() {
                        record["label"] = v.label.html().into();
                    }
                    record
                })
                .collect::<Vec<_>>();
            let result = json!({"kind":if p.is_note(){"note"}else{"in-text"},"numeric":p.is_numeric(),
                "terms":{"and":p.term("and","",false),"etAl":p.term("et-al","",false)},"citations":citations,
                "bibliography":{"entries":entries,"hangingIndent":bib.hanging_indent,"labelColumn":bib.label_column,
                  "entrySpacing":bib.entry_spacing},"numbers":out.numbers});
            let end = Instant::now();
            let times =
                [created - begin, processed - created, end - processed, end - begin].map(|d| d.as_secs_f64() * 1000.);
            Ok((result, times))
        };
        match run() {
            Ok((result, _)) => {
                let mut record = json!({"name":name,"result":result});
                if let Some(ctx) = &context {
                    let notes = record["result"]["kind"] == "note";
                    record["inputs"] = json!({"items":ctx.references().items(),"ids":ctx.selection(false),
                    "clusters":ctx.clusters().iter().map(|c|json!({"noteIndex":if notes{c.note_index}else{0},"mode":if c.narrative{"narrative"}else{"parenthetical"},
                        "items":c.items.iter().map(|i|{
                           let mut fields=json!({"id":i.id});
                           for (k,v) in [("prefix",i.prefix_runs().html()),("suffix",i.suffix_runs().html()),("locator",i.locator.clone()),("label",i.label.clone())]{
                               if !v.is_empty(){fields[k]=v.into();}
                           }
                           if i.suppress_author{fields["suppressAuthor"]=true.into();}
                           fields
                        }).collect::<Vec<_>>()})).collect::<Vec<_>>()});
                }
                println!("{record}");
                if timed
                    && matches!(
                        name,
                        "article"
                            | "apa/es-ES"
                            | "ieee/en-US"
                            | "chicago-notes-bibliography/en-US"
                            | "china-national-standard-gb-t-7714-2015-numeric/zh-CN"
                            | "sist02/ja-JP"
                    )
                {
                    let mut times = vec![];
                    for _ in 0..101 {
                        let (again, t) = run().unwrap();
                        assert_eq!(again, result);
                        times.push(t);
                    }
                    samples[name] = json!(times);
                }
            }
            Err(error) => println!("{}", json!({"name":name,"error":error.to_string()})),
        }
    }
    if timed {
        eprintln!("{}", json!({"backend":"rust","columns":["create","process","html","total"],"timings":samples}));
    }
}
