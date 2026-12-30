//! A heading retains its logical identity when the painted title uses
//! a page-wide slot or an in-column design. Pagination consumes one
//! indivisible reservation. Only the final sheet owns visible elements.
pub(super) mod boxes;
mod fields;
#[cfg(feature = "publication")]
pub(crate) mod story;

use self::fields::Fields;
pub(crate) use self::fields::HeadingSource;
use super::{
    Plan, Working,
    design::{
        art::{self, Layout, Title},
        geometry::{self, Frames, Order},
    },
};
use crate::{
    Block, BlockId, BlockKind, Composer, DesignRole, Diagnostic, Error, Page, Paragraph, ParagraphStyle, Point, Rect,
    Result, Transform,
    math::numbering::heading_style,
    style::{PageBreak, dim},
    vdt::{HeadingBand, HeadingContent},
};
use serde_json::Value;
use std::sync::Arc;

pub(super) struct Head<'a> {
    named: &'a Value,
    level: &'a Value,
    style: &'a ParagraphStyle,
    slot: &'a Value,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Location {
    page: usize,
    origin: Point,
}

pub(super) struct Prepared {
    pub paragraph: Paragraph,
    pub depth: f64,
    pub start_page: bool,
    pub depends_on_total: bool,
    /// What its design draws, from the head of the title, where a column
    /// of floats runs beside the text.
    pub marks: Box<[Rect]>,
    /// The element of an in-column design that needs more than the title, or
    /// none when its least height does.
    claim: Option<Option<Arc<str>>>,
    probe: Option<Location>,
}

impl Prepared {
    /// A large design consumes the rest of the column. Its drawing
    /// surface ends there even when a minimum or a background reaches
    /// beyond it. Keep a genuinely overset ordinary title measurable.
    pub(super) fn claimed_depth(&self, snapped: f64, available: f64) -> f64 {
        if self.depth <= self.paragraph.depth || snapped <= available + postext_layout::paginate::FIT_EPS {
            return snapped;
        }
        if self.depth <= available + postext_layout::paginate::FIT_EPS {
            self.depth.max(available)
        } else {
            self.paragraph.depth.max(available)
        }
    }
}

const DEEP: f64 = 1_000_000.;

/// The measure a design is set to, and whether a box owns it.
#[derive(Clone, Copy)]
pub(super) struct Room {
    pub width: f64,
    pub boxed: bool,
}

