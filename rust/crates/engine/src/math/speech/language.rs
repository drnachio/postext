//! One language: its words, its letters and the little grammar of its own.
use super::data::{self, Base};
use super::meaning::Meanings;
use super::numbers::Numbers;
use super::rules::Rules;
use crate::quality::SPOKEN;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

pub(super) struct Language {
    pub name: &'static str,
    /// ClearSpeak, which only English has.
    pub clear: bool,
    settings: HashMap<&'static str, &'static str>,
    pub numbers: Numbers,
    words: HashMap<&'static str, Cow<'static, str>>,
    /// Words of a unit for one and for several.
    units: HashMap<&'static str, [Option<&'static str>; 2]>,
    pub meanings: Meanings,
    pub rules: Rules,
}

impl Language {
    /// ClearSpeak has a place of its own after all the languages.
    pub fn get(name: &str, clear: bool) -> Option<&'static Self> {
        static ALL: [OnceLock<Option<Language>>; 14] = [const { OnceLock::new() }; 14];
        let at = SPOKEN.iter().position(|l| *l == name)?;
        let clear = clear && at == 0;
        ALL[if clear { 13 } else { at }].get_or_init(|| Self::read(SPOKEN[at], clear)).as_ref()
    }
    fn read(name: &'static str, clear: bool) -> Option<Self> {
        let base = Base::get()?;
        let [settings, numbers, alphabets, said, more, units, functions, rules] =
            data::language(if clear { "clear" } else { name })?;
        let mut words: HashMap<&'static str, Cow<'static, str>> = HashMap::new();
        let mut lists = alphabets.split('\n').map(|l| l.split('\x1f'));
        let letters: Vec<Vec<&'static str>> = lists.by_ref().take(5).map(Iterator::collect).collect();
        let mut spelled: HashMap<char, String> = HashMap::new();
        for ((kind, _, signs), mut around) in base.alphabets.iter().zip(lists) {
            let (before, after) = (around.next()?, around.next()?);
            let at = ["latinCap", "latinSmall", "greekCap", "greekSmall"].iter().position(|k| k == kind).unwrap_or(4);
            spelled.extend(signs.iter().zip(letters.get(at)?).map(|(c, l)| (*c, format!("{before}{l}{after}"))))
        }
        for (sign, said) in base.symbols.iter().zip(said.split('\n')) {
            let said = match said {
                "\x01" => continue,
                "\x02" => Cow::Owned(spelled.get(&sign.chars().next()?)?.clone()),
                said => said.into(),
            };
            words.insert(sign, said);
        }
        for line in more.lines() {
            let (sign, said) = line.split_once('\t')?;
            words.insert(sign, said.into());
        }
        let unit = |line: &'static str| {
            let mut fields = line.split('\t');
            let name = fields.next()?;
            let one = Some(fields.next()?).filter(|w| *w != "\x01");
            let many = match fields.next()? {
                "\x01" => None,
                "\x02" => one,
                many => Some(many),
            };
            Some((name, [one, many]))
        };
        Some(Self {
            name,
            clear,
            settings: settings.lines().map(|l| l.split_once('\t')).collect::<Option<_>>()?,
            numbers: Numbers::new(name, numbers)?,
            words,
            units: units.lines().map(unit).collect::<Option<_>>()?,
            meanings: Meanings::new(&base.signs, functions)?,
            rules: Rules::new(rules)?,
        })
    }
    pub fn setting(&self, name: &str) -> &'static str {
        self.settings.get(name).copied().unwrap_or("")
    }
    /// Words of the MathSpeak functions.
    pub fn said(&self, name: &str) -> &'static str {
        self.setting(&format!("MS.{name}"))
    }
    pub fn root(&self, index: &str) -> Option<&'static str> {
        self.settings.get(&*format!("MSroots.{index}")).copied().filter(|r| !r.is_empty())
    }
    pub fn roots(&self) -> usize {
        self.settings.keys().filter(|k| k.starts_with("MSroots.")).count()
    }
    pub fn font<'a>(&self, font: &'a str) -> &'a str
    where
        'static: 'a,
    {
        self.settings.get(&*format!("font.{font}")).copied().unwrap_or(font)
    }
    pub fn enclosure<'a>(&self, mark: &'a str) -> &'a str {
        self.settings.get(&*format!("enclose.{mark}")).copied().unwrap_or(mark)
    }
    pub fn word(&self, sign: &str) -> Option<&str> {
        self.words.get(sign).map(|w| &**w)
    }
    pub fn unit(&self, name: &str, many: bool) -> Option<&'static str> {
        self.units.get(name).and_then(|w| w[usize::from(many)]).filter(|w| !w.is_empty())
    }
    /// Without the name of a font or of capitals that was said before.
    pub fn without(&self, text: &str, font: &str) -> String {
        if font.is_empty() || text.is_empty() {
            return text.into();
        }
        let font = self.font(font);
        let start = |font: &str| text.strip_prefix(font).and_then(|t| t.strip_prefix(' '));
        let end = |font: &str| text.strip_suffix(font).and_then(|t| t.strip_suffix(' '));
        let found = match self.name {
            "es" | "ca" => start(font),
            "af" | "sv" => start(font).or_else(|| end(font)),
            "da" if font == self.setting("cap") => start(font),
            "da" => end(font),
            "de" => {
                // The ends of its adjectives come and go.
                let words: Vec<_> =
                    font.split(' ').map(|w| w.strip_suffix('s').map_or((w, false), |w| (w, true))).collect();
                let forms = 1 << words.len();
                let form = |form: usize| {
                    let one = |(at, (word, ends)): (usize, &(&str, bool))| {
                        format!("{word}{}", if *ends && form >> at & 1 == 1 { "s" } else { "" })
                    };
                    words.iter().enumerate().map(one).collect::<Vec<_>>().join(" ")
                };
                let forms: Vec<_> = (0..forms.min(64)).map(form).collect();
                forms.iter().find_map(|f| start(f)).or_else(|| forms.iter().find_map(|f| end(f)))
            }
            "fr" | "it" => end(&format!("en {font}")).or_else(|| end(font)),
            _ => {
                let mut rest = Some(text);
                for word in font.split([' ', '-']) {
                    rest = rest.and_then(|r| r.strip_prefix(word)?.strip_prefix([' ', '-']))
                }
                rest
            }
        };
        found.unwrap_or(text).into()
    }
    pub fn plural(&self, unit: &str) -> String {
        let ends = |list: &[(&str, &str)], usual: &str| {
            let found = list.iter().find_map(|(end, to)| unit.strip_suffix(end).map(|head| format!("{head}{to}")));
            found.unwrap_or_else(|| format!("{unit}{usual}"))
        };
        match self.name {
            "en" | "af" | "fr" => ends(&[("s", "s")], "s"),
            "ca" => ends(CATALAN, "s"),
            "es" => ends(SPANISH, "es"),
            _ => unit.into(),
        }
    }
    /// Whether a letter belongs to words of this language.
    fn letter(&self, c: char) -> bool {
        c.is_ascii_alphabetic() || self.setting("text").contains(c) && c != '-'
    }
    pub fn letters(&self, text: &str) -> usize {
        text.find(|c| !self.letter(c)).unwrap_or(text.len())
    }
    /// The number a text begins with, as it is said here, and its length.
    pub fn number(&self, text: &str) -> Option<(String, usize)> {
        let here = numeral(text, self.setting("group"), self.setting("decimal"));
        let english = numeral(text, ",", ".");
        match (here, english) {
            (Some(here), _) if here == text.len() || english != Some(text.len()) => Some((text[..here].into(), here)),
            (_, Some(all)) if all == text.len() => {
                let marks = |c: char| match c {
                    ',' => self.setting("thousands").to_owned(),
                    '.' => self.setting("decimal").to_owned(),
                    c => c.to_string(),
                };
                Some((text.chars().map(marks).collect(), all))
            }
            _ => None,
        }
    }
}
fn numeral(text: &str, group: &str, decimal: &str) -> Option<usize> {
    let count = |from: usize| text[from..].bytes().take_while(u8::is_ascii_digit).count();
    let digits = count(0);
    let parts = |at: usize| {
        let c = text[at..].chars().next()?;
        let part = c == ' ' || group == "." && !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') || group.contains(c);
        part.then(|| at + c.len_utf8())
    };
    let fraction = |at: usize| {
        let from = at + text[at..].strip_prefix(decimal).map(|_| decimal.len())?;
        Some(from + count(from)).filter(|to| *to > from)
    };
    if let Some(mut at) = (1..=digits.min(3)).rev().find(|at| parts(*at).is_some()) {
        while let Some(from) = parts(at).filter(|from| count(*from) >= 3) {
            at = from + 3
        }
        return Some(fraction(at).unwrap_or(at));
    }
    fraction(digits).or(Some(digits).filter(|d| *d > 0))
}
const CATALAN: &[(&str, &str)] = &[
    ("os", "ossos"),
    ("s", "sos"),
    ("ga", "gues"),
    ("ça", "ces"),
    ("ca", "ques"),
    ("ja", "ges"),
    ("qua", "qües"),
    ("a", "es"),
    ("e", "ens"),
    ("i", "ins"),
    ("í", "ins"),
];
const SPANISH: &[(&str, &str)] = &[
    ("a", "as"),
    ("e", "es"),
    ("i", "is"),
    ("o", "os"),
    ("u", "us"),
    ("z", "ces"),
    ("c", "ques"),
    ("g", "gues"),
    ("ón", "ones"),
];
