//! One diagram drawn by itself, in the design of a book and at the size that
//! the book would give it, without its pages.
//!
//! ```
//! # #[cfg(feature = "publication")]
//! # fn show(engine: &postext_engine::Engine, book: &postext_engine::Document) -> postext_engine::Result<()> {
//! use postext_engine::{Format, diagrams::{DiagramSource, DrawOptions, SheetOptions}};
//! let source = DiagramSource::new("flow", "mermaid", "flowchart LR\n  A --> B").unwrap();
//! let drawing = engine.draw_diagram(book, &source, &DrawOptions::default())?;
//! println!("{} % of its size", drawing.scale * 100.);
//! let pdf = engine.diagram_sheet(&drawing, &SheetOptions::default())?.export(Format::Pdf)?;
//! # Ok(())
//! # }
//! ```
use crate::{
    BlockKind, Color, Document, Engine, Error, Result, Snapshot, SourceRange,
    quality::Finding,
    vdt::{Diagram, Object},
};
use postext_diagrams::Format;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

/// Parse the four diagram languages into the public editable model.
/// A missing or malformed source has `ok: false` and a reader diagnostic.
/// Does not require a document, fonts or a graphics context.
pub fn parse(source: &str, format: &str) -> Result<Value> {
    let kind = Format::parse(format).ok_or_else(|| Error::Configuration("diagram.format".into()))?;
    postext_diagrams::parse_exchange(source, kind)
        .map_err(|e| Error::Layout(format!("cannot encode the diagram model: {e}")))
}

/// The source of a diagram, with what the book says about it.
#[derive(Clone, Debug)]
pub struct DiagramSource {
    /// Name of the fence or resource. A fence without one has a name made
    /// from its source.
    pub id: Arc<str>,
    /// Place of the fence. `None` for a resource of the catalog.
    pub range: Option<SourceRange>,
    /// Line of the chapter where its source starts, from one.
    pub line: usize,
    spec: Value,
}

impl DiagramSource {
    /// A diagram outside a book, in `mermaid`, `dot`, `d2` or `plantuml`, or
    /// `None` for another language.
    pub fn new(id: impl Into<Arc<str>>, language: &str, source: &str) -> Option<Self> {
        let format = Format::parse(language)?;
        let id = id.into();
        let spec = json!({"id":&*id, "kind":"diagram", "diagram":{"format":format.key(), "source":source}});
        Some(Self { id, range: None, line: 1, spec })
    }
    /// One that a book declares.
    #[cfg(feature = "publication")]
    pub(crate) fn written(id: &str, range: Option<SourceRange>, spec: Value) -> Self {
        Self { id: id.into(), range, line: 1, spec }
    }
    /// `mermaid`, `dot`, `d2` or `plantuml`.
    pub fn format(&self) -> &'static str {
        self.spec["diagram"]["format"].as_str().and_then(Format::parse).unwrap_or_default().key()
    }
    /// Words under it in the book.
    pub fn caption(&self) -> Option<&str> {
        self.spec["caption"].as_str().map(str::trim).filter(|s| !s.is_empty())
    }
}

/// The room that a diagram is drawn for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiagramSlot {
    /// One column of text.
    Column,
    /// The whole text block.
    Page,
    /// A part of the column, from 0 to 1.
    Share(f64),
    /// A width in document pixels, no wider than the column.
    Length(f64),
}

impl DiagramSlot {
    /// `column`, `page`, `share` or `length`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Column => "column",
            Self::Page => "page",
            Self::Share(_) => "share",
            Self::Length(_) => "length",
        }
    }
}

/// Changes to a diagram for one drawing.
#[derive(Clone, Debug, Default)]
pub struct DrawOptions {
    /// Another room than the one that the source asks for.
    pub slot: Option<DiagramSlot>,
    /// Reduce a drawing wider than its room, or keep its own size, whatever
    /// `diagrams.fit` says.
    pub fit: Option<bool>,
    /// Another theme.
    pub theme: Option<String>,
    /// Nodes moved by hand, in ems of their labels, over those of the source.
    pub nudge: BTreeMap<String, (f64, f64)>,
}

