//! Passage language, base direction and editorial quotation marks. Text,
//! span boundaries and source correspondence are changed as one operation.
use super::{At, BlockKind, Inline, Text};
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Copy)]
struct Pairs<'a> {
    main: (&'a str, &'a str),
    inner: (&'a str, &'a str),
    space: &'a str,
}

fn pairs<'a>(cfg: &'a Value, locale: &str) -> Option<Pairs<'a>> {
    if cfg.is_object() {
        let pair = |k: &str| Some((cfg[k][0].as_str()?, cfg[k][1].as_str()?));
        let space = match cfg["spaceInside"].as_str() {
            Some("thin") => "\u{202f}",
            Some("nbsp") => "\u{a0}",
            _ => "",
        };
        return Some(Pairs { main: pair("primary")?, inner: pair("secondary")?, space });
    }
    if cfg != "auto" {
        return None;
    }
    let tag = locale.to_ascii_lowercase().replace('_', "-");
    let has = |part: &str| tag.split('-').any(|p| p == part);
    let lang = tag.split('-').next()?;
    let (a, b, c, d) = match lang {
        "en" if has("gb") => ("‘", "’", "“", "”"),
        "de" if has("ch") => ("«", "»", "‹", "›"),
        "pt" if has("pt") && tag.split('-').skip(1).any(|s| s == "pt") => ("«", "»", "“", "”"),
        "zh" if has("hant") || (!has("hans") && (has("tw") || has("mo") || has("hk"))) => ("「", "」", "『", "』"),
        "en" | "pt" | "nl" | "af" | "tr" | "ga" | "zh" | "ko" => ("“", "”", "‘", "’"),
        "cy" => ("‘", "’", "“", "”"),
        "de" | "cs" | "sk" | "sl" | "is" | "et" | "lt" => ("„", "“", "‚", "‘"),
        "es" | "fr" | "ca" | "gl" | "eu" | "it" | "el" => ("«", "»", "“", "”"),
        "pl" | "ro" => ("„", "”", "«", "»"),
        "hr" => ("„", "”", "‚", "’"),
        "sr" | "sh" | "bs" if lang != "sr" || has("latn") => ("„", "“", "‘", "’"),
        "hu" => ("„", "”", "»", "«"),
        "sv" | "fi" => ("”", "”", "’", "’"),
        "da" => ("»", "«", "›", "‹"),
        "no" | "nb" | "nn" => ("«", "»", "‘", "’"),
        "ru" | "uk" | "be" => ("«", "»", "„", "“"),
        "ja" => ("「", "」", "『", "』"),
        _ => return None,
    };
    Some(Pairs { main: (a, b), inner: (c, d), space: if lang == "fr" { "\u{202f}" } else { "" } })
}

fn elision(lang: &str, tail: &str) -> bool {
    let key = lang.split(['-', '_']).next().unwrap_or("");
    let word = tail.split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
    if word.len() > 8 {
        return false;
    }
    let word = word.to_ascii_lowercase();
    let w = word.as_str();
    (matches!(key, "en" | "")
        && matches!(
            w,
            "tis"
                | "twas"
                | "twere"
                | "twill"
                | "twould"
                | "em"
                | "n"
                | "til"
                | "cause"
                | "bout"
                | "nuff"
                | "gainst"
                | "neath"
                | "twixt"
                | "round"
                | "cept"
                | "fore"
                | "scuse"
                | "cos"
        ))
        || (matches!(key, "nl" | "") && matches!(w, "s" | "t" | "n" | "k" | "m"))
        || (matches!(key, "de" | "") && matches!(w, "s" | "n" | "ne" | "nen" | "nem" | "ner" | "nes" | "m"))
        || (matches!(key, "af" | "") && matches!(w, "n" | "s"))
}

