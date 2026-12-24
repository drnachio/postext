//! Changes the running text takes from the settings as it is read, so the
//! contents, the running heads and the layout see one wording.
use super::{BlockKind, Inline, Span, Text};
use serde_json::Value;

/// Vowel marks an unvocalised edition leaves out (`bodyText.tashkil`).
/// Hamza and madda are letters and stay, as do the honorific signs.
fn vowel(c: char, shadda: bool) -> bool {
    matches!(c, '\u{64b}'..='\u{650}' | '\u{652}' | '\u{656}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6dc}'
        | '\u{6df}'..='\u{6e4}' | '\u{6e7}' | '\u{6e8}' | '\u{6ea}'..='\u{6ed}' | '\u{8ca}'..='\u{8e1}'
        | '\u{8e3}'..='\u{8ff}')
        || shadda && c == '\u{651}'
}

/// The text without its marks, nor the space a lone mark leaves doubled.
fn unvocalised(text: &Text, shadda: bool) -> Option<Text> {
    if !text.value.chars().any(|c| vowel(c, shadda)) {
        return None;
    }
    let intact: Vec<_> = text.spans.iter().filter(|s| matches!(s.role, Inline::Math(_))).map(|s| &s.range).collect();
    let mut out = String::with_capacity(text.value.len());
    let mut from = vec![];
    let (mut blank, mut gap, mut at) = (true, false, 0);
    for c in text.value.chars() {
        let units = at..at + c.len_utf16();
        at = units.end;
        let space = c.is_whitespace() || c == '\u{feff}';
        let formula = intact.iter().any(|r| r.contains(&units.start));
        if !formula && (vowel(c, shadda) || gap && blank && space) {
            gap = true;
            continue;
        }
        (blank, gap) = (space, false);
        out.push(c);
        from.extend(units);
    }
    let mut result = text.clone();
    result.rewrite(out, &from);
    Some(result)
}

/// The dash that opens a line of dialogue keeps the width of its space on
/// a justified line, and no line ends on it.
fn opening_dash(text: &mut Text) {
    let rest = text.value.strip_prefix("— ").or_else(|| text.value.strip_prefix("– "));
    if !rest.is_some_and(|r| r.starts_with(|c: char| !c.is_whitespace() && c != '\u{feff}')) {
        return;
    }
    let formula = |s: &Span| s.range.contains(&1) && matches!(s.role, Inline::Math(_));
    if !text.spans.iter().any(formula) {
        text.value = text.value.replacen(' ', "\u{a0}", 1).into();
    }
}

pub(super) fn apply(blocks: &mut [super::At], settings: &Value, locale: &str) {
    let body = &settings["bodyText"];
    let shadda = match body["tashkil"].as_str() {
        Some("strip") => Some(true),
        Some("strip-vowels") => Some(false),
        _ => None,
    };
    let dashes = !matches!(body["wordTies"].as_str(), Some("allow" | "warn"))
        && crate::paragraph::ties::Language::of(crate::style::text_locale(settings, locale)).is_some();
    if shadda.is_none() && !dashes {
        return;
    }
    for (_, block) in blocks {
        if let Some(shadda) = shadda
            && !matches!(
                block.kind,
                BlockKind::Math(_) | BlockKind::Code(_) | BlockKind::Diagram(_) | BlockKind::Score(_)
            )
            && let Some(text) = unvocalised(&block.text, shadda)
        {
            block.text = text;
        }
        if dashes && matches!(block.kind, BlockKind::Paragraph | BlockKind::Quote) {
            opening_dash(&mut block.text);
        }
    }
}
