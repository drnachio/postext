use super::super::super::{
    format::Alignment,
    geometry::{decompose, path_extent},
    spreads::{AnchorPosition, Item, ItemKind, Page},
};
use super::super::{
    blocks::{BlockEnv, Kind, join},
    escape::attribute,
    inline::{Env, Place, Target},
    looks::own_text,
    pictures::Picture,
    setup::rounded,
    style::pt,
    *,
};
use crate::Transform;
use Severity::*;
const BESIDE: &str = "An object anchored beside its text (custom position) stands at that side of the column at the paragraph of its anchor, whose text runs beside it; one InDesign hangs out in the margin stands inside the column (layout: \"pages\" gives it a frame of its own where it stands)";
const CUSTOM: &str = "An object anchored at a custom position that is as wide as its column, centred, or anchored in a box, a note or a table is set as a block of the text right after the paragraph of its anchor";

pub(in super::super) fn size(item: &Item) -> Option<(f64, f64)> {
    let b = path_extent(&item.paths, Transform::IDENTITY)?;
    let m = decompose(item.transform);
    let scale = |v: f64| if v.is_finite() { v.abs() } else { 1. };
    let (w, h) = (b.width() * scale(m.scale_x), b.height() * scale(m.scale_y));
    (w > 0.01 && h > 0.01 && w.is_finite() && h.is_finite()).then_some((w, h))
}
fn main_width(page: &Page) -> Option<f64> {
    let m = &page.margins;
    let [x0, x1, x2, x3] = m.columns_positions.as_slice() else { return None };
    let (a, b) = (x1 - x0, x3 - x2);
    (m.column_count == 2 && (a - b).abs() >= 6.).then(|| a.max(b))
}
impl Context<'_> {
    pub fn body_width(&self) -> f64 {
        let Some(page) = self.body_pages.first() else { return 0. };
        let m = &page.margins;
        let width = (page.bounds.width() - m.left - m.right).abs();
        let n = m.column_count.max(1) as f64;
        ((width - m.column_gutter * (n - 1.)) / n).max(0.)
    }
    fn side_column(&self, item: &Item) -> bool {
        let Some(a) = item.anchored.as_ref().filter(|a| a.position == AnchorPosition::Anchored) else { return false };
        let attr = |k: &str| a.props.get(k).map(String::as_str);
        if !matches!(attr("HorizontalReferencePoint"), None | Some("ColumnEdge" | "TextFrame")) {
            return false;
        }
        let (Some(width), Some((w, _))) = (self.body_pages.first().and_then(|p| main_width(p)), size(item)) else {
            return false;
        };
        let fraction = match attr("HorizontalAlignment") {
            Some("RightAlign") => 1.,
            Some("CenterAlign") => 0.5,
            _ => 0.,
        };
        let point = attr("AnchorPoint").unwrap_or("TopLeftAnchor");
        let u = if point.contains("Left") {
            0.
        } else if point.contains("Right") {
            1.
        } else {
            0.5
        };
        let adjust = attr("AnchorXoffset").and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.);
        let x = width * fraction + adjust * if fraction == 0. { -1. } else { 1. } - u * w;
        x >= width - 2. || x + w <= 2.
    }
    fn beside(&self, item: &Item) -> Option<(&'static str, f64)> {
        let a = &item.anchored.as_ref()?.props;
        if a.get("HorizontalReferencePoint").is_some_and(|s| s == "AnchorLocation") {
            return None;
        }
        let side = match a.get("HorizontalAlignment")?.as_str() {
            "LeftAlign" | "TextAlign" => "left",
            "RightAlign" => "right",
            _ => return None,
        };
        let column = self.body_width();
        if column <= 0. {
            return None;
        }
        let share = rounded(size(item)?.0 / column, 100.);
        (0.05..0.85).contains(&share).then_some((side, share))
    }
}
impl<'p> Context<'p> {
    pub fn inline_item(&mut self, item: &'p Item, env: &mut Env<'p>, inline: bool) -> Result<Option<String>> {
        let mut blocks = Vec::new();
        let mut before = false;
        let mark = self.anchor_item(item, env, inline, &mut blocks, &mut before)?;
        if (item.anchored.as_ref().is_some_and(|a| a.position == AnchorPosition::AboveLine) || before)
            && env.place != Place::Snippet
        {
            env.before.extend(blocks);
        } else {
            env.after.extend(blocks)
        }
        Ok(mark)
    }
    fn anchor_item(
        &mut self,
        item: &'p Item,
        env: &mut Env<'p>,
        inline: bool,
        blocks: &mut Vec<String>,
        before: &mut bool,
    ) -> Result<Option<String>> {
        checkpoint(self.cancel)?;
        if self.placed.contains(&std::ptr::from_ref(item)) {
            return Ok(None);
        }
        let position = item.anchored.as_ref().map(|a| a.position).unwrap_or_default();
        let custom = position == AnchorPosition::Anchored;
        let flowing = custom && env.target == Target::Flow && env.depth == 0 && env.place == Place::Body;
        let side = flowing && item.text_frame.as_ref().is_some_and(|f| !f.story.is_empty()) && self.side_column(item);
        let beside = if flowing && !side { self.beside(item) } else { None };
        *before |= side || beside.is_some();
        let frame = path_extent(&item.paths, Transform::IDENTITY);
        if let Some(graphic) = &item.graphic {
            let name = graphic.link.as_ref().map_or("picture", |l| &l.name);
            let l = &self.looks.all[env.look];
            let point = l.cf.point_size;
            if inline
                && position == AnchorPosition::InlinePosition
                && env.place == Place::Snippet
                && let Some(b) = frame.filter(|b| b.height() > 0. && point > 0.)
            {
                if let Some(id) = self.picture(item, Picture::default())? {
                    self.rep.add("inlinePictureIcon",Info,"A picture set in a line of a table cell or a caption stands in its line as an inline symbol (:icon) of its height",Some(name));
                    let alt = item.alt_text.as_deref().unwrap_or("").replace(['[', ']', '\\', '{', '}', '\n'], " ");
                    let size = rounded(b.height() / point, 100.).max(0.1);
                    return Ok(Some(format!(r#":icon[{}]{{resource="{id}" size={size}}}"#, alt.trim())));
                }
                return Ok(None);
            }
            let align = beside.map_or(
                match l.pf.align {
                    Alignment::Center => "center",
                    Alignment::Right => "right",
                    _ => "left",
                },
                |p| p.0,
            );
            let mut p = json!({"position":"here","span":"column","align":align});
            if let Some(b) = frame.filter(|b| b.width() > 0.) {
                p["width"] = pt(b.width())
            }
            if let Some((side, _)) = beside {
                p["wrap"] = side.into()
            }
            if let Some(id) = self.picture(item, Picture { placement: Some(p), ..Default::default() })? {
                blocks.push(format!("::resource{{id=\"{id}\"}}"))
            }
            if inline && position == AnchorPosition::InlinePosition {
                self.rep.add("inlinePicture",Warning,"A picture set in a line of running text stands on a line of its own right after its paragraph, at its own width: Postext sets pictures in a line only in table cells, captions and labels",Some(name))
            } else if beside.is_some() {
                self.rep.add("anchoredObjectBeside", Warning, BESIDE, Some(name))
            } else if custom {
                self.rep.add("anchoredObjectPosition", Warning, CUSTOM, Some(name))
            }
            return Ok(None);
        }
        if let Some(frame) = item.text_frame.as_ref().filter(|f| !f.story.is_empty()) {
            let Some(story) = self.doc.stories.get(&frame.story) else {
                self.rep.add(
                    "missingStory",
                    Loss,
                    "A text frame names a story the package does not hold: the frame is left out",
                    Some(&frame.story),
                );
                return Ok(None);
            };
            if env.depth >= 5 {
                self.rep.add("deepAnchoring",Loss,"Frames anchored in frames more than five deep are left out: the text about them is set without them",Some(&frame.story));
                return Ok(None);
            }
            self.counts.stories += 1;
            let look = self.box_look(item, "anchored frame")?;
            let style = self.callout(item, &look, true);
            let mut inner = BlockEnv {
                pending: std::mem::take(&mut env.pending),
                target: Target::Box,
                page_name: env.page_name,
                depth: env.depth + 1,
                ..Default::default()
            };
            let paragraphs = self.plan.paragraphs(&frame.story).unwrap_or(&story.paragraphs);
            let chunks = self.blocks(paragraphs, &mut inner)?;
            env.pending = inner.pending;
            let sample = paragraphs
                .iter()
                .find(|p| !p.runs.is_empty())
                .or_else(|| paragraphs.first())
                .map(sample)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "text frame".into());
            let named = paragraphs
                .iter()
                .find(|p| !own_text(p).trim().is_empty())
                .and_then(|p| p.paragraph_style.as_ref())
                .and_then(|s| self.doc.resources.styles.paragraph.get(s))
                .is_some_and(|s| s.name.to_ascii_lowercase().ends_with(" title"));
            let title = chunks
                .first()
                .filter(|c| named && c.kind == Kind::Heading && !c.title.is_empty() && chunks.len() > 1)
                .map(|c| attribute(&c.title).0);
            let content = &chunks[usize::from(title.is_some())..];
            if !content.is_empty() {
                let name = title.map(|t| format!(" title=\"{t}\"")).unwrap_or_default();
                let wrap = if side {
                    " span=\"side\"".into()
                } else if let Some((align, n)) = beside {
                    format!(" wrap=\"{align}\" width={n}")
                } else {
                    String::new()
                };
                blocks.push(format!(":::callout{{type=\"{style}\"{name}{wrap}}}\n{}\n:::", join(content)));
            }
            if side {
                self.rep.add("sideColumnFloats",Info,"A frame anchored in the text at a custom position in the side column of a column-and-a-half book is a box floated into that column (span=\"side\"), set before the paragraph of its anchor",Some(&sample))
            } else if beside.is_some() {
                self.rep.add("anchoredObjectBeside", Warning, BESIDE, Some(&sample))
            } else if custom {
                self.rep.add("anchoredObjectPosition", Warning, CUSTOM, Some(&sample))
            }
            return Ok(None);
        }
        if item.kind == ItemKind::Group || !item.children.is_empty() {
            for c in &item.children {
                self.anchor_item(c, env, inline, blocks, before)?;
            }
            return Ok(None);
        }
        let look = self.box_look(item, "anchored shape")?;
        if let Some(b) = frame
            && let Some(fill) = look.fill
            && item.kind == ItemKind::Rectangle
            && b.width() <= 24.
            && b.height() <= 24.
        {
            let key = fill["paletteId"].as_str().or_else(|| fill["hex"].as_str()).unwrap_or_default();
            let size = rounded(b.width().max(b.height()), 100.);
            return Ok(Some(format!(":swatch{{color=\"{key}\" size={size}pt border=none}}")));
        }
        self.rep.add("anchoredShape",Loss,"A shape anchored in the text (a line, an oval, an empty frame) is left out: the line it stood in closes up",Some(&item.element));
        Ok(None)
    }
}
