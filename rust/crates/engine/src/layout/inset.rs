//! A boxed passage is one flow item but retains the measured source
//! paragraphs. Prefix depths make a cut independent of preceding pages.
mod columns;
pub(super) use columns::{Cursor, Span, length};
mod marks;
#[cfg(feature = "publication")]
pub(crate) use marks::present as icon_present;
mod nested;
mod tab;
use super::headings::boxes as designs;
use super::looks::Look;
use super::{Content, Control, Item, Plan, cuts::Rules, measure};
use crate::{
    Alignment, Block, BlockId, Color, Composer, Diagnostic, Error, Line, ParagraphStyle, PlacedLine, Rect, Result,
    Transform, WritingMode,
    markup::Text,
    paint::boxes,
    style::dim,
    vdt::{Callout, CalloutArt, Generated, GeneratedKind, LineRole, Role},
};
use serde_json::Value;
use std::{ops::Range, sync::Arc};

pub(super) fn boxed(name: &str) -> bool {
    matches!(name, "callout" | "box")
}

pub(super) struct Scope {
    id: BlockId,
    start: usize,
    style: Arc<ParagraphStyle>,
    anchor: Option<Arc<str>>,
    column_gap: f64,
    pub body: Arc<ParagraphStyle>,
    /// Text settings of the box, for the paragraph styles inside.
    pub text: Arc<Value>,
    pub lists: Value,
    pub frame: Frame,
    /// Measure of the column or the box that holds it.
    column: f64,
}

#[derive(Default, Clone)]
struct Header {
    lines: Arc<[Arc<Line>]>,
    height: f64,
    /// Space under it, which only counts with text below.
    gap: f64,
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
    Top,
}

pub(super) struct Piece<'a> {
    pub item: &'a Item,
    pub rows: Span,
    pub y: f64,
    pub depth: f64,
    pub column: usize,
    pub start: f64,
}

#[derive(Clone)]
struct Child {
    item: Item,
    rows: Range<usize>,
    before: f64,
}

/// Where a box set at page coordinates is fastened.
#[derive(Clone)]
pub(super) struct Pin {
    container: Container,
    edge: Arc<str>,
    offset: (f64, f64),
}

#[derive(Clone, Copy)]
enum Container {
    Content,
    Page,
    Bleed,
}

impl Pin {
    fn read(v: &Value, dpi: f64, em: f64) -> Self {
        let container = match v["anchor"]["to"].as_str() {
            Some("page") => Container::Page,
            Some("bleed") => Container::Bleed,
            _ => Container::Content,
        };
        let edge =
            v["anchor"]["edge"].as_str().unwrap_or("bottom-left").replace("start", "left").replace("end", "right");
        let offset = |k: &str| dim(&v["offset"][k], dpi, em, 0.);
        Self { container, edge: edge.into(), offset: (offset("x"), offset("y")) }
    }

    /// The box in the axes of the text on a page, in sheet coordinates.
    pub fn place(&self, style: &crate::PageStyle, page: usize, width: f64, depth: f64) -> Rect {
        let container = match self.container {
            Container::Content => style.content_area(page),
            Container::Page => style.trim(),
            Container::Bleed => style.bleed(),
        };
        let container = style.page_to_flow(style.trim()).bounds(container);
        super::furniture::anchor(container, &self.edge, width, depth, self.offset.0, self.offset.1)
    }

    /// A box is as wide as the text column under its middle, or as the
    /// whole page of text when that falls between two columns.
    fn measure(&self, style: &crate::PageStyle, rtl: bool) -> f64 {
        let axes = style.page_to_flow(style.trim());
        let full = axes.bounds(style.content_area(0)).width;
        let middle = self.place(style, 0, full, 0.).center().x;
        let mut columns = style.frames(0, rtl).into_iter().map(|r| axes.bounds(r));
        columns.find(|c| middle >= c.x - 0.5 && middle <= c.right() + 0.5).map_or(full, |c| c.width)
    }
}

/// The place a floated box asks for and how many columns it covers.
#[derive(Clone, Copy)]
pub(super) struct Placement {
    pub position: super::FloatPosition,
    pub columns: usize,
}

#[derive(Clone)]
pub(super) struct Frame {
    /// Last source block for a complete measured inset, including its closing fence.
    pub end: usize,
    pub style: Arc<str>,
    span: &'static str,
    placement: &'static str,
    pub inner: f64,
    pub snap_top: bool,
    /// Printed upside down about its centre.
    pub turned: bool,
    /// Its left is on the right of the page.
    mirror: bool,
    pub keep: bool,
    /// The depth of a full column of its own sheets, when it starts on
    /// those of another section.
    pub column: Option<f64>,
    /// Every object asked for above it is placed first.
    pub barrier: bool,
    /// Set in the column of floats beside the text. Whether it follows
    /// the text after it to the next page.
    pub aside: Option<bool>,
    /// Taken out of the text for the head or the foot of a column.
    pub floating: Option<Placement>,
    /// Set at page coordinates, over the text.
    pub pin: Option<Pin>,
    /// The lines beside it leave it this room.
    pub wrap: Option<Arc<super::beside::Wrap>>,
    pub refused: Option<super::beside::Refusal>,
    /// It asked for text beside it, and takes its share of the column.
    pub asked: Option<Arc<super::beside::Request>>,
    /// Drawn round the title alone. The text of the box is not printed.
    label: bool,
    /// Its design prints the text, up to this closing fence.
    pub printed: Option<usize>,
    marks: Option<Box<marks::Marks>>,
    /// Full measure of the box, with its padding.
    pub width: f64,
    minimum: usize,
    child_minimum: usize,
    rules: Rules,
    indivisible: Vec<usize>,
    left: f64,
    top: f64,
    bottom: f64,
    trailing: f64,
    first: Header,
    next: Header,
    /// Set under the last line of a piece that goes on elsewhere.
    onward: Header,
    title: Arc<Text>,
    title_origin: Option<crate::vdt::CalloutOrigin>,
    tab: Option<tab::Tab>,
    look: Look,
    stripe: Option<(Side, Color, f64)>,
    children: Vec<Child>,
    prefix: Vec<f64>,
    monotone: bool,
    branches: Vec<nested::Branch>,
    group: Option<Box<columns::Group>>,
    // A heading at any depth is drawn by its own design.
    designed: bool,
}

