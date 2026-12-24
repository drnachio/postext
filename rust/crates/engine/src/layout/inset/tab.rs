//! Text tabs use the same style resolver and shaper as the story. Keep
//! the part outside the border separate from the depth inside it.
use super::{
    BlockId, Color, Composer, Diagnostic, Error, Line, LineRole, Look, PlacedLine, Plan, Rect, Result, Text, Transform,
    Value, WritingMode, boxes, dim, marks::Mark, measure,
};
use crate::{
    layout::looks::{Fill, radii},
    paragraph::mark::uncompressed,
    vdt::{CalloutOrigin, CalloutTab, HeadingElement},
};
use std::sync::Arc;

pub(super) fn origin(plan: &Plan<'_>, id: BlockId, key: &str, direct: bool) -> Result<Option<CalloutOrigin>> {
    let chapter = &plan.chapters[id.chapter];
    let input = plan.doc.chapter(id.chapter).ok_or(Error::InvalidPosition)?;
    let Some(span) = chapter.container_attribute(&input.source, id.index, key)? else { return Ok(None) };
    let start = chapter.range(id.index).ok_or(Error::InvalidPosition)?.start.utf16;
    Ok(Some(CalloutOrigin { source: span.start.utf16 - start..span.end.utf16 - start, direct }))
}

/// The icon of a tab.
#[derive(Clone)]
struct Icon {
    mark: Mark,
    /// Before the words, in the tab. Otherwise it stands past the tab.
    inside: bool,
    gap: f64,
    /// Its room across and down, and the distance from the top of the tab.
    room: (f64, f64),
    drop: f64,
}

impl Icon {
    fn read(
        plan: &Plan<'_>,
        worker: &mut Composer,
        label: &Value,
        style: &crate::ParagraphStyle,
        (height, em): (f64, f64),
    ) -> Result<Option<Self>> {
        let mut v = label["icon"].clone();
        let named = |key: &str| v[key].as_str().is_some_and(|s| !s.is_empty());
        let kind = match v["kind"].as_str() {
            Some("shape") => "shape",
            Some("glyph") => "glyph",
            Some("resource") => "resource",
            _ if !named("resourceId") && named("glyph") => "glyph",
            _ => "resource",
        };
        if !v.is_object() || kind != "shape" && !named(if kind == "glyph" { "glyph" } else { "resourceId" }) {
            return Ok(None);
        }
        let dpi = plan.styles.page.dpi;
        let words = style.text.size;
        let gap = dim(&v["gap"], dpi, em, 0.3 * em);
        let inside = v["placement"] == "inside";
        let room = if kind == "resource" {
            (dim(&v["width"], dpi, em, em), height)
        } else {
            let size = words * v["scale"].as_f64().filter(|s| *s > 0.).unwrap_or(1.);
            (size, size)
        };
        // A picture follows the words. A color of the icon is for the others.
        if kind == "resource" && v["tint"] == true || v["color"].is_null() {
            v["color"] = label["color"].clone();
        }
        v["kind"] = kind.into();
        if v["fontWeight"].is_null() {
            v["fontWeight"] = style.text.weight.into();
        }
        let mark = Mark::new(plan, worker, &v, "label-icon", room, style)?;
        let drop = match mark.baseline() {
            Some(baseline) => height / 2. + room.1 * 0.36 - baseline,
            None => (height - room.1) / 2.,
        };
        Ok((!mark.is_empty()).then_some(Self { mark, inside, gap, room, drop }))
    }
}

/// A tab that is part of the outline of its box.
#[derive(Clone)]
struct Joined {
    fillet: Option<f64>,
    /// It keeps its background instead of taking that of the box.
    own: bool,
}

