//! The words that go with a family name, "de", "van der" or "d’", where a
//! reference writes them in the name itself. A name between quotation marks
//! keeps them as a part of it.
use super::{Value, list, s};

/// What stands between a particle and its name. An apostrophe or a hyphen
/// joins them.
pub(super) fn gap<'a>(particle: &str, space: &'a str) -> &'a str {
    if particle.ends_with(['\'', '’', '-', '‑']) { "" } else { space }
}
fn small(word: &str) -> bool {
    word.trim_start_matches(['\'', '’', '‘']).starts_with(char::is_lowercase)
}
/// Where the family name begins after its particles.
fn start(family: &str) -> usize {
    let mut at = 0;
    while let Some(word) = family[at..].split_whitespace().next().filter(|w| small(w)) {
        let rest = &family[at..];
        let from = rest.len() - rest.trim_start().len();
        // "d’Arcy" and "al-One" have theirs in the word.
        let sign = |(i, c): (usize, char)| {
            let after = &word[i + c.len_utf8()..];
            (i > 0 && matches!(c, '\'' | '’' | '-' | '‑') && after.starts_with(char::is_uppercase))
                .then_some(at + from + i + c.len_utf8())
        };
        if let Some(end) = word.char_indices().find_map(sign) {
            return end;
        }
        let next = at + from + word.len();
        if family[next..].trim().is_empty() {
            break;
        }
        at = next;
    }
    at
}
fn parsed(name: &Value) -> Option<Value> {
    let (family, given) = (s(&name["family"]), s(&name["given"]));
    if family.is_empty() || !s(&name["literal"]).is_empty() {
        return None;
    }
    let mut out = name.clone();
    if let Some(whole) = family.strip_prefix('"').and_then(|f| f.strip_suffix('"')) {
        out["family"] = whole.into();
        return Some(out);
    }
    if given.is_empty() {
        return None;
    }
    let mut changed = false;
    if s(&name["non-dropping-particle"]).is_empty() && small(family) {
        let at = start(family);
        if at > 0 {
            out["non-dropping-particle"] = family[..at].trim().into();
            out["family"] = family[at..].trim().into();
            changed = true;
        }
    }
    if s(&name["dropping-particle"]).is_empty() {
        let mut at = given.len();
        while let Some(word) = given[..at].split_whitespace().next_back().filter(|w| small(w)) {
            at = given[..at].trim_end().len() - word.len();
        }
        // A given name in small letters throughout is still a name, "anna".
        if (1..given.len()).contains(&at) {
            out["dropping-particle"] = given[at..].into();
            out["given"] = given[..at].trim_end().into();
            changed = true;
        }
    }
    changed.then_some(out)
}
/// The reference with the particles of its people apart, if any of them had
/// theirs in the name.
pub(super) fn apart(item: &Value) -> Option<Value> {
    let mut out: Option<Value> = None;
    for (key, value) in item.as_object()? {
        let people = list(value);
        if !people.first().is_some_and(Value::is_object) || key == "custom" {
            continue;
        }
        for (i, person) in people.iter().enumerate() {
            let Some(name) = parsed(person) else { continue };
            let place = &mut out.get_or_insert_with(|| item.clone())[key];
            if place.is_array() { place[i] = name } else { *place = name }
        }
    }
    out
}
