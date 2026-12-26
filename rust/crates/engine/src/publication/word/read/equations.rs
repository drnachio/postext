//! Import Office Math as editable TeX. Retain the separate review
//! fingerprint so unchanged equations keep their authored spelling.
mod symbols;
use super::{Error, Item, MATH, Node, Paragraph, Result, math};
use crate::publication::word::dress::undressed;
use std::fmt::Write;

pub(super) fn read(node: Node<'_, '_>) -> Result<(String, String)> {
    let hash = math::fingerprint(node)?;
    let tex = convert(node, false, 0)?;
    let mut value = String::with_capacity(tex.len());
    for word in tex.split(|c: char| c.is_whitespace() || c == '\u{feff}').filter(|w| !w.is_empty()) {
        if !value.is_empty() {
            value.push(' ')
        }
        value.push_str(word)
    }
    Ok((value, hash))
}

fn field<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name((MATH, tag)))
}

fn group(s: String) -> String {
    if s.encode_utf16().take(2).count() == 1 { s } else { format!("{{{s}}}") }
}

fn command(s: &str) -> bool {
    s.strip_prefix('\\').is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|c| c.is_ascii_alphabetic()))
}

fn convert(n: Node<'_, '_>, aligned: bool, depth: usize) -> Result<String> {
    if depth > 96 {
        return Err(Error::Limit("Office Math nesting"));
    }
    let name = n.tag_name().name();
    if n.tag_name().namespace() != Some(MATH) || name.ends_with("Pr") {
        return Ok(String::new());
    }
    let aligned = aligned || name == "eqArr";
    let arg = |k: &str| -> Result<String> {
        match field(n, k) {
            Some(c) => convert(c, aligned, depth + 1),
            None => Ok(String::new()),
        }
    };
    let prop = |pr: &str, k: &str| field(field(n, pr)?, k)?.attribute((MATH, "val"));
    let join = |tag: &str, separator: &str| -> Result<String> {
        // Do not multiply an oversized attribute by the number of cells.
        if separator.len() > 64 {
            return Err(Error::Limit("Office Math separator"));
        }
        let mut out = String::new();
        for (i, c) in n.children().filter(|c| c.has_tag_name((MATH, tag))).enumerate() {
            if i > 0 {
                out.push_str(separator)
            }
            out.push_str(&convert(c, aligned, depth + 1)?)
        }
        Ok(out)
    };
    Ok(match name {
        "r" => {
            let t = n.children().filter(|c| c.has_tag_name((MATH, "t"))).filter_map(|c| c.text()).collect::<String>();
            let normal = field(n, "rPr").is_some_and(|p| field(p, "nor").is_some());
            symbols::token(&t, normal, aligned)
        }
        "f" => {
            let (num, den) = (arg("num")?, arg("den")?);
            match prop("fPr", "type") {
                Some("lin") => format!("{}/{}", group(num), group(den)),
                Some("noBar") => format!(r"\genfrac{{}}{{}}{{0pt}}{{}}{{{num}}}{{{den}}}"),
                _ => format!(r"\frac{{{num}}}{{{den}}}"),
            }
        }
        "rad" => {
            let deg = arg("deg")?;
            let index = if deg.is_empty() { String::new() } else { format!("[{deg}]") };
            format!(r"\sqrt{index}{{{}}}", arg("e")?)
        }
        "sSup" | "sSub" | "sSubSup" | "sPre" => {
            let base = group(arg("e")?);
            let mut s = if name == "sPre" { String::from("{}") } else { String::new() };
            if name != "sPre" {
                s.push_str(&base)
            }
            if name != "sSup" {
                write!(s, "_{{{}}}", arg("sub")?)?
            }
            if name != "sSub" {
                write!(s, "^{{{}}}", arg("sup")?)?
            }
            if name == "sPre" {
                s.push_str(&base)
            }
            s
        }
        "limLow" | "limUpp" => {
            let base = arg("e")?;
            let base = if command(&base) { base } else { group(base) };
            let op = if name == "limLow" { '_' } else { '^' };
            format!("{base}{op}{{{}}}", arg("lim")?)
        }
        "nary" => {
            let mut out = symbols::operator(prop("naryPr", "chr").unwrap_or("∫")).to_string();
            for (tag, op) in [("sub", '_'), ("sup", '^')] {
                let script = arg(tag)?;
                if !script.is_empty() {
                    write!(out, "{op}{{{script}}}")?
                }
            }
            write!(out, " {}", arg("e")?)?;
            out
        }
        "d" => {
            let left = symbols::delimiter(prop("dPr", "begChr").unwrap_or("("));
            let right = symbols::delimiter(prop("dPr", "endChr").unwrap_or(")"));
            let sep = symbols::delimiter(prop("dPr", "sepChr").unwrap_or("|"));
            let middle = join("e", if sep == "|" { r"\mid " } else { sep })?;
            format!(r"\left{left}{middle}\right{right}")
        }
        "func" => {
            let name = arg("fName")?;
            let name = name.trim();
            let head = if symbols::function(name) {
                format!("\\{name}")
            } else if name.starts_with('\\') {
                name.to_string()
            } else {
                format!(r"\operatorname{{{name}}}")
            };
            format!("{head}{{{}}}", arg("e")?)
        }
        "acc" => {
            let mark = prop("accPr", "chr").unwrap_or("\u{302}");
            let base = arg("e")?;
            if let Some(cmd) = symbols::accent(mark) {
                format!("{cmd}{{{base}}}")
            } else {
                format!(r"\overset{{{mark}}}{{{base}}}")
            }
        }
        "bar" | "groupChr" => {
            let command = match name {
                "bar" if prop("barPr", "pos") == Some("bot") => "underline",
                "bar" => "overline",
                _ if prop("groupChrPr", "pos") == Some("top") => "overbrace",
                _ => "underbrace",
            };
            format!(r"\{command}{{{}}}", arg("e")?)
        }
        "m" | "eqArr" => {
            let (env, tag) = if name == "m" { ("matrix", "mr") } else { ("aligned", "e") };
            let body = join(tag, r" \\ ")?;
            format!(r"\begin{{{env}}}{body}\end{{{env}}}")
        }
        "mr" => join("e", " & ")?,
        _ => {
            let mut out = String::new();
            let mut gap = false;
            for c in n.children().filter(Node::is_element) {
                let piece = convert(c, aligned, depth + 1)?;
                if piece.is_empty() {
                    continue;
                }
                if gap && piece.as_bytes()[0].is_ascii_alphabetic() {
                    out.push(' ')
                }
                gap = piece.rfind('\\').is_some_and(|index| command(&piece[index..]));
                out.push_str(&piece)
            }
            out
        }
    })
}

