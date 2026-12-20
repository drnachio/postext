//! Page masters, running text, rules and folios. Literal content and
//! repeating titles share shaped lines, even in a long publication.
use super::Plan;
use crate::{
    Alignment, Color, Composer, Line, Page, Rect, Result, WritingMode,
    style::dim,
    vdt::{Decoration, DecorationSource, LineRole, PlacedLine},
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Resolve a running heading or folio. A field value is always literal,
/// even when a title contains the spelling of another field.
pub(crate) fn running_text(
    template: &str,
    page: &str,
    total: &str,
    title: &str,
    chapter: &str,
    author: &str,
) -> String {
    let mut out = String::with_capacity(template.len());
    for part in template.split_inclusive('}') {
        if let Some((before, field)) = part.rsplit_once('{')
            && let Some(value) = match field {
                "pageNumber}" => Some(page),
                "pageCount}" => Some(total),
                "title}" => Some(title),
                "chapterTitle}" | "h1}" => Some(chapter),
                "author}" => Some(author),
                _ => None,
            }
        {
            out.push_str(before);
            out.push_str(value);
        } else {
            out.push_str(part);
        }
    }
    out
}

#[derive(Default)]
pub(super) struct Cache {
    lines: BTreeMap<(bool, usize, String), Arc<Line>>,
}
fn anchor(container: Rect, edge: &str, width: f64, height: f64, dx: f64, dy: f64) -> Rect {
    let x = if edge.contains("left") {
        container.x
    } else if edge.contains("right") {
        container.right() - width
    } else {
        container.x + (container.width - width) * 0.5
    };
    let y = if edge.contains("top") {
        container.y
    } else if edge.contains("bottom") {
        container.bottom() - height
    } else {
        container.y + (container.height - height) * 0.5
    };
    Rect::new(x + dx, y + dy, width, height)
}

impl Cache {
    pub fn compose(
        &mut self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        page: &Page,
        heading: &str,
        total: usize,
    ) -> Result<Vec<(Decoration, DecorationSource)>> {
        let mut out = vec![];
        let styles = plan.styles;
        let dpi = styles.page.dpi;
        let odd = page.index.is_multiple_of(2);
        let area = page.content;
        let settings = &styles.settings;
        let rule = &settings["layout"]["columnRule"];
        if rule["enabled"] == true {
            let thickness = dim(&rule["lineWidth"], dpi, styles.body.text.size, 1.0);
            let color = Color::read(&rule["color"], Color::BLACK);
            for pair in page.columns.windows(2) {
                if pair[0].spanning || pair[1].spanning || pair[0].band != pair[1].band || !pair[0].bounds.is_valid() {
                    continue;
                }
                let a = pair[0].bounds;
                let b = pair[1].bounds;
                let line = if styles.page.writing.vertical() {
                    Rect::new(a.x, (a.bottom() + b.y - thickness) / 2.0, a.width, thickness)
                } else {
                    Rect::new((a.right().min(b.right()) + a.x.max(b.x) - thickness) / 2.0, a.y, thickness, a.height)
                };
                out.push((Decoration::Fill(line, color), DecorationSource::ColumnRule))
            }
        }
        for header in [true, false] {
            let section = &settings[if header { "header" } else { "footer" }];
            if section["enabled"] == false {
                continue;
            }
            let container = if header {
                Rect::new(area.x, page.trim.y, area.width, area.y - page.trim.y)
            } else {
                Rect::new(area.x, area.bottom(), area.width, page.trim.bottom() - area.bottom())
            };
            for (i, v) in section["elements"].as_array().into_iter().flatten().enumerate() {
                if v["enabled"] == false
                    || v["parity"] == "odd" && !odd
                    || v["parity"] == "even" && odd
                    || v["hideOnFirstPage"] == true && page.index == 0
                {
                    continue;
                }
                let id = v["id"].as_str().map(Arc::from);
                let source = if header { DecorationSource::Header(id) } else { DecorationSource::Footer(id) };
                let p = &v["placement"];
                let edge = p["anchor"]["edge"].as_str().unwrap_or("center");
                let px = |v: &serde_json::Value| dim(v, dpi, styles.body.text.size, 0.0);
                let dx = px(&p["offset"]["x"]);
                let dy = px(&p["offset"]["y"]);
                if v["kind"] == "rule" {
                    let w = if p["size"]["width"] == "fill" { area.width } else { px(&p["size"]["width"]) };
                    let h = px(&v["thickness"]);
                    let b = anchor(container, edge, w, h, dx, dy);
                    if b.is_valid() {
                        out.push((Decoration::Fill(b, Color::read(&v["color"], Color::BLACK)), source))
                    }
                    continue;
                }
                if v["kind"] != "text" {
                    continue;
                }
                let title = plan
                    .chapters
                    .first()
                    .and_then(|c| c.front.metadata["title"].as_str())
                    .or_else(|| plan.doc.metadata()["title"].as_str())
                    .unwrap_or_default();
                let content = running_text(
                    v["content"].as_str().unwrap_or_default(),
                    &page.label,
                    &total.to_string(),
                    title,
                    heading,
                    plan.doc.metadata()["author"].as_str().unwrap_or_default(),
                );
                if content.is_empty() {
                    continue;
                }
                let key = (header, i, content);
                let line = if let Some(line) = self.lines.get(&key) {
                    line.clone()
                } else {
                    let mut style = styles.body.overlay(v, &styles.page)?;
                    style.align = Alignment::Left;
                    style.first_indent = 0.0;
                    style.indent = 0.0;
                    style.inset = 0.0;
                    style.text.leading = style.text.size * v["lineHeight"].as_f64().unwrap_or(1.2).clamp(0.1, 10.0);
                    style.writing = WritingMode::Horizontal;
                    style.hyphenate = false;
                    style.runt.0 = 0.0;
                    let p = worker.plain(&key.2, &style, container.width)?;
                    let Some(line) = p.lines.first().cloned() else { continue };
                    if self.lines.len() < 2048 {
                        self.lines.insert(key, line.clone());
                    }
                    line
                };
                let bounds = anchor(container, edge, line.natural, line.height, dx, dy);
                out.push((Decoration::Text(PlacedLine { bounds, line, role: LineRole::Generated }), source));
            }
        }
        Ok(out)
    }
}
