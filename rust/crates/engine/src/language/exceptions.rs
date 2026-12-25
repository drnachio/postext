//! Lists of words with their only breaks, read from the files that they
//! are kept in and merged into the settings.
use super::Languages;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// The words of a file, by the language that it names for them. A plain
/// list, a TeX `\hyphenation{…}` block or a JSON array name none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExceptionFile {
    /// The lists in the order of the file, with a hyphen at each break.
    pub lists: Vec<(ExceptionList, Vec<String>)>,
    /// What cannot be an entry: digits, signs or no letter.
    pub dropped: Vec<String>,
}

/// The list that some words go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExceptionList {
    /// The one that the reader of the file chooses.
    Unnamed,
    /// That of every language.
    All,
    /// That of a language tag.
    Language(String),
}

/// What a merge did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExceptionMerge {
    /// Words that the lists did not have.
    pub added: usize,
    /// Words that they had with other breaks.
    pub replaced: usize,
    /// Languages without patterns, whose words were left out.
    pub unknown: Vec<String>,
}

fn letter(c: char) -> bool {
    c.is_alphabetic() || is_combining_mark(c)
}

/// An entry with a hyphen at each break. A tilde in front keeps the word
/// whole, and other marks of a break count as hyphens.
fn entry(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mark = |c: char| matches!(c, '-' | '~' | '=' | '\u{ad}' | '\u{2027}' | '\u{2010}');
    let glue = if raw.starts_with('~') { "" } else { "-" };
    let word: String = raw.split(mark).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(glue).nfc().collect();
    // The dot of a Catalan l·l is part of the word.
    let letters = word.replace("l·l", "ll").replace("L·L", "LL");
    let valid = letters.chars().all(|c| c == '-' || letter(c));
    (valid && letters.chars().any(letter)).then_some(word)
}

/// The word of an entry without its breaks. Case counts.
fn word(entry: &str) -> String {
    entry.replace('-', "")
}

fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';')).filter(|entry| !entry.is_empty())
}

/// Entries of a plain list without its comments, or those of the blocks of
/// a TeX file when it has some.
fn entries(text: &str) -> Vec<String> {
    let blocks = |text: &str| -> Vec<String> {
        let block = text.split("\\hyphenation").skip(1).filter_map(|rest| rest.trim_start().strip_prefix('{'));
        block.filter_map(|rest| rest.split_once('}')).flat_map(|(block, _)| split(block).map(Into::into)).collect()
    };
    if text.split("\\hyphenation").skip(1).any(|rest| rest.trim_start().starts_with('{')) {
        let code = |line: &str| -> String {
            let comment = line.match_indices('%').find(|(at, _)| !line[..*at].ends_with('\\'));
            line[..comment.map_or(line.len(), |(at, _)| at)].into()
        };
        return blocks(&text.split('\n').map(code).collect::<Vec<_>>().join("\n"));
    }
    let comment = |line: &&str| ["#", "%", "//"].iter().any(|mark| line.trim_start().starts_with(mark));
    text.lines().filter(|line| !comment(line)).flat_map(|line| split(line).map(Into::into)).collect()
}

/// Entries of a file, the last one of a word given twice.
fn list(raw: &[String], dropped: &mut Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut places = BTreeMap::new();
    for raw in raw.iter().filter(|raw| !raw.trim().is_empty()) {
        match entry(raw) {
            Some(entry) => {
                if let Some(old) = places.insert(word(&entry), out.len()) {
                    out[old].clear();
                }
                out.push(entry);
            }
            None => dropped.push(raw.trim().into()),
        }
    }
    out.retain(|entry| !entry.is_empty());
    out
}

impl ExceptionFile {
    /// Read a file in any of its forms. In a JSON object each key is a
    /// language tag, or `*` for every language.
    ///
    /// ```
    /// use postext_engine::language::{ExceptionFile, ExceptionList};
    /// let file = ExceptionFile::read("% mine\n\\hyphenation{desa-rro-llo ~Postext a1}");
    /// assert_eq!(file.lists, [(ExceptionList::Unnamed, vec!["desa-rro-llo".into(), "Postext".into()])]);
    /// assert_eq!(file.dropped, ["a1"]);
    /// ```
    pub fn read(text: &str) -> Self {
        let text = text.trim_start_matches('\u{feff}').trim();
        let mut out = Self::default();
        let texts = |values: &[Value]| -> Vec<String> {
            values
                .iter()
                .filter(|v| !v.is_null())
                .map(|v| v.as_str().map_or_else(|| v.to_string(), Into::into))
                .collect()
        };
        let data = text.starts_with(['[', '{']).then(|| serde_json::from_str(text).ok()).flatten();
        let mut read = |target, raw: &[String]| {
            let words = list(raw, &mut out.dropped);
            if !words.is_empty() {
                out.lists.push((target, words));
            }
        };
        match data {
            Some(Value::Array(values)) => read(ExceptionList::Unnamed, &texts(&values)),
            Some(Value::Object(object)) => {
                let mut wrong = Vec::new();
                for (key, value) in &object {
                    let target = match key.trim() {
                        "" | "*" => ExceptionList::All,
                        tag => ExceptionList::Language(tag.into()),
                    };
                    match value {
                        Value::Array(values) => read(target, &texts(values)),
                        Value::String(text) => read(target, &entries(text)),
                        _ => wrong.push(key.clone()),
                    }
                }
                out.dropped.append(&mut wrong);
            }
            _ => read(ExceptionList::Unnamed, &entries(text)),
        }
        out
    }

