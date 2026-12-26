//! The icon a box keeps in a column of its own or on a corner, and the
//! marker that stands beside the box with its rule.
use super::{Plan, Value, dim};
use crate::{
    Color, Composer, ParagraphStyle, Rect, Result, WritingMode,
    layout::{furniture::artwork, headings::boxes::Band},
    vdt::{BoxPaint, CalloutArt, HeadingContent, HeadingElement, HeadingText, LineRole, PlacedLine, place_art},
};
use std::sync::Arc;

/// Whether an icon or a marker draws anything.
pub(crate) fn present(v: &Value) -> bool {
    let named = |key: &str| v[key].as_str().is_some_and(|s| !s.is_empty());
    match v["kind"].as_str() {
        Some("glyph") => named("glyph"),
        Some("resource") => named("resourceId"),
        Some("shape") => true,
        _ => false,
    }
}

#[derive(Clone)]
pub(super) struct Mark {
    element: Option<HeadingElement>,
    line: Option<PlacedLine>,
    /// Start and width of the drawing in its room.
    pub drawn: (f64, f64),
    /// Room across the text and along the page.
    width: f64,
    size: f64,
    centred: bool,
}

impl Mark {
    /// What it draws, where it goes and the lines of its text.
    pub fn draw(&self, at: Rect, out: &mut (Vec<HeadingElement>, Vec<PlacedLine>)) {
        place_art(self.element.as_slice(), self.line.as_slice(), at.origin(), out);
    }

    /// Distance from the top of its room to the baseline of its character.
    pub fn baseline(&self) -> Option<f64> {
        self.line.as_ref().map(|l| l.line.alphabetic_baseline())
    }

    pub fn is_empty(&self) -> bool {
        self.element.is_none()
    }

    pub fn new(
        plan: &Plan<'_>,
        worker: &mut Composer,
        v: &Value,
        id: &str,
        (width, size): (f64, f64),
        body: &ParagraphStyle,
    ) -> Result<Self> {
        let area = Rect::new(0., 0., size, size);
        let mode = plan.styles.page.writing;
        let hex = v["color"]["hex"].as_str();
        let ink = hex.and_then(Color::from_hex).unwrap_or(Color::BLACK);
        let mut mark =
            Self { element: None, line: None, drawn: (0., size), width, size, centred: v["align"] == "center" };
        let element = |bounds: Rect, content: HeadingContent| HeadingElement {
            id: id.into(),
            bounds,
            source: None,
            metadata: None,
            href: None,
            effect: None,
            base: None,
            ink: hex.map(Arc::from),
            content,
        };
        mark.element = match v["kind"].as_str() {
            Some("shape") => {
                let stroke = dim(&v["strokeWidth"], plan.styles.page.dpi, body.text.size, size / 8.).max(0.);
                let line = stroke.min(size / 2.);
                let dot = v["shape"] == "dot" || line >= size / 2.;
                let (fill, stroke, border) = if dot { (ink, Color::CLEAR, 0.) } else { (Color::CLEAR, ink, line) };
                let radius = size / 2.;
                let panel = BoxPaint::even(area, fill, (stroke, border), radius);
                Some(element(area, HeadingContent::Box(Arc::new(panel))))
            }
            Some("resource") => {
                let key = v["resourceId"].as_str().unwrap_or_default();
                let slot = (Some(width), Some(size));
                let at = |w, h| Rect::new(0., 0., w, h);
                // Beside vertical text the picture still stands upright.
                let page = &plan.styles.page;
                let upright = mode.vertical().then(|| page.flow_to_page(page.trim()));
                artwork::image(&Value::Null, key, plan.doc, plan.styles, slot, upright, at).map(|mut img| {
                    if width > size {
                        // A strip starts at the edge of its column.
                        img.bounds.x = 0.;
                        mark.width = img.bounds.width;
                    }
                    let b = img.bounds;
                    mark.drawn = (b.x, b.width);
                    img.tint = match &v["tint"] {
                        Value::Bool(true) => Some(ink),
                        tint => tint["hex"].as_str().and_then(Color::from_hex),
                    };
                    let (w, h) = if mode.vertical() { (size, width) } else { (width, size) };
                    img.bounds = mode.physical(Rect::new(0., 0., w, h), b.x, b.y, b.width, b.height);
                    img.decorative = true;
                    img.alt = Arc::default();
                    element(img.bounds, HeadingContent::Image(Arc::new(img)))
                })
            }
            _ => {
                let mut style = body.clone();
                if let Some(family) = v["fontFamily"].as_str() {
                    style.text.family = family.into();
                }
                style.text.size = size;
                style.text.leading = size;
                style.text.weight = v["fontWeight"].as_u64().unwrap_or(400).clamp(1, 1000) as u16;
                style.text.color = ink;
                (style.text.italic, style.text.tracking, style.text.word_spacing) = (false, 0., 0.);
                (style.first_indent, style.indent, style.hyphenate) = (0., 0., false);
                style.align = crate::Alignment::Left;
                style.runt.0 = 0.;
                let p = worker.plain(v["glyph"].as_str().unwrap_or_default(), &style, 1e6)?;
                p.lines.first().map(|line| {
                    let x = ((size - line.natural) / 2.).max(0.);
                    let bounds = mode.physical(area, x, 0., line.natural, line.height);
                    mark.drawn = (x, line.natural);
                    mark.line = Some(PlacedLine::new(bounds, line.clone(), LineRole::Generated));
                    let content = HeadingContent::Text {
                        origin: HeadingText::Generated,
                        lines: 0..1,
                        cut: None,
                        clip: false,
                        panel: None,
                    };
                    element(area, content)
                })
            }
        };
        Ok(mark)
    }
}

