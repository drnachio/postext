//! A mixed book for PDF publication benchmarks, composed once per process.
use crate::support;
use postext_engine::{CONFIG_VERSION, Engine, ExportOptions, Metadata, OpenOptions, Snapshot};
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write, sync::Arc, time::Instant};

pub fn book(count: usize) -> Result<(Snapshot, ExportOptions, f64), Box<dyn std::error::Error>> {
    let mut source = String::new();
    for i in 1..=count {
        if i > 1 {
            source.push_str("\n\n:::pagebreak\n\n");
        }
        write!(
            source,
            ":::paragraphs{{style=first}}\n{} at station {i}. The *morning train* followed a river between two hills. At the old bridge we stopped to count the arches and draw a plan of the town.\n:::\n\n",
            ["Half past six", "Light fell", "“Meet me", "A train", "Ball games", "Hall doors"][i % 6]
        )?;
        match i % 4 {
            0 => source.push_str("![An arch over a river](map.svg)"),
            1 => write!(
                source,
                "| Stop | Minute |\n| --- | ---: |\n| River | {} |\n| Park | {} |",
                i % 60,
                (i + 7) % 60
            )?,
            2 => source
                .push_str("We heard the birds sing in the distance. [Listen to the choir](https://example.org/birds)."),
            _ => source.push_str("Rain fell over the dark windows. **Three** blue seats were empty."),
        }
    }
    let svg=br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><path d="M5 80 Q100 0 195 80" fill="none" stroke="#404040" stroke-width="8"/><path d="M0 94 H200" stroke="#146078" stroke-width="8"/></svg>"##;
    let manifest = json!({"version":2,"id":"river","name":"Near the river","locale":"en-us",
        "configVersion":CONFIG_VERSION,"config":{
            "layout":{"layoutType":"single"},"locale":"en-us",
            "paragraphStyles":[{"id":"first","dropCap":{"lines":2,"punctuation":"hang"}}],
            "pdfGeneration":{"conformance":["pdfa-2u","pdfua-1"]}},
        "chapters":[{"file":"notes.md","title":""}],
        "resources":[{"id":"map","kind":"svg","file":"resources/map.svg",
                     "typeId":"figure","width":200,"height":100}]});
    let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
        ("preset.json".into(), Arc::from(manifest.to_string().into_bytes())),
        ("notes.md".into(), Arc::from(source.into_bytes())),
        ("resources/map.svg".into(), Arc::from(&svg[..])),
    ]);
    let mut engine = Engine::with_fonts(support::fonts()?);
    engine.options_mut().strict_fonts = true;
    let doc = OpenOptions::default().from_provider(Arc::new(files))?;
    let clock = Instant::now();
    let view = engine.compose(&doc)?;
    let compose = clock.elapsed().as_secs_f64() * 1000.;
    let options = ExportOptions {
        metadata: Metadata {
            identifier: "urn:uuid:44775d4e-7b35-4d94-8a13-8c3cc2526789".into(),
            modified: "2026-01-01T00:00:00Z".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    Ok((view, options, compose))
}
