//! One system as Verovio draws it, reduced to painted items: outlines with
//! every transformation worked in, and words. The drawing written from them
//! needs no style sheet, no references and no nested views.
use super::path::{Baked, Matrix, bake, numbers};
use super::text::Faces;
use roxmltree::{Document, Node};
use std::collections::HashMap;
use std::fmt::Write;

/// Classes set in bold or italics by the style sheet of Verovio.
const BOLD: [&str; 4] = ["ending", "fing", "reh", "tempo"];
const ITALIC: [&str; 3] = ["dir", "dynam", "mNum"];
/// Bar numbers.
const NUMBER: &str = "mNum";
/// Breaks of a section, a page or a system, which the style sheet hides.
const HIDDEN: &str = "placeholder";

#[derive(Clone, Copy, PartialEq)]
enum Anchor {
    Start,
    Middle,
    End,
}

/// Words set at one size on one baseline.
struct Run {
    text: String,
    size: f64,
    bold: bool,
    italic: bool,
    /// Below the baseline of the first run.
    drop: f64,
    /// Room before it.
    gap: f64,
}

struct Words {
    at: (f64, f64),
    text: String,
    size: f64,
    bold: bool,
    italic: bool,
    anchor: Anchor,
    /// A word of several sizes or baselines, such as a chord symbol and its
    /// raised figure.
    runs: Vec<Run>,
}

struct Stroke {
    width: f64,
    cap: Option<String>,
}

enum Item {
    Path { path: Baked, stroke: Option<Stroke> },
    Words(Words),
}

/// The items of a system, in pixels of the page.
pub(super) struct System {
    items: Vec<Item>,
    pub height: f64,
}

#[derive(Clone, Copy)]
struct Scope {
    matrix: Matrix,
    bold: bool,
    italic: bool,
    stroke: Option<f64>,
}

fn attribute(node: Node<'_, '_>, name: &str) -> Option<f64> {
    numbers(node.attribute(name)?).first().copied()
}

fn value(node: Node<'_, '_>, name: &str) -> f64 {
    attribute(node, name).unwrap_or(0.)
}

fn polygon(points: &str, closed: bool) -> String {
    let mut out = String::new();
    for (i, p) in numbers(points).as_chunks::<2>().0.iter().enumerate() {
        let op = if i == 0 { 'M' } else { 'L' };
        write!(out, "{op}{} {}", p[0], p[1]).expect("write to a string");
    }
    if closed && !out.is_empty() {
        out.push('Z');
    }
    out
}

/// An ellipse as four curves.
fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> String {
    let (ox, oy) = (rx * 0.5522847498, ry * 0.5522847498);
    let (l, r, t, b) = (cx - rx, cx + rx, cy - ry, cy + ry);
    format!(
        "M{l} {cy}C{l} {} {} {t} {cx} {t}C{} {t} {r} {} {r} {cy}C{r} {} {} {b} {cx} {b}C{} {b} {l} {} {l} {cy}Z",
        cy - oy,
        cx - ox,
        cx + ox,
        cy - oy,
        cy + oy,
        cx + ox,
        cx - ox,
        cy + oy
    )
}

/// Straight segments alone: a line, never a shape to fill.
fn straight(d: &str) -> bool {
    d.bytes().all(|b| {
        !b.is_ascii_alphabetic() || matches!(b, b'M' | b'm' | b'L' | b'l' | b'H' | b'h' | b'V' | b'v' | b'e' | b'E')
    })
}

/// What a `<text>` or `<tspan>` hands down to those inside.
#[derive(Clone, Copy)]
struct Set<'a> {
    size: f64,
    weight: Option<&'a str>,
    style: Option<&'a str>,
}

