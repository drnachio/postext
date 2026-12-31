//! Named colourants declared by a drawing, in paint order. Inspect
//! artwork only once per placed file and never resolve external URLs.
use std::collections::HashSet;

fn paints(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" | "color" | "solid-color"
    )
}

fn named(raw: &str) -> Option<&str> {
    let v = raw.trim().strip_suffix(')')?;
    let token = "icc-named-color(";
    let at = v.to_ascii_lowercase().find(token)?;
    if v[..at].trim().is_empty() || !v.as_bytes()[at - 1].is_ascii_whitespace() {
        return None;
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
    let name = args.nth(1)?.trim();
    let unquoted = ['\'', '"'].iter().find_map(|&q| name.strip_prefix(q)?.strip_suffix(q)).unwrap_or(name);
    Some(unquoted.trim()).filter(|s| !s.is_empty())
}

fn declarations(css: &str, mut emit: impl FnMut(&str)) {
    for entry in css.split([';', '{', '}']) {
        if let Some((key, value)) = entry.split_once(':')
            && paints(key.trim())
            && let Some(name) = named(value)
        {
            emit(name);
        }
    }
}

pub(crate) fn spot_names(bytes: &[u8]) -> Vec<String> {
    let Ok(xml) = std::str::from_utf8(bytes) else { return Vec::new() };
    if !bytes.windows(4).any(|s| s.eq_ignore_ascii_case(b"spot") || s.eq_ignore_ascii_case(b"icc-")) {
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
