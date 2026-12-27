//! What a sign usually is: its kind, its role and its font.
use std::collections::HashMap;

pub(super) const UNKNOWN: &str = "unknown";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Meaning<'a> {
    pub kind: &'static str,
    pub role: &'a str,
    pub font: &'a str,
}
const NONE: Meaning<'static> = Meaning { kind: UNKNOWN, role: UNKNOWN, font: UNKNOWN };

type Names = HashMap<&'static str, Meaning<'static>>;

#[derive(Default)]
pub(super) struct Signs {
    signs: HashMap<char, Meaning<'static>>,
    names: Names,
    /// Bars, tildes and the letters d of an integral.
    second: HashMap<(&'static str, &'static str), &'static str>,
}

/// The signs all languages share and the functions of one of them.
pub(super) struct Meanings {
    pub signs: &'static Signs,
    pub functions: Names,
}

impl Signs {
    pub fn new(signs: &'static str, second: &'static str) -> Option<Self> {
        let mut all = Self::default();
        for line in signs.lines() {
            let mut fields = line.split('\t');
            let mut field = || fields.next();
            let meaning = Meaning { kind: field()?, role: field()?, font: field()? };
            for run in field()?.split(' ').filter(|r| !r.is_empty()) {
                let (from, to) = run.split_once('-').unwrap_or((run, run));
                let code = |hex| u32::from_str_radix(hex, 16).ok();
                all.signs.extend((code(from)?..=code(to)?).filter_map(char::from_u32).map(|c| (c, meaning)))
            }
            all.names.extend(field()?.split(' ').filter(|n| !n.is_empty()).map(|n| (n, meaning)))
        }
        for line in second.lines() {
            let mut fields = line.split('\t');
            let (kind, sign) = (fields.next()?, fields.next()?);
            all.second.insert((kind, sign), fields.next()?);
        }
        Some(all)
    }
}
impl Meanings {
    pub fn new(signs: &'static Signs, functions: &'static str) -> Option<Self> {
        let mut names = Names::new();
        for line in functions.lines() {
            let mut fields = line.split('\t');
            let name = fields.next()?;
            names.insert(name, Meaning { kind: fields.next()?, role: fields.next()?, font: fields.next()? });
        }
        Some(Self { signs, functions: names })
    }
    pub fn of(&self, text: &str) -> Meaning<'static> {
        let mut chars = text.chars();
        let found = match (chars.next(), chars.next()) {
            (Some(one), None) => self.signs.signs.get(&one),
            _ => self.signs.names.get(text),
        };
        found.or_else(|| self.functions.get(text)).copied().unwrap_or(NONE)
    }
    pub fn second(&self, kind: &'static str, text: &str) -> Option<&'static str> {
        self.signs.second.iter().find(|((k, sign), _)| *k == kind && *sign == text).map(|(_, v)| *v)
    }
}
