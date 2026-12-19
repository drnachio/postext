//! Run through rust/migration/measure-native.py. Cold and interactive
//! measurements use the source and font set in migration/host.mjs.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{CancellationToken, Chapter, Document, Edit, Engine, FontDescriptor, Reflow, Snapshot, Stage};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::io::{self, Write};
use std::time::Instant;

#[derive(Default)]
struct Recorder {
    samples: BTreeMap<&'static str, Vec<f64>>,
    requests: BTreeMap<&'static str, Vec<u64>>,
    bytes: BTreeMap<&'static str, Vec<u64>>,
}
impl Recorder {
    fn time<T>(&mut self, name: &'static str, f: impl FnOnce() -> T) -> T {
        let start = allocations::totals();
        let clock = Instant::now();
        let result = black_box(f());
        let ms = clock.elapsed().as_secs_f64() * 1000.0;
        let end = allocations::totals();
        self.samples.entry(name).or_default().push((ms * 1e6).round() / 1e6);
        self.requests.entry(name).or_default().push(end.0 - start.0);
        self.bytes.entry(name).or_default().push(end.1 - start.1);
        result
    }
}

fn px(n: f64) -> i64 {
    (n * 100.0 + 0.5).floor() as i64
}

fn digest(view: &Snapshot, name: &str) -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    writeln!(output, "@{name}")?;
    for page in view.pages() {
        for (f, l) in page.lines() {
            let r = view.line_source(f, l).expect("anchored line").utf16();
            let b = l.bounds;
            writeln!(
                output,
                "{}",
                json!([
                    page.index,
                    f.column,
                    l.text(),
                    r.start,
                    r.end,
                    px(b.x),
                    px(b.y),
                    px(b.width),
                    px(b.height),
                    px(l.baseline()),
                    l.line.hyphenated
                ])
            )?;
        }
    }
    output.flush()
}

fn material(n: usize) -> String {
    (1..=n)
        .map(|p| {
            format!(
                "Page {p}. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here."
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n:::pagebreak\n\n")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let pages = args[1].parse::<usize>()?;
    let iterations = args[2].parse::<usize>()?;
    assert!(pages >= 2 && iterations > 0);
    let source = material(pages);
    let page = pages * 3 / 4;
    let at = source.match_indices("One word").nth(page).unwrap().0;
    let roman = std::fs::read("../packages/postext-cli/fonts/EBGaramond-400.ttf")?;
    let sans = std::fs::read("../packages/postext-cli/fonts/OpenSans-600.ttf")?;
    let config = json!({"layout":{"layoutType":"single"},"bodyText":{"fontFamily":"EB Garamond","hyphenation":{"enabled":false}}});
    let mut record = Recorder::default();
    let engine = record.time("init", || {
        let mut engine = Engine::new();
        engine.register_font("EB Garamond", roman).unwrap();
        engine.register_font(FontDescriptor::new("Open Sans").style(600, false), sans).unwrap();
        engine
    });
    let book = record
        .time("open", || Document::book("Untitled", "en", vec![Chapter::new("x.md", "", source.as_str())], config))?;
    let mut session = record.time("session", || engine.session(book.clone()))?;
    let mut first = None;
    let mut assemble = None;
    let mut assembly_time = 0.0;
    let mut view = record.time("full", || {
        let start = Instant::now();
        session.compose_with(&CancellationToken::new(), |event| {
            if event.stage == Stage::Paginate && event.total == Some(event.completed) {
                assemble = Some(Instant::now());
            }
            if event.stage == Stage::Page {
                first.get_or_insert_with(|| start.elapsed().as_secs_f64() * 1000.0);
            }
            if event.stage == Stage::Complete {
                assembly_time = assemble.unwrap().elapsed().as_secs_f64() * 1000.0;
            }
        })
    })?;
    record.samples.insert("firstPage", vec![first.unwrap()]);
    record.samples.insert("assembleVDT", vec![assembly_time]);
    assert_eq!(view.page_count(), pages);
    assert!(view.diagnostics().is_empty(), "{:?}", view.diagnostics().first());
    println!("@resident");
    io::stdout().flush()?;
    // The external measurement driver can sample RSS while the process
    // holds the result, before temporary verification objects are allocated.
    let mut ack = String::new();
    io::stdin().read_line(&mut ack)?;
    digest(&view, "fingerprint")?;
    let parsed = record.time("parse", || book.parse(0))?;
    assert_eq!(parsed.len(), pages * 3 - 1);
    drop(parsed);
    let mut edits = Vec::with_capacity(iterations);
    for i in 0..iterations {
        let replacement = if i % 2 == 0 { "Two" } else { "One" };
        let edit = Edit::new(&view, 0, at..at + 3, replacement);
        let update = record.time("edit", || session.edit(edit))?;
        assert_eq!(update.reflow, Reflow::Paragraph);
        let stats = update.snapshot.statistics();
        assert_eq!(stats.parsed_blocks, 1);
        assert_eq!(stats.measured, 1);
        assert_eq!(stats.reused_pages, pages - 1);
        assert_eq!(update.damage[0].page, page);
        view = update.snapshot;
        edits.push(view.revision());
        let preview = Edit::new(&view, 0, at..at + 3, if i % 2 == 0 { "One" } else { "Two" });
        assert!(record.time("preview", || session.preview(preview))?.unwrap().preserves_flow);
        let pos = postext_engine::Position::new(0, at);
        let id = record.time("geometry", || view.block_at(pos).map(|id| view.locations(id))).unwrap();
        assert_eq!(id[0].page, page);
    }
    digest(&view, "editedHash")?;
    println!("@peak");
    io::stdout().flush()?;
    ack.clear();
    io::stdin().read_line(&mut ack)?;
    let clean = record.time("verify", || engine.compose(view.document()))?;
    assert!(clean.pages().eq(view.pages()));
    assert_eq!(clean.diagnostics(), view.diagnostics());
    assert_eq!(edits.last().copied(), Some(iterations as u64));
    let result: Value = json!({"backend":"rust","pages":pages,"iterations":iterations,"sourceBytes":source.len(),
        "samples":record.samples,"allocationRequests":record.requests,"allocatedBytes":record.bytes,
        "work":{"measured":view.statistics().measured,"reusedPages":view.statistics().reused_pages}});
    println!("@result");
    println!("{result}");
    Ok(())
}
