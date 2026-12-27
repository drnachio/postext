//! The font families that a book names, found without composing it. A host
//! that keeps many fonts registers the ones that the book can ask for.
pub(crate) mod cuts;
use super::Document;
use serde_json::Value;
use std::collections::BTreeSet;

/// The first family of a stack, without quotes or the features and axes
/// that a derived family carries after `@`.
fn primary(stack: &str) -> &str {
    let first = stack.split(',').next().unwrap_or(stack);
    first.split('@').next().unwrap_or(first).trim().trim_matches(['\'', '"']).trim()
}

fn add(out: &mut BTreeSet<String>, stack: &str) {
    let name = primary(stack);
    if !name.is_empty() {
        out.insert(name.to_owned());
    }
}

fn walk(node: &Value, out: &mut BTreeSet<String>) {
    match node {
        Value::Array(list) => list.iter().for_each(|v| walk(v, out)),
        Value::Object(map) if map.get("enabled") != Some(&Value::Bool(false)) => {
            for (key, value) in map {
                match value.as_str() {
                    Some(name) if key == "fontFamily" || key.ends_with("FontFamily") => add(out, name),
                    Some(_) => (),
                    None => walk(value, out),
                }
            }
        }
        _ => (),
    }
}

/// The values of the `font` attributes of a text, which stand in braces.
fn attributes(text: &str, out: &mut BTreeSet<String>) {
    for (at, _) in text.match_indices("font") {
        if text[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-')) {
            continue;
        }
        let line = &text[text[..at].rfind('\n').map_or(0, |n| n + 1)..at];
        if line.rfind('{').is_none_or(|open| line[open..].contains('}')) {
            continue;
        }
        let Some(value) = text[at + 4..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        let end = match value.chars().next() {
            Some(quote @ ('"' | '\'')) => value[1..].find([quote, '\n']).map(|n| n + 1),
            _ => value.find(|c: char| c.is_whitespace() || c == '}'),
        };
        add(out, &value[..end.unwrap_or(value.len())]);
    }
}

fn opens(text: &str, marks: &[&str]) -> bool {
    text.lines().any(|line| {
        // A fence can stand in a quotation or a list.
        let line = line.trim_start_matches([' ', '\t', '>', '-', '*', '+']);
        marks.iter().any(|mark| {
            // `:::pagebreak` is not a page of a comic.
            line.strip_prefix(mark)
                .is_some_and(|rest| !mark.starts_with(':') || !rest.starts_with(|c: char| c.is_alphanumeric()))
        })
    })
}

fn weights(node: &Value, out: &mut BTreeSet<u16>) {
    match node {
        Value::Array(list) => list.iter().for_each(|v| weights(v, out)),
        Value::Object(map) => {
            for (key, value) in map {
                match value.as_u64() {
                    Some(n @ 1..=1000) if key.ends_with("ontWeight") => _ = out.insert(n as u16),
                    _ => weights(value, out),
                }
            }
        }
        _ => (),
    }
}

impl Document {
    /// Weights that the settings of this edition name, with the regular and
    /// the bold that any text can ask for. Together with
    /// [Document::font_families] they bound the faces of a composition.
    ///
    /// ```
    /// let book = postext_engine::Document::markdown("Text.")
    ///     .with_config(serde_json::json!({"bodyText": {"boldFontWeight": 600}}))?;
    /// assert!([400, 600, 700].iter().all(|weight| book.font_weights().contains(weight)));
    /// # Ok::<(), postext_engine::Error>(())
    /// ```
    pub fn font_weights(&self) -> BTreeSet<u16> {
        let mut out = BTreeSet::from([400, 700]);
        weights(crate::style::defaults(), &mut out);
        weights(self.config(), &mut out);
        out
    }

    /// Families whose variable files the settings need, in lower case: the
    /// bases of `fontVariations` and of the families written with axes or a
    /// named instance. A static cut has neither.
    ///
    /// ```
    /// let book = postext_engine::Document::markdown("Text.")
    ///     .with_config(serde_json::json!({"headings": {"fontFamily": "Roboto Flex@wdth=80"}}))?;
    /// assert!(book.variable_families().contains("roboto flex"));
    /// # Ok::<(), postext_engine::Error>(())
    /// ```
    pub fn variable_families(&self) -> BTreeSet<String> {
        fn varied(node: &Value, out: &mut BTreeSet<String>) {
            match node {
                Value::Array(list) => list.iter().for_each(|v| varied(v, out)),
                Value::Object(map) => {
                    for (key, value) in map {
                        match value.as_str() {
                            Some(name) if key == "fontFamily" || key.ends_with("FontFamily") => {
                                let settings = name.rsplit_once('@').map_or("", |(_, rest)| rest);
                                if settings
                                    .split('+')
                                    .any(|s| crate::font::instances::is_setting(s.trim_matches(['"', '\''])))
                                {
                                    add(out, name);
                                }
                            }
                            Some(_) => (),
                            None => varied(value, out),
                        }
                    }
                }
                _ => (),
            }
        }
        let mut out = BTreeSet::new();
        varied(self.config(), &mut out);
        for alias in self.config()["fontVariations"].as_array().into_iter().flatten() {
            if let Some(name) = alias["family"].as_str() {
                add(&mut out, name);
            }
        }
        out.into_iter().map(|name| name.to_lowercase()).collect()
    }

    /// Families that the settings and the text of this edition can ask
    /// for, by the names written there. Includes the built-in families of
    /// body text and headings, of listings and of comic lettering when the
    /// book has them, and the families that `customFonts` names as fallbacks.
    /// This reads no font file. A family that the book carries is listed too.
    ///
    /// ```
    /// use postext_engine::Document;
    ///
    /// let book = Document::markdown("Set :icon[A]{font=\"My Icons\" glyph=star} here.");
    /// let names = book.font_families();
    /// assert!(names.contains("My Icons") && names.contains("EB Garamond"));
    /// ```
    pub fn font_families(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let config = self.config();
        walk(crate::style::defaults(), &mut out);
        walk(config, &mut out);
        if let Some(name) = config["symbolFont"].as_str() {
            add(&mut out, name);
        }
        let (mut listing, mut comic) = (config["codeStyle"].is_object(), config["comics"].is_object());
        for chapter in self.chapters() {
            let text = chapter.source.text();
            attributes(&text, &mut out);
            listing = listing || opens(&text, &["```", "~~~"]);
            comic = comic || opens(&text, &[":::page", ":::strip"]);
        }
        if listing && config["codeStyle"]["fontFamily"].as_str().is_none_or(|s| s.trim().is_empty()) {
            out.insert("Source Code Pro".into());
        }
        if comic && let Ok(book) = crate::comics::lettering::Catalogue::resolve(config, self.locale(), 96.) {
            for style in book.styles() {
                add(&mut out, &style.family);
            }
        }
        let own = out.clone();
        for font in config["customFonts"].as_array().into_iter().flatten() {
            let used = font["name"].as_str().is_some_and(|name| own.iter().any(|s| s.eq_ignore_ascii_case(name)));
            if let Some(name) = font["fallback"].as_str().filter(|_| used) {
                add(&mut out, name);
            }
        }
        // An alias of fontVariations is set from the files of its base.
        for alias in config["fontVariations"].as_array().into_iter().flatten() {
            if let Some(name) = alias["family"].as_str() {
                add(&mut out, name);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_what_the_book_can_ask_for() {
        let book = Document::markdown("```\ncode\n```\n\nA :icon[x]{glyph=a font='Glyphs One'}, not frontfont=No.")
            .with_config(json!({
                "bodyText": {"fontFamily": "'Mine', serif"},
                "headings": {"fontFamily": "Own@onum"},
                "header": {"enabled": false, "elements": [{"kind": "text", "fontFamily": "Off"}]},
                "customFonts": [{"name": "mine", "fallback": "Open"}, {"name": "Other", "fallback": "Unused"}],
            }))
            .unwrap();
        let names = book.font_families();
        for name in ["Mine", "Own", "Glyphs One", "Open", "Source Code Pro"] {
            assert!(names.contains(name), "{name} {names:?}");
        }
        for name in ["Off", "Unused", "No", "Comic Neue", "Bangers"] {
            assert!(!names.contains(name), "{name} {names:?}");
        }
        let comic = Document::markdown(":::page\n:::\n").font_families();
        assert!(comic.contains("Comic Neue") && comic.contains("Bangers"));
    }
}
