//! Native hyphenation and dictionary word boundaries. Decompress one
//! dictionary on first use and share the compiled trie across workers.
mod breaks;
mod cjk_words;
pub(crate) mod dates;
mod exceptions;
use crate::utf16::Utf16 as _;
pub use cjk_words::{CjkWords, WordEnd};
pub(crate) mod collate;
mod rules;
mod syllables;
pub(crate) mod tag;
pub use breaks::{Break, BreakKind};
pub use exceptions::{ExceptionFile, ExceptionList, ExceptionMerge};
pub use rules::Hyphenation;
pub use tag::right_to_left;
pub(crate) use tag::{divides_words, first_letter_rtl};
mod packed {
    include!("../../data/languages.rs");
}
use crate::{Error, Offset, Result};
use postext_compress::inflate_raw;
use postext_hyphen::HyphenDict;
use postext_wordseg::{WordSegDict, WorkBuf};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// One compiled language with non-destructive, Unicode-aware word division.
pub struct Dictionary {
    pub(crate) patterns: HyphenDict,
    /// Minimum length of the first syllable in UTF-16 units.
    pub left: usize,
    /// Minimum length of the last syllable in UTF-16 units.
    pub right: usize,
}

fn lower(text: &str) -> String {
    let result = text.to_lowercase();
    if result.utf16_len() == text.utf16_len() {
        return result;
    }
    text.chars()
        .map(|c| {
            let mut it = c.to_lowercase();
            let lower = it.next().unwrap();
            if it.next().is_none() && c.len_utf16() == lower.len_utf16() { lower } else { c }
        })
        .collect()
}

fn tag_of(locale: &str) -> Option<String> {
    let tag = locale.trim().replace('_', "-").to_ascii_lowercase();
    let mut parts = tag.split('-');
    let lang = parts.next()?;
    let script = parts.clone().find(|p| p.len() == 4);
    if let Some(script) = script {
        let expected = match lang {
            "hi" | "mr" => Some("deva"),
            "bn" | "as" => Some("beng"),
            "pa" => Some("guru"),
            "gu" => Some("gujr"),
            "or" => Some("orya"),
            "ta" => Some("taml"),
            "te" => Some("telu"),
            "kn" => Some("knda"),
            "ml" => Some("mlym"),
            _ => None,
        };
        if expected.is_some_and(|s| s != script) {
            return None;
        }
    }
    let tag = match lang {
        "en" if parts.any(|p| p == "gb") => "en-gb",
        "en" => "en-us",
        "no" => "nb",
        "el" if parts.any(|p| p == "polyton") => "grc",
        "sr" | "sh" | "bs" | "cnr" => match script {
            Some("latn") => "sr-latn",
            Some("cyrl") => "sr",
            None if lang == "sr" => "sr",
            None => "sr-latn",
            _ => return None,
        },
        "mk" | "kk" | "ky" | "tt" | "ba" | "tg" | "mn" | "uk" | "ru" | "bg" | "be"
            if script.is_some_and(|s| s != "cyrl") =>
        {
            return None;
        }
        "pa" if script == Some("arab") || tag.ends_with("-pk") && script != Some("guru") => return None,
        _ => lang,
    };
    (packed::patterns(tag).is_some() || matches!(tag, "mk" | "kk" | "ky" | "tt" | "ba" | "tg")).then(|| tag.to_owned())
}

fn unpack(data: &[u8]) -> Result<Vec<u8>> {
    inflate_raw(data, 16 << 20).map_err(|_| Error::Configuration("corrupt language data".into()))
}

fn utf8(data: &[u8]) -> Result<&str> {
    std::str::from_utf8(data).map_err(|_| Error::Configuration("invalid dictionary encoding".into()))
}

impl Dictionary {
    /// Compile newline-separated TeX patterns or the front-coded Postext
    /// representation. ASCII underscores represent the two word boundaries.
    pub fn new(patterns: &str, left: usize, right: usize) -> Result<Self> {
        if patterns.len() > 16 << 20 || patterns.split(|c: char| c < ' ').any(|s| s.len() > 2048) {
            return Err(Error::Limit("hyphenation patterns"));
        }
        Ok(Self { patterns: HyphenDict::from_patterns(patterns), left, right })
    }

