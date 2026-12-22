//! Alternate the middle row of a single-chapter publication. Measure
//! only the operation under test. Compare every revision with a fresh
//! composition and check physical page identity independently.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{Chapter, Document, Edit, Engine, Position, Reflow, Result};
use serde_json::{Value, json};

fn book(raw: &str, config: &Value) -> Result<Document> {
    Document::book("Table", "es", vec![Chapter::new("table.md", "", raw)], config.clone())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let case = args.next().ok_or("expected a case")?;
    let pages: usize = args.next().ok_or("expected page count")?.parse()?;
    let rounds: usize = args.next().unwrap_or_else(|| "101".to_string()).parse()?;
    let require = args.next().is_some_and(|s| s == "--require");
    assert!(pages >= 4 && rounds > 0);
    let fixture: Value = serde_json::from_str(include_str!("../../../migration/fields-book.json"))?;
    let mut config = fixture["config"].clone();
    config["chipStyles"] = json!([{"id":"amount","minWidth":{"value":55,"unit":"pt"}}]);
    let (row, a, b) = match case.as_str() {
        "field" => (r#"Café :chip[52,5]{style="amount" field="row.price" format="currency"}."#, "52,5", "107,50"),
        "swatch" => ("Café :swatch{color=#18ac size=8pt border=none}.", "#18ac", "#a74120"),
        "link" => (fixture["markdown"].as_str().unwrap().lines().next().unwrap(), "/cafe", "/coffee"),
        _ => return Err("unknown input".into()),
    };
    let sep = "\n\n:::pagebreak\n\n";
    let at = (row.len() + sep.len()) * (pages / 2) + row.find(a).unwrap();
    let raw = std::iter::repeat_n(row, pages).collect::<Vec<_>>().join(sep);
    let mut changed = raw.clone();
    changed.replace_range(at..at + a.len(), b);
    let mut engine = Engine::new();
    let font = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, &font[..])?;
    }
    let mut meter = timings::Recorder::default();
    let mut session = engine.session(book(&raw, &config)?)?;
    let mut current = meter.time("compose", || session.compose())?;
    let block = current.block_at(Position::new(0, at)).unwrap();
    let tail = current.block_at(Position::new(0, raw.len() - 1)).unwrap();
    let originals = [engine.compose(&book(&raw, &config)?)?, engine.compose(&book(&changed, &config)?)?];
    assert!(originals.iter().all(|v| v.page_count() == pages && v.statistics().converged));
    let mut work = vec![];
    for i in 0..rounds + 5 {
        let (from, to, target) = if i % 2 == 0 { (a, b, &originals[1]) } else { (b, a, &originals[0]) };
        let edit = Edit::new(&current, 0, at..at + from.len(), to);
        let mut warm = timings::Recorder::default();
        let recorder = if i >= 5 { &mut meter } else { &mut warm };
        let predicted = recorder.time("preview", || session.preview(edit.clone()))?;
        let update = recorder.time("edit", || session.edit(edit))?;
        let v = update.snapshot;
        let stats = v.statistics();
        let code = match update.reflow {
            Reflow::Paragraph => "paragraph",
            Reflow::Region => "region",
            Reflow::Publication => "publication",
            _ => return Err("unexpected edit route".into()),
        };
        let shared = (0..pages).filter(|i| std::ptr::eq(current.page(*i).unwrap(), v.page(*i).unwrap())).count();
        let fits = predicted.as_ref().map(|p| p.preserves_flow);
        if require {
            assert_eq!(fits, Some(true));
            assert_eq!(update.reflow, Reflow::Paragraph);
            assert_eq!(update.damage.len(), 1);
            assert_eq!(update.damage[0].page, pages / 2);
            assert_eq!(shared, pages - 1);
            assert_eq!(stats.parsed_blocks, 1);
            assert_eq!(stats.composed_pages, 1);
            assert_eq!(stats.measured, 1);
        }
        assert!(v.pages().eq(target.pages()));
        assert_eq!(v.diagnostics(), target.diagnostics());
        assert_eq!(v.source(tail), target.source(tail));
        assert_eq!(v.source(block), target.source(block));
        assert_eq!(v.chapter(0).unwrap().block(block.index), target.chapter(0).unwrap().block(block.index));
        if let Some(prediction) = &predicted {
            let f = v.fragment(v.locations(block)[0]).unwrap();
            assert!(prediction.paragraph.lines.iter().eq(f.lines.iter().map(|l| &l.line)));
        }
        if i >= 5 {
            let counters = json!({"preview":fits,"reflow":code,"parse":stats.parsed_blocks,"measured":stats.measured,
                "composed":stats.composed_pages,"reused":stats.reused_pages,"shared":shared,"damage":update.damage.len()});
            if !work.contains(&counters) {
                work.push(counters);
            }
        }
        current = v;
    }
    println!(
        "{}",
        json!({"key":case,"pages":pages,"rounds":rounds,"work":work,"ms":meter.samples,
        "requests":meter.requests,"bytes":meter.bytes})
    );
    Ok(())
}
