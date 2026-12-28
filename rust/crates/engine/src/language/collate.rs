//! Alphabetical order of the entries of an index or a glossary, as each
//! language has it. The data come from CLDR (see migration/collation.mjs).
//! Two keys are weighed letter by letter first, then by their accents and
//! last by case. Runs of digits count as numbers.
pub(crate) mod arabic;
pub(crate) mod japanese;
use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory as Category, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

/// Order of the ideographs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Han {
    Pinyin,
    Strokes,
    /// As Japanese lists them: those of JIS X 0208 first.
    Kanji,
}

const IDEOGRAPHS: std::ops::Range<u32> = 0x3400..0xa000;

/// Rank of an ideograph in CLDR 48. Zero has no reading or stroke count.
pub(crate) fn rank(order: Han, c: char) -> u16 {
    const TABLE: &[u8; 2 * 2 * (0xa000 - 0x3400)] = include_bytes!("../../data/han.bin");
    if !IDEOGRAPHS.contains(&(c as u32)) {
        return 0;
    }
    if order == Han::Kanji {
        return kanji().get(&(c as u16)).copied().unwrap_or(0);
    }
    let offset = c as usize - 0x3400 + usize::from(order == Han::Strokes) * IDEOGRAPHS.len();
    u16::from_le_bytes([TABLE[2 * offset], TABLE[2 * offset + 1]])
}

/// The place of each kanji in CLDR 48, from one (see migration/kanji.mjs).
fn kanji() -> &'static HashMap<u16, u16> {
    static PLACES: OnceLock<HashMap<u16, u16>> = OnceLock::new();
    PLACES.get_or_init(|| {
        let list = include_bytes!("../../data/kanji.bin").as_chunks::<2>().0;
        list.iter().map(|c| u16::from_le_bytes(*c)).zip(1..).collect()
    })
}

#[derive(Clone, Copy, Default)]
struct Weight {
    letter: u64,
    accent: u16,
    case: u16,
}

struct Ideographs {
    /// What opens each group: a letter or a count, and the weight before it.
    groups: Vec<(&'static str, u32)>,
    unranked: &'static str,
    ranked: &'static str,
    own: HashMap<char, u32>,
}

impl Ideographs {
    fn read(text: &'static str) -> Self {
        let mut out = Self { groups: vec![], unranked: "", ranked: "", own: HashMap::new() };
        for line in text.lines() {
            let Some((head, rest)) = line.split_once('\t') else { continue };
            match (head, rest.split_once('\t')) {
                ("-", _) => out.unranked = rest,
                ("+", _) => out.ranked = rest,
                (_, Some((before, tail))) => {
                    out.groups.push((head, number(before) << 12 | number(tail)));
                }
                _ => out.own.extend(rest.chars().zip(1..).map(|(c, n)| (c, number(head) << 12 | n))),
            }
        }
        out
    }

