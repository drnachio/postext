//! Bounded, native TeX expressions. The presentation tree can be read by
//! semantic publishers, assistive clients and the braille transcriber.
//! No font, graphics service, macro interpreter or filesystem is required.
mod drawing;
mod font;
mod macros;
pub use drawing::{MathFill, MathLayout, MathOptions, MathPart, MathText};
pub use macros::Macros;
pub mod numbering;
#[cfg(feature = "publication")]
mod schema;
#[cfg(feature = "publication")]
mod speech;
#[cfg(feature = "publication")]
pub(crate) use speech::Names;
#[cfg(feature = "publication")]
pub use speech::SpeechStyle;
mod tex;

use crate::{Error, Result, xml::DoubleQuoted};
use std::fmt::{Display, Formatter, Write};

// What TeX knows of an element and MathML does not say. The class of a
// row depends on its place, so it is settled once, by the reader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tex {
    /// Atom class: ord, op, bin, rel, open, close, punct, inner, vcenter.
    pub class: i8,
    /// Class of the element by itself, before its neighbours change it. In
    /// particular, \big(, \bigl( and \bigr( can have the same MathML.
    pub own: i8,
    /// Class of the atom before it. Negative when there is none.
    pub prev: i8,
    pub level: u8,
    /// Bits of the operator table, or the two accent sides of limits.
    pub flags: u8,
    /// Bits of this list.
    pub marks: u16,
    /// Child on the way to the operator the element is built on, plus one.
    pub core: u16,
    /// Place of a cell: center, left, right, then baseline, top, bottom, center.
    pub align: [u8; 2],
}
impl Tex {
    // Accents of limits, next to the operator bits.
    pub const OVER: u8 = 64;
    pub const UNDER: u8 = 128;
    /// The atom before it or this one is in a script size.
    pub const SCRIPT: u16 = 1;
    pub const DISPLAY: u16 = 2;
    pub const CRAMPED: u16 = 4;
    /// A braced atom, which MathML writes as a row.
    pub const ATOM: u16 = 8;
    /// Rows without the usual height of a line.
    pub const RAGGED: u16 = 16;
    /// The second design of a sign.
    pub const VARIANT: u16 = 32;
    /// A mark of no width over its base.
    pub const ACCENT: u16 = 64;
    /// A mark that takes the accent designs.
    pub const ABOVE: u16 = 128;
    pub const PRIMES: u16 = 256;
    /// A sign without spaces, though no attribute says so.
    pub const FLAT: u16 = 512;
    /// The outermost element built on one operator.
    pub const TOP: u16 = 1024;
    /// A fraction between its own delimiters.
    pub const DELIMITED: u16 = 2048;
    /// Corner scripts all set to the left.
    pub const LEFT: u16 = 4096;
    pub fn is(&self, mark: u16) -> bool {
        self.marks & mark != 0
    }
}

/// One element of the presentation tree. Element and attribute names are
/// always produced by the parser, never taken from user-provided markup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    name: &'static str,
    pub(crate) tex: Tex,
    // Several elements in the place of one, without a row of their own.
    inferred: bool,
    // A side label does not change the interchange MathML of a row.
    label: Option<Box<Node>>,
    text: String,
    attrs: Vec<(&'static str, String)>,
    children: Vec<Node>,
}
impl Node {
    fn token(name: &'static str, text: impl Into<String>) -> Self {
        Self {
            name,
            tex: Tex::default(),
            inferred: false,
            label: None,
            text: text.into(),
            attrs: vec![],
            children: vec![],
        }
    }
    fn group(name: &'static str, children: Vec<Self>) -> Self {
        Self { children, ..Self::token(name, "") }
    }
    fn row(children: Vec<Self>) -> Self {
        Self::group("mrow", children)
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
    /// A line of a proof tree with its premises and conclusion.
    #[cfg(feature = "publication")]
    pub(crate) fn inference(&self) -> bool {
        self.name == "mtable" && self.attribute("semantics").is_some_and(|s| s.starts_with("bspr_inferenceRule"))
    }
    /// An explicitly assigned MathML attribute.
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_str())
    }
    /// All attributes, in stable output order.
    pub fn attributes(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.attrs.iter().map(|(k, v)| (*k, v.as_str()))
    }
    fn xml(&self, out: &mut Formatter<'_>, how: Writing) -> std::fmt::Result {
        // An identifier without a letter only keeps a place for scripts.
        if self.name == "mi" && self.text.is_empty() {
            return Ok(());
        }
        let prefix = how.prefix();
        write!(out, "<{prefix}{}", self.name)?;
        for (k, v) in &self.attrs {
            match how {
                #[cfg(feature = "publication")]
                Writing::Valid => {
                    if let Some(v) = schema::value(k, v) {
                        write!(out, " {k}=\"{}\"", DoubleQuoted(&v))?
                    }
                }
                // The DTD of JATS has a list of variants, and it has no place
                // for the notes of the reader of proofs.
                #[cfg(feature = "publication")]
                Writing::Prefixed if v.starts_with("-tex-") || *k == "semantics" => {
                    if let Some(v) = schema::value(k, v) {
                        write!(out, " {k}=\"{}\"", DoubleQuoted(&v))?
                    }
                }
                _ => write!(out, " {k}=\"{}\"", DoubleQuoted(v))?,
            }
        }
        #[cfg(feature = "publication")]
        if let Some((k, v)) = schema::missing(self).filter(|_| how == Writing::Valid) {
            write!(out, " {k}=\"{v}\"")?
        }
        out.write_char('>')?;
        if !self.text.is_empty() {
            write!(out, "{}", DoubleQuoted(&self.text))?
        }
        for child in &self.children {
            #[cfg(feature = "publication")]
            if how != Writing::Plain && schema::counts(self.name) && child.name == "mi" && child.text.is_empty() {
                write!(out, "<{prefix}mrow></{prefix}mrow>")?;
                continue;
            }
            child.xml(out, how)?
        }
        write!(out, "</{prefix}{}>", self.name)
    }
}

