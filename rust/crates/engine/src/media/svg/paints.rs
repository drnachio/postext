//! Only presentation attributes and CSS paints carry SVG 1.1 ICC
//! fallbacks. Preserve text, embedded images and unmodified source bytes.
#[cfg(all(feature = "pdf", feature = "raster"))]
mod cascade;
use super::{Ink, mentions, paints, priority, split};
use crate::xml::Xml;
use std::{borrow::Cow, ops::Range};

/// A press writer may replace a solid paint by a drawing-local key.
type Replace<'a> = dyn FnMut(&str, Ink<'_>) -> Option<String> + 'a;

fn paint(raw: &str, spot: Option<Ink<'_>>, replace: &mut Replace<'_>) -> Option<String> {
    let split = split(raw);
    let (base, own) = split.unwrap_or((raw.trim(), None));
    if let Some(ink) = spot.or(own)
        && let Some(s) = replace(base, ink)
    {
        return Some(s);
    }
    split.map(|_| base.to_owned())
}

fn declarations(css: &str, promote: bool, replace: &mut Replace<'_>) -> Option<String> {
    let mut out = String::new();
    let mut copied = 0;
    let mut start = 0;
    for segment in css.split([';', '{', '}']) {
        if let Some((key, value)) = segment.split_once(':')
            && paints(key.trim())
        {
            let (raw, mut suffix) = priority(value);
            let new = paint(raw, None, replace);
            if promote && !suffix.is_empty() && matches!(key.trim(), "fill" | "stroke") {
                suffix = "";
            } else if new.is_none() {
                start += segment.len() + 1;
                continue;
            }
            let from = start + key.len() + 1;
            let lead = value.len() - value.trim_start().len();
            out.push_str(&css[copied..from + lead]);
            out.push_str(new.as_deref().unwrap_or(raw.trim()));
            out.push_str(suffix);
            copied = from + value.len();
        }
        start += segment.len() + 1;
    }
    if copied == 0 {
        return None;
    }
    out.push_str(&css[copied..]);
    Some(out)
}

fn rewrite<'a>(xml: &'a str, press: bool, replace: &mut Replace<'_>) -> Cow<'a, str> {
    if !mentions(xml.as_bytes(), press) {
        return Cow::Borrowed(xml);
    }
    let options = roxmltree::ParsingOptions { nodes_limit: 1_000_000, ..Default::default() };
    let Ok(doc) = roxmltree::Document::parse_with_options(xml, options) else { return Cow::Borrowed(xml) };
    #[cfg(all(feature = "pdf", feature = "raster"))]
    let styles = (press && xml.contains("data-spot")).then(|| cascade::Cascade::new(&doc));
    #[cfg(all(feature = "pdf", feature = "raster"))]
    let promote = styles.as_ref().is_some_and(|s| s.important);
    #[cfg(not(all(feature = "pdf", feature = "raster")))]
    let promote = false;
    let mut out = String::new();
    let mut copied = 0;
    let mut edit = |range: Range<usize>, value: &str| {
        if range.start < copied {
            return;
        }
        out.push_str(&xml[copied..range.start]);
        out.push_str(value);
        copied = range.end;
    };
    for node in doc.descendants().filter(|n| n.is_element()) {
        #[cfg(all(feature = "pdf", feature = "raster"))]
        let inline = styles
            .as_ref()
            .map(|s| {
                let ink = node
                    .attribute("data-spot")
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(|name| (name, node.attribute("data-spot-tint").and_then(super::tint)));
                s.inline(node, ink, replace)
            })
            .unwrap_or_default();
        #[cfg(not(all(feature = "pdf", feature = "raster")))]
        let inline = String::new();
        if !inline.is_empty() && !node.has_attribute("style") {
            let start = node.range().start + 1;
            if let Some(n) = xml[start..].find(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>')) {
                edit(start + n..start + n, &format!(" style=\"{}\"", Xml(&inline)));
            }
        }
        for a in node.attributes() {
            let new = if a.name().eq_ignore_ascii_case("style") {
                let value = declarations(a.value(), false, replace);
                if inline.is_empty() {
                    value
                } else {
                    Some(format!("{inline}{}", value.as_deref().unwrap_or(a.value())))
                }
            } else if paints(a.name()) {
                paint(a.value(), None, replace)
            } else {
                None
            };
            if let Some(s) = new {
                edit(a.range_value(), &Xml(&s).to_string())
            }
        }
        if node.tag_name().name().eq_ignore_ascii_case("style") {
            for n in node.children().filter(|n| n.is_text()) {
                if let Some(s) = n.text().and_then(|css| declarations(css, promote, replace)) {
                    edit(n.range(), &Xml(&s).to_string());
                }
            }
        }
    }
    if copied == 0 {
        return Cow::Borrowed(xml);
    }
    out.push_str(&xml[copied..]);
    Cow::Owned(out)
}

pub(crate) fn screen(xml: &str) -> Cow<'_, str> {
    rewrite(xml, false, &mut |_, _| None)
}

#[cfg(all(feature = "pdf", feature = "raster"))]
pub(crate) fn for_press(xml: &str, mut replace: impl FnMut(&str, Ink<'_>) -> Option<String>) -> Cow<'_, str> {
    rewrite(xml, true, &mut replace)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_paints_leave_text_comments_and_other_properties_alone() {
        let xml = r##"<svg><style><![CDATA[.a{fill: red icc-color(input,1);stroke:#ccc icc-named-color(p,'Gray')}]]></style>
        <!-- fill="#123 icc-color(b, 1)" --><text>red icc-color(c,0)</text>
        <rect fill="#ace icc-named-color(p,&quot;Blue&quot;)" data-spot="sky"
              style="fill:rgb(1, 2, 3) icc-color(p, 0);font-family:'A &amp; B'"/></svg>"##;
        let s = screen(xml);
        let doc = roxmltree::Document::parse(&s).unwrap();
        let style = doc.descendants().find(|n| n.has_tag_name("style")).unwrap();
        assert_eq!(style.text(), Some(".a{fill: red;stroke:#ccc}"));
        let rect = doc.descendants().find(|n| n.has_tag_name("rect")).unwrap();
        assert_eq!(rect.attribute("fill"), Some("#ace"));
        assert_eq!(rect.attribute("style"), Some("fill:rgb(1, 2, 3);font-family:'A & B'"));
        assert!(s.contains("<!-- fill=\"#123 icc-color(b, 1)\" --><text>red icc-color(c,0)</text>"));
        assert!(matches!(screen(&s), Cow::Borrowed(_)));
    }
}
