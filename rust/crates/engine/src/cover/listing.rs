//! The keywords and the description of a book against the rules of the shop
//! of a printer.
use super::Notice;
use super::read::list;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(on) => on.to_string(),
        _ => String::new(),
    }
}

fn keywords(metadata: &Value) -> Vec<String> {
    let value = &metadata["keywords"];
    let items: Vec<String> = if value.is_array() {
        list(value).iter().map(text).collect()
    } else {
        let line = text(value);
        let split: &[char] = if line.contains([';', '\n']) { &[';', '\n'] } else { &[','] };
        line.split(split).map(str::to_owned).collect()
    };
    items.iter().map(|word| word.trim().to_owned()).filter(|word| !word.is_empty()).collect()
}

/// The text with what `tag` returns for each tag. An unclosed one ends it.
fn tags(html: &str, mut tag: impl FnMut(&str, bool) -> &'static str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((before, after)) = rest.split_once('<') {
        out.push_str(before);
        let Some((inside, after)) = after.split_once('>') else { return out };
        let name = inside.strip_prefix('/').unwrap_or(inside);
        let end = name.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(name.len());
        let name = if name.starts_with(|c: char| c.is_ascii_alphabetic()) { &name[..end] } else { "" };
        out.push_str(tag(&name.to_ascii_lowercase(), inside.starts_with('/')));
        rest = after;
    }
    out + rest
}

fn entity(name: &str) -> Option<char> {
    let name = name.to_ascii_lowercase();
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix('x') {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return code.ok().filter(|code| *code > 0).and_then(char::from_u32);
    }
    Some(match name.as_str() {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => return None,
    })
}

/// A description as it is read.
fn visible(html: &str) -> String {
    let bare = tags(html, |name, closes| {
        let breaks =
            if closes { matches!(name, "p" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6") } else { name == "br" };
        if breaks { " " } else { "" }
    });
    let mut out = String::with_capacity(bare.len());
    let mut rest = bare.as_str();
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let read = rest.find(';').and_then(|end| Some((entity(&rest[1..end])?, end + 1)));
        let (c, end) = read.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words in lower case without accents.
fn words(text: &str) -> Vec<String> {
    let bare: String = text.nfkd().filter(|c| !is_combining_mark(*c)).collect();
    let bare = bare.to_lowercase();
    bare.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

/// Near enough to the singular of an English word.
fn singular(word: String) -> String {
    let length = word.chars().count();
    if length > 4 && word.ends_with("ies") {
        format!("{}y", &word[..word.len() - 3])
    } else if length > 3 && word.ends_with('s') && !word.ends_with("ss") {
        word[..word.len() - 1].to_owned()
    } else {
        word
    }
}

/// Whether a term is in a text, not inside a longer word.
fn has(text: &str, term: &str) -> bool {
    let (text, term) = (text.to_lowercase(), term.to_lowercase());
    !term.is_empty()
        && text.match_indices(&term).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + term.len()..].chars().next();
            ![before, after].into_iter().flatten().any(char::is_alphanumeric)
        })
}

fn link(text: &str) -> Option<&str> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.split_whitespace().find_map(|raw| {
        let bare = raw
            .trim_start_matches(['(', '"', '\'', '¿', '¡'])
            .trim_end_matches([')', '"', '\'', '.', ',', ';', ':', '!', '?']);
        let starts = |with: &str| bare.get(..with.len()).is_some_and(|start| start.eq_ignore_ascii_case(with));
        if ["http://", "https://", "www."].into_iter().any(starts) {
            return Some(bare);
        }
        let (user, domain) = bare.split_once('@')?;
        let user = !user.is_empty() && user.chars().all(|c| word(c) || matches!(c, '.' | '+' | '-'));
        let parts: Vec<_> = domain.split('.').collect();
        let domain =
            parts.len() > 1 && parts.iter().all(|part| !part.is_empty() && part.chars().all(|c| word(c) || c == '-'));
        (user && domain).then_some(bare)
    })
}

