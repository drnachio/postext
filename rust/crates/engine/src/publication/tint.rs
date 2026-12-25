//! A picture in one color. A drawing gets the color in place of each of its
//! paints and keeps their opacity. A bitmap keeps its transparency alone.
use super::media::Asset;
use crate::{Color, Rect, Result};
use std::{borrow::Cow, fmt::Write as _, ops::Range};

const PAINTS: [&str; 5] = ["fill", "stroke", "stop-color", "flood-color", "color"];

/// The opacity written inside a color, or `None` for a value that paints
/// nothing of its own.
fn opacity(value: &str) -> Option<Option<String>> {
    let v = value.trim().to_ascii_lowercase();
    if let Some(code) = v.strip_prefix('#') {
        let color = Color::from_hex(&v)?;
        return Some(matches!(code.len(), 4 | 8).then(|| format!("{}", (f64::from(color.a) / 2.55).round() / 100.)));
    }
    if let Some((name, list)) = v.strip_suffix(')').and_then(|v| v.split_once('(')) {
        if !matches!(name, "rgb" | "rgba" | "hsl" | "hsla" | "hwb" | "lab" | "lch" | "oklab" | "oklch" | "color") {
            return None;
        }
        let alpha = list.split_once('/').map(|(_, a)| a).or_else(|| list.split(',').nth(3))?.trim().to_string();
        return Some(Some(alpha));
    }
    let keeps =
        ["", "none", "transparent", "inherit", "initial", "unset", "currentcolor", "context-fill", "context-stroke"];
    (!keeps.contains(&v.as_str()) && v.bytes().all(|b| b.is_ascii_alphabetic())).then_some(None)
}

fn paint(value: &str, ink: Color) -> Option<String> {
    // The alpha of a function without one ends its search there.
    let alpha = match opacity(value) {
        Some(alpha) => alpha,
        None if ["rgb", "hsl"].iter().any(|n| value.trim().to_ascii_lowercase().starts_with(n)) => None,
        None => return None,
    };
    Some(match alpha {
        Some(a) => format!("rgba({}, {}, {}, {a})", ink.r, ink.g, ink.b),
        None => ink.css_hex(),
    })
}

/// The declarations of a style attribute or sheet with their paints replaced.
fn declarations(css: &str, ink: Color) -> Cow<'_, str> {
    let mut out = String::new();
    let mut done = 0;
    let mut from = 0;
    for end in css.match_indices(['{', '}', ';']).map(|(i, _)| i).chain([css.len()]) {
        let part = &css[from..end];
        if let Some(colon) = part.find(':') {
            let name = part[..colon].rsplit("*/").next().unwrap_or_default().trim();
            let value = &part[colon + 1..];
            let value = value.split('!').next().unwrap_or(value);
            if PAINTS.iter().any(|p| name.eq_ignore_ascii_case(p))
                && let Some(color) = paint(value, ink)
            {
                let start = from + colon + 1;
                out.push_str(&css[done..start]);
                out.push_str(&color);
                done = start + value.trim_end().len();
            }
        }
        from = end + 1;
    }
    if done == 0 {
        return Cow::Borrowed(css);
    }
    out.push_str(&css[done..]);
    Cow::Owned(out)
}

/// The picture of `asset` in one color, with the room it fills on the page.
pub(super) fn asset(asset: Asset, ink: Color, room: Rect) -> Result<Asset> {
    let ink = ink.opaque();
    if asset.mime == "image/svg+xml" {
        let Ok(svg) = std::str::from_utf8(&asset.bytes) else { return Ok(asset) };
        // Its one color can have a plate of its own.
        return Ok(Asset { bytes: drawing(svg, ink).into_bytes().into(), ink: Some(ink), ..asset });
    }
    bitmap(asset, ink, room)
}

#[cfg(feature = "raster")]
fn bitmap(asset: Asset, ink: Color, _: Rect) -> Result<Asset> {
    let mut pixels = super::raster::codec::decode(&asset.bytes, 64_000_000)?;
    for [r, g, b, _] in pixels.rgba.as_chunks_mut::<4>().0 {
        [*r, *g, *b] = [ink.r, ink.g, ink.b];
    }
    let bytes = pixels.encode(super::Format::Png, 100)?.into();
    Ok(Asset { stencil: Some(ink), file: asset.file, ..Asset::new("image/png", bytes) })
}

/// Without a decoder, the program that shows the drawing paints it.
#[cfg(not(feature = "raster"))]
fn bitmap(asset: Asset, ink: Color, room: Rect) -> Result<Asset> {
    let (w, h) = (room.width, room.height);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" preserveAspectRatio="none"><filter id="t" x="0" y="0" width="1" height="1"><feFlood flood-color="{}"/><feComposite in2="SourceAlpha" operator="in"/></filter><image width="{w}" height="{h}" preserveAspectRatio="none" filter="url(#t)" href=""##,
        ink.css_hex()
    );
    asset.append_url(&mut svg);
    svg.push_str("\"/></svg>");
    Ok(Asset::svg(&svg))
}

