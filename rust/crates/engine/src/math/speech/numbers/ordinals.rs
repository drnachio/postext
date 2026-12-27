use super::{Agreement, Numbers, digits};

impl Numbers {
    /// First, second and third in words.
    pub fn ordinal(&self, number: f64, agree: Agreement) -> String {
        let feminine = agree.gender == Some("f");
        match self.language {
            "ca" | "es" => digits(number),
            "af" => match number {
                1. => "eerste".into(),
                3. => "derde".into(),
                8. => "agste".into(),
                9. => "negende".into(),
                _ => self.words(number, agree) + if number < 19. { "de" } else { "ste" },
            },
            "da" => {
                if number % 100. != 0. {
                    return self.spell(number, true, agree);
                }
                let said = self.words(number, agree);
                if said.ends_with('e') { said } else { said + "e" }
            }
            "de" => match number {
                1. => "erste".into(),
                3. => "dritte".into(),
                7. => "siebte".into(),
                8. => "achte".into(),
                _ => self.words(number, agree) + if number < 19. { "te" } else { "ste" },
            },
            "fr" => {
                if number == 1. {
                    return "première".into();
                }
                let mut said = self.words(number, agree);
                if said == "neuf" {
                    said = "neuv".into()
                } else if said.ends_with("cinq") {
                    said += "u"
                } else if !said.ends_with("trois") && said.ends_with(['e', 's']) {
                    said.pop();
                }
                said + "ième"
            }
            "hi" => {
                if number <= 0. {
                    return digits(number);
                }
                if number < 10. {
                    let list = if feminine { "ordinalsFeminine" } else { "ordinalsMasculine" };
                    return self.special(list, number).into();
                }
                self.words(number, agree) + if feminine { "वीं" } else { "वाँ" }
            }
            "it" => {
                let end = if agree.gender == Some("m") { "o" } else { "a" };
                let cut = |mut said: String| {
                    said.pop();
                    said
                };
                match self.special("onesOrdinals", number) {
                    "" => cut(self.words(number, agree)) + "esim" + end,
                    said => cut(said.into()) + end,
                }
            }
            "ko" => {
                let said = self.words(number, agree);
                let rest = number % 100.;
                let label = self.words(rest, agree);
                if label.is_empty() || rest == 0. || rest.is_nan() {
                    return said;
                }
                let tens = if rest == 20. { "스무" } else { self.ten(10. + (rest / 10.).floor()) };
                let ones = self.one(10. + (rest % 10.).floor());
                format!("{}{tens}{ones}", said.strip_suffix(&*label).unwrap_or(&said))
            }
            "nb" | "nn" => self.spell(number, true, agree),
            "sv" => self.changed(self.spell(number, true, agree), SWEDISH, "de"),
            _ => self.changed(self.words(number, agree), ENGLISH, "th"),
        }
    }
    fn changed(&self, said: String, ends: &[(&str, &str)], usual: &str) -> String {
        match ends.iter().find_map(|(end, to)| said.strip_suffix(end).map(|head| format!("{head}{to}"))) {
            Some(said) => said,
            None => said + usual,
        }
    }
    /// The lower number of a fraction, and any ordinal of a rule.
    pub fn part(&self, number: f64, many: bool, agree: Agreement) -> String {
        let either = |one: &str, all: &str| if many { all } else { one }.to_owned();
        let more = |said: String, end: &str| if many { said + end } else { said };
        match (self.language, number) {
            ("af", 1.) => "enkel".into(),
            ("af", 2.) => either("helfte", "helftes"),
            ("af", 4.) => either("kwart", "kwarte"),
            ("da", 1.) => either("hel", "hele"),
            ("da", 2.) => either("halv", "halve"),
            ("da", _) => self.ordinal(number, agree) + if many { "dele" } else { "del" },
            ("de", 1.) => "eintel".into(),
            ("de", 2.) => either("halb", "halbe"),
            ("de", _) => self.ordinal(number, agree) + "l",
            ("en", 1.) => either("oneth", "oneths"),
            ("en", 2.) => either("half", "halves"),
            ("fr", 1.) => more("unième".into(), "s"),
            ("fr", 2.) => more("demi".into(), "s"),
            ("fr", 3.) => "tiers".into(),
            ("fr", 4.) => more("quart".into(), "s"),
            ("af" | "en" | "fr", _) => more(self.ordinal(number, agree), "s"),
            ("hi", 0. ..=10.) => self.special("smallDenominators", number).into(),
            ("hi", _) => self.ordinal(number, agree) + " अंश",
            ("it", 2.) => either("mezzo", "mezzi"),
            ("it", _) => {
                let mut said = self.ordinal(number, agree);
                if many {
                    let end = if said.pop() == Some('o') { 'i' } else { 'e' };
                    said.push(end)
                }
                said
            }
            ("ko", 1.) => "첫번째".into(),
            ("ko", _) => self.ordinal(number, agree) + "번째",
            ("sv", 1.) => "hel".into(),
            ("sv", 2.) => either("halv", "halva"),
            ("sv", _) => {
                let said = self.ordinal(number, agree);
                let said = said.strip_suffix("de").unwrap_or(&said);
                format!("{said}{}", if many { "delar" } else { "del" })
            }
            ("es", _) => self.part_es(number),
            ("ca", _) if number > 1999. => self.numeral(number, agree),
            ("ca", _) if number <= 10. => self.special("onesOrdinals", number - 1.).into(),
            ("ca", _) => {
                let ends = [("mil", "mil·lèsima"), ("u", "vena"), ("a", "ena"), ("e", "ena")];
                self.changed(self.words(number, agree), &ends, "ena")
            }
            _ => self.ordinal(number, agree),
        }
    }
    fn part_es(&self, mut number: f64) -> String {
        if number > 1999. {
            return digits(number) + "a";
        }
        let small = |number: f64| self.special("onesOrdinals", number - 1.);
        if number <= 12. {
            return small(number).into();
        }
        let mut said = vec![];
        if number >= 1000. {
            number -= 1000.;
            said.push("milésima")
        }
        if number >= 100. {
            said.push(self.special("hundredsOrdinals", (number / 100.).floor() - 1.));
            number %= 100.
        } else if number == 0. {
            return said.join(" ");
        }
        if number <= 12. {
            said.push(small(number))
        } else {
            said.push(self.special("tensOrdinals", (number / 10.).floor() - 1.));
            if number % 10. > 0. {
                said.push(small(number % 10.))
            }
        }
        said.join(" ")
    }
    /// 1st, 2nd and 3rd.
    pub fn numeral(&self, number: f64, agree: Agreement) -> String {
        let feminine = agree.gender == Some("f");
        let said = digits(number);
        let end = match self.language {
            "ca" if feminine => "a",
            "ca" => "n",
            "es" if feminine => "a",
            "es" => "o",
            "fr" if number != 1. => "e",
            "fr" if agree.gender == Some("m") => "er",
            "fr" => "re",
            "it" if agree.gender == Some("m") => "o",
            "it" => "a",
            "ko" => return self.part(number, false, agree),
            "sv" if said.ends_with("11") || said.ends_with("12") => ":e",
            "sv" if said.ends_with(['1', '2']) => ":a",
            "sv" => ":e",
            "hi" => {
                let named = |name: &str| format!("simpleSmallOrdinals{name}");
                if number > 0. && number < 10. {
                    let list = named(if feminine { "Feminine" } else { "Masculine" });
                    return self.special(&list, number).into();
                }
                let signs = said.chars().filter_map(|c| c.to_digit(10));
                let said: String = signs.map(|d| self.special("simpleNumbers", d.into())).collect();
                return said + if feminine { "वीं" } else { "वाँ" };
            }
            "en" => match (number % 100., number % 10.) {
                (11. ..=19., _) => "th",
                (_, 1.) => "st",
                (_, 2.) => "nd",
                (_, 3.) => "rd",
                _ => "th",
            },
            _ => ".",
        };
        said + end
    }
}
const ENGLISH: &[(&str, &str)] = &[
    ("one", "first"),
    ("two", "second"),
    ("three", "third"),
    ("five", "fifth"),
    ("eight", "eighth"),
    ("nine", "ninth"),
    ("twelve", "twelfth"),
    ("ty", "tieth"),
];
const SWEDISH: &[(&str, &str)] = &[
    ("noll", "nollte"),
    ("ett", "första"),
    ("två", "andra"),
    ("tre", "tredje"),
    ("fyra", "fjärde"),
    ("fem", "femte"),
    ("sex", "sjätte"),
    ("sju", "sjunde"),
    ("åtta", "åttonde"),
    ("nio", "nionde"),
    ("tio", "tionde"),
    ("elva", "elfte"),
    ("tolv", "tolfte"),
    ("tusen", "tusonde"),
    ("jard", "jardte"),
    ("jon", "jonte"),
];
