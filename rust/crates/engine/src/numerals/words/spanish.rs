use super::each_word;

const BELOW_30: [&str; 30] = [
    "",
    "uno",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciséis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veinte",
    "veintiuno",
    "veintidós",
    "veintitrés",
    "veinticuatro",
    "veinticinco",
    "veintiséis",
    "veintisiete",
    "veintiocho",
    "veintinueve",
];
const TENS: [&str; 10] = ["", "", "", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
const HUNDREDS: [&str; 10] = [
    "",
    "ciento",
    "doscientos",
    "trescientos",
    "cuatrocientos",
    "quinientos",
    "seiscientos",
    "setecientos",
    "ochocientos",
    "novecientos",
];

fn below_100(n: usize) -> String {
    match n % 10 {
        _ if n < 30 => BELOW_30[n].into(),
        0 => TENS[n / 10].into(),
        unit => format!("{} y {}", TENS[n / 10], BELOW_30[unit]),
    }
}

fn below_1000(n: usize) -> String {
    match (n / 100, n % 100) {
        (1, 0) => "cien".into(),
        (0, rest) => below_100(rest),
        (h, 0) => HUNDREDS[h].into(),
        (h, rest) => format!("{} {}", HUNDREDS[h], below_100(rest)),
    }
}

pub(super) fn cardinal(n: usize, feminine: bool) -> String {
    let (k, rest) = (n / 1000, n % 1000);
    let mut words = match k {
        0 => String::new(),
        1 => "mil".into(),
        _ => {
            // A final "uno" is shorter before "mil".
            let head = below_1000(k);
            let head = if let Some(stem) = head.strip_suffix("veintiuno") {
                format!("{stem}veintiún")
            } else {
                head.strip_suffix("uno").map(|stem| format!("{stem}un")).unwrap_or(head)
            };
            format!("{head} mil")
        }
    };
    if rest > 0 {
        if k > 0 {
            words.push(' ');
        }
        words += &below_1000(rest);
    }
    if !feminine {
        return words;
    }
    each_word(&words, &[' '], |w| match w {
        "uno" | "un" => "una".into(),
        "veintiuno" | "veintiún" => "veintiuna".into(),
        _ if w.ends_with("ientos") => format!("{}as", &w[..w.len() - 2]),
        _ => w.into(),
    })
}

const UNITS: [&str; 10] =
    ["", "primero", "segundo", "tercero", "cuarto", "quinto", "sexto", "séptimo", "octavo", "noveno"];
const ORDINAL_TENS: [&str; 10] = [
    "",
    "décimo",
    "vigésimo",
    "trigésimo",
    "cuadragésimo",
    "quincuagésimo",
    "sexagésimo",
    "septuagésimo",
    "octogésimo",
    "nonagésimo",
];
const ORDINAL_HUNDREDS: [&str; 10] = [
    "",
    "centésimo",
    "ducentésimo",
    "tricentésimo",
    "cuadringentésimo",
    "quingentésimo",
    "sexcentésimo",
    "septingentésimo",
    "octingentésimo",
    "noningentésimo",
];

/// From 13 to 29 the two parts are one word, with a single vowel between.
fn ordinal_below_100(n: usize) -> String {
    let unit = UNITS[n % 10];
    match n / 10 {
        0 => unit.into(),
        _ if n == 11 => "undécimo".into(),
        _ if n == 12 => "duodécimo".into(),
        tens if n.is_multiple_of(10) => ORDINAL_TENS[tens].into(),
        tens @ (1 | 2) => {
            let prefix = if tens == 1 { "decimo" } else { "vigesimo" };
            format!("{prefix}{}", unit.strip_prefix('o').unwrap_or(unit))
        }
        tens => format!("{} {unit}", ORDINAL_TENS[tens]),
    }
}

pub(super) fn ordinal(n: usize, feminine: bool) -> String {
    let words = super::joined(&[ORDINAL_HUNDREDS[n / 100], &ordinal_below_100(n % 100)], " ");
    if feminine { super::romance::feminine_ordinal(&words) } else { words }
}
