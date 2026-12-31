//! The paths and words of a diagram, kept until its size and the thinnest
//! stroke that prints are known, then written as one SVG document.
use crate::text::{is_space, num, trim};
use serde_json::{Value, json};
use std::fmt::Write;

/// How a path is filled and stroked. A stroke is one pixel wide unless it
/// says otherwise.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ink<'a> {
    pub fill: Option<&'a str>,
    pub stroke: Option<&'a str>,
    pub width: Option<f64>,
    pub dash: Option<Vec<f64>>,
    /// `butt`, `round` or `square`.
    pub cap: Option<&'static str>,
    /// `miter`, `round` or `bevel`.
    pub join: Option<&'static str>,
    pub opacity: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Anchor {
    #[default]
    Start,
    Middle,
    End,
}

/// How a line of words is set.
#[derive(Clone, Debug, Default)]
pub(crate) struct Type<'a> {
    pub size: f64,
    pub color: &'a str,
    /// 400 when not set.
    pub weight: Option<u16>,
    pub italic: bool,
    pub anchor: Anchor,
    /// The family of the drawing when not set.
    pub family: Option<&'a str>,
}

enum Part {
    /// The attributes up to the stroke, its width, and those after it.
    Path(String, Option<f64>, String),
    Text(String),
    Step(usize),
    /// The end of every step opened before it.
    Rest,
}

/// The optional item list for the Postext drawing interchange format.
/// A path with both a fill and a stroke gives two items, fill first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawingItems {
    /// Family of every text item without its own `family`.
    pub family: String,
    /// `path` and `text` items in pixels, with top-left origin.
    pub items: Vec<Value>,
}

pub(crate) struct Drawing {
    items: Option<Vec<Value>>,
    family: String,
    parts: Vec<Part>,
    thinnest: f64,
    smallest: f64,
}

/// A drawing as one SVG document.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Document {
    pub svg: String,
    /// Thinnest stroke and smallest words, 0 without any.
    pub min_stroke: f64,
    pub min_text: f64,
}

pub(crate) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn families(list: &str) -> String {
    let one = |f: &str| {
        let t = trim(f);
        let t = t.strip_prefix(['"', '\'']).unwrap_or(t);
        let t = t.strip_suffix(['"', '\'']).unwrap_or(t);
        if !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')) {
            t.to_owned()
        } else {
            format!("'{}'", t.replace('\'', ""))
        }
    };
    list.split(',').map(one).collect::<Vec<_>>().join(", ")
}

impl Drawing {
    pub fn new(ctx: &crate::Context<'_>) -> Self {
        Self {
            family: ctx.style.font.family.to_string(),
            items: ctx.capture.then(Vec::new),
            parts: vec![],
            thinnest: f64::INFINITY,
            smallest: f64::INFINITY,
        }
    }

    pub fn take_items(&mut self, least: f64) -> DrawingItems {
        let mut items = self.items.take().unwrap_or_default();
        if least > 0. {
            for item in &mut items {
                if item["strokeWidth"].as_f64().is_some_and(|w| w < least) {
                    item["strokeWidth"] = least.into();
                }
            }
        }
        DrawingItems { family: std::mem::take(&mut self.family), items }
    }

    /// What follows belongs to step `n` of a drawing shown step by step,
    /// inside the steps opened before it.
    pub fn step(&mut self, n: usize) {
        self.parts.push(Part::Step(n));
    }

    /// What follows belongs to no step.
    pub fn end_steps(&mut self) {
        self.parts.push(Part::Rest);
    }

