//! MathML written in the text, as the TeX of the same formula. Only its
//! presentation elements have a form to draw. TeX that comes along as an
//! annotation is taken as it is.
mod convert;
mod read;
mod symbols;
mod tables;
mod tex;

use super::edges::{space, trim};
use convert::{Within, Writer};
use read::Element;

/// An element that the reader gives in another way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Note {
    pub name: String,
    /// It says what the formula means and not how it looks.
    pub content: bool,
}

/// One `<math>` element.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Formula {
    /// Its TeX, on one line.
    pub tex: String,
    pub display: bool,
    pub id: Option<String>,
    pub notes: Vec<Note>,
}

/// Read one element. An error says why it stays text, in the words of 1.x.
pub(super) fn formula(xml: &str) -> Result<Formula, String> {
    let xml = symbols::entities(xml);
    let root = read::tree(&xml)?;
    let display = root.attr("display") == Some("block") || root.attr("mode") == Some("display");
    let mut writer = Writer::default();
    let table = if display { whole_table(&root) } else { None };
    let tex = tex::one_line(&writer.element(&root, Within { table, variant: None }));
    let id = root.attr("id").map(trim).filter(|id| !id.is_empty()).map(str::to_owned);
    Ok(Formula { tex, display, id, notes: writer.notes })
}

/// The table that is all of a formula, through rows of one element.
fn whole_table<'a>(root: &'a Element<'a>) -> Option<&'a Element<'a>> {
    let mut within = root;
    loop {
        let mut shown = within.elements().filter(|e| !convert::annotation(e));
        let only = shown.next().filter(|_| shown.next().is_none())?;
        match only.name() {
            "mtable" => return Some(only),
            "semantics" if convert::annotated(only).is_some() => return None,
            "mrow" | "mstyle" | "mpadded" | "semantics" => within = only,
            _ => return None,
        }
    }
}

/// The name of the element that opens `s`, if it is `math` with any prefix.
pub(super) fn opens(s: &str) -> Option<&str> {
    let rest = s.strip_prefix('<')?;
    let named = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ':');
    let (name, tail) = rest.split_at(rest.find(|c| !named(c))?);
    if !tail.starts_with(|c| matches!(c, '/' | '>') || space(c)) {
        return None;
    }
    let prefix = name.strip_suffix("math")?;
    let valid = |p: &str| p.starts_with(|c: char| c.is_ascii_alphabetic()) && !p.contains(':');
    (prefix.is_empty() || prefix.strip_suffix(':').is_some_and(valid)).then_some(name)
}

/// Whether a text may have an element of MathML.
pub(crate) fn found(text: &str) -> bool {
    text.match_indices("math").any(|(i, name)| {
        let left = &text[..i];
        let prefix = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-');
        let left = left.strip_suffix(':').map_or(left, |s| s.trim_end_matches(prefix));
        left.ends_with('<') && text[i + name.len()..].starts_with(|c| matches!(c, '/' | '>') || space(c))
    })
}

/// Whether the settings ask for it, which they do by default.
pub(crate) fn asked(config: &serde_json::Value) -> bool {
    config["markdown"]["mathml"] != false
}
