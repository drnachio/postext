//! Order of the entries of a Japanese index by their readings (JIS X 4061):
//! symbols, digits, Latin letters, kana, ideographs. Kana weigh by their
//! base letter first, then by their voicing, their kind and their script.
use std::cmp::Ordering;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

const LETTERS: &str =
    "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわゐゑをん";
/// The vowel each of them ends in, which a long mark repeats.
const VOWELS: &str = "あいうえおあいうえおあいうえおあいうえおあいうえおあいうえおあいうえおあうおあいうえおあいえおん";
const SMALL: &str = "ぁぃぅぇぉっゃゅょゎゕゖㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ";
const LARGE: &str = "あいうえおつやゆよわかけくしすとぬはひふへほむらりるれろ";
/// The first letter of each row of the table, and its place.
const ROWS: [(char, usize); 10] = [
    ('あ', 0),
    ('か', 5),
    ('さ', 10),
    ('た', 15),
    ('な', 20),
    ('は', 25),
    ('ま', 30),
    ('や', 35),
    ('ら', 38),
    ('わ', 43),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    Symbol,
    Digit,
    Latin,
    Kana,
    Ideograph,
    /// 〓, for a character no font has.
    Missing,
}

/// One character, or a run of digits.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Element {
    group: Group,
    weight: f64,
    voicing: u8,
    kind: u8,
    script: bool,
}

fn place(list: &str, c: char) -> Option<usize> {
    list.chars().position(|x| x == c)
}

impl Element {
    fn new(group: Group, weight: f64) -> Self {
        Self { group, weight, voicing: 0, kind: 0, script: false }
    }

    fn kana(c: char) -> Option<Self> {
        let mut parts = std::iter::once(c).nfd();
        let mut letter = parts.next()?;
        let voicing = match parts.next() {
            Some('\u{3099}') => 1,
            Some('\u{309a}') => 2,
            _ => 0,
        };
        let script = matches!(letter, '\u{30a1}'..='\u{30f6}' | '\u{31f0}'..='\u{31ff}');
        if matches!(letter, '\u{30a1}'..='\u{30f6}') {
            letter = char::from_u32(letter as u32 - 0x60)?;
        }
        let large = place(SMALL, letter).and_then(|n| LARGE.chars().nth(n));
        let weight = place(LETTERS, large.unwrap_or(letter))? as f64;
        Some(Self { group: Group::Kana, weight, voicing, kind: if large.is_some() { 1 } else { 3 }, script })
    }

    /// What a long mark or a mark of repetition stands for after a kana.
    fn again(self, c: char) -> Option<Self> {
        let repeat = |voicing, script| Some(Self { voicing, kind: 2, script, ..self });
        match c {
            'ー' => {
                let vowel = VOWELS.chars().nth(self.weight as usize)?;
                Some(Self { weight: place(LETTERS, vowel)? as f64, voicing: 0, kind: 0, ..self })
            }
            'ゝ' | '〱' => repeat(0, false),
            'ゞ' | '〲' => repeat(1, false),
            'ヽ' => repeat(0, true),
            'ヾ' => repeat(1, true),
            _ => None,
        }
    }

    fn other(c: char) -> Self {
        let code = f64::from(c as u32);
        match c.script() {
            _ if c == '〓' => Self::new(Group::Missing, 0.),
            Script::Hiragana | Script::Katakana => Self::new(Group::Symbol, code),
            Script::Han => Self::new(Group::Ideograph, code),
            _ if c.general_category_group() == GeneralCategoryGroup::Letter && c != 'ー' => {
                let lower: String = c.to_lowercase().collect();
                let plain: String =
                    lower.nfd().filter(|c| c.general_category_group() != GeneralCategoryGroup::Mark).collect();
                Self {
                    voicing: u8::from(plain != lower),
                    script: !lower.chars().eq([c]),
                    ..Self::new(Group::Latin, plain.chars().next().map_or(code, |c| f64::from(c as u32)))
                }
            }
            _ => Self::new(Group::Symbol, code),
        }
    }
}

/// The letter that a long mark or a mark of repetition stands for.
pub(super) fn again(before: char, c: char) -> Option<char> {
    if !matches!(c, 'ー' | 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ') {
        return None;
    }
    let element = Element::kana(before)?.again(c)?;
    LETTERS.chars().nth(element.weight as usize)
}

/// The reading of an entry, taken apart to be compared.
#[derive(Clone, Debug)]
pub(crate) struct Reading {
    elements: Vec<Element>,
    text: String,
}

impl Reading {
    pub fn new(text: &str) -> Self {
        let mut elements = vec![];
        let mut last: Option<Element> = None;
        let mut chars = text.nfkc().peekable();
        while let Some(c) = chars.next() {
            if let Some(first) = c.to_digit(10) {
                let mut value = f64::from(first);
                while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                    value = value * 10. + f64::from(d);
                    chars.next();
                }
                elements.push(Element::new(Group::Digit, value));
                last = None;
                continue;
            }
            last = Element::kana(c).or_else(|| last?.again(c));
            elements.push(last.unwrap_or_else(|| Element::other(c)));
        }
        Self { elements, text: text.into() }
    }

    /// The group it files in, with the place of its first kana.
    pub fn lead(&self) -> (Group, usize) {
        let first = self.elements.iter().find(|e| !(e.group == Group::Symbol && e.weight == 32.));
        first.map_or((Group::Symbol, 0), |e| (e.group, if e.group == Group::Kana { e.weight as usize } else { 0 }))
    }
}

impl PartialEq for Reading {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Reading {}
impl PartialOrd for Reading {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Reading {
    fn cmp(&self, other: &Self) -> Ordering {
        let (a, b) = (self.elements.iter(), other.elements.iter());
        let by = |f: fn(&Element) -> u8| a.clone().map(f).cmp(b.clone().map(f));
        a.clone()
            .map(|e| e.group)
            .zip(a.clone().map(|e| e.weight))
            .partial_cmp(b.clone().map(|e| e.group).zip(b.clone().map(|e| e.weight)))
            .unwrap_or(Ordering::Equal)
            .then_with(|| by(|e| e.voicing))
            .then_with(|| by(|e| e.kind))
            .then_with(|| by(|e| e.script.into()))
            .then_with(|| self.text.encode_utf16().cmp(other.text.encode_utf16()))
    }
}

/// The row of the table of a kana, and the head of its group.
pub(crate) fn row(place: usize) -> (usize, String) {
    let at = ROWS.partition_point(|(_, start)| *start <= place).saturating_sub(1);
    (at, format!("{}行", ROWS[at].0))
}

/// The letter at a place of the table.
pub(crate) fn letter(place: usize) -> String {
    LETTERS.chars().nth(place).into_iter().collect()
}

/// Whether a text is written in kana alone, as a reading is.
pub(crate) fn is_kana(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|c| {
            matches!(c.script(), Script::Hiragana | Script::Katakana)
                || matches!(c, 'ー' | '・' | '゠')
                || c.is_whitespace()
        })
}

pub(crate) fn has_ideographs(text: &str) -> bool {
    text.chars().any(|c| c.script() == Script::Han)
}
