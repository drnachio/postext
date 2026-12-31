//! Diagrams of the catalog and of fences, drawn in the fonts of the book at
//! the size these give them and reduced to the column when they are wider.
use super::{Image, Plan};
use crate::{Color, Composer, Diagnostic, ParagraphStyle, Rect, project::Placement, style::dim, vdt::Diagram};
use postext_diagrams::{Book, Face, Format, Notice, Options, Problem, Render, render};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

/// Family, size, weight and slope.
type FaceKey = (Arc<str>, u64, u16, bool);

/// Drawings kept from one composition to the next, and what is wrong with
/// those that the current one uses.
#[derive(Default)]
pub(crate) struct Drawings {
    made: HashMap<String, Arc<Render>>,
    widths: HashMap<FaceKey, HashMap<String, f64>>,
    notices: Vec<Diagnostic>,
}

/// Enough for a large book. Past it every drawing is made again.
const MOST: usize = 2000;

impl Drawings {
    pub fn is_empty(&self) -> bool {
        self.made.is_empty()
    }

    pub fn notices(&mut self) -> std::vec::Drain<'_, Diagnostic> {
        self.notices.drain(..)
    }
}

/// A drawing at the size it is set.
pub(super) struct Drawn {
    pub info: Arc<Diagram>,
    fits: bool,
}

impl Drawn {
    /// It is made to fit the page as well as its column.
    pub fn fits_page(drawn: Option<&Self>) -> bool {
        drawn.is_some_and(|d| d.fits)
    }
}

fn book(plan: &Plan<'_>) -> Book {
    let styles = plan.styles;
    let (settings, body) = (&styles.settings, &styles.body);
    let color = |v: &Value, otherwise| Color::read(v, otherwise).hex();
    let text = body.text.color;
    let look = &settings["diagramStyle"];
    let ink: Arc<str> = color(&look["inkColor"], text).into();
    Book {
        dpi: body.dpi,
        body: body.text.family.clone(),
        size: body.text.size,
        mono: settings["codeStyle"]["fontFamily"].as_str().unwrap_or("Source Code Pro").into(),
        text: color(&settings["bodyText"]["color"], text).into(),
        single_ink: (look["singleInk"] == true).then(|| ink.clone()),
        ink,
    }
}

/// One line without hyphens, justification or spacing of its own.
fn plain(body: &ParagraphStyle, face: &Face) -> ParagraphStyle {
    let mut style = super::display_style(body);
    style.text.family = face.family.clone();
    style.text.size = face.size;
    style.text.weight = face.weight;
    style.text.italic = face.italic;
    style.text.tracking = 0.;
    style.text.word_spacing = 0.;
    style.hyphenate = false;
    style.align = crate::Alignment::Left;
    style
}

impl Composer {
    /// One natural label width for both document and standalone diagrams.
    pub(crate) fn diagram_label_width(&mut self, body: &ParagraphStyle, text: &str, face: &Face) -> f64 {
        let style = plain(body, face);
        let mut natural = |s: &str| {
            let p = self.plain(s, &style, 1e7);
            p.map_or(0., |p| p.lines.iter().map(|l| l.natural).fold(0., f64::max))
        };
        // White space at the end of a line has no width of its own.
        if text.trim().is_empty() { natural(&format!("n{text}n")) - natural("n") * 2. } else { natural(text) }
    }
}

fn draw(plan: &Plan<'_>, worker: &mut Composer, key: &Value, format: Format, width: f64) -> Arc<Render> {
    let settings = &plan.styles.settings;
    let (diagrams, themes) = (&settings["diagrams"], &settings["diagramThemes"]);
    let book = book(plan);
    let language = crate::style::text_locale(settings, plan.doc.locale());
    let name = format!("{key}{width}{language}{diagrams}{themes}{book:?}{}", worker.fonts().len());
    if let Some(found) = worker.drawings.made.get(&name) {
        return found.clone();
    }
    let nudge: BTreeMap<_, _> = key["nudge"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, at)| Some((id.clone(), (at["x"].as_f64()?, at["y"].as_f64()?))))
        .collect();
    let mut widths = std::mem::take(&mut worker.drawings.widths);
    let body = plan.styles.body.as_ref();
    let out = {
        let cell = RefCell::new((&mut *worker, &mut widths));
        let measure = |text: &str, face: &Face| {
            let (worker, widths) = &mut *cell.borrow_mut();
            let known = widths.entry((face.family.clone(), face.size.to_bits(), face.weight, face.italic)).or_default();
            if let Some(width) = known.get(text) {
                return *width;
            }
            let width = worker.diagram_label_width(body, text, face);
            known.insert(text.into(), width);
            width
        };
        let options = Options {
            settings: diagrams,
            themes,
            book: &book,
            theme: key["theme"].as_str(),
            width,
            language,
            nudge: &nudge,
            measure: &measure,
        };
        Arc::new(render(key["source"].as_str().unwrap_or_default(), format, &options))
    };
    if worker.drawings.made.len() >= MOST {
        worker.drawings.made.clear();
        widths.clear();
    }
    worker.drawings.widths = widths;
    worker.drawings.made.insert(name, out.clone());
    out
}

