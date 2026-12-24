//! Use the same declarations for a source level and its visual class.
//! All numbers are relative to the selected type, regardless of print DPI.
use super::{Book, ExportOptions, N, family, name_class};
use crate::{CancellationToken, Color, Result, Styles, WritingMode, quality::luminance, style::dim};
use serde_json::Value;
use std::fmt::Write;

fn ratio(n: f64) -> N {
    N((1000. * n).round() / 1000.)
}

// A stack may contain a quoted face with a comma. Strip only complete
// feature suffixes. An '@' in an ordinary family is part of the name.
fn primary(stack: &str) -> &str {
    let name = stack.trim();
    let mut quote = None;
    let mut escaped = false;
    let mut end = name.len();
    for (i, c) in name.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == ',' {
            end = i;
            break;
        }
    }
    let raw = name[..end].trim().trim_matches(['\'', '"']);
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

fn stack(out: &mut String, name: &str, symbol: &Value) -> Result<()> {
    let name = primary(name);
    let generic = generic(name);
    write!(out, "font-family:\"{}\",", family(name))?;
    if let Some(extra) = symbol.as_str().map(str::trim).filter(|s| !s.is_empty() && *s != name) {
        write!(out, "\"{}\",", family(extra))?;
    }
    write!(out, "{generic};")?;
    Ok(())
}

fn margin(out: &mut String, vertical: bool, top: f64, bottom: f64, span: bool) -> Result<()> {
    let (a, b) = (ratio(top), ratio(bottom));
    match (vertical, span) {
        (false, false) => write!(out, "margin:{a}em 0 {b}em;")?,
        (false, true) => write!(out, "margin:{a}em 0;")?,
        (true, _) if span || top == bottom => write!(out, "margin:0 {a}em;")?,
        (true, _) => write!(out, "margin:0 {a}em 0 {b}em;")?,
    }
    Ok(())
}

fn transform(out: &mut String, uppercase: bool) {
    out.push_str(if uppercase { "text-transform:uppercase;" } else { "text-transform:none;" });
}

// Dropping a dark print plate must never leave reversed ink on white.
fn readable(styles: &Styles, c: Color, paper: Option<Color>) -> Color {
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
    for candidate in [heading, styles.body.text.color] {
        if candidate.a != 0 && luminance(candidate) <= 0.5 {
            return candidate;
        }
    }
    if lightness <= 0.18 { background } else { Color::rgb(17, 17, 17) }
}