/// The title of a box where the box goes on.
pub(super) fn repeated(title: &str, cfg: &Value, styles: &crate::Styles) -> String {
    let usual = || crate::project::continued(&styles.settings, &styles.body.text.language).1;
    let suffix = cfg["continuedSuffix"].as_str().unwrap_or_else(usual).trim();
    let close = suffix.is_empty() || suffix.chars().next().is_some_and(crate::markup::part::wide);
    format!("{title}{}{suffix}", if close { "" } else { " " })
}

impl Frame {
    /// What the box holds, in its order.
    pub fn items(&self) -> impl Iterator<Item = &super::Item> {
        self.children.iter().map(|child| &child.item)
    }
}

pub(super) fn first_style<'a>(plan: &Plan<'a>) -> Option<&'a Value> {
    plan.styles.settings["calloutStyles"]
        .as_array()?
        .iter()
        .find(|s| s["id"].as_str().is_some_and(|id| !id.starts_with("__postext-")))
}
fn configuration(plan: &Plan<'_>, style: Option<&str>) -> (Value, Value) {
    let choice = style
        .and_then(|id| plan.styles.settings["calloutStyles"].as_array()?.iter().find(|s| s["id"] == id))
        .or_else(|| first_style(plan));
    plan.styles.callout_configuration(choice)
}

