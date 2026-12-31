//! Named colourants declared by a drawing, in paint order. Inspect
//! artwork only once per placed file and never resolve external URLs.
use std::collections::HashSet;
#[cfg(feature = "publication")]
mod paints;
#[cfg(all(feature = "pdf", feature = "raster"))]
pub(crate) use paints::for_press;
#[cfg(feature = "publication")]
pub(crate) use paints::screen;

fn paints(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" | "color" | "solid-color"
    )
}

/// Name and optional tint as a fraction of the plate.
type Ink<'a> = (&'a str, Option<f64>);

fn tint(raw: &str) -> Option<f64> {
    let v = raw.trim();
    let percent = v.strip_suffix('%');
    let t = percent.unwrap_or(v).trim().parse::<f64>().ok()?;
    if !t.is_finite() {
        return None;
    }
    let fraction = if percent.is_some() || t > 1. { t / 100. } else { t };
    Some(fraction.clamp(0., 1.))
}

/// Return the screen fallback separately even for a process ICC paint.
/// A CSS colour cannot itself contain an ICC function.
fn split(raw: &str) -> Option<(&str, Option<Ink<'_>>)> {
    let v = raw.trim().strip_suffix(')')?;
    let token = "icc-named-color(";
    let lower = v.to_ascii_lowercase();
    let (at, named) = lower.find(token).map(|p| (p, true)).or_else(|| lower.find("icc-color(").map(|p| (p, false)))?;
    let base = v[..at].trim();
    if base.is_empty() || !v.as_bytes()[at - 1].is_ascii_whitespace() {
        return None;
    }
    if !named {
        return Some((base, None));
    }
    let mut quote = None;
    let mut args = v[at + token.len()..].split(|c| {
        if let Some(q) = quote {
            if q == c {
                quote = None;
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c == ',' {
            return true;
        }
        false
    });
    let name = args.nth(1).unwrap_or_default().trim();
    let name = ['\'', '"'].iter().find_map(|&q| name.strip_prefix(q)?.strip_suffix(q)).unwrap_or(name).trim();
    let ink = (!name.is_empty()).then(|| (name, args.next().and_then(tint)));
    Some((base, ink))
}

fn named(raw: &str) -> Option<&str> {
    split(raw)?.1.map(|(name, _)| name)
}

/// Split a CSS priority from the paint, preserving it when the value changes.
fn priority(value: &str) -> (&str, &str) {
    if let Some((raw, suffix)) = value.rsplit_once('!')
        && suffix.trim().eq_ignore_ascii_case("important")
    {
        return (raw, " !important");
    }
    (value, "")
}

fn declarations(css: &str, mut emit: impl FnMut(&str)) {
    for entry in css.split([';', '{', '}']) {
        if let Some((key, value)) = entry.split_once(':')
            && paints(key.trim())
            && let Some(name) = named(priority(value).0)
        {
            emit(name);
        }
    }
}

pub(crate) fn mentions(bytes: &[u8], data_spot: bool) -> bool {
    bytes.windows(4).any(|s| s.eq_ignore_ascii_case(b"icc-") || data_spot && s.eq_ignore_ascii_case(b"spot"))
}

pub(crate) fn spot_names(bytes: &[u8]) -> Vec<String> {
    let Ok(xml) = std::str::from_utf8(bytes) else { return Vec::new() };
    if !mentions(bytes, true) {
        return Vec::new();
    }
    let options = roxmltree::ParsingOptions { nodes_limit: 1_000_000, ..Default::default() };
    let Ok(doc) = roxmltree::Document::parse_with_options(xml, options) else { return Vec::new() };
    let mut seen = HashSet::new();
    let mut inks = Vec::new();
    let mut emit = |name: &str| {
        if !seen.contains(name) {
            seen.insert(name.to_owned());
            inks.push(name.to_owned());
        }
    };
    for node in doc.descendants().filter(|n| n.is_element()) {
        let mut spot = None;
        for a in node.attributes() {
            if a.name().eq_ignore_ascii_case("data-spot") {
                spot = Some(a.value().trim()).filter(|s| !s.is_empty());
            } else if a.name().eq_ignore_ascii_case("style") {
                declarations(a.value(), &mut emit);
            } else if paints(a.name())
                && let Some(name) = named(a.value())
            {
                emit(name);
            }
        }
        if let Some(spot) = spot {
            emit(spot)
        }
        if node.tag_name().name().eq_ignore_ascii_case("style") {
            for text in node.children().filter(|n| n.is_text()).filter_map(|n| n.text()) {
                declarations(text, &mut emit);
            }
        }
    }
    inks
}

#[cfg(test)]
mod tests {
    use super::spot_names;
    #[test]
    fn inks_follow_decoded_paints_and_deduplicate_across_styles() {
        let art = br##"<svg xmlns="http://www.w3.org/2000/svg">
        <!-- <g data-spot="never"/> -->
        <style><![CDATA[.a{fill:#fff icc-named-color(c,"Gray, warm",.4)}]]></style>
        <rect data-spot=" A &amp; B " fill="#fcc icc-named-color(profile, &quot;Red&quot;)" />
        <path style="stroke:#333 ICC-NAMED-COLOR(P,'Gold');fill:none" data-spot="Red"/>
        <text>icc-named-color(no, never)</text><path fill="icc-named-color(no,never)"/>
        </svg>"##;
        assert_eq!(spot_names(art), ["Gray, warm", "Red", "A & B", "Gold"]);
        assert!(spot_names(b"<svg><g data-spot='Dan").is_empty());
    }
}
