//! Read the same role-slot inputs as the independent JS builder.
//! Capture slot order and time fresh composition and display traversal.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    Chapter, Command, Document, Engine, FontDescriptor, Page, Snapshot,
    paint::Owner,
    vdt::{Decoration, DecorationSource, PageRole},
};
use serde_json::{Value, json};

fn ink(page: &Page, header: bool) -> Vec<&str> {
    page.decorations
        .iter()
        .zip(page.decoration_sources.iter())
        .filter_map(|(dec, source)| {
            if matches!((source, header), (DecorationSource::Header(_), true) | (DecorationSource::Footer(_), false))
                && let Decoration::Text(line) = dec
            {
                return Some(line.line.text.as_ref());
            }
            None
        })
        .collect()
}

fn visible(view: &Snapshot) -> postext_engine::Result<usize> {
    let mut count = 0;
    for page in view.pages() {
        let list = view.display_list(page.index)?;
        let marked = list
            .commands
            .iter()
            .filter_map(|cmd| {
                if let Command::Push(group) = cmd
                    && let Owner::Line(None, line) = group.owner
                {
                    return Some(line.line.text.as_ref());
                }
                None
            })
            .collect::<Vec<_>>();
        let mut lines = ink(page, true);
        lines.extend(ink(page, false));
        assert_eq!(marked, lines, "ink on page {}", page.index);
        count += marked.len();
    }
    Ok(count)
}

fn pages(view: &Snapshot) -> Value {
    Value::Array(
        view.pages()
            .map(|page| {
                let role = match page.role {
                    PageRole::Blank => "blank",
                    PageRole::Cover => "cover",
                    PageRole::Body => "body",
                };
                json!([role, page.label.as_ref(), ink(page, true), ink(page, false)])
            })
            .collect(),
    )
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let data: Vec<Value> = serde_json::from_reader(std::io::stdin().lock())?;
    let mut engine = Engine::new();
    for (weight, bytes) in [
        (400, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf").as_slice()),
        (600, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-600.ttf").as_slice()),
        (700, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-700.ttf").as_slice()),
    ] {
        for family in ["Open Sans", "EB Garamond"] {
            engine.register_font(FontDescriptor::new(family).style(weight, false), bytes)?;
        }
    }
    let mut rows = vec![];
    for example in data {
        let key = example["key"].as_str().ok_or("missing id")?;
        let source = example["markdown"].as_str().ok_or("missing source")?;
        let book = Document::book("Slots", "en", vec![Chapter::new("one.md", "", source)], example["config"].clone())?;
        let mut meter = timings::Recorder::default();
        let mut expected = None;
        let mut lines = 0;
        for i in 0..13 {
            let mut warm = timings::Recorder::default();
            let record = if i < 2 { &mut warm } else { &mut meter };
            let view = record.time("compose", || engine.compose(&book))?;
            let count = record.time("inspect", || visible(&view))?;
            let projected = pages(&view);
            if let Some(ref earlier) = expected {
                assert_eq!(&projected, earlier, "{key}");
                assert_eq!(count, lines);
            } else {
                expected = Some(projected);
                lines = count;
            }
        }
        rows.push(json!({"key":key,"pages":expected,"lines":lines,"ms":meter.samples,
            "requests":meter.requests,"bytes":meter.bytes}));
    }
    println!("{}", json!({"rows":rows,"samples":11,"warmups":2}));
    Ok(())
}
