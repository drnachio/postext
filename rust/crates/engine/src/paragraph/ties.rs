//! Words the custom of a language keeps on one line (`bodyText.wordTies`).
//! A soft tie holds a short preposition to the next word or a particle to
//! the one before. A strict one holds initials to a surname, a number to
//! its unit and an abbreviation to what it names; so does a dash, which
//! starts no line, and a short word that opens a sentence.
use crate::language::tag;
use postext_measure::rich::tokenize::is_breaking_space_u16;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

struct Words {
    language: &'static str,
    /// Words that end no line.
    next: &'static str,
    /// Words that start no line.
    previous: &'static str,
    /// Abbreviations kept with the number or name after them.
    before: &'static str,
    /// Units kept with the number before them, beside those of the script.
    after: &'static str,
}

const LATIN_UNITS: &str =
    "g dag kg mg t m cm mm km µm nm l ml dl ha s min h Hz kHz MHz V kV W kW J kJ Pa kPa K A N mol MB GB kB % ‰ °C";
const CYRILLIC_UNITS: &str = "г кг мг т ц м см мм км мкм нм л мл га с мин ч сут Гц кГц МГц В кВ Вт кВт Дж кДж Па кПа К А Н моль Мб Гб кб % ‰ °C °С";

/// The languages in Latin letters come first. The last row serves those in
/// Cyrillic without a list: their particles follow the word they govern.
const LANGUAGES: [Words; 14] = [
    Words {
        language: "pl",
        next: "a i o u w z",
        previous: "",
        before: "s str rys tab nr t ust pkt art",
        after: "zł gr tys mln mld r w",
    },
    Words {
        language: "cs",
        next: "k s v z o u a i",
        previous: "",
        before: "s str obr tab č odst písm",
        after: "Kč h tis mil mld",
    },
    Words {
        language: "sk",
        next: "k s v z o u a i",
        previous: "",
        before: "s str obr tab č ods písm",
        after: "€ tis mil mld",
    },
    Words {
        language: "sl", next: "k s v z o u a i", previous: "", before: "str sl tab št čl", after: "€ tis mio mrd"
    },
    Words {
        language: "hr",
        next: "a i o u s k z",
        previous: "",
        before: "str sl tab br čl",
        after: "kn € tis mil mlrd",
    },
    Words { language: "hu", next: "a az", previous: "", before: "", after: "Ft ezer millió milliárd" },
    Words {
        language: "ru",
        next: "а в во да до за и из к ко на не ни но о об обо от по под при про с со у без для над или как что",
        previous: "же ж бы б ли ль",
        before: "с стр гл рис табл т тт ч п пп ст разд вып кн им ул д корп кв г гг акад проф св см ср черт илл прил",
        after: "г гг в вв руб коп тыс млн млрд экз стр чел лет",
    },
    Words {
        language: "uk",
        next: "а або в від до з за зі із і й та на над не ні о об по під при про у для без що як",
        previous: "же ж би б",
        before: "с гл рис табл т ч п ст розд вип кн ім вул буд р рр акад проф див пор",
        after: "р рр ст грн коп тис млн млрд прим стор осіб",
    },
    Words {
        language: "be",
        next: "а ад аб без для да за з са са і й ў у к на над не ні па пад пры пра або што як",
        previous: "жа ж бы б",
        before: "с гл мал табл т ч п арт разд вып кн імя вул д г гг акад праф гл",
        after: "г гг ст стст руб кап тыс млн млрд экз",
    },
    Words {
        language: "bg",
        next: "а във в до за и из към на над не ни но о от по под при с със у без или да",
        previous: "ли",
        before: "с стр гл фиг табл т ч чл ал вж ср ул бул д-р проф акад св",
        after: "г в лв ст хил млн млрд бр",
    },
    Words {
        language: "sr",
        next: "а без да до за и из к ка код на над не ни но о од по под при с са у или што",
        previous: "ли",
        before: "стр гл сл таб т чл бр ул др проф акад св вид",
        after: "г в дин хиљ мил бр",
    },
    Words {
        language: "mk",
        next: "а без во в да до за и из кај кон на над не ни но о од по под при с со у или што",
        previous: "ли",
        before: "стр гл сл таб т чл бр ул д-р проф акад св вид",
        after: "г в ден мил бр",
    },
    Words {
        language: "tg", next: "аз ба бе бо дар то ва ё", previous: "", before: "с саҳ ҷ", after: ""
    },
    Words { language: "", next: "", previous: "", before: "с стр", after: "" },
];
const LATIN: usize = 6;

