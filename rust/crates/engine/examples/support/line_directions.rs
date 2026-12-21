//! Compare the actual upright and rotated boxes in page coordinates.
use postext_engine::{Affinity, Point, Position, Selection, Snapshot};
use serde_json::{Value, json};

pub fn project(doc: &Snapshot, source: &str, corrected: bool) -> Value {
    let (mut words, mut ranges, mut labels, mut boxes) = (vec![], vec![], vec![], vec![]);
    for page in doc.pages() {
        for f in page.fragments.iter() {
            for l in f.lines.iter() {
                let src = doc.line_source(f, l).unwrap().utf16();
                words.push(json!([page.index, doc.exchange_line_text(f, l)]));
                ranges.push([src.start, src.end]);
                let vertical = l.line.writing.vertical();
                for (i, c) in l.line.code_boxes().iter().enumerate() {
                    if &l.text()[c.text.clone()] != "echo" {
                        continue;
                    }
                    let b = f.transform.bounds(l.code_bounds(i).unwrap());
                    boxes.push([b.x, b.y, b.width, b.height]);
                    labels.push(if vertical {
                        json!([page.index, b.y, b.height])
                    } else {
                        json!([page.index, b.x, b.width])
                    });
                }
                for r in l.line.runs.iter() {
                    if l.line.run_text(r) != Some("echo") || l.line.code_index(r).is_some() {
                        continue;
                    }
                    let mut p = l.origin();
                    if vertical {
                        p.y += r.start
                    } else {
                        p.x += r.start
                    }
                    let p = f.transform.apply(p);
                    labels.push(json!([page.index, if vertical { p.y } else { p.x }, r.advance]));
                }
            }
        }
    }
    let at = source.find("echo").unwrap();
    let pos = |n| Position::new(0, at + n);
    let (mut stops, mut inner, mut hits) = (vec![], vec![], vec![]);
    for i in 0..=4 {
        let caret = doc.caret(pos(i), if i == 4 { Affinity::Upstream } else { Affinity::Downstream });
        let target = if i == 0 || i == 4 { &mut stops } else { &mut inner };
        target.push(caret.map(|p| json!([p.line.location.page, p.center().x, p.center().y])));
        hits.push(
            caret
                .and_then(|c| doc.caret_at(c.line.location.page, c.center()))
                .map(|c| doc.offset(c.position()).unwrap().utf16),
        );
    }
    let marks = |a, b| {
        doc.highlights(&[Selection::new(pos(a), pos(b))])
            .unwrap()
            .iter()
            .map(|h| {
                let b = h.bounds;
                json!([h.page, b.x, b.y, b.width, b.height])
            })
            .collect::<Vec<_>>()
    };
    let mut result = json!({"words":words,"ranges":ranges,"labels":labels,"boxes":boxes,"stops":stops,"inner":inner,"hits":hits,"highlights":marks(0,4),"slices":marks(1,3)});
    if corrected {
        let mut clicks = vec![];
        if let Some(&[x, y, w, h]) = boxes.first() {
            let page = labels[0][0].as_u64().unwrap() as usize;
            for inset in [0.5, 1.8] {
                for end in [false, true] {
                    let p = if h > w {
                        Point::new(x + w / 2., y + if end { h - inset } else { inset })
                    } else {
                        Point::new(x + if end { w - inset } else { inset }, y + h / 2.)
                    };
                    clicks.push(doc.caret_at(page, p).and_then(|hit| {
                        let c = doc.caret(hit.position(), hit.affinity)?;
                        Some(json!([doc.offset(hit.position()).unwrap().utf16, c.center().x, c.center().y]))
                    }));
                }
            }
        }
        result["padding"] = json!(clicks);
    }
    result
}