impl<'a> Head<'a> {
    pub fn resolve(settings: &'a Value, b: &Block, style: &'a ParagraphStyle) -> Option<Self> {
        let BlockKind::Heading(n) = b.kind else { return None };
        let level = settings["headings"]["levels"]
            .as_array()
            .and_then(|levels| levels.iter().find(|r| r["level"] == n))
            .unwrap_or(&Value::Null);
        let named = heading_style(b, settings).map_or(&Value::Null, |(_, named)| named);
        let def = if named["advancedDesign"].is_object() { named } else { level };
        let slot = if def["advancedDesign"]["enabled"] == true { &def["advancedDesign"] } else { &Value::Null };
        (style.span || !slot.is_null()).then_some(Self { level, named, style, slot })
    }
    fn property(&self, key: &str) -> &Value {
        self.named.get(key).unwrap_or(&self.level[key])
    }
    fn advanced(&self) -> bool {
        self.slot["slot"]["elements"].as_array().is_some_and(|v| !v.is_empty())
    }
    fn elements(&self) -> &[Value] {
        if self.advanced() {
            self.slot["slot"]["elements"].as_array().unwrap()
        } else if self.style.span {
            &[Value::Null]
        } else {
            &[]
        }
    }
    /// The elements that a page draws. The room of the title is measured
    /// before its page has a role, with those of every role.
    fn order(&self, plan: &Plan<'_>, page: usize, role: Option<DesignRole<'_>>) -> Order<'_> {
        let style = &plan.styles.page;
        let (first, recto) = (page + style.before == 0, style.recto(page));
        Order::new(self.elements(), |_, e| {
            e["enabled"] != false
                && !(first && e["hideOnFirstPage"] == true)
                && role.is_none_or(|r| r.accepts(e["pages"].as_str()))
                && match e["parity"].as_str() {
                    Some("even") => !recto,
                    Some("odd") => recto,
                    _ => true,
                }
        })
    }

    /// The colour of a title without a design. As written, so that the
    /// level's built-in colour does not hide the one of all headings or of
    /// the book.
    fn color(&self, plan: &Plan<'_>) -> Option<Arc<str>> {
        if self.advanced() {
            return None;
        }
        let own = plan.doc.config();
        let level = own["headings"]["levels"]
            .as_array()
            .and_then(|levels| levels.iter().find(|v| v["level"] == self.level["level"]));
        let main = own["colorPalette"].as_array().and_then(|p| p.iter().find(|v| v["id"] == "main-color"));
        art::ink(&self.named["color"])
            .or_else(|| art::ink(&level?["color"]))
            .or_else(|| art::ink(&own["headings"]["color"]))
            .or_else(|| art::ink(&main?["value"]))
            .or_else(|| art::ink(&plan.styles.settings["headings"]["color"]))
    }

    fn layout<'b>(
        &'b self,
        plan: &'b Plan<'_>,
        fields: &'b Fields<'_>,
        color: &'b Option<Arc<str>>,
        frames: Frames,
        projection: Option<Transform>,
    ) -> Layout<'b> {
        Layout {
            defs: self.elements(),
            title: Some(Title { style: self.style, color: color.as_ref() }),
            source: fields,
            doc: plan.doc,
            styles: plan.styles,
            frames,
            projection,
            sheet: false,
            inherit: false,
        }
    }

    /// How deep the elements reach below the top of a band that is not
    /// closed yet, with the one that reaches deepest, and the least depth
    /// that holds the texts riding on its foot.
    fn reach(
        &self,
        layout: &mut Layout<'_>,
        order: &Order<'_>,
        worker: &mut Composer,
    ) -> Result<(f64, Option<usize>, f64)> {
        let marks = layout.draw(order, worker)?;
        let other = if marks.iter().flatten().any(|r| r.bounds.bottom() > DEEP / 4.) {
            layout.frames.band.height = 2. * DEEP;
            Some(layout.draw(order, worker)?)
        } else {
            None
        };
        let mut depth = 0.;
        let mut deepest = None;
        let mut floor = 0_f64;
        for (i, m) in marks.iter().enumerate() {
            let Some(m) = m else { continue };
            if self.elements()[i]["reserve"] == false {
                continue;
            }
            let r = m.bounds;
            if let Some(other) = &other {
                let Some(next) = &other[i] else { continue };
                let delta = next.bounds.y - r.y;
                if (next.bounds.height - r.height).abs() > 0.5 {
                    continue;
                }
                if delta.abs() > 0.5 {
                    if delta > 0. && matches!(m.element.content, HeadingContent::Text { .. }) {
                        floor = floor.max(DEEP - r.y / (delta / DEEP));
                    }
                    continue;
                }
            }
            if r.bottom() > depth {
                depth = r.bottom();
                deepest = Some(i);
            }
        }
        Ok((depth, deepest, floor))
    }

    pub fn prepare(
        &self,
        plan: &Plan<'_>,
        id: BlockId,
        Room { width, boxed }: Room,
        paragraph: Paragraph,
        previous: Option<Location>,
        worker: &mut Composer,
    ) -> Result<Prepared> {
        let style = self.style;
        let page = &plan.styles.page;
        let axes = page.page_to_flow(page.trim());
        let origin = axes.bounds(page.content_area(0)).origin();
        let loc = previous.unwrap_or(Location { page: 0, origin });
        let shift = |r: Rect| {
            let mut r = axes.bounds(r);
            r.x -= loc.origin.x;
            r.y -= loc.origin.y;
            r
        };
        let band = Rect::new(0., 0., width, DEEP);
        // As in 1.x a box reserves the depth of its heading before it has
        // a place on a sheet, so the page anchors measure from the heading.
        let (trim, bleed) = if boxed { (band, band) } else { (shift(page.trim()), shift(page.bleed())) };
        let frames = Frames { band, page: trim, bleed, outer: None, start_right: false, dpi: page.dpi };
        let fields = Fields::new(plan, id, self, "1", super::furniture::Extent::whole(1), None)?;
        let order = self.order(plan, loc.page, None);
        let color = self.color(plan);
        let mut layout = self.layout(plan, &fields, &color, frames, None);
        let least = dim(&self.slot["minHeight"], page.dpi, style.text.size, 0.);
        let (reach, deepest, floor) = self.reach(&mut layout, &order, worker)?;
        let mut depth = reach.max(least).max(paragraph.depth);
        let claims = self.advanced() && !style.span && !boxed && reach.max(least) > paragraph.depth;
        let claim = claims.then(|| {
            let id = |i: usize| self.elements()[i]["id"].as_str().map(Arc::from);
            deepest.filter(|_| least <= reach).and_then(id)
        });
        let adjustment = if style.snap && !boxed { style.after } else { 0. };
        depth = depth.max(floor - adjustment);
        let defs = self.elements();
        let depends_on_total = defs.iter().any(super::furniture::needs_total);
        let dependent = defs.iter().any(|e| {
            e["parity"].is_string()
                || e["hideOnFirstPage"] == true
                || geometry::references(e).iter().any(|r| matches!(r["to"].as_str(), Some("page" | "bleed" | "outer")))
        });
        let mut marks = Vec::new();
        if page.has_float_side() && self.advanced() && !style.span && !boxed {
            layout.frames.band.height = depth;
            for (i, mark) in layout.draw(&order, worker)?.into_iter().enumerate() {
                let own = |m: &art::Placed| m.bounds.width > 0. && m.bounds.height > 0.;
                if defs[i]["reserve"] != false {
                    marks.extend(mark.filter(own).map(|m| m.bounds));
                }
            }
        }
        let start_page =
            self.style.span && (self.property("spanBreak") != false || style.break_before != PageBreak::Auto);
        Ok(Prepared {
            paragraph,
            depth,
            start_page,
            depends_on_total,
            marks: marks.into(),
            claim,
            probe: dependent.then_some(loc),
        })
    }
}

