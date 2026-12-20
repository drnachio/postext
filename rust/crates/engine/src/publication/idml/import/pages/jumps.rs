//! Subtract jump wraps from a frame and link the surviving intervals.
use super::*;
#[derive(Clone, Copy)]
pub(super) struct Jump<'a> {
    item: &'a Item,
    b: Bounds,
}
impl<'a> Jump<'a> {
    pub fn of(leaf: Leaf<'a>) -> Option<Self> {
        let w = leaf.item.wrap.as_deref()?;
        if w.inverse || !matches!(w.mode.as_str(), "JumpObjectTextWrap" | "NextColumnTextWrap") {
            return None;
        }
        let [t, l, b, r] = w.offset;
        Some(Self {
            item: leaf.item,
            b: Bounds {
                left: leaf.b.left - l,
                top: leaf.b.top - t,
                right: leaf.b.right + r,
                bottom: if w.mode == "NextColumnTextWrap" { f64::INFINITY } else { leaf.b.bottom + b },
            },
        })
    }
    fn meets(self, frame: Bounds) -> bool {
        self.b.left < frame.right && self.b.right > frame.left && self.b.top < frame.bottom && self.b.bottom > frame.top
    }
    fn spans(self, frame: Bounds, inset: [f64; 4]) -> bool {
        self.b.left <= frame.left + inset[1] + 0.5 && self.b.right >= frame.right - inset[3] - 0.5
    }
}
fn bands(b: Bounds, cuts: &mut [Jump<'_>], min: f64) -> Vec<Bounds> {
    cuts.sort_by(|a, b| a.b.top.total_cmp(&b.b.top));
    let mut y = b.top;
    let mut out = Vec::new();
    for cut in cuts {
        let bottom = b.bottom.min(cut.b.top);
        if bottom > y && bottom - y >= min {
            out.push(Bounds { top: y, bottom, ..b })
        }
        y = y.max(cut.b.bottom);
        if y >= b.bottom {
            break;
        }
    }
    if y < b.bottom && b.bottom - y >= min {
        out.push(Bounds { top: y, ..b })
    }
    out
}
impl Sheets<'_> {
    pub(super) fn cut(&mut self, ctx: &mut Context<'_>) -> Result<()> {
        let mut kept = HashSet::new();
        let min = 0.75 * ctx.looks.body.map(|i| ctx.looks.all[i].cf.leading).unwrap_or(12.);
        let mut cut = 0;
        for sheet in &mut self.all {
            if sheet.jumps.is_empty() {
                continue;
            }
            for i in 0..sheet.slots.len() {
                checkpoint(ctx.cancel)?;
                let slot = &sheet.slots[i];
                let item = slot.leaf.item;
                let Some(tf) = item.text_frame.as_deref().filter(|tf| !tf.ignore_wrap && slot.text().is_some()) else {
                    continue;
                };
                let mut mine =
                    sheet.jumps.iter().copied().filter(|j| !eq(j.item, item) && j.meets(slot.b)).collect::<Vec<_>>();
                if mine.is_empty() {
                    continue;
                }
                let fits = slot.angle == 0.
                    && !slot.on_path
                    && (tf.columns <= 1 || mine.iter().all(|j| j.spans(slot.b, tf.inset)));
                let pieces = if fits { bands(slot.b, &mut mine, min) } else { Vec::new() };
                if pieces.is_empty() {
                    kept.extend(mine.iter().map(|j| from_ref(j.item)));
                    ctx.rep.add("jumpWrapApproximated",Warning,"A text frame behind a Jump Object or Jump to Next Column wrap that cannot be cut round it (turned, on a path, several columns the object does not span, or no room left) runs round the object beside it",Some(&format!("page {}",sheet.page.name)));
                    continue;
                }
                self.jumped.extend(mine.iter().map(|j| from_ref(j.item)));
                cut += 1;
                sheet.slots[i].b = pieces[0];
                let mut prev = i;
                for &b in &pieces[1..] {
                    let mut piece = sheet.slots[i].clone();
                    piece.b = b;
                    piece.continues = true;
                    piece.next_piece = None;
                    let next = sheet.slots.len();
                    sheet.slots[prev].next_piece = Some(next);
                    sheet.slots.push(piece);
                    prev = next;
                }
            }
        }
        if cut != 0 {
            ctx.rep.count("jumpWrap",Info,"A text frame behind an object whose wrap is Jump Object (or Jump to Next Column) is cut into chained frames above and below it, its offsets kept",None,cut)
        }
        self.jumped.retain(|p| !kept.contains(p));
        Ok(())
    }
}
