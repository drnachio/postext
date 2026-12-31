//! Physical destination and reusable panel styles.
use super::{Dimension, Direction, Edges, Fit, Properties, Script, parse::space};
use crate::{
    Error, PageStyle, Rect, Result, Styles,
    language::tag::{normalized, parts},
    style::{Insets, dim},
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// Physical page before applying comic-specific margins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    /// Finished physical sheet.
    pub trim: Rect,
    /// Outer limit for image bleed.
    pub bleed: Rect,
    /// Normal text area in physical coordinates.
    pub content: Rect,
    /// Exchange left and right when the comic frame mirrors its margins.
    pub mirror: bool,
}

impl Paper {
    /// Physical geometry for a zero-based page, including binding side.
    pub fn from_page(style: &PageStyle, page: usize) -> Self {
        Self {
            trim: style.trim(),
            bleed: style.bleed(),
            content: style.content_area(page),
            mirror: style.recto(page) == style.right_binding,
        }
    }
    /// A fixed slot such as a strip. All edges share one clip.
    pub fn slot(bounds: Rect) -> Self {
        Self { trim: bounds, content: bounds, bleed: bounds, mirror: false }
    }
}

/// Optional fitted publication leaf in a viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    /// Visible leaf in physical frame coordinates.
    pub bounds: Rect,
    /// Leaf after the scaled page margins.
    pub content: Rect,
    /// Effective resolution of lengths on this leaf.
    pub dpi: f64,
}

/// Stroke treatment at the edge of a panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderStyle {
    /// Omit the stroke.
    None,
    /// A continuous stroke.
    Solid,
    /// A hand-drawn stroke.
    Rough,
}

/// Panel appearance after resolving inherited settings at the output density.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelStyle {
    /// Border width in pixels.
    pub width: f64,
    /// Printed stroke colour as supplied by the resolved palette.
    pub ink: Arc<str>,
    /// Stroke treatment.
    pub stroke: BorderStyle,
    /// Fill colour, including the transparent keyword.
    pub background: Arc<str>,
    /// Corner radius in pixels before clamping to the actual frame.
    pub radius: f64,
    /// Bitmap fitting policy.
    pub fit: Fit,
    /// Default edge extension.
    pub bleed: bool,
}

pub(super) fn palette(config: &Value) -> BTreeMap<Arc<str>, Arc<str>> {
    let mut palette = BTreeMap::new();
    for v in config["colorPalette"].as_array().into_iter().flatten() {
        if let (Some(id), Some(s)) = (v["id"].as_str(), v["value"]["hex"].as_str()) {
            palette.entry(id.into()).or_insert_with(|| s.into());
        }
    }
    palette
}

pub(super) fn ink(palette: &BTreeMap<Arc<str>, Arc<str>>, name: &str) -> Option<Arc<str>> {
    if matches!(name, "none" | "transparent") {
        return Some("transparent".into());
    }
    if let Some(hex) = name.strip_prefix('#')
        && matches!(hex.len(), 3 | 5 | 6 | 8)
        && hex.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Some(name.into());
    }
    if name.is_empty() {
        return None;
    }
    palette.get(name).cloned()
}

fn colour(v: &Value, base: &Arc<str>) -> Arc<str> {
    v["hex"].as_str().or_else(|| v.as_str()).map_or_else(|| base.clone(), Arc::from)
}

impl PanelStyle {
    fn resolve(v: &Value, dpi: f64, base: &Self) -> Self {
        let px = |name: &str, n: f64| dim(&v[name], dpi, 1., n);
        Self {
            width: px("borderWidth", base.width),
            radius: px("borderRadius", base.radius),
            ink: colour(&v["borderColor"], &base.ink),
            background: colour(&v["background"], &base.background),
            stroke: match v["borderStyle"].as_str() {
                Some("solid") => BorderStyle::Solid,
                Some("none") => BorderStyle::None,
                Some("rough") => BorderStyle::Rough,
                _ => base.stroke,
            },
            fit: fit(v["fit"].as_str(), base.fit),
            bleed: v["bleed"].as_bool().unwrap_or(base.bleed),
        }
    }

    fn callout(v: &Value, dpi: f64, em: f64) -> Self {
        let border = &v["border"];
        let radius = &v["borderRadius"];
        let px = |r: &Value| dim(r, dpi, em, 0.).max(0.);
        let radius = if radius.is_object() && radius.get("value").is_none() {
            ["topLeft", "topRight", "bottomRight", "bottomLeft"]
                .iter()
                .map(|&name| px(&radius[name]))
                .fold(0., f64::max)
        } else {
            px(radius)
        };
        let visible = border["enabled"] == true;
        Self {
            width: if visible { px(&border["width"]) } else { 0. },
            ink: colour(&border["color"], &"#000000".into()),
            stroke: if visible { BorderStyle::Solid } else { BorderStyle::None },
            background: if v["backgroundEnabled"] == true {
                colour(&v["background"], &"#ffffff".into())
            } else {
                "transparent".into()
            },
            radius,
            fit: Fit::Cover,
            bleed: false,
        }
    }
}

