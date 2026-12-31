//! Diagrams and charts written as Mermaid, Graphviz DOT, D2 or PlantUML,
//! drawn as SVG in the fonts, sizes and colours of a book.
//!
//! A source is read into one model, laid out and painted. Nothing here
//! opens a file, knows a font or keeps a state: the host measures the words
//! and the same source always gives the same drawing.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod alt;
mod d2;
mod dot;
mod drawing;
mod layout;
mod locale;
mod mermaid;
mod model;
mod paint;
mod pattern;
mod plantuml;
mod style;
#[cfg(test)]
mod tests;
mod text;

pub use drawing::DrawingItems;
pub use model::Kind;
pub use style::Book;
pub use text::{Face, Measure};

use model::{Model, Reading};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap};
use style::{SourceStyles, Style, mermaid_theme};

/// The language a diagram is written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Format {
    #[default]
    Mermaid,
    Dot,
    D2,
    PlantUml,
}

impl Format {
    /// Read `mermaid`, `dot`, `d2` or `plantuml`.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "mermaid" => Self::Mermaid,
            "dot" => Self::Dot,
            "d2" => Self::D2,
            "plantuml" => Self::PlantUml,
            _ => return None,
        })
    }
    /// The word that [Self::parse] reads.
    pub fn key(self) -> &'static str {
        match self {
            Self::Mermaid => "mermaid",
            Self::Dot => "dot",
            Self::D2 => "d2",
            Self::PlantUml => "plantuml",
        }
    }
    /// The name of the language as a notice prints it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Mermaid => "Mermaid",
            Self::Dot => "Graphviz DOT",
            Self::D2 => "D2",
            Self::PlantUml => "PlantUML",
        }
    }
}

/// What is wrong with a diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Problem {
    /// A line, or the whole source, could not be read.
    SyntaxError,
    /// A type that is known but not drawn.
    TypeUnsupported,
    /// Colours of the source gave way to the style of the book.
    StyleIgnored,
    /// A class without a look in the settings.
    UnknownClass,
    /// A theme that does not exist.
    UnknownTheme,
    /// A chart without values.
    ChartDataMissing,
    /// A layout hint for a node that is gone.
    StaleHint,
}

impl Problem {
    /// Name used by the public notices.
    pub fn name(self) -> &'static str {
        match self {
            Self::SyntaxError => "syntaxError",
            Self::TypeUnsupported => "typeUnsupported",
            Self::StyleIgnored => "styleIgnored",
            Self::UnknownClass => "unknownClass",
            Self::UnknownTheme => "unknownTheme",
            Self::ChartDataMissing => "chartDataMissing",
            Self::StaleHint => "staleHint",
        }
    }
}

/// A problem met while a diagram is read or drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// What is wrong.
    pub problem: Problem,
    /// The class, theme or type it is about.
    pub name: Option<String>,
    /// Line of the source, counted from 1.
    pub line: Option<usize>,
    /// The words that could not be read.
    pub text: Option<String>,
}

impl Notice {
    pub(crate) fn new(problem: Problem) -> Self {
        Self { problem, name: None, line: None, text: None }
    }
    pub(crate) fn named(problem: Problem, name: impl Into<String>) -> Self {
        Self { name: Some(name.into()), ..Self::new(problem) }
    }
}

/// A node of a drawn graph, in the pixels of the drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeBox {
    /// Name of the node in its source.
    pub id: String,
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
    /// Its words on one line.
    pub label: String,
    /// A safe address or a fragment.
    pub link: Option<String>,
    /// Words shown when the pointer rests on it.
    pub tooltip: Option<String>,
    /// Window that the link opens in.
    pub target: Option<String>,
}

