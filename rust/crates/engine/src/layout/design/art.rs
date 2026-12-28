//! Measure and position each primitive with the same code in both passes.
//! Projection to a physical page happens only after the reserved area is known.
use super::{
    Label,
    geometry::{Frames, Order, Placement},
    shapes::is_gradient,
};
use crate::{
    Color, Composer, ParagraphStyle, PlacedLine, Rect, Result, Transform, WritingMode,
    layout::{design, furniture::artwork, looks::Look},
    style::dim,
    vdt::{HeadingContent, HeadingElement, HeadingText},
};
use serde_json::Value;
use std::ops::Range;
use std::sync::Arc;

/// What the placeholders of a design stand for.
pub(in crate::layout) trait Source {
    /// The text of a template and the place it was written, when it has one.
    fn label(&self, template: &str, default: bool, rich: bool) -> (Label, Option<Range<usize>>);
    /// The colour that an entry of the palette has here, if it differs.
    fn palette(&self, _: &Value) -> Option<Arc<str>> {
        None
    }
    fn origin(&self, _: &str, _marked: bool) -> HeadingText {
        HeadingText::Generated
    }
}

/// The look of a title without a design, which a null element stands for.
#[derive(Clone, Copy)]
pub(in crate::layout) struct Title<'a> {
    pub style: &'a ParagraphStyle,
    pub color: Option<&'a Arc<str>>,
}

pub(in crate::layout) struct Layout<'a> {
    pub defs: &'a [Value],
    pub title: Option<Title<'a>>,
    pub source: &'a dyn Source,
    pub doc: &'a crate::Document,
    pub styles: &'a crate::Styles,
    pub frames: Frames,
    pub projection: Option<Transform>,
    /// Set on the sheet, as a running head is: its lines are horizontal
    /// whatever the flow of the page, and a text too long for its room is
    /// cut unless its element says otherwise.
    pub sheet: bool,
    /// The built-in running heads can take the face of the titles or the
    /// body where their own lacks the letters.
    pub inherit: bool,
}
#[derive(Clone)]
pub(in crate::layout) struct Placed {
    pub bounds: Rect,
    /// Family a text asks for.
    pub family: Option<Arc<str>>,
    pub element: HeadingElement,
    pub lines: Vec<PlacedLine>,
    /// The letter standing beside the first lines of a text.
    pub initial: Option<Box<Placed>>,
}
/// From the frame of a text set down the page to the page itself.
const DOWN: Transform = Transform([0., 1., -1., 0., 0., 0.]);

pub(in crate::layout) fn ink(v: &Value) -> Option<Arc<str>> {
    v.as_str().or_else(|| v["hex"].as_str()).map(Arc::from)
}

impl Placed {
    /// Add the lines and elements in reading order: an initial comes
    /// before the text it opens.
    pub fn attach(mut self, lines: &mut Vec<PlacedLine>, elements: &mut Vec<HeadingElement>) {
        if let Some(initial) = self.initial.take() {
            initial.attach(lines, elements);
        }
        if let HeadingContent::Text { lines: range, .. } = &mut self.element.content {
            *range = lines.len()..lines.len() + self.lines.len();
            lines.extend(self.lines);
        }
        elements.push(self.element);
    }
}