    fn weight(&self, order: Han, c: char) -> Option<u32> {
        if let Some(&w) = self.own.get(&c) {
            return Some(w);
        }
        let rank = rank(order, c);
        let known = if c < '\u{4e00}' { self.ranked.contains(c) } else { !self.unranked.contains(c) };
        (rank > 0 && known).then_some(u32::from(rank) << 12)
    }
}

fn number(s: &str) -> u32 {
    s.parse().unwrap_or(0)
}

struct Root {
    letters: HashMap<char, Weight>,
    /// Those of ASCII again, which most words have alone.
    ascii: [Option<Weight>; 128],
    marks: HashMap<char, Weight>,
    pairs: HashMap<char, &'static str>,
    /// First class of each script, in order, after those of the digits.
    scripts: Vec<(u32, Script)>,
    digits: u32,
    pinyin: Ideographs,
    strokes: Ideographs,
    languages: HashMap<&'static str, &'static str>,
}

const COMMON: u16 = 1;
/// A letter that differs from the first of its class in more than case.
const VARIANT: u16 = 0x4000;

fn root() -> &'static Root {
    static ROOT: OnceLock<Root> = OnceLock::new();
    ROOT.get_or_init(|| {
        // The sign itself is one of the lines, so the letters end at the marks.
        let data = include_str!("../../data/collation.txt");
        let (letters, sections) = data.split_at(data.find("\n@marks").unwrap_or(data.len()));
        let mut out = Root {
            letters: HashMap::new(),
            ascii: [None; 128],
            marks: HashMap::new(),
            pairs: HashMap::new(),
            scripts: vec![],
            digits: 0,
            pinyin: Ideographs::read(""),
            strokes: Ideographs::read(""),
            languages: HashMap::new(),
        };
        for (at, line) in (1..).zip(letters.split('\n')) {
            if line == "0" {
                out.digits = at;
                continue;
            }
            for (accent, group) in (0..).zip(line.split('\t')) {
                for (case, c) in (0..).zip(group.chars()) {
                    let accent = if accent == 0 { COMMON } else { VARIANT + accent };
                    let weight = Weight { letter: u64::from(at) << 16, accent, case };
                    out.letters.insert(c, weight);
                    if let Some(place) = out.ascii.get_mut(c as usize) {
                        *place = Some(weight);
                    }
                }
            }
            if out.digits > 0
                && let Some(script) = line.chars().next().map(|c| c.script())
                && !matches!(script, Script::Common | Script::Inherited)
                && out.scripts.last().is_none_or(|(_, last)| *last != script)
            {
                let kana = |s| matches!(s, Script::Hiragana | Script::Katakana);
                if !out.scripts.last().is_some_and(|(_, last)| kana(*last) && kana(script)) {
                    out.scripts.push((at, if kana(script) { Script::Hiragana } else { script }));
                }
            }
        }
        for section in sections.split("\n@").skip(1) {
            let (head, text) = section.split_once('\n').unwrap_or((section, ""));
            match head {
                "marks" => {
                    for (accent, group) in (COMMON + 1..).zip(text.split('\t')) {
                        for (case, c) in (0..).zip(group.chars()) {
                            out.marks.insert(c, Weight { letter: 0, accent, case });
                        }
                    }
                }
                "pairs" => {
                    let rows = text.lines().filter_map(|l| l.split_once('\t'));
                    out.pairs = rows.filter_map(|(c, two)| Some((c.chars().next()?, two))).collect();
                }
                "pinyin" => out.pinyin = Ideographs::read(text),
                "strokes" => out.strokes = Ideographs::read(text),
                _ => out.languages.extend(head.split(' ').map(|tag| (tag, text))),
            }
        }
        out
    })
}

/// The order of one language.
pub(crate) struct Collator {
    han: Option<Han>,
    /// Scripts that come before the others.
    first: Vec<Script>,
    /// Its letters of its own, of up to three characters.
    own: HashMap<&'static str, Weight>,
    /// The characters of the longest of them.
    longest: usize,
    /// Whether any of them is a letter of ASCII.
    ascii: bool,
    marks: HashMap<char, u16>,
    capitals: bool,
    /// Punctuation does not count.
    shifted: bool,
    /// An alif with a madda files as two of them.
    madda: bool,
}

/// What a text files by. Equal letters can still differ in the rest.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Key {
    pub letters: Vec<u64>,
    accents: Vec<u16>,
    cases: Vec<u16>,
}