/// What a diagram is drawn with.
pub struct Options<'a> {
    /// The `diagrams` settings as written.
    pub settings: &'a Value,
    /// The `diagramThemes` of the book.
    pub themes: &'a Value,
    /// Faces and colours of the book.
    pub book: &'a Book,
    /// Theme picked by the diagram itself.
    pub theme: Option<&'a str>,
    /// Width of the column. Charts are drawn at it.
    pub width: f64,
    /// Language of the document.
    pub language: &'a str,
    /// Nodes moved by hand, in ems of their labels.
    pub nudge: &'a BTreeMap<String, (f64, f64)>,
    /// Measures words in the fonts of the book.
    pub measure: &'a Measure<'a>,
}

/// A diagram drawn at the size that its fonts give it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Render {
    /// One SVG document. Empty when the source could not be read.
    pub svg: String,
    /// Width in pixels.
    pub width: f64,
    /// Height in pixels.
    pub height: f64,
    /// What was drawn, `None` when the source could not be read.
    pub kind: Option<Kind>,
    /// Alternative text written in the source or made from the model.
    pub alt: String,
    /// How its parts connect, for screen readers.
    pub description: String,
    /// Problems in the order they were met.
    pub notices: Vec<Notice>,
    /// Thinnest stroke in pixels, 0 without any.
    pub min_stroke: f64,
    /// Smallest words in pixels, 0 without any.
    pub min_text: f64,
    /// Nodes of a graph.
    pub nodes: Vec<NodeBox>,
    /// Messages and notes of a sequence, grouped as `data-pt-step`.
    pub steps: usize,
    /// Size of the labels of a graph, the unit of its layout hints.
    pub em: f64,
}

/// What every painter needs.
pub(crate) struct Context<'a> {
    capture: bool,
    pub style: Style,
    pub measure: &'a Measure<'a>,
    pub class_defs: &'a model::ClassDefs,
    pub notices: RefCell<Vec<Notice>>,
    pub nudge: &'a BTreeMap<String, (f64, f64)>,
    /// Width that charts are drawn at.
    pub width: f64,
    pub language: &'a str,
}

impl Context<'_> {
    /// Report a problem once for each name.
    pub fn warn_once(&self, notice: Notice) {
        let mut all = self.notices.borrow_mut();
        if !all.iter().any(|n| n.problem == notice.problem && n.name == notice.name) {
            all.push(notice);
        }
    }
}

/// What a painter gives back.
pub(crate) struct Painted {
    pub drawing: drawing::Drawing,
    pub width: f64,
    pub height: f64,
    pub nodes: Vec<NodeBox>,
    pub steps: usize,
}

/// Return the editable diagram model in the Postext interchange format.
/// A source error is a regular reply with `ok: false` and an optional
/// one-based line number. No drawing or font measurement is performed.
pub fn parse_exchange(source: &str, format: Format) -> serde_json::Result<Value> {
    match read(source, format) {
        Ok(parsed) => {
            let mut diagram = serde_json::to_value(&parsed)?;
            diagram["model"]["kind"] = parsed.model.kind().name().into();
            let mut out = serde_json::json!({"ok":true});
            out["diagram"] = diagram;
            Ok(out)
        }
        Err(failure) => {
            let reason = match failure.reason {
                model::Reason::Empty => "empty",
                model::Reason::Unknown => "unknown",
                model::Reason::Unsupported => "unsupported",
            };
            let mut out = serde_json::json!({"ok":false,"error":reason});
            if let Some(name) = failure.name {
                out["type"] = name.into();
            }
            if let Some(line) = failure.line {
                out["line"] = line.into();
            }
            Ok(out)
        }
    }
}

pub(crate) fn read(source: &str, format: Format) -> Reading {
    match format {
        Format::Mermaid => mermaid::parse(source),
        Format::Dot => dot::parse(source),
        Format::D2 => d2::parse(source),
        Format::PlantUml => plantuml::parse(source),
    }
}

