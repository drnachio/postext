//! Convert the engine's presentation tree to editable Office Math.
//! Canonicalization matches the Word review format even after an editor
//! adds control properties, run formatting or namespace declarations.
use super::{Error, Result, Xml, map, package, styles};
use crate::math::{Formula, Macros, Node};
use std::fmt::Write;

/// A formula of the text, with the macros of its book.
pub(super) fn inline(tex: &str, macros: &Macros, size: i64) -> Result<String> {
    equation(&Formula::parse(&macros.expand(tex)?, false)?, None, Some(size))
}

pub(super) fn equation(formula: &Formula, font: Option<&str>, size: Option<i64>) -> Result<String> {
    let display = formula.display();
    if !formula.labels().is_empty() {
        return Err(Error::Unsupported("numbered Office Math needs a paragraph".into()));
    }
    encode(std::slice::from_ref(formula.root()), display, display, font, size)
}

pub(super) struct DisplayEquation {
    pub xml: String,
    pub label: Option<String>,
}

pub(super) fn display(tex: &str, macros: &Macros, size: i64) -> Result<DisplayEquation> {
    let formula = Formula::parse(&macros.expand(tex)?, true)?;
    let table = rows::unwrap(formula.root());
    let (nodes, label) = if formula.labels().is_empty() {
        (std::slice::from_ref(formula.root()), None)
    } else if let [label] = formula.labels()
        && !label.trim().is_empty()
        && table.name() == "mtable"
        && let [row] = table.children()
        && row.name() == "mtr"
        && let [cell] = row.children()
        && cell.name() == "mtd"
    {
        (cell.children(), Some(label.trim().to_owned()))
    } else {
        return Err(Error::Unsupported("multiple or aligned equation labels".into()));
    };
    let xml = encode(nodes, true, label.is_none(), None, Some(size))?;
    Ok(DisplayEquation { xml, label })
}

