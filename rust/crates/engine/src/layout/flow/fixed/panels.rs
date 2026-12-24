//! Paint and measure the style of a named box. All label and title
//! measures are shared by fitting, the native VDT and painting.
use super::{Format, Job, Prepared, Trials};
use crate::{
    Alignment, Color, Line, PlacedLine, Rect, Result, Styles, WritingMode,
    style::dim,
    vdt::{FramePanel, FrameSurface, LineRole},
};
use serde_json::Value;
use std::sync::Arc;
struct Tab {
    line: Arc<Line>,
    height: f64,
    offset: f64,
    inset: f64,
    pad: f64,
    baseline: f64,
    right: bool,
    foot: bool,
    fill: Color,
}
struct Title {
    text: String,
    style: crate::ParagraphStyle,
    gap: f64,
    indent: f64,
    set: crate::Paragraph,
}
/// Colour of the lines of a frame that names none.
const RULE: Color = Color { r: 0x9a, g: 0x9a, b: 0x9a, a: 255 };

impl Format {
    /// Lines to write on: one at the foot of each line that fits in the
    /// content of a frame, on the page and before its turn. The text can be
    /// set smaller, and the lines of its own pitch follow it.
    pub(super) fn ruled(&self, frame: &Value, r: Rect, scale: f64, (dpi, em): (f64, f64)) -> Vec<(Rect, Color)> {
        let rules = &frame["rules"];
        if !rules.is_object() {
            return vec![];
        }
        let px = |v: &Value, default: f64| dim(v, dpi, em, default);
        let mode = self.body.writing;
        let pitch = if rules["every"].is_object() { px(&rules["every"], 0.) } else { self.body.text.leading * scale };
        let width = px(&rules["width"], dpi / 144.);
        let inset = &rules["inset"];
        let side = |key: &str| if inset["value"].is_number() { px(inset, 0.) } else { px(&inset[key], 0.) };
        let p = self.padding;
        let top = p.top + self.title_depth() * scale;
        let x = p.left + side("left");
        let measure = mode.measure(r) - x - p.right - side("right");
        if pitch <= 0.5 * scale || measure <= 0. {
            return vec![];
        }
        let color = Color::read(&rules["color"], RULE);
        let count = ((mode.depth(r) - top - p.bottom).max(0.) + 0.5 * scale) / pitch;
        let line = |k: usize| {
            let x = if self.mirror { mode.measure(r) - x - measure } else { x };
            (mode.physical(r, x, top + k as f64 * pitch - width, measure, width), color)
        };
        (1..=count as usize).map(line).collect()
    }

