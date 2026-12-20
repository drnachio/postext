//! A common physical projection for flowing text and template footnotes.
use super::support::px;
use postext_engine::{Snapshot, vdt::Role};
use serde_json::{Value, json};
pub fn project(doc: &Snapshot) -> Value {
    let mut areas = Vec::<Value>::new();
    let mut columns = vec![];
    let mut blocks = vec![];
    let mut lines = vec![];
    for page in doc.pages() {
        let p = page.index;
        // The 1.x document places sheet notes in its single page column.
        // Native named frames have separate physical column indices.
        let note_column = |index| if page.composed.is_some() { 0 } else { index };
        for area in page.note_areas.iter() {
            let b = area.bounds;
            let ids = page.fragments[area.fragments.clone()]
                .iter()
                .map(|f| &**f.anchor.as_ref().unwrap())
                .collect::<Vec<_>>();
            let rule = area.rule.map(|(r, c)| {
                json!([
                    px(r.x),
                    px(r.center().y),
                    px(r.width),
                    px(r.height),
                    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
                ])
            });
            areas.push(json!([p, note_column(area.column), ids, px(b.x), px(b.y), px(b.width), px(b.height), rule]));
        }
        for c in page.columns.iter() {
            let b = c.flow_bounds;
            columns.push(json!([p, c.index, px(b.x), px(b.y), px(b.width), px(b.height), px(c.used)]));
        }
        for f in page.fragments.iter() {
            let b = f.bounds;
            let name = if let Role::Note(id) = &f.role { id.as_ref() } else { "" };
            let column = if matches!(f.role, Role::Note(_)) { note_column(f.column) } else { f.column };
            blocks.push(json!([p, column, name, px(b.x), px(b.y), px(b.width), px(b.height)]));
            for l in f.lines.iter() {
                let b = l.bounds;
                let r = doc.line_source(f, l).map(|s| s.utf16()).unwrap_or_default();
                lines.push(json!([
                    p,
                    column,
                    name,
                    l.text(),
                    r.start,
                    r.end,
                    px(b.x),
                    px(b.y),
                    px(b.width),
                    px(b.height),
                    px(l.baseline()),
                    l.line.hyphenated
                ]));
            }
        }
    }
    let key = |v: &Value, x: usize| (v[0].as_u64(), v[1].as_u64(), v[x + 1].as_i64(), v[x].as_i64());
    blocks.sort_by_key(|v| key(v, 3));
    lines.sort_by_key(|v| key(v, 6));
    json!({"lines":lines,"blocks":blocks,"columns":columns,"areas":areas})
}
