//! Attribute lists, the names they may hold and the looks they give.
use crate::{
    model::{Shape, SourceStyle, Tip},
    pattern::re,
    text::{number, trim},
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Attr<'a> {
    pub value: &'a str,
    pub html: bool,
    pub line: usize,
}

/// Attributes in the order they were first written.
#[derive(Clone, Debug, Default)]
pub(super) struct Attrs<'a>(Vec<(&'a str, Attr<'a>)>);

impl<'a> Attrs<'a> {
    pub fn set(&mut self, name: &'a str, attr: Attr<'a>) {
        match self.0.iter_mut().find(|(n, _)| *n == name) {
            Some((_, old)) => *old = attr,
            None => self.0.push((name, attr)),
        }
    }
    pub fn over(mut self, others: &Self) -> Self {
        for &(name, attr) in &others.0 {
            self.set(name, attr);
        }
        self
    }
    pub fn get(&self, name: &str) -> Option<Attr<'a>> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
    }
    pub fn value(&self, name: &str) -> Option<&'a str> {
        self.get(name).map(|a| a.value)
    }
    /// Every attribute, those named by a whole number first.
    pub fn all(&self) -> Vec<(&'a str, Attr<'a>)> {
        let mut all = self.0.clone();
        all.sort_by_key(|(name, _)| {
            let n = name.parse::<u32>().ok().filter(|n| *n < u32::MAX && n.to_string() == *name);
            n.map_or((1, 0), |n| (0, n))
        });
        all
    }
    /// The words of `style`, in small letters.
    pub fn styles(&self) -> String {
        self.value("style").unwrap_or_default().to_lowercase()
    }
    pub fn classes(&self) -> Vec<String> {
        words(self.value("class").unwrap_or_default())
    }
    /// The colours and strokes it writes. Edges keep the kind of their line
    /// apart.
    pub fn look(&self, edge: bool) -> Option<SourceStyle> {
        let styles = self.styles();
        let has = |word: &str| re!(r"[\s,]+").split(&styles).contains(&word);
        let color = self.value("color");
        let mut out = SourceStyle {
            stroke: color.map(Into::into),
            fill: self.value("fillcolor").or(color.filter(|_| has("filled"))).map(Into::into),
            color: self.value("fontcolor").map(Into::into),
            stroke_width: self.value("penwidth").and_then(number).filter(|n| n.is_finite()),
            dash: !edge && (has("dashed") || has("dotted")),
            font_weight: None,
        };
        if !edge && has("bold") {
            out.stroke_width = Some(out.stroke_width.unwrap_or(0.).max(2.));
        }
        (!out.is_empty()).then_some(out)
    }
}

pub(super) fn words(s: &str) -> Vec<String> {
    s.split(crate::text::is_space).filter(|w| !w.is_empty()).map(Into::into).collect()
}

/// Whether the drawing takes this attribute from the source.
pub(super) fn is_read(name: &str) -> bool {
    matches!(
        name,
        "label"
            | "shape"
            | "style"
            | "color"
            | "fillcolor"
            | "fontcolor"
            | "penwidth"
            | "url"
            | "href"
            | "tooltip"
            | "class"
            | "xlabel"
            | "dir"
            | "arrowhead"
            | "arrowtail"
            | "headlabel"
            | "taillabel"
            | "minlen"
            | "rankdir"
            | "id"
    )
}

/// Whether the style of the book sets this attribute instead.
pub(super) fn is_look(name: &str) -> bool {
    matches!(
        name,
        "fontname"
            | "fontsize"
            | "bgcolor"
            | "labelfontsize"
            | "labelfontcolor"
            | "labelfontname"
            | "arrowsize"
            | "fixedsize"
            | "width"
            | "height"
            | "margin"
            | "pad"
            | "peripheries"
            | "gradientangle"
            | "pencolor"
            | "fontpath"
            | "dpi"
            | "size"
            | "ratio"
            | "labelloc"
            | "labeljust"
            | "labelangle"
            | "labeldistance"
            | "charset"
            | "outputorder"
            | "center"
    )
}

pub(super) fn shape(name: &str) -> Option<Shape> {
    Some(match name {
        "box" | "rect" | "rectangle" | "square" | "box3d" | "msquare" | "plaintext" | "plain" | "none"
        | "underline" | "record" => Shape::Rect,
        "ellipse" | "oval" | "egg" => Shape::Ellipse,
        "circle" => Shape::Circle,
        "doublecircle" => Shape::DoubleCircle,
        "point" => Shape::Start,
        "diamond" | "mdiamond" => Shape::Diamond,
        "hexagon" | "octagon" | "doubleoctagon" => Shape::Hexagon,
        "parallelogram" => Shape::Parallelogram,
        "trapezium" => Shape::Trapezoid,
        "invtrapezium" => Shape::TrapezoidAlt,
        "cylinder" => Shape::Cylinder,
        "note" => Shape::Note,
        "folder" | "tab" | "component" => Shape::Subroutine,
        "mrecord" => Shape::Round,
        _ => return None,
    })
}

/// What `arrowhead` and `arrowtail` name. An unknown one is an arrow.
pub(super) fn tip(name: &str) -> Tip {
    match name.to_lowercase().as_str() {
        "vee" | "open" => Tip::OpenArrow,
        "empty" | "onormal" | "invempty" => Tip::Triangle,
        "dot" | "odot" | "invdot" => Tip::Circle,
        "diamond" => Tip::Diamond,
        "odiamond" | "ediamond" => Tip::OpenDiamond,
        "tee" => Tip::Cross,
        "crow" => Tip::Many,
        "none" => Tip::None,
        _ => Tip::Arrow,
    }
}

/// A label without the backslashes that protect its signs.
pub(super) fn plain(s: &str) -> String {
    re!(r"\\(.)").replace(s, |m| m.at(1).into())
}

/// The fields of a record (`{<f0> a | b}`) as lines, without their ports.
pub(super) fn record(s: &str) -> String {
    let mut port = false;
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '<' => port = true,
            '>' => port = false,
            '{' | '}' => {}
            c if !port => out.push(c),
            _ => {}
        }
    }
    out.split('|').map(trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
}
