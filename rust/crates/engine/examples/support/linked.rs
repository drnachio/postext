//! Measure two different costs. Sparse links span a whole chapter.
//! Dense links stress the reservation queue and retained frame addresses.
use super::{Engine, Result, Snapshot, Value, json, open, timings::Recorder};
use std::fmt::Write;
use std::hint::black_box;

fn source(pages: usize, dense: bool) -> String {
    let mut text = String::new();
    for p in 0..pages {
        let target = if dense { p + 1 } else { pages - 1 };
        writeln!(text, "::::page{{template=first id=p{p} go=p{target}}}").unwrap();
        if p == 0 || (!dense && p + 1 < pages) {
            text.push_str(":::frame{slot=body}\n");
            let lines = if p > 0 {
                2
            } else if dense {
                pages * 2
            } else {
                4
            };
            for i in 0..lines {
                writeln!(text, "L{:05}.\n", 2 * p + i).unwrap();
            }
            text.push_str(":::\n");
        }
        text.push_str("::::\n\n");
    }
    text
}

fn by_id(view: &Snapshot, chapter: usize, id: &str) -> Option<usize> {
    view.pages().find_map(|p| {
        let sheet = p.composed.as_ref()?;
        (sheet.first.chapter == chapter && sheet.frames.iter().any(|f| f.id.as_ref() == id)).then_some(p.index)
    })
}
pub fn bench(engine: &Engine, req: &Value, pages: usize, rounds: usize) -> Result<Value> {
    use std::time::Instant;
    let dense = std::env::args().any(|a| a == "--dense");
    let text = source(pages, dense);
    let mut rec = Recorder::default();
    let doc = rec.time("open", || open(req, &text))?;
    let mut first = None;
    let mut last = None;
    let view = rec.time("compose", || {
        let now = Instant::now();
        engine.compose_with(&doc, &postext_engine::CancellationToken::new(), |event| {
            if let Some(page) = event.page {
                let ms = now.elapsed().as_secs_f64() * 1000.;
                first.get_or_insert(ms);
                if page.index + 1 == pages {
                    last = Some(ms);
                }
            }
        })
    })?;
    assert_eq!(view.page_count(), pages);
    assert!(view.statistics().converged);
    let mut links = 0;
    for (number, p) in view.pages().enumerate() {
        let f = p.composed.as_ref().unwrap().frame("body").unwrap();
        assert_eq!(f.id.as_ref(), format!("cp{number}:body"));
        assert_eq!(f.overflow, 0.);
        let expected = if dense {
            number * 2
        } else if number + 1 == pages {
            2
        } else {
            number * 2
        };
        let lines = p.lines().map(|(_, l)| l.text()).collect::<Vec<_>>();
        assert_eq!(lines, [format!("L{expected:05}."), format!("L{:05}.", expected + 1)]);
        if let Some(next) = f.continues_to.as_deref() {
            let dest = if dense { number + 1 } else { pages - 1 };
            let g = view.page(dest).unwrap().composed.as_ref().unwrap().frame("body").unwrap();
            assert_eq!(g.id.as_ref(), next);
            assert_eq!(g.continued_from.as_ref(), Some(&f.id));
            let (after, b) = view.frame_successor(number, "body").unwrap();
            let (before, a) = view.frame_predecessor(dest, "body").unwrap();
            assert!(std::ptr::eq(before, p) && std::ptr::eq(after, view.page(dest).unwrap()));
            assert!(std::ptr::eq(a, f) && std::ptr::eq(b, g));
            links += 1;
        }
    }
    assert_eq!(links, if dense { pages - 1 } else { 1 });
    let target = if dense { pages - 2 } else { 0 };
    let frame = view.page(target).unwrap().composed.as_ref().unwrap().frame("body").unwrap();
    let id = frame.continues_to.as_deref().unwrap();
    let mut reads = Recorder::default();
    for n in 0..rounds + 5 {
        if n == 5 {
            reads = Recorder::default();
        }
        let lookup = reads.time("scan", || by_id(black_box(&view), 0, black_box(id)));
        assert_eq!(lookup, Some(pages - 1));
        let pair =
            reads.time("index", || black_box(&view).frame_successor(black_box(target), black_box("body"))).unwrap();
        assert_eq!(pair.0.index, pages - 1);
        assert_eq!(pair.1.id.as_ref(), id);
    }
    Ok(
        json!({"pages":pages,"dense":dense,"links":links,"sourceBytes":text.len(),"first":first.unwrap(),"last":last.unwrap(),
        "times":rec.samples,"allocations":rec.requests,"bytes":rec.bytes,"reads":reads.samples,"requests":reads.requests,"requested":reads.bytes}),
    )
}
