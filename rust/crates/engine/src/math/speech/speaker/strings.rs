//! Words that a rule builds from where a node stands.
use super::super::text;
use super::super::xml::At;
use super::Speaker;

impl Speaker<'_> {
    /// The words, and whether nothing parts them from the next ones.
    pub(super) fn custom(&self, name: &str, at: At) -> Vec<(String, bool)> {
        let said = |name| self.language.said(name);
        let french = self.language.name == "fr";
        let text = match name {
            "CSFspaceoutText" => return self.xml.text(at).chars().map(|c| (c.to_string(), false)).collect(),
            "CSFvulgarFraction" => return self.vulgar(at),
            "CSFordinalExponent" => {
                let index = self.xml.text(at);
                let number = text::parse_int(&index);
                if number.is_nan() {
                    index.into_owned()
                } else if number > 10. {
                    self.language.numbers.numeral(number, self.agreement())
                } else {
                    self.language.numbers.ordinal(number, self.agreement())
                }
            }
            "CSFopenFracVerbose" => self.fraction(at, said("START"), said("FRAC_V")),
            "CSFcloseFracVerbose" => self.fraction(at, said("END"), said("FRAC_V")),
            "CSFoverFracVerbose" => self.fraction(at, said("FRAC_OVER"), ""),
            "CSFopenRadicalVerbose" => self.radical(at, said("STARTROOT")),
            "CSFcloseRadicalVerbose" => self.radical(at, said("ENDROOT")),
            "CSFindexRadicalVerbose" if self.language.name == "ko" => {
                let index = self.index(at);
                self.language.root(&index).map_or_else(|| format!("{index}제곱근"), str::to_owned)
            }
            "CSFindexRadicalVerbose" => self.radical(at, said("ROOTINDEX")),
            "CSFleftsubscriptVerbose"
            | "CSFleftsuperscriptVerbose"
            | "CSFsubscriptVerbose"
            | "CSFsuperscriptVerbose"
            | "CSFrightsubscriptVerbose"
            | "CSFrightsuperscriptVerbose" => {
                let (word, first) =
                    if name.contains("sub") { ("SUBSCRIPT", "indice") } else { ("SUPERSCRIPT", "exposant") };
                let text = self.script(at, said(word));
                match text.strip_prefix(first).filter(|_| french && name.starts_with("CSFleft")) {
                    Some(rest) => format!("{first} gauche{rest}"),
                    None => text,
                }
            }
            "CSFbaselineVerbose" => {
                let text = self.script(at, "");
                let whole = |text: String, short: &str, long: &str| match text.strip_suffix(short) {
                    Some(head) => format!("{head}{long}"),
                    None => text,
                };
                let text = if text.is_empty() {
                    said("BASELINE").to_owned()
                } else {
                    whole(whole(text, said("SUB"), said("SUBSCRIPT")), said("SUPER"), said("SUPERSCRIPT"))
                };
                if french { text.strip_suffix('-').map(str::to_owned).unwrap_or(text) } else { text }
            }
            "CSFunderscript" => {
                said("UNDER").repeat(self.levels(at, &["underscore"]).saturating_sub(1)) + said("UNDERSCRIPT")
            }
            "CSFoverscript" => {
                said("OVER").repeat(self.levels(at, &["overscore"]).saturating_sub(1)) + said("OVERSCRIPT")
            }
            "CSFendscripts" => said("ENDSCRIPTS").into(),
            _ => String::new(),
        };
        vec![(text, false)]
    }
    fn vulgar(&self, at: At) -> Vec<(String, bool)> {
        let numbers = &self.language.numbers;
        let text = match (self.halves(at), self.values(at)) {
            (None, _) => self.xml.text(at).into_owned(),
            (Some([above, below]), None) => {
                format!("{} {} {}", self.xml.text(above), self.language.said("FRAC_OVER"), self.xml.text(below))
            }
            (_, Some([above, below])) if above != 0. && below != 0. => {
                return vec![
                    (numbers.words(above, self.agreement()), true),
                    (numbers.vulgar.into(), true),
                    (numbers.part(below, above != 1., self.agreement()), false),
                ];
            }
            _ => String::new(),
        };
        vec![(text, false)]
    }
    fn fraction(&self, at: At, each: &str, last: &str) -> String {
        let mut list = vec![each; self.levels(at, &["fraction"])];
        if !last.is_empty() {
            list.insert(if self.language.name == "ko" { 0 } else { list.len() }, last)
        }
        list.join(self.language.setting("fractions"))
    }
    /// Index of a root as it is written.
    fn index(&self, at: At) -> String {
        let first = self.xml.group(at, "children").first();
        match first.filter(|_| self.xml.items[at].name != "sqrt") {
            Some(index) => text::trim(&self.xml.text(*index)).into(),
            None => "2".into(),
        }
    }
    fn radical(&self, at: At, word: &str) -> String {
        let language = self.language;
        let said = |name| language.said(name);
        let level = self.levels(at, &["sqrt", "root"]);
        let mut word = word.to_owned();
        if let Some(root) = language.root(&self.index(at)).filter(|_| language.name != "ko") {
            match language.name {
                "es" | "ca" | "fr" | "it" if word != said("ROOTINDEX") && word != said("INDEX") => {
                    word = format!("{word} {root}")
                }
                "de" => word = word.replacen("Wurzel", &format!("{root}wurzel"), 1),
                _ => {}
            }
        }
        if level == 1 {
            return word;
        }
        let around = level as f64 - 1.;
        let count = match (language.name, around) {
            ("es" | "ca", _) => String::new(),
            ("de", _) if around > 1. => language.numbers.words(around, self.agreement()) + "fach",
            ("de", _) => String::new(),
            (_, 1.) => said("ONCE").into(),
            (_, 2.) => said("TWICE").into(),
            _ => around.to_string(),
        };
        let nested = said("NESTED");
        match language.name {
            "es" | "ca" => format!("{nested}{word}"),
            "fr" | "it" => format!("{word} {nested}"),
            "ko" => format!("{count}{nested}{word}"),
            "de" => {
                let end = if word.ends_with("exponent") { "r" } else { "" };
                let count = if count.is_empty() { count } else { count + " " };
                let around = format!("{count}{nested}{end}");
                match word.split_once(' ') {
                    Some((first, rest)) => format!("{first} {around} {rest}"),
                    None => format!("{around} {word}"),
                }
            }
            _ => format!("{nested}{count}{word}"),
        }
    }
    /// The scripts around a node, from the outside to the last one.
    fn script(&self, at: At, last: &str) -> String {
        let (items, language) = (&self.xml.items, self.language);
        let mut said = last.to_owned();
        let mut node = at;
        while let Some(group) = items[node].parent
            && let Some(around) = items[group].parent
        {
            let (kind, role) = (items[around].name, self.role(node));
            let second = items[node].place == 1;
            let joiner = language.setting("scripts");
            if kind == "subscript" && second || kind == "tensor" && matches!(&*role, "leftsub" | "rightsub") {
                said = format!("{}{joiner}{said}", language.said("SUB"))
            }
            if kind == "superscript" && second || kind == "tensor" && matches!(&*role, "leftsuper" | "rightsuper") {
                said = format!("{}{joiner}{said}", language.said("SUPER"))
            }
            node = around
        }
        text::trim(&said).into()
    }
}
