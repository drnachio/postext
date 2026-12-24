//! French, Italian, Catalan and Portuguese. Masculine unless a template
//! counts a feminine noun ("Partie première", "Parte prima").
use super::{each_word, joined, last_word};

/// Every word of a Latin ordinal ends in -o.
pub(super) fn feminine_ordinal(words: &str) -> String {
    each_word(words, &[' '], |w| w.strip_suffix('o').map_or_else(|| w.into(), |s| format!("{s}a")))
}

const FR: [&str; 17] = [
    "", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize",
    "quatorze", "quinze", "seize",
];
const FR_TENS: [&str; 7] = ["", "", "vingt", "trente", "quarante", "cinquante", "soixante"];

fn french_below_20(n: usize) -> String {
    if n < 17 { FR[n].into() } else { format!("dix-{}", FR[n - 10]) }
}

/// Hyphens below a hundred, and "et" before "un" and "onze".
fn french_below_100(n: usize) -> String {
    let unit = n % 10;
    match (n / 10, unit) {
        (0 | 1, _) => french_below_20(n),
        (7, 1) => "soixante et onze".into(),
        (7, _) => format!("soixante-{}", french_below_20(10 + unit)),
        (8, 0) => "quatre-vingts".into(),
        (8, _) => format!("quatre-vingt-{}", FR[unit]),
        (9, _) => format!("quatre-vingt-{}", french_below_20(10 + unit)),
        (tens, 0) => FR_TENS[tens].into(),
        (tens, 1) => format!("{} et un", FR_TENS[tens]),
        (tens, _) => format!("{}-{}", FR_TENS[tens], FR[unit]),
    }
}

fn french_below_1000(n: usize) -> String {
    match (n / 100, n % 100) {
        (0, rest) => french_below_100(rest),
        (1, 0) => "cent".into(),
        (1, rest) => format!("cent {}", french_below_100(rest)),
        (h, 0) => format!("{} cents", FR[h]),
        (h, rest) => format!("{} cent {}", FR[h], french_below_100(rest)),
    }
}

pub(super) fn french(n: usize, feminine: bool) -> String {
    let head = match n / 1000 {
        0 => String::new(),
        1 => "mille".into(),
        k => {
            // Neither "vingts" nor "cents" keeps its s before "mille".
            let words = french_below_1000(k);
            let plural = words.ends_with("vingts") || words.ends_with("cents");
            format!("{} mille", &words[..words.len() - usize::from(plural)])
        }
    };
    let mut words = joined(&[&head, &french_below_1000(n % 1000)], " ");
    if feminine && last_word(&words).1 == "un" {
        words.push('e');
    }
    words
}

pub(super) fn french_ordinal(n: usize, feminine: bool) -> String {
    if n == 1 {
        return if feminine { "première" } else { "premier" }.into();
    }
    let words = french(n, false);
    let (head, last) = last_word(&words);
    let stem = match last {
        "cinq" => "cinqu",
        "neuf" => "neuv",
        "vingts" => "vingt",
        "cents" => "cent",
        _ => last.strip_suffix('e').unwrap_or(last),
    };
    format!("{head}{stem}ième")
}

const IT: [&str; 20] = [
    "",
    "uno",
    "due",
    "tre",
    "quattro",
    "cinque",
    "sei",
    "sette",
    "otto",
    "nove",
    "dieci",
    "undici",
    "dodici",
    "tredici",
    "quattordici",
    "quindici",
    "sedici",
    "diciassette",
    "diciotto",
    "diciannove",
];
const IT_TENS: [&str; 10] =
    ["", "", "venti", "trenta", "quaranta", "cinquanta", "sessanta", "settanta", "ottanta", "novanta"];

fn italian_below_1000(n: usize) -> String {
    let (tens, unit) = (n % 100 / 10, n % 10);
    let tail = if tens < 2 {
        IT[n % 100].into()
    } else {
        // The tens drop their vowel before "uno" and "otto".
        let word = IT_TENS[tens];
        format!("{}{}", &word[..word.len() - usize::from(matches!(unit, 1 | 8))], IT[unit])
    };
    let head = match n / 100 {
        0 => return tail,
        1 => "cento".into(),
        h => format!("{}cento", IT[h]),
    };
    let elided = usize::from(tail.starts_with("ott"));
    format!("{}{tail}", &head[..head.len() - elided])
}

fn italian_plain(n: usize) -> String {
    let rest = italian_below_1000(n % 1000);
    match n / 1000 {
        0 => rest,
        1 => format!("mille{rest}"),
        k => format!("{}mila{rest}", italian_below_1000(k)),
    }
}

pub(super) fn italian(n: usize, feminine: bool) -> String {
    let words = italian_plain(n);
    if n > 3
        && let Some(stem) = words.strip_suffix("tre")
    {
        return format!("{stem}tré");
    }
    if feminine && words.ends_with("uno") { format!("{}a", &words[..words.len() - 1]) } else { words }
}

pub(super) fn italian_ordinal(n: usize, feminine: bool) -> String {
    const FIRST: [&str; 11] =
        ["", "primo", "secondo", "terzo", "quarto", "quinto", "sesto", "settimo", "ottavo", "nono", "decimo"];
    let words = if n <= 10 {
        FIRST[n].to_owned()
    } else {
        let words = italian_plain(n);
        if let Some(stem) = words.strip_suffix("mila") {
            format!("{stem}millesimo")
        } else if words.ends_with("tre") || words.ends_with("sei") {
            words + "esimo"
        } else {
            format!("{}esimo", &words[..words.len() - 1])
        }
    };
    if feminine { feminine_ordinal(&words) } else { words }
}

