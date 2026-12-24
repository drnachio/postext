//! Text tabs use the same style resolver and shaper as the story. Keep
//! the part outside the border separate from the depth inside it.
use super::{
    BlockId, Color, Composer, Diagnostic, Error, Line, LineRole, PlacedLine, Plan, Rect, Result, Text, Value,
    WritingMode, dim, measure,
};
use crate::vdt::{CalloutOrigin, CalloutTab};
use std::sync::Arc;

pub(super) fn origin(plan: &Plan<'_>, id: BlockId, key: &str, direct: bool) -> Result<Option<CalloutOrigin>> {
    let chapter = &plan.chapters[id.chapter];
    let input = plan.doc.chapter(id.chapter).ok_or(Error::InvalidPosition)?;
    let Some(span) = chapter.container_attribute(&input.source, id.index, key)? else { return Ok(None) };
    let start = chapter.range(id.index).ok_or(Error::InvalidPosition)?.start.utf16;
    Ok(Some(CalloutOrigin { source: span.start.utf16 - start..span.end.utf16 - start, direct }))
}

#[derive(Clone)]
pub(super) struct Tab {
    text: Arc<Text>,
    origin: Option<CalloutOrigin>,
    line: Arc<Line>,
    top: bool,
    right: bool,
    background: Color,
    height: f64,
    rise: f64,
    padding: f64,
    inset: f64,
    rule: Option<(f64, Color)>,
    baseline: f64,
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
        let paragraph = worker.plain(label, text, 1e7)?;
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
        let rise = if v["joined"] == true { style.height } else { dim(&v["offset"], dpi, em, 0.) };
        Ok(Some(Self {
            text: Arc::new(Text::plain(label, 0)),
            origin: origin(plan, id, key, true)?,
            line,
            top: style.top,
            right: style.at_end != text.rtl,
            background: style.background,
            height: style.height,
            padding: style.padding,
            inset: dim(&v["inset"], dpi, em, style.inset),
            rise,
            rule,
            baseline: style.height / 2. + text.text.size * 0.36,
        }))
    }

    pub fn extra(&self) -> f64 {
        self.rise.max(0.)
    }

    pub fn backing(&self, mode: WritingMode, full: Rect) -> Rect {
        let start = if self.top { self.extra() } else { 0. };
        mode.physical(full, 0., start, mode.measure(full), (mode.depth(full) - self.extra()).max(0.))
    }

    pub fn place(&self, mode: WritingMode, rect: Rect) -> CalloutTab {
        let width = self.line.natural + 2. * self.padding;
        let length = mode.measure(rect);
        let edge = if self.top { 0. } else { mode.depth(rect) };
        let y = if self.top { -self.rise } else { edge + self.rise - self.height };
        let x = if self.right { length - self.inset - width } else { self.inset };
        let bounds = mode.physical(rect, x, y, width, self.height);
        let rule = self.rule.and_then(|(thickness, color)| {
            let from = if self.right { 0. } else { x + width };
            let to = if self.right { x } else { length };
            (to > from).then(|| (mode.physical(rect, from, edge - thickness / 2., to - from, thickness), color))
        });
        let across = self.baseline - self.line.baseline;
        let placed = mode.physical(bounds, self.padding, across, self.line.natural, self.line.height);
        let line = PlacedLine::new(placed, self.line.clone(), LineRole::CalloutLabel);
        CalloutTab {
            bounds,
            background: self.background,
            rule,
            line,
            text: self.text.clone(),
            origin: self.origin.clone(),
        }
    }
}
