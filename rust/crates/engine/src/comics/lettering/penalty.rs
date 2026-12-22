//! Editorial costs for legal balloon breaks. Lower values favor the
//! break. Kinsoku legality is decided by the shared paragraph engine.
use super::super::parse::space;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Kind {
    Hiragana,
    Katakana,
    Han,
    Punctuation,
    Letter,
    Other,
}

fn kind(c: char) -> Kind {
    use Kind::*;
    match c {
        '\u{3041}'..='\u{309f}' => Hiragana,
        '・' => Punctuation,
        '\u{30a0}'..='\u{30ff}' | '\u{ff66}'..='\u{ff9f}' => Katakana,
        '々' | '〇' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' => Han,
        '\u{3000}'..='\u{3004}'
        | '\u{3008}'..='\u{303f}'
        | '\u{ff01}'..='\u{ff0f}'
        | '\u{ff1a}'..='\u{ff20}'
        | '\u{ff3b}'..='\u{ff40}'
        | '\u{ff5b}'..='\u{ff65}'
        | '…'
        | '‥' => Punctuation,
        _ if matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number) => {
            Letter
        }
        _ => Other,
    }
}

pub(super) fn content_ideograph(c: char) -> bool {
    kind(c) == Kind::Han
        && !"的了吗呢吧啊呀哦么嘛是在和与也都就不很还又才把被给让对向从到着过地得这那我你他她它们".contains(c)
}

fn particle(ch: char) -> bool {
    "はがをにでともへやのねよかぞぜさわ".contains(ch)
}
fn phrase_end(ch: char, before: Option<char>) -> bool {
    particle(ch) && !("さわよねかぞぜや".contains(ch) && before.is_some_and(|c| kind(c) == Kind::Han))
}

pub(super) fn cjk(a: char, b: char, japanese: bool, before: Option<char>) -> f64 {
    use Kind::*;
    if a == b && matches!(a, '…' | '‥') {
        return 50.0;
    }
    if matches!(a, '。' | '！' | '？' | '!' | '?' | '…' | '．') {
        return -1.0;
    }
    // At a supplementary scalar the 1.x *left* penalty class
    // observes the final UTF-16 unit. Preserve its neutral weight.
    // Kinsoku legality and the right class use the whole scalar.
    let left = if a.len_utf16() == 2 { Other } else { kind(a) };
    match (left, kind(b)) {
        (Punctuation, _) => {
            if matches!(a, '、' | '，') {
                -0.3
            } else {
                0.0
            }
        }
        (_, Punctuation) => 2.0,
        (x, y) if !japanese => {
            if x == Letter || y == Letter {
                1.5
            } else {
                1.0
            }
        }
        (x, Hiragana) if x != Hiragana && particle(b) => 6.0,
        (Hiragana, Han | Katakana | Letter) => {
            if phrase_end(a, before) {
                0.2
            } else {
                0.8
            }
        }
        (Hiragana, _) if particle(b) => 5.0,
        (Hiragana, _) => {
            if phrase_end(a, before) {
                1.5
            } else {
                3.5
            }
        }
        (Han | Katakana, Hiragana) => 5.0,
        (Han, Han) => 4.0,
        (Katakana, Katakana) => 7.0,
        (Han, Katakana) | (Katakana, Han) => 2.0,
        _ => 3.0,
    }
}

fn leaning(word: &str) -> bool {
    // All entries fit in six UTF-8 bytes after case folding. Keep
    // short words on the stack, including upper-case Cyrillic.
    let mut buffer = [0; 6];
    let mut len = 0;
    for c in word.chars().flat_map(char::to_lowercase) {
        if len + c.len_utf8() > buffer.len() {
            return false;
        }
        len += c.encode_utf8(&mut buffer[len..]).len();
    }
    matches!(
        std::str::from_utf8(&buffer[..len]),
        Ok("a"
            | "an"
            | "the"
            | "of"
            | "to"
            | "in"
            | "on"
            | "at"
            | "by"
            | "for"
            | "and"
            | "or"
            | "my"
            | "your"
            | "his"
            | "her"
            | "its"
            | "our"
            | "their"
            | "i"
            | "el"
            | "la"
            | "los"
            | "las"
            | "un"
            | "una"
            | "unos"
            | "unas"
            | "de"
            | "del"
            | "al"
            | "y"
            | "o"
            | "en"
            | "con"
            | "por"
            | "para"
            | "mi"
            | "tu"
            | "su"
            | "que"
            | "le"
            | "les"
            | "une"
            | "des"
            | "du"
            | "et"
            | "ou"
            | "au"
            | "aux"
            | "ce"
            | "ma"
            | "ta"
            | "sa"
            | "mon"
            | "ton"
            | "son"
            | "je"
            | "il"
            | "ne"
            | "els"
            | "l"
            | "d"
            | "per"
            | "amb"
            | "es"
            | "em"
            | "а"
            | "без"
            | "в"
            | "во"
            | "до"
            | "за"
            | "и"
            | "из"
            | "к"
            | "ко"
            | "на"
            | "не"
            | "ни"
            | "но"
            | "о"
            | "об"
            | "от"
            | "по"
            | "под"
            | "при"
            | "про"
            | "с"
            | "со"
            | "у"
            | "я"
            | "мы"
            | "ты"
            | "вы"
            | "і"
            | "й"
            | "та"
            | "що"
            | "з"
            | "із"
            | "від"
            | "для"
            | "се"
            | "су"
            | "са"
            | "да"
            | "је"
            | "ја")
    )
}

pub(super) fn gap(left: &str) -> f64 {
    match left.chars().next_back() {
        Some('.' | '?' | '!' | '…' | '؟' | '۔') => -1.0,
        Some(',' | ';' | ':' | '،' | '؛') => -0.5,
        _ => {
            let word = left.rsplit(space).next().unwrap_or("").trim_start_matches(['¿', '¡', '"', '\'', '«', '(']);
            if leaning(word) { 1.2 } else { 0.3 }
        }
    }
}

pub(super) fn latin(prev: char, next: char, before: Option<char>) -> Option<f64> {
    let letter = |c: char| c.general_category_group() == GeneralCategoryGroup::Letter;
    if !matches!(prev, '-' | '—' | '–' | '…' | '/') || !letter(next) {
        return None;
    }
    match prev {
        '-' if before == Some('-') => Some(1.0),
        '-' if before.is_some_and(|c| c.len_utf16() == 1 && letter(c)) => Some(3.0),
        '—' | '–' => Some(1.0),
        '…' => Some(1.5),
        '/' => Some(3.0),
        _ => None,
    }
}
