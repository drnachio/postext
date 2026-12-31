//! The words inside the drawings of a book. A drawing in a page of HTML or
//! of an EPUB cannot use the faces of the page, so a reader would set its
//! words in some face of the system. They are set here as outlines, with
//! the faces that the PDF uses.
use super::media::{Asset, identify};
use crate::{Diagnostic, Snapshot, vdt::Image};
use std::collections::BTreeMap;

/// Names that stand for a kind of face.
const GENERIC: &[&str] = &[
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "math",
    "emoji",
    "fangsong",
    "inherit",
    "initial",
    "unset",
    "revert",
    "revert-layer",
    "-apple-system",
    "blinkmacsystemfont",
];

/// A face that some words of a drawing ask for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Wanted {
    /// Names in order of preference, without the generic ones.
    pub families: Vec<String>,
    pub weight: u16,
    pub italic: bool,
}

fn families(list: &str) -> Vec<String> {
    let names = list.split(',').map(|n| n.trim().trim_matches(['\'', '"']).trim());
    names.filter(|n| !n.is_empty() && !GENERIC.contains(&n.to_ascii_lowercase().as_str())).map(str::to_owned).collect()
}

/// The value of a property in a list of declarations.
fn declared<'a>(css: &'a str, name: &str) -> Option<&'a str> {
    css.split(';').filter_map(|d| d.split_once(':')).rfind(|(n, _)| n.trim() == name).map(|(_, v)| v.trim())
}

fn weight(value: Option<&str>) -> u16 {
    match value {
        Some("bold" | "bolder") => 700,
        Some(v) => v.parse().unwrap_or(400),
        None => 400,
    }
}

fn slanted(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.starts_with("italic") || v.starts_with("oblique"))
}

/// The families that a drawing brings, and those that its words ask for.
/// Nothing if it has no words.
fn read(svg: &str) -> Option<(Vec<String>, Vec<Wanted>)> {
    if !svg.contains("<text") && !svg.contains(":text") {
        return None;
    }
    let options = roxmltree::ParsingOptions { nodes_limit: 1_000_000, ..Default::default() };
    let tree = roxmltree::Document::parse_with_options(svg, options).ok()?;
    let mut brought = vec![];
    let mut wanted = vec![];
    for style in tree.descendants().filter(|n| n.tag_name().name() == "style") {
        let css: String = style.children().filter_map(|n| n.text()).collect();
        for rule in css.split('}') {
            let Some((selector, body)) = rule.rsplit_once('{') else { continue };
            let Some(list) = declared(body, "font-family") else { continue };
            if selector.trim_end().ends_with("@font-face") {
                brought.extend(families(list));
            } else {
                wanted.push(Wanted {
                    families: families(list),
                    weight: weight(declared(body, "font-weight")),
                    italic: slanted(declared(body, "font-style")),
                });
            }
        }
    }
    let mut words = false;
    for text in tree.descendants().filter(|n| n.is_text() && n.text().is_some_and(|t| !t.trim().is_empty())) {
        if !text.ancestors().any(|n| n.tag_name().name() == "text") {
            continue;
        }
        words = true;
        let value = |name: &str| {
            let own = |n: roxmltree::Node<'_, '_>| {
                let inline = n.attribute("style").and_then(|s| declared(s, name)).map(str::to_owned);
                inline.or_else(|| n.attribute(name).map(|v| v.trim().to_owned())).filter(|v| v != "inherit")
            };
            text.ancestors().find_map(own)
        };
        if let Some(list) = value("font-family") {
            wanted.push(Wanted {
                families: families(&list),
                weight: weight(value("font-weight").as_deref()),
                italic: slanted(value("font-style").as_deref()),
            });
        }
    }
    wanted.sort();
    wanted.dedup();
    words.then_some((brought, wanted))
}

/// The faces of a drawing that neither the book nor the drawing has.
pub(super) fn lacking(view: &Snapshot, svg: &str) -> Vec<Wanted> {
    let Some((brought, wanted)) = read(svg) else { return vec![] };
    let known = |name: &String| {
        brought.iter().any(|n| n.eq_ignore_ascii_case(name))
            || view.fonts().iter().any(|(_, face)| face.descriptor().family.eq_ignore_ascii_case(name))
    };
    wanted.into_iter().filter(|w| !w.families.is_empty() && !w.families.iter().any(known)).collect()
}