impl Scope {
    pub fn open(
        plan: &Plan<'_>,
        worker: &mut Composer,
        b: &Block,
        id: BlockId,
        // Its room, whether text can run beside it, and whether it stands in
        // the frame of a page, which gives its own measure to what it holds.
        (available, beside, framed): (f64, bool, bool),
        start: usize,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self> {
        // A box has the text of the book, not that of a section it is in.
        let plan = &Plan { styles: plan.main, ..*plan };
        let attr = |k: &str| b.attrs.get(k).map(String::as_str);
        let listing = matches!(b.kind, crate::BlockKind::Code(_));
        let (cfg, lists) = if listing {
            (crate::style::listing::frame(plan.styles), Value::Null)
        } else {
            if let Some(model) = b.model.as_ref().filter(|_| matches!(b.kind, crate::BlockKind::Begin(_))) {
                // A box made for an exercise brings its own declaration.
                plan.styles.callout_configuration(Some(model))
            } else {
                // The authored selector is type. An absent or unknown one
                // chooses the first public declaration, even if a later
                // declaration has the same id as the factory Note.
                let kind = attr("type");
                let first = first_style(plan).and_then(|s| s["id"].as_str());
                if let Some(list) = plan.doc.config()["calloutStyles"].as_array()
                    && !list.is_empty()
                    && matches!(&b.kind, crate::BlockKind::Begin(name) if name.as_ref() == "callout")
                    && let Some(requested) = kind.or_else(|| attr("style"))
                    && (if kind.is_some() {
                        !list.iter().any(|s| s["id"] == requested)
                    } else {
                        Some(requested) != first
                    })
                {
                    let mut d = Diagnostic::warning(
                        "unknownCalloutType",
                        format!("using the first callout style for {requested}"),
                    );
                    d.source = plan.chapters[id.chapter].range(id.index);
                    diagnostics.push(d);
                }
                configuration(plan, kind)
            }
        };
        let page = &plan.styles.page;
        let v = &cfg["body"];
        let mut body = if listing {
            let mut code = plan.styles.code.as_ref().clone();
            code.hyphenate &= v["hyphenation"] != false;
            code.text.bold_color = Color::read(&v["boldColor"], plan.styles.body.text.bold_color);
            code.text.italic_color = code.text.color;
            code.box_spacing(&v["paragraphSpacing"], &plan.styles.settings["bodyText"]["paragraphSpacing"]);
            code.snap = false;
            code
        } else {
            plan.styles.callout_body(v)?
        };
        body.span = false;
        let em = body.text.size;
        let px = |value: &Value| dim(value, page.dpi, em, 0.).max(0.);
        let mut style = body.clone();
        style.before = px(&cfg["marginTop"]);
        style.after = px(&cfg["marginBottom"]);
        style.snap = cfg["snapToGrid"] != false;
        let span = attr("span")
            .filter(|s| matches!(*s, "page" | "column" | "side"))
            .unwrap_or_else(|| cfg["span"].as_str().unwrap_or("column"));
        style.span = span == "page" && !framed;
        let aside = beside && span == "side" && page.has_float_side();
        let known = |v: &&str| matches!(*v, "here" | "auto" | "top" | "bottom" | "fixed");
        let placement = attr("placement").filter(known).or_else(|| cfg["placement"].as_str());
        let pin = (placement == Some("fixed") && beside && span != "side")
            .then(|| Pin::read(&cfg["fixed"], page.dpi, body.text.size));
        let position = match placement {
            Some("auto") => Some(super::FloatPosition::Auto),
            Some("top") => Some(super::FloatPosition::Top),
            Some("bottom") => Some(super::FloatPosition::Bottom),
            _ => None,
        };
        let limit = if page.has_float_side() { 1 } else { page.columns };
        let floating = position.filter(|_| beside && span != "side").map(|position| {
            let asked = attr("columns").and_then(|v| v.trim().parse::<f64>().ok()).or_else(|| cfg["columns"].as_f64());
            let columns = asked.filter(|n| n.is_finite() && *n >= 1.).map_or(1, |n| n.floor() as usize).min(limit);
            if columns > 1 && columns == limit {
                style.span = true;
            }
            Placement { position, columns: if style.span { 1 } else { columns } }
        });
        let label = cfg["width"] == "auto";
        style.span &= pin.is_none();
        let mut width = if let Some(pin) = &pin {
            pin.measure(page, plan.styles.body.rtl)
        } else if style.span {
            page.writing.measure(page.content_area(0))
        } else if aside {
            page.side_measure()
        } else if let Some(p) = floating {
            super::objects::Measure::Column(available).slot(p.columns, page.gutter)
        } else {
            available
        };
        // Lines may run beside it: then it takes its share of the column.
        let alone = beside && !style.span && !aside && pin.is_none() && !page.writing.vertical();
        let alongside = alone && span != "side" && floating.is_none_or(|p| p.columns == 1);
        let asked = if alongside { super::beside::Request::framed(attr, plan.styles) } else { None };
        let mut refused = None;
        let asked = asked.filter(|r| {
            let fits = floating.is_some() || r.fits(available, r.share(available));
            refused = (!fits).then_some(super::beside::Refusal::TooNarrow);
            fits
        });
        if let Some(asked) = &asked {
            width = asked.share(available);
            if floating.is_none() {
                // It stands level with the line that follows.
                (style.before, style.after, style.snap) = (0., asked.gap, true);
            }
        }
        let stripe = &cfg["stripe"];
        // A negative side widens the text past the frame.
        let side = |k: &str| dim(&cfg["padding"][k], page.dpi, em, 0.);
        let mut left = side("left");
        let mut top = side("top");
        let mut right = side("right");
        let mut stripe = (stripe["enabled"] == true).then(|| {
            let width = px(&stripe["width"]);
            let side = match stripe["side"].as_str() {
                Some("top") => {
                    top += width;
                    Side::Top
                }
                Some("right") => {
                    right += width;
                    Side::Right
                }
                Some(s) if s == if body.rtl == plan.styles.body.rtl { "end" } else { "start" } => {
                    right += width;
                    Side::Right
                }
                _ => {
                    left += width;
                    Side::Left
                }
            };
            (side, Color::read(&stripe["color"], Color::BLACK), width)
        });
        let seat = stripe.as_ref().and_then(|(side, _, width)| match side {
            Side::Top => None,
            Side::Left => Some((*width, true)),
            Side::Right => Some((*width, false)),
        });
        let mut marks = marks::Marks::read(plan, worker, &cfg, &body, seat)?;
        let title_gap = dim(&cfg["titleStyle"]["gap"], page.dpi, em, 0.);
        let hung = marks.as_mut().map_or(0., |m| m.title_indent(title_gap, left));
        left += marks.as_ref().map_or(0., |m| m.column);
        let beside = marks.as_ref().map_or(0., |m| m.beside);
        // The settings name sides of the flow: left is where the document's
        // lines start, so a right-to-left page turns the whole box over.
        let turned = plan.styles.body.rtl && !page.writing.vertical();
        if turned {
            std::mem::swap(&mut left, &mut right);
            if let Some((side, ..)) = &mut stripe {
                *side = match side {
                    Side::Left => Side::Right,
                    Side::Right => Side::Left,
                    Side::Top => Side::Top,
                };
            }
        }
        let mut inner = if label { 1e6 } else { (width - beside - left - right).max(1.) };
        if !inner.is_finite() {
            return Err(Error::Layout("callout has no inner measure".into()));
        }
        if turned && !label {
            // The text keeps its own start when the sides leave it no room.
            left = width - beside - right - inner;
        }
        let numbered = plan.outline.numbering.statement(id).map(|s| if s.run_in { String::new() } else { s.title() });
        // A listing whose style has a tab wears its title there, unless the
        // fence gives a label of its own.
        let tabbed = listing && cfg["label"].is_object();
        let title = if tabbed { None } else { attr("title") };
        let title = numbered.as_deref().or(title).or_else(|| cfg["title"].as_str()).unwrap_or("");
        let title_origin = if !tabbed && attr("title").is_some() && !title.trim().is_empty() {
            tab::origin(plan, id, "title", numbered.is_none())?
        } else {
            None
        };
        let key = if tabbed && attr("label").is_none() { "title" } else { "label" };
        let tab = tab::Tab::measure(plan, worker, id, &cfg["label"], (key, attr(key).unwrap_or("")), em, diagnostics)?;
        let t = &cfg["titleStyle"];
        let mut ts = body.overlay(t, page)?;
        let title_indent = dim(&t["indent"], page.dpi, ts.text.size, 0.).max(hung);
        ts.first_indent = title_indent;
        ts.indent = title_indent;
        ts.align = Alignment::Start;
        ts.hyphenate = false;
        if listing {
            // Its code reads from the left in every book, and its title as
            // the book does.
            ts.rtl = b.direction.as_deref().map_or(plan.styles.body.rtl, |d| d == "rtl");
        }
        ts.runt.0 = 0.;
        ts.small_caps = t["smallCaps"] == true;
        // The spaces of the body are not those of its title.
        ts.text.word_spacing = dim(&t["wordSpacing"], page.dpi, ts.text.size, 0.);
        let mut header = |source: &str| -> Result<Header> {
            if source.trim().is_empty() {
                return Ok(Header::default());
            }
            // The title of a listing is text of a design: a run of white
            // space in it is one space.
            let set = if listing { crate::layout::collapsed(source) } else { source.to_owned() };
            // The paragraph shaper applies length-preserving capitals.
            let mut p = worker.plain(&set, &ts, inner)?;
            if label && p.lines.iter().any(|l| l.rtl) {
                // The words set the width of a label. A line that is read
                // from the right starts at that side of it.
                let wide = p.lines.iter().map(|l| l.offset + l.natural).fold(0., f64::max);
                p = worker.plain(&set, &ts, wide.max(1.) + 1e-6)?;
            }
            measure::check(plan, id, &p, &ts, diagnostics)?;
            let height = p.lines.iter().map(|l| l.height).sum::<f64>() + title_gap;
            Ok(Header { lines: p.lines, height, gap: title_gap })
        };
        let mut first = header(title)?;
        let next = if cfg["repeatTitle"] == true && !title.trim().is_empty() {
            header(&repeated(title, &cfg, plan.styles))?
        } else {
            Header::default()
        };
        let words = (!label && cfg["continuesMarkerEnabled"] == true).then(|| {
            let own = cfg["continuesMarker"].as_str();
            own.unwrap_or_else(|| crate::project::continued(&plan.styles.settings, &plan.styles.body.text.language).0)
        });
        let onward = match words.map(str::trim).filter(|s| !s.is_empty()) {
            Some(words) => {
                let p = worker.plain(words, &body.onward(&cfg), inner)?;
                let height = p.lines.iter().map(|l| l.height).sum();
                Header { lines: p.lines, height, gap: 0. }
            }
            None => Header::default(),
        };
        if label {
            let natural = first.lines.iter().map(|l| l.offset + l.natural).fold(0., f64::max);
            inner = natural.max(1.);
            width = beside + left + inner + right;
        }
        let design = &cfg["design"];
        let mut printed = None;
        if let Some(marks) = marks.as_mut()
            && design["enabled"] != false
            && design["slot"]["elements"].as_array().is_some_and(|e| !e.is_empty())
            && matches!(b.kind, crate::BlockKind::Begin(_))
        {
            let (words, end) = designs::Words::read(&plan.chapters[id.chapter], id.index, title);
            if design["setsContent"] == true {
                printed = Some(end);
                marks.printed = words.printed(design).into();
            }
            let band = designs::band(plan, id, design, &body, words, inner, worker)?;
            if band.depth > 0. {
                let y = first.height;
                first.height = y + band.depth + title_gap;
                first.gap = title_gap;
                marks.design = Some((band, y));
            }
        }
        let look = Look::passage(&cfg, Color::CLEAR, (Color::BLACK, 0.), |v, whole| dim(v, page.dpi, em, whole));
        Ok(Self {
            id,
            start,
            column_gap: dim(&cfg["columnGap"], page.dpi, em, 1.5 * em).max(0.),
            body: Arc::new(body),
            text: Arc::new(cfg["body"].clone()),
            style: Arc::new(style),
            anchor: attr("id").map(Into::into),
            lists,
            column: available,
            frame: Frame {
                end: id.index,
                style: cfg["id"].as_str().unwrap_or("note").into(),
                span: match span {
                    "page" => "page",
                    "side" => "side",
                    _ => "column",
                },
                placement: match placement {
                    Some("auto") => "auto",
                    Some("top") => "top",
                    Some("bottom") => "bottom",
                    Some("fixed") => "fixed",
                    _ => "here",
                },
                inner,
                left,
                top,
                bottom: side("bottom"),
                trailing: 0.,
                first,
                next,
                onward,
                title: Arc::new(Text::plain(title, 0)),
                title_origin,
                tab,
                look,
                stripe,
                keep: asked.is_some() || cfg["keepTogether"] != false,
                column: None,
                barrier: cfg["floatBarrier"] == true,
                aside: aside.then(|| cfg["sideAtColumnEnd"] == "after"),
                floating,
                pin,
                wrap: None,
                refused,
                asked: asked.map(Arc::new),
                label,
                printed,
                marks,
                width,
                minimum: cfg["splitMinLines"].as_u64().unwrap_or(2).clamp(1, 1_000_000) as usize,
                child_minimum: plan.styles.settings["layout"]["boxChildSplitMinLines"]
                    .as_u64()
                    .unwrap_or(2)
                    .clamp(1, 1_000_000) as usize,
                rules: Rules::read(&plan.styles.settings),
                indivisible: Vec::new(),
                snap_top: cfg["snapTopToGrid"] == true,
                turned: attr("turn") == Some("180"),
                mirror: turned,
                children: Vec::new(),
                prefix: vec![0.],
                monotone: true,
                branches: Vec::new(),
                group: None,
                designed: false,
            },
        })
    }

    pub fn append_statement(
        &self,
        closing: Option<BlockId>,
        plan: &Plan<'_>,
        worker: &mut Composer,
        list: &mut Vec<Item>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        let (id, ordinal, lead, mark) = if let Some(id) = closing {
            let Some((ordinal, mark)) = plan.outline.closing_statement(id) else { return Ok(()) };
            (id, ordinal, None, Some(mark))
        } else {
            let Some((ordinal, statement)) = plan.outline.detached_statement(self.id) else { return Ok(()) };
            let id = BlockId { index: self.id.index + 1, ..self.id };
            (id, ordinal, Some(statement), plan.outline.numbering.end_marks.get(&self.id))
        };
        let text = Text::plain("", 0).decorated("", &Default::default(), lead, mark.map(|m| (m, 0)), None);
        let paragraph = worker.short(&text, &self.body, self.frame.inner)?;
        measure::check(plan, id, &paragraph, &self.body, diagnostics)?;
        if !paragraph.lines.is_empty() {
            let generated = Generated {
                ordinal,
                kind: GeneratedKind::Statement,
                design: None,
                text,
                code: None,
                before: true,
                source: 0..0,
            };
            list.push(Item {
                skip: 0.,
                id,
                role: Role::Paragraph,
                anchor: None,
                style: self.body.clone(),
                content: Content::Text {
                    paragraph,
                    kind: LineRole::Generated,
                    marker: None,
                    generated: Some(Arc::new(generated)),
                },
            });
        }
        Ok(())
    }

    pub fn close(mut self, list: &mut Vec<Item>, end: Option<usize>) {
        let frame = &mut self.frame;
        if let Some(index) = end {
            frame.end = index;
        }
        let mut pending = 0_f64;
        let mut gap = 0_f64;
        let mut children = list.split_off(self.start);
        if frame.label {
            children.clear();
        }
        let (mut stands, mut raised) = (false, 0.);
        for mut child in children {
            if let Content::Control(Control::Skip(amount)) = child.content {
                gap += amount;
                continue;
            }
            if child.lines() == 0 {
                continue;
            }
            if let Content::Display(d) = &mut child.content {
                d.floating = None
            }
            let start = frame.local_rows();
            // A hidden heading stands right under the title, or under what is
            // above it, and counts for nothing below.
            if matches!(child.content, Content::HeadingAnchor(_)) {
                let raise = if start == 0 { frame.first.gap } else { 0. };
                raised += raise;
                frame.push(child, -raise);
                continue;
            }
            // Authored space adds to the collapsed margins. At the
            // head it needs a visible title to separate from the text.
            let before = if !std::mem::replace(&mut stands, true) {
                if frame.first.lines.is_empty() {
                    gap = 0.;
                }
                0.
            } else if child.style.before < 0. || pending < 0. {
                (pending + child.style.before).max(-frame.prefix[start])
            } else {
                pending.max(child.style.before)
            };
            let before = before + std::mem::take(&mut gap) + std::mem::take(&mut raised);
            pending = child.style.after;
            frame.push(child, before);
        }
        // A trailing directive also sizes an otherwise empty answer box.
        frame.trailing = gap;
        if !stands {
            // Nothing stands under the title to be kept away from it.
            frame.first.height -= frame.first.gap;
            frame.prefix[1..].iter_mut().for_each(|y| *y += raised);
            if let Some(child) = frame.children.first_mut() {
                child.before = 0.;
            }
        }
        frame.finish_group();
        if let Some(asked) = &frame.asked {
            let size = (asked.share(self.column), frame.depth(0..frame.rows()));
            match asked.granted(self.column, size, frame.floating.is_some()) {
                Ok(wrap) => frame.wrap = Some(Arc::new(wrap)),
                Err(why) => frame.refused = Some(why),
            }
        }
        list.push(Item {
            skip: 0.,
            id: self.id,
            role: Role::Callout,
            style: self.style,
            anchor: self.anchor,
            content: Content::Inset(Arc::new(self.frame)),
        });
    }
}
/// A listing set at another measure from one of its lines on. A line of code
/// that turns over at the cut keeps the breaks it has.
fn recoded(old: &crate::Paragraph, new: &crate::Paragraph, cut: usize) -> Option<crate::Paragraph> {
    old.lines.get(cut)?.listing.as_ref()?;
    let turns = |line: &crate::Line| line.listing.as_ref().is_some_and(|row| row.continued);
    let whole = cut + old.lines[cut..].iter().take_while(|line| turns(line)).count();
    let from = old.lines.get(whole).map(|line| line.plain.start);
    let from = from.map_or(new.lines.len(), |at| new.lines.partition_point(|line| line.plain.start < at));
    let lines: Vec<_> = old.lines[..whole].iter().chain(&new.lines[from..]).cloned().collect();
    Some(crate::Paragraph { depth: lines.iter().map(|l| l.height).sum(), lines: lines.into(), ..new.clone() })
}

/// Breaks a paragraph again from one of its lines, at a measure.
pub(super) type Rebreak<'a> = &'a mut dyn FnMut(&Item, usize, f64) -> Result<Option<crate::Paragraph>>;

impl Frame {
    /// Put a child under the others, `before` below them.
    fn push(&mut self, child: Item, before: f64) {
        let start = self.local_rows();
        self.designed |= match &child.content {
            Content::Designed(_) => true,
            Content::Inset(inner) => inner.designed,
            _ => false,
        };
        if self.group.is_none()
            && let Content::Inset(inner) = &child.content
        {
            self.index_child(start, inner.rows());
        }
        if matches!(child.content, Content::Inset(_) | Content::Display(_)) || matches!(child.role, Role::Formula) {
            self.indivisible.push(start);
        }
        let mut bottom = self.prefix[start] + before;
        for i in 0..child.lines() {
            bottom += match &child.content {
                Content::Text { paragraph, .. } => paragraph.lines[i].height,
                _ => child.height(),
            };
            self.monotone &= bottom >= *self.prefix.last().unwrap();
            self.prefix.push(bottom);
        }
        self.children.push(Child { item: child, rows: start..self.local_rows(), before });
    }

