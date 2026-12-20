//! Standalone covers, title pages and dividers embedded in a reflowing
//! book use the frame writer, with exact placements and no outgoing thread.
use super::super::super::{blocks::Chunk, frames::reading_order};
use super::*;
impl Templates {
    pub fn cover<'a>(&mut self, ctx: &mut Context<'a>, page: &'a Page, leaves: &[Leaf<'a>]) -> Result<Vec<Chunk>> {
        let place = &format!("page {}", page.name);
        let mut sheet = Sheet::new(page);
        if ctx.opt.master_items {
            let label = format!("master of {place}");
            for (i, mi) in ctx.plan.items.master_items(page).into_iter().enumerate() {
                ctx.master(
                    mi.item,
                    Element::new(mi.to_page, format!("m{}", i + 1), &label),
                    &mut sheet.words,
                    &mut sheet.decoration,
                )?
            }
        }
        let mut over = 0;
        for &leaf in leaves {
            checkpoint(ctx.cancel)?;
            let item = leaf.item;
            if let Some(t) = story(item).and_then(|k| ctx.plan.thread(k))
                && let Some(fb) = leaf.sized()
            {
                let slot = Slot::new(leaf, Content::Text(Source::of(t)), fb.b, fb.rotation);
                sheet.slots.push(slot);
                continue;
            }
            if sheet.slots.iter().any(|s| s.b.overlap(leaf.b) > 1.) {
                over += 1
            }
            let e = Element::new(leaf.to_page, format!("s{}", leaf.z), place);
            if let Some(v) = ctx.shape(item, &e)? {
                sheet.decoration.push(v)
            }
            if item.graphic.is_none() {
                continue;
            }
            let Some(id) = ctx.picture(item, Picture::default())? else { continue };
            let crop = item.graphic_crop().filter(|c| {
                c.width > 0. && c.height > 0. && (c.width < 0.995 || c.height < 0.995) && c.rotation.abs() < 0.01
            });
            let mut v = design::base("image", &format!("{}-picture", e.id), leaf.b);
            v["resourceId"] = json!(id);
            v["decorative"] = json!(design::decorative(item));
            v["fit"] = json!(if crop.is_some() { "cover" } else { "contain" });
            if let Some(c) = crop {
                v["focus"] = focus(c)
            }
            sheet.decoration.push(v);
        }
        if over > 0 {
            ctx.rep.count(
                "shapeOverFrame",
                Warning,
                "A shape drawn over a text or picture frame is painted under it: page decoration lies under the frames",
                Some(place),
                over,
            );
        }
        let order = reading_order(&sheet.slots, |s| (s.b, s.leaf.z, s.leaf.outer.map(from_ref)));
        let mut sheets = Sheets { all: vec![sheet], ..Default::default() };
        let mut fence = Fence { cover: true, ..Default::default() };
        let mut frames = Vec::with_capacity(order.len());
        // Original slot order is increasing paint order. Keep it separate
        // from the geometric order used to assign names and write text.
        for (n, i) in order.into_iter().enumerate() {
            checkpoint(ctx.cancel)?;
            let s = &mut sheets.all[0].slots[i];
            s.name = format!("t{}", n + 1);
            s.dress(ctx, place)?;
            frames.push(sheets.frame(ctx, Address { page: 0, slot: i }, i + 1, None, &mut fence));
            let s = &sheets.all[0].slots[i];
            if let Some(text) = s.text() {
                fence.text(ctx, s, text)?
            }
        }
        let sheet = &sheets.all[0];
        let id = self.template(ctx.doc, sheet, frames, false);
        fence.finish(sheet, &id);
        let mut chunks = Vec::new();
        if page.index > 0
            && let Some(p) = ctx.parity(page)
        {
            chunks.push(Chunk::br(&format!(":::pagebreak{{parity=\"{p}\"}}")))
        }
        chunks.push(Chunk::block(fence.text));
        Ok(chunks)
    }
}
