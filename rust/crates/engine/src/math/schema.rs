//! MathML that the schema of an EPUB accepts. MathJax writes some values of
//! its own, and it leaves out an element that others count on.
use super::{Node, drawing::rgb};
use std::borrow::Cow;

/// Elements in which each child has its place.
pub(super) fn counts(name: &str) -> bool {
    matches!(
        name,
        "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" | "mfrac" | "mroot" | "mmultiscripts"
    )
}

/// What the element needs besides its own attributes.
pub(super) fn missing(n: &Node) -> Option<(&'static str, &'static str)> {
    (n.name() == "maction" && n.attribute("actiontype").is_none()).then_some(("actiontype", "toggle"))
}

const VARIANTS: &[&str] = &[
    "normal",
    "bold",
    "italic",
    "bold-italic",
    "double-struck",
    "bold-fraktur",
    "script",
    "bold-script",
    "fraktur",
    "sans-serif",
    "bold-sans-serif",
    "sans-serif-italic",
    "sans-serif-bold-italic",
    "monospace",
];
const COLORS: &[&str] = &[
    "aqua", "black", "blue", "fuchsia", "gray", "green", "lime", "maroon", "navy", "olive", "purple", "red", "silver",
    "teal", "white", "yellow",
];

/// The value to write for an attribute, if it says anything.
pub(super) fn value<'a>(key: &str, v: &'a str) -> Option<Cow<'a, str>> {
    let kept = |keep: bool| keep.then_some(Cow::Borrowed(v));
    match key {
        _ if v.is_empty() => None,
        // Notes of the reader of proofs, and a name that a second copy of
        // the formula would repeat.
        "semantics" | "id" => None,
        // A link leads where those of the text can, and never to a script.
        "href" => kept(crate::publication::external(v)),
        "class" => {
            let names: Vec<_> = v.split_whitespace().filter(|n| n.chars().all(in_name)).collect();
            (!names.is_empty()).then(|| names.join(" ").into())
        }
        "mathvariant" => Some(match v {
            "-tex-calligraphic" => "script".into(),
            "-tex-bold-calligraphic" => "bold-script".into(),
            "-tex-mathit" => "italic".into(),
            "-tex-oldstyle" => "normal".into(),
            "-tex-bold-oldstyle" => "bold".into(),
            _ => return kept(VARIANTS.contains(&v)),
        }),
        "mathcolor" | "mathbackground" => {
            let hex = v.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 6));
            if COLORS.contains(&v) || hex && rgb(v).is_some() {
                return kept(true);
            }
            rgb(v).map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}").into())
        }
        "stretchy" | "fence" | "symmetric" | "largeop" | "movablelimits" | "separator" | "accent" | "accentunder"
        | "displaystyle" => kept(matches!(v, "true" | "false")),
        // The height of the contents, once.
        "voffset" | "height" | "depth" if v == "height" || v == "depth" => Some(format!("1{v}").into()),
        "lspace" | "rspace" | "width" | "height" | "depth" | "voffset" => kept(length(v)),
        _ => kept(true),
    }
}

/// Whether a name of XML can have the letter.
fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')
}

/// A number with a unit or a part of the box, or a space with a name.
fn length(v: &str) -> bool {
    let number = v.trim().trim_start_matches(['+', '-']);
    let unit = number.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').trim_start();
    let digits = number[..number.len() - unit.len()].trim_end();
    if digits.is_empty() {
        return unit == "auto" || unit.ends_with("mathspace");
    }
    let known = ["", "em", "ex", "in", "cm", "mm", "px", "pt", "pc", "%", "width", "height", "depth"];
    digits.parse::<f64>().is_ok() && known.contains(&unit)
}