    /// This box at the measure of `next` from row `at` on. The rows before
    /// stay, so their numbers do not change. `text` breaks a paragraph again
    /// from one of its lines. Columns that run beside each other keep their
    /// first measure, and the rest of others is divided again.
    pub fn resumed(&self, at: usize, next: &Self, text: Rebreak<'_>) -> Result<Option<Self>> {
        let beside = |f: &Self| f.group.as_ref().is_some_and(|g| g.parallel);
        if beside(self)
            || beside(next)
            || self.group.is_some() != next.group.is_some()
            || self.children.len() != next.children.len()
        {
            return Ok(None);
        }
        let measure = next.group.as_ref().map_or(next.inner, |g| g.width);
        let (row, inner) = self.place(at);
        let k = self.children.partition_point(|c| c.rows.end <= row);
        let mut frame = next.clone();
        let rest = std::mem::take(&mut frame.children);
        frame.prefix.truncate(1);
        frame.branches.clear();
        frame.indivisible.clear();
        (frame.monotone, frame.designed) = (true, false);
        for (i, (old, new)) in self.children.iter().zip(rest).enumerate() {
            let line = row.saturating_sub(old.rows.start);
            let item = if i < k {
                old.item.clone()
            } else if i == k && (line > 0 || inner > 0) {
                match (&old.item.content, &new.item.content) {
                    (Content::Inset(a), Content::Inset(b)) => {
                        let Some(inside) = a.resumed(inner, b, text)? else { return Ok(None) };
                        Item { content: Content::Inset(Arc::new(inside)), ..new.item }
                    }
                    (Content::Text { paragraph: a, .. }, Content::Text { paragraph: b, .. }) => {
                        let mut item = old.item.clone();
                        // Its rest stands as the lines of the next frame do.
                        if item.style.writing != new.item.style.writing {
                            Arc::make_mut(&mut item.style).writing = new.item.style.writing;
                        }
                        let set = match recoded(a, b, line) {
                            Some(set) => Some(set),
                            None => text(&item, line, measure)?,
                        };
                        let Some(set) = set else { return Ok(None) };
                        if let Content::Text { paragraph, .. } = &mut item.content {
                            *paragraph = set;
                        }
                        item
                    }
                    _ => old.item.clone(),
                }
            } else {
                new.item
            };
            frame.push(item, if i <= k { old.before } else { new.before });
        }
        frame.divide_rest();
        Ok(Some(frame))
    }

