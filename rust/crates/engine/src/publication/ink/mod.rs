//! Interpret explicit finishing instructions and recognize printer
//! conventions in swatch names. Guesses should be confirmed by an operator.
mod words;
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup as Group, UnicodeGeneralCategory};

/// Kind of physical ink or finishing operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Reflective process.
    Metallic,
    /// Stamped reflective or decorative layer.
    Foil,
    /// Fluorescent pigment.
    Fluorescent,
    /// Underprint or opaque white.
    White,
    /// Clear coating.
    Varnish,
}
/// Surface appearance.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Sheen {
    /// Glossy surface.
    Gloss,
    /// Satin surface.
    Satin,
    /// Matte surface.
    Matte,
    /// Soft-touch coating.
    SoftTouch,
}
/// Finish attached to a named printing plate.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Finish {
    /// Operation or colorant.
    pub kind: Kind,
    /// Optional surface treatment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheen: Option<Sheen>,
}

struct Terms {
    whole: &'static [&'static str],
    prefix: &'static [&'static str],
    anywhere: &'static [&'static str],
}
fn letter(c: char) -> bool {
    c.general_category_group() == Group::Letter
}
fn word(c: char) -> bool {
    matches!(c.general_category_group(), Group::Letter | Group::Number)
}
fn starts(s: &str) -> impl Iterator<Item = &str> {
    s.char_indices().filter_map(move |(i, c)| (word(c) && !s[..i].ends_with(word)).then_some(&s[i..]))
}
impl Terms {
    fn matches(&self, s: &str) -> bool {
        self.anywhere.iter().any(|needle| s.contains(needle))
            || starts(s).any(|s| {
                self.whole.iter().any(|k| s.strip_prefix(k).is_some_and(|tail| !tail.starts_with(word)))
                    || self.prefix.iter().any(|k| {
                        s.strip_prefix(k).is_some_and(|tail| !tail.trim_start_matches(letter).starts_with(word))
                    })
            })
    }
}
fn stock(s: &str, fluorescent: bool) -> bool {
    starts(s).any(|s| {
        let rest = s.trim_start_matches(|c: char| c.is_ascii_digit());
        let code = &s[..s.len() - rest.len()];
        if !(3..=5).contains(&code.len()) {
            return false;
        }
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        if !rest.strip_prefix(['c', 'u']).is_some_and(|s| !s.starts_with(word)) {
            return false;
        }
        match code.parse::<u16>() {
            Ok(801..=814) => fluorescent && code.len() == 3,
            Ok(871..=877 | 8000..=8999 | 10000..=10999) => !fluorescent && !code.starts_with('0'),
            _ => false,
        }
    })
}
impl Finish {
    /// Read an explicit, case-sensitive project finish label.
    pub fn from_label(s: &str) -> Option<Self> {
        let mut tokens = s.split_whitespace();
        let kind = match tokens.next()? {
            "metallic" => Kind::Metallic,
            "foil" => Kind::Foil,
            "fluorescent" => Kind::Fluorescent,
            "white" => Kind::White,
            "varnish" => Kind::Varnish,
            _ => return None,
        };
        let sheen = match tokens.next() {
            Some("gloss") => Some(Sheen::Gloss),
            Some("satin") => Some(Sheen::Satin),
            Some("matte") => Some(Sheen::Matte),
            Some("softTouch") => Some(Sheen::SoftTouch),
            _ => None,
        };
        tokens.next().is_none().then_some(Self { kind, sheen })
    }
    /// Infer a finish from a printer's name. Apply this only to a spot
    /// plate without an explicit assignment.
    pub fn guess(name: &str) -> Option<Self> {
        let n = name.nfc().collect::<String>().to_lowercase();
        let s = n.as_str();
        let kind = if words::VARNISH.matches(s) {
            Kind::Varnish
        } else if words::FOIL.matches(s) {
            Kind::Foil
        } else if words::FLUORESCENT.matches(s) || stock(s, true) {
            Kind::Fluorescent
        } else if words::METALLIC.matches(s) || stock(s, false) {
            Kind::Metallic
        } else if words::WHITE.matches(s) {
            Kind::White
        } else {
            return None;
        };
        let sheen = if matches!(kind, Kind::White | Kind::Fluorescent) {
            None
        } else if kind == Kind::Varnish && words::SOFTTOUCH.matches(s) {
            Some(Sheen::SoftTouch)
        } else if words::SATIN.matches(s) {
            Some(Sheen::Satin)
        } else if words::MATTE.matches(s) {
            Some(Sheen::Matte)
        } else if words::GLOSS.matches(s) {
            Some(Sheen::Gloss)
        } else {
            None
        };
        Some(Self { kind, sheen })
    }
}
/// Recognize a probable die-cutting plate or layer by name.
pub fn is_die_line(name: &str) -> bool {
    words::DIE.matches(&name.nfc().collect::<String>().to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multilingual_ink_names_and_explicit_labels() {
        for name in ["Spot UV", "barniz", "VERNÍS", "Vernice", "光油", "ورنيش"] {
            assert_eq!(Finish::guess(name).unwrap().kind, Kind::Varnish, "{name}");
        }
        for (s, k) in [
            ("Barniz tacto suave", "varnish softTouch"),
            ("金箔", "foil"),
            ("871 U", "metallic"),
            ("PANTONE 814C", "fluorescent"),
            ("PANTONE 10341 C", "metallic"),
            ("Matte varnish", "varnish matte"),
            ("Opaque White", "white"),
        ] {
            assert_eq!(Finish::guess(s), Finish::from_label(k), "{s}")
        }
        for s in ["or", "Whitechapel", "goldenrod", "10871x", "814", "the metallicity"] {
            assert_eq!(Finish::guess(s), None, "{s}")
        }
        for s in ["CutContour", "Línea de troquel", "Stanzform", "模切", "Die line"] {
            assert!(is_die_line(s), "{s}")
        }
        for s in ["Diesel blue", "studies", "cut"] {
            assert!(!is_die_line(s), "{s}")
        }
    }
}
