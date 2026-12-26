use super::Node;

pub(super) fn simple(c: char) -> Node {
    match c {
        '(' | ')' | '[' | ']' | '|' | '⟨' | '⟩' | '⌊' | '⌋' | '⌈' | '⌉' | '‖' | '←' | '⇔' | '⇒' | '↔' | '⇌' | '↑'
        | '↓' => Node::token("mo", c).attr("stretchy", "false"),
        '{' | '}' => Node::token("mo", c).attr("fence", "false").attr("stretchy", "false"),
        '→' => Node::token("mo", c).attr("accent", "false").attr("stretchy", "false"),
        '%' | '_' => Node::token("mi", c).attr("mathvariant", "normal"),
        '/' => Node::row(vec![Node::token("mo", "/")]),
        '-' => Node::token("mo", "−"),
        '*' => Node::token("mo", "∗"),
        '∞' | 'ℵ' | '∇' | 'Δ' | 'Γ' | 'Θ' | 'Λ' | 'Ξ' | 'Π' | 'Σ' | 'Υ' | 'Φ' | 'Ψ' | 'Ω' => {
            Node::token("mi", c).attr("mathvariant", "normal")
        }
        c if c == '∂' || c.is_alphabetic() => Node::token("mi", c),
        c if c.is_ascii_digit() => Node::token("mn", c),
        _ => Node::token("mo", c),
    }
}
// TeX classifies these commands as identifiers. The same Unicode
// characters typed as operators need not have that role.
pub(super) fn proof_symbol(command: &str) -> Option<&'static str> {
    match command {
        "square" | "Box" => Some("◻"),
        "blacksquare" => Some("◼"),
        _ => None,
    }
}

pub(super) fn symbol(cmd: &str) -> Option<char> {
    Some(match cmd {
        "alpha" => 'α',
        "beta" => 'β',
        "gamma" => 'γ',
        "delta" => 'δ',
        "epsilon" => 'ϵ',
        "varepsilon" => 'ε',
        "zeta" => 'ζ',
        "eta" => 'η',
        "theta" => 'θ',
        "vartheta" => 'ϑ',
        "iota" => 'ι',
        "kappa" => 'κ',
        "varkappa" => 'ϰ',
        "lambda" => 'λ',
        "mu" => 'μ',
        "nu" => 'ν',
        "xi" => 'ξ',
        "omicron" => 'ο',
        "pi" => 'π',
        "varpi" => 'ϖ',
        "rho" => 'ρ',
        "varrho" => 'ϱ',
        "sigma" => 'σ',
        "varsigma" => 'ς',
        "tau" => 'τ',
        "upsilon" => 'υ',
        "phi" => 'ϕ',
        "varphi" => 'φ',
        "chi" => 'χ',
        "psi" => 'ψ',
        "omega" => 'ω',
        "Gamma" => 'Γ',
        "Delta" => 'Δ',
        "Theta" => 'Θ',
        "Lambda" => 'Λ',
        "Xi" => 'Ξ',
        "Pi" => 'Π',
        "Sigma" => 'Σ',
        "Upsilon" => 'Υ',
        "Phi" => 'Φ',
        "Psi" => 'Ψ',
        "Omega" => 'Ω',
        "imath" => 'ı',
        "jmath" => 'ȷ',
        "aleph" => 'ℵ',
        "partial" => '∂',
        "nabla" => '∇',
        "infty" => '∞',
        "times" => '×',
        "div" => '÷',
        "cdot" => '⋅',
        "ast" => '∗',
        "circ" => '∘',
        "bullet" => '∙',
        "pm" => '±',
        "mp" => '∓',
        "oplus" => '⊕',
        "otimes" => '⊗',
        "odot" => '⊙',
        "le" | "leq" => '≤',
        "ge" | "geq" => '≥',
        "ne" | "neq" => '≠',
        "leqslant" => '⩽',
        "geqslant" => '⩾',
        "lt" => '<',
        "gt" => '>',
        "ll" => '≪',
        "gg" => '≫',
        "gtrsim" => '≳',
        "lesssim" => '≲',
        "approx" => '≈',
        "sim" => '∼',
        "simeq" => '≃',
        "equiv" => '≡',
        "propto" => '∝',
        "cong" => '≅',
        "mid" => '∣',
        "parallel" => '∥',
        "perp" => '⊥',
        "succ" => '≻',
        "prec" => '≺',
        "sum" => '∑',
        "prod" => '∏',
        "coprod" => '∐',
        "int" => '∫',
        "iint" => '∬',
        "iiint" => '∭',
        "oint" => '∮',
        "bigcup" => '⋃',
        "bigcap" => '⋂',
        "cup" => '∪',
        "cap" => '∩',
        "in" => '∈',
        "notin" => '∉',
        "exists" => '∃',
        "forall" => '∀',
        "emptyset" => '∅',
        "subset" => '⊂',
        "subseteq" => '⊆',
        "supset" => '⊃',
        "supseteq" => '⊇',
        "neg" | "lnot" => '¬',
        "wedge" | "land" => '∧',
        "vee" | "lor" => '∨',
        "to" | "rightarrow" => '→',
        "leftarrow" | "gets" => '←',
        "leftrightarrow" => '↔',
        "Rightarrow" => '⇒',
        "Leftrightarrow" => '⇔',
        "rightleftharpoons" => '⇌',
        "uparrow" => '↑',
        "downarrow" => '↓',
        "dots" | "ldots" => '…',
        "cdots" => '⋯',
        "vdots" => '⋮',
        "ddots" => '⋱',
        "langle" => '⟨',
        "rangle" => '⟩',
        "lceil" => '⌈',
        "rceil" => '⌉',
        "lfloor" => '⌊',
        "rfloor" => '⌋',
        "{" | "lbrace" => '{',
        "}" | "rbrace" => '}',
        "vert" | "lvert" | "rvert" => '|',
        "|" | "Vert" | "lVert" | "rVert" => '‖',
        "backslash" => '∖',
        "%" => '%',
        "&" => '&',
        "#" => '#',
        "$" => '$',
        "_" => '_',
        "degree" => '°',
        "prime" => '′',
        _ => return None,
    })
}
pub(super) fn function(s: &str) -> bool {
    matches!(
        s,
        "sin"
            | "cos"
            | "tan"
            | "tg"
            | "cot"
            | "ctg"
            | "sec"
            | "csc"
            | "sinh"
            | "cosh"
            | "tanh"
            | "log"
            | "ln"
            | "lg"
            | "exp"
            | "arg"
            | "arccos"
            | "arcsin"
            | "arctan"
            | "arctg"
    )
}
pub(super) fn limits(n: &Node) -> bool {
    n.name == "mo"
        && (matches!(n.text.as_str(), "∑" | "∏" | "∐" | "⋃" | "⋂") || n.attribute("movablelimits") == Some("true"))
}
pub(super) fn space(width: &str) -> Node {
    Node::group("mstyle", vec![Node::token("mspace", "").attr("width", width)]).attr("scriptlevel", "0")
}
pub(super) fn large(c: char, size: &str) -> Node {
    let mut mark = Node::token("mo", if c == '.' { String::new() } else { c.to_string() })
        .attr("minsize", size)
        .attr("maxsize", size);
    if c == '.' {
        mark = mark.attr("fence", "true").attr("stretchy", "true").attr("symmetric", "true");
    }
    Node::row(vec![mark])
}