/// What a shop would not take.
pub(super) fn check(metadata: &Value, rules: &Value) -> Vec<Notice> {
    let mut out = Vec::new();
    let platform = &rules["platform"];
    let limit = |part: &str, key: &str| rules[part][key].as_u64();
    let over = |size: usize, limit: Option<u64>| limit.filter(|most| size as u64 > *most);
    let words_of = keywords(metadata);
    let count = words_of.len();
    if let Some(max) = over(count, limit("keywords", "max")) {
        out.push(Notice::new("listingKeywordsTooMany", json!({"platform": platform, "count": count, "max": max})));
    }
    let line = words_of.iter().map(|word| word.chars().count()).sum::<usize>() + count.saturating_sub(1);
    if let Some(max) = over(line, limit("keywords", "maxLineChars")) {
        out.push(Notice::new("listingKeywordLineTooLong", json!({"platform": platform, "chars": line, "max": max})));
    }
    let title: BTreeSet<_> =
        ["title", "subtitle", "author"].into_iter().flat_map(|key| words(&text(&metadata[key]))).collect();
    let mut seen = BTreeMap::new();
    for keyword in &words_of {
        let (bytes, chars) = (keyword.len(), keyword.chars().count());
        if let Some(max) = over(bytes, limit("keywords", "maxBytes")) {
            let data = json!({"platform": platform, "keyword": keyword, "bytes": bytes, "max": max});
            out.push(Notice::new("listingKeywordTooLong", data));
        }
        if let Some(max) = over(chars, limit("keywords", "maxChars")) {
            let data = json!({"platform": platform, "keyword": keyword, "chars": chars, "max": max});
            out.push(Notice::new("listingKeywordTooManyChars", data));
        }
        let words = words(keyword);
        let same: Vec<_> = words.iter().cloned().map(singular).collect();
        if let Some(of) = seen.get(&same) {
            out.push(Notice::new("listingKeywordRepeated", json!({"keyword": keyword, "of": of})));
        } else {
            seen.insert(same, keyword);
        }
        if !words.is_empty() && words.iter().all(|word| title.contains(word)) {
            out.push(Notice::new("listingKeywordInTitle", json!({ "keyword": keyword })));
        }
        let banned =
            list(&rules["bannedTerms"]).iter().find(|term| term.as_str().is_some_and(|term| has(keyword, term)));
        if let Some(term) = banned {
            let data = json!({"platform": platform, "keyword": keyword, "term": term});
            out.push(Notice::new("listingKeywordBanned", data));
        }
    }
    let description = text(&metadata["description"]);
    let description = description.trim();
    if description.is_empty() {
        return out;
    }
    let chars = description.chars().count();
    if let Some(max) = over(chars, limit("description", "maxChars")) {
        out.push(Notice::new("listingDescriptionTooLong", json!({"platform": platform, "chars": chars, "max": max})));
    }
    let bytes = description.len();
    if let Some(max) = over(bytes, limit("description", "maxBytes")) {
        let data = json!({"platform": platform, "bytes": bytes, "max": max});
        out.push(Notice::new("listingDescriptionTooManyBytes", data));
    }
    let letters = description.chars().filter(|c| !c.is_whitespace()).count();
    if let Some(min) = limit("description", "minChars").filter(|least| (letters as u64) < *least) {
        out.push(Notice::new(
            "listingDescriptionTooShort",
            json!({"platform": platform, "chars": letters, "min": min}),
        ));
    }
    if let Some(allowed) = rules["description"]["tags"].as_array() {
        let mut reported = BTreeSet::new();
        tags(description, |tag, _| {
            if !tag.is_empty() && allowed.iter().all(|own| own != tag) && reported.insert(tag.to_owned()) {
                out.push(Notice::new("listingDescriptionTag", json!({"platform": platform, "tag": tag})));
            }
            ""
        });
    }
    if let Some(link) = link(&visible(description)) {
        out.push(Notice::new("listingDescriptionLink", json!({ "text": link })));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shop_reads_words_and_tags() {
        let rules = json!({"platform": "P", "keywords": {"max": 4, "maxBytes": 12}, "bannedTerms": ["free"],
            "description": {"maxChars": 200, "minChars": 5, "tags": ["b"]}});
        let metadata = json!({"title": "The Río", "keywords": "novels; novel; rio; carefree; free book; ñññññññ",
            "description": "<b>See</b><script>x</script> <br/>www.example.org, &amp;"});
        let kinds: Vec<_> = check(&metadata, &rules).iter().map(|n| n.kind).collect();
        assert_eq!(
            kinds,
            [
                "listingKeywordsTooMany",
                "listingKeywordRepeated",
                "listingKeywordInTitle",
                "listingKeywordBanned",
                "listingKeywordTooLong",
                "listingDescriptionTag",
                "listingDescriptionTag",
                "listingDescriptionLink",
            ]
        );
        assert_eq!(visible("a<br>b&#x41;&bogus; <i"), "a bA&bogus;");
        assert_eq!(link("(Write to me.x@example.org!)"), Some("me.x@example.org"));
        assert_eq!((link("a@b"), keywords(&json!({"keywords": "a, b"})).len()), (None, 2));
    }
}
