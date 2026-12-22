//! Measure a height-changing edit in continuous body text. Every edit
//! returns a complete, queryable snapshot. Verify the pages, indexes
//! and both source coordinate systems after the clock has stopped.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{BlockId, CancellationToken, Chapter, Document, Edit, Engine, Position, Reflow, Result, Snapshot};
use serde_json::{Value, json};
use std::time::Instant;

fn book(raw: &str, config: &Value) -> Result<Document> {
    Document::book("Puerto", "es", vec![Chapter::new("one.md", "", raw)], config.clone())
}

fn check(snapshot: &Snapshot, target: &Snapshot, first: usize, last: usize, all: bool) {
    assert_eq!(snapshot.page_count(), target.page_count());
    assert_eq!(snapshot.diagnostics(), target.diagnostics());
    assert!(snapshot.statistics().converged);
    let chapter = snapshot.chapter(0).unwrap();
    assert_eq!(chapter.len(), target.chapter(0).unwrap().len());
    for (a, b) in snapshot.pages().zip(target.pages()) {
        assert_eq!(a, b, "physical page {}", b.index);
    }
    let at = |i| BlockId { chapter: 0, index: i };
    let check_block = |id| {
        assert_eq!(snapshot.source(id), target.source(id));
        assert_eq!(snapshot.locations(id), target.locations(id));
        for &loc in snapshot.locations(id) {
            assert_eq!(snapshot.fragment(loc).unwrap().block, id);
        }
    };
    if all {
        for i in 0..chapter.len() {
            check_block(at(i));
        }
    } else {
        for index in [first, last.min(snapshot.page_count() - 1), snapshot.page_count() - 1] {
            for f in snapshot.page(index).unwrap().fragments.iter() {
                check_block(f.block);
            }
        }
    }
}

fn engine() -> Result<Engine> {
    let mut engine = Engine::new();
    let font = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, &font[..])?;
    }
    Ok(engine)
}