    pub fn path(&mut self, d: impl AsRef<str>, ink: Ink<'_>) {
        let d = d.as_ref();
        if d.is_empty() {
            return;
        }
        let width = ink.width.unwrap_or(1.);
        let stroke = ink.stroke.filter(|s| !s.is_empty());
        let drawn = stroke.filter(|_| width > 0.);
        let fill = ink.fill.filter(|s| !s.is_empty());
        if let Some(items) = &mut self.items {
            let mut add = |color: &str, fill: bool| {
                let mut part = json!({"type":"path","d":d,"fill":fill,"color":color});
                if !fill {
                    part["strokeWidth"] = width.into();
                    if let Some(cap) = ink.cap {
                        part["lineCap"] = cap.into();
                    }
                    if let Some(join) = ink.join {
                        part["lineJoin"] = join.into();
                    }
                    if let Some(dash) = ink.dash.as_ref().filter(|d| !d.is_empty()) {
                        part["dash"] = json!(dash);
                    }
                }
                if let Some(alpha) = ink.opacity.filter(|a| *a < 1.) {
                    part["opacity"] = alpha.into();
                }
                items.push(part);
            };
            if let Some(color) = fill {
                add(color, true);
            }
            if let Some(color) = drawn {
                add(color, false);
            }
        }
        let mut head = format!("d=\"{d}\" fill=\"{}\"", escape(fill.unwrap_or("none")));
        if let Some(stroke) = drawn {
            self.thinnest = self.thinnest.min(width);
            write!(head, " stroke=\"{}\"", escape(stroke)).unwrap();
        }
        let mut tail = String::new();
        if stroke.is_some() {
            if let Some(cap) = ink.cap {
                write!(tail, " stroke-linecap=\"{cap}\"").unwrap();
            }
            if let Some(join) = ink.join {
                write!(tail, " stroke-linejoin=\"{join}\"").unwrap();
            }
            if let Some(dash) = ink.dash.filter(|d| !d.is_empty()) {
                let dash: Vec<String> = dash.into_iter().map(num).collect();
                write!(tail, " stroke-dasharray=\"{}\"", dash.join(" ")).unwrap();
            }
        }
        if let Some(opacity) = ink.opacity.filter(|o| *o < 1.) {
            write!(tail, " opacity=\"{}\"", num(opacity)).unwrap();
        }
        self.parts.push(Part::Path(head, drawn.map(|_| width), tail));
    }

    /// One line of words with its baseline at `y`.
    pub fn text(&mut self, x: f64, y: f64, text: &str, t: Type<'_>) {
        if text.chars().all(is_space) {
            return;
        }
        self.smallest = self.smallest.min(t.size);
        if let Some(items) = &mut self.items {
            let weight = t.weight.unwrap_or(400);
            let mut part = json!({
                "type":"text","x":x,"y":y,"text":text,"sizePx":t.size,"bold":weight >= 600,
                "italic":t.italic,"color":t.color,"weight":weight,
            });
            if let Some(family) = t.family.filter(|f| !f.is_empty() && *f != self.family) {
                part["family"] = family.into();
            }
            match t.anchor {
                Anchor::Start => {}
                Anchor::Middle => part["anchor"] = "middle".into(),
                Anchor::End => part["anchor"] = "end".into(),
            }
            items.push(part);
        }
        let mut out = format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"{}\" font-size=\"{}\"",
            num(x),
            num(y),
            escape(&families(t.family.unwrap_or(&self.family))),
            num(t.size)
        );
        if let Some(weight) = t.weight.filter(|w| *w != 400) {
            write!(out, " font-weight=\"{weight}\"").unwrap();
        }
        if t.italic {
            out.push_str(" font-style=\"italic\"");
        }
        write!(out, " fill=\"{}\"", escape(t.color)).unwrap();
        match t.anchor {
            Anchor::Start => {}
            Anchor::Middle => out.push_str(" text-anchor=\"middle\""),
            Anchor::End => out.push_str(" text-anchor=\"end\""),
        }
        write!(out, ">{}</text>", escape(text)).unwrap();
        self.parts.push(Part::Text(out));
    }

    /// The document, `title` and `desc` naming it for screen readers. No
    /// stroke is thinner than `least`.
    pub fn finish(self, width: f64, height: f64, title: &str, desc: &str, least: f64) -> Document {
        let (w, h) = (num(width), num(height));
        let mut out =
            format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">");
        if !title.is_empty() {
            write!(out, "<title>{}</title>", escape(title)).unwrap();
        }
        if !desc.is_empty() {
            write!(out, "<desc>{}</desc>", escape(desc)).unwrap();
        }
        let mut steps = 0;
        for part in &self.parts {
            match part {
                Part::Path(head, width, tail) => {
                    write!(out, "<path {head}").unwrap();
                    if let Some(width) = width {
                        write!(out, " stroke-width=\"{}\"", num(width.max(least))).unwrap();
                    }
                    write!(out, "{tail}/>").unwrap();
                }
                Part::Text(text) => out.push_str(text),
                Part::Step(n) => {
                    steps += 1;
                    write!(out, "<g data-pt-step=\"{n}\">").unwrap();
                }
                Part::Rest => out.push_str(&"</g>".repeat(std::mem::take(&mut steps))),
            }
        }
        out.push_str(&"</g>".repeat(steps));
        out.push_str("</svg>");
        let known = |n: f64| if n.is_finite() { n } else { 0. };
        Document { svg: out, min_stroke: known(self.thinnest.max(least)), min_text: known(self.smallest) }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Pt {
    pub x: f64,
    pub y: f64,
}

