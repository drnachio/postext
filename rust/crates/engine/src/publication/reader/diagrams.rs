//! Diagrams on a screen: a link over each node that has one, and the
//! messages of a sequence one after another. The steps are radio buttons and
//! rules, so they need no script, and only an HTML page has them. On paper
//! the drawing is whole.
use super::{Book, N, Reader, Xml};
use crate::{
    Medium, Page, Rect, Result, Transform,
    project::label_key,
    vdt::{Image, Object},
};
use std::{borrow::Cow, fmt::Write};

const CSS: &str = include_str!("diagrams.css");
/// A picture and its links share a box in text that flows.
const LINKED: &str = ".pt-diagram{position:relative;display:inline-block;max-width:100%;line-height:0;text-indent:0}
div.pt-diagram{display:block}
";
/// On a page the buttons take a strip above the drawing, which is smaller.
/// Over a low drawing they stand out of it.
const FIXED: &str = ".pt-dgs{position:absolute;transform-origin:0 0;--pt-strip:min(50px,45%)}
.pt-dgs-bar{position:absolute;bottom:calc(100% - var(--pt-strip));inset-inline-end:0;margin:0}
.pt-dgs-d{position:absolute;top:var(--pt-strip);left:50%;height:calc(100% - var(--pt-strip));max-width:none;transform:translateX(-50%)}
.pt-dgs-d svg{display:block;width:100%;height:100%}
@media print{.pt-dgs{--pt-strip:0px}}
";

/// Whether the steps of a picture are shown one by one.
pub(in crate::publication) fn stepped(img: &Image, medium: Option<Medium>) -> bool {
    medium == Some(Medium::Html)
        && !img.decorative
        && img.svg.is_some()
        && img.slices.is_none()
        && img.crop.is_none()
        && img.diagram.as_ref().is_some_and(|d| d.reveal && d.steps > 1)
}

/// The rules that the diagrams of a book need.
pub(super) fn css(out: &mut String, book: &Book<'_>, medium: Medium, fixed: bool) -> Result<()> {
    let (mut linked, mut steps) = (false, 0);
    for item in &book.items {
        let Some(Object::Image(img)) = item.read.first.object.as_deref() else { continue };
        let Some(diagram) = &img.diagram else { continue };
        linked |= diagram.nodes.iter().any(|n| n.link.is_some());
        if stepped(img, Some(medium)) {
            steps = steps.max(diagram.steps);
        }
    }
    if linked && !fixed {
        out.push_str(LINKED);
    }
    if steps == 0 {
        return Ok(());
    }
    out.push_str(CSS);
    if fixed {
        out.push_str(FIXED);
    }
    // The steps are nested, so one that is hidden hides those after it.
    for n in 1..=steps {
        write!(out, ".pt-dgs-r{n}:checked~.pt-dgs-bar .pt-dgs-c{n}{{display:inline-flex}}")?;
        if n < steps {
            write!(out, ".pt-dgs-r{n}:checked~.pt-dgs-d [data-pt-step=\"{}\"]{{visibility:hidden}}", n + 1)?;
        }
        out.push('\n');
    }
    Ok(())
}

/// Group, step, previous and next, in the language of the book.
fn words(locale: &str) -> [&'static str; 4] {
    let key = label_key(locale);
    let row = |key: &str| {
        let mut rows = include_str!("../../../data/diagram-steps.tsv").lines().filter_map(|l| l.split_once('\t'));
        let mut cells = rows.find(|(k, _)| *k == key)?.1.split('\t');
        Some([cells.next()?, cells.next()?, cells.next()?, cells.next()?])
    };
    row(&key).or_else(|| row("en")).unwrap_or_default()
}