/// A diagram at the size that the book gives it. Lengths are in pixels of the
/// document.
#[derive(Clone, Debug)]
pub struct DiagramDrawing {
    /// Name of its source.
    pub id: Arc<str>,
    /// The room it was drawn for.
    pub slot: DiagramSlot,
    /// Width of a column of text.
    pub column: f64,
    /// Width of the room.
    pub room: f64,
    /// Pixels per inch.
    pub dpi: f64,
    /// What there is to know about the drawing: its nodes, its thinnest stroke.
    pub info: Arc<Diagram>,
    /// Size of the drawing before it is reduced.
    pub natural: (f64, f64),
    /// Part of its size that it is set at.
    pub scale: f64,
    /// Theme that it was asked for, or that of the book.
    pub theme: Arc<str>,
    /// Nodes moved by hand.
    pub nudge: BTreeMap<String, (f64, f64)>,
    /// Its words for a screen reader.
    pub alt: Arc<str>,
    /// The drawing at its natural size, as SVG. Empty when it failed.
    pub svg: Arc<str>,
    /// Its source could not be drawn. The book has an empty box in its place.
    pub failed: bool,
    /// What is wrong with it, as the review of the book tells it.
    pub findings: Vec<Finding>,
    view: Snapshot,
}

/// The sheet around a drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SheetOptions {
    /// Room on each side, in document pixels.
    pub padding: f64,
    /// Its ground. `None` leaves it transparent.
    pub ground: Option<Color>,
}

impl DiagramDrawing {
    /// Width and height as set, without padding.
    pub fn size(&self) -> (f64, f64) {
        if self.failed {
            return (self.room, (self.room * 0.1).max(24.));
        }
        (self.natural.0 * self.scale, self.natural.1 * self.scale)
    }
    /// Colour of the paper of the book. White when it has none.
    pub fn paper(&self) -> Color {
        let paper = self.view.styles().page.background;
        if paper.a == 0 { Color::WHITE } else { paper }
    }
    /// The composition that it was measured in, with the faces of the book.
    pub fn view(&self) -> &Snapshot {
        &self.view
    }
    fn picture(&self) -> String {
        if !self.failed {
            return self.svg.to_string();
        }
        let (w, h) = self.size();
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><rect width=\"{w}\" height=\"{h}\" fill=\"#ececec\"/></svg>"
        )
    }
}

impl Document {
    /// The diagrams of the book: the fences in reading order, then the
    /// resources of the catalog that no fence stands for.
    pub fn diagrams(&self) -> Result<Vec<DiagramSource>> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for number in 0..self.chapter_count() {
            let chapter = self.parse(number)?;
            let mut text = None;
            for (index, block) in chapter.blocks().enumerate() {
                if !matches!(block.kind, BlockKind::Resource(_))
                    || block.model.as_ref().is_none_or(|m| m["kind"] != "diagram")
                {
                    continue;
                }
                let (Some(spec), Some(range)) = (self.block_resource(block), chapter.range(index)) else { continue };
                let text = text.get_or_insert_with(|| self.chapter(number).expect("parsed chapter").source.text());
                let line = text[..range.start.utf8].matches('\n').count() + 2;
                let id: Arc<str> = spec["id"].as_str().unwrap_or_default().into();
                seen.insert(id.clone());
                out.push(DiagramSource { id, range: Some(range), line, spec: spec.into_owned() });
            }
        }
        for resource in self.resources() {
            let spec = resource.metadata();
            if spec["kind"] == "diagram" && spec["diagram"].is_object() && !seen.contains(resource.id()) {
                out.push(DiagramSource { id: resource.id().into(), range: None, line: 1, spec: spec.clone() });
            }
        }
        Ok(out)
    }

    /// The book with one picture on one page and nothing else.
    fn single_picture(&self, sheet: Sheet, spec: Value) -> Self {
        let mut config = self.config().clone();
        let px = |v: f64| json!({"value":v, "unit":"px"});
        let edge = px(sheet.margin);
        for section in ["page", "layout"] {
            if !config[section].is_object() {
                config[section] = json!({});
            }
        }
        let page = &mut config["page"];
        page["sizePreset"] = "custom".into();
        page["width"] = px(sheet.width);
        page["height"] = px(sheet.height);
        page["margins"] = json!({"top":edge, "right":edge, "bottom":edge, "left":edge, "mirror":false});
        page["cutLines"] = json!({"enabled":false});
        if let Some(ground) = sheet.ground {
            let hex = if ground.a == 0 { "transparent".into() } else { ground.hex() };
            page["backgroundColor"] = json!({"hex":hex, "model":"hex"});
        }
        config["layout"]["layoutType"] = "single".into();
        config["layout"]["writingMode"] = "horizontal-tb".into();
        for section in ["header", "footer"] {
            config[section] = json!({"elements":[]});
        }
        if let Some(fit) = sheet.fit {
            if !config["diagrams"].is_object() {
                config["diagrams"] = json!({});
            }
            config["diagrams"]["fit"] = if fit { "column" } else { "natural" }.into();
        }
        self.with_only_resource(config, spec)
    }
}