/// A language with ties, as its row in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Language(u8);

/// Two words that stay together.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tie {
    pub space: u32,
    /// Both words, in units of the text.
    pub words: std::ops::Range<usize>,
    pub strict: bool,
}

impl Language {
    /// The language whose words a text in `tag` ties, if it has any.
    pub fn of(tag: &str) -> Option<Self> {
        let tag = tag::normalized(tag);
        let parts = tag::parts(&tag);
        let row = |rows: &[Words], name: &str| rows.iter().position(|w| w.language == name);
        let at = if parts.script == "cyrl" {
            let name = if matches!(parts.language, "sh" | "bs" | "cnr") { "sr" } else { parts.language };
            row(&LANGUAGES[LATIN..], name).map_or(LANGUAGES.len() - 1, |i| i + LATIN)
        } else {
            row(&LANGUAGES[..LATIN], parts.language)?
        };
        Some(Self(at as u8))
    }

    /// The code written in the resolved settings.
    pub fn code(tag: &str) -> Option<String> {
        let language = Self::of(tag)?;
        let own = LANGUAGES[usize::from(language.0)].language;
        Some(if own.is_empty() { tag::parts(&tag::normalized(tag)).language.into() } else { own.into() })
    }

    /// The tied words of a text with the space between them, and whether the
    /// tie is strict.
    pub(super) fn ties(self, text: &[u16]) -> Vec<Tie> {
        let mut words: Vec<(usize, usize, String)> = vec![];
        let mut at = 0;
        while at < text.len() {
            let space = is_breaking_space_u16(text[at]);
            let len = text[at..].iter().take_while(|u| is_breaking_space_u16(**u) == space).count();
            if !space {
                words.push((at, at + len, String::from_utf16_lossy(&text[at..at + len])));
            }
            at += len;
        }
        let word = |i: usize| words.get(i).map(|w| w.2.as_str());
        words
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[1].0 == w[0].1 + 1 && text[w[0].1] == 0x20)
            .filter_map(|(i, w)| {
                let previous = i.checked_sub(1).and_then(word);
                self.tie(&w[0].2, &w[1].2, word(i + 2), previous).map(|strict| Tie {
                    space: w[0].1 as u32,
                    words: w[0].0..w[1].1,
                    strict,
                })
            })
            .collect()
    }

    fn tie(self, a: &str, b: &str, next: Option<&str>, previous: Option<&str>) -> Option<bool> {
        let words = &LANGUAGES[usize::from(self.0)];
        if matches!(b, "—" | "–") {
            return Some(true);
        }
        let left = opened(a);
        let right = b.trim_end_matches(closing);
        if matches!(left, "№" | "№№" | "§" | "§§") {
            return Some(true);
        }
        // Initials on either side of the surname.
        if initials(left) && (initials(b) || surname(b)) {
            return Some(true);
        }
        let of = |s: &str, marks: &str| -> bool { initials(s.trim_end_matches(|c| marks.contains(c))) };
        if of(b, "»”“\",;:)]") && surname(left) && a.chars().next_back().is_some_and(letter) {
            let ends = b.ends_with([',', ';', ':', ')']);
            let one = b.strip_suffix([',', ';', ':', ')']).unwrap_or(b);
            // "Пушкин А. С.", but not "Москва А. потом".
            let closes = next.is_none_or(|n| {
                let bare = n.trim_end_matches(closing);
                initials(one) || (if bare == n { initials(n) } else { initials(&format!("{bare}.")) })
            });
            if closes && (ends || next.is_none_or(|n| of(n, ",;:)»"))) {
                return Some(true);
            }
        }
        if digits(left) || roman(left) {
            let unit = right.strip_suffix('.').unwrap_or(right);
            let units = if usize::from(self.0) < LATIN { LATIN_UNITS } else { CYRILLIC_UNITS };
            let known = |w: &str| listed(units, w) || listed(words.after, w);
            if known(unit) || known(&unit.to_lowercase()) {
                return Some(true);
            }
            let figures = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
            if figures(left) && left.len() <= 3 && figures(right) && right.len() == 3 {
                return Some(true);
            }
        }
        if abbreviated(left) && abbreviated(b.trim_end_matches(|c| "»”“\",;:)]".contains(c))) {
            return Some(true);
        }
        if let Some(short) = left.strip_suffix('.').map(str::to_lowercase)
            && listed(words.before, &short)
            // The year of "1812 г. Наполеон" names nothing.
            && !previous.is_some_and(|p| digits(opened(p)) || roman(p))
        {
            let names = "им ім ул вул г акад проф праф св бул";
            if digits(right) || roman(right) || listed(names, &short) && surname(b) {
                return Some(true);
            }
        }
        if listed(words.previous, &right.to_lowercase()) {
            return Some(false);
        }
        listed(words.next, &left.to_lowercase()).then(|| {
            let mut letters = left.chars();
            let short = letters.next().is_some_and(upper)
                && letters.next().is_none_or(|c| c.general_category() == GeneralCategory::LowercaseLetter)
                && letters.next().is_none();
            short
                && previous
                    .is_none_or(|p| p.trim_end_matches(|c| "»”“\")]'".contains(c)).ends_with(['.', '!', '?', '…']))
        })
    }
}

