use super::{Gender, last_word};

const ONES: [&str; 20] = [
    "",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

fn hundreds(n: usize) -> String {
    let rest = n % 100;
    let mut out = if n >= 100 { format!("{} hundred", ONES[n / 100]) } else { String::new() };
    if rest > 0 && n >= 100 {
        out.push(' ');
    }
    if rest < 20 {
        out += ONES[rest];
    } else {
        out += TENS[rest / 10];
        if !rest.is_multiple_of(10) {
            out.push('-');
            out += ONES[rest % 10];
        }
    }
    out
}

pub(super) fn english(n: usize) -> String {
    let rest = hundreds(n % 1000);
    if n < 1000 {
        return rest;
    }
    let head = format!("{} thousand", hundreds(n / 1000));
    if rest.is_empty() { head } else { format!("{head} {rest}") }
}

pub(super) fn english_ordinal(n: usize) -> String {
    let words = english(n);
    let (head, last) = last_word(&words);
    let last = match last {
        "one" => "first".into(),
        "two" => "second".into(),
        "three" => "third".into(),
        "five" => "fifth".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "twelve" => "twelfth".into(),
        _ => last.strip_suffix('y').map_or_else(|| format!("{last}th"), |stem| format!("{stem}ieth")),
    };
    format!("{head}{last}")
}

const DE: [&str; 20] = [
    "",
    "eins",
    "zwei",
    "drei",
    "vier",
    "fünf",
    "sechs",
    "sieben",
    "acht",
    "neun",
    "zehn",
    "elf",
    "zwölf",
    "dreizehn",
    "vierzehn",
    "fünfzehn",
    "sechzehn",
    "siebzehn",
    "achtzehn",
    "neunzehn",
];
const DE_TENS: [&str; 10] =
    ["", "", "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig"];
const DE_ORDINALS: [&str; 20] = [
    "",
    "erst",
    "zweit",
    "dritt",
    "viert",
    "fünft",
    "sechst",
    "siebt",
    "acht",
    "neunt",
    "zehnt",
    "elft",
    "zwölft",
    "dreizehnt",
    "vierzehnt",
    "fünfzehnt",
    "sechzehnt",
    "siebzehnt",
    "achtzehnt",
    "neunzehnt",
];

fn unit(n: usize) -> &'static str {
    if n == 1 { "ein" } else { DE[n] }
}

fn german_hundreds(n: usize) -> String {
    let head = match n / 100 {
        0 => String::new(),
        1 => "hundert".into(),
        h => format!("{}hundert", unit(h)),
    };
    let rest = n % 100;
    head + &match (rest / 10, rest % 10) {
        (0 | 1, _) => DE[rest].into(),
        (tens, 0) => DE_TENS[tens].into(),
        (tens, one) => format!("{}und{}", unit(one), DE_TENS[tens]),
    }
}

fn german_thousands(n: usize) -> String {
    match n / 1000 {
        0 => String::new(),
        1 => "tausend".into(),
        k => {
            let words = german_hundreds(k);
            let head = if words.ends_with("eins") { &words[..words.len() - 1] } else { &words };
            format!("{head}tausend")
        }
    }
}

pub(super) fn german(n: usize) -> String {
    german_thousands(n) + &german_hundreds(n % 1000)
}

/// Without a gender, the weak form that follows the article.
pub(super) fn german_ordinal(n: usize, gender: Option<Gender>) -> String {
    let last = n % 100;
    let stem = if (1..20).contains(&last) {
        german_thousands(n) + &german_hundreds(n % 1000 - last) + DE_ORDINALS[last]
    } else {
        german(n) + "st"
    };
    stem + match gender {
        Some(Gender::Masculine) => "er",
        Some(Gender::Neuter) => "es",
        _ => "e",
    }
}
