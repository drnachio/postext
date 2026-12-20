//! Native side of resource-geometry.mjs. Use exactly the stored fonts
//! and resource descriptions. Measure page-local hits independently of
//! serialization and layout. Never infer a field offset from a chapter.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{
    Document, Engine, FontDescriptor, LineId, Location, OpenOptions, Point, Rect, Snapshot,
    vdt::{LineRole, Object},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    hint::black_box,
    io::{self, BufRead},
    path::Path,
    sync::Arc,
    time::Instant,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn open(input: &Value) -> Result<Document> {
    let mut entries = BTreeMap::<String, Arc<[u8]>>::new();
    let mut chapters = vec![];
    for chapter in input["chapters"].as_array().unwrap() {
        let file = chapter["id"].as_str().unwrap();
        chapters.push(json!({"file":file,"title":chapter["title"]}));
        entries.insert(file.into(), Arc::from(chapter["markdown"].as_str().unwrap().as_bytes()));
    }
    let spec = json!({"name":"Test","id":"test","version":2,"configVersion":29,"locale":"en-us",
        "config":input["config"],"chapters":chapters,"resources":input["resources"]});
    entries.insert("preset.json".into(), serde_json::to_vec(&spec)?.into());
    let doc = OpenOptions::default().from_provider(Arc::new(entries))?.with_config(input["config"].clone())?;
    Ok(doc)
}

fn sample<T>(points: &[(LineId, Point)], query: impl Fn(LineId, Point) -> T) -> Value {
    let mut samples = vec![];
    let mut counts = vec![];
    let mut sizes = vec![];
    let count = (64 * points.len()) as f64;
    for i in 0..106 {
        let a = allocations::totals();
        let start = Instant::now();
        for _ in 0..64 {
            for &(id, p) in points {
                black_box(query(id, p));
            }
        }
        let us = start.elapsed().as_secs_f64() * 1e6 / count;
        let b = allocations::totals();
        if i >= 5 {
            samples.push(us);
            counts.push((b.0 - a.0) as f64 / count);
            sizes.push((b.1 - a.1) as f64 / count);
        }
    }
    for list in [&mut samples, &mut counts, &mut sizes] {
        list.sort_by(f64::total_cmp);
    }
    json!({"unit":"us","n":101,"p50":samples[50],"p95":samples[95],"p99":samples[99],
        "allocationsP50":counts[50],"allocatedBytesP50":sizes[50]})
}

fn round(n: f64) -> f64 {
    (n * 1e6).round() / 1e6
}
fn rect(r: Rect) -> [f64; 4] {
    [r.x, r.y, r.width, r.height].map(round)
}

fn composition(engine: &Engine, doc: &Document, case: &str) -> Result<()> {
    if !matches!(
        case,
        "note-body-here-up"
            | "note-body-auto-cw"
            | "figure-note-vertical-auto-up"
            | "note-columns-top-ccw"
            | "note-here-center-0.4"
    ) {
        return Ok(());
    }
    let mut time = vec![];
    let mut counts = vec![];
    let mut sizes = vec![];
    let mut pages = 0;
    for i in 0..106 {
        let a = allocations::totals();
        let start = Instant::now();
        let view = engine.compose(doc)?;
        let elapsed = start.elapsed().as_secs_f64() * 1e6;
        let b = allocations::totals();
        pages += view.page_count();
        if i >= 5 {
            time.push(elapsed);
            counts.push(b.0 - a.0);
            sizes.push(b.1 - a.1);
        }
    }
    time.sort_by(f64::total_cmp);
    counts.sort_unstable();
    sizes.sort_unstable();
    println!(
        "{}",
        json!({"id":case,"unit":"us","n":101,"p50":time[50],"p95":time[95],"p99":time[99],"pages":pages/106,"allocationsP50":counts[50],"allocatedBytesP50":sizes[50]})
    );
    Ok(())
}