fn rounded(n: f64, by: f64) -> f64 {
    (n * by).round() / by
}

/// What a diagram is too small for, once it is set at `scale`.
fn sizes(styles: &crate::Styles, drawn: &Diagram, scale: f64, what: &str) -> Vec<Diagnostic> {
    let settings = &styles.settings["diagrams"];
    let dpi = styles.page.dpi;
    let limit = |key: &str, points: f64| dim(&settings["print"][key], dpi, dpi, points * dpi / 72.);
    let points = |px: f64| px * 72. / dpi;
    let least = settings["minScale"].as_f64().filter(|n| *n > 0. && *n <= 1.).unwrap_or(0.75);
    let mut out = Vec::new();
    let mut tell = |problem: &str, key: &str, value: f64, message: String| {
        out.push(Diagnostic::warning("diagram", message).with("problem", problem).with(key, value));
    };
    if scale < least {
        let scale = rounded(scale, 100.);
        tell(
            "scaled",
            "scale",
            scale,
            format!(
                "{what} is set at {}% of its size to fit its column, under diagrams.minScale. Span the page (size=page), split it, or change its direction",
                (scale * 100.).round()
            ),
        );
    }
    let (stroke, words) = (drawn.min_stroke * scale, drawn.min_text * scale);
    if stroke > 0. && stroke < limit("minStrokeWidth", 0.25) - 1e-6 {
        let size = rounded(points(stroke), 100.);
        tell(
            "hairline",
            "sizePt",
            size,
            format!(
                "{what} has strokes {size} pt thick as set, under diagrams.print.minStrokeWidth. They may not print"
            ),
        );
    }
    if words > 0. && words < limit("minTextSize", 6.) - 1e-6 {
        let size = rounded(points(words), 10.);
        tell(
            "textTooSmall",
            "sizePt",
            size,
            format!(
                "{what} has words {size} pt high as set, under diagrams.print.minTextSize. Let it stand wider or shorten its labels"
            ),
        );
    }
    out
}

/// A problem met while the diagram was read, with what it is about.
fn report(notice: &Notice, id: &str, format: Format) -> Diagnostic {
    let mut out = Diagnostic::warning("diagram", message(notice, &named(id), format));
    out = about(out, id, format.key()).with("problem", notice.problem.name());
    if let Some(name) = &notice.name {
        out = out.with("name", name.as_str());
    }
    if let Some(line) = notice.line {
        out = out.with("line", line);
    }
    match &notice.text {
        Some(text) => out.with("text", text.as_str()),
        None => out,
    }
}

fn about(d: Diagnostic, id: &str, format: &str) -> Diagnostic {
    let d = d.with("resourceId", id);
    if matches!(format, "" | "mermaid") { d } else { d.with("format", format) }
}

fn message(notice: &Notice, what: &str, format: Format) -> String {
    let language = format.name();
    let name = notice.name.as_deref().unwrap_or_default();
    match notice.problem {
        Problem::SyntaxError => match (notice.line, &notice.text) {
            (Some(line), Some(text)) => {
                format!(
                    "{what}: line {line} (\"{text}\") could not be read and was left out. Check its {language} syntax"
                )
            }
            _ => format!(
                "{what} could not be read as a diagram and prints as an empty box. Check its {language} syntax, or mark the fence {{listing}} to print it as code"
            ),
        },
        Problem::TypeUnsupported => format!(
            "{what} is a {language} {name} diagram, which is not drawn. It prints as an empty box; mark the fence {{listing}} to print it as code"
        ),
        Problem::StyleIgnored => format!(
            "{what} sets its own colours ({}), left out under diagrams.sourceStyles 'classes'. Give the class a look in diagrams.classes, or set diagrams.sourceStyles: 'honour'",
            if name.is_empty() { "style" } else { name }
        ),
        Problem::UnknownClass => {
            format!("{what} uses the class \"{name}\", which no diagrams.classes entry styles. It is drawn plain")
        }
        Problem::UnknownTheme => format!(
            "{what} asks for the theme \"{name}\", which is neither built in nor in diagramThemes. It is drawn in the theme of the book"
        ),
        Problem::ChartDataMissing => format!("{what} is a chart with no values to plot"),
        Problem::StaleHint => {
            format!("{what} keeps a layout hint for the node \"{name}\", which it no longer has. The hint is dropped")
        }
    }
}