/// What is left of a node in a picture that is cut, in parts of what shows.
fn shown(node: Rect, crop: Option<Rect>) -> Option<Rect> {
    let Some(c) = crop else { return Some(node) };
    let (x, y) = ((node.x - c.x) / c.width, (node.y - c.y) / c.height);
    let (right, bottom) = (x + node.width / c.width, y + node.height / c.height);
    let (x, y) = (x.max(0.), y.max(0.));
    let r = Rect::new(x, y, right.min(1.) - x, bottom.min(1.) - y);
    (r.width > 0. && r.height > 0.).then_some(r)
}

/// An address without the signs that none can have, which a source may write
/// as they are.
fn address(href: &str) -> Cow<'_, str> {
    let bad = |c: char| matches!(c, ' ' | '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}');
    if !href.contains(bad) {
        return Cow::Borrowed(href);
    }
    let one = |c: char| if bad(c) { format!("%{:02X}", u32::from(c)) } else { c.to_string() };
    Cow::Owned(href.chars().map(one).collect())
}

impl Reader<'_> {
    /// The links over the nodes of a diagram, where `place` puts a part of
    /// the drawing in hundredths of the box around it.
    fn node_links(&self, out: &mut String, img: &Image, place: impl Fn(Rect) -> [f64; 4]) -> Result<()> {
        for node in img.diagram.iter().filter(|_| !img.decorative).flat_map(|d| &d.nodes) {
            let Some(link) = node.link.as_deref() else { continue };
            // An address beside the page is in no EPUB or course.
            let beside = !self.epub && !link.starts_with('#');
            let found = self.book.destination(link).and_then(|d| self.resolve(d));
            let Some(href) = found.or_else(|| beside.then(|| link.to_owned())) else { continue };
            let Some(area) = shown(node.area, img.crop) else { continue };
            write!(out, r#"<a class="pt-diagram-link" href="{}""#, Xml(&address(&href)))?;
            if !link.starts_with('#') {
                if self.medium == Medium::Html && node.target.as_deref() == Some("_blank") {
                    out.push_str(r#" target="_blank""#);
                }
                out.push_str(r#" rel="noopener noreferrer""#);
            }
            if let Some(tip) = node.tooltip.as_deref().filter(|t| !t.is_empty()) {
                write!(out, r#" title="{}""#, Xml(tip))?;
            }
            let name = if node.label.trim().is_empty() { link } else { &node.label };
            let [x, y, w, h] = place(area).map(N);
            write!(
                out,
                r#" aria-label="{}" style="position:absolute;left:{x}%;top:{y}%;width:{w}%;height:{h}%"></a>"#,
                Xml(name)
            )?;
        }
        Ok(())
    }

    /// The links of a diagram that is in the drawing of its page.
    pub(super) fn page_links(&self, out: &mut String, page: &Page, img: &Image, map: Transform) -> Result<()> {
        let (b, sheet) = (img.bounds, page.bounds);
        self.node_links(out, img, |a| {
            let r = Rect::new(b.x + a.x * b.width, b.y + a.y * b.height, a.width * b.width, a.height * b.height);
            let r = map.bounds(r);
            [r.x / sheet.width, r.y / sheet.height, r.width / sheet.width, r.height / sheet.height].map(|v| v * 100.)
        })
    }

    /// Whether the picture of a chapter has links over its parts.
    pub(super) fn has_node_links(&self, img: &Image) -> bool {
        !img.decorative && img.diagram.as_ref().is_some_and(|d| d.nodes.iter().any(|n| n.link.is_some()))
    }

    /// The links of a diagram in text that flows, inside the box of its
    /// picture.
    pub(super) fn flow_links(&self, out: &mut String, img: &Image) -> Result<()> {
        self.node_links(out, img, |a| [a.x, a.y, a.width, a.height].map(|v| v * 100.))
    }

    /// A sequence shown step by step. On a page it takes the place of the
    /// picture, which the drawing of the page leaves out.
    pub(super) fn steps(
        &self,
        out: &mut String,
        i: usize,
        img: &Image,
        page: Option<(&Page, Transform)>,
    ) -> Result<()> {
        let (Some(diagram), Some(svg)) = (&img.diagram, img.svg.as_deref()) else { return Ok(()) };
        let key = format!("{}-steps", self.book.items[i].key);
        let [group, step, previous, next] = words(&self.book.meta.language);
        let total = diagram.steps;
        write!(out, r#"<div id="{key}" role="group" aria-label="{}""#, Xml(group))?;
        if let Some((page, map)) = page {
            let (b, sheet) = (img.bounds, page.bounds);
            let at = map.apply(b.origin());
            write!(
                out,
                r#" class="pt-dgs" style="left:{}%;top:{}%;width:{}%;height:{}%"#,
                N(100. * at.x / sheet.width),
                N(100. * at.y / sheet.height),
                N(100. * b.width / sheet.width),
                N(100. * b.height / sheet.height)
            )?;
            let [a, b, c, d, ..] = map.0;
            if [a, b, c, d] != [1., 0., 0., 1.] {
                write!(out, ";transform:matrix({},{},{},{},0,0)", N(a), N(b), N(c), N(d))?;
            }
            out.push('"');
        } else {
            out.push_str(r#" class="pt-dgs""#);
        }
        out.push('>');
        for n in 1..=total {
            let name = step.replace("{n}", &n.to_string()).replace("{total}", &total.to_string());
            write!(
                out,
                r#"<input type="radio" class="pt-dgs-r pt-dgs-r{n}" name="{key}" id="{key}-{n}" aria-label="{}"{}/>"#,
                Xml(&name),
                if n == total { r#" checked="checked""# } else { "" }
            )?;
        }
        out.push_str(r#"<div class="pt-dgs-bar">"#);
        for n in 1..=total {
            let button = |out: &mut String, to: Option<usize>, title: &str, mark: &str| match to {
                Some(to) => write!(
                    out,
                    r#"<label class="pt-dgs-b" for="{key}-{to}" title="{}" aria-hidden="true">{mark}</label>"#,
                    Xml(title)
                ),
                None => write!(out, r#"<span class="pt-dgs-b pt-dgs-x" aria-hidden="true">{mark}</span>"#),
            };
            write!(out, r#"<span class="pt-dgs-c pt-dgs-c{n}">"#)?;
            button(out, (n > 1).then(|| n - 1), previous, "‹")?;
            write!(out, r#"<span aria-hidden="true">{n} / {total}</span>"#)?;
            button(out, (n < total).then_some(n + 1), next, "›")?;
            out.push_str("</span>");
        }
        out.push_str(r#"</div><div class="pt-dgs-d" dir="ltr""#);
        if page.is_some() {
            write!(out, r#" style="aspect-ratio:{}/{}""#, N(img.bounds.width), N(img.bounds.height))?;
        }
        write!(out, r#"><div role="img" aria-label="{}""#, Xml(self.book.alternative(img)))?;
        out.push_str(if page.is_some() { r#" style="height:100%">"# } else { ">" });
        out.push_str(&super::super::lettering::inside(self.book.view, svg, &key));
        out.push_str("</div>");
        self.flow_links(out, img)?;
        out.push_str("</div></div>");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    #[test]
    fn every_language_has_its_words() {
        let keys: BTreeSet<_> =
            include_str!("../../../data/diagram-steps.tsv").lines().filter_map(|l| l.split('\t').next()).collect();
        assert_eq!(keys.len(), 14);
        for key in keys {
            let [group, step, previous, next] = words(key);
            assert!(step.contains("{n}") && step.contains("{total}"), "{key}");
            assert!(!group.is_empty() && !previous.is_empty() && !next.is_empty());
        }
        assert_eq!(words("zh-TW")[2], "上一步");
        assert_eq!(words("zh-TW")[0], "圖表步驟");
        assert_eq!(words("es-MX")[0], "Pasos del diagrama");
        assert_eq!(words("eu")[0], "Steps of the diagram");
    }
}
