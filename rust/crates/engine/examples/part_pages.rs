//! Measure native part openers from the public in-memory API.
//! Standard input contains the control rows from migration/composed/part-pages.mjs.
pub mod support;
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    CancellationToken, Chapter, Color, Document, Edit, Engine, Rect, Result, Snapshot,
    vdt::{BlankReason, Decoration, DecorationSource, LineRole},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::time::Instant;
use timings::Recorder;

fn open(row: &Value, text: &str) -> Result<Document> {
    Document::book("Rivers", "en", vec![Chapter::new("one.md", "", text)], row["config"].clone())
}
fn area(b: Rect) -> [f64; 4] {
    [b.x, b.y, b.width, b.height]
}
fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn project(doc: &Snapshot) -> Value {
    let mut groups = json!({"area":[],"columns":[],"folio":[],"blank":[],"parts":[],"design":[],
        "footer":[],"lines":[],"markers":[],"source":[]});
    let mut add = |name: &str, item: Value| groups[name].as_array_mut().unwrap().push(item);
    for page in doc.pages() {
        let n = page.index;
        let axes = doc.styles().page.page_to_flow(page.trim);
        add("folio", json!(page.label.as_ref()));
        add("area", json!(area(axes.bounds(page.content))));
        // The exchanged column stops at its balancing or reservation
        // limit. Column::bounds holds its entire capacity in Rust.
        add("columns", json!(page.columns.iter().map(|c| area(axes.bounds(c.flow_bounds))).collect::<Vec<_>>()));
        add(
            "blank",
            match page.blank_reason {
                Some(BlankReason::Forced) => json!("force"),
                Some(BlankReason::Parity) => json!("parity"),
                None => Value::Null,
            },
        );
        if let Some(part) = page.part_opener() {
            let span = doc.part_title_source(n).unwrap().utf16();
            let palette = part
                .palette
                .iter()
                .map(|(key, value)| (key.to_string(), json!(value.as_ref())))
                .collect::<serde_json::Map<_, _>>();
            add("parts", json!([n, part.number.as_ref(), part.title.as_ref(), palette, span.start, span.end]));
        }
        if let Some(band) = &page.part_band {
            use postext_engine::vdt::PartContent;
            let f = &page.fragments[band.fragment];
            for e in band.elements.iter() {
                let (kind, color, lines) = match &e.content {
                    PartContent::Text { lines, .. } => {
                        let body = &f.lines[lines.clone()];
                        let lines = body
                            .iter()
                            .map(|l| {
                                let rect = axes.bounds(f.transform.bounds(l.advance_bounds()));
                                let slot = axes.bounds(f.transform.bounds(e.bounds));
                                json!([
                                    l.text(),
                                    rect.x - slot.x,
                                    rect.y + l.exchange_baseline(doc.fonts()),
                                    l.line.natural
                                ])
                            })
                            .collect::<Vec<_>>();
                        ("text", hex(body[0].line.base_color), lines)
                    }
                    PartContent::Box(c) => ("box", hex(*c), vec![]),
                    PartContent::Rule(c) => ("rule", hex(*c), vec![]),
                    _ => panic!("unrecognized part design"),
                };
                add(
                    "design",
                    json!([n, kind, e.id.as_deref(), area(axes.bounds(f.transform.bounds(e.bounds))), color, lines]),
                );
            }
        }
        let mut footer = String::new();
        for (d, src) in page.decorations.iter().zip(page.decoration_sources.iter()) {
            if let (Decoration::Text(l), DecorationSource::Footer(_)) = (d, src) {
                footer.push_str(l.text())
            }
        }
        add("footer", json!(footer));
        for (index, f) in page.fragments.iter().enumerate() {
            if page.part_band.as_ref().is_some_and(|band| band.fragment == index) {
                continue;
            }
            let span = doc.fragment_source(f).unwrap().utf16();
            add("source", json!([n, span.start, span.end]));
            for l in f.lines.iter() {
                let size = l.line.runs.first().map_or(0., |r| r.size);
                let color = l.line.runs.first().map(|r| hex(r.color));
                let b = l.exchange_bounds(axes);
                let baseline = b.y + l.exchange_baseline(doc.fonts());
                if l.role == LineRole::Marker {
                    add("markers", json!([n, l.text(), b.x, baseline - 0.3 * size, color]));
                } else {
                    add("lines", json!([n, doc.exchange_line_text(f, l), area(b), baseline, size, color]));
                }
            }
        }
    }
    groups
}

// The timed path never builds the JSON projection. Check it afterwards
// and compare both directions of the edit with independent compositions.
fn measure(engine: &Engine, row: &Value, view: &Snapshot, rounds: usize) -> Result<Value> {
    let source = row["markdown"].as_str().unwrap();
    let pos = source.find("Foundations").unwrap();
    let alternative = source.replacen("Foundations", "New shores", 1);
    let next = engine.compose(&open(row, &alternative)?)?;
    let mut session = engine.session(open(row, source)?)?;
    let mut previous = session.compose()?;
    let mut time = Recorder::default();
    let mut work = vec![];
    for i in 0..rounds + 5 {
        if i == 5 {
            time = Recorder::default()
        }
        let mut first = None;
        let document = time.time("open", || open(row, source))?;
        let actual = time.time("compose", || {
            let clock = Instant::now();
            engine.compose_with(&document, &CancellationToken::new(), |event| {
                if first.is_none() && event.page.is_some() {
                    first = Some(clock.elapsed().as_secs_f64() * 1000.);
                }
            })
        })?;
        if let Some(t) = first {
            time.samples.entry("first").or_default().push(t);
        }
        assert!(actual.pages().eq(view.pages()));
        assert_eq!(actual.diagnostics(), view.diagnostics());
        let (from, to, target) =
            if i % 2 == 0 { ("Foundations", "New shores", &next) } else { ("New shores", "Foundations", view) };
        let edit = Edit::new(&previous, 0, pos..pos + from.len(), to);
        let update = time.time("title", || session.edit(edit))?;
        assert!(update.snapshot.pages().eq(target.pages()));
        assert_eq!(update.snapshot.diagnostics(), target.diagnostics());
        if i >= 5 {
            let stats = update.snapshot.statistics();
            work.push([update.damage.len(), stats.measured, stats.composed_pages, stats.reused_pages]);
        }
        previous = update.snapshot;
    }
    Ok(json!({"times":time.samples,"requests":time.requests,"bytes":time.bytes,"work":work}))
}
fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::with_fonts(support::fonts()?);
    let rounds = if std::env::args().any(|a| a == "--measure") { 101 } else { 0 };
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let view = match open(&row, row["markdown"].as_str().unwrap()).and_then(|d| engine.compose(&d)) {
            Ok(view) => view,
            Err(postext_engine::Error::Configuration(message)) if row["config"]["layout"]["layoutType"] == "triple" => {
                println!("{}", json!({"key":row["key"],"error":message}));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let mut out = json!({"key":row["key"],"observed":project(&view),
            "issues":view.diagnostics().iter().map(|d|d.code).collect::<Vec<_>>()});
        if rounds != 0 && row["measure"] == true {
            out["cost"] = measure(&engine, &row, &view, rounds)?;
        }
        println!("{out}");
    }
    Ok(())
}
