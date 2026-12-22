//! Source-preserving comic script model.
use super::{Split, parse::space};
use crate::{
    Offset, Point,
    markup::{Attributes, Text},
};
use std::{collections::BTreeMap, ops::Range};

/// Authored comic container.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// A page or a two-page spread.
    Page,
    /// An embedded strip.
    Strip,
}

/// Purpose of a lettering instruction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    /// A named speaker's line.
    Speech,
    /// Narration, including recovered unlabelled lines.
    Caption,
    /// A sound effect.
    Sound,
    /// An editorial note.
    Note,
}

/// Desired orientation of text inside one balloon.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Writing {
    /// Vertical lettering.
    Vertical,
    /// Horizontal lettering.
    Horizontal,
}

/// Requested placement of a balloon, before collision handling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    /// A fraction of the full artwork, including any cropped region.
    At(Point),
    /// A logical edge or corner such as `top-start`.
    Keyword(&'static str),
}

/// Values and their source positions, relative to the opening fence in
/// UTF-16. The last occurrence wins. Bare flags have an empty value range.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Properties {
    /// Resolved key and value pairs. Includes unknown keys for preflight.
    pub values: Attributes,
    /// Editable value intervals, including style flags.
    pub sources: BTreeMap<String, Range<usize>>,
    /// Inside the braces. Empty at the insertion point for a bare page or strip.
    pub range: Option<Range<usize>>,
}

impl Properties {
    /// Get a trimmed attribute. Returns an empty string for a bare flag.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(|s| s.trim_matches(space))
    }
    /// Read a boolean attribute, distinguishing an absent key from an explicit negative.
    pub fn flag(&self, key: &str) -> Option<bool> {
        self.get(key).map(|s| !(s.eq_ignore_ascii_case("false") || s.eq_ignore_ascii_case("no") || s == "0"))
    }
}

/// One logical line, with continuations joined. All ranges use fence-local
/// UTF-16 units. The rich text retains its own compact map into `content`.
#[derive(Clone, Debug, PartialEq)]
pub struct Utterance {
    /// Speaker or reserved label.
    pub key: String,
    /// Interpretation of the key.
    pub role: Role,
    /// Label, empty for an unlabelled caption.
    pub label: Range<usize>,
    /// Text including Markdown delimiters.
    pub content: Range<usize>,
    /// Authored settings.
    pub properties: Properties,
    /// Positional style names in author order.
    pub styles: Vec<String>,
    /// Text as displayed, before line composition.
    pub text: Text,
    /// Nested directional spans in the displayed text, in opening order.
    pub isolates: Box<[crate::markup::Isolate]>,
    /// Found outside a panel or missing its label.
    pub stray: bool,
}

impl Utterance {
    /// Line including its label. An empty line ends at the label.
    pub fn source(&self) -> Range<usize> {
        self.label.start..if self.content.is_empty() { self.label.end } else { self.content.end }
    }
    /// Convert a character offset to its fence-local source position.
    pub fn original(&self, unit: usize) -> Option<usize> {
        Some(self.content.start + self.text.original(unit)?)
    }
    /// Named speaker, excluding reserved script roles.
    pub fn speaker(&self) -> Option<&str> {
        (self.role == Role::Speech).then_some(&self.key)
    }
    /// Explicit style, then the first positional style.
    pub fn style(&self) -> Option<&str> {
        self.properties.get("style").filter(|s| !s.is_empty()).or_else(|| self.styles.first().map(String::as_str))
    }
    /// Requested position, if recognized.
    pub fn placement(&self) -> Option<Placement> {
        let v = self.properties.get("at")?;
        ["top-start", "top-end", "bottom-start", "bottom-end", "top", "bottom"]
            .into_iter()
            .find(|&s| s == v)
            .map(Placement::Keyword)
            .or_else(|| parse_point(v).map(Placement::At))
    }
    /// Requested tail target, in artwork coordinates.
    pub fn target(&self) -> Option<Point> {
        parse_point(self.properties.get("to")?)
    }
    /// Tail policy or named side, if recognized.
    pub fn tail(&self) -> Option<&str> {
        self.properties
            .get("tail")
            .filter(|s| matches!(*s, "none" | "auto" | "top" | "bottom" | "start" | "end" | "left" | "right"))
    }
    /// Clockwise rotation in degrees.
    pub fn rotation(&self) -> Option<f64> {
        number(self.properties.get("rotate")?)
    }
    /// Skew in degrees.
    pub fn skew(&self) -> Option<f64> {
        number(self.properties.get("skew")?)
    }
    /// Positive size multiplier.
    pub fn size(&self) -> Option<f64> {
        number(self.properties.get("size")?).filter(|n| *n > 0.0)
    }
    /// Explicit mode has priority over the two flags.
    pub fn writing(&self) -> Option<Writing> {
        let p = &self.properties;
        let mode = p.get("mode").unwrap_or_default();
        if mode.eq_ignore_ascii_case("vertical") {
            Some(Writing::Vertical)
        } else if mode.eq_ignore_ascii_case("horizontal") {
            Some(Writing::Horizontal)
        } else if p.flag("vertical") == Some(true) {
            Some(Writing::Vertical)
        } else if p.flag("horizontal") == Some(true) {
            Some(Writing::Horizontal)
        } else {
            None
        }
    }
}