pub(super) fn write(
    out: &mut String,
    book: &Book<'_>,
    options: &ExportOptions,
    cancel: &CancellationToken,
    classes: &[bool; 6],
) -> Result<()> {
    let styles = book.view.styles();
    let s = &styles.settings;
    let body = &styles.body.text;
    let dpi = styles.page.dpi;
    let vertical = styles.page.writing != WritingMode::Horizontal;
    let levels = s["headings"]["levels"].as_array();
    let mut zero = false;
    for (i, p) in styles.headings.iter().enumerate() {
        cancel.check()?;
        book.validate_size(out.len(), options)?;
        let level = i + 1;
        let v = levels.and_then(|rows| rows.iter().find(|row| row["level"] == level)).unwrap_or(&Value::Null);
        let text = &p.text;
        let em = text.size;
        let align = match s["headings"]["textAlign"].as_str() {
            Some("right" | "end") => "end",
            Some("center") => "center",
            Some("justify") => "justify",
            _ => "start",
        };
        let advanced = v["advancedDesign"]["enabled"] == true;
        let span = v["lineSpan"].as_f64();
        let top = if advanced && p.before == 0. { 1.5 } else { p.before / em };
        let bottom = if advanced && p.after == 0. { 0.5 } else { p.after / em };
        zero |= !advanced && (top == 0. || bottom == 0.);
        let color = readable(styles, text.color, None);
        write!(out, "h{level}{{")?;
        let from = out.len();
        stack(out, &text.family, &s["symbolFont"])?;
        write!(
            out,
            "font-size:{}em;line-height:{};font-weight:{};font-style:{};color:{};text-align:{align};",
            ratio(em / body.size),
            ratio(text.leading / em),
            text.weight,
            if text.italic { "italic" } else { "normal" },
            color.hex()
        )?;
        if text.features != body.features {
            out.push_str(&text.numeric_css());
        }
        if text.tracking != 0. {
            write!(out, "letter-spacing:{}em;font-feature-settings:'liga' 1,'clig' 1;", ratio(text.tracking / em))?;
        }
        if text.word_spacing != 0. {
            write!(out, "word-spacing:{}em;", ratio(text.word_spacing / em))?;
        }
        if p.uppercase {
            transform(out, true);
        }
        if let Some(n) = span {
            let gap = ((n * body.leading - text.leading) * 0.5).max(0.) / em;
            margin(out, vertical, gap, gap, true)?;
        } else {
            margin(out, vertical, top, bottom, false)?;
        }
        for (attr, prop) in [("indent", "margin-inline-start"), ("firstLineIndent", "text-indent")] {
            let value = dim(&v[attr], dpi, body.size, 0.);
            if value > 0. {
                write!(out, "{prop}:{}em;", ratio(value / em))?;
            }
        }
        out.push_str("hyphens:manual;-epub-hyphens:manual;page-break-after:avoid;break-after:avoid;");
        let to = out.len();
        out.push_str("}\n");
        if classes[i] {
            write!(out, ".pt-hl-{level}{{")?;
            out.extend_from_within(from..to);
            if text.tracking == 0. {
                out.push_str("letter-spacing:normal;");
            }
            if text.word_spacing == 0. {
                out.push_str("word-spacing:normal;");
            }
            if !p.uppercase {
                transform(out, false);
            }
            out.push_str("}\n");
        }
    }
    let levels = s["headings"]["levels"].as_array().into_iter().flatten();
    let figures = [&s["bodyText"], &s["headings"]].into_iter().chain(levels).any(|v| !v["figureStyle"].is_null());
    // A named style can occur on different ranks. Only its explicit
    // overrides belong here. The underlying rank still supplies the rest.
    for v in s["headingStyles"].as_array().into_iter().flatten() {
        cancel.check()?;
        book.validate_size(out.len(), options)?;
        let Some(id) = v["id"].as_str() else { continue };
        let Some(h) = styles.named_headings.get(id).and_then(|levels| levels.first()) else { continue };
        let start = out.len();
        out.push('.');
        name_class(out, id)?;
        out.push('{');
        let fields = out.len();
        let sized = !v["fontSize"].is_null();
        let em = if sized { dim(&v["fontSize"], dpi, body.size, body.size) } else { body.size };
        if v["fontFamily"].as_str().is_some_and(|name| !name.is_empty()) {
            stack(out, &h.text.family, &s["symbolFont"])?;
        }
        if !v["figureStyle"].is_null() || figures && !v["fontFamily"].is_null() {
            out.push_str(&h.text.numeric_css());
        }
        if sized {
            write!(out, "font-size:{}em;", ratio(em / body.size))?;
        }
        if !v["fontWeight"].is_null() {
            write!(out, "font-weight:{};", h.text.weight)?;
        }
        if !v["italic"].is_null() {
            write!(out, "font-style:{};", if h.text.italic { "italic" } else { "normal" })?;
        }
        if !v["color"].is_null() {
            let paper = v["palette"]["paper"].as_str().and_then(Color::from_hex);
            write!(out, "color:{};", readable(styles, h.text.color, paper).hex())?;
        }
        if !v["textTransform"].is_null() {
            transform(out, h.uppercase);
        }
        let edges = ["marginTop", "marginBottom"].map(|k| (!v[k].is_null()).then(|| dim(&v[k], dpi, em, 0.)));
        if v["advancedDesign"]["enabled"] == true && ((edges == [None, None] && zero) || edges.contains(&Some(0.))) {
            margin(out, vertical, 1.5, 0.5, false)?;
        }
        for (attr, prop) in [("indent", "margin-inline-start"), ("firstLineIndent", "text-indent")] {
            if v.get(attr).is_none() {
                continue;
            }
            if v[attr].is_null() {
                write!(out, "{prop}:0;")?;
            } else {
                write!(out, "{prop}:{}{};", ratio(dim(&v[attr], dpi, em, 0.) / em), if sized { "em" } else { "rem" })?;
            }
        }
        if fields == out.len() {
            out.truncate(start);
        } else {
            out.push_str("}\n");
        }
    }
    Ok(())
}
