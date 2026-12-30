//! The figures of a text style (`figureStyle`): old-style or lining forms,
//! proportional or tabular widths. Settings keep them in the family name
//! (`Lora@onum+tnum`), so a style that inherits a family inherits its
//! figures, and one with a family of its own starts with those of the font.
use super::TextStyle;
use crate::font::instances::{base_family, first, is_setting, whole};
use serde_json::Value;
use std::{borrow::Cow, sync::Arc};

type Feature = ([u8; 4], u32);
const FORMS: [(&str, &str); 4] =
    [("oldstyle", "onum"), ("lining", "lnum"), ("proportional", "pnum"), ("tabular", "tnum")];

fn figure(f: &Feature) -> bool {
    FORMS.iter().any(|(_, tag)| tag.as_bytes() == f.0)
}

/// A generic family names no face to ask for features.
fn generic(family: &str) -> bool {
    const NAMES: [&str; 14] = [
        "serif",
        "sans-serif",
        "monospace",
        "cursive",
        "fantasy",
        "system-ui",
        "ui-serif",
        "ui-sans-serif",
        "ui-monospace",
        "ui-rounded",
        "emoji",
        "math",
        "fangsong",
        "-apple-system",
    ];
    NAMES.iter().any(|n| n.eq_ignore_ascii_case(family.trim()))
}

/// The features of a setting. None for a value it does not know, which
/// keeps the figures inherited.
fn chosen(v: &Value) -> Option<Vec<Feature>> {
    let name = v.as_str()?;
    if name == "default" {
        return Some(vec![]);
    }
    let (first, second) = name.split_once('-').map_or((name, None), |(a, b)| (a, Some(b)));
    let find = |range: std::ops::Range<usize>, part: &str| {
        FORMS[range].iter().find(|(n, _)| *n == part).map(|(_, tag)| (tag.as_bytes().try_into().unwrap(), 1))
    };
    match second {
        None => find(0..4, first).map(|f| vec![f]),
        Some(second) => Some(vec![find(0..2, first)?, find(2..4, second)?]),
    }
}

/// A family name of the settings and the figures written after it. The axes
/// and the instance of a variable font (`Flex@onum+wdth=75`) stay in the name.
pub(crate) fn split(name: &str) -> (Cow<'_, str>, Vec<Feature>) {
    let name = first(name);
    let Some((family, tags)) = name.rsplit_once('@') else { return (whole(name.into()), vec![]) };
    let known = |t: &str| FORMS.iter().any(|(_, tag)| *tag == t);
    let (figures, others): (Vec<&str>, Vec<&str>) = tags.split('+').partition(|t| known(t));
    if family.is_empty() || !others.iter().all(|t| is_setting(t)) {
        return (whole(name.into()), vec![]);
    }
    let list = figures.iter().map(|t| (t.as_bytes().try_into().unwrap(), 1)).collect();
    let family = if others.is_empty() { family.into() } else { format!("{family}@{}", others.join("+")).into() };
    (whole(family), list)
}

/// Writes the figures of `style` after its family under `key`.
pub(super) fn write(style: &mut Value, key: &str) {
    let Some(list) = chosen(&style["figureStyle"]) else { return };
    let Some(name) = style[key].as_str() else { return };
    let out = tagged(&split(name).0, mask(&list)).into_owned();
    style[key] = out.into();
}

/// The figures among some features, one bit for each of [FORMS].
pub(crate) fn mask(features: &[Feature]) -> u8 {
    let mut out = 0;
    for (i, (_, tag)) in FORMS.iter().enumerate() {
        out |= u8::from(features.iter().any(|(t, on)| tag.as_bytes() == t && *on != 0)) << i;
    }
    out
}

/// Those that a family name of the settings carries.
pub(crate) fn named(family: &str) -> u8 {
    mask(&split(family).1)
}

/// Writes after a family the figures of a [mask], as the settings do.
pub(crate) fn tagged(family: &str, figures: u8) -> Cow<'_, str> {
    if figures == 0 || generic(base_family(first(family))) {
        return family.into();
    }
    let tags = FORMS.iter().enumerate().filter(|(i, _)| figures >> i & 1 != 0).map(|(_, (_, tag))| *tag);
    let family = first(family);
    let base = base_family(family);
    let own = family[base.len()..].strip_prefix('@');
    whole(format!("{base}@{}", tags.chain(own).collect::<Vec<_>>().join("+")).into())
}