/// The runs of a `<text>`. A shift of the baseline goes on to those after.
fn runs(node: Node<'_, '_>, above: Set<'_>, drop: &mut f64, out: &mut Vec<Run>) {
    let own = Set {
        size: attribute(node, "font-size").unwrap_or(above.size),
        weight: node.attribute("font-weight").or(above.weight),
        style: node.attribute("font-style").or(above.style),
    };
    let mut gap = value(node, "dx");
    *drop += value(node, "dy");
    let text: String = node.children().filter(Node::is_text).filter_map(|n| n.text()).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.is_empty() {
        let (bold, italic) = (own.weight == Some("bold"), own.style == Some("italic"));
        out.push(Run { text, size: own.size, bold, italic, drop: *drop, gap });
        gap = 0.;
    }
    for child in node.children().filter(|n| n.has_tag_name("tspan") || n.tag_name().name() == "tspan") {
        let first = out.len();
        runs(child, own, drop, out);
        if let Some(run) = out.get_mut(first) {
            run.gap += gap;
            gap = 0.;
        }
    }
}

struct Reader<'a, 'input> {
    shared: HashMap<&'a str, Node<'a, 'input>>,
    remaining: usize,
    numbered: bool,
    items: Vec<Item>,
}

impl<'a, 'input> Reader<'a, 'input> {
    fn outline(&mut self, node: Node<'_, '_>, d: &str, scope: &Scope) {
        if d.is_empty() {
            return;
        }
        let name = node.tag_name().name();
        let stroke = scope.stroke.filter(|w| *w > 0.);
        // Staff, ledger and bar lines are stroked, and their fill paints
        // nothing. Slurs and ties are both filled and stroked.
        let line = stroke.is_some() && name == "path" && straight(d);
        if node.attribute("fill") != Some("none") && name != "polyline" && !line {
            self.items.push(Item::Path { path: bake(d, &scope.matrix), stroke: None });
        }
        if let Some(width) = stroke {
            let cap = node.attribute("stroke-linecap").map(str::to_owned);
            let stroke = Some(Stroke { width: width * scope.matrix.length(), cap });
            self.items.push(Item::Path { path: bake(d, &scope.matrix), stroke });
        }
    }

    fn words(&mut self, node: Node<'_, '_>, scope: &Scope) {
        let mut all = Vec::new();
        runs(node, Set { size: 0., weight: None, style: None }, &mut 0., &mut all);
        all.retain(|run| run.size > 0.);
        let Some(first) = all.first() else { return };
        let size = first.size;
        let k = scope.matrix.length();
        let plain = all.iter().all(|r| r.size == size && r.drop == 0. && r.gap == 0.);
        let words = Words {
            at: scope.matrix.point(value(node, "x"), value(node, "y")),
            text: all.iter().map(|r| r.text.as_str()).collect(),
            size: size * k,
            bold: scope.bold || all.iter().any(|r| r.bold),
            italic: scope.italic || all.iter().any(|r| r.italic),
            anchor: match node.attribute("text-anchor") {
                Some("middle") => Anchor::Middle,
                Some("end") => Anchor::End,
                _ => Anchor::Start,
            },
            runs: if plain {
                vec![]
            } else {
                all.into_iter().map(|r| Run { size: r.size * k, drop: r.drop * k, gap: r.gap * k, ..r }).collect()
            },
        };
        self.items.push(Item::Words(words));
    }