// An edit speedup should not conceal work shifted to opening the document.
// Start with an empty engine each time. The retained control stays outside
// the clock and all comparisons run after the three measured operations.
fn prepare(raw: &str, config: &Value, n: usize, rounds: usize) -> Result<()> {
    let target = engine()?.compose(&book(raw, config)?)?;
    assert_eq!(target.page_count(), n);
    let cancel = CancellationToken::new();
    let mut result = timings::Recorder::default();
    let mut first = Vec::new();
    for i in 0..rounds + 5 {
        let mut warm = timings::Recorder::default();
        let meter = if i < 5 { &mut warm } else { &mut result };
        let engine = meter.time("engineAndFonts", engine)?;
        let mut session = meter.time("open", || engine.session(book(raw, config)?))?;
        let mut delivered = None;
        let view = meter.time("compose", || {
            let at = Instant::now();
            session.compose_with(&cancel, |event| {
                if event.page.is_some_and(|p| p.index == 0) && delivered.is_none() {
                    delivered = Some((at.elapsed().as_secs_f64() * 1e9).round() / 1e6);
                }
            })
        })?;
        let delay = delivered.expect("missing first page");
        if i >= 5 {
            first.push(delay)
        }
        check(&view, &target, 0, n - 1, i == 0);
    }
    println!(
        "{}",
        json!({"pages":n,"rounds":rounds,"first":first,
        "ms":result.samples,"requests":result.requests,"bytes":result.bytes})
    );
    Ok(())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let key = args.next().ok_or("expected a case")?;
    let n: usize = args.next().ok_or("expected a page count")?.parse()?;
    let rounds: usize = args.next().unwrap_or_else(|| "101".into()).parse()?;
    let mode = args.next();
    let require = match mode.as_deref() {
        Some("--require") => true,
        None | Some("--prepare") => false,
        _ => return Err("expected --require or --prepare".into()),
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    assert!(n >= 8 && n.is_multiple_of(4) && rounds > 0);
    let data: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json"))?;
    let scenario = match key.as_str() {
        "tail-front" | "tail-back" | "tail-columns" | "settle" | "folio" | "folio-back" | "folio-columns"
        | "folio-total" => "tail",
        other => other,
    };
    let folio = key.starts_with("folio");
    let tail = folio || key.starts_with("tail");
    let wide = key.ends_with("-columns");
    let case = data["cases"].as_array().unwrap().iter().find(|r| r["key"] == scenario).ok_or("unknown scenario")?;
    let mut config = data["config"].clone();
    if folio {
        let design: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow-folios.json"))?;
        config["header"] = design["header"].clone();
        config["footer"] = design["footer"].clone();
        if wide {
            config["layout"]["columnRule"] = design["columnRule"].clone();
        }
        if key == "folio-total" {
            config["footer"]["elements"][0]["content"] = design["total"].clone();
        }
    }
    if let Some(width) = case["doubleWidth"].as_u64().or_else(|| wide.then_some(332)) {
        config["layout"]["layoutType"] = json!("double");
        config["page"]["width"]["value"] = json!(width);
    }
    let text = |k: &str| data["text"][k].as_str().unwrap();
    let (a, b) = (text("old"), text("new"));
    let unit =
        case["pattern"].as_array().unwrap().iter().map(|k| text(k.as_str().unwrap())).collect::<Vec<_>>().join("\n\n");
    let unit = if wide { format!("{unit}\n\n{unit}") } else { unit };
    let per_group = case["sheets"].as_u64().unwrap() as usize;
    let groups = n / per_group;
    let mut groups = vec![unit.as_str(); groups];
    if key == "settle" {
        // Leave the twelfth affected page one line short. Its spare line
        // absorbs the forward shift and restores a whole paragraph start.
        assert!(n >= 32);
        groups[n / 2 + 11] = unit.rsplit_once("\n\n").unwrap().0;
    }
    let raw = groups.join("\n\n");
    if mode.as_deref() == Some("--prepare") {
        prepare(&raw, &config, n, rounds)?;
        return Ok(());
    }
    let mid = match key.as_str() {
        "tail-front" => 0,
        "tail-back" | "folio-back" | "folio-total" => n - 1,
        _ => n / 2,
    };
    let affected = if key == "folio-total" { 0 } else { mid };
    let start = (unit.len() + 2) * (mid / per_group) + unit.find(a).unwrap();
    let mut changed = raw.clone();
    changed.replace_range(start..start + a.len(), b);
    let engine = engine()?;
    let mut meter = timings::Recorder::default();
    let mut session = engine.session(book(&raw, &config)?)?;
    let mut view = meter.time("compose", || session.compose())?;
    let id = view.block_at(Position::new(0, start)).unwrap();
    assert_eq!(view.locations(id)[0].page, mid);
    assert_eq!(view.page_count(), n);
    let controls = [engine.compose(&book(&changed, &config)?)?, engine.compose(&book(&raw, &config)?)?];
    assert_eq!(controls[0].page_count(), n + usize::from(tail));
    assert_eq!(controls[1].page_count(), n);
    let mut first = Vec::new();
    let mut work = vec![];
    let warmup = 5;
    for i in 0..rounds + warmup {
        let (from, to) = if i % 2 == 0 { (a, b) } else { (b, a) };
        let before = Edit::new(&view, 0, start..start + from.len(), to);
        let mut warm = timings::Recorder::default();
        let recorder = if i < warmup { &mut warm } else { &mut meter };
        let preview = recorder.time("preview", || session.preview(before.clone()))?.ok_or("missing preview")?;
        assert!(!preview.preserves_flow);
        let cancel = CancellationToken::new();
        let mut delivered = None;
        let mut events = 0;
        let update = recorder.time("edit", || {
            let at = Instant::now();
            session.edit_with(before, &cancel, |progress| {
                if let Some(page) = progress.page {
                    events += 1;
                    if page.index == affected && delivered.is_none() {
                        delivered = Some((at.elapsed().as_secs_f64() * 1e9).round() / 1e6);
                    }
                }
            })
        })?;
        let stats = update.snapshot.statistics();
        let new = &update.snapshot;
        let code = match update.reflow {
            Reflow::Region => "region",
            Reflow::Publication => "publication",
            _ => return Err("unexpected edit route".into()),
        };
        let shared = view.pages().zip(new.pages()).filter(|(p, q)| std::ptr::eq(*p, *q)).count();
        let end = if tail {
            new.page_count()
        } else if key == "settle" {
            mid + 12
        } else {
            mid + 1 + usize::from(key == "two")
        };
        assert!(update.damage.iter().map(|d| d.page).eq(affected..end));
        assert_eq!(update.removed_pages, new.page_count().min(view.page_count())..view.page_count());
        assert_eq!(shared, new.page_count() - update.damage.len());
        assert_eq!(stats.composed_pages, update.damage.len());
        assert_eq!(stats.reused_pages, shared);
        assert_eq!(stats.parsed_blocks, 1);
        assert_eq!(stats.measured, 1);
        assert_eq!(preview.block, id);
        let actual = new.fragment(new.locations(id)[0]).unwrap();
        assert!(preview.paragraph.lines.iter().eq(actual.lines.iter().map(|l| &l.line)));
        let old_page = view.fragment(view.locations(id)[0]).unwrap();
        assert_eq!(old_page.lines.len(), if i % 2 == 0 { 1 } else { 2 });
        check(new, &controls[i % 2], mid, end - 1, i < 2);
        if require && folio {
            assert_eq!(events, update.damage.len());
            assert_eq!(
                stats.reused_paragraphs,
                match key.as_str() {
                    "folio-total" => n * 4,
                    "folio-columns" => (n - mid) * 8 - 1,
                    _ => (n - mid) * 4 - 1,
                }
            );
        }
        if require && !tail {
            assert_eq!(update.reflow, Reflow::Region);
            assert!(stats.reused_paragraphs < 64);
            assert_eq!(events, update.damage.len());
        }
        if i >= warmup {
            first.push(delivered.ok_or("no provisional page at the edit")?);
            let record = json!({"reflow":code,"parse":stats.parsed_blocks,"measured":stats.measured,
                "paragraphs":stats.reused_paragraphs,"passes":stats.passes,"events":events,"composed":stats.composed_pages,
                "shared":shared,"damage":update.damage.len(),"removed":update.removed_pages.len()});
            if !work.contains(&record) {
                work.push(record);
            }
        }
        view = update.snapshot;
    }
    println!(
        "{}",
        json!({"key":key,"pages":n,"rounds":rounds,"work":work,"first":first,
        "ms":meter.samples,"requests":meter.requests,"bytes":meter.bytes})
    );
    Ok(())
}