/// Who reads the MathML.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Writing {
    Plain,
    /// In the namespace that JATS and BITS use.
    Prefixed,
    /// Only what the schema of MathML has.
    #[cfg(feature = "publication")]
    Valid,
}
impl Writing {
    fn prefix(self) -> &'static str {
        if self == Self::Prefixed { "mml:" } else { "" }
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
const MAX_TEX_BYTES: usize = 65_536;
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
    /// Prepare a single formula for interactive editing. The empty
    /// expression is a row with no ink. Incomplete syntax stays visible
    /// inside `merror` with a separate diagnostic. Resource limits still
    /// fail the request. Use [Formula::parse] for strict validation.
    pub fn preview(tex: &str, display: bool) -> Result<(Self, Option<String>)> {
        match Self::standalone(tex, display, true) {
            Ok(formula) => Ok((formula, None)),
            Err(Error::Unsupported(message)) => {
                let error = Node::group("merror", vec![Node::token("mtext", tex)]);
                Ok((
                    Self { tex: tex.into(), display, root: Node::row(vec![error]), labels: vec![], unknown: vec![] },
                    Some(message),
                ))
            }
            Err(other) => Err(other),
        }
    }

    pub(crate) fn standalone(tex: &str, display: bool, recover: bool) -> Result<Self> {
        if tex.len() <= MAX_TEX_BYTES && tex.trim().is_empty() {
            return Ok(Self { tex: tex.into(), display, root: Node::row(vec![]), labels: vec![], unknown: vec![] });
        }
        Self::read(tex, display, recover)
    }

    fn read(tex: &str, display: bool, recover: bool) -> Result<Self> {
        if tex.len() > MAX_TEX_BYTES {
            return Err(Error::Limit("formula length"));
        }
        let tex::Read { root, labels, unknown } = tex::read(tex, display)?;
        if let Some(name) = unknown.first().filter(|_| !recover) {
            return Err(Error::Unsupported(format!("TeX command {name}")));
        }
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
        Markup(self, Writing::Plain).to_string()
    }
    /// MathML in the mml namespace used by JATS and BITS.
    pub fn prefixed_mathml(&self) -> String {
        Markup(self, Writing::Prefixed).to_string()
    }
    /// MathML for a document that is checked against the schema, without the
    /// values that only MathJax knows.
    #[cfg(feature = "publication")]
    pub fn valid_mathml(&self) -> String {
        Markup(self, Writing::Valid).to_string()
    }
}
struct Markup<'a>(&'a Formula, Writing);
impl Display for Markup<'_> {
    fn fmt(&self, out: &mut Formatter<'_>) -> std::fmt::Result {
        let prefix = self.1.prefix();
        let attr = if self.1 == Writing::Prefixed { ":mml" } else { "" };
        let display = if self.0.display { " display=\"block\"" } else { "" };
        let tex = DoubleQuoted(&self.0.tex);
        write!(
            out,
            "<{prefix}math xmlns{attr}=\"http://www.w3.org/1998/Math/MathML\"{display} alttext=\"{tex}\"><{prefix}semantics>"
        )?;
        self.0.root.xml(out, self.1)?;
        write!(
            out,
            "<{prefix}annotation encoding=\"application/x-tex\">{tex}</{prefix}annotation></{prefix}semantics></{prefix}math>"
        )
    }
}
