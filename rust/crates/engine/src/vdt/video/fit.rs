use super::{PlayMark, PlayShape, Video, VideoInk, VideoQr};
use crate::{
    Color, PathElement, Point, Rect, Resource,
    media::qr::{Correction, Symbol},
    paint::rounded,
    style::dim,
};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placement {
    size: f64,
    inset: f64,
    x: i8,
    y: i8,
}

impl Placement {
    fn new(style: &Value, dpi: f64, code: bool) -> Self {
        let fallback = if code { "bottom-right" } else { "center" };
        let (x, y) = match style["position"].as_str().unwrap_or(fallback) {
            "top-left" => (-1, -1),
            "top" => (0, -1),
            "top-right" => (1, -1),
            "left" => (-1, 0),
            "right" => (1, 0),
            "bottom-left" => (-1, 1),
            "bottom" => (0, 1),
            "bottom-right" => (1, 1),
            _ => (0, 0),
        };
        let mm = dpi / 25.4;
        Self {
            x,
            y,
            size: dim(&style["size"], dpi, 1., mm * if code { 18. } else { 12. }).max(0.),
            inset: dim(&style["inset"], dpi, 1., mm * if code { 3. } else { 4. }),
        }
    }

    fn rect(self, body: Rect, share: f64, ratio: f64) -> Rect {
        let side = self.size.min(body.width.min(body.height) * share);
        let w = (side * ratio).min(body.width);
        let axis = |dir: i8, free: f64| match dir {
            -1 => self.inset,
            1 => free - self.inset,
            _ => free / 2.,
        };
        Rect::new(axis(self.x, body.width - w), axis(self.y, body.height - side), w, side)
    }
}

impl VideoInk {
    fn resolve(value: &Value, default: &str) -> Self {
        let hex = value.as_str().or_else(|| value["hex"].as_str()).unwrap_or(default);
        let (color, hex) =
            Color::from_hex(hex).map(|c| (c, hex)).unwrap_or_else(|| (Color::from_hex(default).unwrap(), default));
        Self { color, hex: hex.into() }
    }
}

fn disc(rect: Rect) -> Arc<[PathElement]> {
    use PathElement::*;
    let r = rect.height / 2.;
    let k = r * 0.5522847498;
    let p = |x, y| Point::new(rect.x + r + x, rect.y + r + y);
    Arc::new([
        Move(p(r, 0.)),
        Cubic(p(r, k), p(k, r), p(0., r)),
        Cubic(p(-k, r), p(-r, k), p(-r, 0.)),
        Cubic(p(-r, -k), p(-k, -r), p(0., -r)),
        Cubic(p(k, -r), p(r, -k), p(r, 0.)),
        Close,
    ])
}

impl PlayMark {
    fn new(style: &Value, dpi: f64) -> Self {
        Self {
            shape: match style["shape"].as_str() {
                Some("rounded") => PlayShape::Rounded,
                Some("triangle") => PlayShape::Triangle,
                _ => PlayShape::Circle,
            },
            color: VideoInk::resolve(&style["color"], "#ffffff"),
            background: VideoInk::resolve(&style["background"], "#295AA3"),
            background_opacity: style["backgroundOpacity"].as_f64().unwrap_or(0.9).clamp(0., 1.),
            placement: Placement::new(style, dpi, false),
            rect: Rect::default(),
            plate: Arc::default(),
            arrow: [PathElement::Close; 4],
        }
    }

    fn fit(&mut self, body: Rect) {
        use PathElement::*;
        self.rect = self.placement.rect(body, 0.4, if self.shape == PlayShape::Rounded { 1.45 } else { 1. });
        let [a, b, c] = self.triangle().map(|p| p + Point::new(self.rect.x, self.rect.y));
        self.arrow = [Move(a), Line(b), Line(c), Close];
        self.plate = match self.shape {
            PlayShape::Circle => disc(self.rect),
            PlayShape::Rounded => rounded(self.rect, self.corner_radius(), 0.),
            PlayShape::Triangle => Arc::default(),
        };
    }

    pub(crate) fn corner_radius(&self) -> f64 {
        self.rect.height * 0.24
    }
}

impl VideoQr {
    fn new(style: &Value, dpi: f64, link: &Arc<str>, resource: Option<&Resource>) -> Option<Self> {
        let level = style["errorCorrection"].as_str().and_then(Correction::parse).unwrap_or_default();
        let symbol = match resource {
            Some(resource) => resource.print_code(link, level),
            None => Symbol::encode(link, level).map(Arc::new),
        }?;
        Some(Self {
            symbol,
            text: link.clone(),
            quiet_zone: style["quietZone"].as_f64().unwrap_or(2.).round().clamp(0., 8.) as u8,
            color: VideoInk::resolve(&style["color"], "#000000"),
            background: VideoInk::resolve(&style["background"], "#ffffff"),
            requested_radius: dim(&style["radius"], dpi, 1., dpi / 25.4).max(0.),
            placement: Placement::new(style, dpi, true),
            rect: Rect::default(),
            radius: 0.,
            module_size: 0.,
            plate: Arc::default(),
        })
    }

    fn fit(&mut self, body: Rect) {
        self.rect = self.placement.rect(body, 0.45, 1.);
        self.radius = self.requested_radius.min(self.rect.width / 2.);
        self.plate = rounded(self.rect, self.radius, 0.);
        self.module_size = self.rect.width / (self.symbol.size() + 2 * usize::from(self.quiet_zone)) as f64;
    }
}

impl Video {
    pub(crate) fn build(spec: &Value, style: &Value, dpi: f64, resource: Option<&Resource>, body: Rect) -> Arc<Self> {
        let mut video = Self::targets(&spec["video"], style);
        if body.width > 0. && body.height > 0. {
            let mark = &style["playMark"];
            if mark["enabled"] != false {
                video.play_mark = Some(PlayMark::new(mark, dpi));
            }
            let qr = &style["qr"];
            if qr["enabled"] != false
                && let Some(link) = &video.link
            {
                video.qr = VideoQr::new(qr, dpi, link, resource);
            }
            video.fit(body);
        }
        Arc::new(video)
    }

    pub(crate) fn fit(&mut self, body: Rect) {
        if let Some(mark) = &mut self.play_mark {
            mark.fit(body);
        }
        if let Some(qr) = &mut self.qr {
            qr.fit(body);
        }
    }
}
