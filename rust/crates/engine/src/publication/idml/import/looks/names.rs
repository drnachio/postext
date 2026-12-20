//! Multilingual paragraph names are hints. Character counts and
//! alignment determine the final roles of unnamed paragraphs.
use super::Role;

pub(in super::super) fn weight(style: &str) -> u16 {
    let name: String = style.to_lowercase().chars().filter(|c| !c.is_whitespace() && !matches!(c, '_' | '-')).collect();
    for (weight, words) in [
        (100, &["thin", "hairline"][..]),
        (200, &["extralight", "ultralight"]),
        (300, &["light"]),
        (800, &["extrabold", "ultrabold", "heavy"]),
        (600, &["semibold", "demibold", "demi"]),
        (900, &["black"]),
        (700, &["bold"]),
        (500, &["medium"]),
    ] {
        if words.iter().any(|w| name.contains(w)) {
            return weight;
        }
    }
    400
}
pub(in super::super) fn italic(style: &str) -> bool {
    let name = style.to_lowercase();
    ["italic", "oblique", "kursiv", "cursiva"].iter().any(|s| name.contains(s))
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
fn boundary(s: &str) -> bool {
    !s.starts_with(word)
}
fn level(rest: &str) -> Option<(u8, &str)> {
    let raw = rest.trim_start();
    let raw = raw.strip_prefix(['-', '_', '.']).unwrap_or(raw).trim_start();
    let digit = *raw.as_bytes().first()?;
    (b'1'..=b'6').contains(&digit).then(|| (digit - b'0', &raw[1..]))
}

pub(super) fn role(name: &str) -> Option<Role> {
    let s = name.trim();
    if s.is_empty() || s.starts_with('[') || s == "NormalParagraphStyle" {
        return None;
    }
    let s = s.to_lowercase();
    if [
        "caption",
        "pie de foto",
        "pie de figura",
        "pie de imagen",
        "leyenda",
        "légende",
        "legende",
        "bildunterschrift",
        "didascalia",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        return Some(Role::Caption);
    }
    for key in [
        "heading",
        "headline",
        "head",
        "h",
        "titulo",
        "título",
        "title",
        "titre",
        "titolo",
        "überschrift",
        "uberschrift",
        "encabezado",
        "cabecera",
        "rubrik",
        "kop",
    ] {
        if let Some(after) = s.strip_prefix(key) {
            if let Some((n, tail)) = level(after)
                && boundary(tail)
            {
                return Some(Role::Heading(n));
            }
            if key != "h" && boundary(after) {
                return Some(Role::Heading(0));
            }
        }
    }
    if ["chapter", "capitulo", "capítulo", "chapitre", "kapitel", "capitolo"].iter().any(|k| s.starts_with(k))
        || ["part", "parte"].iter().any(|k| s.strip_prefix(k).is_some_and(boundary))
    {
        return Some(Role::Heading(1));
    }
    for key in [
        "section",
        "seccion",
        "sección",
        "abschnitt",
        "sezione",
        "subhead",
        "subtitulo",
        "sub-titulo",
        "subtítulo",
        "sub-título",
        "subtitle",
        "sous-titre",
        "apartado",
        "epigrafe",
        "epígrafe",
    ] {
        if let Some(after) = s.strip_prefix(key) {
            return Some(Role::Heading(level(after).map_or(0, |(n, _)| (n + 1).min(6))));
        }
    }
    if ["quot", "citation", "zitat", "extract", "epigraph", "epigrafe", "epígrafe"].iter().any(|k| s.contains(k))
        || s.split(|c| !word(c)).any(|k| k == "cita")
    {
        return Some(Role::Quote);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multilingual_names_and_weight_precedence() {
        for (s, r) in [
            ("H2", Role::Heading(2)),
            ("Título  4", Role::Heading(4)),
            ("Rubrik 5", Role::Heading(5)),
            ("Sección-2", Role::Heading(3)),
            ("capitolo", Role::Heading(1)),
            ("Título de imagen", Role::Heading(0)),
            ("caja de cita", Role::Quote),
            ("Pie de figura", Role::Caption),
        ] {
            assert_eq!(role(s), Some(r), "{s}")
        }
        for s in ["H", "h3x", "[Title]", "NormalParagraphStyle", "headmaster", "Participant", "solicita"] {
            assert_eq!(role(s), None, "{s}");
        }
        assert_eq!(weight("Extra Light"), 200);
        assert_eq!(weight("Demi-Bold Oblique"), 600);
        assert_eq!(weight("Black Italic"), 900);
        assert!(italic("Cursiva"));
    }
}
