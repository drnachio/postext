//! A boxed passage is one flow item but retains the measured source
//! paragraphs. Prefix depths make a cut independent of preceding pages.
use super::{Content, Control, Item, Plan, measure};
use crate::{
    Alignment, Block, BlockId, Color, Composer, Diagnostic, Error, Line, ParagraphStyle, PlacedLine, Rect, Result,
    WritingMode,
    markup::Text,
    merge_config,
    style::{defaults, dim},
    vdt::{Callout, LineRole, Role},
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
    pub body: Arc<ParagraphStyle>,
    pub lists: Value,
    pub frame: Frame,
}

#[derive(Default)]
struct Header {
    lines: Arc<[Arc<Line>]>,
    height: f64,
}

enum Side {
    Left,
    Right,
    Top,
}

struct Child {
    item: Item,
    rows: Range<usize>,
    before: f64,
}

pub(super) struct Frame {
    /// Last source block for a complete measured inset, including its closing fence.
    pub end: usize,
    pub style: Arc<str>,
    pub inner: f64,
    pub snap_top: bool,
    pub keep: bool,
    pub minimum: usize,
    left: f64,
    top: f64,
    bottom: f64,
    first: Header,
    next: Header,
    title: Arc<Text>,
    background: Color,
    border: Option<(Color, f64)>,
    stripe: Option<(Side, Color, f64)>,
    children: Vec<Child>,
    prefix: Vec<f64>,
    monotone: bool,
}

fn configuration(plan: &Plan<'_>, style: &str) -> (Value, Value) {
    let base = &defaults()["calloutStyles"][0];
    let choice =
        plan.styles.settings["calloutStyles"].as_array().and_then(|list| list.iter().find(|s| s["id"] == style));
    let mut resolved = choice.map_or_else(|| base.clone(), |v| merge_config(base, v));
    if resolved["body"].is_object() && choice.is_none_or(|v| v["body"]["paragraphSpacing"].is_null()) {
        resolved["body"]["paragraphSpacing"] = Value::Null;
    }
    // List inheritance uses the document's lists. The factory note's
    // concrete values would erase whether a field was supplied.
    (resolved, choice.map_or(Value::Null, |v| v["lists"].clone()))
}