    fn walk(&mut self, node: Node<'a, 'input>, above: &Scope, depth: usize) -> Option<()> {
        // A system has a shallow hierarchy. Stop the entire drawing on
        // recursive definitions or excessive nesting, including through use.
        if depth >= 64 {
            return None;
        }
        let classes = || node.attribute("class").unwrap_or_default().split_whitespace();
        if classes().any(|c| c == HIDDEN || c == NUMBER && !self.numbered) {
            return Some(());
        }
        let mut scope = Scope {
            bold: above.bold || classes().any(|c| BOLD.contains(&c)),
            italic: above.italic || classes().any(|c| ITALIC.contains(&c)),
            stroke: attribute(node, "stroke-width").or(above.stroke),
            matrix: above.matrix,
        };
        if let Some(transform) = node.attribute("transform") {
            scope.matrix = scope.matrix.then(Matrix::read(transform));
        }
        let number = |name| value(node, name);
        match node.tag_name().name() {
            "defs" | "style" | "desc" | "title" | "svg" => {}
            "use" => {
                let link = node.attributes().find(|a| a.name() == "href").map_or("", |a| a.value());
                if let Some(target) = link.strip_prefix('#').and_then(|id| self.shared.get(id)).copied() {
                    self.remaining = self.remaining.checked_sub(target.range().len())?;
                    scope.matrix = scope.matrix.then(Matrix::translate(number("x"), number("y")));
                    self.walk(target, &scope, depth + 1)?;
                }
            }
            "path" => self.outline(node, node.attribute("d").unwrap_or_default(), &scope),
            "rect" => {
                let (x, y, w, h) = (number("x"), number("y"), number("width"), number("height"));
                let d = format!("M{x} {y}L{} {y}L{} {}L{x} {}Z", x + w, x + w, y + h, y + h);
                self.outline(node, &d, &scope);
            }
            "polygon" => self.outline(node, &polygon(node.attribute("points").unwrap_or_default(), true), &scope),
            "polyline" => {
                scope.stroke = scope.stroke.or(Some(1.));
                self.outline(node, &polygon(node.attribute("points").unwrap_or_default(), false), &scope);
            }
            "ellipse" | "circle" => {
                let radius = |name| attribute(node, name).unwrap_or_else(|| number("r"));
                self.outline(node, &ellipse(number("cx"), number("cy"), radius("rx"), radius("ry")), &scope);
            }
            "text" => self.words(node, &scope),
            _ => {
                for child in node.children().filter(Node::is_element) {
                    self.walk(child, &scope, depth + 1)?;
                }
            }
        }
        Some(())
    }
}

/// Reads the drawing of a system to be `width` wide, with or without its
/// bar numbers. None when it is not one of Verovio's.
pub(super) fn read(svg: &str, width: f64, numbered: bool) -> Option<System> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let tree = Document::parse_with_options(svg, options).ok()?;
    let is_svg = |n: &Node<'_, '_>| n.tag_name().name() == "svg";
    let root = Some(tree.root_element()).filter(is_svg)?;
    let page = root.children().find(is_svg).unwrap_or(root);
    let view = numbers(page.attribute("viewBox")?);
    let &[x, y, w, h] = &view[..] else { return None };
    if w <= 0. || h <= 0. || !view.iter().all(|n| n.is_finite()) {
        return None;
    }
    let scale = width / w;
    if !(h * scale).is_finite() || h * scale <= 0. {
        return None;
    }
    // Text spans have their own recursive walk with no shared references.
    if tree.descendants().any(|n| n.tag_name().name() == "tspan" && n.ancestors().nth(64).is_some()) {
        return None;
    }
    let matrix = Matrix::scale(scale, scale).then(Matrix::translate(-x, -y));
    let shared = root.descendants().filter(|n| n.tag_name().name() == "defs").flat_map(|n| n.children());
    let shared = shared.filter_map(|n| Some((n.attribute("id")?, n))).collect();
    // Bound the extra work of expanding reused definitions. Charge a
    // local target each time it is visited, including nested references.
    let remaining = svg.len().saturating_mul(128).clamp(1 << 20, 64 << 20);
    let mut reader = Reader { shared, numbered, items: vec![], remaining };
    let scope = Scope { matrix, bold: false, italic: false, stroke: None };
    for child in page.children().filter(Node::is_element) {
        reader.walk(child, &scope, 0)?;
    }
    Some(System { items: reader.items, height: h * scale })
}

impl System {
    /// Sets the words in their own face. Verovio spaces lyrics by Times, so
    /// a word that is wider in `family` is set that much smaller, and the
    /// runs of a word of several sizes go side by side.
    pub fn set(&mut self, faces: &mut Faces<'_>, family: &str) {
        let mut out = Vec::with_capacity(self.items.len());
        for item in std::mem::take(&mut self.items) {
            match item {
                Item::Words(words) if !words.runs.is_empty() => {
                    let set = |r: &Run| (r.bold || words.bold, r.italic || words.italic);
                    let widths: Vec<f64> = words
                        .runs
                        .iter()
                        .map(|r| r.gap + faces.width(family, &r.text, r.size, set(r).0, set(r).1))
                        .collect();
                    let total: f64 = widths.iter().sum();
                    let mut x = words.at.0 - total * words.anchor.part();
                    for (run, width) in words.runs.iter().zip(widths) {
                        let (bold, italic) = set(run);
                        out.push(Item::Words(Words {
                            at: (x + run.gap, words.at.1 + run.drop),
                            text: run.text.clone(),
                            size: run.size,
                            bold,
                            italic,
                            anchor: Anchor::Start,
                            runs: vec![],
                        }));
                        x += width;
                    }
                }
                item => out.push(item),
            }
        }
        for item in &mut out {
            if let Item::Words(words) = item {
                words.size *= faces.fit(family, &words.text, words.bold, words.italic);
            }
        }
        self.items = out;
    }

