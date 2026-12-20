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

fn digest(view: &Snapshot, name: &str, math: bool) -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    writeln!(output, "@{name}")?;
    let mut equations = 0;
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
            if math {
                for run in l.line.runs.iter() {
                    let Some(eq) = run.equation.as_ref() else { continue };
                    let layout = &eq.layout;
                    writeln!(
                        output,
                        "{}",
                        json!([
                            "equation",
                            eq.formula.tex(),
                            px(run.advance),
                            px(layout.width),
                            px(layout.height()),
                            px(layout.ascent),
                            px(layout.depth)
                        ])
                    )?;
                    equations += 1;
                }
            }
        }
    }
    if math {
        assert_eq!(equations, view.page_count());
    }
    output.flush()
}

#[path = "support/material.rs"]
mod sample;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let pages = args[1].parse::<usize>()?;
    let iterations = args[2].parse::<usize>()?;
    assert!(pages >= 2 && iterations > 0);
    let math = args.iter().any(|a| a == "--math");
    let baseline = math && args.iter().any(|a| a == "--allow-publication");
    let page = pages * 3 / 4;
    let source = sample::material(pages);
    let (source, token, before, after) = if math {
        (source.replace("One word changes here.", "The rule $x^2 + 1$ is used here."), "1$", "1", "2")
    } else {
        (source, "One word", "One", "Two")
    };
    let at = source.match_indices(token).nth(page).unwrap().0;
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
    digest(&view, "fingerprint", math)?;
    let parsed = record.time("parse", || book.parse(0))?;
    assert_eq!(parsed.len(), pages * 3 - 1);
    drop(parsed);
    let mut edits = Vec::with_capacity(iterations);
    let mut previews = 0;
    let mut local = 0;
    for i in 0..iterations {
        let (replacement, next) = if i % 2 == 0 { (after, before) } else { (before, after) };
        let edit = Edit::new(&view, 0, at..at + before.len(), replacement);
        let update = record.time("edit", || session.edit(edit))?;
        if update.reflow == Reflow::Paragraph {
            local += 1;
            let stats = update.snapshot.statistics();
            assert_eq!(stats.parsed_blocks, 1);
            assert_eq!(stats.measured, 1);
            assert_eq!(stats.reused_pages, pages - 1);
            assert_eq!(update.damage.len(), 1);
            assert_eq!(update.damage[0].page, page);
        } else {
            assert!(baseline, "unexpected {:?} reflow", update.reflow);
        }
        view = update.snapshot;
        edits.push(view.revision());
        let preview = Edit::new(&view, 0, at..at + replacement.len(), next);
        if let Some(result) = record.time("preview", || session.preview(preview))? {
            assert!(result.preserves_flow);
            previews += 1;
        } else {
            assert!(baseline, "missing paragraph preview");
        }
        let pos = postext_engine::Position::new(0, at);
        let id = record.time("geometry", || view.block_at(pos).map(|id| view.locations(id))).unwrap();
        assert_eq!(id[0].page, page);
    }
    digest(&view, "editedHash", math)?;
    println!("@peak");
    io::stdout().flush()?;
    ack.clear();
    io::stdin().read_line(&mut ack)?;
    let clean = record.time("verify", || engine.compose(view.document()))?;
    assert!(clean.pages().eq(view.pages()));
    assert_eq!(clean.diagnostics(), view.diagnostics());
    assert_eq!(edits.last().copied(), Some(iterations as u64));
    let mut result: Value = json!({"backend":"rust","pages":pages,"iterations":iterations,"sourceBytes":source.len(),
        "samples":record.samples,"allocationRequests":record.requests,"allocatedBytes":record.bytes,
        "work":{"measured":view.statistics().measured,"reusedPages":view.statistics().reused_pages}});
    if math {
        result["scenario"] = json!("math");
        result["work"]["localEdits"] = json!(local);
        result["work"]["previews"] = json!(previews);
    }
    println!("@result");
    println!("{result}");
    Ok(())
}
