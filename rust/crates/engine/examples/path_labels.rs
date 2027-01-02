//! Same 300 map names as one-line frames, curved frames and figure labels.
//! Run in release mode. The alternating order avoids timing one hot case last.
#[path = "support/allocations.rs"]
mod allocations;
#[path = "../tests/common/pages.rs"]
mod pages;

use pages::px;
use postext_engine::{Document, Result, Snapshot, vdt::Object};
use serde_json::json;
use std::{fmt::Write, time::Instant};

const LABELS: usize = 300;

fn document(case: usize) -> Document {
    let mut frames = vec![];
    let mut src = String::from(if case == 2 { ":::figure{resource=\"map\"}\n" } else { "::::page{template=p}\n" });
    for i in 0..LABELS {
        let (x, y) = ((i % 15) * 190 + 10, (i / 15) * 80 + 10);
        if case == 2 {
            writeln!(src, "::label[River {i:04}]{{path=\"M{x} {} q75 -48 150 0\" pathAlign=\"center\"}}", y + 42)
                .unwrap();
            continue;
        }
        let mut frame = json!({"name":format!("s{i}"),"width":px(162.),"height":px(70.),"overlap":"allow",
            "placement":{"anchor":{"to":"page","edge":"top-left"},"offset":{"x":px(x as f64),"y":px(y as f64)}}});
        if case == 1 {
            frame["path"] = "M0 42 q75 -48 150 0".into();
            frame["pathAlign"] = "center".into();
        }
        frames.push(frame);
        writeln!(src, ":::frame{{slot=s{i}}}\nRiver {i:04}\n:::\n").unwrap();
    }
    src.push_str(if case == 2 { ":::" } else { "::::" });
    let mut options = json!({"page":{"width":px(3000.),"height":px(1800.),"margins":{"top":px(20.),"bottom":px(20.),"left":px(20.),"right":px(20.)}}});
    if case != 2 {
        options["pageTemplates"] = json!([{"id":"p","area":"trim","frames":frames}]);
    }
    let map = json!({"id":"map","kind":"svg","typeId":"figure","createdAt":0,"updatedAt":0,
        "svg":{"fileId":"bee.svg","width":2900,"height":1600}});
    pages::document(&src, options, &[map])
}

fn check(case: usize, view: &Snapshot) {
    assert_eq!(view.page_count(), 1);
    let mut count = 0;
    for p in view.pages() {
        for f in p.fragments.iter() {
            if case == 2 {
                if let Some(Object::Image(img)) = f.object.as_deref()
                    && let Some(labels) = &img.labels
                {
                    count += labels
                        .items
                        .iter()
                        .filter(|l| l.lines.len() == 1 && l.lines[0].line.is_on_path() && !l.overflow)
                        .count();
                }
            } else {
                count += f
                    .lines
                    .iter()
                    .filter(|r| {
                        r.text().starts_with("River ") && r.line.is_on_path() == (case == 1) && !r.line.overfull
                    })
                    .count();
            }
        }
    }
    assert_eq!(count, LABELS, "case {case}");
}
fn main() -> Result<()> {
    let n = std::env::args().nth(1).and_then(|v| v.parse::<usize>().ok()).unwrap_or(51).clamp(1, 1000);
    let engine = pages::engine();
    let docs = [0, 1, 2].map(document);
    let mut samples = [0, 1, 2].map(|_| Vec::with_capacity(n));
    for trial in 0..=n {
        for offset in 0..3 {
            let case = (trial + offset) % 3;
            let before = allocations::totals();
            let now = Instant::now();
            let view = engine.compose(&docs[case])?;
            let elapsed = now.elapsed().as_secs_f64() * 1000.;
            let after = allocations::totals();
            check(case, &view);
            if trial > 0 {
                samples[case].push((elapsed, after.0 - before.0, after.1 - before.1));
            }
        }
    }
    for (name, mut values) in ["straight", "curved", "figure"].into_iter().zip(samples) {
        values.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let q = |p: usize| values[((n - 1) * p).div_ceil(100)];
        println!(
            "{}",
            json!({"case":name,"labels":LABELS,"samples":n,"unit":"ms","p50":q(50).0,
            "p95":q(95).0,"p99":q(99).0,"allocationsAtMedian":q(50).1,"bytesAtMedian":q(50).2})
        );
    }
    Ok(())
}
