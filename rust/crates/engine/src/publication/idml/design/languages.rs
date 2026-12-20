use std::{collections::BTreeMap, sync::LazyLock};

static NAMES: LazyLock<BTreeMap<&str, &str>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../data/idml-languages.json")).expect("checked IDML names")
});

/// Translate an InDesign dictionary name or escaped Language reference
/// to an IETF tag. Unrecognized names have no implicit fallback locale.
pub fn language_tag(name: &str) -> Option<String> {
    let s = name.strip_prefix("Language/").unwrap_or(name);
    let s = s.strip_prefix("$ID/").unwrap_or(s);
    let decoded = s.replace("%3A", ":").replace("%3a", ":").replace("%20", " ");
    let name = decoded.trim();
    if let Some(tag) = NAMES.get(name) {
        return Some((*tag).into());
    }
    let mut parts = name.split('_');
    let language = parts.next()?;
    if let Some(region) = parts.next()
        && (2..=3).contains(&language.len())
        && language.bytes().all(|b| b.is_ascii_lowercase())
        && region.len() == 2
        && region.bytes().all(|b| b.is_ascii_uppercase())
        && parts.next().is_none_or(|year| year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()))
        && parts.next().is_none()
    {
        return Some(format!("{language}-{region}"));
    }
    let base = name.split(':').next()?.trim();
    NAMES.get(base).and_then(|tag| tag.split('-').next()).map(String::from)
}