/// One reference to an actual fragment, collected while processing the
/// solver slices so that generated labels have no independent ownership.
pub(super) struct Entry<'a> {
    pub index: usize,
    pub style: &'a Arc<ParagraphStyle>,
    pub prepared: &'a Arc<Prepared>,
}

/// A designed title of a frame. The sheet it stands on is drawn once its
/// folio is known.
pub(super) struct Kept {
    index: usize,
    style: Arc<ParagraphStyle>,
    prepared: Arc<Prepared>,
}

impl Kept {
    pub fn entry(&self) -> Entry<'_> {
        Entry { index: self.index, style: &self.style, prepared: &self.prepared }
    }
}

impl From<Entry<'_>> for Kept {
    fn from(entry: Entry<'_>) -> Self {
        Self { index: entry.index, style: entry.style.clone(), prepared: entry.prepared.clone() }
    }
}

/// Where a title is drawn.
struct Ground {
    /// From the sheet to the lines of the title.
    axes: Transform,
    trim: Rect,
    bleed: Rect,
}

impl Ground {
    /// A frame can have a writing mode of its own. When its text was made
    /// smaller, its designs are laid out at full size, so the paper is as much
    /// larger there. In a turned frame the paper turns with the text.
    fn new(sheet: &crate::PageStyle, page: &Page, fragment: usize) -> Self {
        let axes = sheet.page_to_flow(page.trim);
        let [trim, bleed] = [page.trim, page.bleed].map(|r| axes.bounds(r));
        let mut frames = page.composed.iter().flat_map(|c| c.frames.iter());
        let Some(f) = frames.find(|f| f.fragments.contains(&fragment)) else { return Self { axes, trim, bleed } };
        let origin = f.exchange_on(sheet, page.trim).0.bounds(f.rect).origin();
        let back = Transform::scale_about(origin, f.scale).inverse().filter(|_| f.scale != 1.);
        let [trim, bleed] = [trim, bleed].map(|r| back.map_or(r, |by| by.bounds(r)));
        Self { axes: f.exchange_content_on(sheet, page.trim), trim, bleed }
    }
}