fn run(view: &Snapshot, case: &str, bench: bool, placement: bool) -> Result<()> {
    let mut body = vec![];
    let mut frames = vec![];
    let mut points = vec![];
    let mut fields = vec![];
    for (page, page_data) in view.pages().enumerate() {
        for (fragment, f) in page_data.fragments.iter().enumerate() {
            if placement {
                for l in f.lines.iter().filter(|l| l.role == LineRole::Body) {
                    body.push(json!({"page":page,"ordinal":view.interchange_index(f),"text":l.text(),"bounds":rect(f.transform.bounds(l.bounds))}));
                }
            }
            let Some(name) = f.anchor.as_deref() else { continue };
            if view.document().resource(name).is_none() {
                continue;
            }
            if placement {
                let b = match f.object.as_deref() {
                    Some(Object::Image(i)) => i.bounds,
                    Some(Object::Vector { bounds, .. }) => *bounds,
                    Some(Object::Table(t)) => t.bounds,
                    _ => f.bounds,
                };
                frames.push(json!({"id":name,"page":page,"ordinal":view.interchange_index(f),"body":rect(f.transform.bounds(b))}));
            }
            for (line, l) in f.lines.iter().enumerate() {
                let field = match l.role {
                    LineRole::Caption => "caption".to_string(),
                    LineRole::ResourceNote => "note".to_string(),
                    LineRole::Cell(r, c) => format!("cell:{r}:{c}"),
                    _ => continue,
                };
                let id = LineId { location: Location { page, fragment }, line };
                let bounds = f.transform.bounds(l.advance_bounds());
                let p = Point::new(bounds.x + bounds.width / 2., bounds.y + bounds.height / 2.);
                points.push((id, p));
                if bench {
                    continue;
                }
                let hit = view.hit_test(page, p);
                let target = view.resource_target(id).expect("text field");
                assert_eq!(target.id.as_ref(), name);
                assert_eq!(target.field.to_string(), field);
                let src = target.text(view.document()).unwrap();
                let carets = view.resource_carets(id).expect("addressable line");
                let stops = carets
                    .iter()
                    .map(|c| {
                        assert_eq!(target.at_byte(view.document(), c.offset.utf8).unwrap(), c.offset);
                        assert_eq!(target.at_utf16(view.document(), c.offset.utf16).unwrap(), c.offset);
                        assert!(src.is_char_boundary(c.offset.utf8));
                        let again = view.resource_caret(id.location, target.field, c.offset.utf8, c.affinity).unwrap();
                        assert_eq!((again.line, again.offset), (id, c.offset), "{} {}", case, field);
                        assert!((c.start.x - again.start.x).hypot(c.start.y - again.start.y) < 1e-6);
                        [c.offset.utf8, c.offset.utf16]
                    })
                    .collect::<Vec<_>>();
                let center = view.resource_caret_at(page, p).map(|c| {
                    assert_eq!(c.line, id);
                    assert_eq!(c.target, target);
                    [c.offset.utf8, c.offset.utf16]
                });
                let raw = view.resource_range(id).map(|r| [r.start.utf8, r.end.utf8]);
                let base = f.transform.apply(Point::new(l.origin().x, l.origin().y + l.line.baseline));
                let baseline = if placement { json!([round(base.x), round(base.y)]) } else { json!(round(base.y)) };
                fields.push(json!({"id":name,"page":page,"field":field,"text":l.text(),"bounds":rect(bounds),
                    "baseline":baseline,"source":[l.line.source.start,l.line.source.end],
                    "authored":raw,"stops":stops,"fieldCaret":center,
                    "ownerHit":hit.is_some_and(|h|h.location==id.location),
                    "textStroke":view.caret_at(page,p).map(|c|c.offset.utf16),
                    "chapterCaret":view.chapter_position_at(page,p).map(|pos|view.offset(pos).unwrap().utf16)}));
            }
        }
    }
    if !bench {
        let mut report = json!({"id":case,"fields":fields});
        if placement {
            let warnings: Vec<_> = view.diagnostics().iter().map(|d| d.code).collect();
            report["layout"] = json!({"pages":view.page_count(),"body":body,"warnings":warnings});
            report["frames"] = frames.into();
        }
        println!("{report}");
    } else if matches!(case, "tbl-body" | "tbl-markup" | "tbl-matrix" | "tbl-group" | "tbl-tall") && !points.is_empty()
    {
        let hit = sample(&points, |id, p| view.hit_test(id.location.page, p));
        let chapter = sample(&points, |id, p| view.caret_at(id.location.page, p));
        let field = sample(&points, |id, p| view.resource_caret_at(id.location.page, p));
        let stops = sample(&points, |id, _| view.resource_carets(id));
        println!(
            "{}",
            json!({"id":case,"points":points.len(),"hit":hit,"chapterCaret":chapter,"fieldCaret":field,"stops":stops})
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    let font: Arc<[u8]> =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/web/public/fonts/Lora-Regular.ttf"))?.into();
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans", "Source Code Pro", "Courier New", "monospace"] {
        for weight in [400, 600, 700] {
            for italic in [false, true] {
                engine.register_font(FontDescriptor::new(family).style(weight, italic), font.clone())?;
            }
        }
    }
    let bench = env::args().any(|a| a == "--bench");
    let timed = env::args().any(|a| a == "--compose");
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line?)?;
        let doc = open(&input)?;
        let case = input["id"].as_str().ok_or("missing id")?;
        if timed {
            composition(&engine, &doc, case)?;
        } else {
            let view = engine.compose(&doc)?;
            run(&view, case, bench, input.get("layout").is_some())?;
        }
    }
    Ok(())
}