// The writer uses a centre tab, one inline equation and a right
// tab for its number. Inspect only the visible paragraph. Review
// positions, bookmarks and the original XML fingerprint stay intact.
pub(super) fn numbered(p: &mut Paragraph) {
    let mut tex = None;
    let mut after = false;
    let mut label = String::new();
    for item in &p.items {
        match item {
            Item::Tab if label.trim().is_empty() => after = tex.is_some(),
            Item::Equation(t, _) if tex.is_none() => tex = Some(t),
            Item::Text(s, _) if after => label.push_str(s),
            Item::Text(s, _) if s.trim().is_empty() => {}
            Item::Hidden(..) => {}
            _ => return,
        }
    }
    let Some(tex) = tex else { return };
    let label = label.trim();
    if !after || label.is_empty() {
        return;
    }
    let tag = if let Some(inner) = label.strip_prefix('(').and_then(|s| s.strip_suffix(')'))
        && !inner.is_empty()
        && !inner.contains(['(', ')', '\r', '\n'])
    {
        format!(r"\tag{{{inner}}}")
    } else if undressed(&p.style) == "PostextEquation" && !label.contains(char::is_whitespace) {
        format!(r"\tag*{{{label}}}")
    } else {
        return;
    };
    p.items = vec![Item::Equation(format!("{} {tag}", tex.trim()), true)];
}