    /// Merge the words into the settings of the hyphenation. Those without
    /// a language go to that of `language`, or to every language. An entry
    /// takes the place of the one for the same word.
    pub fn merge(&self, hyphenation: &mut Value, language: Option<&str>) -> ExceptionMerge {
        let mut out = ExceptionMerge::default();
        if !hyphenation.is_object() {
            *hyphenation = Value::Object(Map::new());
        }
        for (target, words) in &self.lists {
            let tag = match target {
                ExceptionList::Unnamed => language.filter(|tag| !matches!(tag.trim(), "" | "*")),
                ExceptionList::All => None,
                ExceptionList::Language(tag) => Some(tag.as_str()),
            };
            let slot = match tag {
                None => &mut hyphenation["exceptions"],
                Some(tag) => {
                    let Some(dictionary) = Languages::resolve(tag) else {
                        if !out.unknown.iter().any(|old| old == tag) {
                            out.unknown.push(tag.into());
                        }
                        continue;
                    };
                    let lists = &mut hyphenation["exceptionsByLanguage"];
                    if !lists.is_object() {
                        *lists = Value::Object(Map::new());
                    }
                    let Some(lists) = lists.as_object_mut() else { continue };
                    one_tag(lists, &dictionary, tag)
                }
            };
            join(slot, words, &mut out);
        }
        out
    }
}

/// The list of a dictionary. The tags that share it become the first one.
fn one_tag<'a>(object: &'a mut Map<String, Value>, dictionary: &str, tag: &str) -> &'a mut Value {
    let same: Vec<String> =
        object.keys().filter(|key| Languages::resolve(key).as_deref() == Some(dictionary)).cloned().collect();
    let mut all = Vec::new();
    for key in &same {
        all.extend(object[key].as_array().into_iter().flatten().cloned());
    }
    for key in same.iter().skip(1) {
        object.shift_remove(key);
    }
    let key = same.first().map_or_else(|| tag.trim().to_owned(), Clone::clone);
    object.insert(key.clone(), Value::Array(all));
    &mut object[&key]
}

fn join(slot: &mut Value, words: &[String], out: &mut ExceptionMerge) {
    let own = slot.as_array().into_iter().flatten().filter_map(|v| entry(v.as_str()?));
    let mut all: BTreeMap<String, String> = own.map(|entry| (word(&entry), entry)).collect();
    for entry in words {
        match all.insert(word(entry), entry.clone()) {
            None => out.added += 1,
            Some(old) if old != *entry => out.replaced += 1,
            Some(_) => (),
        }
    }
    let mut all: Vec<String> = all.into_values().collect();
    all.sort_unstable();
    *slot = all.into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_file_is_read_in_every_form() {
        let lists = |text: &str| ExceptionFile::read(text).lists;
        let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let plain = "# mine\nhy\u{ad}phen=ation, col‧le; -edge-\nHY-PHENATION hyphen-ation cel·la";
        let expected = words(&["col-le", "edge", "HY-PHENATION", "hyphen-ation", "cel·la"]);
        assert_eq!(lists(plain), [(ExceptionList::Unnamed, expected)]);
        assert_eq!(ExceptionFile::read("col·le a1 mar").dropped, ["a1"]);
        let tex = "\\documentclass{book} % \\hyphenation{no}\n\\hyphenation {uno dos-tres}\\hyphenation{cua-tro}";
        assert_eq!(lists(tex), [(ExceptionList::Unnamed, words(&["uno", "dos-tres", "cua-tro"]))]);
        let json = ExceptionFile::read(r#"{"*": ["mar"], "es": "so~~l lu-na", "x": 4}"#);
        assert_eq!(json.lists[0], (ExceptionList::All, words(&["mar"])));
        assert_eq!(json.lists[1], (ExceptionList::Language("es".into()), words(&["so-l", "lu-na"])));
        assert_eq!(json.dropped, ["x"]);
    }

    #[test]
    fn an_entry_replaces_that_of_the_same_word() {
        let mut rules = json!({"exceptionsByLanguage": {"es-MX": ["de-sa-rro-llo", "mar"], "es": ["sol"]}});
        let done = ExceptionFile::read("desa-rro-llo luna").merge(&mut rules, Some("es"));
        assert_eq!((done.added, done.replaced), (1, 1));
        assert_eq!(rules["exceptionsByLanguage"], json!({"es-MX": ["desa-rro-llo", "luna", "mar", "sol"]}));
        let done = ExceptionFile::read(r#"{"*": ["mar"], "ar": ["mar"]}"#).merge(&mut rules, None);
        assert_eq!((done.added, done.unknown), (1, vec!["ar".into()]));
        assert_eq!(rules["exceptions"], json!(["mar"]));
    }
}