impl Collator {
    pub fn new(tag: &str, han: Option<Han>) -> Self {
        let root = root();
        let tag = super::tag::normalized(tag);
        let parts = super::tag::parts(&tag);
        let han = han.or((parts.language == "ja").then_some(Han::Kanji));
        let mut out = Self {
            han,
            first: vec![],
            own: HashMap::new(),
            longest: 0,
            ascii: false,
            marks: HashMap::new(),
            capitals: false,
            shifted: false,
            madda: parts.language == "ar",
        };
        let named = |script: &str| {
            root.languages.iter().find(|(key, _)| key.eq_ignore_ascii_case(&format!("{}-{script}", parts.language)))
        };
        let rules = (!parts.script.is_empty()).then(|| named(parts.script)).flatten().map(|(_, text)| *text);
        let rules = rules.or_else(|| root.languages.get(parts.language).copied()).unwrap_or("");
        for line in rules.lines() {
            match line.split_once('\t') {
                None if line == "capitals" => out.capitals = true,
                None if line == "shifted" => out.shifted = true,
                Some(("scripts", names)) => out.first = names.split(' ').filter_map(Script::from_full_name).collect(),
                Some(("marks", marks)) => {
                    // They take the places of the same accents in the root.
                    let mut places: Vec<_> = marks.chars().map(|c| root.marks[&c].accent).collect();
                    places.sort_unstable();
                    out.marks = marks.chars().zip(places).collect();
                }
                _ => out.letters(root, line),
            }
        }
        out
    }

    /// The same order without the punctuation and the spaces.
    pub fn without_punctuation(mut self) -> Self {
        self.shifted = true;
        self
    }

    /// `n<ñ=Ñ` puts one letter after another, and a tab parts two that
    /// differ in accent.
    fn letters(&mut self, root: &Root, line: &'static str) {
        let at = line.find(['<', '=', '\t']).unwrap_or(line.len());
        let Some(anchor) = line.chars().next().and_then(|c| root.letters.get(&c)).filter(|_| at > 0) else { return };
        let mut weight = Weight { case: 0x20, ..*anchor };
        let mut rest = &line[at..];
        while let Some(sign) = rest.chars().next() {
            let text = &rest[1..];
            let end = text.find(['<', '=', '\t']).unwrap_or(text.len());
            match sign {
                '<' => weight = Weight { letter: weight.letter + 1, accent: COMMON, case: 0 },
                '=' => weight.case += 1,
                _ => {
                    weight.accent = if weight.accent == COMMON { VARIANT + 0x100 } else { weight.accent + 1 };
                    weight.case = 0;
                }
            }
            self.longest = self.longest.max(text[..end].chars().count());
            self.ascii |= text[..end].is_ascii();
            self.own.insert(&text[..end], weight);
            rest = &text[end..];
        }
    }

    fn placed(&self, script: Script, letter: u64) -> u64 {
        let group = self.first.iter().position(|s| *s == script).unwrap_or(self.first.len()) as u64 + 1;
        group << 48 | letter
    }

    fn push(&self, key: &mut Key, c: Option<char>, w: Weight) {
        if w.letter > 0 {
            let root = root();
            let class = (w.letter >> 16) as u32;
            let at = root.scripts.partition_point(|&(start, _)| start <= class);
            if at > 0 {
                key.letters.push(self.placed(root.scripts[at - 1].1, w.letter));
            } else if self.shifted && c.is_none_or(ignored) {
                return;
            } else {
                key.letters.push(w.letter);
            }
        }
        // A variant weighs as its letter with one more accent.
        key.accents.push(w.accent.min(COMMON).max(if w.letter == 0 { w.accent } else { 0 }));
        key.cases.push(0);
        if w.accent >= VARIANT {
            key.accents.push(w.accent);
            key.cases.push(0);
        }
        let small = self.capitals && c.is_some_and(|c| !c.is_uppercase());
        let last = key.cases.len() - 1;
        key.cases[last] = w.case + if small { 0x100 } else { 0 };
    }

    fn known(&self, root: &Root, c: char) -> Option<Weight> {
        let mut buffer = [0; 4];
        let own = if self.own.is_empty() || c.is_ascii() && !self.ascii {
            None
        } else {
            self.own.get(&*c.encode_utf8(&mut buffer)).copied()
        };
        own.or_else(|| match root.ascii.get(c as usize) {
            Some(weight) => *weight,
            None => root.letters.get(&c).copied(),
        })
    }

