//! Read case selectors from the hosted control. Never consume output XML,
//! diagnostics, asset bytes or archives when generating the Rust record.
#[cfg(feature = "publication")]
#[path = "../tests/common/scholarly.rs"]
mod fixtures;
#[cfg(not(feature = "publication"))]
fn main() {}
#[cfg(feature = "publication")]
fn main() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use postext_engine::{CancellationToken, ExportOptions, Format, publication::scholarly::*};
    use serde_json::{Value, json};
    use std::{io::BufRead, time::Instant};
    let mut samples = json!({});
    let timed = std::env::args().any(|a| a == "--timings");
    let token = CancellationToken::new();
    for line in std::io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let source = row["source"].as_str().unwrap();
        let format = if row["format"] == "bits" { Format::Bits } else { Format::Jats };
        let doc = fixtures::fixture(source);
        let v = &row["options"];
        let doc = if v["citations"].is_object() {
            let mut cfg = doc.config().clone();
            cfg["citations"] = v["citations"].clone();
            doc.with_config(cfg).unwrap()
        } else {
            doc
        };
        let opt = |k: &str| v[k].as_str().unwrap_or("");
        let options = ExportOptions {
            scholarly: Options {
                tag_set: match opt("tagSet") {
                    "authoring" => TagSet::Authoring,
                    "archiving" => TagSet::Archiving,
                    _ => TagSet::Publishing,
                },
                jats_version: if opt("version") == "1.3" { JatsVersion::V13 } else { JatsVersion::V14 },
                bits_version: if opt("version") == "2.1" { BitsVersion::V21 } else { BitsVersion::V22 },
                math: match opt("math") {
                    "tex" => MathMode::Tex,
                    "mathml" => MathMode::MathMl,
                    _ => MathMode::Both,
                },
                reference_style: if opt("citationStyle") == "configured" {
                    ReferenceStyle::Configured
                } else {
                    ReferenceStyle::Numbered
                },
                references: match opt("references") {
                    "mixed" => References::Mixed,
                    "element" => References::Element,
                    _ => References::Both,
                },
                asset_dir: opt("assetDir").into(),
                profile: match opt("profile") {
                    "pmc" => Profile::Pmc,
                    "scielo" => Profile::Scielo,
                    _ => Profile::General,
                },
                ..Options::default()
            },
            ..ExportOptions::default()
        };
        let generate = || doc.manuscript().unwrap().scholarly(format, &options).unwrap();
        let record = generate();
        let warnings: Vec<_> = record
            .findings
            .iter()
            .map(|w| {
                let mut item = json!({"code":w.code,"message":w.message});
                if let Some(p) = &w.path {
                    item["path"] = json!(p);
                }
                item
            })
            .collect();
        let assets: Vec<_> = record
            .assets
            .iter()
            .zip(&record.asset_ids)
            .map(|(f, id)| {
                json!({
                    "path":f.name,"mediaType":f.mime,"resourceId":id,"bytes":STANDARD.encode(&f.bytes)
                })
            })
            .collect();
        let mut output = json!({"format":row["format"],"source":source,"options":v,"xml":record.xml,"warnings":warnings,"assets":assets});
        let package = |result: &Record, kind| result.package(kind, "paper", None, options.max_bytes, &token).unwrap();
        if v.as_object().unwrap().keys().all(|k| k == "citationStyle") {
            if source != "lantern" {
                for (key, kind) in [("zip", Package::Zip), ("pmc", Package::Pmc), ("meca", Package::Meca)] {
                    output["packages"][key] = json!(STANDARD.encode(package(&record, kind)));
                }
            }
            if source == "article" && format == Format::Jats {
                let batch = Deposit {
                    name: "Alice Tester",
                    email: "alice@example.org",
                    registrant: "Example Field Press",
                    timestamp: "20261201090000",
                    batch_id: None,
                };
                output["crossref"] = json!(
                    crossref_deposit(&[(&record, "https://example.org/article")], &batch, options.max_bytes, &token)
                        .unwrap()
                );
            }
            if timed {
                let mut times = vec![];
                for _ in 0..101 {
                    let start = Instant::now();
                    let result = generate();
                    let mid = Instant::now();
                    let bytes = package(&result, Package::Meca);
                    let end = Instant::now();
                    assert_eq!(result.xml, record.xml);
                    times.push(json!([
                        (mid - start).as_secs_f64() * 1000.,
                        (end - mid).as_secs_f64() * 1000.,
                        result.xml.len(),
                        bytes.len()
                    ]));
                }
                samples[format!("{}-{source}", row["format"].as_str().unwrap())] = json!(times);
            }
        }
        println!("{output}");
    }
    if timed {
        eprintln!(
            "{}",
            json!({"backend":"rust","columns":["publish","meca","xmlBytes","mecaBytes"],"samples":samples})
        );
    }
}