/// A diagram as the picture that it draws at `width`, with its size, its
/// words for a screen reader and the side it stands at.
pub(super) fn example<'a>(
    plan: &Plan<'_>,
    worker: &mut Composer,
    spec: &'a Value,
    kind: Option<&Value>,
    width: f64,
) -> (Cow<'a, Value>, Option<Drawn>) {
    if spec["kind"] != "diagram" {
        return (Cow::Borrowed(spec), None);
    }
    let (source, settings) = (&spec["diagram"], &plan.styles.settings["diagrams"]);
    let format = source["format"].as_str().and_then(Format::parse).unwrap_or_default();
    let drawn = draw(plan, worker, source, format, width.max(40.));
    let id = spec["id"].as_str().unwrap_or_default();
    let notices: Vec<_> = drawn.notices.iter().map(|n| report(n, id, format)).collect();
    let mut entry = spec.clone();
    let fits = settings["fit"].as_str().is_none_or(|f| f == "column");
    let mut info = Diagram { kind: drawn.kind.map(|k| k.name()), format: format.key(), ..Diagram::default() };
    if drawn.width > 0. && drawn.height > 0. {
        let scale = if fits && drawn.width > width { width / drawn.width } else { 1. };
        entry["svg"] = drawn.svg.as_str().into();
        entry["width"] = json!(drawn.width * scale);
        entry["height"] = json!(drawn.height * scale);
        info.description = drawn.description.as_str().into();
        info.width = drawn.width;
        info.em = drawn.em;
        info.min_stroke = drawn.min_stroke;
        info.min_text = drawn.min_text;
        let area = |n: &postext_diagrams::NodeBox| {
            Rect::new(n.x / drawn.width, n.y / drawn.height, n.width / drawn.width, n.height / drawn.height)
        };
        info.nodes = drawn
            .nodes
            .iter()
            .map(|n| crate::vdt::DiagramNode {
                id: n.id.as_str().into(),
                area: area(n),
                label: n.label.as_str().into(),
                link: n.link.as_deref().map(Into::into),
                tooltip: n.tooltip.as_deref().map(Into::into),
                target: n.target.as_deref().map(Into::into),
            })
            .collect();
        let shown = source["reveal"].as_str().map_or(settings["stepReveal"] == true, |r| r == "steps");
        info.steps = drawn.steps;
        info.reveal = shown && drawn.steps > 1;
    } else {
        // Nothing to draw. A pale room says so.
        let height = (plan.styles.body.text.size * 3.).max(24.);
        entry["svg"] = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\"><rect width=\"100%\" height=\"100%\" fill=\"#a0a0a0\" fill-opacity=\"0.15\"/></svg>"
        )
        .into();
        entry["width"] = json!(width);
        entry["height"] = json!(height);
    }
    let told = |v: &Value| !super::text(v).trim().is_empty();
    if !told(&entry["alt"]) && !told(&entry["altText"]) && !drawn.alt.is_empty() {
        entry["altText"] = drawn.alt.as_str().into();
    }
    if Placement::new(spec, kind).get("align").is_null() {
        entry["placement"]["align"] = settings["align"].as_str().unwrap_or("center").into();
    }
    worker.drawings.notices.extend(notices);
    (Cow::Owned(entry), Some(Drawn { info: Arc::new(info), fits }))
}

/// Tell each problem of a diagram once, at the block that sets it.
pub(in crate::layout) fn tell(
    worker: &mut Composer,
    seen: &mut HashSet<String>,
    range: Option<crate::SourceRange>,
    out: &mut Vec<Diagnostic>,
) {
    out.extend(worker.drawings.notices().filter(|d| seen.insert(d.message.clone())).map(|d| match range {
        Some(range) => d.at(range),
        None => d,
    }));
}

/// Tell what each diagram is too small for at the size it is placed.
pub(in crate::layout) fn findings(
    styles: &crate::Styles,
    pages: &[Arc<crate::Page>],
    chapters: &[Arc<crate::ParsedChapter>],
    out: &mut Vec<Diagnostic>,
) {
    let mut seen = HashSet::new();
    for page in pages {
        for (_, f) in page.reading_fragments() {
            let Some(crate::vdt::Object::Image(image)) = f.object.as_deref() else { continue };
            let Some(drawn) = image.diagram.as_ref().filter(|d| d.width > 0.) else { continue };
            if !seen.insert(&image.id) {
                continue;
            }
            let scale = image.bounds.width / drawn.width;
            let range = chapters.get(f.block.chapter).and_then(|c| c.range(f.block.index));
            for d in sizes(styles, drawn, scale, &named(&image.id)) {
                let mut d = about(d, &image.id, drawn.format);
                d.page = Some(page.index);
                d.source = range;
                out.push(d);
            }
        }
    }
}

fn named(id: &str) -> String {
    format!("the diagram \"{id}\"")
}

impl Image {
    pub(super) fn with_diagram(&mut self, drawn: Option<Drawn>) {
        self.diagram = drawn.map(|d| d.info);
    }
}