/// A drawing with every paint in `ink`. The shades of a mask stay, for they
/// say how much of the drawing shows.
pub(super) fn drawing(svg: &str, ink: Color) -> String {
    let options = roxmltree::ParsingOptions { allow_dtd: true, nodes_limit: 1_000_000, ..Default::default() };
    let Ok(doc) = roxmltree::Document::parse_with_options(svg, options) else { return svg.into() };
    let mut edits: Vec<(Range<usize>, String)> = vec![];
    let color = ink.css_hex();
    // Where the attributes of an element can be written.
    let open = |node: &roxmltree::Node<'_, '_>| {
        let start = node.range().start + 1;
        let name = svg[start..].find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>').unwrap_or(0);
        start + name..start + name
    };
    let mut skip = 0;
    for node in doc.descendants().filter(roxmltree::Node::is_element) {
        if node.range().start < skip {
            continue;
        }
        let tag = node.tag_name().name();
        if tag == "mask" {
            skip = node.range().end;
            let mut kept = String::new();
            for (key, otherwise) in [("fill", Some("#000000")), ("stroke", None)] {
                let own = node.ancestors().find_map(|n| n.attribute(key)).or(otherwise);
                if let (None, Some(value)) = (node.attribute(key), own) {
                    let _ = write!(kept, " {key}=\"{}\"", super::xml::Xml(value));
                }
            }
            edits.push((open(&node), kept));
            continue;
        }
        if tag.starts_with("animate") || tag == "set" {
            continue;
        }
        let mut added = String::new();
        let defaults: &[&str] = if node == doc.root_element() {
            &["fill", "color"]
        } else if tag == "stop" {
            &["stop-color"]
        } else {
            &[]
        };
        for key in defaults.iter().filter(|k| node.attribute(**k).is_none()) {
            let _ = write!(added, " {key}=\"{color}\"");
        }
        if !added.is_empty() {
            edits.push((open(&node), added));
        }
        for a in node.attributes().filter(|a| a.namespace().is_none()) {
            let at = a.range_value();
            if PAINTS.contains(&a.name()) {
                edits.extend(paint(a.value(), ink).map(|v| (at, v)));
            } else if a.name() == "style"
                && let Cow::Owned(css) = declarations(&svg[at.clone()], ink)
            {
                edits.push((at, css));
            }
        }
        if tag == "style" {
            for text in node.children().filter(roxmltree::Node::is_text) {
                let at = text.range();
                if let Cow::Owned(css) = declarations(&svg[at.clone()], ink) {
                    edits.push((at, css));
                }
            }
        }
    }
    edits.sort_by_key(|(at, _)| at.start);
    let mut out = String::with_capacity(svg.len() + 64 * edits.len());
    let mut done = 0;
    for (at, text) in edits {
        out.push_str(&svg[done..at.start]);
        out.push_str(&text);
        done = at.end;
    }
    out.push_str(&svg[done..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const INK: Color = Color::rgb(0x12, 0x34, 0x56);

    #[test]
    fn every_paint_takes_the_color_and_keeps_its_opacity() {
        let svg = concat!(
            "<svg xmlns='http://www.w3.org/2000/svg'><style>.a{fill:red;stroke:#00000080}</style>",
            "<path class='a'/><path fill='none' stroke=\"white\"/><path style='fill:rgb(1,2,3);opacity:.5'/>",
            "<g fill='rgba(1,2,3,0.4)'/><linearGradient id='g'><stop/><stop stop-color='#fff'/></linearGradient>",
            "<path fill='url(#g)'/></svg>"
        );
        let out = drawing(svg, INK);
        let expected = concat!(
            "<svg fill=\"#123456\" color=\"#123456\" xmlns='http://www.w3.org/2000/svg'>",
            "<style>.a{fill:#123456;stroke:rgba(18, 52, 86, 0.5)}</style>",
            "<path class='a'/><path fill='none' stroke=\"#123456\"/><path style='fill:#123456;opacity:.5'/>",
            "<g fill='rgba(18, 52, 86, 0.4)'/><linearGradient id='g'><stop stop-color=\"#123456\"/>",
            "<stop stop-color='#123456'/></linearGradient><path fill='url(#g)'/></svg>"
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn a_mask_keeps_its_shades() {
        let svg = "<svg fill='red'><mask id='m'><rect fill='white'/><path/></mask><rect mask='url(#m)'/></svg>";
        let out = drawing(svg, INK);
        assert!(out.contains("<mask fill=\"red\" id='m'><rect fill='white'/><path/></mask>"), "{out}");
        assert!(out.starts_with("<svg color=\"#123456\" fill='#123456'>"), "{out}");
    }
}
