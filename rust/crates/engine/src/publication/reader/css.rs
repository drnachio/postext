//! Pieces of the style sheet of a reflowable publication. Lengths are
//! relative to the type around them, regardless of the print DPI.
use super::{N, assets::family};
use crate::font::instances::{base_family, first};
use crate::{Color, Result, Styles, TextStyle, quality::luminance};
use serde_json::Value;
use std::fmt::Write;

pub(super) fn ratio(n: f64) -> N {
    N((1000. * n).round() / 1000.)
}

/// The property that sets the axes of a variable font.
const VARIATION: &str = "font-variation-settings:";

/// Writes the axes of the families that [stack] left by name.
pub(super) fn axes(css: &str, fonts: &crate::FontLibrary) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some((before, tail)) = rest.split_once(VARIATION) {
        out.push_str(before);
        out.push_str(VARIATION);
        rest = tail;
        if let Some((name, tail)) = tail.strip_prefix('{').and_then(|t| t.split_once("};")) {
            let byte = |i: usize| u8::from_str_radix(name.get(i..i + 2)?, 16).ok();
            let name: Vec<u8> = (0..name.len()).step_by(2).filter_map(byte).collect();
            out.push_str(&settings(fonts, &String::from_utf8_lossy(&name)));
            out.push(';');
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

/// The value of the property for a family.
pub(super) fn settings(fonts: &crate::FontLibrary, name: &str) -> String {
    let axes = fonts.family_axes(name).into_iter().flatten();
    let list: Vec<_> = axes.map(|(tag, v)| format!("\"{}\" {v}", String::from_utf8_lossy(tag))).collect();
    if list.is_empty() { "normal".into() } else { list.join(",") }
}

// A stack may contain a quoted face with a comma. Strip only complete
// feature suffixes. An '@' in an ordinary family is part of the name.
fn primary(stack: &str) -> &str {
    let raw = first(stack);
    let Some((base, tokens)) = raw.rsplit_once('@').filter(|(base, _)| !base.is_empty()) else { return raw };
    let mut instance = false;
    for token in tokens.split('+') {
        if matches!(token, "onum" | "lnum" | "pnum" | "tnum") {
            continue;
        }
        if token.starts_with('#') && token.len() > 1 && !instance {
            instance = true;
            continue;
        }
        if let Some((axis, value)) = token.split_once('=')
            && axis.len() == 4
            && axis.bytes().all(|b| b.is_ascii_alphanumeric())
        {
            let number = value.strip_prefix('-').unwrap_or(value);
            let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            if number.split_once('.').map_or_else(|| digits(number), |(a, b)| digits(a) && digits(b)) {
                continue;
            }
        }
        return raw;
    }
    base
}

fn generic(name: &str) -> &'static str {
    let mut sans = false;
    for part in name.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        let prefix = |p: &&str| part.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p));
        if ["mono", "code", "courier", "consol"].iter().any(prefix) {
            return "monospace";
        }
        sans |= [
            "sans",
            "grotesk",
            "grotesque",
            "gothic",
            "helvetica",
            "arial",
            "inter",
            "roboto",
            "lato",
            "montserrat",
            "heiti",
        ]
        .iter()
        .any(prefix)
            || part.eq_ignore_ascii_case("hei");
    }
    if sans || name.contains('黑') { "sans-serif" } else { "serif" }
}

pub(super) fn stack(out: &mut String, full: &str, settings: &Value) -> Result<()> {
    let name = primary(full);
    let generic = generic(name);
    write!(out, "font-family:\"{}\",", family(name))?;
    if let Some(extra) = settings["symbolFont"].as_str().map(str::trim).filter(|s| !s.is_empty() && *s != name) {
        write!(out, "\"{}\",", family(extra))?;
    }
    write!(out, "{generic};")?;
    // The instance of a family is only known with its files.
    if base_family(first(full)) != first(full) {
        // The name is not written as it is: it can have any character.
        write!(out, "{VARIATION}{{")?;
        for byte in first(full).bytes() {
            write!(out, "{byte:02x}")?;
        }
        out.push_str("};");
    } else if settings["fontVariations"].as_array().is_some_and(|list| !list.is_empty()) {
        write!(out, "{VARIATION}normal;")?;
    }
    Ok(())
}

pub(super) fn margin(out: &mut String, vertical: bool, top: f64, bottom: f64, span: bool) -> Result<()> {
    let (a, b) = (ratio(top), ratio(bottom));
    match (vertical, span) {
        (false, false) => write!(out, "margin:{a}em 0 {b}em;")?,
        (false, true) => write!(out, "margin:{a}em 0;")?,
        (true, _) if span || top == bottom => write!(out, "margin:0 {a}em;")?,
        (true, _) => write!(out, "margin:0 {a}em 0 {b}em;")?,
    }
    Ok(())
}

pub(super) fn transform(out: &mut String, uppercase: bool) {
    out.push_str(if uppercase { "text-transform:uppercase;" } else { "text-transform:none;" });
}

// Dropping a dark print plate must never leave reversed ink on white.
pub(super) fn readable(styles: &Styles, c: Color, paper: Option<Color>) -> Color {
    let background = styles.page.background;
    let lightness = if background.a == 0 { 1. } else { luminance(background) };
    let max = if lightness < 0.45 {
        0.35
    } else if paper.is_some_and(|p| luminance(p) < 0.45) {
        0.45
    } else {
        0.85
    };
    if luminance(c) <= max {
        return c;
    }
    let heading = Color::read(&styles.settings["headings"]["color"], Color::CLEAR);
    // The text itself has no other ink to take.
    let heading = if c == styles.body.text.color { Color::CLEAR } else { heading };
    for candidate in [heading, styles.body.text.color] {
        if candidate.a != 0 && luminance(candidate) <= 0.5 {
            return candidate;
        }
    }
    if lightness <= 0.18 { background } else { Color::rgb(17, 17, 17) }
}

/// What the letters of a passage change in those around it.
pub(super) fn lettering(out: &mut String, text: &TextStyle, around: &TextStyle, settings: &Value) -> Result<()> {
    if text.family != around.family {
        stack(out, &text.family, settings)?;
    }
    if text.size != around.size {
        write!(out, "font-size:{}em;", ratio(text.size / around.size))?;
    }
    if text.weight != around.weight {
        write!(out, "font-weight:{};", text.weight)?;
    }
    if text.italic != around.italic {
        write!(out, "font-style:{};", if text.italic { "italic" } else { "normal" })?;
    }
    if text.features != around.features {
        out.push_str(&text.numeric_css());
    }
    // An inherited space keeps its length, whatever the size.
    if text.tracking != around.tracking {
        write!(out, "letter-spacing:{}em;font-feature-settings:'liga' 1,'clig' 1;", ratio(text.tracking / text.size))?;
    }
    if text.word_spacing != around.word_spacing {
        write!(out, "word-spacing:{}em;", ratio(text.word_spacing / text.size))?;
    }
    Ok(())
}

/// A class named after a style. The selector and the element use the same
/// token. In particular punctuation and non-ASCII input cannot escape a CSS
/// or XML context.
pub(super) fn token(out: &mut String, prefix: &str, name: &str) -> Result<()> {
    out.push_str(prefix);
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
            out.push(c);
        } else {
            write!(out, "_{:x}", u32::from(c))?;
        }
    }
    Ok(())
}