const CA: [&str; 20] = [
    "", "u", "dos", "tres", "quatre", "cinc", "sis", "set", "vuit", "nou", "deu", "onze", "dotze", "tretze", "catorze",
    "quinze", "setze", "disset", "divuit", "dinou",
];
const CA_TENS: [&str; 10] =
    ["", "", "vint", "trenta", "quaranta", "cinquanta", "seixanta", "setanta", "vuitanta", "noranta"];

fn catalan_below_1000(n: usize) -> String {
    let rest = n % 100;
    let tail = match (rest / 10, rest % 10) {
        (0 | 1, _) => CA[rest].into(),
        (tens, 0) => CA_TENS[tens].into(),
        (2, unit) => format!("vint-i-{}", CA[unit]),
        (tens, unit) => format!("{}-{}", CA_TENS[tens], CA[unit]),
    };
    let head = match n / 100 {
        0 => String::new(),
        1 => "cent".into(),
        h => format!("{}-cents", CA[h]),
    };
    joined(&[&head, &tail], " ")
}

fn catalan_feminine(words: &str) -> String {
    each_word(words, &[' ', '-'], |w| match w {
        "u" | "un" => "una".into(),
        "dos" => "dues".into(),
        "cents" => "centes".into(),
        _ => w.into(),
    })
}

pub(super) fn catalan(n: usize, feminine: bool) -> String {
    let head = match n / 1000 {
        0 => String::new(),
        1 => "mil".into(),
        k => {
            let words = catalan_below_1000(k);
            let one = last_word(&words).1 == "u";
            format!("{words}{} mil", if one { "n" } else { "" })
        }
    };
    let words = joined(&[&head, &catalan_below_1000(n % 1000)], " ");
    if feminine { catalan_feminine(&words) } else { words }
}

pub(super) fn catalan_ordinal(n: usize, feminine: bool) -> String {
    const FIRST: [[&str; 2]; 5] =
        [["", ""], ["primer", "primera"], ["segon", "segona"], ["tercer", "tercera"], ["quart", "quarta"]];
    if n <= 4 {
        return FIRST[n][usize::from(feminine)].into();
    }
    let words = catalan(n, false);
    let (head, last) = last_word(&words);
    let stem = match last {
        "u" => "un",
        "cinc" => "cinqu",
        "nou" => "nov",
        "deu" => "des",
        "dinou" => "dinov",
        "cents" => "cent",
        _ => last.strip_suffix(['a', 'e']).unwrap_or(last),
    };
    if feminine { format!("{}{stem}ena", catalan_feminine(head)) } else { format!("{head}{stem}è") }
}

const PT: [&str; 20] = [
    "",
    "um",
    "dois",
    "três",
    "quatro",
    "cinco",
    "seis",
    "sete",
    "oito",
    "nove",
    "dez",
    "onze",
    "doze",
    "treze",
    "quatorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
const PT_TENS: [&str; 10] =
    ["", "", "vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"];
const PT_HUNDREDS: [&str; 10] = [
    "",
    "cento",
    "duzentos",
    "trezentos",
    "quatrocentos",
    "quinhentos",
    "seiscentos",
    "setecentos",
    "oitocentos",
    "novecentos",
];

fn portuguese_below_1000(n: usize, european: bool) -> String {
    if n == 100 {
        return "cem".into();
    }
    let rest = n % 100;
    let (tens, unit) = match rest {
        14 if european => ("", "catorze"),
        16 if european => ("", "dezasseis"),
        17 if european => ("", "dezassete"),
        19 if european => ("", "dezanove"),
        0..20 => ("", PT[rest]),
        _ => (PT_TENS[rest / 10], PT[rest % 10]),
    };
    joined(&[PT_HUNDREDS[n / 100], tens, unit], " e ")
}

/// After "mil" only a last group under a hundred, or a round hundred,
/// takes "e".
pub(super) fn portuguese(n: usize, feminine: bool, european: bool) -> String {
    let rest = n % 1000;
    let head = match n / 1000 {
        0 => String::new(),
        1 => "mil".into(),
        k => portuguese_below_1000(k, european) + " mil",
    };
    let and = if rest < 100 || rest.is_multiple_of(100) { " e " } else { " " };
    let words = joined(&[&head, &portuguese_below_1000(rest, european)], and);
    if !feminine {
        return words;
    }
    each_word(&words, &[' '], |w| match w {
        "um" => "uma".into(),
        "dois" => "duas".into(),
        _ if w.ends_with("entos") => format!("{}as", &w[..w.len() - 2]),
        _ => w.into(),
    })
}

pub(super) fn portuguese_ordinal(n: usize, feminine: bool) -> String {
    const UNITS: [&str; 10] =
        ["", "primeiro", "segundo", "terceiro", "quarto", "quinto", "sexto", "sétimo", "oitavo", "nono"];
    const TENS: [&str; 10] = [
        "",
        "décimo",
        "vigésimo",
        "trigésimo",
        "quadragésimo",
        "quinquagésimo",
        "sexagésimo",
        "septuagésimo",
        "octogésimo",
        "nonagésimo",
    ];
    const HUNDREDS: [&str; 10] = [
        "",
        "centésimo",
        "ducentésimo",
        "trecentésimo",
        "quadringentésimo",
        "quingentésimo",
        "sexcentésimo",
        "septingentésimo",
        "octingentésimo",
        "nongentésimo",
    ];
    let words = joined(&[HUNDREDS[n / 100], TENS[n / 10 % 10], UNITS[n % 10]], " ");
    if feminine { feminine_ordinal(&words) } else { words }
}