pub(super) fn fit(name: Option<&str>, fallback: Fit) -> Fit {
    match name {
        Some("cover") => Fit::Cover,
        Some("contain") => Fit::Contain,
        _ => fallback,
    }
}

fn margins(v: &Value, dpi: f64, mirror: bool) -> Insets {
    let px = |key: &str| dim(&v[key], dpi, 1., 0.);
    let (a, b) = if mirror && v["mirror"] == true { ("right", "left") } else { ("left", "right") };
    Insets { top: px("top"), bottom: px("bottom"), left: px(a), right: px(b) }
}
pub(super) fn inner(r: Rect, m: Insets) -> Rect {
    Rect::new(r.x + m.left, r.y + m.top, (r.width - m.left - m.right).max(0.), (r.height - m.top - m.bottom).max(0.))
}

fn viewer(v: &Value, trim: Rect, dpi: f64) -> Option<Leaf> {
    let fit_width = v["fitWidth"].as_f64().filter(|w| *w > 0.)?;
    let w = dim(&v["width"], dpi, 1., 0.);
    let h = dim(&v["height"], dpi, 1., 0.);
    if w <= 0. || h <= 0. {
        return None;
    }
    let s = (fit_width / w).min(v["fitHeight"].as_f64().filter(|&v| v > 0.).map_or(f64::INFINITY, |v| v / h));
    let dpi = dpi * s;
    let bounds = Rect::new(trim.x + ((trim.width - w * s) / 2.).max(0.), trim.y, w * s, h * s);
    Some(Leaf { bounds, content: inner(bounds, margins(&v["margins"], dpi, false)), dpi })
}

impl Properties {
    pub(super) fn enabled(&self, k: &str) -> Option<bool> {
        self.flag(k).map(|enabled| enabled && !self.get(k).is_some_and(|s| s.eq_ignore_ascii_case("none")))
    }
}
impl Script {
    /// A two-sheet page declaration. Strips always occupy a single slot.
    pub fn is_spread(&self) -> bool {
        self.kind == super::Kind::Page && self.properties.enabled("spread") == Some(true)
    }
}

impl Direction {
    /// Resolve document direction, vertical writing, locale and artwork
    /// direction, in the order used by the comic reader.
    pub fn reading(locale: &str, rtl: bool, vertical_rl: bool, art: Self) -> Self {
        let tag = normalized(locale);
        let tag = parts(&tag);
        if rtl || vertical_rl || tag.language == "ja" || tag.language == "zh" && tag.script == "hant" {
            Self::Rtl
        } else {
            art
        }
    }
    /// Override document policy with an explicit page direction.
    pub fn for_page(self, p: &Properties) -> Self {
        match p.get("direction").or_else(|| p.get("dir")) {
            Some(v) if v.eq_ignore_ascii_case("rtl") => Self::Rtl,
            Some(v) if v.eq_ignore_ascii_case("ltr") => Self::Ltr,
            _ => self,
        }
    }
}

/// Frame settings and physical destination. Reuse these across any number
/// of scripts with the same page dimensions, side, density and styles.
#[derive(Clone, Debug)]
pub struct FrameLayout {
    /// Physical frame available to the split tree.
    pub frame: Rect,
    /// Maximum reach of page art at each edge.
    pub bleed: Rect,
    /// Physical trim for inside/outside constraints.
    pub trim: Rect,
    /// Optional fitted viewer leaf.
    pub leaf: Option<Leaf>,
    /// Physical pixels per inch.
    pub dpi: f64,
    /// Default reading direction.
    pub direction: Direction,
    /// Reading direction for which artwork was drawn.
    pub art_direction: Direction,
    /// Mirror pictures when they face against the reading direction.
    pub mirror_art: bool,
    /// Default space between rows.
    pub row_gutter: f64,
    /// Default space between columns.
    pub column_gutter: f64,
    /// Unnamed panel style.
    pub panel: PanelStyle,
    /// Explicit styles with defaults inherited.
    pub styles: BTreeMap<Arc<str>, PanelStyle>,
    /// Named palette colours.
    pub palette: BTreeMap<Arc<str>, Arc<str>>,
    /// Frame appearance of callout styles.
    pub boxes: BTreeMap<Arc<str>, PanelStyle>,
}

impl FrameLayout {
    /// Resolve the physical page from an existing document style.
    pub fn from_page(styles: &Styles, index: usize) -> Result<Self> {
        Self::page(&styles.settings, &styles.locale, styles.page.dpi, Paper::from_page(&styles.page, index))
    }

