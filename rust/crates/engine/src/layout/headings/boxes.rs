//! The band a box style draws with the elements of a heading design. The
//! box itself settles where the band goes on the sheet.
use super::{Fields, Frames, Head, Plan};
use crate::{
    BlockId, BlockKind, Composer, ParagraphStyle, Rect, Result,
    style::dim,
    vdt::{HeadingElement, PlacedLine},
};
use serde_json::Value;

/// Words of the box its design can print.
pub(in crate::layout) struct Words<'a> {
    pub title: &'a str,
    /// Each paragraph and list item.
    pub text: Vec<&'a str>,
}

impl<'a> Words<'a> {
    /// The text between the fences of a box, and the index of the closing one.
    pub fn read(chapter: &'a crate::ParsedChapter, open: usize, title: &'a str) -> (Self, usize) {
        let mut text = Vec::new();
        let mut depth = 0_usize;
        let mut end = chapter.len().saturating_sub(1);
        for i in open + 1..chapter.len() {
            let Some(b) = chapter.block(i) else { break };
            match b.kind {
                BlockKind::Begin(_) => depth += 1,
                BlockKind::End(_) if depth == 0 => {
                    end = i;
                    break;
                }
                BlockKind::End(_) => depth -= 1,
                BlockKind::Paragraph | BlockKind::ListItem(..) if !b.text.value.trim().is_empty() => {
                    text.push(b.text.value.trim());
                }
                _ => (),
            }
        }
        (Self { title, text }, end)
    }

    /// The paragraphs that the texts of a design print, one a line.
    pub fn printed(&self, design: &Value) -> String {
        let elements = design["slot"]["elements"].as_array().map_or(&[][..], Vec::as_slice);
        let shown = |field: &str| elements.iter().any(|e| e["content"].as_str().is_some_and(|c| c.contains(field)));
        let all = shown("{boxText}");
        let mut out = String::new();
        for (i, text) in self.text.iter().enumerate() {
            if all || shown(&format!("{{boxText.{}}}", i + 1)) {
                out.push_str(if out.is_empty() { "" } else { "\n" });
                out.push_str(text);
            }
        }
        out
    }

    /// `boxText` prints everything and `boxText.2` the second item.
    pub fn field(&self, name: &str) -> Option<String> {
        if name == "titleText" {
            return Some(self.title.to_owned());
        }
        let rest = name.strip_prefix("boxText")?;
        if rest.is_empty() {
            return Some(self.text.join("\n"));
        }
        let n: usize = rest.strip_prefix('.')?.parse().ok().filter(|n| *n > 0)?;
        Some(self.text.get(n - 1).copied().unwrap_or_default().to_owned())
    }
}

/// Drawings measured at the origin of the flow.
#[derive(Clone)]
pub(in crate::layout) struct Band {
    pub elements: Vec<HeadingElement>,
    pub lines: Vec<PlacedLine>,
    pub width: f64,
    pub depth: f64,
    /// Where that is on the sheet.
    pub area: Rect,
}

pub(in crate::layout) fn band(
    plan: &Plan<'_>,
    id: BlockId,
    design: &Value,
    style: &ParagraphStyle,
    words: Words<'_>,
    width: f64,
    worker: &mut Composer,
) -> Result<Band> {
    let head = Head { named: &Value::Null, level: &Value::Null, style, slot: design };
    let page = &plan.styles.page;
    let mut fields = Fields::new(plan, id, &head, "1", crate::layout::furniture::Extent::whole(1), None)?;
    fields.words = Some(words);
    let order = head.order(plan, 0, None);
    let area = Rect::new(0., 0., width, super::DEEP);
    let frames = |area| Frames { band: area, page: area, bleed: area, outer: None, start_right: false, dpi: page.dpi };
    let mut layout = head.layout(plan, &fields, &None, frames(area), None);
    let least = dim(&design["minHeight"], page.dpi, style.text.size, 0.);
    let (reach, _, floor) = head.reach(&mut layout, &order, worker)?;
    let depth = reach.max(least);
    let depth = depth.max(floor);
    let area = Rect::new(0., 0., width, depth);
    let projection = page.flow_to_page(page.trim());
    layout.frames = frames(area);
    layout.projection = Some(projection);
    let mut lines = Vec::new();
    let mut elements = Vec::new();
    for mark in layout.draw(&order, worker)?.into_iter().flatten() {
        mark.attach(&mut lines, &mut elements);
    }
    Ok(Band { elements, lines, width, depth, area: projection.bounds(area) })
}