impl Asset {
    /// The same drawing with outlines for its words, unless it brings all
    /// their faces, or moves or answers the reader.
    #[cfg_attr(not(feature = "raster"), allow(unused_variables))]
    pub fn lettered(mut self, view: &Snapshot) -> Self {
        if self.mime == "image/svg+xml"
            && let Ok(svg) = std::str::from_utf8(&self.bytes)
            && let std::borrow::Cow::Owned(text) = crate::media::svg::screen(svg)
        {
            self.bytes = text.into_bytes().into();
        }
        #[cfg(feature = "raster")]
        if self.mime == "image/svg+xml"
            && view.document().outline_svg_words(self.file.as_deref())
            && let Ok(svg) = std::str::from_utf8(&self.bytes)
            && let Some((brought, wanted)) = read(svg)
            && !(!wanted.is_empty()
                && wanted
                    .iter()
                    .all(|w| w.families.first().is_some_and(|n| brought.iter().any(|b| b.eq_ignore_ascii_case(n)))))
            && !["<animate", "<set", "<script", "<foreignObject", "<a "].iter().any(|tag| svg.contains(tag))
            && let Some(bytes) =
                partly(view, svg).map(|s| s.into_bytes().into()).or_else(|| outlined(view, &self.bytes, svg, None))
        {
            return Self { bytes, ..self };
        }
        self
    }
}

/// A diagram to write inside an HTML page, with outlines for its words and
/// the groups of its steps. `name` keeps its parts apart from other drawings.
#[cfg_attr(not(feature = "raster"), allow(unused_variables))]
pub(super) fn inside(view: &Snapshot, svg: &str, name: &str) -> String {
    #[cfg(feature = "raster")]
    let outline = view.document().outline_svg_words(None);
    #[cfg(feature = "raster")]
    let partly = if outline { partly(view, svg) } else { None };
    #[cfg(feature = "raster")]
    if outline && partly.is_none() {
        // The names of the groups are all that is kept of them.
        let named = svg.replace("data-pt-step=\"", "id=\"step-");
        if let Some(bytes) = outlined(view, named.as_bytes(), &named, Some(format!("{name}-")))
            && let Ok(drawn) = std::str::from_utf8(&bytes)
        {
            let drawn = drawn.replace(&format!("id=\"{name}-step-"), "data-pt-step=\"");
            return drawn.replacen("<svg", "<svg aria-hidden=\"true\"", 1);
        }
    }
    #[cfg(feature = "raster")]
    let svg = partly.as_deref().unwrap_or(svg);
    // The rules of the page are stronger than the attributes of the words.
    let svg = svg.replace(" font-weight=\"", " style=\"font-weight:");
    svg.replacen("<svg", "<svg aria-hidden=\"true\"", 1)
}

/// Whether some face can draw a character, or it needs none.
#[cfg(feature = "raster")]
fn drawable(view: &Snapshot, c: char) -> bool {
    // Joiners, marks of direction and variation selectors.
    let unseen = matches!(c, '\u{ad}' | '\u{61c}' | '\u{180b}'..='\u{180f}' | '\u{e0100}'..='\u{e01ef}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}');
    unseen || c.is_whitespace() || c.is_control() || view.fonts().iter().any(|(_, face)| face.covers(c))
}

