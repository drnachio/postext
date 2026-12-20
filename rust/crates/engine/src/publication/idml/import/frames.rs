//! Visible objects and the baseline of their first line. Only the two
//! grouping relationships used by flow and page composition are retained.
use super::super::{
    geometry::{Bounds, Located, decompose, path_extent},
    spreads::{Item, Page, Spread},
};
use super::{looks::own_text, objects::FrameSetup, setup::rounded, *};
use crate::Transform;
use Severity::*;
use std::collections::{HashMap, HashSet};

pub(super) const FOOT_ROOM: f64 = 0.2;
pub(super) fn vertical(mode: &str) -> Option<&'static str> {
    match mode {
        "CenterAlign" => Some("middle"),
        "BottomAlign" => Some("bottom"),
        "JustifyAlign" => Some("justify"),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Leaf<'a> {
    pub item: &'a Item,
    pub outer: Option<&'a Item>,
    pub parent: Option<&'a Item>,
    pub page: &'a Page,
    pub to_page: Transform,
    pub b: Bounds,
    pub z: f64,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct FrameBox {
    pub b: Bounds,
    pub rotation: f64,
    pub flipped: bool,
}
impl Leaf<'_> {
    pub fn sized(&self) -> Option<FrameBox> {
        self.frame().filter(|v| v.b.width() > 0.01 && v.b.height() > 0.01)
    }
    pub fn frame(&self) -> Option<FrameBox> {
        let own = path_extent(&self.item.paths, Transform::IDENTITY)?;
        let d = decompose(self.to_page);
        let w = own.width() * d.scale_x;
        let h = own.height() * d.scale_y;
        let c = self.to_page.apply(own.center());
        if ![w, h, c.x, c.y].into_iter().all(f64::is_finite) {
            return None;
        }
        let b = Bounds { left: c.x - w / 2., top: c.y - h / 2., right: c.x + w / 2., bottom: c.y + h / 2. };
        Some(FrameBox { b, rotation: if d.rotation.abs() < 0.01 { 0. } else { d.rotation }, flipped: d.flipped })
    }
}
pub(super) fn story(item: &Item) -> Option<&str> {
    item.text_frame.as_ref().map(|t| t.story.as_str()).filter(|v| !v.is_empty())
}
struct Scan<'a> {
    spread: &'a Spread,
    hidden: HashSet<&'a str>,
    parents: Vec<&'a Item>,
    leaves: Vec<Leaf<'a>>,
}
impl<'a> Scan<'a> {
    fn walk(&mut self, ctx: &mut Context<'a>, item: &'a Item) -> Result<()> {
        checkpoint(ctx.cancel)?;
        if ctx.die_items.contains(&std::ptr::from_ref(item)) {
            return Ok(());
        }
        let name = Some(item.name.as_deref().unwrap_or(&item.element));
        let states = item.states.as_deref().unwrap_or_default();
        if !states.is_empty() {
            ctx.rep.add("interactiveObjects",Warning,"Buttons, multi-state objects and form fields are set as the state they show; they do nothing in the book",name)
        }
        let inside = if item.children.is_empty() {
            states.iter().find(|v| v.active).or(states.first()).map(|s| s.items.as_slice()).unwrap_or_default()
        } else {
            item.children.as_slice()
        };
        if !inside.is_empty() && self.parents.len() < 64 {
            self.parents.push(item);
            for c in inside {
                self.walk(ctx, c)?
            }
            self.parents.pop();
            return Ok(());
        }
        let chain = self.parents.iter().copied().chain(std::iter::once(item));
        let flags = StoryFlags {
            hidden_layer: chain.clone().find_map(|i| i.layer.as_deref()).is_some_and(|id| self.hidden.contains(id)),
            hidden: chain.clone().any(|i| !i.visible),
            nonprinting: chain.into_iter().any(|i| i.nonprinting),
            ..Default::default()
        };
        if let Some((id, msg)) = plan::exclusion(flags, ctx.opt) {
            if story(item).is_none() {
                ctx.rep.add(id, Info, msg, name)
            }
            return Ok(());
        }
        let at = Located { item, spread: self.spread, parents: std::mem::take(&mut self.parents) };
        let geometry = at.placement();
        self.parents = at.parents;
        let Some(g) = geometry else {
            ctx.rep.add("noGeometry",Warning,"An object with no outline, or whose place cannot be worked out (a transform that is not a number), is left out",name);
            return Ok(());
        };
        let Some(page) = g.page else {
            if story(item).is_none() {
                ctx.rep.add(
                    "pasteboard",
                    Info,
                    r#"Objects on the pasteboard are left out (pasteboard: "include" keeps their text)"#,
                    name,
                )
            }
            return Ok(());
        };
        self.leaves.push(Leaf {
            item,
            outer: self.parents.first().copied(),
            parent: self.parents.last().copied(),
            page,
            to_page: g.to_page,
            b: g.bounds,
            z: self.leaves.len() as f64,
        });
        Ok(())
    }
}
impl FrameSetup<'_> {
    pub fn starts_at_top(&self) -> bool {
        matches!(self.vertical, "TopAlign" | "JustifyAlign")
    }
    fn offset(&self, size: f64, leading: f64) -> (f64, bool) {
        let (offset, estimated) = match self.first {
            "FixedHeight" => (self.minimum, false),
            "LeadingOffset" => (leading, false),
            "CapHeight" => (size * 0.68, true),
            "XHeight" => (size * 0.47, true),
            "EmBoxHeight" => (size * 0.88, true),
            _ => (size * 0.72, true),
        };
        if self.minimum > offset { (self.minimum, false) } else { (offset, estimated) }
    }
}
impl<'a> Context<'a> {
    pub fn leaves(&mut self, spread: &'a Spread) -> Result<Vec<Leaf<'a>>> {
        let hidden = self.doc.design.layers.iter().filter(|l| !l.visible).map(|l| l.id.as_str()).collect();
        let mut scan = Scan { spread, hidden, parents: Vec::new(), leaves: Vec::new() };
        for item in &spread.items {
            scan.walk(self, item)?
        }
        Ok(scan.leaves)
    }
    fn opening(&mut self, paragraphs: &'a [Paragraph]) -> Vec<usize> {
        let mut out = Vec::new();
        for p in paragraphs.iter().take(41) {
            out.push(self.looks.ensure(p));
            if !own_text(p).trim().is_empty()
                || p.runs.iter().flat_map(|r| &r.content).any(|i| {
                    matches!(
                        i,
                        Inline::Table { .. } | Inline::Item { .. } | Inline::Footnote { .. } | Inline::Endnote { .. }
                    )
                })
            {
                break;
            }
        }
        out
    }
    fn running(&mut self, paragraphs: &'a [Paragraph]) -> Vec<usize> {
        let mut tally = HashMap::<usize, usize>::new();
        let mut best = None;
        for p in paragraphs {
            let id = self.looks.ensure(p);
            let n = tally.entry(id).or_default();
            *n += own_text(p).encode_utf16().count();
            let n = *n;
            if best.is_none_or(|b| n > tally[&b]) {
                best = Some(id)
            }
        }
        best.into_iter().collect()
    }
    pub fn line_shift(
        &mut self,
        setup: &FrameSetup<'_>,
        paragraphs: &'a [Paragraph],
        continued: bool,
        place: &str,
    ) -> f64 {
        let lines = if continued { self.running(paragraphs) } else { self.opening(paragraphs) };
        let (Some(&first), Some(&last)) = (lines.first(), lines.last()) else { return 0. };
        let leading = self.looks.all[last].cf.leading;
        if leading <= 0. {
            return 0.;
        }
        let cf = &self.looks.all[first].cf;
        let (mut baseline, estimated) = setup.offset(cf.point_size, cf.leading);
        for &id in &lines[1..] {
            baseline += self.looks.all[id].cf.leading
        }
        if estimated {
            let label = setup.first.strip_suffix("Offset").unwrap_or(setup.first);
            self.rep.add("firstBaselineEstimated",Info,"The first line of a frame placed by the font's ascent, cap height or x-height stands where a typical text face puts it (0.72, 0.68 and 0.47 em): the importer has no font files to measure, so it may stand a point higher or lower than in InDesign",Some(&format!("{label} ({place})")));
        }
        rounded(baseline - leading * 0.8, 10.)
    }
}

// Resolve each outer group as a single object before ordering its members.
// The stable source index breaks ties in both passes.
struct Row<T> {
    b: Bounds,
    z: f64,
    data: T,
}
fn rows<T>(mut items: Vec<Row<T>>) -> Vec<T> {
    items.sort_by(|a, b| {
        a.b.top.total_cmp(&b.b.top).then_with(|| a.b.left.total_cmp(&b.b.left)).then_with(|| a.z.total_cmp(&b.z))
    });
    let mut groups = Vec::<Vec<Row<T>>>::new();
    for it in items {
        let shared =
            |r: &Row<T>| r.b.bottom.min(it.b.bottom) - r.b.top.max(it.b.top) > 0.5 * r.b.height().min(it.b.height());
        if let Some(last) = groups.last_mut().filter(|row| row.iter().any(shared)) {
            last.push(it)
        } else {
            groups.push(vec![it])
        }
    }
    groups
        .into_iter()
        .flat_map(|mut row| {
            row.sort_by(|a, b| {
                a.b.left
                    .total_cmp(&b.b.left)
                    .then_with(|| a.b.top.total_cmp(&b.b.top))
                    .then_with(|| a.z.total_cmp(&b.z))
            });
            row.into_iter().map(|r| r.data)
        })
        .collect()
}
pub(super) fn reading_order<T>(
    items: &[T],
    placement: impl Fn(&T) -> (Bounds, f64, Option<*const Item>),
) -> Vec<usize> {
    let mut groups = indexmap::IndexMap::<_, Vec<Row<usize>>>::new();
    let mut blocks = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let (b, z, group) = placement(it);
        let row = Row { b, z, data: i };
        if let Some(g) = group {
            groups.entry(g).or_default().push(row)
        } else {
            blocks.push(Row { b, z, data: vec![row] })
        }
    }
    for group in groups.into_values() {
        let mut b = group[0].b;
        let mut z = group[0].z;
        for r in &group[1..] {
            b = b.union(r.b);
            z = z.min(r.z)
        }
        blocks.push(Row { b, z, data: group })
    }
    rows(blocks).into_iter().flat_map(rows).collect()
}