impl Scope {
    pub fn open(
        plan: &Plan<'_>,
        worker: &mut Composer,
        b: &Block,
        id: BlockId,
        available: f64,
        start: usize,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self> {
        let attr = |k: &str| b.attrs.get(k).map(String::as_str);
        let listing = matches!(b.kind, crate::BlockKind::Code(_));
        let (cfg, lists) = if listing {
            (crate::style::listing::frame(plan.styles), Value::Null)
        } else {
            configuration(plan, attr("type").or_else(|| attr("style")).unwrap_or("note"))
        };
        let page = &plan.styles.page;
        let v = &cfg["body"];
        let mut body = if listing { plan.styles.code.as_ref().clone() } else { plan.styles.body.overlay(v, page)? };
        body.hyphenate &= v["hyphenation"] != false;
        body.text.bold_color = Color::read(&v["boldColor"], body.text.color);
        body.text.italic_color = body.text.color;
        body.box_spacing(&v["paragraphSpacing"], &plan.styles.settings["bodyText"]["paragraphSpacing"]);
        body.snap = false;
        body.span = false;
        let em = body.text.size;
        let px = |value: &Value| dim(value, page.dpi, em, 0.).max(0.);
        let mut style = body.clone();
        style.before = px(&cfg["marginTop"]);
        style.after = px(&cfg["marginBottom"]);
        style.snap = cfg["snapToGrid"] != false;
        style.span = attr("span").unwrap_or_else(|| cfg["span"].as_str().unwrap_or("column")) == "page";
        let width = if style.span { page.writing.measure(page.content_area(0)) } else { available };
        let stripe = &cfg["stripe"];
        let mut left = px(&cfg["padding"]["left"]);
        let mut top = px(&cfg["padding"]["top"]);
        let mut right = px(&cfg["padding"]["right"]);
        let stripe = (stripe["enabled"] == true).then(|| {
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
                Some(s) if (s == "start" && body.rtl) || (s == "end" && !body.rtl) => {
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
        let inner = width - left - right;
        if !(inner.is_finite() && inner > 0.) {
            return Err(Error::Layout("callout has no inner measure".into()));
        }
        let numbered = plan.outline.numbering.statement(id).map(|s| if s.run_in { String::new() } else { s.title() });
        let title = numbered.as_deref().or_else(|| attr("title")).or_else(|| cfg["title"].as_str()).unwrap_or("");
        let t = &cfg["titleStyle"];
        let mut ts = body.overlay(t, page)?;
        ts.first_indent = dim(&t["indent"], page.dpi, ts.text.size, 0.);
        ts.indent = ts.first_indent;
        ts.align = Alignment::Start;
        ts.hyphenate = false;
        ts.runt.0 = 0.;
        let mut header = |source: &str| -> Result<Header> {
            if source.trim().is_empty() {
                return Ok(Header::default());
            }
            let shown = match t["textTransform"].as_str() {
                Some("uppercase") => source.to_uppercase(),
                Some("lowercase") => source.to_lowercase(),
                _ => source.to_owned(),
            };
            let p = worker.plain(&shown, &ts, inner)?;
            measure::check(plan, id, &p, &ts, diagnostics)?;
            let height = p.lines.iter().map(|l| l.height).sum::<f64>() + px(&t["gap"]);
            Ok(Header { lines: p.lines, height })
        };
        let first = header(title)?;
        let next = if cfg["repeatTitle"] == true && !title.trim().is_empty() {
            let suffix = cfg["continuedSuffix"].as_str().unwrap_or("");
            header(format!("{title} {suffix}").trim_end())?
        } else {
            Header::default()
        };
        let border = &cfg["border"];
        let border = (border["enabled"] == true)
            .then(|| (Color::read(&border["color"], Color::BLACK), px(&border["width"])))
            .filter(|(_, w)| *w > 0.);
        Ok(Self {
            id,
            start,
            body: Arc::new(body),
            style: Arc::new(style),
            anchor: attr("id").map(Into::into),
            lists,
            frame: Frame {
                end: id.index,
                style: cfg["id"].as_str().unwrap_or("note").into(),
                inner,
                left,
                top,
                bottom: px(&cfg["padding"]["bottom"]),
                first,
                next,
                title: Arc::new(Text::plain(title, 0)),
                background: if cfg["backgroundEnabled"] == false {
                    Color::CLEAR
                } else {
                    Color::read(&cfg["background"], Color::CLEAR)
                },
                border,
                stripe,
                keep: cfg["keepTogether"] != false,
                minimum: cfg["splitMinLines"].as_u64().unwrap_or(2).clamp(1, 1_000_000) as usize,
                snap_top: cfg["snapTopToGrid"] == true,
                children: Vec::new(),
                prefix: vec![0.],
                monotone: true,
            },
        })
    }

    pub fn close(mut self, list: &mut Vec<Item>, end: Option<usize>) {
        let frame = &mut self.frame;
        if let Some(index) = end {
            frame.end = index;
        }
        let mut pending = 0_f64;
        for mut child in list.split_off(self.start) {
            if let Content::Control(Control::Skip(amount)) = child.content {
                pending += amount;
                continue;
            }
            if child.lines() == 0 {
                continue;
            }
            if let Content::Display(d) = &mut child.content {
                d.floating = None
            }
            let start = frame.rows();
            let before = if start == 0 {
                0.
            } else if child.style.before < 0. || pending < 0. {
                (pending + child.style.before).max(-frame.prefix[start])
            } else {
                pending.max(child.style.before)
            };
            pending = child.style.after;
            let mut bottom = frame.prefix[start] + before;
            for i in 0..child.lines() {
                bottom += match &child.content {
                    Content::Text { paragraph, .. } => paragraph.lines[i].height,
                    _ => child.height(),
                };
                frame.monotone &= bottom >= *frame.prefix.last().unwrap();
                frame.prefix.push(bottom);
            }
            frame.children.push(Child { item: child, rows: start..frame.rows(), before });
        }
        list.push(Item {
            id: self.id,
            role: Role::Callout,
            style: self.style,
            anchor: self.anchor,
            content: Content::Inset(Arc::new(self.frame)),
        });
    }
}
impl Frame {
    pub fn rows(&self) -> usize {
        self.prefix.len() - 1
    }
    fn header(&self, start: usize) -> &Header {
        if start == 0 { &self.first } else { &self.next }
    }
    fn skipped(&self, start: usize) -> f64 {
        let i = self.children.partition_point(|c| c.rows.end <= start);
        self.children.get(i).filter(|c| c.rows.start == start).map_or(0., |c| c.before)
    }
    fn body_depth(&self, rows: Range<usize>) -> f64 {
        (self.prefix[rows.end] - self.prefix[rows.start] - self.skipped(rows.start)).max(0.)
    }
    pub fn depth(&self, rows: Range<usize>) -> f64 {
        self.top + self.header(rows.start).height + self.body_depth(rows) + self.bottom
    }
    pub fn fit(&self, start: usize, depth: f64) -> usize {
        let bottom = self.prefix[start] + self.skipped(start) + depth - self.depth(start..start);
        if self.monotone {
            self.prefix.partition_point(|v| *v <= bottom + 0.01).saturating_sub(1).max(start)
        } else {
            // A large negative container margin can overlap earlier ink.
            // Avoid binary search on a non-monotone prefix.
            self.prefix[start..].iter().rposition(|v| *v <= bottom + 0.01).map_or(start, |i| start + i)
        }
    }

    pub fn placed(&self, mode: WritingMode, b: Rect, rows: Range<usize>) -> Callout {
        let header = self.header(rows.start);
        let mut y = self.top;
        let lines = header
            .lines
            .iter()
            .map(|line| {
                let bounds = mode.physical(b, self.left + line.offset, y, line.natural, line.height);
                y += line.height;
                PlacedLine { bounds, line: line.clone(), role: LineRole::Generated }
            })
            .collect();
        let body = mode.physical(b, self.left, self.top + header.height, self.inner, self.body_depth(rows));
        let stripe = self.stripe.as_ref().map(|(side, ink, w)| {
            let rect = match side {
                Side::Left => mode.physical(b, 0., 0., *w, mode.depth(b)),
                Side::Right => mode.physical(b, mode.measure(b) - w, 0., *w, mode.depth(b)),
                Side::Top => mode.physical(b, 0., 0., mode.measure(b), *w),
            };
            (rect, *ink)
        });
        Callout {
            highlights: Arc::default(),
            style: self.style.clone(),
            body,
            children: 0..0,
            title: self.title.clone(),
            header: lines,
            background: self.background,
            border: self.border,
            stripe,
        }
    }

    pub fn pieces(&self, rows: Range<usize>) -> impl Iterator<Item = (&Item, Range<usize>, f64, f64)> {
        let first = self.children.partition_point(|c| c.rows.end <= rows.start);
        let base = self.prefix[rows.start] + self.skipped(rows.start);
        self.children[first..].iter().take_while(move |c| c.rows.start < rows.end).map(move |c| {
            let from = rows.start.max(c.rows.start);
            let to = rows.end.min(c.rows.end);
            let top = self.prefix[from] + if from == c.rows.start { c.before } else { 0. };
            let lines = match &c.item.content {
                Content::Inset(frame) => 0..frame.rows(),
                _ => from - c.rows.start..to - c.rows.start,
            };
            (&c.item, lines, top - base, self.prefix[to] - top)
        })
    }
}
