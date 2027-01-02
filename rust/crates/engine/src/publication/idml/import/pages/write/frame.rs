use super::*;
fn padding([t, l, b, r]: [f64; 4]) -> Value {
    json!({"top":pt(t),"left":pt(l),"bottom":pt(b),"right":pt(r)})
}
impl<'a> Sheets<'a> {
    pub(super) fn frame(
        &self,
        ctx: &mut Context<'a>,
        a: Address,
        layer: usize,
        links: Option<&Links>,
        fence: &mut Fence,
    ) -> Value {
        let sheet = &self.all[a.page];
        let s = &sheet.slots[a.slot];
        let item = s.leaf.item;
        let tf = item.text_frame.as_deref();
        let t = s.text();
        let setup = ctx.frame_setup(item);
        let mut inset = setup.inset;
        let mut b = s.b;
        if let Some(t) = t
            && tf.is_some()
            && !s.on_path
            && t.story.orientation != Orientation::Vertical
        {
            if setup.starts_at_top() {
                let opens = fence.cover || !s.continues && t.frames.first().is_none_or(|f| eq(f.item, item));
                let shift = ctx.line_shift(&setup, t.p, !opens, &format!("page {}", sheet.page.name));
                if inset[0] + shift >= 0. {
                    inset[0] += shift
                } else {
                    if s.style.is_none() && s.angle == 0. {
                        b.top += inset[0] + shift
                    } else if !fence.cover {
                        ctx.rep.add("firstBaselineOff",Warning,"The first line of a frame with a fill or a stroke, or of a turned frame, stands lower than in InDesign: its first baseline is nearer the frame's edge than Postext sets a line, and the frame keeps its place",Some(&format!("{} pt (page {})",rounded(-(inset[0]+shift),10.),sheet.page.name)));
                    }
                    inset[0] = 0.;
                }
            }
            if s.style.is_none() && s.angle == 0. {
                b.bottom += FOOT_ROOM * ctx.looks.body.map(|i| ctx.looks.all[i].cf.leading).unwrap_or(12.)
            }
        }
        let mut f =
            json!({"name":s.name,"placement":design::place(b,"container"),"layer":layer,"optional":true,"pin":true});
        if s.on_path
            && let Some(source) = t
        {
            s.baseline(ctx, source, &mut f);
            return f;
        }
        if s.angle != 0. {
            f["rotate"] = json!(rounded(s.angle, 100.))
        }
        if let Some(style) = &s.style {
            f["style"] = json!(style)
        }
        if sheet.slots.iter().any(|o| !eq(s, o) && o.b.overlap(s.b) > 1.) {
            f["overlap"] = json!("allow")
        }
        if !fence.cover
            && item.wrap.as_ref().is_some_and(|w| w.mode != "None")
            && !self.jumped.contains(&from_ref(item))
            && !(t.is_some() && tf.is_some_and(|tf| tf.ignore_wrap))
        {
            f["exclude"] = json!("push")
        }
        if let (Some(t), Some(tf)) = (t, tf)
            && !s.on_path
        {
            if inset != [0.; 4] || s.style.is_some() {
                f["padding"] = padding(inset)
            }
            if tf.columns > 1 {
                f["columns"] = json!(tf.columns);
                f["columnGap"] = pt(tf.gutter)
            }
            if let Some(v) = vertical(setup.vertical) {
                f["verticalAlign"] = json!(v)
            }
            if t.story.orientation == Orientation::Vertical {
                f["writingMode"] = json!("vertical-rl")
            }
            if t.story.direction == Direction::Rtl {
                f["direction"] = json!("rtl")
            }
            if fence.cover {
                return f;
            }
            if !tf.auto_sizing.is_empty() && tf.auto_sizing != "Off" {
                ctx.rep.add(
                    "autoSizeFrames",
                    Info,
                    "An auto-sizing text frame keeps the size it had when the document was saved",
                    Some(&format!("page {}", sheet.page.name)),
                )
            }
            fence.runs_in |= links.is_some_and(|l| l.runs_in.contains(&from_ref(item)));
            let next = s
                .next_piece
                .map(|slot| Address { page: a.page, slot })
                .or_else(|| links?.next.get(&from_ref(item)).copied().filter(|v| *v != a));
            if let Some(next) = next {
                let name = &self.slot(next).name;
                if next.page == a.page {
                    f["next"] = json!(name)
                } else if next.page > a.page {
                    f["overflow"] = json!({"continueIn":format!("page:{{attr.to_{}}}#{name}",s.name),"mark":false});
                    fence.attrs.push(format!("to_{}=\"p{}\"", s.name, next.page + 1));
                } else {
                    fence.backwards += 1
                }
            }
        } else if t.is_none() {
            f["padding"] = padding([0.; 4])
        }
        f
    }
}