    pub(super) fn title_depth(&self) -> f64 {
        self.panel.as_ref().and_then(|p| p.title.as_deref()).map_or(0., |t| t.gap + t.set.depth)
    }
    // A single line already fits at the original width. A wider trial
    // can save a whole line of title and free space for the story.
    pub(super) fn rewrap_title(&self, measure: f64, trials: &mut Trials<'_, '_>) -> Result<Option<crate::Paragraph>> {
        let Some(t) = self.panel.as_ref().and_then(|p| p.title.as_deref()) else { return Ok(None) };
        if t.set.lines.len() < 2 {
            return Ok(None);
        }
        trials.stats.measured += 1;
        trials.worker.plain(&t.text, &t.style, (measure - t.indent).max(1.)).map(Some)
    }
    pub(super) fn title_change(&self, trial: &Option<crate::Paragraph>) -> f64 {
        match (trial, self.panel.as_ref().and_then(|p| p.title.as_deref())) {
            (Some(p), Some(t)) => p.depth - t.set.depth,
            _ => 0.,
        }
    }
    pub(super) fn apply_title(&mut self, trial: Option<crate::Paragraph>) {
        if let Some(p) = trial
            && let Some(title) = self.panel.as_mut().and_then(|p| p.title.as_deref_mut())
        {
            title.set = p;
        }
    }
}
pub(super) struct Panel {
    fill: Color,
    border: Option<(Color, f64)>,
    radius: f64,
    stripe: Option<(Edge, f64, Color)>,
    label: Option<Tab>,
    title: Option<Box<Title>>,
    title_x: f64,
    title_y: f64,
    mode: WritingMode,
    mirror: bool,
}
enum Edge {
    Left,
    Top,
    Right,
}
fn cfg<'a>(styles: &'a Styles, frame: &Value) -> Option<&'a Value> {
    let id = frame["style"].as_str()?;
    styles.settings["calloutStyles"].as_array()?.iter().find(|s| s["id"] == id)
}
pub(super) fn edge(styles: &Styles, frame: &Value, body: &crate::ParagraphStyle) -> Option<(&'static str, f64, Color)> {
    let v = &cfg(styles, frame)?["stripe"];
    if v["enabled"] != true {
        return None;
    }
    let width = dim(&v["width"], body.dpi, body.text.size, 1.5 * body.text.size).max(0.);
    let reverse = body.rtl != (styles.page.mirrored_flow && !body.writing.vertical());
    let side = match v["side"].as_str() {
        Some("top") => "top",
        Some("right") => "right",
        Some(s) if (s == "start" && reverse) || (s == "end" && !reverse) => "right",
        _ => "left",
    };
    Some((side, width, Color::read(&v["color"], body.text.color)))
}
fn heading(styles: &Styles, cfg: &Value, format: &Format) -> Result<crate::ParagraphStyle> {
    let mut style = format.body.overlay(cfg, &styles.page)?;
    if cfg["fontFamily"].is_null() {
        style.text.same_family(&styles.headings[0].text);
    }
    if cfg["fontSize"].is_null() {
        style.text.size = styles.body.text.size
    }
    if cfg["fontWeight"].is_null() {
        style.text.weight = 700
    }
    style.first_indent = 0.;
    style.indent = 0.;
    style.text.leading = dim(&cfg["lineHeight"], style.dpi, style.text.size, style.text.size * 1.2).max(0.01);
    style.align = Alignment::Left;
    style.writing = format.body.writing;
    style.optimal = false;
    style.tighten = None;
    style.hyphenate = false;
    Ok(style)
}
pub(super) fn prepare(
    input: &mut Prepared,
    styles: &Styles,
    continuation: bool,
    trials: &mut Trials<'_, '_>,
    job: &Job<'_>,
) -> Result<()> {
    for (k, frame) in input.plan.template.frames().iter().enumerate() {
        job.cancel.check()?;
        let format = &mut input.formats[k];
        let name = frame["name"].as_str().unwrap_or_default();
        // A receiving template can reuse a frame name. Its decoration
        // must not reserve space for the original fence's tab or title.
        let fence = if continuation {
            None
        } else {
            input
                .plan
                .stories
                .iter()
                .find(|s| s.head == name)
                .and_then(|s| s.fence)
                .and_then(|index| input.source.frames.iter().find(|f| f.block == index))
        };
        let attr = |key: &str| fence.and_then(|f| f.fence.attrs.get(key)).map(String::as_str);
        let source = cfg(styles, frame);
        if source.is_none() && attr("title").is_none() {
            continue;
        }
        let cfg = source.unwrap_or(&Value::Null);
        let dpi = styles.page.dpi;
        let em = format.body.text.size;
        let px = |v: &Value, otherwise: f64| dim(v, dpi, em, otherwise).max(0.);
        let fill = if source.is_some() && cfg["backgroundEnabled"] != false {
            Color::read(&cfg["background"], Color::from_hex("#f4f4f4").unwrap())
        } else {
            Color::CLEAR
        };
        let border = &cfg["border"];
        let border = (border["enabled"] == true).then(|| {
            (Color::read(&border["color"], Color::from_hex("#cccccc").unwrap()), px(&border["width"], dpi / 144.))
        });
        let stripe = edge(styles, frame, &format.body).map(|(side, w, c)| {
            (
                match side {
                    "top" => Edge::Top,
                    "right" => Edge::Right,
                    _ => Edge::Left,
                },
                w,
                c,
            )
        });
        let mut label = None;
        let lb = &cfg["label"];
        if let Some(text) = attr("label").filter(|s| !s.trim().is_empty() && lb.is_object()) {
            let mut style = heading(styles, lb, format)?;
            let size = style.text.size;
            style.text.color = Color::read(&lb["color"], Color::from_hex("#ffffff").unwrap());
            let h = dim(&lb["height"], dpi, size, 1.4 * size).max(0.);
            let pad = dim(&lb["paddingX"], dpi, size, 0.6 * size).max(0.);
            let place = lb["position"].as_str().unwrap_or("top-right");
            let foot = place.starts_with("bottom-");
            let offset = if lb["joined"] == true { h } else { dim(&lb["offset"], dpi, em, 0.) };
            let right = match place.rsplit('-').next() {
                Some("start") => style.rtl != format.mirror,
                Some("end") => style.rtl == format.mirror,
                Some("right") => true,
                _ => false,
            };
            trials.stats.measured += 1;
            if let Some(line) = trials.worker.plain(text, &style, 1e7)?.lines.first() {
                if foot {
                    format.padding.bottom += offset.max(0.)
                } else {
                    format.padding.top += offset.max(0.)
                }
                label = Some(Tab {
                    line: line.clone(),
                    height: h,
                    offset,
                    inset: dim(&lb["inset"], dpi, em, 0.),
                    pad,
                    baseline: size * 0.36 - line.alphabetic_baseline(),
                    right,
                    foot,
                    fill: if lb["joined"] == true {
                        fill
                    } else {
                        Color::read(&lb["background"], styles.headings[0].text.color)
                    },
                });
            }
        }
        let title_y = format.padding.top;
        let ts = &cfg["titleStyle"];
        let title_x = format.padding.left;
        let mut title = None;
        if !continuation
            && let Some(text) = attr("title").or_else(|| cfg["title"].as_str()).filter(|s| !s.trim().is_empty())
        {
            // Paragraph shaping applies length-preserving capitals while
            // retaining offsets in the original fence value.
            let text = text.to_string();
            let style = heading(styles, ts, format)?;
            trials.stats.measured += 1;
            let indent = dim(&ts["indent"], dpi, style.text.size, 0.).max(0.);
            let set = trials.worker.plain(&text, &style, (format.measure - indent).max(1.))?;
            title = Some(Box::new(Title { text, style, indent, set, gap: px(&ts["gap"], 0.5 * em) }));
        }
        format.panel = Some(Panel {
            fill,
            border,
            radius: px(&cfg["borderRadius"], 0.),
            stripe,
            label,
            title,
            title_x,
            title_y,
            mode: format.body.writing,
            mirror: format.mirror,
        });
    }
    Ok(())
}
impl Panel {
    pub(super) fn place(&self, r: Rect, continuation: usize, scale: f64) -> Arc<FramePanel> {
        // Layout uses inline and block coordinates relative to the frame.
        // The VDT keeps physical rectangles before the authored turn.
        let local = Rect::new(0., 0., self.mode.measure(r), self.mode.depth(r));
        let physical = |b: Rect| {
            let x = if self.mirror { local.width - b.right() } else { b.x };
            self.mode.physical(r, x, b.y, b.width, b.height)
        };
        // Expand each physical lettering box about the same origin
        // used by the rest of the text in this frame.
        let lettering = |x: f64, y: f64, line: &Line| {
            let b = physical(Rect::new(x, y, line.natural * scale, line.height * scale));
            Rect::new(r.x + (b.x - r.x) / scale, r.y + (b.y - r.y) / scale, b.width / scale, b.height / scale)
        };
        let mut b = local;
        let label = self.label.as_ref().filter(|_| continuation == 0);
        if let Some(t) = label {
            let d = t.offset.clamp(0., local.height.max(0.));
            if !t.foot {
                b.y += d
            }
            b.height -= d;
        }
        let radius = self.radius.min(b.width.min(b.height) / 2.).max(0.);
        let outer = physical(b);
        let outline = crate::paint::rounded(outer, radius, self.border.map_or(0., |(_, w)| w));
        let mut surfaces = vec![FrameSurface { bounds: outer, outline, fill: self.fill, border: self.border }];
        if let Some((side, w, fill)) = &self.stripe {
            let bounds = match side {
                Edge::Left => Rect::new(b.x, b.y, *w, b.height),
                Edge::Right => Rect::new(b.right() - w, b.y, *w, b.height),
                Edge::Top => Rect::new(b.x, b.y, b.width, *w),
            };
            surfaces.push(FrameSurface {
                bounds: physical(bounds),
                outline: Arc::default(),
                fill: *fill,
                border: None,
            });
        }
        let label = label.map(|t| {
            let width = t.line.natural * scale + 2. * t.pad;
            let x = if t.right { b.right() - t.inset - width } else { b.x + t.inset };
            let y = if t.foot { b.bottom() + t.offset - t.height } else { b.y - t.offset };
            let bounds = Rect::new(x, y, width, t.height);
            surfaces.push(FrameSurface {
                bounds: physical(bounds),
                outline: Arc::default(),
                fill: t.fill,
                border: None,
            });
            PlacedLine::new(
                lettering(x + t.pad, y + t.height / 2. + t.baseline * scale, &t.line),
                t.line.clone(),
                LineRole::Generated,
            )
        });
        let mut title = vec![];
        let mut y = self.title_y;
        if let Some(t) = &self.title
            && continuation == 0
        {
            for line in t.set.lines.iter() {
                let bounds = lettering(self.title_x + t.indent * scale, y, line);
                title.push(PlacedLine::new(bounds, line.clone(), LineRole::Generated));
                y += line.height * scale;
            }
        }
        FramePanel { surfaces: surfaces.into(), label, title: title.into() }.into()
    }
}
