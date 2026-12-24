//! Modern Greek numbers agree with the noun they count. The words are kept
//! in the neuter, as a κεφάλαιο is numbered.
use super::{Gender, each_word, joined};

const BELOW_20: [&str; 20] = [
    "",
    "ένα",
    "δύο",
    "τρία",
    "τέσσερα",
    "πέντε",
    "έξι",
    "επτά",
    "οκτώ",
    "εννέα",
    "δέκα",
    "έντεκα",
    "δώδεκα",
    "δεκατρία",
    "δεκατέσσερα",
    "δεκαπέντε",
    "δεκαέξι",
    "δεκαεπτά",
    "δεκαοκτώ",
    "δεκαεννέα",
];
const TENS: [&str; 10] =
    ["", "", "είκοσι", "τριάντα", "σαράντα", "πενήντα", "εξήντα", "εβδομήντα", "ογδόντα", "ενενήντα"];
const HUNDREDS: [&str; 10] = [
    "",
    "εκατό",
    "διακόσια",
    "τριακόσια",
    "τετρακόσια",
    "πεντακόσια",
    "εξακόσια",
    "επτακόσια",
    "οκτακόσια",
    "εννιακόσια",
];

fn agree(words: &str, gender: Gender) -> String {
    if gender == Gender::Neuter {
        return words.into();
    }
    let feminine = gender == Gender::Feminine;
    each_word(words, &[' '], |w| match w {
        "ένα" => if feminine { "μία" } else { "ένας" }.into(),
        "τρία" => "τρεις".into(),
        "τέσσερα" => "τέσσερις".into(),
        "δεκατρία" => "δεκατρείς".into(),
        "δεκατέσσερα" => "δεκατέσσερις".into(),
        "χίλια" => if feminine { "χίλιες" } else { "χίλιοι" }.into(),
        _ if w.ends_with("κόσια") => {
            format!("{}{}", w.strip_suffix('α').unwrap_or(w), if feminine { "ες" } else { "οι" })
        }
        _ => w.into(),
    })
}

fn below_1000(n: usize) -> String {
    let rest = n % 100;
    let tail = if rest < 20 { BELOW_20[rest].into() } else { joined(&[TENS[rest / 10], BELOW_20[rest % 10]], " ") };
    let head = if n / 100 == 1 && rest > 0 { "εκατόν" } else { HUNDREDS[n / 100] };
    joined(&[head, &tail], " ")
}

pub(super) fn cardinal(n: usize, gender: Gender) -> String {
    let head = match n / 1000 {
        0 => String::new(),
        1 => agree("χίλια", gender),
        // The thousands are a feminine noun.
        k => agree(&below_1000(k), Gender::Feminine) + " χιλιάδες",
    };
    joined(&[&head, &agree(&below_1000(n % 1000), gender)], " ")
}

const ORDINALS: [&str; 10] = ["", "πρώτο", "δεύτερο", "τρίτο", "τέταρτο", "πέμπτο", "έκτο", "έβδομο", "όγδοο", "ένατο"];
const ORDINAL_TENS: [&str; 10] = [
    "",
    "δέκατο",
    "εικοστό",
    "τριακοστό",
    "τεσσαρακοστό",
    "πεντηκοστό",
    "εξηκοστό",
    "εβδομηκοστό",
    "ογδοηκοστό",
    "ενενηκοστό",
];
const ORDINAL_HUNDREDS: [&str; 10] = [
    "",
    "εκατοστό",
    "διακοσιοστό",
    "τριακοσιοστό",
    "τετρακοσιοστό",
    "πεντακοσιοστό",
    "εξακοσιοστό",
    "επτακοσιοστό",
    "οκτακοσιοστό",
    "εννεακοσιοστό",
];

pub(super) fn ordinal(n: usize, gender: Gender) -> String {
    let rest = n % 100;
    let (tens, unit) = match rest {
        11 => ("", "ενδέκατο"),
        12 => ("", "δωδέκατο"),
        _ => (ORDINAL_TENS[rest / 10], ORDINALS[rest % 10]),
    };
    let words = joined(&[ORDINAL_HUNDREDS[n / 100], tens, unit], " ");
    match gender {
        Gender::Neuter => words,
        Gender::Masculine => each_word(&words, &[' '], |w| format!("{w}ς")),
        Gender::Feminine => each_word(&words, &[' '], |w| {
            w.strip_suffix('ό')
                .map(|s| format!("{s}ή"))
                .unwrap_or_else(|| w.strip_suffix('ο').map_or_else(|| w.into(), |s| format!("{s}η")))
        }),
    }
}
