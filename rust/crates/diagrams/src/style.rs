//! The look of a diagram: the chain of its theme, the settings of the book
//! and those of its kind laid over one another, with colours read against
//! the book and lengths in pixels.
use crate::{pattern::re, text::round};
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock},
};

/// The settings a layer of style may hold.
const GROUPS: [&str; 6] = ["font", "node", "edge", "group", "note", "spacing"];

static THEMES: LazyLock<Vec<Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("themes.json")).expect("embedded themes"));

/// What the look of a diagram takes from the book.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    /// Pixels in an inch.
    pub dpi: f64,
    /// Family of the body text.
    pub body: Arc<str>,
    /// Size of the body text in pixels.
    pub size: f64,
    /// Family of code listings.
    pub mono: Arc<str>,
    /// Colour of the body text as `#rrggbb`.
    pub text: Arc<str>,
    /// Colour of `@ink` as `#rrggbb`.
    pub ink: Arc<str>,
    /// Turn every colour into a tint of this one.
    pub single_ink: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fonts {
    pub family: Arc<str>,
    pub size: f64,
    pub label_size: f64,
    pub title_size: f64,
    pub weight: u16,
    pub title_weight: u16,
}

/// The paint of a node, a group or a note.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BoxPaint {
    pub fill: Option<String>,
    pub stroke: String,
    pub stroke_width: f64,
    pub text: String,
    pub dash: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Routing {
    Orthogonal,
    Spline,
    Straight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArrowHead {
    Filled,
    Open,
    Line,
}

/// What colours written in the source do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceStyles {
    Classes,
    Ignore,
    Honour,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NodeStyle {
    pub paint: BoxPaint,
    pub radius: f64,
    pub pad_x: f64,
    pub pad_y: f64,
    pub max_width: f64,
    pub shadow: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EdgeStyle {
    pub color: String,
    pub width: f64,
    pub routing: Routing,
    pub corner_radius: f64,
    pub arrow_head: ArrowHead,
    pub cap_size: f64,
    pub label_background: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GroupStyle {
    pub paint: BoxPaint,
    pub padding: f64,
    pub radius: f64,
    /// The title stands in the centre, instead of at the left.
    pub centered: bool,
}

/// The look that a class gives to its nodes and edges. What is not set
/// stays as it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ClassStyle {
    pub node: Option<ClassNode>,
    pub edge: Option<ClassEdge>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ClassNode {
    /// `Some(None)` is a node without a fill.
    pub fill: Option<Option<String>>,
    pub stroke: Option<String>,
    pub stroke_width: Option<f64>,
    pub text: Option<String>,
    pub dash: Option<bool>,
    pub font_weight: Option<u16>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ClassEdge {
    pub color: Option<String>,
    pub width: Option<f64>,
    pub dash: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Style {
    pub font: Fonts,
    pub text: String,
    pub background: Option<String>,
    pub node: NodeStyle,
    pub edge: EdgeStyle,
    pub group: GroupStyle,
    pub note: BoxPaint,
    /// Room between nodes of a rank and between ranks.
    pub node_gap: f64,
    pub rank_gap: f64,
    pub palette: Vec<String>,
    pub sketch: bool,
    /// Colour and step of the grid behind the diagram.
    pub grid: Option<(String, f64)>,
    pub classes: BTreeMap<String, ClassStyle>,
    pub source_styles: SourceStyles,
}

/// A theme of Mermaid by the name that its directive gives it.
pub(crate) fn mermaid_theme(name: &str) -> Option<&'static str> {
    Some(match name {
        "default" => "mermaid-default",
        "neutral" => "mermaid-neutral",
        "dark" => "mermaid-dark",
        "forest" => "mermaid-forest",
        "base" => "mermaid-base",
        _ => return None,
    })
}

fn lay(under: &mut Map<String, Value>, over: &Map<String, Value>) {
    for (key, value) in over.iter().filter(|(_, v)| !v.is_null()) {
        under.insert(key.clone(), value.clone());
    }
}

/// Lay a layer of style over another, setting by setting.
fn lay_layer(under: &mut Map<String, Value>, over: &Value) {
    for group in GROUPS {
        if let Some(over) = over[group].as_object() {
            let own = under.entry(group).or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(own) = own {
                lay(own, over);
            }
        }
    }
    for key in ["textColor", "background", "palette"] {
        let value = &over[key];
        if !value.is_null() && value.as_array().is_none_or(|a| !a.is_empty()) {
            under.insert(key.into(), value.clone());
        }
    }
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// Whether a theme is built in or belongs to the book.
pub(crate) fn known(id: &str, themes: &Value) -> bool {
    THEMES.iter().chain(list(themes)).any(|t| t["id"] == id)
}

/// Colours of the settings carry their value in `hex`. Those of the built-in
/// themes are the value.
fn hex(v: &Value) -> Option<&str> {
    v.as_str().or_else(|| v["hex"].as_str())
}

/// `ink` laid over paper at a share between 0 and 1.
pub(crate) fn tint(ink: &str, share: f64) -> String {
    let Some([r, g, b]) = rgb(ink.trim()) else { return ink.into() };
    let share = share.clamp(0., 1.);
    let of = |c: u8| round(255. - (255. - f64::from(c)) * share) as u8;
    format!("#{:02x}{:02x}{:02x}", of(r), of(g), of(b))
}

/// The channels of `rrggbb`, with or without its sign.
pub(crate) fn rgb(s: &str) -> Option<[u8; 3]> {
    let m = re!("^#?([0-9a-f]{6})$", "i").find(s)?;
    let n = u32::from_str_radix(m.at(1), 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

impl Book {
    /// A limit of the press in pixels, `points` when it is not set.
    pub(crate) fn printable(&self, limit: &Value, points: f64) -> f64 {
        self.length(limit, self.dpi, points / 72. * self.dpi)
    }
    fn color(&self, value: Option<&str>, otherwise: &str) -> String {
        let value = value.unwrap_or(otherwise);
        let hex = match value {
            "@text" => self.text.to_string(),
            "@paper" => "#ffffff".into(),
            "@ink" => self.ink.to_string(),
            v => match v.strip_prefix("@ink:") {
                Some(share) => tint(&self.ink, share.parse().unwrap_or(0.) / 100.),
                None => v.to_owned(),
            },
        };
        match &self.single_ink {
            Some(ink) if hex != "none" => single_ink(&hex, ink).unwrap_or(hex),
            _ => hex,
        }
    }
    fn fill(&self, value: Option<&str>, otherwise: &str) -> Option<String> {
        Some(self.color(value, otherwise)).filter(|c| c != "none")
    }
    fn length(&self, v: &Value, base: f64, otherwise: f64) -> f64 {
        let Some(n) = v["value"].as_f64() else { return otherwise };
        let px = match v["unit"].as_str().unwrap_or("px") {
            "px" => n,
            "pt" => n / 72. * self.dpi,
            "in" => n * self.dpi,
            "cm" => n / 2.54 * self.dpi,
            "mm" => n / 25.4 * self.dpi,
            _ => n * base,
        };
        if px.is_finite() && px >= 0. { px } else { otherwise }
    }
}

/// The tint of `ink` as dark as a colour is.
fn single_ink(hex: &str, ink: &str) -> Option<String> {
    let short = |s: &str| {
        let s = s.trim_start_matches('#');
        let wide = s.len() < 6 && s.is_ascii();
        rgb(&if wide { s.chars().take(3).flat_map(|c| [c, c]).collect() } else { s.get(..6)?.to_owned() })
    };
    let ([r, g, b], ink) = (short(hex)?, short(ink)?);
    let light = (0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)) / 255.;
    let strength = 1. - light;
    let of = |c: u8| round(255. + (f64::from(c) - 255.) * strength).clamp(0., 255.) as u8;
    Some(format!("#{:02x}{:02x}{:02x}", of(ink[0]), of(ink[1]), of(ink[2])))
}

/// A theme and those it starts from, the book's own first of all.
struct Chain<'a> {
    themes: Vec<&'a Value>,
}

impl<'a> Chain<'a> {
    fn of(id: &str, own: &'a [Value]) -> Self {
        // A theme of the book stands for the built-in one of its name.
        let find = |id: &str| own.iter().chain(THEMES.iter()).find(|t| t["id"] == id);
        let root = find("book").expect("the built-in theme");
        let mut themes = Vec::new();
        let mut next = Some(find(id).unwrap_or(root));
        while let Some(theme) = next.filter(|_| themes.len() < 16) {
            themes.push(theme);
            let builtin = THEMES.iter().any(|t| std::ptr::eq(t, theme));
            let base = theme["extends"].as_str().or((!builtin).then_some("book"));
            next = base.filter(|b| theme["id"] != **b).and_then(find);
        }
        if themes.last().is_some_and(|t| t["id"] != "book") {
            themes.push(root);
        }
        themes.reverse();
        Self { themes }
    }
    fn last(&self, key: &str) -> &'a Value {
        self.themes.iter().rev().map(|t| &t[key]).find(|v| !v.is_null()).unwrap_or(&Value::Null)
    }
}

impl Style {
    /// The look of a diagram of `kind` under `settings`, which are the ones
    /// of `diagrams`, in `theme` or else in the theme of the book.
    pub fn new(settings: &Value, themes: &Value, book: &Book, kind: &str, theme: Option<&str>) -> Self {
        let usual = settings["theme"].as_str().filter(|t| !t.is_empty()).unwrap_or("book");
        let id = theme.map_or(usual, |t| mermaid_theme(t).unwrap_or(t));
        let own = id == usual || theme.is_none();
        let chain = Chain::of(id, list(themes));
        let mut layer = Map::new();
        chain.themes.iter().for_each(|t| lay_layer(&mut layer, t));
        if own {
            lay_layer(&mut layer, settings);
        }
        chain.themes.iter().for_each(|t| lay_layer(&mut layer, &t["types"][kind]));
        if own {
            lay_layer(&mut layer, &settings["types"][kind]);
        }
        let layer = Value::Object(layer);

        let f = &layer["font"];
        let family = match f["family"].as_str() {
            None | Some("body") => book.body.clone(),
            Some("mono") => book.mono.clone(),
            Some(name) => name.into(),
        };
        let size = book.length(&f["size"], book.size, book.size * 0.85);
        let at = |v: &Value, otherwise: f64| book.length(v, size, otherwise);
        let weight = |v: &Value, otherwise: u16| v.as_f64().map_or(otherwise, |n| n as u16);
        let flag = |v: &Value| v.as_bool().unwrap_or(false);
        let text = book.color(hex(&layer["textColor"]), "@text");
        let (n, e, g, note) = (&layer["node"], &layer["edge"], &layer["group"], &layer["note"]);
        let stroke_width = at(&n["strokeWidth"], 0.8);
        let grid = chain.last("grid");
        let palette: Vec<_> = list(&layer["palette"]).iter().map(|c| book.color(hex(c), "@text")).collect();
        Self {
            font: Fonts {
                family,
                size,
                label_size: at(&f["labelSize"], size * 0.88),
                title_size: at(&f["titleSize"], size * 1.08),
                weight: weight(&f["weight"], 400),
                title_weight: weight(&f["titleWeight"], 600),
            },
            background: book.fill(hex(&layer["background"]), "none"),
            node: NodeStyle {
                paint: BoxPaint {
                    fill: book.fill(hex(&n["fill"]), "@paper"),
                    stroke: book.color(hex(&n["stroke"]), "@text"),
                    stroke_width,
                    text: book.color(hex(&n["textColor"]), &text),
                    dash: flag(&n["dash"]),
                },
                radius: at(&n["radius"], 3.),
                pad_x: at(&n["paddingX"], size * 0.85),
                pad_y: at(&n["paddingY"], size * 0.5),
                max_width: at(&n["maxWidth"], size * 12.),
                shadow: flag(&n["shadow"]),
            },
            edge: EdgeStyle {
                color: book.color(hex(&e["color"]), "@text"),
                width: at(&e["width"], 0.8),
                routing: match e["routing"].as_str() {
                    Some("spline") => Routing::Spline,
                    Some("straight") => Routing::Straight,
                    _ => Routing::Orthogonal,
                },
                corner_radius: at(&e["cornerRadius"], 4.),
                arrow_head: match e["arrowHead"].as_str() {
                    Some("open") => ArrowHead::Open,
                    Some("line") => ArrowHead::Line,
                    _ => ArrowHead::Filled,
                },
                cap_size: at(&e["capSize"], size * 0.5),
                label_background: book.fill(hex(&e["labelBackground"]), "@paper"),
                text: book.color(hex(&e["textColor"]), &text),
            },
            group: GroupStyle {
                paint: BoxPaint {
                    fill: book.fill(hex(&g["fill"]), "none"),
                    stroke: book.color(hex(&g["stroke"]), "#999999"),
                    stroke_width: at(&g["strokeWidth"], 0.6),
                    text: book.color(hex(&g["textColor"]), &text),
                    dash: flag(&g["dash"]),
                },
                padding: at(&g["padding"], size * 0.8),
                radius: at(&g["radius"], 2.),
                centered: g["titleAlign"] == "center",
            },
            note: BoxPaint {
                fill: book.fill(hex(&note["fill"]), "#f1efe8"),
                stroke: book.color(hex(&note["stroke"]), "#999999"),
                stroke_width,
                text: book.color(hex(&note["textColor"]), &text),
                dash: false,
            },
            node_gap: at(&layer["spacing"]["node"], size * 1.8),
            rank_gap: at(&layer["spacing"]["rank"], size * 2.6),
            palette,
            sketch: chain.last("sketch") == true,
            grid: grid.is_object().then(|| (book.color(hex(&grid["color"]), "#cccccc"), at(&grid["step"], 8.))),
            classes: classes(&chain, own.then_some(settings), book, &at, &text),
            source_styles: match settings["sourceStyles"].as_str().or(chain.last("sourceStyles").as_str()) {
                Some("ignore") => SourceStyles::Ignore,
                Some("honour") => SourceStyles::Honour,
                _ => SourceStyles::Classes,
            },
            text,
        }
    }
}

fn classes(
    chain: &Chain<'_>,
    settings: Option<&Value>,
    book: &Book,
    at: &impl Fn(&Value, f64) -> f64,
    text: &str,
) -> BTreeMap<String, ClassStyle> {
    let mut out = BTreeMap::new();
    for class in chain.themes.iter().copied().chain(settings).flat_map(|t| list(&t["classes"])) {
        let Some(id) = class["id"].as_str() else { continue };
        let length = |v: &Value| (!v.is_null()).then(|| at(v, 1.));
        let color = |v: &Value, otherwise: &str| hex(v).map(|c| book.color(Some(c), otherwise));
        let node = |n: &Value| ClassNode {
            fill: hex(&n["fill"]).map(|c| book.fill(Some(c), "none")),
            stroke: color(&n["stroke"], "@text"),
            stroke_width: length(&n["strokeWidth"]),
            text: color(&n["textColor"], text),
            dash: n["dash"].as_bool(),
            font_weight: n["fontWeight"].as_f64().map(|w| w as u16),
        };
        let edge = |e: &Value| ClassEdge {
            color: color(&e["color"], "@text"),
            width: length(&e["width"]),
            dash: e["dash"].as_bool(),
        };
        let class = ClassStyle {
            node: Some(&class["node"]).filter(|n| n.is_object()).map(node),
            edge: Some(&class["edge"]).filter(|e| e.is_object()).map(edge),
        };
        out.insert(id.into(), class);
    }
    out
}