fn listed(list: &str, word: &str) -> bool {
    !word.is_empty() && list.split(' ').any(|w| w == word)
}
fn opened(word: &str) -> &str {
    word.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || "«„“\"'([—–-".contains(c))
}
fn closing(c: char) -> bool {
    "»”“\"')].,;:!?…".contains(c)
}
fn upper(c: char) -> bool {
    c.general_category() == GeneralCategory::UppercaseLetter
}
fn letter(c: char) -> bool {
    c.general_category_group() == GeneralCategoryGroup::Letter
}
/// "А.", "А.С." or "Ж.-Ж."
fn initials(word: &str) -> bool {
    let Some(word) = word.strip_suffix('.') else { return false };
    word.split('.').enumerate().all(|(i, part)| {
        let part = if i > 0 { part.strip_prefix('-').unwrap_or(part) } else { part };
        let mut chars = part.chars();
        chars.next().is_some_and(upper) && chars.next().is_none()
    })
}
fn surname(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(upper) && chars.next().is_some_and(letter)
}
/// "14", "3,5" or "14–17".
fn digits(word: &str) -> bool {
    word.split(['.', ',', '–', '—', '-']).all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
}
fn roman(word: &str) -> bool {
    let numeral = |s: &str| !s.is_empty() && s.chars().all(|c| "IVXLCDMІХ".contains(c));
    match word.split_once(['–', '—', '-']) {
        Some((from, to)) => numeral(from) && numeral(to),
        None => numeral(word),
    }
}
/// "т.", "др." and the like.
fn abbreviated(word: &str) -> bool {
    word.strip_suffix('.').is_some_and(|w| {
        (1..=4).contains(&w.chars().count())
            && w.chars().all(|c| c.general_category() == GeneralCategory::LowercaseLetter)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tied(language: &str, text: &str) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut out: Vec<String> = units.iter().map(|&u| String::from_utf16_lossy(&[u])).collect();
        for Tie { space: at, strict, .. } in Language::of(language).unwrap().ties(&units) {
            out[at as usize] = if strict { "=" } else { "~" }.into();
        }
        out.concat()
    }

    #[test]
    fn languages_with_ties() {
        for tag in ["en", "sr-Latn", "uz", "de", ""] {
            assert_eq!(Language::of(tag), None, "{tag}");
        }
        assert_eq!(Language::of("uk-UA"), Language::of("uk"));
        assert_eq!(Language::code("bs-Cyrl").as_deref(), Some("sr"));
        assert_eq!(Language::code("kk").as_deref(), Some("kk"));
    }

    #[test]
    fn short_words_and_strict_pairs() {
        for (language, text) in [
            ("pl", "Był w~domu i~czytał. W=lesie 5=kg"),
            ("cs", "šel k~lesu a~viděl 12=Kč na str.=5"),
            ("hu", "volt a~ház és az~ember"),
            ("ru", "он был в~лесу и~сказал~бы: «В~лесу"),
            ("ru", "А.=С.=Пушкин, рис.=5, XIX=в. и~т.=д."),
            ("ru", "поэт Пушкин=А. С., №=7 и~1=000=000"),
            ("ru", "в~1812=г. Наполеон=— им.=Чехова"),
            ("kk", "үй мен бала, 5=кг"),
        ] {
            assert_eq!(tied(language, &text.replace(['~', '='], " ")), text, "{language}");
        }
    }
}
