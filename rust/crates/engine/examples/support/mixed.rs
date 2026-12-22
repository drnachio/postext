//! Collect ordinary text and heading slots independently of composed frames.
//! All positions are in the logical 1.x exchange frame and source offsets
//! refer to UTF-16 code units within the original Markdown chapter.
use super::balloons::rect;
use postext_engine::{
    Snapshot,
    vdt::{LineRole, Role},
};
use serde_json::{Value, json};

pub(super) fn project<const INCLUDE_CHILDREN: bool>(snapshot: &Snapshot) -> Value {
    let mut pages = vec![];
    let mut columns = vec![];
    let mut heads = vec![];
    let mut body = vec![];
    let slots: Vec<Value> = vec![];
    for p in snapshot.pages() {
        let page = p.index;
        let axes = snapshot.styles().page.page_to_flow(p.trim);
        pages.push(json!([page, p.label.as_ref(), p.composed.is_some()]));
        if p.composed.is_some() {
            continue;
        }
        for c in p.columns.iter() {
            let column = c.index;
            columns.push(json!([page, column, rect(axes.bounds(c.flow_bounds)), c.used]));
            for &index in c.fragments.iter() {
                let f = &p.fragments[index];
                let kind = match f.role {
                    Role::Paragraph => "paragraph",
                    Role::Heading(_) => "heading",
                    Role::ListItem(_) => "listItem",
                    _ => continue,
                };
                if !INCLUDE_CHILDREN && f.parent.is_some() {
                    continue;
                }
                let rows = f.lines.iter().filter(|l| l.role == LineRole::Body).map(|l| {
                    let r = l.exchange_bounds(axes);
                    let source = snapshot.exchange_line_source(f, l).map(|s| [s.start.utf16, s.end.utf16]);
                    json!({"text":snapshot.exchange_line_text(f,l),"source":source,"frame":rect(r),
                        "baseline":r.y+l.exchange_baseline(snapshot.fonts()),"hyphen":l.line.hyphenated})
                });
                if let Role::Heading(level) = f.role {
                    let span = snapshot.source(f.block).map(|s| [s.start.utf16, s.end.utf16]);
                    heads.push(json!({"page":page,"column":column,"level":level,"hidden":f.hidden,
                        "source":span,"frame":rect(axes.bounds(f.bounds)),"lines":rows.collect::<Vec<_>>()}));
                } else if !f.hidden {
                    body.extend(rows.map(|r| json!([page, column, kind, r])));
                }
            }
        }
    }
    let warnings = snapshot
        .diagnostics()
        .iter()
        .map(|d| {
            if INCLUDE_CHILDREN {
                json!([d.code, d.source.map(|r| r.start.utf16), d.source.map(|r| r.end.utf16)])
            } else {
                json!(d.code)
            }
        })
        .collect::<Vec<_>>();
    json!({"pages":pages,"columns":columns,"heads":heads,"body":body,"slots":slots,"warnings":warnings})
}