    fn ideograph(&self, root: &Root, c: char) -> u64 {
        let ranked = self.han.and_then(|order| match order {
            Han::Pinyin => root.pinyin.weight(order, c),
            Han::Strokes => root.strokes.weight(order, c),
            Han::Kanji => Some(u32::from(rank(order, c))).filter(|n| *n > 0),
        });
        let code = u64::from(c as u32) + if ('\u{4e00}'..'\u{a000}').contains(&c) { 0 } else { 0x100000 };
        self.placed(Script::Han, 1 << 40 | ranked.map_or(1 << 36 | code, u64::from))
    }

    /// The place of the two city names that are not read by the first sound
    /// of their characters: Chongqing and Shenyang.
    fn name(&self, root: &Root, chars: &[char]) -> Option<u64> {
        match chars {
            ['重', '庆', ..] => Some(self.ideograph(root, '虫') + 1),
            ['沈', '阳', ..] => Some(self.ideograph(root, '沈') - 1),
            _ => None,
        }
    }

    fn add(&self, key: &mut Key, chars: &[char], compatible: u16) {
        let root = root();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            // A letter of two or three characters.
            if self.longest > 1 {
                let found = (2..=self.longest.min(3).min(chars.len() - i)).rev().find_map(|n| {
                    let text: String = chars[i..i + n].iter().collect();
                    Some((n, *self.own.get(text.as_str())?))
                });
                if let Some((n, weight)) = found {
                    self.push(key, Some(c), weight);
                    i += n;
                    continue;
                }
            }
            if let Some(first) = digit(c) {
                let mut run = vec![first];
                while let Some(d) = chars.get(i + run.len()).copied().and_then(digit) {
                    run.push(d);
                }
                i += run.len();
                let zeros = run.iter().take_while(|d| **d == 0).count().min(run.len() - 1);
                key.letters.push(u64::from(root.digits) << 16 | (run.len() - zeros).min(0xffff) as u64);
                key.letters.extend(run[zeros..].iter().map(|d| d + 1));
                key.accents.push(COMMON);
                key.cases.push(compatible);
                continue;
            }
            if self.han == Some(Han::Pinyin)
                && let Some(weight) = self.name(root, &chars[i..])
            {
                key.letters.push(weight);
                key.accents.push(COMMON);
                key.cases.push(compatible);
                i += 2;
                continue;
            }
            i += 1;
            if self.madda && c == 'آ' {
                self.add(key, &['ا', 'ا'], compatible);
                continue;
            }
            // The stretch of an Arabic or N'Ko joint does not count.
            if matches!(c, '\u{640}' | '\u{7fa}') {
                continue;
            }
            let again = if self.han == Some(Han::Kanji) { i.checked_sub(2).map(|n| chars[n]) } else { None };
            if let Some(kana) = again.and_then(|before| japanese::again(before, c)) {
                self.add(key, &[kana], compatible);
                continue;
            }
            // Thai and Lao write some vowels before the consonant they follow.
            if matches!(c, '\u{e40}'..='\u{e44}' | '\u{ec0}'..='\u{ec4}')
                && let Some(&next) = chars.get(i).filter(|n| matches!(n, '\u{e01}'..='\u{e2e}' | '\u{e81}'..='\u{eae}'))
            {
                self.add(key, &[next], compatible);
                self.add(key, &[c, '\u{200b}'], compatible);
                i += 1;
                continue;
            }
            if let Some(weight) = self.known(root, c) {
                self.push(key, Some(c), Weight { case: weight.case + compatible, ..weight });
            } else if let Some(two) = root.pairs.get(&c) {
                let two: Vec<_> = two.chars().collect();
                self.add(key, &two, compatible);
                key.accents.push(VARIANT);
                key.cases.push(u16::from(c.is_uppercase()));
            } else if let Some(mark) = root.marks.get(&c) {
                let accent = self.marks.get(&c).copied().unwrap_or(mark.accent);
                self.push(key, None, Weight { accent, ..*mark });
            } else if c.script() == Script::Hangul && matches!(c, '\u{ac00}'..='\u{d7a3}') {
                key.letters.push(self.placed(Script::Hangul, 1 << 40 | u64::from(c as u32)));
                key.accents.push(COMMON);
                key.cases.push(compatible);
            } else {
                self.decomposed(key, c, compatible);
            }
        }
    }

    fn decomposed(&self, key: &mut Key, c: char, compatible: u16) {
        let root = root();
        let parts: Vec<_> = std::iter::once(c).nfd().collect();
        if parts.len() > 1 {
            // Its longest start with a place of its own, then the accents.
            for (i, &mark) in parts.iter().enumerate().skip(1).rev() {
                let Some(letter) = unicode_normalization::char::compose(parts[0], mark) else { continue };
                if self.known(root, letter).is_some() {
                    let mut rest = vec![letter];
                    rest.extend(parts.iter().enumerate().skip(1).filter(|(n, _)| *n != i).map(|(_, c)| *c));
                    return self.add(key, &rest, compatible);
                }
            }
            return self.add(key, &parts, compatible);
        }
        if c.script() == Script::Han && (IDEOGRAPHS.contains(&(c as u32)) || c >= '\u{20000}' || c <= '\u{303b}') {
            key.letters.push(self.ideograph(root, c));
            key.accents.push(COMMON);
            key.cases.push(compatible);
            return;
        }
        let same: Vec<_> = std::iter::once(c).nfkd().collect();
        if same != [c] {
            return self.add(key, &same, compatible + 0x40);
        }
        if !matches!(
            c.general_category(),
            Category::Control | Category::Format | Category::NonspacingMark | Category::EnclosingMark
        ) {
            key.letters.push(self.placed(Script::Unknown, 1 << 41 | u64::from(c as u32)));
            key.accents.push(COMMON);
            key.cases.push(compatible);
        }
    }

    pub fn key(&self, text: &str) -> Key {
        let chars: Vec<_> = text.nfc().collect();
        let mut key = Key {
            letters: Vec::with_capacity(chars.len()),
            accents: Vec::with_capacity(chars.len()),
            cases: Vec::with_capacity(chars.len()),
        };
        self.add(&mut key, &chars, 0);
        key
    }

    /// Whether two texts have the same letters.
    pub fn same(&self, a: &str, b: &str) -> bool {
        self.key(a).letters == self.key(b).letters
    }
}