#[derive(Clone)]
pub(super) struct Tab {
    text: Arc<Text>,
    origin: Option<CalloutOrigin>,
    line: Arc<Line>,
    top: bool,
    right: bool,
    fill: Fill,
    /// Corners of its own.
    radii: Option<boxes::Radii>,
    joined: Option<Joined>,
    height: f64,
    rise: f64,
    padding: f64,
    inset: f64,
    rule: Option<(f64, Color)>,
    baseline: f64,
    /// The words read from right to left, and an icon inside goes after them.
    rtl: bool,
    icon: Option<Icon>,
}

impl Tab {
    pub fn measure(
        plan: &Plan<'_>,
        worker: &mut Composer,
        id: BlockId,
        v: &Value,
        (key, label): (&str, &str),
        em: f64,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<Self>> {
        if label.trim().is_empty() {
            return Ok(None);
        }
        let Some(mut style) = plan.styles.callout_label(v)? else { return Ok(None) };
        let text = &mut style.paragraph;
        text.indent = 0.;
        text.first_indent = 0.;
        // Keep visual RTL ordering inside the shaped line. Position
        // the tab itself from its physical edge after measuring it.
        text.align = crate::Alignment::Left;
        text.hyphenate = false;
        text.snap = false;
        text.uppercase = false;
        text.small_caps = false;
        text.text.word_spacing = 0.;
        text.runt.0 = 0.;
        let paragraph = worker.plain(label, &uncompressed(text), 1e7)?;
        measure::check(plan, id, &paragraph, text, diagnostics)?;
        let [line] = paragraph.lines.as_ref() else {
            return Err(Error::Layout("callout tab requires one line".into()));
        };
        // The measurement width is private to the no-wrap probe.
        // Publish the actual field measure to native and IDML clients.
        let mut line = line.clone();
        Arc::make_mut(&mut line).measure = line.natural;
        let dpi = plan.styles.page.dpi;
        let rule = &v["rule"];
        let thickness = dim(&rule["width"], dpi, em, dpi / 144.);
        let rule = (rule["enabled"] == true && thickness > 0.)
            .then(|| (thickness, Color::read(&rule["color"], Color::rgb(0x29, 0x5a, 0xa3))));
        let joined = (v["joined"] == true).then(|| Joined {
            fillet: v["fillet"].is_object().then(|| dim(&v["fillet"], dpi, em, 0.)),
            own: v["ownBackground"] == true,
        });
        let icon = Icon::read(plan, worker, v, &style.paragraph, (style.height, em))?;
        let text = &style.paragraph;
        let rise = if joined.is_some() { style.height } else { dim(&v["offset"], dpi, em, 0.) };
        let corners = &v["borderRadius"];
        Ok(Some(Self {
            text: Arc::new(Text::plain(label, 0)),
            origin: origin(plan, id, key, true)?,
            line,
            top: style.top,
            right: style.at_end != text.rtl,
            fill: Fill::read(&v["background"], style.background),
            radii: (!corners.is_null()).then(|| radii(corners, |v| dim(v, dpi, em, 0.))),
            joined,
            height: style.height,
            padding: style.padding,
            inset: dim(&v["inset"], dpi, em, style.inset),
            rise,
            rule,
            baseline: style.height / 2. + text.text.size * 0.36,
            rtl: text.rtl,
            icon,
        }))
    }

    pub fn icon(&self) -> bool {
        self.icon.is_some()
    }

    pub fn extra(&self) -> f64 {
        self.rise.max(0.)
    }

    pub fn backing(&self, mode: WritingMode, full: Rect) -> Rect {
        let start = if self.top { self.extra() } else { 0. };
        mode.physical(full, 0., start, mode.measure(full), (mode.depth(full) - self.extra()).max(0.))
    }

    /// What an icon before the words takes from the tab.
    fn room(&self) -> f64 {
        self.icon.as_ref().filter(|i| i.inside).map_or(0., |i| i.mark.drawn.1 + i.gap)
    }

    /// Where the icon starts on a box of some length.
    fn icon_start(&self, length: f64) -> Option<(f64, &Icon)> {
        let icon = self.icon.as_ref()?;
        let (x, width) = self.span(length);
        let own = icon.mark.drawn.1;
        let start = match (icon.inside, if icon.inside { self.rtl } else { self.right }) {
            (true, true) => x + width - self.padding - own,
            (true, false) => x + self.padding,
            (false, true) => x - icon.gap - own,
            (false, false) => x + width + icon.gap,
        };
        Some((start, icon))
    }

    /// Add the icon to the drawings of the box.
    pub fn draw(&self, mode: WritingMode, rect: Rect, out: &mut (Vec<HeadingElement>, Vec<PlacedLine>)) {
        let Some((x, icon)) = self.icon_start(mode.measure(rect)) else { return };
        let (_, y) = self.edges(mode, rect);
        let (width, height) = icon.room;
        icon.mark.draw(mode.physical(rect, x - icon.mark.drawn.0, y + icon.drop, width, height), out);
    }

    /// The edge of the box where it stands, and its top.
    fn edges(&self, mode: WritingMode, rect: Rect) -> (f64, f64) {
        let edge = if self.top { 0. } else { mode.depth(rect) };
        (edge, if self.top { -self.rise } else { edge + self.rise - self.height })
    }

    /// Its left end on a box of some length, and its width.
    fn span(&self, length: f64) -> (f64, f64) {
        let width = self.line.natural + self.room() + 2. * self.padding;
        (if self.right { length - self.inset - width } else { self.inset }, width)
    }

    /// Its part in the outline of the box, on the axes of the flow. They run
    /// against those of the page on a `mirror`.
    pub fn joint(&self, area: Rect, mirror: bool, look: &Look) -> Option<(boxes::Tab, Option<Fill>)> {
        let joined = self.joined.as_ref()?;
        let (x, width) = self.span(area.width);
        let x = if mirror { area.width - x - width } else { x };
        let (radii, fillet) = look.joined(!self.top, self.right != mirror, self.radii, joined.fillet);
        let tab = boxes::Tab { foot: !self.top, ends: [x, x + width], height: self.height, radii, fillet };
        Some((tab, joined.own.then(|| self.fill.clone())))
    }

    /// `map` puts the axes of [Self::joint] on the page.
    pub fn place(&self, mode: WritingMode, rect: Rect, look: &Look, (mirror, map): (bool, Transform)) -> CalloutTab {
        let length = mode.measure(rect);
        let (x, width) = self.span(length);
        let (edge, y) = self.edges(mode, rect);
        let bounds = mode.physical(rect, x, y, width, self.height);
        let area = Rect::new(if mirror { length - x - width } else { x }, y, width, self.height);
        let own = Look::plain(self.fill.clone(), self.radii.unwrap_or_default());
        let paint = self.joined.is_none().then(|| own.paint(area, None, map));
        let behind = if self.joined.as_ref().is_some_and(|j| !j.own) { &look.fill } else { &self.fill };
        let rule = self.rule.and_then(|(thickness, color)| {
            // An icon beside the tab comes before the rule.
            let icon = self.icon_start(length).filter(|(_, icon)| !icon.inside);
            let (start, end) = icon.map_or((x, x + width), |(x, icon)| (x, x + icon.mark.drawn.1));
            let from = if self.right { 0. } else { end };
            let to = if self.right { start } else { length };
            (to > from).then(|| (mode.physical(rect, from, edge - thickness / 2., to - from, thickness), color))
        });
        let across = self.baseline - self.line.alphabetic_baseline();
        let placed = mode.physical(
            bounds,
            self.padding + if self.rtl { 0. } else { self.room() },
            across,
            self.line.natural,
            self.line.height,
        );
        let line = PlacedLine::new(placed, self.line.clone(), LineRole::CalloutLabel);
        CalloutTab {
            bounds,
            background: behind.color,
            paint,
            rule,
            line,
            text: self.text.clone(),
            origin: self.origin.clone(),
        }
    }
}
