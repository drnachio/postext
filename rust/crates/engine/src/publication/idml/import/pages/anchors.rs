//! Absolute custom anchors. The page and text frame can be known
//! exactly. A position relative to a line is always reported as estimated.
use super::*;
#[derive(Clone, Copy)]
struct Column<'a> {
    leaf: Leaf<'a>,
    host: Bounds,
    b: Bounds,
    from: f64,
    to: f64,
    page: usize,
}
fn margins(p: &Page) -> Bounds {
    let m = &p.margins;
    let (l, r) = if p.side == Side::Left { (m.right, m.left) } else { (m.left, m.right) };
    let r = p.bounds.width() - r;
    Bounds { left: l.min(r), right: l.max(r), top: m.top, bottom: p.bounds.height() - m.bottom }
}
fn custom(item: &Item) -> bool {
    item.anchored.as_ref().is_some_and(|a| a.position == AnchorPosition::Anchored)
        && item.children.is_empty()
        && (item.graphic.is_some() || story(item).is_some())
}
impl Column<'_> {
    fn place(&self, item: &Item, at: f64, size: f64, leading: f64) -> Option<(Bounds, bool)> {
        let attrs = &item.anchored.as_ref()?.props;
        let (w, h) = objects::size(item)?;
        let attr = |k: &str| attrs.get(k).map(String::as_str).unwrap_or_default();
        let number = |k: &str| attr(k).parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or_default();
        let p = self.leaf.page;
        let whole = Bounds::from_edges([0., 0., p.bounds.height(), p.bounds.width()]);
        let flip = attr("SpineRelative") == "true" && p.side == Side::Left;
        let point = attrs.get("AnchorPoint").map(String::as_str).unwrap_or("TopLeftAnchor");
        let mirror = |x| if flip { 1. - x } else { x };
        let px = mirror(if point.contains("Left") {
            0.
        } else if point.contains("Right") {
            1.
        } else {
            0.5
        });
        let py = if point.starts_with("Top") {
            0.
        } else if point.starts_with("Bottom") {
            1.
        } else {
            0.5
        };
        let h_ref = attr("HorizontalReferencePoint");
        let bounds = |s: &str| match s {
            "PageEdge" => Some(whole),
            "PageMargins" => Some(margins(p)),
            "TextFrame" => Some(self.host),
            "ColumnEdge" => Some(self.b),
            _ => None,
        };
        let hr = bounds(h_ref).unwrap_or(self.host);
        let mut estimated = h_ref == "AnchorLocation";
        let align = mirror(match attr("HorizontalAlignment") {
            "RightAlign" => 1.,
            "CenterAlign" => 0.5,
            _ => 0.,
        });
        let dx = number("AnchorXoffset") * if align == 0. { -1. } else { 1. };
        let x = hr.left + hr.width() * align + dx - px * w;
        let v_ref = attr("VerticalReferencePoint");
        let dy = number("AnchorYoffset");
        let y = if let Some(v) = bounds(v_ref) {
            let align = match attr("VerticalAlignment") {
                "BottomAlign" => 1.,
                "CenterAlign" => 0.5,
                _ => 0.,
            };
            v.top + v.height() * align + dy - py * h
        } else {
            estimated = true;
            let share = if self.to > self.from { ((at - self.from) / (self.to - self.from)).clamp(0., 1.) } else { 0. };
            let baseline = self.b.top + share * self.b.height() + leading * 0.8;
            let up = match v_ref {
                "LineXheight" => size * 0.47,
                "TopOfLeading" => leading * 0.8,
                s if s.to_ascii_lowercase().contains("cap") => size * 0.68,
                _ => 0.,
            };
            let y = baseline - up + dy - py * h;
            if attr("PinPosition") == "false" { y } else { y.min(self.b.bottom - h).max(self.b.top) }
        };
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let left = x.min(whole.right - w).max(0.);
        let top = y.min(whole.bottom - h).max(0.);
        Some((Bounds { left, top, right: left + w, bottom: top + h }, estimated))
    }
}
impl<'a> Sheets<'a> {
    fn columns(&self, ctx: &Context<'a>, t: &Thread<'_>) -> Vec<Column<'a>> {
        let mut out = Vec::new();
        let mut area = 0.;
        for f in &t.frames {
            let Some(&addr) = self.by_item.get(f.item.id.as_str()) else { continue };
            let s = self.slot(addr);
            if s.angle != 0. || s.on_path {
                continue;
            }
            let [top, left, bottom, right] = ctx.frame_setup(s.leaf.item).inset;
            let n = s.leaf.item.text_frame.as_ref().map_or(1, |t| t.columns.clamp(1, 40));
            let gutter = s.leaf.item.text_frame.as_ref().map_or(0., |t| t.gutter);
            let host = s.b;
            let left = host.left + left;
            let top = host.top + top;
            let bottom = top.max(host.bottom - bottom);
            let w = (((host.right - right).max(left) - left - gutter * (n - 1) as f64) / n as f64).max(0.);
            for i in 0..n {
                let x = left + (i as f64) * (w + gutter);
                let b = Bounds { left: x, top, right: x + w, bottom };
                let from = area;
                area += (w * b.height()).max(0.);
                out.push(Column { leaf: s.leaf, host, b, from, to: area, page: addr.page })
            }
        }
        out
    }
    pub(super) fn anchor(&mut self, ctx: &mut Context<'a>) -> Result<()> {
        let mut placed = HashSet::new();
        for t in &ctx.plan.stories {
            checkpoint(ctx.cancel)?;
            if !t
                .paragraphs
                .iter()
                .flat_map(|p| &p.runs)
                .flat_map(|r| &r.content)
                .any(|i| matches!(i,Inline::Item{item} if custom(item)))
            {
                continue;
            }
            let columns = self.columns(ctx, t);
            let Some(last) = columns.last().filter(|c| c.to > 0.) else { continue };
            let len = |p: &Paragraph| own_text(p).encode_utf16().count() + 1;
            let total = t.paragraphs.iter().map(len).sum::<usize>();
            let mut before = 0;
            for p in t.paragraphs.iter() {
                checkpoint(ctx.cancel)?;
                let idx = ctx.looks.ensure(p);
                let mut inside = 0;
                for inline in p.runs.iter().flat_map(|r| &r.content) {
                    if let Inline::Text { text } = inline {
                        inside += text.encode_utf16().count()
                    }
                    let Inline::Item { item } = inline else { continue };
                    if !custom(item) {
                        continue;
                    }
                    let at = ((before + inside) as f64 / total as f64) * last.to;
                    let col = columns.get(columns.partition_point(|c| c.to <= at)).unwrap_or(last);
                    let cf = &ctx.looks.all[idx].cf;
                    let Some((b, estimated)) = col.place(item, at, cf.point_size, cf.leading) else { continue };
                    let sheet = &mut self.all[col.page];
                    let leaf = Leaf { item, outer: None, parent: None, z: col.leaf.z + 0.5, ..col.leaf };
                    let place = format!("page {}", sheet.page.name);
                    let inner = story(item).and_then(|id| ctx.plan.order.get(id));
                    let content = if let Some(e) = inner.filter(|e| {
                        plan::has_content(e.story)
                            && ctx.plan.thread(&e.story.id).is_none()
                            && placed.insert(e.story.id.as_str())
                    }) {
                        let p = ctx.plan.paragraphs(&e.story.id).unwrap_or(&e.story.paragraphs);
                        Content::Text(Source { story: e.story, p, frames: &e.frames })
                    } else if item.graphic.is_some() {
                        Content::Picture(ctx.picture(item, Picture::default())?)
                    } else {
                        continue;
                    };
                    let mut slot = Slot::new(leaf, content, b, 0.);
                    slot.dress(ctx, &place)?;
                    sheet.slots.push(slot);
                    ctx.placed.insert(from_ref(item.as_ref()));
                    let what = item
                        .graphic
                        .as_ref()
                        .and_then(|g| g.link.as_ref())
                        .map(|l| l.name.clone())
                        .or_else(|| inner.and_then(|e| e.story.paragraphs.first()).map(sample))
                        .unwrap_or_else(|| "object".into());
                    let label = format!("{what} ({place})");
                    if estimated {
                        ctx.rep.add("anchoredObjectFrameEstimated",Warning,"An object anchored beside its text (custom position, level with a line) stands in a frame of its own: across the page where its rule puts it, down the page at the line of its anchor, which is estimated from the share of the story's text before it (IDML does not say where lines fall)",Some(&label))
                    } else {
                        ctx.rep.add("anchoredObjectFrame",Info,"An object anchored to its frame or its page (custom position) stands in a frame of its own where its rule puts it",Some(&label))
                    }
                }
                before += len(p)
            }
        }
        Ok(())
    }
}
