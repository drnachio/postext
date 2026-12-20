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
    width: f64,
    height: f64,
    offset: f64,
    inset: f64,
    pad: f64,
    baseline: f64,
    right: bool,
    foot: bool,
    fill: Color,
}
pub(super) struct Panel {
    fill: Color,
    border: Option<(Color, f64)>,
    radius: f64,
    stripe: Option<(Edge, f64, Color)>,
    label: Option<Tab>,
    title: Vec<Arc<Line>>,
    title_x: f64,
    title_y: f64,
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
    let side = match v["side"].as_str() {
        Some("top") => "top",
        Some("right") => "right",
        Some(s) if (s == "start" && body.rtl) || (s == "end" && !body.rtl) => "right",
        _ => "left",
    };
    Some((side, width, Color::read(&v["color"], body.text.color)))
}
fn heading(styles: &Styles, cfg: &Value, format: &Format) -> Result<crate::ParagraphStyle> {
    let mut style = format.body.overlay(cfg, &styles.page)?;
    if cfg["fontFamily"].is_null() {
        style.text.family = styles.headings[0].text.family.clone();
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
    style.writing = WritingMode::Horizontal;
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
                Some("start") => style.rtl,
                Some("end") => !style.rtl,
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
                    width: line.natural + 2. * pad,
                    height: h,
                    offset,
                    inset: dim(&lb["inset"], dpi, em, 0.),
                    pad,
                    baseline: h / 2. + size * 0.36,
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
        let title_x = format.padding.left + px(&ts["indent"], 0.);
        let mut title = vec![];
        if !continuation
            && let Some(text) = attr("title").or_else(|| cfg["title"].as_str()).filter(|s| !s.trim().is_empty())
        {
            let text = if ts["textTransform"] == "uppercase" { text.to_uppercase() } else { text.to_string() };
            let style = heading(styles, ts, format)?;
            trials.stats.measured += 1;
            let para = trials.worker.plain(&text, &style, (format.measure - px(&ts["indent"], 0.)).max(1.))?;
            title.extend(para.lines.iter().cloned());
            format.padding.top += para.depth + px(&ts["gap"], 0.5 * em);
        }
        format.panel =
            Some(Panel { fill, border, radius: px(&cfg["borderRadius"], 0.), stripe, label, title, title_x, title_y });
    }
    Ok(())
}
impl Panel {
    pub(super) fn place(&self, r: Rect, continuation: usize) -> Arc<FramePanel> {
        let mut b = r;
        let label = self.label.as_ref().filter(|_| continuation == 0);
        if let Some(t) = label {
            let d = t.offset.clamp(0., r.height.max(0.));
            if !t.foot {
                b.y += d
            }
            b.height -= d;
        }
        let radius = self.radius.min(b.width.min(b.height) / 2.).max(0.);
        let outline = crate::paint::rounded(b, radius, self.border.map_or(0., |(_, w)| w));
        let mut surfaces = vec![FrameSurface { bounds: b, outline, fill: self.fill, border: self.border }];
        if let Some((side, w, fill)) = &self.stripe {
            let bounds = match side {
                Edge::Left => Rect::new(b.x, b.y, *w, b.height),
                Edge::Right => Rect::new(b.right() - w, b.y, *w, b.height),
                Edge::Top => Rect::new(b.x, b.y, b.width, *w),
            };
            surfaces.push(FrameSurface { bounds, outline: Arc::default(), fill: *fill, border: None });
        }
        let label = label.map(|t| {
            let x = if t.right { b.right() - t.inset - t.width } else { b.x + t.inset };
            let y = if t.foot { b.bottom() + t.offset - t.height } else { b.y - t.offset };
            let bounds = Rect::new(x, y, t.width, t.height);
            surfaces.push(FrameSurface { bounds, outline: Arc::default(), fill: t.fill, border: None });
            PlacedLine {
                line: t.line.clone(),
                bounds: Rect::new(x + t.pad, y + t.baseline - t.line.baseline, t.line.natural, t.line.height),
                role: LineRole::Generated,
            }
        });
        let mut title = vec![];
        let mut y = r.y + self.title_y;
        if continuation == 0 {
            for line in &self.title {
                let bounds = Rect::new(r.x + self.title_x, y, line.natural, line.height);
                title.push(PlacedLine { bounds, line: line.clone(), role: LineRole::Generated });
                y += line.height;
            }
        }
        FramePanel { surfaces: surfaces.into(), label, title: title.into() }.into()
    }
}
