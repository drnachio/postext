//! Styles, run properties, tabs and numbering definitions.
use super::{
    Flags, Node, Style, WordDocument, attr, child, enabled,
    look::{self, Look},
    val, w,
};
use crate::publication::word::dress::undressed;
use std::collections::BTreeMap;

fn manual(n: Node<'_, '_>) -> bool {
    n.children().filter(Node::is_element).any(|c| {
        if c.tag_name().namespace() != Some(super::WORD) {
            return false;
        }
        match c.tag_name().name() {
            "rFonts" => {
                attr(c, "ascii").is_some() || (attr(c, "asciiTheme").is_none() && attr(c, "hAnsiTheme").is_none())
            }
            "u" => attr(c, "val") != Some("none"),
            "sz" | "color" | "highlight" | "caps" | "shd" | "spacing" | "strike" => true,
            _ => false,
        }
    })
}
pub(super) fn flags(n: Node<'_, '_>) -> Flags {
    let style = val(n, "rStyle").unwrap_or_default();
    Flags {
        mono: style.is_empty() && child(n, "rFonts").and_then(|f| attr(f, "ascii")).is_some_and(look::monospaced),
        no_proof: enabled(n, "noProof"),
        bold: enabled(n, "b"),
        manual: manual(n),
        italic: enabled(n, "i"),
        small_caps: enabled(n, "smallCaps"),
        strike: enabled(n, "strike") || enabled(n, "dstrike"),
        underline: val(n, "u").is_some_and(|v| !matches!(v, "none" | "0" | "false")),
        style: style.into(),
        script: match val(n, "vertAlign") {
            Some("superscript") => "sup",
            Some("subscript") => "sub",
            None if style.ends_with("Superscript") => "sup",
            None if style.ends_with("Subscript") => "sub",
            _ => "",
        }
        .into(),
        href: Default::default(),
        off: ["b", "i", "smallCaps"].iter().enumerate().fold(0, |bits, (i, name)| {
            if child(n, name).is_some() && !enabled(n, name) { bits | (1 << i) } else { bits }
        }),
    }
}
pub(super) fn list(n: Node<'_, '_>) -> Option<(String, usize)> {
    let pr = child(n, "numPr")?;
    let id = val(pr, "numId")?;
    (id != "0").then(|| (id.to_string(), val(pr, "ilvl").and_then(|v| v.parse().ok()).unwrap_or(0usize).min(8)))
}
pub(super) fn tabs(n: Node<'_, '_>) -> Vec<String> {
    let Some(tabs) = child(n, "tabs") else {
        return vec![];
    };
    let mut at = BTreeMap::new();
    for tab in tabs.children().filter(|t| w(*t, "tab")) {
        let Some(pos) = attr(tab, "pos").and_then(|v| v.parse::<i32>().ok()) else {
            continue;
        };
        let align = match attr(tab, "val") {
            Some("right" | "end") => " align=end",
            Some("center") => " align=center",
            Some("decimal") => " align=decimal",
            Some("clear") => {
                at.remove(&pos);
                continue;
            }
            Some("left" | "start") => "",
            _ => continue,
        };
        let leader = match attr(tab, "leader") {
            Some("dot") => r#" leader=".""#,
            Some("hyphen") => r#" leader="-""#,
            Some("underscore" | "heavy") => " leader=rule",
            _ => "",
        };
        let pt = (pos as f64 / 2.).round() / 10.;
        at.insert(pos, format!(":tab{{at={pt}pt{align}{leader}}}"));
    }
    at.into_values().collect()
}
fn metric(n: Node<'_, '_>, key: &str) -> Option<i32> {
    let v = val(n, key)?;
    let digits = v.strip_prefix('-').unwrap_or(v);
    if digits.len() > 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    v.parse().ok()
}

pub(super) fn styles(doc: &mut WordDocument, root: Node<'_, '_>) {
    doc.default_size = child(root, "docDefaults")
        .and_then(|d| child(d, "rPrDefault"))
        .and_then(|d| child(d, "rPr"))
        .and_then(|r| metric(r, "sz"));
    doc.default_look = child(root, "docDefaults")
        .and_then(|d| child(d, "rPrDefault"))
        .and_then(|d| child(d, "rPr"))
        .map(Look::of)
        .unwrap_or_default();
    for s in root.children().filter(|s| w(*s, "style")) {
        let Some(id) = attr(s, "styleId") else {
            continue;
        };
        let mut name = val(s, "name").unwrap_or(id);
        // A style of a chapter style has its name after its own.
        if undressed(id) != id
            && let Some((own, _)) = name.strip_suffix(')').and_then(|s| s.split_once(" ("))
        {
            name = own;
        }
        let mut style = Style {
            name: name.to_owned(),
            paragraph: attr(s, "type") == Some("paragraph"),
            base: val(s, "basedOn").unwrap_or_default().to_owned(),
            ..Default::default()
        };
        if style.paragraph && matches!(attr(s, "default"), Some("1" | "true" | "on")) {
            doc.default_style = id.to_owned();
        }
        if let Some(p) = child(s, "pPr") {
            style.outline = val(p, "outlineLvl").and_then(|s| s.parse::<u8>().ok()).filter(|&v| v < 6).map(|v| v + 1);
            style.list = list(p);
            style.tabs = tabs(p);
        }
        style.look = Look::of_style(id, child(s, "rPr"));
        doc.capitals |= style.look.bits() & look::CAPITALS != 0;
        if let Some(r) = child(s, "rPr") {
            style.flags = flags(r);
            style.spacing = metric(r, "spacing");
            style.size = metric(r, "sz");
        }
        doc.styles.insert(id.into(), style);
    }
}
pub(super) fn numbering(doc: &mut WordDocument, root: Node<'_, '_>) {
    for n in root.children().filter(Node::is_element) {
        if w(n, "abstractNum") {
            let Some(id) = attr(n, "abstractNumId") else {
                continue;
            };
            for level in n.children().filter(|n| w(*n, "lvl")) {
                let index = attr(level, "ilvl").and_then(|s| s.parse().ok()).unwrap_or(0);
                let ordered = !matches!(val(level, "numFmt"), Some("bullet" | "none"));
                let first = val(level, "start").and_then(|s| s.parse().ok()).unwrap_or(1);
                doc.numbering.levels.insert((id.into(), index), (ordered, first));
            }
        } else if w(n, "num")
            && let (Some(id), Some(base)) = (attr(n, "numId"), val(n, "abstractNumId"))
        {
            let mut starts = BTreeMap::new();
            for level in n.children().filter(|n| w(*n, "lvlOverride")) {
                if let Some(first) = val(level, "startOverride").and_then(|s| s.parse().ok()) {
                    let index = attr(level, "ilvl").and_then(|s| s.parse().ok()).unwrap_or(0);
                    starts.insert(index, first);
                }
            }
            doc.numbering.ids.insert(id.into(), (base.into(), starts));
        }
    }
}
impl WordDocument {
    pub(super) fn chain<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Style> {
        std::iter::successors(self.styles.get(id), |s| self.styles.get(&s.base)).take(32)
    }
}
