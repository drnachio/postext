//! Office Math back to TeX. Retain the original fingerprint for revisions,
//! since an unchanged equation must keep its original authored spelling.
use super::{Error, MATH, Node, Result, math};
use std::fmt::Write;

pub(super) fn read(node: Node<'_, '_>) -> Result<(String, String)> {
    fn write_tree(s: &mut String, n: Node<'_, '_>, depth: usize) -> Result<()> {
        if depth > 256 {
            return Err(Error::Limit("Office Math nesting"));
        }
        let name = n.tag_name().name();
        if n.tag_name().namespace() != Some(MATH) || name.ends_with("Pr") {
            return Ok(());
        }
        let field = |s: &mut String, key: &str| -> Result<()> {
            if let Some(c) = n.children().find(|c| c.has_tag_name((MATH, key))) {
                write_tree(s, c, depth + 1)?;
            }
            Ok(())
        };
        let children = |s: &mut String, sep: &str| -> Result<()> {
            let mut first = true;
            for c in n.children().filter(|c| {
                c.is_element() && c.tag_name().namespace() == Some(MATH) && !c.tag_name().name().ends_with("Pr")
            }) {
                if !first {
                    s.push_str(sep);
                }
                first = false;
                write_tree(s, c, depth + 1)?;
            }
            Ok(())
        };
        match name {
            "t" => s.push_str(n.text().unwrap_or_default()),
            "f" => {
                s.push_str("\\frac{");
                field(s, "num")?;
                s.push_str("}{");
                field(s, "den")?;
                s.push('}');
            }
            "rad" => {
                let mut degree = String::new();
                field(&mut degree, "deg")?;
                s.push_str("\\sqrt");
                if !degree.is_empty() {
                    write!(s, "[{degree}]")?;
                }
                s.push('{');
                field(s, "e")?;
                s.push('}');
            }
            "sSup" | "sSub" | "sSubSup" | "limUpp" | "limLow" => {
                field(s, "e")?;
                if matches!(name, "sSub" | "sSubSup" | "limLow") {
                    s.push_str("_{");
                    field(s, if name == "limLow" { "lim" } else { "sub" })?;
                    s.push('}');
                }
                if matches!(name, "sSup" | "sSubSup" | "limUpp") {
                    s.push_str("^{");
                    field(s, if name == "limUpp" { "lim" } else { "sup" })?;
                    s.push('}');
                }
            }
            "m" => {
                s.push_str("\\begin{matrix}");
                children(s, " \\\\ ")?;
                s.push_str("\\end{matrix}");
            }
            "mr" => children(s, " & ")?,
            "d" => {
                s.push_str("\\left(");
                children(s, ",")?;
                s.push_str("\\right)");
            }
            "acc" => {
                let chr = n
                    .children()
                    .find(|c| c.has_tag_name((MATH, "accPr")))
                    .and_then(|c| c.children().find(|c| c.has_tag_name((MATH, "chr"))))
                    .and_then(|n| n.attribute((MATH, "val")));
                s.push_str(match chr {
                    Some("\u{302}" | "^") => "\\hat{",
                    Some("\u{307}") => "\\dot{",
                    Some("\u{20d7}") => "\\vec{",
                    _ => "\\bar{",
                });
                field(s, "e")?;
                s.push('}');
            }
            _ => children(s, "")?,
        }
        Ok(())
    }
    let mut value = String::new();
    write_tree(&mut value, node, 0)?;
    Ok((value, math::fingerprint(node)?))
}
