//! A strip uses an ordinary atomic display slot. Its internal axes stay
//! physical, including when a vertical column advances from right to left.
use super::{
    Content, Display, FloatPosition, Item, Plan,
    legend::{Legend, Slot},
};
use crate::{
    BlockId, CancellationToken, Composer, Diagnostic, Error, Rect, Result, StripNumber,
    comics::StripPosition,
    layout::flow::comic,
    vdt::{Object, Role},
};
use std::sync::Arc;

pub(in crate::layout) fn build(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: BlockId,
    measure: f64,
    full: bool,
    cancel: &CancellationToken,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Item> {
    let (fence, script) = plan.chapters[id.chapter].comic_entry(id.index).ok_or(Error::InvalidPosition)?;
    let spec = script.strip().ok_or(Error::InvalidPosition)?;
    let floating = match spec.position {
        StripPosition::Here => None,
        StripPosition::Top => Some(FloatPosition::Top),
        StripPosition::Bottom => Some(FloatPosition::Bottom),
        StripPosition::Auto => Some(FloatPosition::Auto),
    };
    let page = &plan.styles.page;
    let writing = page.writing;
    let vertical = writing.vertical();
    let mut style = super::display_style(&plan.styles.body);
    style.before = style.text.leading;
    // On the page the grid gives the space after it.
    style.after = if full { 0. } else { style.before };
    style.span = spec.page && full;
    let area = page.content_area(0);
    let measure = if style.span { writing.measure(area) } else { measure };
    let width = spec.width(measure, page.dpi)?;
    let dx = spec.offset(measure, width);
    let label = plan.outline.strip_labels.get(&id).map(|label| StripNumber {
        kind: spec.kind.unwrap_or_default().trim().into(),
        id: spec.id.map(str::trim).filter(|s| !s.is_empty()).map(Arc::from),
        number: label.number.as_str().into(),
    });
    let anchor = label.as_ref().and_then(|l| l.id.clone());
    let kind = label.as_ref().and_then(|l| plan.doc.type_for_resource(&l.kind));
    let caption = spec.caption.map(str::trim).unwrap_or_default();
    style.writing = writing;
    let legend = Legend::strip(plan, id, caption, kind, &style)?;
    let measured = legend.measure(worker, width)?;
    let gaps = if floating.is_some() { 2. * style.text.leading } else { 0. };
    let max = (writing.depth(area) - gaps - measured.depths.total(0.)).max(1.);
    let extent = spec.extent(&script.split.tree, width, page.dpi, vertical, max)?;
    let mut depth = extent;
    let mut lines = vec![];
    let band = Slot { x: dx, width, beside: false };
    let caption_background = legend.place(&measured, band, None, &mut depth, &mut lines);
    let above = legend.above() && measured.depths.total(0.) > 0.;
    let slot = Rect::new(dx, if above { measured.depths.total(0.) } else { 0. }, width, extent);
    let map = page.flow_to_page(page.trim());
    let origin = map.bounds(Rect::new(0., 0., measure, depth)).origin();
    let local = map.bounds(slot).origin() - origin;
    let (w, h) = if vertical { (extent, width) } else { (width, extent) };
    let frame = Rect::new(local.x, local.y, w, h);
    let (board, _) = comic::compose(plan, worker, id, fence, comic::Target::Strip(frame), cancel, diagnostics)?;
    let mut display = Display {
        columns: 1,
        frame: None,
        caption: legend.caption(),
        caption_background,
        resource_note: None,
        picture_fit: None,
        adjust: Default::default(),
        divided: None,
        margin: None,
        floating,
        wrap: None,
        refused: None,
        aside: false,
        object: None,
        lines: lines.into(),
        depth,
    };
    let strip = board.in_flow(|local| crate::StripPlacement {
        local,
        offset: crate::Point::ZERO,
        slot,
        caption_above: above,
        label,
        flow_bounds: crate::Rect::new(0., 0., measure, display.depth),
        caption: legend.strip_lines(&display.lines, extent),
        background: display.caption_background.clone(),
    });
    display.object = Some(Arc::new(Object::Comic(strip)));
    Ok(Item { skip: 0., id, role: Role::Figure, anchor, style: Arc::new(style), content: Content::Display(display) })
}
