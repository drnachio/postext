//! Convert the engine's presentation tree to editable Office Math.
//! Canonicalization matches the Word review format even after an editor
//! adds control properties, run formatting or namespace declarations.
use super::{Error, Result, Xml, map, package, styles};
use crate::math::{Formula, Node};
use std::fmt::Write;

pub(super) fn equation(tex: &str, display: bool, size: i64) -> Result<(String, String)> {
    let formula = Formula::parse(tex, display)?;
    let mut xml = String::from("<m:oMath>");
    write_math(&mut xml, formula.root(), &styles::size(size))?;
    xml.push_str("</m:oMath>");
    let complete = format!(r#"<root xmlns:m="{}" xmlns:w="{}">{xml}</root>"#, package::MATH, package::WORD);
    let doc = roxmltree::Document::parse(&complete).map_err(|e| Error::Export(e.to_string()))?;
    let hash = fingerprint(doc.root_element().first_element_child().unwrap())?;
    if display {
        xml = format!("<m:oMathPara>{xml}</m:oMathPara>");
    }
    Ok((xml, hash))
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

fn write_math(out: &mut String, node: &Node, size: &str) -> Result<()> {
    let children = node.children();
    let group = |out: &mut String, tag: &str, items: &[Node]| -> Result<()> {
        if !tag.is_empty() {
            write!(out, "<m:{tag}>")?;
        }
        for child in items {
            write_math(out, child, size)?;
        }
        if !tag.is_empty() {
            write!(out, "</m:{tag}>")?;
        }
        Ok(())
    };
    let parts = |out: &mut String, tag: &str, fields: &[&str]| -> Result<()> {
        if fields.len() != children.len() {
            return Err(Error::Export(format!("invalid {tag} arity")));
        }
        write!(out, "<m:{tag}>")?;
        for (field, child) in fields.iter().zip(children) {
            group(out, field, std::slice::from_ref(child))?;
        }
        write!(out, "</m:{tag}>")?;
        Ok(())
    };
    match node.name() {
        "math" | "mrow" | "mstyle" => group(out, "", children)?,
        "mn" | "mi" | "mo" | "mtext" | "mspace" => {
            let value = if node.name() == "mspace" { " " } else { node.text() };
            let normal = if node.name() == "mtext" || node.attribute("mathvariant") == Some("normal") {
                "<m:rPr><m:nor/></m:rPr>"
            } else {
                ""
            };
            write!(out, r#"<m:r>{normal}<w:rPr>{size}</w:rPr><m:t xml:space="preserve">{}</m:t></m:r>"#, Xml(value))?;
        }
        "mfrac" => parts(out, "f", &["num", "den"])?,
        "msub" => parts(out, "sSub", &["e", "sub"])?,
        "msup" => parts(out, "sSup", &["e", "sup"])?,
        "msubsup" => parts(out, "sSubSup", &["e", "sub", "sup"])?,
        "msqrt" | "mroot" => {
            out.push_str("<m:rad>");
            if node.name() == "mroot" && children.len() == 2 {
                group(out, "deg", &children[1..])?;
                group(out, "e", &children[..1])?;
            } else {
                out.push_str(r#"<m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/>"#);
                group(out, "e", children)?;
            }
            out.push_str("</m:rad>");
        }
        "mtable" => group(out, "m", children)?,
        "mtr" => group(out, "mr", children)?,
        "mtd" => group(out, "e", children)?,
        "mover" if node.attribute("accent") == Some("true") && children.len() == 2 => {
            write!(out, r#"<m:acc><m:accPr><m:chr m:val="{}"/></m:accPr>"#, Xml(children[1].text()))?;
            group(out, "e", &children[..1])?;
            out.push_str("</m:acc>");
        }
        "mover" => parts(out, "limUpp", &["e", "lim"])?,
        "munder" => parts(out, "limLow", &["e", "lim"])?,
        "munderover" if children.len() == 3 => {
            out.push_str("<m:limUpp><m:e><m:limLow>");
            group(out, "e", &children[..1])?;
            group(out, "lim", &children[1..2])?;
            out.push_str("</m:limLow></m:e>");
            group(out, "lim", &children[2..])?;
            out.push_str("</m:limUpp>");
        }
        other => return Err(Error::Unsupported(format!("Office Math element {other}"))),
    }
    Ok(())
}
