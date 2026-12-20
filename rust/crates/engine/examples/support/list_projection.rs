//! List labels are not body text. Compare them on their own,
//! retaining both the label face and each item's actual offset.
use postext_engine::{
    Fragment, Snapshot, Transform,
    vdt::{LineRole, Role},
};
use serde_json::{Value, json};

pub(super) fn marker(doc: &Snapshot, f: &Fragment, axes: Transform) -> Option<Value> {
    let depth = match f.role {
        Role::ListItem(depth) => depth,
        Role::Navigation => 1,
        _ => return None,
    };
    let placed = f.lines.iter().find(|line| line.role == LineRole::Marker)?;
    let b = axes.bounds(placed.bounds);
    let size = placed.line.runs.first().map(|r| r.size);
    let mid = b.y + placed.exchange_baseline(doc.fonts()) - 0.3 * size.unwrap_or_default();
    let ink = placed.line.runs.first().map_or(placed.line.base_color, |run| run.color);
    let color = format!("#{:02x}{:02x}{:02x}", ink.r, ink.g, ink.b);
    if let Some(task) = placed.task_box() {
        let box_ = json!({"side":task.bounds.width,"stroke":task.stroke,"checked":task.checked});
        return Some(json!([null, b.x, b.y + b.height / 2., color, null, depth, box_]));
    }
    Some(json!([placed.text(), b.x, mid, color, size, depth, null]))
}

pub(super) fn attach(doc: &Snapshot, pages: &mut [Value]) {
    for (p, record) in doc.pages().zip(pages) {
        let page = &doc.styles().page;
        if let Some(sheet) = &p.composed {
            for (frame, slot) in sheet.frames.iter().zip(record["frames"].as_array_mut().unwrap()) {
                let (axes, _) = frame.exchange_on(page, p.trim);
                slot["markers"] = Value::Array(
                    p.fragments[frame.fragments.clone()].iter().filter_map(|f| marker(doc, f, axes)).collect(),
                );
            }
        } else {
            let axes = page.page_to_flow(p.trim);
            record["markers"] = Value::Array(p.fragments.iter().filter_map(|f| marker(doc, f, axes)).collect());
            record["body"] = Value::Array(
                p.lines()
                    .filter(|(f, l)| matches!(f.role, Role::ListItem(_)) && l.role == LineRole::Body)
                    .map(|(f, l)| {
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
                    .collect(),
            );
        }
    }
}
