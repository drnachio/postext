//! Use the same declarations for a source level and its visual class.
//! All numbers are relative to the selected type, regardless of print DPI.
use super::{Book, ExportOptions};
use crate::{
    CancellationToken, Color, Result, WritingMode,
    publication::reader::css::{margin, ratio, readable, stack, token, transform},
    style::dim,
};
use serde_json::Value;
use std::fmt::Write;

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
        token(out, "hs-", id)?;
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
