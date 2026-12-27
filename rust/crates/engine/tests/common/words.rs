#![cfg(feature = "publication")]
/// A page of HTML without the elements that give each word its place, to
/// compare its text and its links with those of the other formats.
pub fn joined(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut open = vec![];
    let mut rest = html;
    while let Some(at) = rest.find("<span").into_iter().chain(rest.find("</span>")).min() {
        out.push_str(&rest[..at]);
        let end = at + rest[at..].find('>').unwrap() + 1;
        let tag = &rest[at..end];
        let word =
            ["style=\"left:", "style=\"right:", "class=\"pt-f"].iter().any(|a| tag[5..].trim_start().starts_with(a));
        let gone = if tag == "</span>" { open.pop().unwrap_or(false) } else { word };
        if tag != "</span>" {
            open.push(word);
        }
        if !gone {
            out.push_str(tag);
        }
        rest = &rest[end..];
    }
    out + rest
}