/// The variables of a Mermaid theme laid over the style.
fn apply_variables(style: &mut Style, vars: &BTreeMap<String, String>) {
    let v = |k: &str| vars.get(k).filter(|s| !s.is_empty()).cloned();
    if let Some(c) = v("primaryColor") {
        style.node.paint.fill = Some(c);
    }
    if let Some(c) = v("primaryBorderColor") {
        style.node.paint.stroke = c;
    }
    if let Some(c) = v("primaryTextColor") {
        style.node.paint.text = c.clone();
        style.text = c;
    }
    if let Some(c) = v("lineColor") {
        style.edge.color = c;
    }
    if let Some(c) = v("textColor") {
        style.edge.text = c.clone();
        style.text = c;
    }
    if let Some(c) = vars.get("clusterBkg").or(vars.get("secondaryColor")).filter(|s| !s.is_empty()) {
        style.group.paint.fill = Some(c.clone());
    }
    if let Some(c) = v("clusterBorder") {
        style.group.paint.stroke = c;
    }
    if let Some(c) = v("noteBkgColor") {
        style.note.fill = Some(c);
    }
    if let Some(c) = v("noteBorderColor") {
        style.note.stroke = c;
    }
    if let Some(c) = v("edgeLabelBackground") {
        style.edge.label_background = Some(c);
    }
    if let Some(c) = v("background") {
        style.background = Some(c);
    }
    if let Some(list) = v("fontFamily") {
        let first = list.split(',').next().unwrap_or_default().replace(['"', '\''], "");
        style.font.family = text::trim(&first).into();
    }
    let slice = |k: &str| k.strip_prefix("pie").filter(|n| n.bytes().all(|b| b.is_ascii_digit()))?.parse::<u32>().ok();
    let mut pie: Vec<_> = vars.iter().filter_map(|(k, c)| Some((slice(k)?, c.clone()))).collect();
    pie.sort_by_key(|(n, _)| *n);
    if !pie.is_empty() {
        style.palette = pie.into_iter().map(|(_, c)| c).collect();
    }
}

/// Read a source, lay it out and draw it.
pub fn render(source: &str, format: Format, options: &Options<'_>) -> Render {
    render_into(source, format, options, None)
}

/// As [render], also returning the paths and text in drawing order.
/// The text positions and stroke widths retain their full precision,
/// even though the SVG writes lengths to two decimal places.
pub fn render_with_items(source: &str, format: Format, options: &Options<'_>) -> (Render, DrawingItems) {
    let mut items = DrawingItems::default();
    let result = render_into(source, format, options, Some(&mut items));
    (result, items)
}

fn render_into(source: &str, format: Format, options: &Options<'_>, items: Option<&mut DrawingItems>) -> Render {
    let parsed = match read(source, format) {
        Ok(parsed) => parsed,
        Err(failure) => {
            let problem = if failure.reason == model::Reason::Unsupported {
                Problem::TypeUnsupported
            } else {
                Problem::SyntaxError
            };
            let notice = Notice { name: failure.name, line: failure.line, ..Notice::new(problem) };
            return Render { notices: vec![notice], ..Render::default() };
        }
    };
    draw(&parsed, options, items)
}

