//! Signs of comparison, operation, grouping and letters.
//! Arrows follow the six steps of 22.3, compound signs follow 21.9.
use unicode_normalization::char::decompose_canonical;

pub(super) fn relation(s: &str) -> Option<&'static str> {
    Some(match s {
        "=" => ".K",
        "≅" => "@:.K",
        "≠" => "/.K",
        "<" => "\"K",
        ">" => ".1",
        "≤" | "⩽" => "\"K:",
        "≥" | "⩾" => ".1:",
        "≳" => ".1@:",
        "≲" => "\"K@:",
        "≻" => "..1",
        "≺" => ".\"K",
        "≈" => "@:@:",
        "∼" => "@:",
        "≃" => "@::",
        "≡" => "_L",
        ":" => "\"1",
        "∝" => "_=",
        "∈" => "@E",
        "∉" => "/@E",
        "∋" => "@5",
        "∌" => "/@5",
        "≢" => "/_L",
        "⊄" => "/_\"K",
        "⊅" => "/_.1",
        "≮" => "/\"K",
        "≯" => "/.1",
        "≁" => "/@:",
        "≫" => ".1@.1]",
        "≪" => "\"K@\"K]",
        "∷" | "::" => ";2",
        "∥" => "$L",
        "∦" => "/$L",
        "⊥" => "$P",
        "⊂" => "_\"K",
        "⊆" => "_\"K:",
        "⊃" => "_.1",
        "⊇" => "_.1:",
        "→" => "$O",
        "←" => "$[33",
        "↔" => "$[33O",
        "↑" => "$<33O",
        "↓" => "$%33O",
        "⟶" => "$333O",
        "⟵" => "$[333",
        "⟷" => "$[333O",
        "⇒" => "$77O",
        "⇐" => "$[77",
        "⇔" => "$[77O",
        "⟹" => "$777O",
        "⟸" => "$[777",
        "⟺" => "$[777O",
        "⇌" => "$33@O$,[33",
        _ => return None,
    })
}

pub(super) fn sign(c: char) -> Option<&'static str> {
    Some(match c {
        'α' => ".A",
        'β' => ".B",
        'ϐ' => ".@B",
        'γ' => ".G",
        'δ' => ".D",
        'ε' | 'ϵ' => ".E",
        'ζ' => ".Z",
        'η' => ".:",
        'θ' => ".?",
        'ϑ' => ".@?",
        'ι' => ".I",
        'κ' | 'ϰ' => ".K",
        'λ' => ".L",
        'μ' | 'µ' => ".M",
        'ν' => ".N",
        'ξ' => ".X",
        'ο' => ".O",
        'π' | 'ϖ' => ".P",
        'ρ' | 'ϱ' => ".R",
        'σ' => ".S",
        'ς' => ".@S",
        'τ' => ".T",
        'υ' => ".U",
        'ϕ' => ".F",
        'φ' => ".@F",
        'χ' => ".&",
        'ψ' => ".Y",
        'ω' => ".W",
        'Δ' => ".,D",
        'Γ' => ".,G",
        'Θ' => ".,?",
        'Λ' => ".,L",
        'Ξ' => ".,X",
        // The product and the sum are the capital Greek letters.
        'Π' | '∏' => ".,P",
        'Σ' | '∑' => ".,S",
        'Υ' => ".,U",
        'Φ' => ".,F",
        'Ψ' => ".,Y",
        'Ω' | '\u{2126}' => ".,W",
        'ℵ' => ",,A",
        'ℏ' => "@H",
        'Å' | '\u{212b}' => "@,A",
        'ø' => "@O",
        'Ø' => ",@O",
        '∞' => ",=",
        '∂' => "@D",
        '∇' => ".$",
        '∫' => "!",
        '∬' => "!!",
        '∭' => "!!!",
        '∮' => "!@$C]",
        '∀' => "@&",
        '∃' => "@=",
        '∅' => "_0",
        '∴' => ",*",
        '∵' => "@/",
        '−' | '-' => "-",
        '+' => "+",
        '±' => "+-",
        '∓' => "-+",
        '∧' => "@%",
        '∨' => "@+",
        '⊕' => "$C_$+]",
        '⊖' => "$C_$-]",
        '×' => "@*",
        '÷' => "./",
        '∗' => "@#",
        '⋅' | '·' | '∙' | '•' => "*",
        '/' => "_/",
        '∘' => ".*",
        '⊙' => "$C_$*]",
        '⊗' => "$C_$@*]",
        '∩' | '⋂' => ".%",
        '∪' | '⋃' => ".+",
        '∣' | '|' => "\\",
        // The click letter stands for the parallel sign in some books.
        'ǁ' => "$L",
        '‖' => "\\\\",
        '′' | '\'' | '’' => "'",
        '(' => "(",
        ')' => ")",
        '[' => "@(",
        ']' => "@)",
        '⌊' => "@;(",
        '⌋' => "@;)",
        '⌈' => "@^(",
        '⌉' => "@^)",
        '⟨' => "..(",
        '⟩' => "..)",
        '{' => ".(",
        '}' => ".)",
        '!' => "&",
        '–' | '—' => "--", // A short dash. The long one marks an omission.
        '\\' | '∖' => "_*",
        '&' => "_&",
        '@' => "@A",
        '#' => ".#",
        '§' => "@,S",
        '¶' => "@,P",
        '†' => "_]",
        '‡' => "__]",
        '☆' => "$S",
        '%' => "@0",
        '‰' => "@00",
        '$' => "@S",
        '€' => "@E",
        '£' => "@L",
        '¥' => "@Y",
        '¢' => "@C",
        '?' => "=", // The sign of omission.
        _ => return None,
    })
}