    fn from_pack(tag: &str) -> Result<Self> {
        if let Some((left, right, data, exceptions)) = packed::patterns(tag) {
            let mut d = Self::new(utf8(&unpack(data)?)?, left, right)?;
            for item in utf8(exceptions)?.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                d.exception(item)?;
            }
            Ok(d)
        } else if let Some(text) = syllables::patterns(tag) {
            Self::new(&text, 2, 2)
        } else {
            Err(Error::Unsupported(format!("no dictionary for {tag}")))
        }
    }

    /// Add a case-insensitive exception with U+2027 at legal boundaries.
    /// A word without a boundary is kept whole.
    pub fn exception(&mut self, entry: &str) -> Result<()> {
        let mut word = String::new();
        let mut count = 0u16;
        let mut divisions = vec![];
        for c in entry.chars() {
            if c == '‧' {
                divisions.push(count);
            } else {
                word.push(c);
                count = count.checked_add(c.len_utf16() as u16).ok_or(Error::Limit("hyphenation exception"))?;
            }
        }
        if !self.patterns.set_exception(&lower(&word), &divisions) {
            return Err(Error::Configuration("invalid hyphenation exception".into()));
        }
        Ok(())
    }

    /// Allowed break positions in one word, in its original UTF-8 bytes
    /// and UTF-16 units. Existing discretionary hyphens are not replaced.
    pub fn points(&self, word: &str) -> Vec<Offset> {
        self.limited_points(word, self.left, self.right)
    }

    fn limited_points(&self, word: &str, left: usize, right: usize) -> Vec<Offset> {
        if word.contains('\u{ad}') || word.len() > 4 * u16::MAX as usize {
            return vec![];
        }
        let padded: Vec<u16> = std::iter::once(95).chain(lower(word).encode_utf16()).chain([95]).collect();
        let mut breaks = vec![];
        self.patterns.hyphenate_padded(&padded, left, right, &mut vec![], &mut breaks);
        positions(word, breaks.into_iter().map(usize::from))
    }
}

fn positions(text: &str, indices: impl Iterator<Item = usize>) -> Vec<Offset> {
    let mut pending = indices.peekable();
    let mut utf16 = 0;
    let mut result = Vec::new();
    for (utf8, c) in text.char_indices() {
        if pending.peek().is_none() {
            break;
        }
        while pending.peek().is_some_and(|&n| n < utf16) {
            pending.next();
        }
        if pending.peek() == Some(&utf16) {
            result.push(Offset { utf8, utf16 });
            pending.next();
        }
        utf16 += c.len_utf16();
    }
    result
}

type Tables<T> = Arc<RwLock<BTreeMap<String, Arc<T>>>>;

// Compile outside the lock. A simultaneous first use can compute the
// same trie twice, but both workers will retain the same immutable data.
fn compiled<T>(tables: &Tables<T>, key: &str, load: impl FnOnce() -> Result<T>) -> Result<Arc<T>> {
    if let Some(value) = tables.read().unwrap_or_else(|e| e.into_inner()).get(key) {
        return Ok(value.clone());
    }
    let table = Arc::new(load()?);
    Ok(tables.write().unwrap_or_else(|e| e.into_inner()).entry(key.to_owned()).or_insert(table).clone())
}

/// Languages and segmentation data retained between compositions. Clones
/// share the fixed set of lazily compiled built-in dictionaries. A custom
/// registration changes only the collection on which it is made.
#[derive(Clone)]
#[cfg_attr(not(target_arch = "wasm32"), derive(Default))]
pub struct Languages {
    hyphens: BTreeMap<String, Arc<Dictionary>>,
    lists: BTreeMap<&'static str, Arc<WordSegDict>>,
    common: Tables<Dictionary>,
    segments: Tables<WordSegDict>,
    /// Words of the cited authors' names, which are never divided.
    names: Arc<BTreeSet<String>>,
}

// A web worker may keep a document, an editor and the synchronous language
// API in separate sessions on the same WASM instance. Share only compiled
// built-ins. The last session to close releases them. No custom dictionary,
// names or manuscript text belongs to this cache.
#[cfg(target_arch = "wasm32")]
impl Default for Languages {
    fn default() -> Self {
        use std::sync::{Mutex, Weak};
        type Pool<T> = Mutex<Weak<RwLock<BTreeMap<String, Arc<T>>>>>;
        fn tables<T>(pool: &Pool<T>) -> Tables<T> {
            let mut slot = pool.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(tables) = slot.upgrade() {
                return tables;
            }
            let tables = Tables::default();
            *slot = Arc::downgrade(&tables);
            tables
        }
        static COMMON: Pool<Dictionary> = Mutex::new(Weak::new());
        static SEGMENTS: Pool<WordSegDict> = Mutex::new(Weak::new());
        Self {
            hyphens: BTreeMap::new(),
            lists: BTreeMap::new(),
            common: tables(&COMMON),
            segments: tables(&SEGMENTS),
            names: Arc::default(),
        }
    }
}

impl Languages {
    /// No tables are expanded at initialization.
    pub fn new() -> Self {
        Self::default()
    }
    /// Whether these are the dictionaries of `base`, with others compiled
    /// since.
    pub(crate) fn extends(&self, base: &Self) -> bool {
        base.hyphens.iter().all(|(k, d)| self.hyphens.get(k).is_some_and(|own| Arc::ptr_eq(own, d)))
            && base.lists.iter().all(|(k, d)| self.lists.get(k).is_some_and(|own| Arc::ptr_eq(own, d)))
    }
    /// Canonical language of the bundled dictionary, if available.
    pub fn resolve(locale: &str) -> Option<String> {
        tag_of(locale)
    }
    /// Supply a language or override a bundled dictionary for this engine.
    pub fn register(&mut self, locale: &str, dictionary: Dictionary) {
        let key = tag_of(locale).unwrap_or_else(|| locale.to_ascii_lowercase().replace('_', "-"));
        self.hyphens.insert(key, Arc::new(dictionary));
    }
    /// Get or load the dictionary. Languages with no dictionary return None
    /// so the caller can decide whether to substitute one.
    pub fn dictionary(&mut self, locale: &str) -> Result<Option<Arc<Dictionary>>> {
        let raw = locale.to_ascii_lowercase().replace('_', "-");
        if let Some(d) = self.hyphens.get(&raw) {
            return Ok(Some(d.clone()));
        }
        let Some(tag) = tag_of(locale) else {
            return Ok(None);
        };
        if let Some(d) = self.hyphens.get(&tag) {
            return Ok(Some(d.clone()));
        }
        let d = compiled(&self.common, &tag, || Dictionary::from_pack(&tag))?;
        self.hyphens.insert(tag, d.clone());
        Ok(Some(d))
    }