/// One instruction, in authored reading order.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    /// Frame, art and presentation settings.
    pub properties: Properties,
    /// Full instruction including its content.
    pub source: Range<usize>,
    /// Trimmed `::panel` header. Empty for an implicit panel.
    pub header: Range<usize>,
    /// Authored Markdown for a text panel. Its body is excluded from lettering.
    pub text: Option<Range<usize>>,
    /// Logical order of the lettering instructions.
    pub items: Vec<Utterance>,
}

/// One page, spread or strip. All integer ranges are relative to the
/// beginning of this fence in UTF-16. Add the enclosing block start from
/// [ParsedChapter::range](crate::ParsedChapter::range) to address the chapter.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    /// Container kind.
    pub kind: Kind,
    /// Source settings, including an explicit split when present.
    pub properties: Properties,
    /// Explicit or inferred grid. Use [Self::split_units] to locate a token.
    pub split: Split,
    /// Panels in script order, independent of binding direction.
    pub panels: Vec<Panel>,
    /// Nonblank lines before the first panel.
    pub stray: Vec<Range<usize>>,
    /// Whether a closing delimiter was present.
    pub closed: bool,
    /// Extent through the closing line, or the end of the document.
    pub length: Offset,
}
impl Script {
    /// Project a split token or issue into this fence. All inferred tokens
    /// share the insertion point at the end of the opening attributes.
    pub fn split_units(&self, token: &Range<Offset>) -> Range<usize> {
        if let Some(r) = self.properties.sources.get("split") {
            r.start + token.start.utf16..r.start + token.end.utf16
        } else {
            let at = self.properties.range.as_ref().map_or(0, |r| r.end);
            at..at
        }
    }
}

fn number(s: &str) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    let v = s
        .strip_suffix(['°', 'x', 'X', '×'])
        .or_else(|| {
            let (prefix, end) = s.split_at_checked(s.len().checked_sub(3)?)?;
            end.eq_ignore_ascii_case("deg").then_some(prefix)
        })
        .unwrap_or(s)
        .trim_matches(space);
    if v.is_empty() {
        return Some(0.0);
    }
    v.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Parse fractional or percentage coordinates, without clamping authored
/// out-of-bounds positions. A percent sign applies to both numbers.
pub fn parse_point(v: &str) -> Option<Point> {
    fn coordinate(s: &str) -> Option<(f64, bool, &str)> {
        let n = s.strip_prefix('-').unwrap_or(s);
        let rest = n.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        let x = s[..s.len() - rest.len()].parse::<f64>().ok().filter(|a| a.is_finite())?;
        Some(match rest.trim_start_matches(space).strip_prefix('%') {
            Some(r) => (x, true, r),
            None => (x, false, rest),
        })
    }
    let (a, p, rest) = coordinate(v.trim_matches(space))?;
    let next = rest.trim_start_matches(space);
    let next = match next.strip_prefix(',') {
        Some(s) => s.trim_start_matches(space),
        None if rest[..rest.len() - next.len()].contains(' ') => next,
        _ => return None,
    };
    let (b, q, rest) = coordinate(next)?;
    if !rest.is_empty() {
        return None;
    }
    let scale = if p || q || a.abs() > 1.0 || b.abs() > 1.0 { 100.0 } else { 1.0 };
    Some(Point::new(a / scale, b / scale))
}