pub(super) fn publish(
    plan: &Plan<'_>,
    entries: &[Entry<'_>],
    page: &mut Page,
    total: super::furniture::Extent,
    worker: &mut Composer,
    work: &mut Working<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let sheet = &plan.styles.page;
    let content = sheet.page_to_flow(page.trim).bounds(page.content);
    // A title of a later band stands under text of its page.
    let first = sheet.frames(page.index, plan.styles.body.rtl).len();
    let mut bands = vec![];
    for &Entry { index, style, prepared } in entries {
        let role = plan.design_role(page);
        let Ground { axes, trim, bleed } = Ground::new(sheet, page, index);
        let projection = axes.inverse().ok_or(Error::InvalidPosition)?;
        let f = &mut Arc::make_mut(&mut page.fragments)[index];
        let id = f.block;
        let c = &plan.chapters[id.chapter];
        let b = c.block(id.index).ok_or(Error::InvalidPosition)?;
        let Some(head) = Head::resolve(&plan.styles.settings, b, style) else { continue };
        if head.elements().is_empty() {
            continue;
        }
        let mut band = axes.bounds(f.bounds);
        if head.style.span {
            band.x = content.x;
            band.width = content.width;
        }
        if let Some(initial) = prepared.probe {
            let location = Location { page: page.index, origin: band.origin() };
            if initial != location {
                work.heading_positions.insert(id, location);
                work.heading_shifted = true;
            }
        }
        let fields = Fields::new(plan, id, &head, &page.label, total, page.part.as_deref())?;
        let frames = Frames { band, page: trim, bleed, outer: None, start_right: false, dpi: sheet.dpi };
        let color = head.color(plan);
        let layout = head.layout(plan, &fields, &color, frames, Some(projection));
        let order = head.order(plan, page.index, Some(role));
        let marks = layout.draw(&order, worker)?;
        let mut warn = |i: usize, code: &'static str| {
            let value = &head.elements()[i];
            let mut d = Diagnostic::warning(code, format!("heading element {}", value["id"]));
            d.source = c.range(id.index);
            d.page = Some(page.index);
            diagnostics.push(d);
        };
        for &(i, code) in &order.issues {
            warn(i, code)
        }
        for &i in &order.steps {
            if marks[i].is_none() {
                warn(i, "heading-element")
            }
        }
        let mut lines = Vec::new();
        let mut elements = Vec::new();
        for mark in marks.into_iter().flatten() {
            mark.attach(&mut lines, &mut elements);
        }
        let mut ordinary = std::mem::replace(&mut f.lines, lines.into());
        // The lines of a title across the page are as long as the page, but
        // its fragment keeps the width of the first column. On a mirrored
        // page both start at their right side.
        if head.style.span && axes.0[0] < 0. {
            for l in Arc::make_mut(&mut ordinary) {
                l.bounds.x -= content.width - f.bounds.width;
            }
        }
        bands.push(HeadingBand {
            fragment: index,
            opener: head.style.span && f.column < first,
            advanced: head.advanced(),
            style: head.named["id"].as_str().map(Arc::from),
            bounds: projection.bounds(band),
            ordinary,
            claim: prepared.claim.clone(),
            starts_page: prepared.start_page,
            elements: elements.into(),
        });
    }
    page.heading_bands = bands.into();
    Ok(())
}
