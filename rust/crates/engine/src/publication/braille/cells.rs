//! Reviewed tables from Postext 1.149.1. The migration/braille-host.mjs
//! --tables probe can compare the current JS constants with this data.
use super::Code;
use serde_json::Value;
use std::sync::LazyLock;

/// A single blank cell.
pub const BLANK: char = '\u{2800}';
static DATA: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../data/braille.json")).expect("checked braille tables"));
/// Convert a list of dots to a Unicode braille cell. The empty string
/// represents a space. Dots 1 through 8 are supported.
pub fn cell(dots: &str) -> Option<char> {
    let mut bits = 0_u8;
    for n in dots.bytes() {
        if !(b'1'..=b'8').contains(&n) {
            return None;
        }
        bits |= 1 << (n - b'1');
    }
    char::from_u32(0x2800 + u32::from(bits))
}
/// Convert Unicode braille cells to North American Braille ASCII.
/// Dots 7 and 8 are ignored in this six-dot interchange encoding.
pub fn ascii(text: &str) -> String {
    let map = DATA["ascii"].as_str().unwrap().as_bytes();
    text.chars()
        .filter_map(|c| match c {
            ' ' => Some(' '),
            '\u{2800}'..='\u{28ff}' => Some(map[c as usize & 63] as char),
            _ => None,
        })
        .collect()
}
/// Convert Braille ASCII to Unicode cells, accepting lowercase letters.
pub fn unicode(text: &str) -> String {
    static INVERSE: LazyLock<[char; 128]> = LazyLock::new(|| {
        let mut map = ['\0'; 128];
        for (i, b) in DATA["ascii"].as_str().unwrap().bytes().enumerate() {
            map[b as usize] = char::from_u32(0x2800 + i as u32).unwrap()
        }
        map
    });
    text.bytes().filter_map(|b| INVERSE.get(b.to_ascii_uppercase() as usize).copied().filter(|&c| c != '\0')).collect()
}
pub(super) fn sign(key: &str) -> Option<&'static str> {
    DATA["wordsigns"].get(key)?.as_str()
}

#[derive(Clone, Copy)]
pub(super) struct Table {
    pub code: Code,
    pub data: &'static Value,
    letters: &'static Value,
    signs: &'static Value,
    digits: &'static Value,
}
fn get(table: &'static Value, ch: char) -> Option<&'static str> {
    table.get(&*ch.encode_utf8(&mut [0; 4]))?.as_str()
}
impl Code {
    pub(super) fn table(self) -> Table {
        let data = &DATA[self.key()];
        Table { code: self, data, letters: &data["letters"], signs: &data["punctuation"], digits: &data["digits"] }
    }
}
impl Table {
    pub fn value(self, key: &str) -> &'static str {
        self.data[key].as_str().unwrap_or_default()
    }
    pub fn nested(self, key: &str, sub: &str) -> &'static str {
        self.data[key][sub].as_str().unwrap_or_default()
    }
    pub fn letter(self, ch: char) -> Option<&'static str> {
        get(self.letters, ch)
    }
    pub fn digit(self, ch: char) -> &'static str {
        get(self.digits, ch).unwrap_or("")
    }
    pub fn punctuation(self, ch: char) -> Option<&'static str> {
        get(self.signs, ch)
    }
    pub fn accent(self, ch: char) -> Option<&'static str> {
        get(&self.data["accents"], ch)
    }
    pub fn number_punctuation(self, ch: char) -> Option<&'static str> {
        get(&self.data["numberPunctuation"], ch)
    }
    pub fn number(self, n: usize) -> String {
        let mut s = self.value("numberSign").to_owned();
        for d in n.to_string().chars() {
            s.push_str(self.digit(d))
        }
        s
    }
}
