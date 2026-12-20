//! Observe logical folios and visible running text directly on immutable
//! pages. Feed the original rows from rust/migration/composed/folios.mjs.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::vdt::{Decoration, DecorationSource};
use postext_engine::{Document, Edit, Engine, FontLibrary, Page, Snapshot};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use timings::Recorder;

fn folio(page: &Page) -> Value {
    let mut footer = String::new();
    for (d, src) in page.decorations.iter().zip(page.decoration_sources.iter()) {
        if let (Decoration::Text(l), DecorationSource::Footer(_)) = (d, src) {
            footer.push_str(l.text());
        }
    }
    json!([
        page.number,
        page.number_format.as_ref(),
        page.label.as_ref(),
        page.stable_id(),
        page.has_explicit_label(),
        footer
    ])
}
fn view(doc: &Snapshot) -> Value {
    let pages: Vec<_> = doc.pages().map(folio).collect();
    let mut config = vec![];
    let mut issues = vec![];
    for d in doc.diagnostics() {
        match d.code {
            "unknownNumerals" | "unknownNumberFormat" => config.push(d.code),
            "duplicatePageId" | "duplicatePageLabel" | "pageLabelOutOfSequence" => {
                let range = d.source.map(|s| s.utf16());
                issues.push(json!([d.code, d.page, range.as_ref().map(|r| r.start), range.map(|r| r.end)]));
            }
            _ => {}
        }
    }
    json!({"pages":pages,"restarts":doc.page_number_restarts(),"configWarnings":config,"warnings":issues})
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let timed = std::env::args().any(|a| a == "--measure");
    let mut fonts = FontLibrary::new();
    fonts.register("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])?;
    let engine = Engine::with_fonts(fonts);
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let text = row["markdown"].as_str().unwrap();
        let open = || Document::markdown(text).with_config(row["config"].clone());
        let build = || engine.compose(&open()?);
        let mut session = engine.session(open()?)?;
        let initial = session.compose()?;
        let projection = view(&initial);
        let mut samples = Recorder::default();
        let mut flow = None;
        if timed && row["measure"] == true {
            let at = text.find("Local edit.");
            let mut last = initial;
            for i in 0..106 {
                if i == 5 {
                    samples = Recorder::default();
                }
                let doc = samples.time("build", build)?;
                assert_eq!(view(&doc), projection);
                if let Some(pos) = at {
                    let edit = Edit::new(&last, 0, pos..pos + 5, if i % 2 == 0 { "Small" } else { "Local" });
                    let update = samples.time("edit", || session.edit(edit))?;
                    let mode = format!("{:?}", update.reflow);
                    assert_eq!(mode, *flow.get_or_insert(mode.clone()));
                    last = update.snapshot;
                    assert_eq!(view(&last), projection);
                }
            }
        }
        let mut data = projection;
        data["key"] = row["key"].clone();
        data["times"] = json!(samples.samples);
        data["requests"] = json!(samples.requests);
        data["bytes"] = json!(samples.bytes);
        data["reflow"] = json!(flow);
        println!("{data}");
    }
    Ok(())
}