fn draw(parsed: &model::Parsed, options: &Options<'_>, items: Option<&mut DrawingItems>) -> Render {
    let mut notices: Vec<Notice> = parsed
        .skipped
        .iter()
        .take(8)
        .map(|s| Notice {
            line: Some(s.line),
            text: Some(text::first_units(&s.text, 80).into()),
            ..Notice::new(Problem::SyntaxError)
        })
        .collect();
    // A theme named in the source is honoured under the looks of Mermaid.
    // Elsewhere the theme of the book stands.
    let usual = options.settings["theme"].as_str().filter(|t| !t.is_empty()).unwrap_or("book");
    let asked = options.theme.filter(|t| !t.is_empty());
    let mut theme = asked;
    let init = parsed.init.as_ref();
    if let Some(name) = init.and_then(|i| i.theme.as_deref())
        && let Some(own) = mermaid_theme(name)
    {
        if asked.map_or(usual, |t| mermaid_theme(t).unwrap_or(t)).starts_with("mermaid-") {
            theme = Some(own);
        } else {
            notices.push(Notice::named(Problem::StyleIgnored, format!("theme {name}")));
        }
    }
    if let Some(asked) = asked
        && mermaid_theme(asked).is_none()
        && asked != usual
        && !style::known(asked, options.themes)
    {
        notices.push(Notice::named(Problem::UnknownTheme, asked));
    }
    let kind = parsed.model.kind();
    let mut style = Style::new(options.settings, options.themes, options.book, kind.name(), theme);
    if let Some(vars) = init.and_then(|i| i.theme_variables.as_ref()).filter(|v| !v.is_empty()) {
        match style.source_styles {
            SourceStyles::Honour => apply_variables(&mut style, vars),
            SourceStyles::Classes => notices.push(Notice::named(Problem::StyleIgnored, "themeVariables")),
            SourceStyles::Ignore => {}
        }
    }
    if style.source_styles != SourceStyles::Ignore {
        for name in parsed.ignored_styles.iter().flatten() {
            notices.push(Notice::named(Problem::StyleIgnored, name));
        }
    }
    let em = style.font.size;
    let ctx = Context {
        capture: items.is_some(),
        style,
        measure: options.measure,
        class_defs: &parsed.class_defs,
        notices: RefCell::new(notices),
        nudge: options.nudge,
        width: options.width.max(120.),
        language: options.language,
    };
    let title = parsed.title.as_deref().filter(|t| !t.is_empty());
    let graph = matches!(parsed.model, Model::Graph(_));
    let mut out = match &parsed.model {
        Model::Graph(m) => paint::graph::paint(m, &ctx, title),
        Model::Sequence(m) => paint::sequence::paint(m, &ctx, title),
        Model::Pie(m) => paint::charts::pie(m, &ctx),
        Model::XyChart(m) => paint::charts::xy(m, &ctx),
        Model::Quadrant(m) => paint::charts::quadrant(m, &ctx),
        Model::Gantt(m) => paint::gantt::paint(m, &ctx, title),
        Model::Timeline(m) => paint::timeline::paint(m, &ctx, title),
        Model::Mindmap(m) => paint::mindmap::paint(m, &ctx, title),
        Model::GitGraph(m) => paint::gitgraph::paint(m, &ctx, title),
        Model::Journey(m) => paint::journey::paint(m, &ctx, title),
    };
    let mut notices = ctx.notices.into_inner();
    if !graph {
        notices.extend(options.nudge.keys().map(|id| Notice::named(Problem::StaleHint, id)));
    }
    let (made, description) = alt::describe(&parsed.model, options.language, title);
    let said: Vec<&str> = [&parsed.acc_title, &parsed.acc_descr].into_iter().flatten().map(String::as_str).collect();
    let alt = if said.is_empty() { made } else { said.join(". ") };
    let name = parsed.acc_title.as_deref().unwrap_or(&alt);
    let least = least_stroke(options, out.width);
    if let Some(items) = items {
        *items = out.drawing.take_items(least);
    }
    let document = out.drawing.finish(out.width, out.height, name, &description, least);
    Render {
        svg: document.svg,
        width: out.width,
        height: out.height,
        kind: Some(kind),
        alt,
        description,
        notices,
        min_stroke: document.min_stroke,
        min_text: document.min_text,
        em: if out.nodes.is_empty() { 0. } else { em },
        nodes: out.nodes,
        steps: out.steps,
    }
}

/// The thinnest stroke that still prints once a drawing this wide is scaled
/// down to its column.
fn least_stroke(options: &Options<'_>, width: f64) -> f64 {
    let settings = options.settings;
    let column = settings["fit"].as_str().is_none_or(|f| f == "column");
    if settings["print"]["thickenStrokes"] == false || !column || width <= options.width || options.width <= 0. {
        return 0.;
    }
    options.book.printable(&settings["print"]["minStrokeWidth"], 0.25) / (options.width / width)
}
