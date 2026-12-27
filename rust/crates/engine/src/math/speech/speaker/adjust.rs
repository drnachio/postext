//! What the rules said on the way changes the words of a sign.
use super::super::grammar::Said;
use super::super::text;
use super::{Speaker, Take};

impl Speaker<'_> {
    pub(super) fn adjusted(&mut self, said: &str, take: Take) -> String {
        let mut said = said.to_owned();
        let mut translated = matches!(take, Take::Translated | Take::All);
        let adjusts = matches!(take, Take::Adjusted | Take::All);
        if adjusts {
            for (name, value) in self.grammar.all() {
                match (*name, value) {
                    ("annotation", Said::Text(note)) => said = format!("{said}:{note}"),
                    ("annotation", Said::Yes) => said += ":undefined",
                    ("noTranslateText", _) if !said.is_empty() && self.language.letters(&said) == said.len() => {
                        translated = false
                    }
                    ("numbers2alpha", _) if said.contains(|c: char| c.is_ascii_digit()) => {
                        said = self.language.numbers.words(text::parse_int(&said), self.agreement())
                    }
                    _ => {}
                }
            }
        }
        if translated || self.grammar.is("translate") {
            said = self.translated(&said)
        }
        if adjusts {
            for (name, value) in self.grammar.all().to_vec() {
                said = self.corrected(said, name, &value)
            }
        }
        said
    }
    fn translated(&self, said: &str) -> String {
        let many = self.grammar.is("plural");
        if let Some(unit) = said.strip_suffix(":unit") {
            let mut name = String::new();
            for c in unit.chars() {
                match text::space(c) {
                    true if name.ends_with(' ') => {}
                    true => name.push(' '),
                    false => name.push(c),
                }
            }
            if many && let Some(units) = self.language.unit(&name, true) {
                return units.into();
            }
            return match self.language.unit(&name, false) {
                Some(unit) if many => self.language.plural(unit),
                Some(unit) => unit.into(),
                None => name,
            };
        }
        let word = self.language.word(said).unwrap_or(said);
        if many { self.language.plural(word) } else { word.into() }
    }
    fn corrected(&mut self, said: String, name: &str, value: &Said) -> String {
        let language = self.language;
        match (name, language.name) {
            ("localFont", _) => language.font(&said).into(),
            ("localEnclose", _) => language.enclosure(&said).into(),
            ("ignoreFont", _) => match value {
                Said::Text(font) => language.without(&said, font),
                Said::Yes => said,
            },
            ("ignoreCaps", _) => language.without(&said, language.setting("cap")),
            ("article", "de") => said,
            ("article", "ko") => {
                let closed = self.grammar.is("final");
                self.grammar.set("final", None);
                let said = if said == "같다" { "는".into() } else { said };
                match (&*said, closed) {
                    ("는", true) => "은".into(),
                    ("와", true) => "과".into(),
                    ("를", true) => "을".into(),
                    ("로", true) => "으로".into(),
                    _ => said,
                }
            }
            ("article", _) if self.grammar.is("noArticle") => String::new(),
            ("correctOne", "de") if said == "eins" => "ein".into(),
            ("correctOne", "sv") if said == "ett" => "en".into(),
            ("localFontNumber", "de") => {
                let font = language.font(&said);
                font.split(' ').map(|w| w.strip_suffix('s').unwrap_or(w)).collect::<Vec<_>>().join(" ")
            }
            ("postposition", "ko") => {
                // Whether the last syllable is closed by a consonant.
                if !["같다", "는", "와", "를", "로"].contains(&&*said) {
                    let last = said.chars().last().unwrap_or(' ');
                    // By its last unit, as the original does with a sign of two.
                    let code = said.encode_utf16().last().unwrap_or(0);
                    let closed = code >= 44032 && !(code - 44032).is_multiple_of(28);
                    let closed = closed || "r,lnm136780".contains(last.to_ascii_lowercase());
                    self.grammar.set("final", closed.then_some(Said::Yes));
                }
                said
            }
            _ => said,
        }
    }
}
