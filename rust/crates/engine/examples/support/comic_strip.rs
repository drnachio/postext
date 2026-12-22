//! Project the original inline comic slot, including the 1.x height
//! placeholder, from the public Rust VDT. The placeholder has no glyphs.
use super::{illustrated::page, rect};
use postext_engine::{Rect, Result, Snapshot, Transform, vdt::Role};
use serde_json::{Value, json};

pub(super) fn project(snapshot: &Snapshot, columns: bool) -> Result<Value> {
    let mut pages = vec![];
    let mut sections = vec![];
    let mut body = vec![];
    let mut letters = vec![];
    let style = &snapshot.styles().page;
    let map = style.page_to_flow(style.trim());
    let flow = |b: Rect| if map == Transform::IDENTITY { b } else { map.bounds(b) };
    for p in snapshot.pages() {
        assert!(p.comic().is_none());
        let mut sheet = json!({"index":p.index,"columns":p.columns.len(),"content":rect(flow(p.content))});
        if columns {
            sheet["slots"] = p
                .columns
                .iter()
                .map(|c| {
                    json!({
                        "index":c.index,"band":c.band,"span":c.spanning,"frame":rect(c.flow_bounds),"used":c.used
                    })
                })
                .collect::<Vec<_>>()
                .into();
        }
        pages.push(sheet);
        for floating in [false, true] {
            for f in p.fragments.iter().filter(|f| f.floating == floating) {
                let bounds = flow(f.bounds);
                let Some(c) = f.comic() else {
                    if matches!(f.role, Role::Paragraph | Role::Heading(_)) && !f.hidden {
                        let rows = f.lines.iter().map(|l| l.line.text.as_ref()).collect::<Vec<_>>();
                        body.push(json!([p.index, f.column, bounds.y, bounds.height, rows]));
                    }
                    continue;
                };
                let base = snapshot.source(f.block).unwrap();
                let info = c.strip().expect("strip information");
                let bounds = info.flow_bounds;
                let local = &info.local;
                let output = page(local, c.text().view(local), p.index, base.start.utf16)?;
                letters.extend(
                    output["warnings"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|w| w["kind"] == "comicPanelLetterbox")
                        .cloned(),
                );
                let mut lines: Vec<_> = f
                    .lines
                    .iter()
                    .zip(info.caption.iter()).map(|(l,g)| json!({"text":l.line.text.as_ref(),"bbox":rect(g.bounds.translate(bounds.origin())),"baseline":g.baseline+bounds.y}))
                    .collect();
                let mut val = json!({"page":p.index,"column":f.column,"floating":floating,"bbox":rect(bounds),
                    "sheet":rect(f.bounds),"sourceStart":base.start.utf16,"sourceEnd":base.end.utf16,
                    "comic":output["comic"],"frame":rect(c.sheet().frame)});
                if f.caption.is_some() {
                    let mut cap = json!({"firstLine":usize::from(!floating&&!info.caption_above),"lineCount":lines.len(),
                        "position":if info.caption_above{"above"}else{"below"}});
                    if let Some(label) = &info.label {
                        cap["typeId"] = label.kind.as_ref().into();
                        cap["number"] = label.number.as_ref().into();
                        if let Some(id) = &label.id {
                            cap["id"] = id.as_ref().into();
                        }
                    }
                    if let Some(&(r, ink)) = info.background.as_deref() {
                        cap["bar"] = json!({"rect":rect(r),
                            "background":format!("#{:02x}{:02x}{:02x}",ink.r,ink.g,ink.b)});
                    }
                    val["stripCaption"] = cap;
                }
                if !floating {
                    let slot = info.slot.translate(bounds.origin());
                    let at = if info.caption_above { lines.len() } else { 0 };
                    lines.insert(at, json!({"text":"","bbox":rect(slot),"baseline":slot.y}));
                }
                val["lines"] = lines.into();
                sections.push(val);
            }
        }
    }
    Ok(json!({"pages":pages,"sections":sections,"body":body,"letters":letters}))
}
