//! Project the displayed rows of the contents in reading coordinates.
//! Ordinary pages and named frames take the same metadata path.
use postext_engine::{
    Fragment, Snapshot, Transform,
    vdt::{LineRole, Role},
};
use serde_json::{Value, json};

fn row(doc: &Snapshot, f: &Fragment, axes: Transform) -> Value {
    let source = doc.fragment_source(f).map(|s| s.utf16()).unwrap_or_default();
    let lines = f
        .lines
        .iter()
        .filter(|l| l.role != LineRole::Marker)
        .map(|l| {
            let span = doc.line_source(f, l).map(|s| s.utf16()).unwrap_or_default();
            let b = l.exchange_bounds(axes);
            json!([
                doc.exchange_line_text(f, l),
                span.start,
                span.end,
                super::rect(b),
                b.y + l.exchange_baseline(doc.fonts())
            ])
        })
        .collect::<Vec<_>>();
    let marker = super::lists::marker(doc, f, axes).into_iter().collect::<Vec<_>>();
    json!({"start":source.start,"end":source.end,"lines":lines,"marker":marker,"leaders":[]})
}
pub(super) fn attach(doc: &Snapshot, pages: &mut [Value]) {
    for (p, record) in doc.pages().zip(pages) {
        let page = &doc.styles().page;
        let mut rows = Vec::new();
        let mut take = |fragments: &[Fragment], axes| {
            rows.extend(fragments.iter().filter(|f| f.role == Role::Navigation).map(|f| row(doc, f, axes)));
        };
        if let Some(sheet) = &p.composed {
            for frame in sheet.frames.iter() {
                let (axes, _) = frame.exchange_on(page, p.trim);
                take(&p.fragments[frame.fragments.clone()], axes);
            }
        } else {
            take(&p.fragments, page.page_to_flow(p.trim));
        }
        record["contents"] = Value::Array(rows);
    }
}
