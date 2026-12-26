//! Bounded, native TeX expressions. The presentation tree can be read by
//! semantic publishers, assistive clients and the braille transcriber.
//! No font, graphics service, macro interpreter or filesystem is required.
mod chemistry;
mod drawing;
mod faces;
mod font;
mod macros;
pub use drawing::{MathFill, MathLayout, MathOptions, MathText};
pub use macros::Macros;
pub mod numbering;
mod parser;
mod symbols;
mod tables;

use crate::{Error, Result, xml::DoubleQuoted};
use std::fmt::{Display, Formatter, Write};

// TeX's delimiter class is independent of the visible glyph. In
// particular, \big(, \bigl( and \bigr( can have the same MathML.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Fence {
    #[default]
    None,
    Open,
    Close,
    Middle,
    Left,
    Right,
}

/// One element of the presentation tree. Element and attribute names are
/// always produced by the parser, never taken from user-provided markup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    name: &'static str,
    // TeX distinguishes an explicit operator from a multi-letter
    // identifier even when they have the same presentation MathML.
    operator: bool,
    pub(crate) fence: Fence,
    // Side labels do not change the interchange MathML of a row.
    tagged: bool,
    // A font command around this node no longer changes its face.
    settled: bool,
    text: String,
    attrs: Vec<(&'static str, String)>,
    children: Vec<Node>,
}
impl Node {
    fn token(name: &'static str, text: impl Into<String>) -> Self {
        Self {
            name,
            fence: Fence::None,
            operator: false,
            tagged: false,
            settled: false,
            text: text.into(),
            attrs: vec![],
            children: vec![],
        }
    }
    fn group(name: &'static str, children: Vec<Self>) -> Self {
        Self { children, ..Self::token(name, "") }
    }
    fn settled(mut self) -> Self {
        self.settled = true;
        self
    }
    fn delimiter(mut self, fence: Fence) -> Self {
        self.fence = fence;
        self
    }
    fn row(children: Vec<Self>) -> Self {
        Self::group("mrow", children)
    }
    fn one(mut children: Vec<Self>) -> Self {
        if children.len() == 1 { children.pop().unwrap() } else { Self::row(children) }
    }
    fn attr(mut self, key: &'static str, value: impl Into<String>) -> Self {
        self.attrs.push((key, value.into()));
        self
    }
    /// Presentation MathML element name, without namespace prefix.
    pub fn name(&self) -> &'static str {
        self.name
    }
    /// Raw Unicode text of a leaf. Containers have no text of their own.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Direct children in authored order.
    pub fn children(&self) -> &[Self] {
        &self.children
    }
    /// An explicitly assigned MathML attribute.
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_str())
    }
    /// All attributes, in stable output order.
    pub fn attributes(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.attrs.iter().map(|(k, v)| (*k, v.as_str()))
    }
    fn xml(&self, out: &mut Formatter<'_>, prefix: &str) -> std::fmt::Result {
        write!(out, "<{prefix}{}", self.name)?;
        for (k, v) in &self.attrs {
            write!(out, " {k}=\"{}\"", DoubleQuoted(v))?
        }
        out.write_char('>')?;
        if !self.text.is_empty() {
            write!(out, "{}", DoubleQuoted(&self.text))?
        }
        for child in &self.children {
            child.xml(out, prefix)?
        }
        write!(out, "</{prefix}{}>", self.name)
    }
}

/// A parsed formula. Source, display mode and any explicit equation labels
/// are kept independently of the visual layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formula {
    tex: String,
    display: bool,
    root: Node,
    labels: Vec<String>,
    unknown: Vec<String>,
}
impl Formula {
    pub(crate) fn literal(tex: &str, display: bool) -> Self {
        Self {
            tex: tex.to_owned(),
            display,
            root: Node::token("mtext", tex).attr("mathcolor", "red"),
            labels: vec![],
            unknown: vec![],
        }
    }
    /// Parse an expression only within the supported grammar. Unsupported
    /// control sequences and malformed groups return a structured error so
    /// an exporter can preserve the original source with a diagnostic.
    pub fn parse(tex: &str, display: bool) -> Result<Self> {
        Self::read(tex, display, false)
    }
    /// Preserve unknown commands as marked literal text for inspection and
    /// interoperability. Consumers must surface [Formula::unknown_macros].
    /// Commands are never executed or expanded by a host.
    pub fn inspect(tex: &str, display: bool) -> Result<Self> {
        Self::read(tex, display, true)
    }
    fn read(tex: &str, display: bool, recover: bool) -> Result<Self> {
        if tex.len() > 65_536 {
            return Err(Error::Limit("formula length"));
        }
        let (root, labels, unknown) = parser::parse(tex, display, recover)?;
        Ok(Self { tex: tex.to_owned(), display, root, labels, unknown })
    }
    /// Uninterpreted commands in the order first encountered. Always
    /// empty on successful strict parsing.
    pub fn unknown_macros(&self) -> &[String] {
        &self.unknown
    }
    /// Elements outside MathML Core in first-occurrence order. A Core-only
    /// consumer may display the contents without the enclosing notation.
    pub fn unsupported(&self) -> Vec<&'static str> {
        fn walk(n: &Node, names: &mut Vec<&'static str>) {
            if matches!(n.name, "menclose" | "maction" | "mfenced" | "mglyph" | "mlabeledtr")
                && !names.contains(&n.name)
            {
                names.push(n.name);
            }
            for child in &n.children {
                walk(child, names)
            }
        }
        let mut names = Vec::new();
        walk(&self.root, &mut names);
        names
    }
    /// Original TeX, before conversion.
    pub fn tex(&self) -> &str {
        &self.tex
    }
    /// Whether this is a standalone formula.
    pub fn display(&self) -> bool {
        self.display
    }
    /// The top-level presentation row.
    pub fn root(&self) -> &Node {
        &self.root
    }
    /// Explicit equation labels to place alongside this expression.
    pub fn labels(&self) -> &[String] {
        &self.labels
    }
    /// MathML with the TeX source preserved as a semantic annotation.
    pub fn mathml(&self) -> String {
        Markup(self, false).to_string()
    }
    /// MathML in the mml namespace used by JATS and BITS.
    pub fn prefixed_mathml(&self) -> String {
        Markup(self, true).to_string()
    }
}
struct Markup<'a>(&'a Formula, bool);
impl Display for Markup<'_> {
    fn fmt(&self, out: &mut Formatter<'_>) -> std::fmt::Result {
        let prefix = if self.1 { "mml:" } else { "" };
        let attr = if self.1 { ":mml" } else { "" };
        let display = if self.0.display { " display=\"block\"" } else { "" };
        let tex = DoubleQuoted(&self.0.tex);
        write!(
            out,
            "<{prefix}math xmlns{attr}=\"http://www.w3.org/1998/Math/MathML\"{display} alttext=\"{tex}\"><{prefix}semantics>"
        )?;
        self.0.root.xml(out, prefix)?;
        write!(
            out,
            "<{prefix}annotation encoding=\"application/x-tex\">{tex}</{prefix}annotation></{prefix}semantics></{prefix}math>"
        )
    }
}
