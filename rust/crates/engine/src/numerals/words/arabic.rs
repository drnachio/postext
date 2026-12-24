//! Numbers agree in gender with the noun they count. An ordinal is definite
//! and nominative, as a heading names a chapter or a night.

const MASCULINE: [&str; 11] = ["", "واحد", "اثنان", "ثلاثة", "أربعة", "خمسة", "ستة", "سبعة", "ثمانية", "تسعة", "عشرة"];
const FEMININE: [&str; 11] = ["", "واحدة", "اثنتان", "ثلاث", "أربع", "خمس", "ست", "سبع", "ثماني", "تسع", "عشر"];
const TENS: [&str; 10] = ["", "", "عشرون", "ثلاثون", "أربعون", "خمسون", "ستون", "سبعون", "ثمانون", "تسعون"];
const HUNDREDS: [&str; 10] =
    ["", "مئة", "مئتان", "ثلاثمئة", "أربعمئة", "خمسمئة", "ستمئة", "سبعمئة", "ثمانمئة", "تسعمئة"];
const FIRST: [&str; 11] =
    ["", "الأول", "الثاني", "الثالث", "الرابع", "الخامس", "السادس", "السابع", "الثامن", "التاسع", "العاشر"];
const FIRST_FEMININE: [&str; 11] =
    ["", "الأولى", "الثانية", "الثالثة", "الرابعة", "الخامسة", "السادسة", "السابعة", "الثامنة", "التاسعة", "العاشرة"];

/// The conjunction is written onto the next word.
fn and(parts: &[&str]) -> String {
    super::joined(parts, " و")
}

pub(super) fn words(n: usize, ordinal: bool, feminine: bool, classical: bool) -> Option<String> {
    if n > if ordinal { 9_999 } else { 99_999 } {
        return None;
    }
    let words = if ordinal { self::ordinal(n, feminine) } else { cardinal(n, feminine) };
    Some(if classical { words.replace("مئ", "مائ") } else { words })
}

fn below_100(n: usize, feminine: bool) -> String {
    let units = if feminine { &FEMININE } else { &MASCULINE };
    match n {
        0..=10 => units[n].into(),
        11 => if feminine { "إحدى عشرة" } else { "أحد عشر" }.into(),
        12 => if feminine { "اثنتا عشرة" } else { "اثنا عشر" }.into(),
        13..20 => format!("{} {}", units[n - 10], if feminine { "عشرة" } else { "عشر" }),
        _ => and(&[units[n % 10], TENS[n / 10]]),
    }
}

fn cardinal(n: usize, feminine: bool) -> String {
    let thousands = match n / 1000 {
        0 => String::new(),
        1 => "ألف".into(),
        2 => "ألفان".into(),
        k @ 3..=10 => format!("{} آلاف", MASCULINE[k]),
        k => format!("{} ألفًا", below_100(k, false)),
    };
    and(&[&thousands, HUNDREDS[n % 1000 / 100], &below_100(n % 100, feminine)])
}

fn ordinal_below_100(n: usize, feminine: bool, compound: bool) -> String {
    let units = if feminine { &FIRST_FEMININE } else { &FIRST };
    // One inside a larger number has a form of its own.
    let unit = |n: usize| match (n, feminine) {
        (1, true) => "الحادية",
        (1, false) => "الحادي",
        _ => units[n],
    };
    match n {
        1 if compound => unit(1).into(),
        0..=10 => units[n].into(),
        11..20 => format!("{} {}", unit(n - 10), if feminine { "عشرة" } else { "عشر" }),
        _ => and(&[unit(n % 10), &format!("ال{}", TENS[n / 10])]),
    }
}

/// A number above a hundred that is not round counts "after" the round part.
fn ordinal(n: usize, feminine: bool) -> String {
    let (round, rest) = (n / 100, n % 100);
    if round == 0 {
        return ordinal_below_100(rest, feminine, false);
    }
    let after = rest > 0;
    let thousands = match round / 10 {
        0 => String::new(),
        1 => "الألف".into(),
        2 => if after { "الألفين" } else { "الألفان" }.into(),
        k => format!("ال{} آلاف", MASCULINE[k]),
    };
    let hundreds = match round % 10 {
        0 => String::new(),
        2 => if after { "المئتين" } else { "المئتان" }.into(),
        h => format!("ال{}", HUNDREDS[h]),
    };
    let round = and(&[&thousands, &hundreds]);
    if after { format!("{} بعد {round}", ordinal_below_100(rest, feminine, true)) } else { round }
}