    /// Apply viewer sizing and comic frame margins to a physical page.
    pub fn page(config: &Value, locale: &str, dpi: f64, mut paper: Paper) -> Result<Self> {
        let c = &config["comics"];
        let leaf = viewer(&c["viewerLeaf"], paper.trim, dpi);
        if let Some(v) = leaf {
            paper = Paper { trim: v.bounds, bleed: v.bounds, content: v.content, mirror: false };
        }
        let dpi = leaf.map_or(dpi, |v| v.dpi);
        let m = &c["frame"]["margins"];
        if m.is_object() {
            paper.content = inner(paper.trim, margins(m, dpi, paper.mirror));
        }
        let mut layout = Self::fixed(config, locale, dpi, paper)?;
        layout.leaf = leaf;
        Ok(layout)
    }

    /// Resolve settings for a fixed frame. Use [Paper::slot] for an
    /// embedded strip, without the publication's outer margins.
    pub fn fixed(config: &Value, locale: &str, dpi: f64, paper: Paper) -> Result<Self> {
        if !dpi.is_finite()
            || dpi <= 0.
            || dpi > 1e7
            || !paper.trim.is_valid()
            || !paper.content.is_valid()
            || !paper.bleed.is_valid()
        {
            return Err(Error::Layout("invalid comic frame or resolution".into()));
        }
        let c = &config["comics"];
        let art_direction = if c["artDirection"] == "rtl" { Direction::Rtl } else { Direction::Ltr };
        let direction = match c["readingDirection"].as_str() {
            Some("ltr") => Direction::Ltr,
            Some("rtl") => Direction::Rtl,
            _ => Direction::reading(
                locale,
                config["direction"] == "rtl",
                config["layout"]["writingMode"] == "vertical-rl",
                art_direction,
            ),
        };
        let panel = PanelStyle::resolve(
            &c["panel"],
            dpi,
            &PanelStyle {
                width: 1. / 72. * dpi,
                radius: 0.,
                ink: "#000000".into(),
                background: "#ffffff".into(),
                stroke: BorderStyle::Solid,
                fit: Fit::Cover,
                bleed: false,
            },
        );
        let mut styles = BTreeMap::new();
        let palette = palette(config);
        // A viewer leaf can change the DPI. Resolve the body em at
        // this sheet's scale, also for directly constructed layouts.
        let base = dpi * 8. / 72.;
        let em = dim(&config["bodyText"]["fontSize"], dpi, base, base).max(0.);
        let mut boxes = BTreeMap::new();
        for v in c["panelStyles"].as_array().into_iter().flatten() {
            if let Some(id) = v["id"].as_str().filter(|v| !v.is_empty()) {
                styles.entry(id.into()).or_insert_with(|| PanelStyle::resolve(v, dpi, &panel));
            }
        }
        for v in config["calloutStyles"].as_array().into_iter().flatten() {
            if let Some(id) = v["id"].as_str().filter(|v| !v.is_empty()) {
                boxes.entry(id.into()).or_insert_with(|| PanelStyle::callout(v, dpi, em));
            }
        }
        Ok(Self {
            frame: paper.content,
            trim: paper.trim,
            bleed: paper.bleed,
            leaf: None,
            dpi,
            direction,
            art_direction,
            mirror_art: c["mirrorArt"] == true,
            row_gutter: dim(&c["gutter"]["horizontal"], dpi, 1., 4. / 25.4 * dpi),
            column_gutter: dim(&c["gutter"]["vertical"], dpi, 1., 2. / 25.4 * dpi),
            panel,
            styles,
            palette,
            boxes,
        })
    }

    pub(super) fn gutters(&self, p: &Properties) -> Result<(f64, f64)> {
        let mut parts = p.get("gutter").unwrap_or_default().split(space).filter(|s| !s.is_empty());
        let a = parts.next().and_then(Dimension::parse);
        let b = parts.next().and_then(Dimension::parse).or(a);
        Ok((
            a.map(|n| n.pixels(self.dpi)).transpose()?.unwrap_or(self.row_gutter),
            b.map(|n| n.pixels(self.dpi)).transpose()?.unwrap_or(self.column_gutter),
        ))
    }
    pub(super) fn style(&self, page: &Properties, p: Option<&Properties>) -> &PanelStyle {
        let name = p
            .filter(|v| v.values.get("style").is_some_and(|s| !s.is_empty()))
            .and_then(|v| v.get("style"))
            .or_else(|| page.get("style"));
        name.and_then(|id| self.styles.get(id)).unwrap_or(&self.panel)
    }
}

pub(super) fn bleed(page: &Properties, p: Option<&Properties>, style: &PanelStyle, direction: Direction) -> Edges {
    if let Some(raw) = p.and_then(|v| v.get("bleed")) {
        let value = raw.to_ascii_lowercase();
        return match value.as_str() {
            "" | "true" | "all" => Edges::ALL,
            "false" | "none" | "no" => Edges::NONE,
            sides => sides.split(|c| space(c) || c == ',').filter_map(|s| direction.edge(s)).collect(),
        };
    }
    if page.enabled("bleed") == Some(true) || style.bleed { Edges::ALL } else { Edges::NONE }
}