fn replace(text: &mut Text, cfg: &Value, lang: &str) {
    if !text.value.contains(['\'', '"']) || text.spans.is_empty() {
        return;
    }
    let default = pairs(cfg, lang);
    let mut out = String::with_capacity(text.value.len());
    let mut from = Vec::with_capacity(text.units());
    let mut span_index = 0;
    let mut opened = None;
    let mut double = Vec::<Pairs<'_>>::new();
    let mut single = Vec::<Pairs<'_>>::new();
    let mut chars = text.value.char_indices().peekable();
    let mut at = 0;
    while let Some((pos, ch)) = chars.next() {
        while text.spans[span_index].range.end <= at && span_index + 1 < text.spans.len() {
            span_index += 1;
        }
        let s = &text.spans[span_index];
        if !matches!(ch, '\'' | '"')
            || matches!(
                s.role,
                Inline::Code
                    | Inline::Object(..)
                    | Inline::Citation(_)
                    | Inline::Reference(_)
                    | Inline::Math(_)
                    | Inline::Footnote(_)
            )
        {
            out.push(ch);
            from.extend(at..at + ch.len_utf16());
            at += ch.len_utf16();
            continue;
        }
        let lang = s.attrs.get("lang").map_or(lang, String::as_str);
        let here = if s.attrs.contains_key("lang") { pairs(cfg, lang) } else { default };
        let top = if ch == '"' { double.last() } else { single.last() }.copied();
        let before = text.value[..pos].chars().next_back();
        let after = chars.peek().map(|&(_, c)| c);
        let context =
            before.is_none_or(|c| c.is_whitespace() || "([{—–-/«‹„‚“‘「『¿¡".contains(c)) || opened == Some(at);
        let space = here.map_or("", |p| p.space);
        let spaced = ch == '"'
            && !space.is_empty()
            && double.is_empty()
            && after == Some(' ')
            && text.value[pos + 2..].starts_with(|c: char| !c.is_whitespace());
        let close = top.or(here);
        let closing = ch == '"'
            && close.is_some_and(|p| !p.space.is_empty())
            && !double.is_empty()
            && before.is_some_and(char::is_whitespace)
            && !after.is_some_and(char::is_alphanumeric);
        let opening = context && !closing && after.is_some_and(|c| !c.is_whitespace() || spaced);
        let mut add = |value: &str, k: usize| {
            out.push_str(value);
            from.extend(std::iter::repeat_n(k, value.encode_utf16().count()));
        };
        if ch == '\'' {
            if let Some(pair) = here
                && opening
                && !after.is_some_and(char::is_numeric)
                && !elision(lang, &text.value[pos + 1..])
            {
                add(pair.inner.0, at);
                single.push(pair);
                opened = Some(at + 1);
            } else if !opening
                && !(before.is_some_and(char::is_alphanumeric) && after.is_some_and(char::is_alphanumeric))
                && let Some(p) = single.pop()
            {
                add(p.inner.1, at);
            } else {
                add(if here.is_some() { "’" } else { "'" }, at);
            }
        } else if opening && let Some(p) = here {
            add(p.main.0, at);
            double.push(p);
            opened = Some(at + 1);
            if !space.is_empty() {
                if after == Some(' ') {
                    chars.next();
                    at += 1;
                }
                add(space, at);
            }
        } else if let Some(p) = close
            && before.is_some_and(|c| !c.is_whitespace() || !double.is_empty())
        {
            if !p.space.is_empty() {
                if out.ends_with(' ') {
                    out.pop();
                    out.push_str(p.space);
                } else {
                    out.push_str(p.space);
                    from.push(at);
                }
            }
            out.push_str(p.main.1);
            from.extend(std::iter::repeat_n(at, p.main.1.encode_utf16().count()));
            double.pop();
        } else {
            add("\"", at);
        }
        at += 1;
    }
    if out == *text.value {
        return;
    }
    let original = text.clone();
    text.set_map(from.iter().map(|&i| original.original(i).unwrap()));
    text.carry_boundaries(&original);
    if from.len() != text.units() {
        for span in Arc::make_mut(&mut text.spans) {
            span.range = from.partition_point(|&i| i < span.range.start)..from.partition_point(|&i| i < span.range.end);
        }
    }
    text.units = from.len();
    text.value = out.into();
}

pub(super) fn resolve(blocks: &mut [At], settings: &Value) {
    let mut stack = vec![];
    let mut language = None;
    let mut direction = None;
    let cfg = &settings["typography"]["quotes"];
    let lang = settings["locale"].as_str().unwrap_or("en-us");
    for (_, block) in blocks {
        if matches!(block.kind, BlockKind::End(_))
            && let Some((la, dir)) = stack.pop()
        {
            language = la;
            direction = dir;
        }
        block.language = block.attrs.get("lang").map(|v| Arc::from(v.as_str())).or_else(|| language.clone());
        block.direction = block.attrs.get("dir").map(|v| Arc::from(v.as_str())).or_else(|| direction.clone());
        if matches!(block.kind, BlockKind::Begin(_)) {
            stack.push((language, direction));
            language = block.language.clone();
            direction = block.direction.clone();
        }
        if !cfg.is_null()
            && matches!(
                block.kind,
                BlockKind::Heading(_) | BlockKind::Paragraph | BlockKind::Quote | BlockKind::ListItem(..)
            )
        {
            replace(&mut block.text, cfg, block.language.as_deref().unwrap_or(lang));
        }
    }
}