/// What a language that skips the punctuation skips. A sign such as + counts.
fn ignored(c: char) -> bool {
    use unicode_properties::GeneralCategoryGroup as Group;
    matches!(c.general_category_group(), Group::Punctuation | Group::Separator)
        || c.is_whitespace()
        || c.general_category() == Category::ModifierLetter
}

fn digit(c: char) -> Option<u64> {
    if c.is_ascii_digit() {
        return Some(c as u64 - '0' as u64);
    }
    if c.is_ascii() || c.general_category() != Category::DecimalNumber {
        return None;
    }
    if let math @ 0x1d7ce..=0x1d7ff = c as u32 {
        return Some(u64::from((math - 0x1d7ce) % 10));
    }
    let before =
        |n: &u32| char::from_u32(c as u32 - n).is_some_and(|c| c.general_category() == Category::DecimalNumber);
    Some((1..10).take_while(before).count() as u64)
}

/// The initial of the reading or the number of strokes an ideograph files
/// under.
pub(crate) fn ideograph_group(order: Han, c: char) -> Option<&'static str> {
    let data = if order == Han::Pinyin { &root().pinyin } else { &root().strokes };
    let weight = data.weight(order, c).unwrap_or(u32::MAX);
    let at = data.groups.partition_point(|&(_, before)| before < weight);
    data.groups.get(at.checked_sub(1)?).map(|(label, _)| *label)
}

#[cfg(test)]
mod tests;
