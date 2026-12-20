//! Expose the cost of a long stream of independently shaped paragraphs.
//! One process owns one sample. The extended runs explicitly lift only
//! the publication limit on continuations.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{Chapter, ContinuationPolicy, Document, Edit, Engine, Snapshot};
use serde_json::{Value, json};
use std::time::Instant;

fn px(n: usize) -> Value {
    json!({"unit":"px","value":n})
}

fn source(pages: usize) -> String {
    let mut raw = String::from("::::page{template=p}\n:::frame{slot=a}\n");
    for i in 0..pages * 4 {
        if i != 0 {
            raw.push_str("\n\n");
        }
        raw.push_str(&format!("Row {i}"));
    }
    raw.push_str("\n:::\n::::");
    raw
}

fn input(text: &str, same: bool) -> Document {
    let frame = |name: &str, width, x| {
        json!({"name":name,"width":px(width),"height":px(84),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(60)}}})
    };
    let mut a = frame("a", 510, 60);
    a["next"] = json!("b");
    let mut b = frame("b", if same { 510 } else { 280 }, 600);
    b["overflow"] = json!({"continueIn":"next-page","mark":false});
    let c = json!({"layout":{"layoutType":"single"},"page":{"width":px(1820),"height":px(1820)},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),"firstLineIndent":px(0),
            "textAlign":"left","snapToGrid":false,"hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"p","area":"trim","frames":[a,b]}]});
    Document::book("Links", "en", vec![Chapter::new("x.md", "Water", text)], c).unwrap()
}

fn check(v: &Snapshot, requested: usize, extended: bool, changed: Option<usize>) {
    let pages = v.page_count();
    assert!(v.statistics().converged);
    if extended {
        assert_eq!(pages, requested)
    }
    let mut n = 0;
    let mut end = 0;
    let mut prev = None;
    let mut next = None;
    for (i, p) in v.pages().enumerate() {
        let sheet = p.composed.as_ref().unwrap();
        assert_eq!(sheet.frames.len(), 2);
        for (k, f) in sheet.frames.iter().enumerate() {
            if i + k > 0 {
                assert_eq!(next, Some(&f.id));
            }
            assert_eq!(f.continued_from.as_ref(), prev);
            prev = Some(&f.id);
            next = f.continues_to.as_ref();
            if i + 1 != pages || extended {
                assert_eq!(f.overflow, 0.);
                assert_eq!(f.fragments.len(), 2);
            }
            for item in &p.fragments[f.fragments.clone()] {
                let [line] = item.lines.as_ref() else { panic!("expected a single line") };
                let text = format!("{} {n}", if Some(n) == changed { "Bay" } else { "Row" });
                assert_eq!(line.text(), text);
                let r = v.line_source(item, line).unwrap().bytes();
                assert!(r.start > end);
                assert_eq!(r.len(), text.len());
                end = r.end;
                n += 1;
            }
        }
    }
    assert!(next.is_none());
    assert_eq!(n, requested * 4);
}

fn measure<T>(op: impl FnOnce() -> T) -> (T, Value) {
    let start = allocations::totals();
    let t = Instant::now();
    let result = op();
    let ms = t.elapsed().as_secs_f64() * 1000.;
    let end = allocations::totals();
    (result, json!({"ms":ms,"allocations":end.0-start.0,"allocatedBytes":end.1-start.1}))
}
fn metrics(s: &Snapshot, mut result: Value) -> Value {
    let stats = s.statistics();
    result["measured"] = json!(stats.measured);
    result["reused"] = json!(stats.reused_paragraphs);
    result["assembled"] = json!(stats.composed_pages);
    result["passes"] = json!(stats.passes);
    result
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let pages = args[0].parse::<usize>()?;
    assert!((1..=100_000).contains(&pages));
    let same = args.iter().any(|a| a == "--same");
    let edit = args.iter().any(|a| a == "--edit");
    let extended = args.iter().any(|a| a == "--extended");
    let raw = source(pages);
    let receiver = args.iter().any(|a| a == "--receiver");
    let at = (pages / 2) * 4 + if receiver { 2 } else { 0 };
    let start = raw.find(&format!("Row {at}\n")).unwrap();
    let mut engine = Engine::new();
    if extended {
        engine.set_continuation_policy(ContinuationPolicy::UntilPageLimit);
    }
    engine.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )?;
    let mut session = engine.session(input(&raw, same))?;
    let (result, elapsed) = measure(|| session.compose());
    let v = result?;
    check(&v, pages, extended, None);
    let mut data = json!({"same":same,"extended":extended,"requested":pages,"pages":v.page_count(),
        "compose":metrics(&v,elapsed),"lines":pages*4});
    if receiver {
        data["receiver"] = json!(true);
    }
    if edit {
        let change = Edit::new(&v, 0, start..start + 3, "Bay");
        let (updated, elapsed) = measure(|| session.edit(change));
        let updated = updated?;
        data["edit"] = metrics(&updated.snapshot, elapsed);
        data["edit"]["path"] = json!(format!("{:?}", updated.reflow));
        data["edit"]["damage"] = json!(updated.damage.len());
        check(&updated.snapshot, pages, extended, Some(at));
        check(&v, pages, extended, None);
    }
    println!("{data}");
    Ok(())
}
