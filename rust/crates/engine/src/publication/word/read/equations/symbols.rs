//! Math symbols shared by ordinary Word equations and edited runs.
//! Unknown marks stay visible instead of turning into a different accent.
pub(super) fn function(s: &str) -> bool {
    matches!(
        s,
        "sin"
            | "cos"
            | "tan"
            | "cot"
            | "sec"
            | "csc"
            | "log"
            | "ln"
            | "exp"
            | "lim"
            | "max"
            | "min"
            | "sinh"
            | "cosh"
            | "tanh"
            | "det"
            | "arg"
            | "deg"
            | "dim"
            | "gcd"
            | "inf"
            | "sup"
            | "arcsin"
            | "arccos"
            | "arctan"
    )
}

pub(super) fn operator(s: &str) -> &str {
    match s {
        "∑" => r"\sum",
        "∏" => r"\prod",
        "∐" => r"\coprod",
        "∫" => r"\int",
        "∬" => r"\iint",
        "∭" => r"\iiint",
        "∮" => r"\oint",
        "⋃" => r"\bigcup",
        "⋂" => r"\bigcap",
        "⋁" => r"\bigvee",
        "⋀" => r"\bigwedge",
        _ => s,
    }
}

pub(super) fn delimiter(s: &str) -> &str {
    match s {
        "{" => r"\{",
        "}" => r"\}",
        "‖" => r"\|",
        "⟨" => r"\langle",
        "⟩" => r"\rangle",
        "⌊" => r"\lfloor",
        "⌋" => r"\rfloor",
        "⌈" => r"\lceil",
        "⌉" => r"\rceil",
        "" => ".",
        _ => s,
    }
}

pub(super) fn accent(s: &str) -> Option<&'static str> {
    Some(match s {
        "\u{302}" | "^" | "ˆ" => r"\hat",
        "\u{303}" | "~" | "˜" => r"\tilde",
        "\u{307}" | "˙" => r"\dot",
        "\u{308}" | "¨" => r"\ddot",
        "\u{304}" | "¯" | "ˉ" | "‾" => r"\bar",
        "\u{20d7}" | "→" | "\u{20d1}" => r"\vec",
        "\u{301}" | "´" => r"\acute",
        "\u{300}" | "\x60" => r"\grave",
        "\u{306}" | "˘" => r"\breve",
        "\u{30c}" | "ˇ" => r"\check",
        "\u{20db}" => r"\dddot",
        _ => return None,
    })
}

pub(super) fn token(s: &str, normal: bool, aligned: bool) -> String {
    if function(s) {
        return format!("\\{s}");
    }
    if normal && s.bytes().any(|c| c.is_ascii_alphabetic()) {
        return format!("\\text{{{s}}}");
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\\' {
            out.push_str(r"\backslash ");
            continue;
        }
        if matches!(c, '{' | '}' | '%' | '#' | '_' | '$') || c == '&' && !aligned {
            out.push('\\')
        }
        out.push(c)
    }
    out
}