#[derive(Clone)]
enum Seat {
    /// In a column between the edge of the box and its text.
    Column,
    /// Centred on the stripe, given its width and whether it opens the line.
    Stripe(f64, bool),
    /// Half past the border, with the side named by the style.
    Corner(Arc<str>),
}

/// Everything drawn on a box besides its frame.
#[derive(Default, Clone)]
pub(super) struct Marks {
    icon: Option<(Mark, Seat)>,
    marker: Option<Mark>,
    /// Width, least length and colour of the rule after the marker.
    rule: Option<(f64, f64, Color)>,
    /// The band of the design and its distance from the top of the content.
    pub design: Option<(Band, f64)>,
    /// What the design prints of the text of the box, in place of it.
    pub printed: Arc<str>,
    /// Room the marker takes beside the box.
    pub beside: f64,
    /// Column of the icon inside the box.
    pub column: f64,
    /// Room that a title needs under a badge of the outer or inner corner.
    hung: f64,
    /// The flow starts at the right of the sheet.
    mirror: bool,
}

/// Lengths of the box in flow coordinates.
pub(super) struct Extent {
    pub top: f64,
    pub bottom: f64,
    /// Start of the text, past its padding.
    pub start: f64,
    /// Shift of the text under a taller icon.
    pub drop: f64,
}

impl Marks {
    pub fn read(
        plan: &Plan<'_>,
        worker: &mut Composer,
        cfg: &Value,
        body: &ParagraphStyle,
        stripe: Option<(f64, bool)>,
    ) -> Result<Option<Box<Self>>> {
        let (icon, marker) = (&cfg["icon"], &cfg["marker"]);
        if !present(icon) && !present(marker) && cfg["design"].is_null() {
            return Ok(None);
        }
        let px = |v: &Value| dim(v, plan.styles.page.dpi, body.text.size, 0.);
        let mut marks =
            Self { mirror: plan.styles.body.rtl && !plan.styles.page.writing.vertical(), ..Default::default() };
        if present(marker) {
            let size = px(&marker["size"]).max(0.);
            let rule = &marker["rule"];
            marks.rule = (rule["enabled"] == true).then(|| {
                let color = Color::read(&rule["color"], Color::BLACK);
                (px(&rule["width"]).max(0.), px(&rule["length"]).max(0.), color)
            });
            marks.beside = size + marks.rule.map_or(0., |r| r.0) + px(&marker["gap"]);
            marks.marker = Some(Mark::new(plan, worker, marker, "marker", (size, size), body)?);
        }
        if present(icon) {
            let size = px(&icon["size"]).max(0.);
            let width = if icon["width"].is_object() { px(&icon["width"]).max(size) } else { size };
            let seat = if icon["position"] == "corner" {
                Seat::Corner(icon["cornerSide"].as_str().unwrap_or("right").into())
            } else if let Some((width, start)) = stripe {
                Seat::Stripe(width, start)
            } else {
                marks.column = width + px(&cfg["titleStyle"]["gap"]);
                Seat::Column
            };
            marks.icon = Some((Mark::new(plan, worker, icon, "icon", (width, size), body)?, seat));
        }
        Ok(Some(Box::new(marks)))
    }

    pub fn mirror(&self) -> bool {
        self.mirror
    }