struct Sheet {
    width: f64,
    height: f64,
    margin: f64,
    ground: Option<Color>,
    fit: Option<bool>,
}

/// The width that a source asks for of a room, as in the pages of a book:
/// a share, or a length in a physical unit.
fn asked(width: &Value, room: f64, dpi: f64) -> f64 {
    let share = match (width.as_f64(), width["unit"].as_str()) {
        (Some(share), _) => share,
        (None, Some("mm" | "cm" | "in" | "pt")) => crate::style::dim(width, dpi, dpi, room) / room,
        _ => 1.,
    };
    if share > 0. && share < 1. { room * share.max(0.01) } else { room }
}

fn diagram_image(view: &Snapshot) -> Option<&crate::vdt::Image> {
    view.pages().flat_map(|p| p.reading_fragments()).find_map(|(_, f)| match f.object.as_deref() {
        Some(Object::Image(image)) if image.diagram.is_some() => Some(image),
        _ => None,
    })
}

impl crate::Session {
    /// Set a diagram resource in a slot of `width` layout pixels. The
    /// drawing is the score record of the document tree. Changes neither
    /// the active document nor its revision, selection or composed pages.
    /// The caller can inspect the problems of the drawing separately
    /// from those of the book, including a failure to parse the source.
    pub fn preview_diagram(&self, mut resource: Value, width: f64, fit: bool) -> Result<Value> {
        if !width.is_finite() || width <= 0. {
            return Err(Error::Configuration("expected a positive diagram width".into()));
        }
        let model = &resource["diagram"];
        if !model["source"].is_string() || model["format"].as_str().and_then(Format::parse).is_none() {
            return Err(Error::Configuration("expected a diagram format and source".into()));
        }
        resource["id"] = "diagram".into();
        resource["kind"] = "diagram".into();
        resource["placement"] = json!({"position":"here", "align":"left"});
        let mut engine = Engine::with_fonts(self.fonts().clone());
        *engine.options_mut() = self.options.clone();
        let height = self.styles.page.content_area(0).height;
        let view = engine.set_diagram(self.document(), resource, width, height, Some(fit))?;
        let score = diagram_image(&view)
            .and_then(|image| crate::tree::diagram_score(image, view.styles()))
            .ok_or_else(|| Error::Layout("the diagram preview was not placed".into()))?;
        let mut score = Value::from(score);
        let mut warnings = Vec::new();
        for d in view.diagnostics().iter().filter(|d| d.code == "diagram") {
            if let Some(details) = d.details.as_deref() {
                let mut warning = details.clone();
                warning
                    .retain(|key, _| matches!(key.as_str(), "problem" | "line" | "text" | "name" | "scale" | "sizePt"));
                warnings.push(Value::Object(warning));
            }
        }
        score["diagram"]["warnings"] = Value::Array(warnings);
        Ok(score)
    }
}

