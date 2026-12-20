//! A composed page borrows ink from at most one neighboring physical page.
//! The caller can request just that frame's fragments when needed.
use super::{block, line, mode, point, rect, source};
use postext_engine::{
    ComposedFrame, ComposedModule, ComposedPage, ContinuationMark, Error, Page, PathElement, Point, Result, Snapshot,
};
use serde_json::{Value, json};

fn segment(element: &PathElement) -> Value {
    match *element {
        PathElement::Move(p) => json!(["M", p.x, p.y]),
        PathElement::Line(p) => json!(["L", p.x, p.y]),
        PathElement::Quad(a, b) => json!(["Q", a.x, a.y, b.x, b.y]),
        PathElement::Cubic(a, b, c) => json!(["C", a.x, a.y, b.x, b.y, c.x, c.y]),
        PathElement::Close => json!(["Z"]),
    }
}

pub(super) fn module(view: &Snapshot, page: usize, m: &ComposedModule) -> Value {
    let attrs =
        m.attrs.keys().filter_map(|k| Some((k.clone(), source(view.module_attribute(page, &m.name, k)?)))).collect();
    json!({
        "name": m.name.as_ref(),"template":m.template.as_ref(),"configPath":m.config_path.as_ref(),
        "first":block(m.first),"last":block(m.last),"source":view.module_source(page,&m.name).map(source),
        "rect":m.rect.map(rect),"flowRect":m.flow_rect.map(rect),"attrs":m.attrs.as_ref(),"attrSources":Value::Object(attrs)
    })
}

fn frame(
    view: &Snapshot,
    page: &Page,
    here: &ComposedFrame,
    reservations: &[ContinuationMark],
    glyphs: bool,
) -> Result<Value> {
    let (owner, original) = if here.facing.is_some() {
        let (owner, original, _) = view.frame_owner(page.index, &here.name).ok_or(Error::InvalidPosition)?;
        (owner, original)
    } else {
        (page, here)
    };
    let chapter = owner.composed.as_ref().ok_or(Error::InvalidPosition)?.first.chapter;
    let address = |other: Option<usize>, id: &str| json!({"chapter":other.unwrap_or(chapter),"id":id});
    let mut item = json!({
        "id":here.id.as_ref(),"name":here.name.as_ref(),"chapter":chapter,
        "configPath":here.config_path.as_ref(),"style":here.style.as_deref(),
        "fence":original.fence.map(block),"source":view.frame_source(owner.index,&here.name).map(source),
        "rect":rect(here.rect),"bounds":rect(here.bounds()),"writing":mode(here.writing),
        "rotate":here.rotate,"layer":here.layer,"scale":here.scale,"overflow":here.overflow,
        "transform":here.transform.0,"contentTransform":here.content_transform.0,
        "ownerPage":owner.index,"offset":point(here.facing.unwrap_or(Point::ZERO)),
        "columns":[original.columns.start,original.columns.end],
        "fragments":[original.fragments.start,original.fragments.end],
        "continuedFrom":original.continued_from.as_deref().map(|id|address(original.continued_from_chapter,id)),
        "continuesTo":original.continues_to.as_deref().map(|id|address(original.continues_to_chapter,id))
    });
    if let Some(panel) = &here.panel {
        let surfaces = panel
            .surfaces
            .iter()
            .map(|s| {
                json!({
                    "bounds":rect(s.bounds),"outline":s.outline.iter().map(segment).collect::<Vec<_>>(),
                    "fill":super::color(s.fill),"border":s.border.map(|(c,w)|(super::color(c),w))
                })
            })
            .collect::<Vec<_>>();
        let fit = (here.scale != 1.).then_some((here.rect.origin(), here.scale));
        let lettering = |l: &postext_engine::PlacedLine| super::projected_line(view, None, l, glyphs, fit);
        let label = panel.label.as_ref().map(lettering);
        let title = panel.title.iter().map(lettering).collect::<Vec<_>>();
        item["panel"] = json!({"surfaces":surfaces,"label":label,"title":title});
    }
    if !here.marks.is_empty() {
        item["marks"] = Value::Array(here.marks.iter().map(|l| line(view, None, l, glyphs)).collect());
        item["markBoxes"] = Value::Array(
            reservations
                .iter()
                .map(|m| {
                    json!({
                        "incoming":m.incoming,"lines":[m.lines.start,m.lines.end],"bounds":rect(m.bounds)
                    })
                })
                .collect(),
        );
    }
    Ok(item)
}

pub(super) fn project(view: &Snapshot, page: &Page, sheet: &ComposedPage, glyphs: bool) -> Result<Value> {
    let mut result = json!({
        "template":sheet.template.as_ref(),"configPath":sheet.config_path.as_ref(),
        "index":sheet.index,"first":block(sheet.first),"last":block(sheet.last),
        "source":view.page_source(page.index).map(source),"attrs":sheet.attrs.as_ref(),
        "continuation":sheet.continuation,"half":sheet.half,"facingPage":page.facing_page(),
        "paintOrder":sheet.paint_order.as_ref(),"readingOrder":sheet.reading_order.as_ref()
    });
    let ranges = sheet
        .attrs
        .keys()
        .filter_map(|key| Some((key.clone(), source(view.page_attribute(page.index, key)?))))
        .collect();
    result["attrSources"] = Value::Object(ranges);
    let placed = sheet.placed_modules();
    let pending = sheet.pending_module_count();
    if !placed.is_empty() || pending != 0 {
        result["modules"] = Value::Array(placed.iter().map(|m| module(view, page.index, m)).collect());
        result["pendingModules"] = pending.into();
    }
    result["frames"] = Value::Array(
        sheet
            .frames
            .iter()
            .enumerate()
            .map(|(i, f)| frame(view, page, f, sheet.continuation_marks(i), glyphs))
            .collect::<Result<_>>()?,
    );
    Ok(result)
}