/// A drawing with a line that no face of the book can draw whole. That line
/// stays as text, for a face of the reader, and the others become outlines.
/// None for any other drawing, and for one whose lines take their look from
/// what is around them. The drawings of the engine do not.
#[cfg(feature = "raster")]
fn partly(view: &Snapshot, svg: &str) -> Option<String> {
    // A map can have thousands of names, and each test opens the faces.
    let mut known = BTreeMap::new();
    let mut lines = vec![];
    let mut at = 0;
    while let Some(start) = svg[at..].find("<text").map(|n| at + n) {
        let end = start + svg[start..].find("</text>")? + "</text>".len();
        let (tag, words) = svg[start..end - "</text>".len()].split_once('>')?;
        let whole = ["font-family", "font-size", "fill"].iter().all(|name| tag.contains(&format!(" {name}=\"")));
        if !whole
            || [" id=", " class=", " style="].iter().any(|name| tag.contains(name))
            || words.contains('<')
            || words.contains("&#")
            // A gradient or a clip is another part of the drawing.
            || tag.contains("url(")
        {
            return None;
        }
        lines.push((start..end, words.chars().all(|c| *known.entry(c).or_insert_with(|| drawable(view, c)))));
        at = end;
    }
    let around = |tag: &str| {
        let tag = tag.split_once('>').map_or(tag, |t| t.0).trim();
        tag.is_empty() || tag.starts_with("data-pt-step=") || tag.starts_with("transform=") && !tag.contains(' ')
    };
    if lines.iter().all(|(_, drawn)| *drawn)
        || ["<style", "<clipPath"].iter().any(|t| svg.contains(t))
        || !svg.split("<g").skip(1).all(around)
    {
        return None;
    }
    let head = svg[svg.find("<svg")?..].split_once('>')?.0;
    let mut own = format!("{head}>");
    for (n, (line, _)) in lines.iter().enumerate().filter(|(_, l)| l.1) {
        own.push_str(&format!("<g id=\"line-{n}\">{}</g>", &svg[line.clone()]));
    }
    own.push_str("</svg>");
    let bytes = outlined(view, own.as_bytes(), &own, None)?;
    let drawn = std::str::from_utf8(&bytes).ok()?;
    let tree = roxmltree::Document::parse(drawn).ok()?;
    let groups: BTreeMap<&str, &str> =
        tree.descendants().filter_map(|n| Some((n.attribute("id")?, &drawn[n.range()]))).collect();
    let mut out = String::with_capacity(svg.len() + drawn.len());
    let mut at = 0;
    for (n, (line, whole)) in lines.into_iter().enumerate() {
        out.push_str(&svg[at..line.start]);
        at = line.end;
        let name = format!("line-{n}");
        match groups.get(&*name) {
            Some(group) if whole => out.push_str(&group.replacen(&format!(" id=\"{name}\""), "", 1)),
            _ => out.push_str(&svg[line]),
        }
    }
    out.push_str(&svg[at..]);
    Some(out)
}

#[cfg(feature = "raster")]
fn outlined(view: &Snapshot, bytes: &[u8], svg: &str, prefix: Option<String>) -> Option<std::sync::Arc<[u8]>> {
    let tree = super::raster::codec::parse_svg(view, bytes, u64::MAX).ok()?;
    let size = tree.size();
    // A hundredth of a pixel in a figure as wide as a page.
    let digits = (5. - f64::from(size.width().max(size.height())).log10().floor()).clamp(2., 8.) as u8;
    let options = resvg::usvg::WriteOptions {
        coordinates_precision: digits,
        transforms_precision: 8,
        indent: resvg::usvg::Indent::None,
        id_prefix: prefix,
        ..Default::default()
    };
    let drawn = tree.to_string(&options);
    let rest = drawn.trim_start().strip_prefix("<svg")?;
    // The writer leaves the box out, and the picture has to stretch.
    let head = svg.split_once("<svg").and_then(|(_, t)| t.split_once('>'))?.0;
    let fill = if head.contains("preserveAspectRatio=\"none\"") { " preserveAspectRatio=\"none\"" } else { "" };
    let sized = format!("<svg viewBox=\"0 0 {} {}\"{fill}{rest}", size.width(), size.height());
    Some(sized.into_bytes().into())
}

/// The faces that the drawings of the project lack, by the name of the file.
pub(super) fn lost(view: &Snapshot) -> BTreeMap<String, Vec<Wanted>> {
    let doc = view.document();
    let mut out = BTreeMap::new();
    for file in doc.resources().iter().filter_map(|r| r.file()) {
        if out.contains_key(file) || doc.lacks(file) {
            continue;
        }
        let Ok(bytes) = doc.file(file) else { continue };
        if identify(&bytes) != Some("image/svg+xml") {
            continue;
        }
        let faces = std::str::from_utf8(&bytes).map(|svg| lacking(view, svg)).unwrap_or_default();
        if !faces.is_empty() {
            out.insert(file.to_owned(), faces);
        }
    }
    out
}

/// One finding for each of these faces, about the picture that asks for it.
pub(super) fn findings(file: &str, image: &Image, faces: Vec<Wanted>) -> impl Iterator<Item = Diagnostic> {
    let slope = |italic| if italic { "italic" } else { "normal" };
    faces.into_iter().map(move |w| {
        let family = &w.families[0];
        let text = format!(
            "No face of \"{family}\" {} for the words of \"{file}\": the text of the book lends its own",
            w.weight
        );
        let found = Diagnostic::warning("svgFontUnavailable", text).with("fileId", file).with("resourceId", &*image.id);
        found.with("family", family.as_str()).with("weight", w.weight).with("style", slope(w.italic))
    })
}