    /// The measure of a box narrower than the column it stands in.
    pub fn narrow(&self) -> Option<f64> {
        (self.label || self.asked.is_some()).then_some(self.width)
    }

    /// The headings of the box that have a design, with their fragments.
    pub fn titles<'a>(
        &'a self,
        fragments: &[crate::Fragment],
        first: usize,
        out: &mut Vec<super::headings::Entry<'a>>,
    ) {
        if !self.designed {
            return;
        }
        for child in &self.children {
            match &child.item.content {
                Content::Inset(inner) => inner.titles(fragments, first, out),
                Content::Designed(prepared) => {
                    if let Some(i) = fragments[first..].iter().position(|f| f.block == child.item.id) {
                        out.push(super::headings::Entry { index: first + i, style: &child.item.style, prepared });
                    }
                }
                _ => (),
            }
        }
    }

    fn right(&self) -> f64 {
        self.width - self.marks.as_ref().map_or(0., |m| m.beside) - self.left - self.inner
    }

    fn local_rows(&self) -> usize {
        self.prefix.len() - 1
    }
    fn header(&self, start: usize) -> &Header {
        if start == 0 { &self.first } else { &self.next }
    }
    fn skipped(&self, start: usize) -> f64 {
        if start == 0 {
            return 0.;
        }
        let i = self.children.partition_point(|c| c.rows.end <= start);
        self.children.get(i).filter(|c| c.rows.start == start).map_or(0., |c| c.before)
    }
    fn decorated(&self, start: usize, body: f64) -> f64 {
        let extra = if start == 0 { self.tab.as_ref().map_or(0., tab::Tab::extra) } else { 0. };
        self.top + self.header(start).height + body + self.bottom + extra
    }
    /// The frame alone, held open by the icon of its first piece.
    fn framed(&self, start: usize, body: f64) -> f64 {
        let content = self.header(start).height + body;
        let content = self.marks.as_ref().filter(|_| start == 0).map_or(content, |m| m.content(content));
        self.top + content + self.bottom
    }
    /// The room of a piece, with the marker beside it.
    fn claimed(&self, start: usize, body: f64) -> f64 {
        let Some(marks) = &self.marks else { return self.decorated(start, body) };
        let extra = if start == 0 { self.tab.as_ref().map_or(0., tab::Tab::extra) } else { 0. };
        marks.outer(self.framed(start, body)) + extra
    }
    /// Height of the marker a piece needs if it ends at a row.
    fn onward(&self, end: usize, rows: usize) -> f64 {
        if end < rows { self.onward.height } else { 0. }
    }
    fn local_depth(&self, rows: Range<usize>) -> f64 {
        let onward = self.onward(rows.end, self.local_rows());
        self.claimed(rows.start, self.local_body(rows) + onward)
    }
    pub fn depth(&self, rows: impl Into<Span>) -> f64 {
        let span = rows.into();
        self.claimed(span.start.row, self.body_depth(span) + self.onward(span.end.row, self.rows()))
    }
    /// How far under its top the last block of the box starts.
    pub fn last(&self) -> f64 {
        let last = self.pieces((0..self.rows()).into()).last();
        last.map_or(0., |p| self.top + self.header(0).height + p.start + p.y)
    }
    /// Room under the last line of a piece that ends in a list, down to the
    /// foot of the frame.
    pub fn under_list(&self, rows: Range<usize>) -> Option<f64> {
        self.under(rows, true)
    }
    /// Room under the last line of a piece.
    pub fn under_text(&self, rows: Range<usize>) -> f64 {
        self.under(rows, false).unwrap_or(0.)
    }
    fn under(&self, rows: Range<usize>, list: bool) -> Option<f64> {
        let span = Span::from(rows);
        let last = self.pieces(span).last()?;
        let (depth, inside) = match &last.item.content {
            Content::Inset(frame) => (last.depth, frame.under(last.rows.lines(), list)?),
            Content::Text { .. } if !list || matches!(last.item.role, Role::ListItem(_)) => {
                (last.rows.lines().len() as f64 * last.item.height(), 0.)
            }
            _ if !list => (last.depth, 0.),
            _ => return None,
        };
        let foot = last.y + depth;
        let body = self.body_depth(span);
        let filled = body + self.onward(span.end.row, self.rows());
        let held = self.depth(span) - self.decorated(span.start.row, filled);
        Some(inside + filled - foot + self.bottom + held)
    }
    fn fit(&self, start: usize, depth: f64) -> usize {
        let bottom = self.prefix[start] + self.skipped(start) + depth - self.decorated(start, self.onward.height);
        if self.monotone {
            self.prefix.partition_point(|v| *v <= bottom + 0.01).saturating_sub(1).max(start)
        } else {
            // A large negative container margin can overlap earlier ink.
            // Avoid binary search on a non-monotone prefix.
            self.prefix[start..].iter().rposition(|v| *v <= bottom + 0.01).map_or(start, |i| start + i)
        }
    }

