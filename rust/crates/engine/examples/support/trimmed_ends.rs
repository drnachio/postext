//! Compare visible text separately from collapsed and unrendered suffixes.
use postext_engine::{Affinity, Position, Selection, Snapshot};
use serde_json::{Value, json};

pub fn project(doc: &Snapshot, source: &str) -> Value {
    let (mut words, mut ranges) = (vec![], vec![]);
    for page in doc.pages() {
        for f in page.fragments.iter() {
            for l in f.lines.iter() {
                if !l.role.is_text() {
                    continue;
                }
                let r = doc.line_source(f, l).unwrap().utf16();
                words.push(json!([page.index, doc.exchange_line_text(f, l)]));
                ranges.push([r.start, r.end]);
            }
        }
    }
    let first = source.lines().next().unwrap();
    let word = first.rfind("red").unwrap() + 3;
    let marks = first.trim_end_matches([' ', '\t', '\u{3000}', '\u{2003}', '\u{00a0}']).len();
    let end = first.len();
    let pos = |n| Position::new(0, n);
    let (mut stops, mut hits, mut highlights) = (vec![], vec![], vec![]);
    for i in [word, marks, end] {
        let c = doc.caret(pos(i), Affinity::Upstream);
        stops.push(c.map(|p| json!([p.line.location.page, p.center().x, p.center().y])));
        hits.push(
            c.and_then(|p| doc.caret_at(p.line.location.page, p.center()))
                .map(|hit| doc.offset(hit.position()).unwrap().utf16),
        );
    }
    for (a, b) in [(word - 1, word), (marks, end)] {
        let rects = doc.highlights(&[Selection::new(pos(a), pos(b))]).unwrap();
        highlights.push(
            rects
                .iter()
                .map(|h| {
                    let b = h.bounds;
                    json!([h.page, b.x, b.y, b.width, b.height])
                })
                .collect::<Vec<_>>(),
        );
    }
    json!({"words":words,"ranges":ranges,"stops":stops,"hits":hits,"highlights":highlights})
}

pub fn suffix(doc: &Snapshot, source: &str) -> Value {
    let first = source.lines().next().unwrap();
    let at = Position::new(0, first.char_indices().next_back().unwrap().0);
    let mut stops = vec![];
    let mut hits = vec![];
    for side in [Affinity::Upstream, Affinity::Downstream] {
        let c = doc.caret(at, side).unwrap();
        let p = c.center();
        let page = c.line.location.page;
        let vertical = doc.line(c.line).unwrap().line.writing.vertical();
        stops.push(json!([page, p.x, p.y]));
        hits.push([-1e-5, 0., 1e-5].map(|by| {
            let delta = if vertical { postext_engine::Point::new(0., by) } else { postext_engine::Point::new(by, 0.) };
            doc.caret_at(page, p + delta).map(|h| h.offset.utf16)
        }));
    }
    json!({"stops":stops,"hits":hits})
}