    /// Leftmost point that the system paints. A brace, a bracket or half a
    /// bar number stands left of the staves.
    pub fn left(&self, faces: &mut Faces<'_>, family: &str) -> f64 {
        let left = self.items.iter().map(|item| match item {
            Item::Path { path, .. } => path.left,
            Item::Words(w) if w.anchor == Anchor::Start => w.at.0,
            Item::Words(w) => w.at.0 - faces.width(family, &w.text, w.size, w.bold, w.italic) * w.anchor.part(),
        });
        left.fold(0., f64::min)
    }

    /// The items a host can render directly before rounding for SVG.
    pub fn items(&self) -> serde_json::Value {
        use serde_json::{Value, json};
        let item = |item: &Item| match item {
            Item::Path { path, stroke } => {
                let mut v = json!({"type":"path","d":path.d,"fill":stroke.is_none()});
                if let Some(stroke) = stroke {
                    v["strokeWidth"] = stroke.width.into();
                    if let Some(cap) = &stroke.cap {
                        v["lineCap"] = cap.as_str().into();
                    }
                }
                v
            }
            Item::Words(t) => {
                let mut v = json!({"type":"text","x":t.at.0,"y":t.at.1,"text":t.text,
                    "sizePx":t.size,"bold":t.bold,"italic":t.italic});
                match t.anchor {
                    Anchor::Middle => v["anchor"] = "middle".into(),
                    Anchor::End => v["anchor"] = "end".into(),
                    Anchor::Start => {}
                }
                v
            }
        };
        Value::Array(self.items.iter().map(item).collect())
    }

    /// A drawing of outlines and words in the ink of the style.
    pub fn svg(&self, width: f64, family: &str) -> String {
        let (w, h) = (round(width), round(self.height));
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"{}\">",
            escape(family)
        );
        for item in &self.items {
            match item {
                Item::Path { path, stroke: None } => {
                    write!(out, "<path d=\"{}\" fill=\"currentColor\"/>", path.d)
                }
                Item::Path { path, stroke: Some(stroke) } => {
                    let cap = stroke.cap.as_deref().map(|cap| format!(" stroke-linecap=\"{}\"", escape(cap)));
                    let (width, cap) = (round(stroke.width), cap.unwrap_or_default());
                    write!(
                        out,
                        "<path d=\"{}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"{width}\"{cap}/>",
                        path.d
                    )
                }
                Item::Words(t) => {
                    let (x, y, size) = (round(t.at.0), round(t.at.1), round(t.size));
                    let bold = if t.bold { " font-weight=\"bold\"" } else { "" };
                    let italic = if t.italic { " font-style=\"italic\"" } else { "" };
                    let anchor = match t.anchor {
                        Anchor::Start => "",
                        Anchor::Middle => " text-anchor=\"middle\"",
                        Anchor::End => " text-anchor=\"end\"",
                    };
                    let text = escape(&t.text);
                    write!(
                        out,
                        "<text x=\"{x}\" y=\"{y}\" font-size=\"{size}\"{bold}{italic}{anchor} fill=\"currentColor\">{text}</text>"
                    )
                }
            }
            .expect("write to a string");
        }
        out.push_str("</svg>");
        out
    }
}

impl Anchor {
    /// Part of the width that goes before the point.
    fn part(self) -> f64 {
        match self {
            Self::Start => 0.,
            Self::Middle => 0.5,
            Self::End => 1.,
        }
    }
}

/// Two decimals.
fn round(n: f64) -> f64 {
    let n = (n * 100. + 0.5).floor() / 100.;
    if n == 0. { 0. } else { n }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