    /// Compile one of the bundled `thai`, `lao`, `khmer` and `myanmar`
    /// word lists ahead of its first use. Repeated calls reuse the table.
    pub fn prepare_word_list(&mut self, script: &str) -> Result<()> {
        let name = ["thai", "lao", "khmer", "myanmar"]
            .into_iter()
            .find(|&name| name == script)
            .ok_or_else(|| Error::Unsupported(format!("word list {script}")))?;
        self.ensure_word_list(name)
    }

    fn ensure_word_list(&mut self, name: &'static str) -> Result<()> {
        if let std::collections::btree_map::Entry::Vacant(slot) = self.lists.entry(name) {
            let table = compiled(&self.segments, name, || {
                let (alphabet, prefix, data, longest) =
                    packed::list(name).ok_or_else(|| Error::Unsupported(name.to_owned()))?;
                let alphabet: Vec<_> = utf8(alphabet)?.encode_utf16().collect();
                Ok(WordSegDict::from_packed(&alphabet, prefix, &unpack(data)?, longest))
            })?;
            slot.insert(table);
        }
        Ok(())
    }

    /// Word boundaries within Thai, Lao, Khmer and Myanmar runs.
    pub fn word_breaks(&mut self, text: &str) -> Result<Vec<Offset>> {
        let input: Vec<_> = text.encode_utf16().collect();
        let mut work = WorkBuf::new();
        let mut breaks = vec![];
        let mut offsets = vec![];
        let mut i = 0;
        while i < input.len() {
            let Some(name) = list_for(input[i]) else {
                if matches!(input[i], 0xe5a | 0xe5b | 0x17d4 | 0x17d5 | 0x104a | 0x104b)
                    && input.get(i + 1).is_some_and(|&c| list_for(c).is_some())
                {
                    offsets.push(i + 1);
                }
                i += 1;
                continue;
            };
            let mut j = i + 1;
            while j < input.len()
                && (list_for(input[j]) == Some(name)
                    || matches!(input[j], 0x200c | 0x200d)
                        && input.get(j + 1).is_some_and(|&c| list_for(c) == Some(name)))
            {
                j += 1;
            }
            self.ensure_word_list(name)?;
            self.lists[name].segment(&input[i..j], &mut work, &mut breaks);
            offsets.extend(breaks.iter().map(|&k| i + k as usize));
            i = j;
        }
        Ok(positions(text, offsets.into_iter()))
    }
}

fn list_for(code: u16) -> Option<&'static str> {
    match code {
        0xe01..=0xe3e | 0xe40..=0xe4e => Some("thai"),
        0xe81..=0xecf | 0xedc..=0xedf => Some("lao"),
        0x1000..=0x103f | 0x1050..=0x108f | 0x109a..=0x109f | 0xa9e0..=0xa9ef | 0xa9fa..=0xa9ff | 0xaa60..=0xaa7f => {
            Some("myanmar")
        }
        0x1780..=0x17d3 | 0x17d7 | 0x17dc | 0x17dd => Some("khmer"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_dictionary_loads() {
        for tag in packed::TAGS.iter().copied().chain(["mk", "kk", "ky", "tt", "ba", "tg"]) {
            let dict = Dictionary::from_pack(tag).unwrap_or_else(|e| panic!("{tag}: {e}"));
            assert!(dict.patterns.node_count() > 1);
        }
    }

    #[test]
    fn overrides_boundaries_and_original_units() {
        let mut letters = Languages::new();
        let d = letters.dictionary("ca-ES").unwrap().unwrap();
        assert_eq!(d.points("vosaltres"), [Offset { utf8: 3, utf16: 3 }, Offset { utf8: 5, utf16: 5 }]);
        let mut dict = Dictionary::new("", 2, 3).unwrap();
        dict.exception("né‧on").unwrap();
        assert_eq!(dict.points("NÉON"), [Offset { utf8: 3, utf16: 2 }]);
        assert!(letters.dictionary("ar").unwrap().is_none());
        assert_eq!(Languages::resolve("en_Latn_GB").as_deref(), Some("en-gb"));
        assert!(Languages::resolve("kk-Latn").is_none());
        assert!(Languages::resolve("pa-Arab").is_none());
    }
}