impl Engine {
    fn set_diagram(
        &self,
        document: &Document,
        spec: Value,
        width: f64,
        height: f64,
        fit: Option<bool>,
    ) -> Result<Snapshot> {
        let sheet = Sheet { width, height, margin: 0., ground: None, fit };
        self.compose(&document.single_picture(sheet, spec))
    }
    /// Draw one diagram as the pages of `document` would have it: in its
    /// faces, colours and themes, and reduced to its room.
    pub fn draw_diagram(
        &self,
        document: &Document,
        source: &DiagramSource,
        options: &DrawOptions,
    ) -> Result<DiagramDrawing> {
        let styles = document.resolved_styles()?;
        let page = &styles.page;
        let dpi = page.dpi;
        let content = page.content_area(0);
        let column = page.frames(0, false).first().map_or(content.width, |r| r.width);
        let given = &source.spec["placement"];
        let slot =
            options.slot.unwrap_or(if given["span"] == "page" { DiagramSlot::Page } else { DiagramSlot::Column });
        let room = match slot {
            DiagramSlot::Column => asked(&given["width"], column, dpi),
            DiagramSlot::Page => asked(&given["width"], content.width, dpi),
            DiagramSlot::Share(share) => asked(&share.into(), column, dpi),
            DiagramSlot::Length(length) => asked(&(length / column).into(), column, dpi),
        };
        let mut spec = source.spec.clone();
        spec["placement"] = json!({"position":"here", "align":"left"});
        let titled = source.caption().is_some();
        if !titled {
            spec["typeId"] = "unnumbered".into();
        } else if !spec["typeId"].is_string() {
            spec["typeId"] = "figure".into();
        }
        let model = &mut spec["diagram"];
        if let Some(theme) = &options.theme {
            model["theme"] = theme.as_str().into();
        }
        if !options.nudge.is_empty() && !model["nudge"].is_object() {
            model["nudge"] = json!({});
        }
        for (id, (x, y)) in &options.nudge {
            model["nudge"][id] = json!({"x":x, "y":y});
        }
        let theme = model["theme"].as_str().or_else(|| styles.settings["diagrams"]["theme"].as_str());
        let theme: Arc<str> = theme.filter(|name| !name.is_empty()).unwrap_or("book").into();
        let nudge = model["nudge"].as_object().into_iter().flatten();
        let nudge = nudge.filter_map(|(id, at)| Some((id.clone(), (at["x"].as_f64()?, at["y"].as_f64()?)))).collect();
        let view = self.set_diagram(document, spec, room, content.height, options.fit)?;
        let image =
            diagram_image(&view).ok_or_else(|| Error::Layout(format!("the diagram {:?} was not placed", source.id)))?;
        let info = image.diagram.clone().expect("a diagram");
        let failed = info.width <= 0.;
        let scale = if failed { 1. } else { image.bounds.width / info.width };
        // Its page is not one of the book.
        let findings = view.findings().into_iter().filter(|f| f.kind() == "diagram").map(|mut f| {
            f.chapter = source.range.map(|r| r.chapter);
            if let Some(details) = f.details.as_object_mut() {
                for place in ["pageIndex", "sourceStart", "sourceEnd"] {
                    details.shift_remove(place);
                }
            }
            f
        });
        Ok(DiagramDrawing {
            id: source.id.clone(),
            slot,
            column,
            room,
            dpi,
            natural: if failed { (0., 0.) } else { (info.width, image.bounds.height / scale) },
            info,
            scale,
            theme,
            nudge,
            alt: image.alt.clone(),
            svg: if failed { "".into() } else { image.svg.clone().unwrap_or_default() },
            failed,
            findings: findings.collect(),
            view,
        })
    }

    /// The drawing on a page of its size, for the writers of pages: a PDF or
    /// a picture. The drawing is not made again.
    pub fn diagram_sheet(&self, drawing: &DiagramDrawing, options: &SheetOptions) -> Result<Snapshot> {
        if !options.padding.is_finite() || options.padding < 0. {
            return Err(Error::Configuration("the padding of a diagram is a positive length".into()));
        }
        let (width, height) = drawing.size();
        let spec = json!({
            "id":&*drawing.id, "kind":"svg", "typeId":"unnumbered", "svg":drawing.picture(), "width":width,
            "height":height, "altText":&*drawing.alt, "placement":{"position":"here", "align":"left"},
        });
        // A hair more than the drawing, which has to fit whole.
        let sheet = Sheet {
            width: width + options.padding * 2.,
            height: height + options.padding * 2. + 0.01,
            margin: options.padding,
            ground: Some(options.ground.unwrap_or(Color::CLEAR)),
            fit: None,
        };
        self.compose(&drawing.view.document().single_picture(sheet, spec))
    }
}