/// The features of a text without those that choose its figures.
pub(crate) fn others(features: &[Feature]) -> Vec<Feature> {
    features.iter().copied().filter(|f| !figure(f)).collect()
}

impl TextStyle {
    /// Takes a family of the settings, with the figures its name carries.
    pub(crate) fn set_family(&mut self, name: &str) {
        let (family, figures) = split(name);
        self.family = Arc::from(&*family);
        self.figures(figures);
    }

    pub(crate) fn same_family(&mut self, other: &TextStyle) {
        self.family = other.family.clone();
        self.features = other.features.clone();
    }

    pub(super) fn set_figures(&mut self, v: &Value) {
        if let Some(list) = chosen(v) {
            self.figures(if generic(base_family(&self.family)) { vec![] } else { list });
        }
    }

    fn figures(&mut self, list: Vec<Feature>) {
        if !list.is_empty() || self.features.iter().any(figure) {
            let mut all = others(&self.features);
            all.extend(list);
            self.features = Arc::from(all);
        }
    }

    /// The figures as a CSS declaration.
    #[cfg(feature = "publication")]
    pub(crate) fn numeric_css(&self) -> String {
        let mut out = String::from("font-variant-numeric:");
        let from = out.len();
        for (name, tag) in FORMS {
            if self.features.iter().any(|(t, on)| tag.as_bytes() == t && *on != 0) {
                out.push_str(if out.len() > from { " " } else { "" });
                out.push_str(name);
                out.push_str("-nums");
            }
        }
        if out.len() == from {
            out.push_str("normal");
        }
        out.push(';');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Styles;
    use serde_json::json;

    fn tags(t: &TextStyle) -> String {
        t.features.iter().map(|(tag, _)| std::str::from_utf8(tag).unwrap()).collect::<Vec<_>>().join("+")
    }

    #[test]
    fn styles_inherit_the_figures_of_their_family() {
        let styles = Styles::resolve(
            &json!({
                "bodyText": {"fontFamily":"Lora","figureStyle":"oldstyle-proportional"},
                "headings": {"figureStyle":"lining","levels":[{"level":2,"figureStyle":"default"}]},
                "headingStyles": [{"id":"own","fontFamily":"Open Sans"}, {"id":"kept"}],
                "tableStyle": {"figureStyle":"tabular","headerFontFamily":"Open Sans"},
                "paragraphStyles": [{"id":"plain","fontFamily":"Open Sans"}, {"id":"same"}],
            }),
            "en",
        )
        .unwrap();
        assert_eq!((&*styles.body.text.family, &*tags(&styles.body.text)), ("Lora", "onum+pnum"));
        assert_eq!(tags(&styles.note.text), "onum+pnum");
        assert_eq!(tags(&styles.headings[0].text), "lnum");
        assert_eq!(tags(&styles.headings[1].text), "");
        assert_eq!(tags(&styles.named_headings["own"][0].text), "");
        assert_eq!(tags(&styles.named_headings["kept"][0].text), "lnum");
        assert_eq!(tags(&styles.named["plain"].text), "");
        assert_eq!(tags(&styles.named["same"].text), "onum+pnum");
        assert_eq!(tags(&styles.code.text), "");
        assert_eq!(styles.settings["tableStyle"]["bodyFontFamily"], "Lora@tnum");
        assert_eq!(styles.settings["tableStyle"]["headerFontFamily"], "Open Sans@tnum");
        assert_eq!(styles.settings["captionStyle"]["fontFamily"], "Lora@onum+pnum");
    }

    #[test]
    fn unknown_values_and_generic_families_take_no_figures() {
        let styles =
            Styles::resolve(&json!({"bodyText":{"fontFamily":"Lora","figureStyle":"tabular-lining"}}), "en").unwrap();
        assert!(styles.body.text.features.is_empty());
        let mut v = json!({"fontFamily":"serif","figureStyle":"tabular"});
        write(&mut v, "fontFamily");
        assert_eq!(v["fontFamily"], "serif");
        assert_eq!(split("a@b").0, "a@b");
    }
}