    fn may_end_after(&self, last: usize, start: usize) -> bool {
        let first = self.children[..=last].partition_point(|c| c.rows.end <= start);
        self.rules.allow(
            self.children[first..=last].iter().map(|c| &c.item),
            self.children[last + 1..].iter().map(|c| &c.item),
        )
    }

    /// Whether a line of code that turns over goes on at a row of a child.
    fn turns_over(child: &Child, row: usize) -> bool {
        let Content::Text { paragraph, .. } = &child.item.content else { return false };
        let line = row.checked_sub(child.rows.start).filter(|&n| n > 0).and_then(|n| paragraph.lines.get(n));
        line.is_some_and(|l| l.listing.as_ref().is_some_and(|code| code.continued))
    }

    /// Whether a cut at a row is only for a box that has no better one: it
    /// parts a line of code from its rest, or an initial from its lines.
    pub fn poor(&self, at: usize) -> bool {
        let (row, inner) = self.place(at);
        let Some(child) = self.children.get(self.children.partition_point(|c| c.rows.end <= row)) else { return false };
        if inner > 0 {
            return matches!(&child.item.content, Content::Inset(frame) if frame.poor(inner));
        }
        let taken = row - child.rows.start;
        taken > 0 && child.item.initial().is_some_and(|cap| taken < cap.sink) || Self::turns_over(child, row)
    }

