use super::super::super::spreads::Spread;
use super::*;
fn exact_cover(c: GraphicCrop) -> bool {
    (c.scale_x - c.scale_y).abs() <= 0.005 * c.scale_x.max(c.scale_y)
        && !c.flipped
        && c.rotation.abs() < 0.01
        && (c.width >= 0.995 || c.height >= 0.995)
}
fn across(p: &Page, b: Bounds, n: usize) -> bool {
    if n < 2 {
        return false;
    }
    let w = p.bounds.width();
    if p.side == Side::Right { b.left < -1. && b.right > 1. } else { b.right > w + 1. && b.left < w - 1. }
}
impl<'a> Sheets<'a> {
    pub(super) fn collect(&mut self, ctx: &mut Context<'a>) -> Result<()> {
        for spread in &ctx.doc.layout.spreads {
            let mut leaves = HashMap::<_, Vec<_>>::new();
            for leaf in ctx.leaves(spread)? {
                leaves.entry(from_ref(leaf.page)).or_default().push(leaf)
            }
            for page in &spread.pages {
                checkpoint(ctx.cancel)?;
                let mut sheet = Sheet::new(page);
                let at = self.all.len();
                sheet.place(ctx, spread, leaves.remove(&from_ref(page)).unwrap_or_default())?;
                for (slot, s) in sheet.slots.iter().enumerate() {
                    if !s.on_path && s.text().is_some() {
                        self.by_item.insert(&s.leaf.item.id, Address { page: at, slot });
                    }
                }
                self.all.push(sheet);
            }
        }
        Ok(())
    }
}
impl<'a> Sheet<'a> {
    fn place(&mut self, ctx: &mut Context<'a>, spread: &'a Spread, leaves: Vec<Leaf<'a>>) -> Result<()> {
        let p = self.page;
        let place = &format!("page {}", p.name);
        if ctx.opt.master_items {
            for (n, mi) in ctx.plan.items.master_items(p).into_iter().enumerate() {
                let label = format!("master of {place}");
                let e = Element::new(mi.to_page, format!("m{}", n + 1), &label);
                ctx.master(mi.item, e, &mut self.words, &mut self.decoration)?
            }
        }
        let mut shapes = Vec::new();
        for leaf in leaves {
            checkpoint(ctx.cancel)?;
            let item = leaf.item;
            let source = story(item).and_then(|id| ctx.plan.thread(id));
            if let Some(j) = jumps::Jump::of(leaf) {
                self.jumps.push(j)
            }
            let e = Element::new(leaf.to_page, format!("s{}", leaf.z), place);
            let Some(fb) = leaf.frame().filter(|v| v.b.width() > 0.01 && v.b.height() > 0.01) else {
                if let Some(v) = ctx.shape(item, &e)? {
                    shapes.push((leaf, v))
                } else if source.is_some() {
                    ctx.rep.add("emptyFrameSize",Warning,"A text frame with no width or height cannot hold text; its story is set in the next frame of its thread, or left out",Some(place));
                }
                continue;
            };
            if fb.flipped {
                ctx.rep.add("flippedFrame", Warning, "A mirrored frame is set unmirrored", Some(place))
            }
            if across(p, leaf.b, spread.pages.len()) {
                ctx.rep.add(
                    "acrossSpine",
                    Warning,
                    "An object that runs across the spine is set on the page that holds most of it",
                    Some(place),
                )
            }
            if let Some(t) = source.filter(|t| plan::has_content(t.story)) {
                let mut s = Slot::new(leaf, Content::Text(Source::of(t)), fb.b, fb.rotation);
                s.dress(ctx, place)?;
                if rectangle(&item.paths).is_none() {
                    ctx.rep.add(
                        "shapedTextFrame",
                        Warning,
                        "Text in a frame that is not a rectangle is set in the frame's bounding box",
                        Some(place),
                    )
                }
                self.slots.push(s)
            } else if let Some(g) = &item.graphic {
                let cropped = item.graphic_crop().filter(|c| {
                    fb.rotation == 0.
                        && c.width > 0.
                        && c.height > 0.
                        && (c.width < 0.995 || c.height < 0.995)
                        && c.rotation.abs() < 0.01
                });
                let exact = cropped.is_some_and(exact_cover);
                let id = ctx.picture(item, Picture { drawn_cropped: exact, ..Default::default() })?;
                if let (Some(id), Some(c)) = (&id, cropped) {
                    let look = ctx.box_look(item, place)?;
                    let mut v = design::base("image", &e.id, fb.b);
                    v["resourceId"] = json!(id);
                    v["decorative"] = json!(design::decorative(item));
                    v["fit"] = json!("cover");
                    v["focus"] = focus(c);
                    self.decoration.push(v);
                    if let Some(stroke) = look.stroke {
                        let mut edge = design::base("box", &format!("{}-edge", e.id), fb.b);
                        edge["style"] = json!({"borderColor":stroke,"borderWidth":pt(look.weight)});
                        self.decoration.push(edge)
                    }
                    let name = Some(g.link.as_ref().map(|l| l.name.as_str()).unwrap_or(place));
                    if exact {
                        ctx.rep.add("croppedPictureCover",Info,"A picture its frame crops is drawn by the page template, cover about the cropped part's centre, which shows the part the frame showed; it is not part of reflowable output",name)
                    } else {
                        ctx.rep.add("croppedPictureAsDecoration",Warning,"A picture its frame crops is drawn by the page template (cover, about the cropped part's centre): it keeps its crop on the page and is not part of reflowable output",name)
                    }
                    continue;
                }
                let mut s = Slot::new(leaf, Content::Picture(id), fb.b, fb.rotation);
                s.dress(ctx, place)?;
                self.slots.push(s)
            } else if let Some(v) = ctx.shape(item, &e)? {
                shapes.push((leaf, v))
            }
            for path in &item.text_paths {
                if let Some(t) = ctx.plan.thread(&path.story) {
                    let mut s = Slot::new(leaf, Content::Text(Source::of(t)), leaf.b, 0.);
                    s.on_path = true;
                    self.slots.push(s)
                }
            }
            if item.wrap.as_ref().is_some_and(|w| w.mode == "Contour") {
                ctx.rep.add(
                    "contourWrap",
                    Warning,
                    "Text wrap round an object's outline is set round its bounding box",
                    Some(place),
                )
            }
        }
        for (leaf, shape) in shapes {
            let over = self.slots.iter().any(|f| f.leaf.z < leaf.z && f.b.overlap(leaf.b) > 1.);
            if over && shape["kind"] == "box" {
                let look = ctx.box_look(leaf.item, place)?;
                let mut s = Slot::new(leaf, Content::Box, leaf.b, 0.);
                s.style = Some(ctx.callout(leaf.item, &look, false));
                self.slots.push(s)
            } else {
                if over {
                    ctx.rep.add("shapeOverFrame",Warning,"A shape drawn over a text or picture frame is painted under it: page decoration lies under the frames",Some(place))
                }
                self.decoration.push(shape)
            }
        }
        paint_order(&mut self.decoration);
        Ok(())
    }
}
