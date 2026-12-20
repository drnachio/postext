//! Small, deterministic locale matcher for preset keys. Preserve manifest
//! order for equal scores. Never take wording from a different script.
use serde_json::Value;

fn normalized(tag: &str) -> String {
    tag.trim().replace('_', "-").to_ascii_lowercase()
}

struct Parts<'a> {
    language: &'a str,
    script: &'a str,
    region: &'a str,
    explicit: bool,
}

fn parts(tag: &str) -> Parts<'_> {
    let mut tags = tag.split('-');
    let language = tags.next().unwrap_or("");
    let mut script = "";
    let mut region = "";
    for sub in tags {
        match sub.len() {
            1 => break,
            4 if sub.bytes().all(|c| c.is_ascii_alphabetic()) => script = sub,
            2 => region = sub,
            3 if sub.bytes().all(|c| c.is_ascii_digit()) => region = sub,
            _ => (),
        }
    }
    if script.is_empty() {
        script = match (language, region) {
            ("zh", "tw" | "hk" | "mo") => "hant",
            ("zh", _) => "hans",
            ("sr", "me") => "latn",
            ("mn", "cn") => "mong",
            ("sr" | "mn" | "ru" | "bg" | "uk" | "be", _) => "cyrl",
            ("uz", "af") | ("pa", "pk") | ("az", "ir") | ("ku", "iq" | "ir") => "arab",
            ("pa", _) => "guru",
            ("sd", "in") => "deva",
            ("ks" | "sd" | "ar" | "fa" | "ur", _) => "arab",
            _ => "latn",
        };
    }
    let explicit = !region.is_empty();
    if !explicit {
        region = match (language, script) {
            ("zh", "hant") => "tw",
            ("zh", _) => "cn",
            ("pt", _) => "br",
            ("en", _) => "us",
            ("es", _) => "es",
            ("fr", _) => "fr",
            ("de", _) => "de",
            ("sr", _) => "rs",
            _ => "",
        };
    }
    Parts { language, script, region, explicit }
}

fn score(key: &str, requested: &str) -> u8 {
    let (a, b) = (normalized(key), normalized(requested));
    if a == b {
        return 5;
    }
    let (a, b) = (parts(&a), parts(&b));
    if a.language != b.language || a.language.is_empty() {
        0
    } else if a.script != b.script {
        1
    } else if b.explicit && a.region == b.region {
        4
    } else if a.explicit {
        2
    } else {
        3
    }
}

fn best<'a>(keys: impl IntoIterator<Item = &'a str>, request: &str) -> Option<(&'a str, u8)> {
    let mut result = None;
    for key in keys {
        let s = score(key, request);
        if s > result.map_or(0, |(_, previous)| previous) {
            result = Some((key, s));
        }
    }
    result
}

pub(super) struct Edition<'a> {
    pub tag: String,
    pub config_tag: String,
    pub chapters: &'a Value,
    pub wording: &'a Value,
    pub wording_key: Option<&'a str>,
}

pub(super) fn edition<'a>(manifest: &'a Value, request: Option<&str>) -> Edition<'a> {
    let home = manifest["locale"].as_str().filter(|s| !s.trim().is_empty());
    let request = request.or(home).unwrap_or("en");
    let source = if manifest["version"] == 1 { &manifest["markdown"] } else { &manifest["chapters"] };
    let localized = manifest["localized"].as_object();
    let mut keys = Vec::new();
    if let Some(map) = source.as_object() {
        keys.extend(map.keys().map(String::as_str));
    } else if let Some(map) = localized.filter(|m| !m.is_empty()) {
        keys.extend(home);
        keys.extend(map.keys().map(String::as_str));
    }
    let key = best(keys.iter().copied(), request)
        .or_else(|| home.and_then(|tag| best(keys.iter().copied(), tag)))
        .map(|pair| pair.0)
        .or_else(|| keys.first().copied());
    let chapters = if source.is_object() { &source[key.unwrap_or_default()] } else { source };
    let tag = key.or(home).unwrap_or(request);
    let config_tag = key
        .or(home)
        .or_else(|| manifest["config"]["locale"].as_str())
        .or_else(|| manifest["config"]["bodyText"]["hyphenation"]["locale"].as_str())
        .unwrap_or(request);
    let wording_key = localized.and_then(|map| {
        let (found, rank) = best(map.keys().map(String::as_str), tag)?;
        if rank < 5 && home.is_some_and(|h| score(h, tag) == 5) {
            return None;
        }
        if rank == 1
            && matches!(
                parts(&normalized(tag)).language,
                "zh" | "sr" | "uz" | "pa" | "az" | "bs" | "mn" | "ks" | "sd" | "ku"
            )
        {
            return None;
        }
        Some(found)
    });
    let wording = wording_key.and_then(|key| localized?.get(key)).unwrap_or(&Value::Null);
    Edition { tag: tag.to_owned(), config_tag: config_tag.to_owned(), chapters, wording, wording_key }
}

pub(crate) fn label_key(locale: &str) -> String {
    let tag = normalized(locale);
    let p = parts(&tag);
    match (p.language, p.script) {
        ("zh", "hant") => "zh-hant".into(),
        ("zh", _) => "zh-hans".into(),
        ("sr", "latn") => "sr-latn".into(),
        ("no", _) => "nb".into(),
        _ => p.language.to_owned(),
    }
}