impl Layout<'_> {
    pub fn draw(&self, order: &Order<'_>, worker: &mut Composer) -> Result<Vec<Option<Placed>>> {
        let defs = self.defs;
        let mut boxes = vec![None; defs.len()];
        let mut result: Vec<Option<Placed>> = (0..defs.len()).map(|_| None).collect();
        for &i in &order.steps {
            let e = &defs[i];
            let p = self.frames.placement(e, |to| order.relative(to, &boxes));
            if let Some(item) = self.element(e, p, worker)? {
                boxes[i] = Some(item.bounds);
                result[i] = Some(item);
            }
        }
        Ok(result)
    }

    /// The surface of a box on its place in the slot, and the colour that its
    /// settings give to the background.
    fn panel(&self, v: &Value, bounds: Rect, em: f64) -> (Arc<crate::vdt::BoxPaint>, Option<Arc<str>>) {
        let mut spec = std::borrow::Cow::Borrowed(v);
        let stops = crate::style::array(&v["backgroundColor"]["stops"]).len();
        let stops = (0..stops).map(|i| format!("/backgroundColor/stops/{i}/color"));
        let sides = ["top", "right", "bottom", "left"].map(|s| format!("/borderSides/{s}/color"));
        for at in ["/backgroundColor", "/borderColor"].map(String::from).into_iter().chain(sides).chain(stops) {
            if let Some(hex) = v.pointer(&at).and_then(|c| self.source.palette(c)) {
                *spec.to_mut().pointer_mut(&at).unwrap() = Value::from(hex.as_ref());
            }
        }
        let look = Look::element(&spec, |v, whole| dim(v, self.frames.dpi, em, whole));
        let panel = look.paint(bounds, None, self.projection.unwrap_or(Transform::IDENTITY));
        let fill = &spec["backgroundColor"];
        (Arc::new(panel), ink(if is_gradient(fill) { &fill["stops"][0]["color"] } else { fill }))
    }

    /// The words of a title run as those of its frame.
    fn writing(&self) -> WritingMode {
        if self.sheet {
            return WritingMode::Horizontal;
        }
        self.title.map_or(self.styles.page.writing, |t| t.style.writing)
    }

    fn vertical(&self) -> bool {
        self.writing().vertical()
    }

    pub fn element(&self, e: &Value, p: Placement, worker: &mut Composer) -> Result<Option<Placed>> {
        let styles = self.styles;
        let title = self.title.filter(|_| e.is_null());
        let default = title.is_some();
        let kind = if default { "text" } else { e["kind"].as_str().unwrap_or_default() };
        let id = if default { "defaultHeadingOpener" } else { e["id"].as_str().unwrap_or_default() };
        let mut lines = vec![];
        let mut source = None;
        let mut metadata = None;
        let mut initial = None;
        let mut family = None;
        let mut base = None;
        let mut color = self.source.palette(&e["color"]).or_else(|| ink(&e["color"]));
        let map = self.projection.unwrap_or(Transform::IDENTITY);
        let (bounds, content) = match kind {
            "box" => {
                let bounds = p.rect(p.width.unwrap_or(p.room), p.height.unwrap_or(p.depth));
                let (panel, fill) = self.panel(&e["style"], bounds, styles.body.text.size);
                color = fill;
                (bounds, HeadingContent::Box(panel))
            }
            "rule" => {
                let stroke = dim(&e["thickness"], self.frames.dpi, styles.body.text.size, self.frames.dpi / 144.);
                let bounds = if super::upright(e) {
                    p.rect(super::thickness(e, "width", p.width, stroke), p.height.unwrap_or(p.depth))
                } else {
                    p.rect(p.width.unwrap_or(p.room), super::thickness(e, "height", p.height, stroke))
                };
                (bounds, HeadingContent::Rule(color.as_deref().and_then(Color::from_hex).unwrap_or(Color::BLACK)))
            }
            "path" | "pathGroup" => {
                let bounds = p.rect(p.width.unwrap_or(p.room), p.height.unwrap_or(p.depth));
                // The colour that stands for the drawing in a report.
                color = if kind == "path" {
                    let fill = if is_gradient(&e["fill"]) { &e["fill"]["stops"][0]["color"] } else { &e["fill"] };
                    let used = if e["stroke"].is_null() { fill } else { &e["stroke"] };
                    self.source.palette(used).or_else(|| ink(used))
                } else {
                    None
                };
                (bounds, HeadingContent::Drawing(self.shapes(e, bounds)))
            }
            // Its shape goes to the leaf of the page.
            "cut" => (
                p.rect(p.width.unwrap_or(p.room), p.height.unwrap_or(p.depth)),
                HeadingContent::Drawing(Arc::default()),
            ),
            "image" => {
                let key = e["resourceId"].as_str().unwrap_or_default();
                let (name, _) = self.source.label(key, false, false);
                let upright = self.projection.filter(|_| self.vertical());
                let size = (p.width, p.height);
                let Some(mut image) =
                    artwork::image(e, &name.text, self.doc, styles, size, upright, |w, h| p.rect(w, h))
                else {
                    return Ok(None);
                };
                let bounds = image.bounds;
                image.bounds = map.bounds(bounds);
                (bounds, HeadingContent::Image(Arc::new(image)))
            }
            "text" => {
                let text = if default { "{titleText}" } else { e["content"].as_str().unwrap_or_default() };
                let (mut label, range) = self.source.label(text, default, default || e["inlineMarks"] == true);
                let marked = label.marked();
                let origin = self.source.origin(text, marked);
                source = range;
                metadata = match text.trim() {
                    "{title}" => Some("title"),
                    "{subtitle}" => Some("subtitle"),
                    "{author}" => Some("author"),
                    "{publishDate}" => Some("publishDate"),
                    _ => None,
                };
                let mut style = match title {
                    Some(title) => title.style.clone(),
                    None => design::face(styles, e)?,
                };
                if let Some(title) = title {
                    color = title.color.cloned();
                } else {
                    style.rtl = match e["direction"].as_str() {
                        Some("rtl") => true,
                        Some("ltr") => false,
                        // The first letter with a direction; else that of the
                        // document.
                        Some("auto") => crate::language::first_letter_rtl(&label.text).unwrap_or(style.rtl),
                        _ => style.rtl,
                    };
                }
                if let Some(c) = color.as_deref().and_then(Color::from_hex) {
                    style.text.color = c
                }
                if self.inherit {
                    crate::layout::furniture::inherit(worker, styles, &mut style.text, &label.text)?;
                }
                family = Some(style.text.family.clone());
                if style.uppercase {
                    label.capitals();
                }
                let leading =
                    if default { Some(style.text.leading / style.text.size) } else { design::leading(e, &style) };
                let down = e["writingMode"] == "vertical-rl" && !self.vertical();
                let writing = if down { WritingMode::VerticalRl } else { self.writing() };
                let p = if down { p.turned() } else { p };
                design::configure(&mut style, leading, writing, default || e["hyphenate"] == true);
                let width = if default { Some(p.room) } else { p.width };
                let box_style = &e["box"];
                let pad = |side: &str| dim(&box_style["padding"][side], self.frames.dpi, style.text.size, 0.).max(0.);
                let padding = crate::style::Insets {
                    top: pad("top"),
                    bottom: pad("bottom"),
                    left: pad("left"),
                    right: pad("right"),
                };
                let padding = if down {
                    let crate::style::Insets { top, right, bottom, left } = padding;
                    crate::style::Insets { top: right, right: bottom, bottom: left, left: top }
                } else {
                    padding
                };
                let area = design::TextBox { padding, tracking: style.text.tracking, align: p.align };
                let wrap = (width.unwrap_or(p.room) - padding.left - padding.right).max(0.01);
                let wrapped = match design::Wrapped::read(e, &style).filter(|_| !down) {
                    Some(w) => w.lines(&label, worker, &style, &styles.page, wrap)?,
                    None => None,
                };
                let (mut rows, cut, letter) = match wrapped {
                    Some((rows, letter)) => (rows, None, letter),
                    None => {
                        let overflow =
                            e["overflow"].as_str().unwrap_or(if self.sheet { "ellipsis-end" } else { "wrap" });
                        let (rows, cut) = design::lines(label, worker, &style, wrap, overflow)?;
                        (rows, cut, None)
                    }
                };
                if let ([row], true, None) = (&mut rows[..], e["repeat"].is_object(), &letter) {
                    let line = Arc::make_mut(&mut row.line);
                    design::repeat::repeat(line, &e["repeat"], self.frames.dpi, style.text.size, wrap);
                }
                if marked || letter.is_none() && rows.iter().all(|r| r.line.text.is_empty()) {
                    base = Some(Arc::new(style.text.clone()));
                }
                let pen = |ink: &Option<Arc<str>>| {
                    let ink = ink.as_deref().and_then(Color::from_hex).unwrap_or(style.text.color);
                    let mut pen = std::borrow::Cow::Borrowed(e);
                    if let Some(own) = self.source.palette(&e["stroke"]["color"]) {
                        pen.to_mut()["stroke"]["color"] = (*own).into();
                    }
                    let down = down || self.vertical();
                    crate::paragraph::pen::Penned::read(&pen, self.frames.dpi, style.text.size, ink, down)
                };
                if let Some(pen) = pen(&color) {
                    rows.iter_mut().for_each(|r| pen.set(&mut r.line));
                }
                let w = width.unwrap_or_else(|| {
                    rows.iter().map(|r| r.lead + area.width(&r.line)).fold(0., f64::max) + padding.left + padding.right
                });
                let depth = rows.len() as f64 * style.text.leading + padding.top + padding.bottom;
                let h = if default && self.projection.is_some() { p.depth } else { p.height.unwrap_or(depth) };
                let bounds = p.rect(w, h);
                let map = if down { DOWN.then(map) } else { map };
                if let Some(mut letter) = letter {
                    let depth = letter.row.line.height;
                    let leading = style.text.leading;
                    let head = area.top(e, bounds, rows.len() as f64 * leading) + letter.line as f64 * leading;
                    // In a vertical line the letters stand on its middle, and
                    // the feet of the initial are level with those beside it.
                    let rise = |line: Option<&crate::Line>| {
                        line.and_then(|l| l.runs.first()).map_or(0., |r| {
                            let face = worker.fonts().get(r.font);
                            r.size * face.map_or(crate::FontFace::DEFAULT_CENTRAL_BASELINE, |f| f.central_baseline())
                        })
                    };
                    let (foot, own) = if self.vertical() {
                        let beside = rise(rows.get(letter.line).map(|r| &*r.line));
                        (head + 0.5 * leading + beside, 0.5 * depth + rise(Some(&letter.row.line)))
                    } else {
                        (head + 0.8 * leading, 0.8 * depth)
                    };
                    let at = Rect::new(bounds.x + padding.left, foot - 0.8 * depth, letter.row.line.natural, depth);
                    let row = Rect { y: foot - own, ..at };
                    let ink = ink(&e["dropCap"]["color"]).or_else(|| color.clone());
                    if let Some(pen) = pen(&ink) {
                        pen.set(&mut letter.row.line);
                    }
                    let lines: Vec<_> =
                        design::position(vec![letter.row], &Value::Null, depth, row, map, false, Default::default())
                            .collect();
                    let element = HeadingElement {
                        id: format!("{id}-dropcap").into(),
                        source: None,
                        metadata: None,
                        href: None,
                        effect: self.effect(e, map.bounds(at), map.bounds(at)),
                        base: None,
                        ink,
                        bounds: map.bounds(at),
                        content: HeadingContent::Text {
                            origin: HeadingText::Initial,
                            lines: 0..lines.len(),
                            cut: None,
                            clip: false,
                            panel: None,
                        },
                    };
                    initial = Some(Box::new(Placed { bounds: at, family: None, element, lines, initial: None }));
                }
                if self.projection.is_some() {
                    lines.extend(design::position(
                        rows,
                        e,
                        style.text.leading,
                        bounds,
                        map,
                        styles.page.mirrored_flow && !self.sheet && !down,
                        area,
                    ));
                }
                let panel = (self.projection.is_some() && box_style.is_object())
                    .then(|| self.panel(box_style, bounds, style.text.size).0);
                let bounds = if down { DOWN.bounds(bounds) } else { bounds };
                let clip = e["overflow"] == "clip";
                (bounds, HeadingContent::Text { origin, lines: 0..lines.len(), cut, clip, panel })
            }
            _ => return Ok(None),
        };
        if !bounds.is_valid() {
            return Ok(None);
        }
        // An explicit override wins even when it expands to an empty
        // or forbidden URL. Never follow a different resource in its place.
        let href = match e["link"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            Some(template) => destination(&self.source.label(template, false, false).0.text),
            None => match &content {
                HeadingContent::Image(img) => {
                    self.doc.resource(&img.id).and_then(|r| r.metadata()["link"].as_str()).and_then(destination)
                }
                _ => None,
            },
        };
        let on_page = map.bounds(bounds);
        // The ink of a path can be smaller than its box, or cross it. That of
        // a rule is as thick as the rule says, from the start of its box.
        let inked = match &content {
            HeadingContent::Rule(_) => {
                let stroke = dim(&e["thickness"], self.frames.dpi, styles.body.text.size, self.frames.dpi / 144.);
                map.bounds(if super::upright(e) {
                    Rect { width: stroke, ..bounds }
                } else {
                    Rect { height: stroke, ..bounds }
                })
            }
            HeadingContent::Drawing(shapes) if kind == "path" && !shapes.is_empty() => crate::paint::area(shapes),
            _ => on_page,
        };
        let effect = self.effect(e, on_page, inked);
        let element =
            HeadingElement { id: id.into(), source, metadata, href, effect, base, ink: color, bounds: inked, content };
        Ok(Some(Placed { bounds, family, element, lines, initial }))
    }
}

/// Resolve the destination syntax accepted by designed elements. Relative
/// references remain inert until a consumer knows their base and policy.
pub(crate) fn destination(raw: &str) -> Option<Arc<str>> {
    let raw = raw.trim();
    let value = match raw.strip_prefix('<').and_then(|s| s.split_once('>')) {
        Some((url, _)) if !url.contains('<') => url.trim().replace(' ', "%20"),
        _ => raw.split_whitespace().next()?.to_owned(),
    };
    let mut url = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(char::is_ascii_punctuation) {
            url.push(chars.next()?);
        } else if c.is_control() || c.is_whitespace() || c == '\\' {
            return None;
        } else {
            url.push(c)
        }
    }
    if let Some((scheme, _)) = url.split_once(':')
        && !scheme.contains(['/', '#', '?'])
        && !["https", "http", "mailto", "tel", "ftp"].iter().any(|s| s.eq_ignore_ascii_case(scheme))
    {
        return None;
    }
    (!url.is_empty()).then(|| Arc::from(url))
}