fn encode(nodes: &[Node], display: bool, paragraph: bool, font: Option<&str>, size: Option<i64>) -> Result<String> {
    let mut properties = String::new();
    let font = font.filter(|s| !s.is_empty());
    if font.is_some() || size.is_some() {
        properties.push_str("<w:rPr>");
        if let Some(name) = font {
            // Reject an oversized property before escaping it twice.
            if name.len() > u16::MAX as usize {
                return Err(Error::Limit("Office Math font name"));
            }
            let face = crate::xml::DoubleQuoted(name);
            write!(properties, r#"<w:rFonts w:ascii="{face}" w:hAnsi="{face}"/>"#)?;
        }
        if let Some(n) = size {
            properties.push_str(&styles::size(n));
        }
        properties.push_str("</w:rPr>");
    }
    let mut writer = Writer {
        out: String::with_capacity(128),
        properties,
        depth: 0,
        // A supplied property is repeated for each token, including spaces.
        format_budget: if font.is_some() { 16 * 1024 * 1024 } else { usize::MAX },
    };
    if paragraph {
        writer.out.push_str("<m:oMathPara>")
    }
    writer.out.push_str("<m:oMath>");
    writer.row(nodes, display)?;
    writer.out.push_str("</m:oMath>");
    if paragraph {
        writer.out.push_str("</m:oMathPara>")
    }
    Ok(writer.out)
}

// Only the review format needs a hash. Standalone conversion and
// source-free exports do not parse their own XML or allocate a DOM.
pub(super) fn proof(xml: &str) -> Result<String> {
    let complete = format!(r#"<root xmlns:m="{}" xmlns:w="{}">{xml}</root>"#, package::MATH, package::WORD);
    let doc = roxmltree::Document::parse(&complete).map_err(|e| Error::Export(e.to_string()))?;
    let run = doc
        .descendants()
        .find(|n| n.has_tag_name((package::MATH, "oMath")))
        .ok_or_else(|| Error::Export("missing Office Math run".into()))?;
    fingerprint(run)
}

pub(super) fn fingerprint(node: roxmltree::Node<'_, '_>) -> Result<String> {
    fn canonical(n: roxmltree::Node<'_, '_>, out: &mut String, depth: usize) -> Result<()> {
        if depth > 256 {
            return Err(Error::Limit("Office Math nesting"));
        }
        let name = n.tag_name().name();
        if n.tag_name().namespace() != Some(package::MATH) || name == "ctrlPr" {
            return Ok(());
        }
        let start = out.len();
        write!(out, "<{name}")?;
        let mut attrs = n.attributes().filter(|a| a.namespace() == Some(package::MATH)).collect::<Vec<_>>();
        attrs.sort_by_key(|a| a.name());
        for a in &attrs {
            write!(out, r#" {}="{}""#, a.name(), a.value())?;
        }
        out.push('>');
        let content = out.len();
        for child in n.children() {
            if child.is_element() {
                canonical(child, out, depth + 1)?;
            } else if child.is_text() {
                let t = child.text().unwrap_or_default();
                out.push_str(if name == "t" { t } else { t.trim() });
            }
        }
        if content == out.len() && attrs.is_empty() && name.ends_with("Pr") {
            out.truncate(start);
        } else {
            write!(out, "</{name}>")?;
        }
        Ok(())
    }
    let mut out = String::new();
    canonical(node, &mut out, 0)?;
    Ok(map::hash(&out))
}

mod accents;
mod corners;
mod rows;
mod table;
mod tokens;

struct Writer {
    out: String,
    properties: String,
    format_budget: usize,
    depth: usize,
}

impl Writer {
    fn value(&mut self, tag: &str, s: &str) -> Result<()> {
        write!(self.out, r#"<m:{tag} m:val="{}"/>"#, Xml(s))?;
        Ok(())
    }
    fn slot(&mut self, tag: &str, child: Option<&Node>, display: bool) -> Result<()> {
        write!(self.out, "<m:{tag}>")?;
        if let Some(node) = child {
            self.row(std::slice::from_ref(node), display)?;
        }
        write!(self.out, "</m:{tag}>")?;
        Ok(())
    }
    fn expr(&mut self, node: &Node, display: bool) -> Result<()> {
        let c = node.children();
        match node.name() {
            "mi" | "mn" | "mo" | "ms" | "mtext" | "mspace" => self.token(node)?,
            "math" | "mrow" | "mstyle" => {
                let style = node.attribute("displaystyle").map_or(display, |s| s == "true");
                self.row(c, style)?;
            }
            "mfrac" if c.len() == 2 => {
                self.out.push_str("<m:f>");
                if node.attribute("linethickness").is_some_and(zero) {
                    self.out.push_str(r#"<m:fPr><m:type m:val="noBar"/></m:fPr>"#);
                } else if node.attribute("bevelled") == Some("true") {
                    self.out.push_str(r#"<m:fPr><m:type m:val="skw"/></m:fPr>"#);
                }
                self.slot("num", c.first(), false)?;
                self.slot("den", c.get(1), false)?;
                self.out.push_str("</m:f>");
            }
            "msup" | "msub" | "msubsup" => {
                let (tag, sub, sup) = match node.name() {
                    "msub" => ("sSub", true, false),
                    "msup" => ("sSup", false, true),
                    _ => ("sSubSup", true, true),
                };
                write!(self.out, "<m:{tag}>")?;
                self.slot("e", c.first(), display)?;
                if sub {
                    self.slot("sub", c.get(1), false)?
                }
                if sup {
                    self.slot("sup", c.get(1 + usize::from(sub)), false)?
                }
                write!(self.out, "</m:{tag}>")?;
            }
            "msqrt" | "mroot" => {
                self.out.push_str("<m:rad>");
                if node.name() == "mroot" && c.len() == 2 {
                    self.slot("deg", c.get(1), false)?;
                    self.slot("e", c.first(), display)?;
                } else {
                    self.out.push_str(r#"<m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e>"#);
                    self.row(c, display)?;
                    self.out.push_str("</m:e>");
                }
                self.out.push_str("</m:rad>");
            }
            "mtable" => self.table(node)?,
            "munder" | "mover" | "munderover" => self.under_over(node, display)?,
            "mmultiscripts" => self.corners(node, display)?,
            "none" => (),
            "menclose" => self.enclose(node, display)?,
            "mpadded" | "mphantom" => self.phantom(node, display)?,
            other => return Err(Error::Unsupported(format!("Office Math element {other}"))),
        }
        Ok(())
    }
}

fn zero(s: &str) -> bool {
    s.trim().trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<f64>() == Ok(0.)
}
