use super::reader::lighten::Lighter;
#[cfg(feature = "pdf")]
use super::reader::live::{Left, Live};
use super::{
    ExportOptions, holes,
    media::Asset,
    xml::{Number as N, Xml},
};
use crate::{
    Brush, Color, Command, DieHole, Error, FontId, GlyphCache, GlyphRun, Group, LetterInk, Letters, Medium, Owner,
    Path, PathElement, Point, Rect, Result, Snapshot, Transform, Winding,
    paint::{Blend, Gradient, GradientLine, GradientStop},
    runtime::Job,
};
use std::collections::{BTreeMap, btree_map::Entry};
use std::fmt::{self, Write};
use std::sync::Arc;

mod comic;
pub(super) mod facing;
mod labels;
#[cfg(feature = "pdf")]
pub(super) mod leave;
use crate::paint::letter;
pub(super) mod plates;
mod still;
pub(super) use comic::part;
pub(super) use labels::labels;
pub(super) use still::still;

struct XY(Point);
impl fmt::Display for XY {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", N(self.0.x), N(self.0.y))
    }
}
struct BoxAttrs(Rect);
impl fmt::Display for BoxAttrs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let r = self.0;
        write!(f, r#"x="{}" y="{}" width="{}" height="{}""#, N(r.x), N(r.y), N(r.width), N(r.height))
    }
}
struct Matrix(Transform);
impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d, e, g] = self.0.0.map(N);
        write!(f, "matrix({a} {b} {c} {d} {e} {g})")
    }
}
fn paint(s: &mut String, property: &str, color: Color) -> fmt::Result {
    write!(s, r##" {property}="#{:02x}{:02x}{:02x}""##, color.r, color.g, color.b)?;
    if color.a != 255 {
        write!(s, r#" {property}-opacity="{}""#, N(f64::from(color.a) / 255.))?;
    }
    Ok(())
}
pub(super) fn contours(s: &mut String, segments: &[PathElement]) -> fmt::Result {
    for &segment in segments {
        match segment {
            PathElement::Move(p) => write!(s, "M{}", XY(p))?,
            PathElement::Line(p) => write!(s, "L{}", XY(p))?,
            PathElement::Quad(p, q) => write!(s, "Q{} {}", XY(p), XY(q))?,
            PathElement::Cubic(p, q, r) => write!(s, "C{} {} {}", XY(p), XY(q), XY(r))?,
            PathElement::Close => s.push('Z'),
        }
    }
    Ok(())
}
pub(super) fn equation_picture(
    ink: crate::EquationInk<'_>,
    cache: &mut GlyphCache,
    max_bytes: usize,
) -> Result<String> {
    ink.check_embedding()?;
    let b = ink.equation.layout.view_box;
    let mut xml = String::new();
    write!(
        xml,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="{} {} {} {}" role="math" aria-label="{}">"#,
        N(ink.equation.layout.width),
        N(ink.equation.layout.height()),
        N(b.x),
        N(b.y),
        N(b.width),
        N(b.height),
        Xml(ink.equation.formula.tex())
    )?;
    // Drawing objects have no editable math node. Keep the
    // expression, display mode and TeX annotation with the shared SVG.
    write!(xml, "<metadata>{}</metadata>", ink.equation.formula.mathml())?;
    equation_paths(&mut xml, cache, ink, max_bytes)?;
    xml.push_str("</svg>");
    Ok(xml)
}

pub(super) fn equation_paths(
    out: &mut String,
    cache: &mut GlyphCache,
    ink: crate::EquationInk<'_>,
    max_bytes: usize,
) -> Result<()> {
    ink.paths(cache, |color, contours| {
        path(out, Path::Contours(contours), Brush::Fill(color, Winding::NonZero))?;
        if out.len() > max_bytes {
            return Err(Error::Limit("publication bytes"));
        }
        Ok(())
    })
}

fn path(s: &mut String, path: Path<'_>, brush: Brush) -> fmt::Result {
    match path {
        Path::Rect(r) => write!(s, "<rect {}", BoxAttrs(r))?,
        Path::Rule(p, q) => write!(s, r#"<path d="M{}L{}""#, XY(p), XY(q))?,
        Path::Contours(c) => {
            s.push_str("<path d=\"");
            contours(s, c)?;
            s.push('"');
        }
    }
    match brush {
        Brush::Fill(c, winding) => {
            paint(s, "fill", c)?;
            if winding == Winding::EvenOdd {
                s.push_str(" fill-rule=\"evenodd\"");
            }
        }
        Brush::Stroke(c, width) | Brush::RoundStroke(c, width) => {
            paint(s, "stroke", c)?;
            if matches!(brush, Brush::RoundStroke(..)) {
                s.push_str(r#" stroke-linecap="round" stroke-linejoin="round""#);
            }
            write!(s, r#" fill="none" stroke-width="{}""#, N(width))?;
        }
    }
    s.push_str("/>");
    Ok(())
}

// A document can reuse the first definition of a glyph across inline SVG pages.
// Standalone SVG documents (including individual EPUB assets) get a fresh map.
#[derive(Default)]
pub(super) struct Definitions {
    glyphs: BTreeMap<(FontId, u16), Option<(usize, usize)>>,
    /// Outlines that several drawings write again, each one as text.
    outlines: BTreeMap<(FontId, u16), String>,
    gallery: Option<Gallery>,
    /// The drawing of the next page, when it goes inside the page.
    pub drawn: Option<String>,
    /// The pictures of the next page that its text has as elements.
    pub plates: plates::Plates,
    /// Names for the files of the pictures.
    pub files: super::files::FileNames,
    /// The faces of the pages, and what this one leaves to its text.
    #[cfg(feature = "pdf")]
    pub left: Option<(Arc<Live>, Left)>,
}
impl Definitions {
    /// For pages that show their pictures from the files of a folder.
    pub fn sharing(base: &'static str, lighter: Option<Arc<Lighter>>) -> Self {
        Self { gallery: Some(Gallery { base, lighter, ..Gallery::default() }), ..Self::default() }
    }
    /// Ends the drawing of a page that is a file of its own, and gives the
    /// pictures that it shows.
    pub fn close_page(&mut self) -> Vec<(String, Asset)> {
        self.glyphs.clear();
        self.gallery.as_mut().map(|g| std::mem::take(&mut g.shown)).unwrap_or_default()
    }
}

#[cfg(feature = "pdf")]
impl Definitions {
    /// Whether the drawing left this run to the text of the page.
    pub fn is_left(&self, run: &GlyphRun, origin: Point) -> bool {
        self.left.as_ref().is_some_and(|(_, left)| left.has(run, origin))
    }
    /// Writes a run that the drawing left out.
    pub fn set(&mut self, out: &mut String, run: &GlyphRun, origin: Point, corner: Point, scale: f64) -> fmt::Result {
        let Some((live, left)) = &mut self.left else { return Ok(()) };
        left.take(run, origin).map_or(Ok(()), |shown| live.write(out, &shown, corner, scale))
    }
    /// Writes what no text of the page has said: heads, folios, readings.
    pub fn rest(&mut self, out: &mut String, scale: f64) -> fmt::Result {
        self.left.as_mut().map_or(Ok(()), |(live, left)| live.rest(out, left, scale))
    }
}
#[cfg(not(feature = "pdf"))]
impl Definitions {
    pub fn is_left(&self, _: &GlyphRun, _: Point) -> bool {
        false
    }
    pub fn set(&mut self, _: &mut String, _: &GlyphRun, _: Point, _: Point, _: f64) -> fmt::Result {
        Ok(())
    }
    pub fn rest(&mut self, _: &mut String, _: f64) -> fmt::Result {
        Ok(())
    }
}

/// Names for the pictures of several drawings. A name comes from the
/// content, so it does not depend on the order of the pages.
#[derive(Default)]
struct Gallery {
    /// Address of the folder from the pages.
    base: &'static str,
    /// Pictures on this page.
    shown: Vec<(String, Asset)>,
    /// Names by the place of the file in memory, which stays there.
    known: BTreeMap<(usize, usize), (String, Asset)>,
    /// Writes the pictures again, and keeps their originals.
    lighter: Option<Arc<Lighter>>,
}
impl Gallery {
    fn address(&mut self, asset: Asset) -> Result<String> {
        let key = (asset.bytes.as_ptr() as usize, asset.bytes.len());
        let (name, asset) = match self.known.entry(key) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(place) => {
                // A package names every file that it takes from elsewhere.
                asset.check_local()?;
                let asset = self.lighter.as_ref().and_then(|l| l.picture(&asset)).unwrap_or(asset);
                let sum = postext_compress::crc32(&asset.bytes);
                let name = format!("plate-{sum:08x}-{}.{}", asset.bytes.len(), super::reader::suffix(asset.mime)?);
                place.insert((name, asset))
            }
        };
        if !self.shown.iter().any(|(shown, _)| shown == name) {
            self.shown.push((name.clone(), asset.clone()));
        }
        Ok(format!("{}{name}", self.base))
    }
}

/// Adds the pictures of a page to those of the book, each one once.
pub(super) fn gather(all: &mut BTreeMap<String, Asset>, page: Vec<(String, Asset)>) -> Result<()> {
    for (name, asset) in page {
        match all.get(&name) {
            Some(known) if known.bytes != asset.bytes => {
                return Err(Error::Export(format!("two pictures have the name {name}")));
            }
            Some(_) => (),
            None => _ = all.insert(name, asset),
        }
    }
    Ok(())
}

struct Writer<'a> {
    view: &'a Snapshot,
    cache: GlyphCache,
    paths: &'a mut Definitions,
    clips: usize,
    depth: usize,
    link_depth: Option<usize>,
    standalone: bool,
    // A page below, seen through the holes of this one.
    copy: bool,
    medium: Option<Medium>,
    page: usize,
    defs: String,
    body: String,
    max_bytes: usize,
    #[cfg(feature = "pdf")]
    frames: leave::Frames,
}
/// Define a gradient and return the ink that refers to it.
fn gradient(defs: &mut String, count: &mut usize, page: usize, g: &Gradient) -> Result<String> {
    let id = *count;
    *count += 1;
    let kind = match g.line {
        GradientLine::Linear(a, b) => {
            write!(
                defs,
                r#"<linearGradient id="p{page}c{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">"#,
                N(a.x),
                N(a.y),
                N(b.x),
                N(b.y)
            )?;
            "linear"
        }
        GradientLine::Radial { center, focal, radius } => {
            write!(
                defs,
                r#"<radialGradient id="p{page}c{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" fx="{}" fy="{}" r="{}">"#,
                N(center.x),
                N(center.y),
                N(focal.x),
                N(focal.y),
                N(radius)
            )?;
            "radial"
        }
    };
    for stop in g.stops.iter() {
        write!(defs, r#"<stop offset="{}""#, N(stop.offset))?;
        let c = stop.color;
        write!(defs, r##" stop-color="#{:02x}{:02x}{:02x}""##, c.r, c.g, c.b)?;
        if c.a != 255 {
            write!(defs, r#" stop-opacity="{}""#, N(f64::from(c.a) / 255.))?;
        }
        defs.push_str("/>");
    }
    write!(defs, "</{kind}Gradient>")?;
    Ok(format!("url(#p{page}c{id})"))
}

/// Where a linked element of the sheet leads. A standalone sheet cannot
/// address another page.
fn address<'a>(view: &Snapshot, page: usize, href: &'a str, area: Rect) -> Option<std::borrow::Cow<'a, str>> {
    if area.width <= 0. || area.height <= 0. {
        return None;
    }
    if super::book::external(href) {
        return Some(href.into());
    }
    let at = href.starts_with('#').then(|| view.reference_location(href)).flatten()?;
    (at.page == page).then(|| format!("#pt-fragment-{}", at.fragment).into())
}

/// What a linked element of the furniture says, or else its address.
pub(super) fn label(view: &Snapshot, page: usize, el: &crate::vdt::RunningElement) -> String {
    let inks = view.page(page).map_or(&[][..], |p| &p.decorations[el.decorations.clone()]);
    let words = inks.iter().filter_map(|d| match d {
        crate::vdt::Decoration::Text(line) => Some(line.line.accessible_text().to_string()),
        crate::vdt::Decoration::Image(img) => Some(img.alternative(view.document()).to_owned()),
        crate::vdt::Decoration::Fill(..) | crate::vdt::Decoration::Drawing(_) => None,
    });
    let label = words.collect::<Vec<_>>().join(" ");
    if label.trim().is_empty() { el.href.as_deref().unwrap_or_default().into() } else { label }
}

impl Writer<'_> {
    fn group(&mut self, group: Group<'_>) -> Result<()> {
        let s = &mut self.body;
        self.depth += 1;
        if self.standalone && self.link_depth.is_none() {
            match group.owner {
                Owner::Video(img) => {
                    if let Some(url) = img.video_link() {
                        let alt = img.alternative(self.view.document());
                        let name = if alt.trim().is_empty() { url } else { alt };
                        write!(s, r#"<a xlink:href="{}" aria-label="{}">"#, Xml(url), Xml(name))?;
                        self.link_depth = Some(self.depth);
                    }
                }
                Owner::HeadingElement(el, _) => {
                    let href = el.href.as_deref();
                    if let Some(href) = href.and_then(|h| address(self.view, self.page, h, el.bounds)) {
                        write!(s, r#"<a xlink:href="{}""#, Xml(&href))?;
                        if !matches!(&el.content, crate::vdt::HeadingContent::Text { .. })
                            && !matches!(&el.content, crate::vdt::HeadingContent::Image(img) if !img.decorative)
                        {
                            write!(s, r#" aria-label="{}""#, Xml(&href))?;
                        }
                        write!(s, r#"><rect {} fill="transparent" aria-hidden="true"/>"#, BoxAttrs(el.bounds))?;
                        self.link_depth = Some(self.depth);
                    }
                }
                Owner::SectionElement(el, i) => {
                    let href = el.href.as_deref();
                    if let Some(href) = href.and_then(|h| address(self.view, self.page, h, el.bounds)) {
                        write!(s, r#"<a xlink:href="{}""#, Xml(&href))?;
                        if i > el.decorations.start {
                            // A further line of the same link.
                            s.push_str(r#" tabindex="-1" aria-hidden="true">"#);
                        } else {
                            if el.content.is_none() {
                                write!(s, r#" aria-label="{}""#, Xml(&label(self.view, self.page, el)))?;
                            }
                            write!(s, r#"><rect {} fill="transparent" aria-hidden="true"/>"#, BoxAttrs(el.bounds))?;
                        }
                        self.link_depth = Some(self.depth);
                    }
                }
                _ => {}
            }
        }
        s.push_str("<g");
        match group.owner {
            Owner::Balloon(paint) => {
                let placed = paint.placed();
                write!(s, r#" role="img" aria-label="{}""#, Xml(&placed.balloon.plain_text()))?;
            }
            Owner::Video(img) if !img.decorative && self.link_depth.is_none() => {
                write!(s, r#" role="img" aria-label="{}""#, Xml(img.alternative(self.view.document())))?;
            }
            Owner::PictureLabel(_, label) if !self.copy => {
                write!(s, r#" role="img" aria-label="{}""#, Xml(&label.reading()))?;
            }
            Owner::Printed(text, _) => write!(s, r#" role="img" aria-label="{}""#, Xml(text))?,
            Owner::Video(_) => s.push_str(" aria-hidden=\"true\""),
            Owner::Decoration | Owner::Registration => s.push_str(" aria-hidden=\"true\""),
            Owner::SectionElement(el, i) => {
                use crate::vdt::SectionContent;
                // All lines of a wrapped paragraph share a single accessible name.
                match (i == el.decorations.start, el.content.as_deref()) {
                    (true, Some(SectionContent::Heading(level, text))) => {
                        write!(s, r#" role="heading" aria-level="{level}" aria-label="{}""#, Xml(&text.value))?
                    }
                    (true, Some(SectionContent::Paragraph(text))) => {
                        write!(s, r#" role="img" aria-label="{}""#, Xml(&text.value))?
                    }
                    (true, Some(SectionContent::Figure(_))) => {} // Image carries its own alt text.
                    _ => s.push_str(" aria-hidden=\"true\""),
                }
            }
            Owner::Fragment(..) if self.copy => {}
            Owner::Fragment(id, loc) => {
                if self.standalone && self.view.page(self.page).is_some_and(|p| !p.heading_bands.is_empty()) {
                    write!(s, r#" id="pt-fragment-{}""#, loc.fragment)?;
                }
                write!(
                    s,
                    r#" data-chapter="{}" data-block="{}" data-fragment="{}""#,
                    id.chapter, id.index, loc.fragment
                )?;
                if let Some(fragment) = self.view.fragment(loc) {
                    write!(s, r#" xml:lang="{}""#, Xml(&fragment.language))?;
                }
            }
            Owner::Line(Some(_), l) if l.line.display_equation().is_none() => {
                write!(s, r#" role="img" aria-label="{}""#, Xml(&l.line.accessible_text()))?
            }
            Owner::Reading(i, reading, part) => write!(
                s,
                r#" data-reading="{i}" data-base="{} {}" data-rt="{}" lang="{}" aria-hidden="true""#,
                reading.base.start,
                reading.base.end,
                Xml(&part.line.text),
                Xml(&reading.language)
            )?,
            _ => (),
        }
        if group.transform != Transform::IDENTITY {
            write!(s, r#" transform="{}""#, Matrix(group.transform))?;
        }
        if let Some((clip, rule)) = group.contour_clip() {
            let id = self.clips;
            self.clips += 1;
            let rule = if rule == Winding::EvenOdd { r#" clip-rule="evenodd""# } else { "" };
            write!(self.defs, r#"<clipPath id="p{}c{id}"><path{rule} d=""#, self.page)?;
            contours(&mut self.defs, clip)?;
            self.defs.push_str("\"/></clipPath>");
            write!(s, r#" clip-path="url(#p{}c{id})""#, self.page)?;
        }
        if let Some(clip) = group.clip {
            let id = self.clips;
            self.clips += 1;
            write!(self.defs, r#"<clipPath id="p{}c{id}"><rect {}/></clipPath>"#, self.page, BoxAttrs(clip))?;
            write!(s, r#" clip-path="url(#p{}c{id})""#, self.page)?;
        }
        if let Some(mask) = group.mask() {
            // White is the part to keep, as opaque as the gradient is.
            let white = |s: &GradientStop| GradientStop { color: Color { a: s.color.a, ..Color::WHITE }, ..*s };
            let mask = Gradient { line: mask.line, stops: mask.stops.iter().map(white).collect() };
            let ink = gradient(&mut self.defs, &mut self.clips, self.page, &mask)?;
            let id = self.clips;
            self.clips += 1;
            let area = self.view.page(self.page).map_or(Rect::default(), |p| p.bounds);
            write!(
                self.defs,
                r#"<mask id="p{0}c{id}" maskUnits="userSpaceOnUse" {1}><rect {1} fill="{ink}"/></mask>"#,
                self.page,
                BoxAttrs(area)
            )?;
            write!(s, r#" mask="url(#p{}c{id})""#, self.page)?;
        }
        if group.opacity < 1.0 {
            write!(s, r#" opacity="{}""#, N(group.opacity))?;
        }
        let mode = group.blend.css().ok_or_else(|| Error::Unsupported("SVG destination-in group".into()))?;
        if group.blend != Blend::Normal {
            write!(s, r#" style="isolation:isolate;mix-blend-mode:{mode}""#)?;
        }
        s.push('>');
        Ok(())
    }

    fn shape(&mut self, shape: &crate::paint::Shape) -> Result<()> {
        use crate::paint::{Cap, Ink, Join};
        self.body.push_str("<path d=\"");
        contours(&mut self.body, &shape.path)?;
        self.body.push('"');
        match shape.fill.as_ref().filter(|ink| !ink.is_clear()) {
            Some(Ink::Solid(color)) => paint(&mut self.body, "fill", *color)?,
            Some(Ink::Gradient(g)) => {
                let ink = gradient(&mut self.defs, &mut self.clips, self.page, g)?;
                write!(self.body, r#" fill="{ink}""#)?;
            }
            None => self.body.push_str(r#" fill="none""#),
        }
        if shape.winding == Winding::EvenOdd {
            self.body.push_str(r#" fill-rule="evenodd""#);
        }
        if let Some(pen) = shape.line() {
            paint(&mut self.body, "stroke", pen.color)?;
            write!(self.body, r#" stroke-width="{}""#, N(pen.width))?;
            self.body.push_str(match pen.cap {
                Cap::Butt => "",
                Cap::Round => r#" stroke-linecap="round""#,
                Cap::Square => r#" stroke-linecap="square""#,
            });
            self.body.push_str(match pen.join {
                Join::Miter => "",
                Join::Round => r#" stroke-linejoin="round""#,
                Join::Bevel => r#" stroke-linejoin="bevel""#,
            });
            for (i, len) in pen.dash.iter().enumerate() {
                write!(self.body, "{}{}", if i == 0 { " stroke-dasharray=\"" } else { " " }, N(*len))?;
            }
            if !pen.dash.is_empty() {
                self.body.push('"');
            }
        }
        self.body.push_str("/>");
        Ok(())
    }

    fn letters(&mut self, letters: Letters<'_>, halo: Option<(Color, f64)>) -> Result<()> {
        if !letters.face.embedding().outlines {
            return Err(Error::Export(format!(
                "outline embedding restricted for {}",
                letters.face.descriptor().family
            )));
        }
        let font = letters.run.font;
        // Straight runs share a linear part. A path also needs the relative
        // turn of each cluster in the first glyph's design coordinates.
        let Some(first) = letters.glyphs.first().filter(|_| letters.ink != LetterInk::Hidden) else { return Ok(()) };
        let origin = letters.placement(first);
        let back = origin.inverse().unwrap_or(Transform::IDENTITY);
        let opening = self.body.len();
        let mut any = false;
        write!(self.body, r#"<g transform="{}""#, Matrix(origin))?;
        if let Some((ink, width)) = halo {
            let width = letters.outline_width(width);
            paint(&mut self.body, "fill", ink)?;
            paint(&mut self.body, "stroke", ink)?;
            write!(self.body, r#" aria-hidden="true" stroke-linejoin="round" stroke-width="{}""#, N(width))?;
        } else if let LetterInk::Outline { color, width, hollow } = letters.ink {
            let width = letters.outline_width(width);
            if hollow {
                self.body.push_str(r#" fill="none""#);
            } else {
                paint(&mut self.body, "fill", letters.color)?;
            }
            paint(&mut self.body, "stroke", color)?;
            write!(self.body, r#" stroke-miterlimit="10" stroke-width="{}""#, N(width))?;
        } else {
            paint(&mut self.body, "fill", letters.color)?;
        }
        self.body.push('>');
        for glyph in letters.glyphs {
            let key = (font, glyph.id);
            let id = if let Some(&known) = self.paths.glyphs.get(&key) {
                known
            } else {
                let paths = &mut *self.paths;
                let outline = match paths.outlines.entry(key) {
                    Entry::Occupied(known) => known.into_mut(),
                    Entry::Vacant(place) => place.insert(letter::outline(&self.cache.outline(font, glyph.id)?)),
                };
                let id = (!outline.is_empty()).then_some((self.page, paths.glyphs.len()));
                if let Some((page, i)) = id {
                    write!(self.defs, r#"<path id="p{page}g{i}" d="{outline}"/>"#)?;
                }
                self.paths.glyphs.insert(key, id);
                id
            };
            if let Some((page, id)) = id {
                any = true;
                write!(self.body, r##"<use xlink:href="#p{page}g{id}""##)?;
                if letters.run.is_on_path() {
                    let local = letters.placement(glyph).then(back);
                    write!(self.body, r#" transform="{}"/>"#, Matrix(local))?;
                    continue;
                }
                let at = back.apply(letters.placement(glyph).apply(Point::default()));
                for (name, v) in [("x", at.x), ("y", at.y)] {
                    let v = (v * 1e3).round() / 1e3;
                    if v != 0. {
                        write!(self.body, r#" {name}="{}""#, N(v))?;
                    }
                }
                self.body.push_str("/>");
            }
        }
        if !any {
            // Spaces.
            self.body.truncate(opening);
            return Ok(());
        }
        self.body.push_str("</g>");
        Ok(())
    }

    fn image(&mut self, rect: Rect, asset: Asset, alt: &str, decorative: bool) -> Result<()> {
        let s = &mut self.body;
        let carried = self.paths.gallery.is_none();
        let length = if carried { asset.bytes.len().div_ceil(3).saturating_mul(4) } else { 0 };
        if length > self.max_bytes.saturating_sub(s.len()) {
            return Err(Error::Limit("publication bytes"));
        }
        write!(s, r#"<image {} preserveAspectRatio="none""#, BoxAttrs(rect))?;
        if decorative {
            s.push_str(" aria-hidden=\"true\"");
        } else {
            write!(s, r#" role="img" aria-label="{}""#, Xml(alt))?;
        }
        s.push_str(" xlink:href=\"");
        match &mut self.paths.gallery {
            Some(gallery) => write!(s, "{}", Xml(&gallery.address(asset)?))?,
            None => asset.append_url(s),
        }
        s.push_str("\"/>");
        Ok(())
    }
    fn visit(&mut self, op: Command<'_>) -> Result<()> {
        #[cfg(feature = "pdf")]
        if self.leaves(&op) {
            return Ok(());
        }
        match op {
            Command::Push(g) => {
                #[cfg(feature = "pdf")]
                let start = self.body.len();
                self.group(g)?;
                #[cfg(feature = "pdf")]
                self.opened(start);
            }
            Command::Pop => {
                #[cfg(feature = "pdf")]
                let vacant = self.vacant();
                #[cfg(not(feature = "pdf"))]
                let vacant = false;
                if !vacant {
                    self.body.push_str("</g>");
                }
                if self.link_depth == Some(self.depth) {
                    self.body.push_str("</a>");
                    self.link_depth = None;
                }
                self.depth -= 1;
            }
            Command::Path(contour, brush) => path(&mut self.body, contour, brush)?,
            Command::Qr(_) => op.expand_qr(|part| self.visit(part))?,
            Command::Glyphs(letters) => self.letters(letters, None)?,
            Command::Halo(letters, ink, width) => self.letters(letters, Some((ink, width)))?,
            Command::Shape(shape) => self.shape(shape)?,
            Command::Dashed(d) => {
                self.body.push_str("<path d=\"");
                contours(&mut self.body, d.path)?;
                self.body.push('"');
                paint(&mut self.body, "stroke", d.color)?;
                write!(
                    self.body,
                    r#" fill="none" stroke-width="{}" stroke-linejoin="round" stroke-dasharray=""#,
                    N(d.width)
                )?;
                for (i, len) in d.lengths().enumerate() {
                    if i > 0 {
                        self.body.push(' ');
                    }
                    write!(self.body, "{}", N(len))?;
                }
                self.body.push_str("\"/>");
            }
            Command::Equation(ink) => {
                ink.check_embedding()?;
                write!(
                    self.body,
                    r#"<g role="math" aria-label="{}" transform="{}">"#,
                    Xml(ink.equation.formula.tex()),
                    Matrix(ink.transform)
                )?;
                equation_paths(&mut self.body, &mut self.cache, ink, self.max_bytes)?;
                self.body.push_str("</g>");
            }
            // The page has it over its drawing, with its steps or as it is.
            Command::Image(i) if !self.copy && (self.stepped(i) || self.plated(i)) => {}
            Command::Image(i) => {
                let doc = self.view.document();
                let asset = Asset::read(doc, i, self.view.styles().figure_ink())?.lettered(self.view);
                if self.medium == Some(Medium::Html) {
                    self.paths.files.add(&asset, i.artwork_file(doc).ok());
                }
                self.image(i.destination(), asset, i.alternative(doc), i.decorative || i.video.is_some())?
            }
            Command::Vector(r, svg, alt) => self.image(r, Asset::svg(svg).lettered(self.view), alt, false)?,
        }
        if self.body.len().saturating_add(self.defs.len()) > self.max_bytes {
            return Err(Error::Limit("publication bytes"));
        }
        Ok(())
    }
}

impl Writer<'_> {
    /// Whether the text over this page has the picture as an element.
    fn plated(&self, image: &crate::vdt::Image) -> bool {
        self.paths.plates.contains_key(&plates::address(image))
    }
    /// Whether the text over this page sets the picture step by step.
    fn stepped(&self, image: &crate::vdt::Image) -> bool {
        use crate::vdt::Object::Image;
        let same = |f: &crate::Fragment| matches!(f.object.as_deref(), Some(Image(i)) if std::ptr::eq(i, image));
        let own = |p: &crate::Page| p.fragments.iter().any(same);
        super::reader::stepped(image, self.medium) && self.view.page(self.page).is_some_and(own)
    }
    /// Keep what is inside all of the shapes, or outside of them. Returns
    /// how many groups to close.
    fn holes(&mut self, holes: &[DieHole], outside: Option<Rect>) -> Result<usize> {
        // Holes on top of each other would cancel out in one path.
        let mut layers: Vec<Vec<&DieHole>> = vec![];
        for hole in holes {
            let apart = |set: &&mut Vec<&DieHole>| {
                outside.is_none() || set.iter().all(|h| h.bounds.intersection(hole.bounds).is_none())
            };
            match layers.iter_mut().find(apart) {
                Some(set) => set.push(hole),
                None => layers.push(vec![hole]),
            }
        }
        for set in &layers {
            let id = self.clips;
            self.clips += 1;
            write!(self.defs, r#"<clipPath id="p{}c{id}">"#, self.page)?;
            if let Some(sheet) = outside {
                self.defs.push_str("<path clip-rule=\"evenodd\" d=\"");
                contours(&mut self.defs, &crate::paint::outline::rectangle(sheet))?;
                for hole in set {
                    contours(&mut self.defs, &hole.path)?;
                }
                self.defs.push_str("\"/>");
            } else {
                for hole in set {
                    self.defs.push_str("<path d=\"");
                    contours(&mut self.defs, &hole.path)?;
                    self.defs.push_str("\"/>");
                }
            }
            self.defs.push_str("</clipPath>");
            write!(self.body, r#"<g clip-path="url(#p{}c{id})">"#, self.page)?;
        }
        Ok(layers.len())
    }
    fn close(&mut self, groups: usize) {
        for _ in 0..groups {
            self.body.push_str("</g>")
        }
    }
    /// A page as the die leaves it.
    fn sheet(&mut self, n: usize, area: Rect, paper: Color, medium: Option<Medium>, job: &mut Job<'_>) -> Result<()> {
        let view = self.view;
        let page = view.page(n).ok_or(Error::InvalidPosition)?;
        let mut groups = self.holes(holes::of(view, n), Some(page.bounds))?;
        #[cfg(feature = "pdf")]
        self.frames.start(!self.copy && groups == 0 && holes::outline(view, n).is_none());
        if let Some(outline) = holes::outline(view, n) {
            let id = self.clips;
            self.clips += 1;
            // The bleed around the trimmed page stays, for the printer.
            write!(self.defs, r#"<clipPath id="p{}c{id}"><path clip-rule="evenodd" d=""#, self.page)?;
            contours(&mut self.defs, &crate::paint::outline::rectangle(page.bounds))?;
            contours(&mut self.defs, &crate::paint::outline::rectangle(page.trim))?;
            contours(&mut self.defs, outline)?;
            self.defs.push_str("\"/></clipPath>");
            write!(self.body, r#"<g clip-path="url(#p{}c{id})">"#, self.page)?;
            groups += 1;
        }
        if paper.a != 0 {
            path(&mut self.body, Path::Rect(area), Brush::Fill(paper, Winding::NonZero))?;
        }
        view.paint_for(medium.unwrap_or(Medium::Screen), n, Some(area), |op| {
            job.cancel.check()?;
            self.visit(op)
        })?;
        self.close(groups);
        Ok(())
    }
    /// The pages that show in the holes, from the last one up.
    fn below(&mut self, area: Rect, paper: Color, medium: Option<Medium>, job: &mut Job<'_>) -> Result<()> {
        let layers = holes::below(self.view, self.page);
        if layers.is_empty() {
            return Ok(());
        }
        self.body.push_str("<g aria-hidden=\"true\">");
        for layer in layers.iter().rev() {
            let mut groups = 0;
            for holes in &layer.above {
                groups += self.holes(holes, None)?;
            }
            match layer.page {
                Some(n) => self.sheet(n, area, paper, medium, job)?,
                None => path(&mut self.body, Path::Rect(area), Brush::Fill(holes::BOARD, Winding::NonZero))?,
            }
            for hole in layer.above.last().into_iter().flatten() {
                let own = self.holes(std::slice::from_ref(hole), None)?;
                for (color, width) in holes::EDGE {
                    path(&mut self.body, Path::Contours(&hole.path), Brush::Stroke(color, width))?;
                }
                self.close(own);
            }
            self.close(groups);
        }
        self.body.push_str("</g>");
        Ok(())
    }
}

pub(super) fn page(view: &Snapshot, options: &ExportOptions, job: &mut Job<'_>) -> Result<String> {
    page_shared(view, options, job, &mut Definitions::default(), None)
}
pub(super) fn page_shared(
    view: &Snapshot,
    options: &ExportOptions,
    job: &mut Job<'_>,
    paths: &mut Definitions,
    medium: Option<Medium>,
) -> Result<String> {
    let area = options.area(view)?;
    let mut w = Writer {
        view,
        cache: GlyphCache::new(view.fonts(), 0),
        page: options.page,
        clips: 0,
        depth: 0,
        link_depth: None,
        standalone: medium.is_none(),
        copy: false,
        medium,
        paths,
        defs: String::new(),
        body: String::new(),
        max_bytes: options.max_bytes,
        #[cfg(feature = "pdf")]
        frames: Default::default(),
    };
    let doc = view.document();
    let (width, height) = (N(area.width), N(area.height));
    write!(
        w.defs,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" role="group" xml:lang="{}" width="{width}" height="{height}" viewBox="{} {} {width} {height}"><title>{} · {}</title><defs>"#,
        Xml(doc.locale()),
        N(area.x),
        N(area.y),
        Xml(doc.name()),
        Xml(&view.page(options.page).ok_or(Error::InvalidPosition)?.label)
    )?;
    w.sheet(options.page, area, options.paper, medium, job)?;
    if options.beneath {
        w.standalone = false;
        w.copy = true;
        w.below(area, options.paper, medium, job)?;
    }
    w.defs.push_str("</defs>");
    w.defs.push_str(&w.body);
    w.defs.push_str("</svg>");
    Ok(w.defs)
}