    /// The title starts past a badge that hangs on the corner over it. A
    /// badge on the outer or the inner corner hangs there on some pages only,
    /// which are not known before the box is placed.
    pub fn title_indent(&mut self, gap: f64, padding: f64) -> f64 {
        let Some((mark, Seat::Corner(side))) = &self.icon else { return 0. };
        let room = (mark.width / 2. + gap - padding).max(0.);
        match side.as_ref() {
            "left" | "start" => room,
            "outer" | "inner" if !self.mirror => {
                self.hung = room;
                0.
            }
            _ => 0.,
        }
    }

    /// Shift of the title on this page, under a badge that changes its corner.
    pub fn hung(&self, verso: bool) -> f64 {
        match &self.icon {
            Some((_, Seat::Corner(side))) if (side.as_ref() == "outer") == verso => self.hung,
            _ => 0.,
        }
    }

    /// An icon in the text holds the box open to its own height.
    pub fn content(&self, depth: f64) -> f64 {
        match &self.icon {
            Some((mark, Seat::Column | Seat::Stripe(..))) => depth.max(mark.size),
            _ => depth,
        }
    }

    /// Where the text goes when the icon is the taller of the two.
    pub fn sink(&self, depth: f64) -> f64 {
        match &self.icon {
            Some((mark, _)) if mark.centred => (self.content(depth) - depth) / 2.,
            _ => 0.,
        }
    }

    /// Depth of the box with its marker and rule.
    pub fn outer(&self, frame: f64) -> f64 {
        let rule = self.rule.map_or(0., |r| r.1);
        self.marker.as_ref().map_or(frame, |m| frame.max(m.size).max(rule))
    }

    /// The box without the marker beside it.
    pub fn backing(&self, mode: WritingMode, area: Rect, frame: f64) -> Rect {
        let Some(marker) = &self.marker else { return area };
        let spare = (self.outer(frame) - frame).max(0.);
        let y = if marker.centred { spare / 2. } else { 0. };
        let x = if self.mirror { 0. } else { self.beside };
        mode.physical(area, x, y, mode.measure(area) - self.beside, mode.depth(area) - spare)
    }

    /// Drawings of one piece of the box. The marker goes with every piece
    /// and the icon with the first.
    pub fn art(
        &self,
        mode: WritingMode,
        area: Rect,
        frame: Rect,
        text: &Extent,
        (first, verso): (bool, bool),
    ) -> Arc<CalloutArt> {
        let mut out = (Vec::new(), Vec::new());
        let on = |b: Rect, x: f64, y: f64, w: f64, h: f64| {
            let x = if self.mirror { mode.measure(b) - x - w } else { x };
            mode.physical(b, x, y, w, h)
        };
        if let Some(mark) = &self.marker {
            let total = mode.depth(area);
            let y = if mark.centred { (total - mark.size) / 2. } else { 0. };
            mark.draw(on(area, 0., y, mark.size, mark.size), &mut out);
            if let Some((width, length, color)) = self.rule {
                let length = length.max(mode.depth(frame));
                let y = if mark.centred { (total - length) / 2. } else { 0. };
                out.0.push(HeadingElement {
                    id: "marker-rule".into(),
                    bounds: on(area, mark.size, y, width, length),
                    source: None,
                    metadata: None,
                    href: None,
                    effect: None,
                    base: None,
                    ink: None,
                    content: HeadingContent::Rule(color),
                });
            }
        }
        if let Some((mark, seat)) = self.icon.as_ref().filter(|_| first) {
            let depth = mode.depth(frame) - text.top - text.bottom;
            let centre = if mark.centred { text.top + (depth - mark.size) / 2. } else { text.top };
            let width = mode.measure(frame);
            let (x, y) = match seat {
                Seat::Column => (text.start - self.column, centre),
                Seat::Stripe(stripe, start) => {
                    let inside = (stripe - mark.size) / 2.;
                    (if *start { inside } else { width - stripe + inside }, centre)
                }
                Seat::Corner(side) => {
                    let right = match side.as_ref() {
                        "outer" => !verso,
                        "inner" => verso,
                        side => matches!(side, "right" | "end"),
                    };
                    (if right { width } else { 0. } - mark.width / 2., 0.)
                }
            };
            mark.draw(on(frame, x, y, mark.width, mark.size), &mut out);
        }
        if let Some((band, y)) = self.design.as_ref().filter(|_| first) {
            // It was measured at the start of the flow.
            let at = on(frame, text.start, text.top + text.drop + y, band.width, band.depth);
            let by = at.origin() - band.area.origin();
            place_art(&band.elements, &band.lines, by, &mut out);
        }
        let printed = if first { self.printed.clone() } else { Arc::default() };
        Arc::new(CalloutArt { elements: out.0.into(), lines: out.1.into(), printed })
    }
}