    /// Largest legal head. Count the unplaced portion of the current
    /// child, including when a long paragraph spans several columns.
    /// A complete atomic object can stand alone at a child boundary.
    fn local_cut(&self, start: usize, room: f64, fit: usize) -> Option<usize> {
        let rows = self.local_rows();
        let mut end = fit.min(rows.saturating_sub(1));
        let min = self.minimum;
        let child_min = self.child_minimum.min(min);
        let last = self.indivisible.last().copied().unwrap_or(0);
        end = end.min(rows.saturating_sub(min).max(last));
        let first_atom =
            self.indivisible.get(self.indivisible.partition_point(|&row| row < start)).copied().unwrap_or(rows);
        let mut cap_split = None;
        let mut code_split = None;
        while end > start {
            if end - start < min && first_atom >= end {
                break;
            }
            let i = self.children.partition_point(|c| c.rows.end < end);
            let child = &self.children[i];
            if end == child.rows.end && !self.may_end_after(i, start) {
                end -= 1;
                continue;
            }
            if end < child.rows.end {
                let latest = child.rows.end.saturating_sub(child_min).min(rows.saturating_sub(min));
                end = end.min(latest.max(child.rows.start));
                if end.saturating_sub(child.rows.start.max(start)) < child_min || end.saturating_sub(start) < min {
                    end = child.rows.start;
                    continue;
                }
                if start <= child.rows.start
                    && child.item.initial().is_some_and(|cap| end - child.rows.start < cap.sink)
                {
                    if cap_split.is_none() && self.local_depth(start..end) <= room + 0.01 {
                        cap_split = Some(end);
                    }
                    end = child.rows.start;
                    continue;
                }
                if Self::turns_over(child, end) {
                    if code_split.is_none() && self.local_depth(start..end) <= room + 0.01 {
                        code_split = Some(end);
                    }
                    end -= 1;
                    continue;
                }
            }
            if self.local_depth(start..end) <= room + 0.01 {
                return Some(end);
            }
            // Overlapping children can leave an earlier boundary deeper.
            end -= 1;
        }
        code_split.or(cap_split)
    }