pub(crate) const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// The length of a vector, the same to the last bit on every target.
pub(crate) fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    let most = a.max(b);
    if most == 0. {
        return 0.;
    }
    let (mut sum, mut lost) = (0., 0.);
    for n in [a / most, b / most] {
        let add = n * n - lost;
        let next = sum + add;
        lost = (next - sum) - add;
        sum = next;
    }
    f64::sqrt(sum) * most
}

/// A path written with its lengths to two decimals.
macro_rules! d {
    ($format:literal $(, $n:expr)* $(,)?) => {
        format!($format $(, $crate::text::num($n))*)
    };
}
pub(crate) use d;

/// A rectangle with its corners rounded by `r`.
pub(crate) fn rect(x: f64, y: f64, w: f64, h: f64, r: f64) -> String {
    let r = r.min(w / 2.).min(h / 2.).max(0.);
    if r <= 0.01 {
        return d!("M{} {}H{}V{}H{}Z", x, y, x + w, y + h, x);
    }
    let q = num(r);
    let arc = |x, y| format!("A{q} {q} 0 0 1 {} {}", num(x), num(y));
    let mut out = d!("M{} {}H{}", x + r, y, x + w - r);
    out += &arc(x + w, y + r);
    out += &d!("V{}", y + h - r);
    out += &arc(x + w - r, y + h);
    out += &d!("H{}", x + r);
    out += &arc(x, y + h - r);
    out += &d!("V{}", y + r);
    out += &arc(x + r, y);
    out + "Z"
}

/// An ellipse as four cubic arcs.
#[rustfmt::skip]
pub(crate) fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> String {
    let k = 0.5522847498;
    d!("M{} {}C{} {} {} {} {} {}", cx - rx, cy, cx - rx, cy - ry * k, cx - rx * k, cy - ry, cx, cy - ry)
        + &d!("C{} {} {} {} {} {}", cx + rx * k, cy - ry, cx + rx, cy - ry * k, cx + rx, cy)
        + &d!("C{} {} {} {} {} {}", cx + rx, cy + ry * k, cx + rx * k, cy + ry, cx, cy + ry)
        + &d!("C{} {} {} {} {} {}Z", cx - rx * k, cy + ry, cx - rx, cy + ry * k, cx - rx, cy)
}

pub(crate) fn polyline(points: &[Pt]) -> String {
    points
        .iter()
        .enumerate()
        .map(|(i, p)| format!("{}{} {}", if i == 0 { 'M' } else { 'L' }, num(p.x), num(p.y)))
        .collect()
}

pub(crate) fn polygon(points: &[Pt]) -> String {
    polyline(points) + "Z"
}

/// Straight legs as a hand draws them: each one bowed a little and gone over
/// twice, always the same way for one `seed`.
pub(crate) fn sketch(points: &[Pt], closed: bool, seed: u32, amount: f64) -> String {
    let mut state = seed.max(1);
    let mut chance = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state) / f64::from(u32::MAX) * 2. - 1.
    };
    let mut points = points.to_vec();
    if closed {
        points.extend(points.first().copied());
    }
    let mut out = String::new();
    for _ in 0..2 {
        for leg in points.windows(2) {
            let (a, b) = (leg[0], leg[1]);
            let len = hypot(b.x - a.x, b.y - a.y);
            let j = amount.min(len * 0.04);
            let by = if len == 0. { 1. } else { len };
            let (nx, ny) = (-(b.y - a.y) / by, (b.x - a.x) / by);
            let bow = chance() * j * 1.5;
            let c = pt((a.x + b.x) / 2. + nx * bow, (a.y + b.y) / 2. + ny * bow);
            out += &d!("M{} {}", a.x + chance() * j, a.y + chance() * j);
            out += &d!("Q{} {} {} {}", c.x, c.y, b.x + chance() * j, b.y + chance() * j);
        }
    }
    out
}
