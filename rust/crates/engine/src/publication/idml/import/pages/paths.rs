//! A TextPath belongs to its item's geometry, not to the rectangular
//! TextFrame thread. The item and its picture may still have paint of their own.
use super::super::super::{format::Justification, spreads::TextPath};
use super::*;
use crate::paragraph::baseline::Baseline;

impl<'a> Sheet<'a> {
    pub(super) fn masters(&mut self, ctx: &mut Context<'a>) -> Result<()> {
        if !ctx.opt.master_items {
            return Ok(());
        }
        let mut paths = Vec::new();
        let label = format!("master of page {}", self.page.name);
        for (i, mi) in ctx.plan.items.master_items(self.page).into_iter().enumerate() {
            let at = Element::new(mi.to_page, format!("m{}", i + 1), &label);
            ctx.master_paths(mi.item, at, &mut self.words, &mut self.decoration, Some(&mut paths))?;
        }
        let count = paths.len();
        for (i, (item, to_page)) in paths.into_iter().enumerate() {
            let Some(b) = item.extent(to_page) else {
                ctx.rep.add("masterTextOnPath", Loss, "A master path has no usable geometry", Some(&label));
                continue;
            };
            let leaf =
                Leaf { page: self.page, item, to_page, b, outer: None, parent: None, z: i as f64 - count as f64 };
            self.path_stories(ctx, leaf, true)
        }
        Ok(())
    }

    pub(super) fn path_stories(&mut self, ctx: &mut Context<'a>, leaf: Leaf<'a>, master: bool) {
        for path in &leaf.item.text_paths {
            let text = if master {
                let Some(story) = ctx.doc.stories.get(&path.story).filter(|s| plan::has_content(s)) else { continue };
                Source { story, p: ctx.plan.paragraphs(&path.story).unwrap_or(&story.paragraphs), frames: &[] }
            } else {
                let Some(t) = ctx.plan.thread(&path.story) else { continue };
                Source::of(t)
            };
            let mut slot = Slot::new(leaf, Content::Text(text), leaf.b, 0.);
            slot.on_path = true;
            self.slots.push(slot);
        }
    }
}

/// Keep the original cubic handles. Brackets are lengths in the item's
/// coordinate space, including when its frame has non-uniform scaling.
fn data(leaf: Leaf<'_>, text: &TextPath) -> Option<Value> {
    let [path] = leaf.item.paths.as_slice() else { return None };
    if path.points.len() < 2 {
        return None;
    }
    let prop = |key: &str| text.props.get(key).map(String::as_str);
    let offset = |key: &str| prop(key).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite());
    let (start, end) = (offset("StartBracket"), offset("EndBracket"));
    let [a, b, c, d, x, y] = leaf.to_page.0;
    let mut segment = serde_json::json!({"transform":[a,b,c,d,x-leaf.b.left,y-leaf.b.top]});
    if path.open || start != end {
        if let Some(n) = start {
            segment["start"] = n.into();
        }
        if let Some(n) = end {
            segment["end"] = n.into();
        }
    }
    if prop("FlipPathEffect") == Some("Flipped") {
        segment["reverse"] = true.into();
    }
    let fields = serde_json::json!({
        "path": design::path_data(&leaf.item.paths, Bounds::default()),
        "pathUnit": "pt", "pathSegment": segment,
    });
    Baseline::frame(&fields).map(|_| fields)
}

impl<'a> Slot<'a> {
    /// A master has no document thread. It paints once per page it owns.
    pub(super) fn repeated(&self) -> bool {
        self.on_path && self.text().is_some_and(|s| s.frames.is_empty())
    }

    pub(super) fn baseline(&self, ctx: &mut Context<'a>, text: Source<'a>, frame: &mut Value) {
        let Some(path) = self.leaf.item.text_paths.iter().find(|p| p.story == text.story.id) else { return };
        let place = format!("page {}", self.leaf.page.name);
        frame["overlap"] = "allow".into();
        frame["height"] = "auto".into();
        frame["width"] = pt(self.b.width().max(1.));
        if text.story.direction == Direction::Rtl {
            frame["direction"] = "rtl".into()
        }
        let Some(d) =
            data(self.leaf, path).filter(|_| text.p.len() == 1 && text.story.orientation != Orientation::Vertical)
        else {
            let code = if self.repeated() { "masterTextOnPath" } else { "textOnPath" };
            ctx.rep.add(
                code,
                Loss,
                "A path needs one continuous contour and one horizontal paragraph. The story is set straight",
                Some(&place),
            );
            return;
        };
        let props = &path.props;
        let differs = |k: &str, v: &str| props.get(k).is_some_and(|p| p != v);
        if differs("PathEffect", "RainbowPathEffect")
            || differs("TextAlignment", "BaselineTextAlignment")
            || differs("PathAlignment", "CenterPathAlignment")
            || props.get("PathSpacing").and_then(|s| s.parse::<f64>().ok()).is_some_and(|v| v != 0.)
        {
            ctx.rep.add(
                "textPathAppearance",
                Warning,
                "Path effects and spacing use the baseline and tangent of the contour",
                Some(&place),
            );
        }
        let style = ctx.looks.resolver.paragraph(&text.p[0]).paragraph_format();
        frame.as_object_mut().unwrap().extend(d.as_object().unwrap().clone());
        frame["pathAlign"] = match style.justification {
            Justification::CenterAlign | Justification::CenterJustified => "center",
            Justification::RightAlign | Justification::RightJustified => "end",
            _ => "start",
        }
        .into();
        if style.justification == Justification::FullyJustified {
            frame["pathFit"] = "tracking".into();
        }
    }
}