    /// `verso` tells the outer corner of a page with mirrored margins.
    pub fn placed(&self, mode: WritingMode, b: Rect, rows: Span, verso: bool) -> Callout {
        let start = rows.start.row;
        let header = self.header(start);
        let first = start == 0;
        let tab = self.tab.as_ref().filter(|_| first);
        let area = tab.map_or(b, |tab| tab.backing(mode, b));
        let (mut b, mut y) = (area, self.top);
        let body_depth = self.body_depth(rows);
        let goes_on = rows.end.row < self.rows();
        let filled = body_depth + self.onward(rows.end.row, self.rows());
        if let Some(marks) = &self.marks {
            b = marks.backing(mode, area, self.framed(start, filled));
            if first {
                y += marks.sink(header.height + filled);
            }
        }
        let drop = y;
        let mut foot = drop + header.height + body_depth;
        let onward = self.onward.lines.iter().filter(|_| goes_on).map(|line| {
            let bounds = mode.physical(b, self.left + line.offset, foot, line.natural, line.height);
            foot += line.height;
            PlacedLine::new(bounds, line.clone(), LineRole::Generated)
        });
        let onward = onward.collect();
        let hung = self.marks.as_ref().filter(|_| first).map_or(0., |m| m.hung(verso));
        let lines = header
            .lines
            .iter()
            .map(|line| {
                let bounds = mode.physical(b, self.left + line.offset.max(hung), y, line.natural, line.height);
                y += line.height;
                PlacedLine::new(bounds, line.clone(), LineRole::CalloutTitle)
            })
            .collect();
        let body = mode.physical(b, self.left, drop + header.height, self.inner, body_depth);
        // Corners and sides are those of the flow, whose left is the right
        // of a page that is turned over.
        let plane = Rect::new(0., 0., mode.measure(b), mode.depth(b));
        let over = if self.mirror { Transform([-1., 0., 0., 1., plane.width, 0.]) } else { Transform::IDENTITY };
        let map = over.then(mode.onto(b));
        let joint = tab.and_then(|tab| tab.joint(plane, self.mirror, &self.look));
        let own = joint.as_ref().and_then(|(_, own)| own.as_ref());
        let joint = joint.as_ref().map(|(tab, _)| tab);
        let paint = self.look.paint(plane, joint.map(|tab| (tab, own)), map);
        let stripe = self.stripe.as_ref().map(|(side, ink, w)| {
            let side = match side {
                Side::Top => boxes::TOP,
                Side::Right if !self.mirror => boxes::RIGHT,
                Side::Left if self.mirror => boxes::RIGHT,
                _ => boxes::LEFT,
            };
            self.look.stripe((side, *ink, *w), plane, joint, map)
        });
        let art = self.marks.as_ref().map(|marks| {
            let start = if marks.mirror() { self.right() } else { self.left };
            let text = marks::Extent { top: self.top, bottom: self.bottom, drop: drop - self.top, start };
            marks.art(mode, area, b, &text, (first, verso))
        });
        let icon = tab.filter(|tab| tab.icon()).map(|tab| {
            let own = art.as_deref().cloned().unwrap_or_default();
            let mut out = (own.elements.to_vec(), own.lines.to_vec());
            tab.draw(mode, b, &mut out);
            Arc::new(CalloutArt { elements: out.0.into(), lines: out.1.into(), printed: own.printed })
        });
        Callout {
            art: icon.or(art).filter(|a| !a.elements.is_empty()),
            highlights: Arc::default(),
            groups: Arc::default(),
            backing: b,
            title_origin: self.title_origin.clone().filter(|_| first),
            label: tab.map(|tab| tab.place(mode, b, &self.look, (self.mirror, map))),
            style: self.style.clone(),
            span: self.span,
            placement: self.placement,
            body,
            children: 0..0,
            title: self.title.clone(),
            header: lines,
            onward,
            paint,
            stripe,
        }
    }
}