/// A grouping sign that holds more than one row (19.6).
pub(super) fn enlarged(s: &str) -> Option<&'static str> {
    Some(match s {
        "" => "",
        "(" => ",(",
        ")" => ",)",
        "[" => "@,(",
        "]" => "@,)",
        "{" => ".,(",
        "}" => ".,)",
        "|" | "∣" => ",\\",
        "∥" | "‖" => ",\\,\\",
        "⟨" => "..,(",
        "⟩" => "..,)",
        _ => return None,
    })
}

/// Russian letters. The code gives ell and sha (6.1.3) and refers to
/// World Braille Usage for the others.
fn russian(c: char) -> Option<char> {
    const LETTERS: [(&str, &str); 2] =
        [("абвгдеёжзийклмноп", "ABWGDE*JZI&KLMNOP"), ("рстуфхцчшщъыьэюя", "RSTUFHCQ:X(!)[\\$")];
    LETTERS.iter().find_map(|(from, to)| {
        let i = from.chars().position(|s| s == c)?;
        to.chars().nth(i)
    })
}

/// One letter with its alphabetic and capital indicators (6.2.3).
pub(super) fn letter(c: char, out: &mut String) -> Option<()> {
    if c.is_ascii_alphabetic() {
        if c.is_ascii_uppercase() {
            out.push(',')
        }
        out.push(c.to_ascii_uppercase());
        return Some(());
    }
    if let Some(sign) = sign(c) {
        out.push_str(sign);
        return Some(());
    }
    let mut lower = c.to_lowercase();
    let small = lower.next().filter(|_| lower.next().is_none())?;
    if let Some(cell) = russian(small) {
        out.push_str(if small == c { "@@" } else { "@@," });
        out.push(cell);
        return Some(());
    }
    let mut ascii = None;
    decompose_canonical(c, |ch| {
        if ch.is_ascii_alphabetic() {
            ascii = Some(ch)
        }
    });
    let base = ascii?;
    if base.is_ascii_uppercase() {
        out.push(',')
    }
    out.push('@');
    out.push(base.to_ascii_uppercase());
    Some(())
}

/// Names that take a space before their argument (18.4.1). Books in
/// Romance languages abbreviate them in their own way.
pub(super) fn function(s: &str) -> bool {
    matches!(
        s,
        "antilog"
            | "arc"
            | "arccos"
            | "arccot"
            | "arcsen"
            | "arcsin"
            | "arctan"
            | "arctg"
            | "arg"
            | "argmax"
            | "argmin"
            | "colog"
            | "cos"
            | "cosec"
            | "cosh"
            | "cot"
            | "cotg"
            | "coth"
            | "csc"
            | "csch"
            | "ctg"
            | "det"
            | "erf"
            | "exp"
            | "grad"
            | "inf"
            | "lg"
            | "lim"
            | "ln"
            | "log"
            | "max"
            | "min"
            | "mod"
            | "sec"
            | "sech"
            | "sen"
            | "senh"
            | "sin"
            | "sinh"
            | "sup"
            | "tan"
            | "tanh"
            | "tg"
            | "tgh"
    )
}
