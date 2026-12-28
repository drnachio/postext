//! Paint and measure the style of a named box. All label and title
//! measures are shared by fitting, the native VDT and painting.
use super::{Format, Job, Prepared, Trials};
use crate::{
    Alignment, Color, Line, PlacedLine, Rect, Result, Styles, Transform, WritingMode,
    layout::looks::{Fill, Look, radii},
    paint::boxes::{self, Radii},
    paragraph::mark::uncompressed,
    style::dim,
    vdt::{FramePanel, FrameSurface, LineRole},
};
use serde_json::Value;
use std::sync::Arc;
#[derive(Clone)]
struct Tab {
    line: Arc<Line>,
    height: f64,
    offset: f64,
    inset: f64,
    pad: f64,
    baseline: f64,
    right: bool,
    foot: bool,
    fill: Fill,
    radii: Option<Radii>,
    joined: Option<Joined>,
    /// The line from the tab to the other end of the frame.
    rule: Option<(f64, Color)>,
}
/// A tab that is part of the outline of its frame, with the radius that it
/// names for the hollows and whether it keeps its own background.
#[derive(Clone)]
struct Joined {
    fillet: Option<f64>,
    own: bool,
}
#[derive(Clone)]
struct Title {
    text: String,
    style: crate::ParagraphStyle,
    gap: f64,
    indent: f64,
    set: crate::Paragraph,
}
/// Background and border of a box style that names none.
const PAPER: Color = Color::rgb(0xf4, 0xf4, 0xf4);
const LINE: Color = Color::rgb(0xcc, 0xcc, 0xcc);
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
    /// The look on a later page, where neither the label nor the title of
    /// the frame is printed again and neither takes room.
    pub(super) fn later(&self) -> Self {
        let mut out = self.clone();
        out.begins = false;
        if let Some(panel) = &mut out.panel {
            panel.title = None;
            if let Some(tab) = panel.label.take() {
                let edge = if tab.foot { &mut out.padding.bottom } else { &mut out.padding.top };
                *edge -= tab.offset.max(0.);
            }
        }
        out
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
#[derive(Clone)]
pub(super) struct Panel {
    look: Look,
    stripe: Option<(usize, Color, f64)>,
    label: Option<Tab>,
    title: Option<Box<Title>>,
    title_x: f64,
    title_y: f64,
    mode: WritingMode,
    mirror: bool,
}
pub(super) fn edge(styles: &Styles, cfg: &Value, body: &crate::ParagraphStyle) -> Option<(&'static str, f64, Color)> {
    let v = &cfg["stripe"];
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
    if cfg["letterSpacing"].is_null() {
        style.text.tracking = 0.;
    }
    if cfg["wordSpacing"].is_null() {
        style.text.word_spacing = 0.;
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
        let dress = format.dress.clone();
        let source = dress.settings(styles);
        if source.is_none() && attr("title").is_none() {
            continue;
        }
        let cfg = source.unwrap_or(&Value::Null);
        let dpi = styles.page.dpi;
        let em = format.body.text.size;
        let px = |v: &Value, otherwise: f64| dim(v, dpi, em, otherwise).max(0.);
        let paper = if source.is_some() { PAPER } else { Color::CLEAR };
        let look = Look::passage(cfg, paper, (LINE, dpi / 144.), |v, whole| dim(v, dpi, em, whole));
        let stripe = edge(styles, cfg, &format.body).map(|(side, w, c)| {
            let side = match side {
                "top" => boxes::TOP,
                "right" => boxes::RIGHT,
                _ => boxes::LEFT,
            };
            (side, c, w)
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
            let joined = (lb["joined"] == true).then(|| Joined {
                fillet: lb["fillet"].is_object().then(|| dim(&lb["fillet"], dpi, em, 0.)),
                own: lb["ownBackground"] == true,
            });
            let corners = &lb["borderRadius"];
            let thickness = dim(&lb["rule"]["width"], dpi, em, dpi / 144.);
            let rule = (lb["rule"]["enabled"] == true && thickness > 0.)
                .then(|| (thickness, Color::read(&lb["rule"]["color"], Color::rgb(0x29, 0x5a, 0xa3))));
            let offset = if joined.is_some() { h } else { dim(&lb["offset"], dpi, em, 0.) };
            let right = match place.rsplit('-').next() {
                Some("start") => style.rtl != format.mirror,
                Some("end") => style.rtl == format.mirror,
                Some("right") => true,
                _ => false,
            };
            trials.stats.measured += 1;
            if let Some(line) = trials.worker.plain(text, &uncompressed(&style), 1e7)?.lines.first() {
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
                    fill: Fill::read(&lb["background"], Color::BLACK),
                    radii: (!corners.is_null()).then(|| radii(corners, |v| dim(v, dpi, em, 0.))),
                    joined,
                    rule,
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
            let mut style = heading(styles, ts, format)?;
            if ts["color"].is_null() {
                // The colour of the titles of every other box.
                style.text.color = Color::rgb(0x29, 0x5a, 0xa3);
            }
            trials.stats.measured += 1;
            let indent = dim(&ts["indent"], dpi, style.text.size, 0.).max(0.);
            let set = trials.worker.plain(&text, &style, (format.measure - indent).max(1.))?;
            title = Some(Box::new(Title { text, style, indent, set, gap: px(&ts["gap"], 0.5 * em) }));
        }
        format.panel = Some(Panel {
            look,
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
        let over = if self.mirror { Transform([-1., 0., 0., 1., local.width, 0.]) } else { Transform::IDENTITY };
        let map = over.then(self.mode.onto(r));
        // The tab on the axes of the frame. Its words alone follow the scale.
        let seat = |t: &Tab| {
            let width = t.line.natural * scale + 2. * t.pad;
            let x = if t.right { b.right() - t.inset - width } else { b.x + t.inset };
            let y = if t.foot { b.bottom() + t.offset - t.height } else { b.y - t.offset };
            Rect::new(x, y, width, t.height)
        };
        let joint = label.and_then(|t| {
            let joined = t.joined.as_ref()?;
            let area = seat(t);
            let (radii, fillet) = self.look.joined(t.foot, t.right, t.radii, joined.fillet);
            let tab = boxes::Tab { foot: t.foot, ends: [area.x, area.right()], height: t.height, radii, fillet };
            Some((tab, joined.own.then_some(&t.fill)))
        });
        let paint = self.look.paint(b, joint.as_ref().map(|(tab, own)| (tab, *own)), map);
        let mut surfaces = vec![FrameSurface { bounds: physical(b), paint, rule: false }];
        if let Some(stripe) = self.stripe {
            let (bounds, paint) = self.look.stripe(stripe, b, joint.as_ref().map(|(tab, _)| tab), map);
            surfaces.push(FrameSurface { bounds, paint, rule: false });
        }
        let tab = label.map(|t| physical(seat(t)));
        let label = label.map(|t| {
            let area = seat(t);
            if t.joined.is_none() {
                let look = Look::plain(t.fill.clone(), t.radii.unwrap_or_default());
                let paint = look.paint(area, None, map);
                surfaces.push(FrameSurface { bounds: physical(area), paint, rule: false });
            }
            if let Some((thickness, color)) = t.rule {
                let (from, to) = if t.right { (b.x, area.x) } else { (area.right(), b.right()) };
                let edge = if t.foot { b.bottom() } else { b.y };
                if to > from {
                    let line = Rect::new(from, edge - thickness / 2., to - from, thickness);
                    let paint = crate::vdt::BoxPaint::solid(color);
                    surfaces.push(FrameSurface { bounds: physical(line), paint, rule: true });
                }
            }
            PlacedLine::new(
                lettering(area.x + t.pad, area.y + t.height / 2. + t.baseline * scale, &t.line),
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
        FramePanel { surfaces: surfaces.into(), label, tab, title: title.into() }.into()
    }
}
