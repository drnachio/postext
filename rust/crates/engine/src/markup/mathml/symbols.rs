//! The signs of the tokens of MathML as TeX, and its named entities, which
//! XML alone does not know. The tables are those of 1.x.
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

type Table = HashMap<&'static str, &'static str>;

/// A sign of a token and its TeX.
const SIGNS: &str = "\
    α \\alpha β \\beta γ \\gamma δ \\delta ε \\varepsilon ϵ \\epsilon ζ \\zeta η \\eta θ \\theta ϑ \\vartheta \
    ι \\iota κ \\kappa λ \\lambda μ \\mu ν \\nu ξ \\xi ο o π \\pi ϖ \\varpi ρ \\rho ϱ \\varrho σ \\sigma \
    ς \\varsigma τ \\tau υ \\upsilon φ \\varphi ϕ \\phi χ \\chi ψ \\psi ω \\omega Γ \\Gamma Δ \\Delta Θ \\Theta \
    Λ \\Lambda Ξ \\Xi Π \\Pi Σ \\Sigma Υ \\Upsilon Φ \\Phi Ψ \\Psi Ω \\Omega Α A Β B Ε E Ζ Z Η H Ι I Κ K Μ M Ν N \
    Ο O Ρ P Τ T Χ X ± \\pm ∓ \\mp × \\times ⨯ \\times ÷ \\div · \\cdot ⋅ \\cdot ∘ \\circ ∙ \\bullet • \\bullet \
    ∗ * ⋆ \\star ⊕ \\oplus ⊖ \\ominus ⊗ \\otimes ⊘ \\oslash ⊙ \\odot ∩ \\cap ∪ \\cup ⊓ \\sqcap ⊔ \\sqcup ∧ \\land \
    ∨ \\lor ∖ \\setminus ∔ \\dotplus ⊎ \\uplus † \\dagger ‡ \\ddagger − - ∕ / ⁄ / ∣ \\mid ∤ \\nmid ∥ \\parallel \
    ∦ \\nparallel ≤ \\le ≥ \\ge ≦ \\leqq ≧ \\geqq ⩽ \\leqslant ⩾ \\geqslant ≠ \\ne ≈ \\approx ≡ \\equiv ≅ \\cong \
    ∼ \\sim ≃ \\simeq ≍ \\asymp ∝ \\propto ≪ \\ll ≫ \\gg ≺ \\prec ≻ \\succ ⪯ \\preceq ⪰ \\succeq ⊥ \\perp \
    ⊂ \\subset ⊃ \\supset ⊆ \\subseteq ⊇ \\supseteq ⊄ \\not\\subset ⊊ \\subsetneq ⊋ \\supsetneq ∈ \\in ∉ \\notin \
    ∋ \\ni ⊢ \\vdash ⊨ \\models ≜ \\triangleq ≔ := ≐ \\doteq ∶ : ≮ \\nless ≯ \\ngtr ≰ \\nleq ≱ \\ngeq \
    ≢ \\not\\equiv ≉ \\not\\approx ⊲ \\lhd ⊳ \\rhd → \\to ← \\leftarrow ↔ \\leftrightarrow ⇒ \\Rightarrow \
    ⇐ \\Leftarrow ⇔ \\Leftrightarrow ↦ \\mapsto ↑ \\uparrow ↓ \\downarrow ↕ \\updownarrow ⇑ \\Uparrow \
    ⇓ \\Downarrow ⟶ \\longrightarrow ⟵ \\longleftarrow ⟷ \\longleftrightarrow ⟹ \\Longrightarrow \
    ⟸ \\Longleftarrow ⟺ \\Longleftrightarrow ⟼ \\longmapsto ↪ \\hookrightarrow ↩ \\hookleftarrow \
    ⇀ \\rightharpoonup ↼ \\leftharpoonup ⇌ \\rightleftharpoons ⇋ \\leftrightharpoons ↗ \\nearrow ↘ \\searrow \
    ↙ \\swarrow ↖ \\nwarrow ⇝ \\leadsto ∑ \\sum ∏ \\prod ∐ \\coprod ∫ \\int ∬ \\iint ∭ \\iiint ∮ \\oint \
    ⋃ \\bigcup ⋂ \\bigcap ⋁ \\bigvee ⋀ \\bigwedge ⨁ \\bigoplus ⨂ \\bigotimes ⨀ \\bigodot { \\{ } \\} ⟨ \\langle \
    ⟩ \\rangle 〈 \\langle 〉 \\rangle ⌊ \\lfloor ⌋ \\rfloor ⌈ \\lceil ⌉ \\rceil ‖ \\| … \\ldots ⋯ \\cdots \
    ⋮ \\vdots ⋱ \\ddots ∀ \\forall ∃ \\exists ∄ \\nexists ∂ \\partial ∇ \\nabla ∞ \\infty ∅ \\emptyset ℵ \\aleph \
    ℏ \\hbar ℓ \\ell ℘ \\wp ℜ \\Re ℑ \\Im ∠ \\angle △ \\triangle □ \\square ◻ \\square ∴ \\therefore ∵ \\because \
    ∎ \\blacksquare ✓ \\checkmark ¬ \\neg ⊤ \\top ° ^{\\circ} ′ ' ″ '' ‴ ''' ℕ \\mathbb{N} ℤ \\mathbb{Z} \
    ℚ \\mathbb{Q} ℝ \\mathbb{R} ℂ \\mathbb{C} ℙ \\mathbb{P} ℍ \\mathbb{H} ⅆ d ⅇ e ⅈ i ⅉ j % \\% # \\# & \\& _ \\_ \
    $ \\$ \\ \\backslash ~ \\sim ^ \\hat{}";

/// The named entities of MathML beyond the five of XML.
const ENTITIES: &str = "\
    alpha α beta β gamma γ delta δ epsi ϵ epsilon ε epsiv ε varepsilon ε zeta ζ eta η theta θ thetav ϑ vartheta ϑ \
    iota ι kappa κ lambda λ mu μ nu ν xi ξ omicron ο pi π piv ϖ varpi ϖ rho ρ rhov ϱ varrho ϱ sigma σ sigmav ς \
    sigmaf ς varsigma ς tau τ upsi υ upsilon υ phi ϕ phiv φ varphi φ chi χ psi ψ omega ω Gamma Γ Delta Δ Theta Θ \
    Lambda Λ Xi Ξ Pi Π Sigma Σ Upsi Υ Upsilon Υ Phi Φ Psi Ψ Omega Ω InvisibleTimes \u{2062} it \u{2062} \
    ApplyFunction \u{2061} af \u{2061} InvisibleComma \u{2063} ic \u{2063} nbsp \u{a0} NonBreakingSpace \u{a0} \
    thinsp \u{2009} ThinSpace \u{2009} MediumSpace \u{205f} ThickSpace \u{2005} VeryThinSpace \u{200a} \
    ZeroWidthSpace \u{200b} NegativeThinSpace \u{200b} NegativeMediumSpace \u{200b} PlusMinus ± pm ± plusmn ± \
    MinusPlus ∓ mp ∓ mnplus ∓ times × divide ÷ div ÷ sdot ⋅ middot · centerdot · CenterDot · minus − plus + \
    equals = setminus ∖ Backslash ∖ compfn ∘ SmallCircle ∘ bull • bullet • lowast ∗ star ⋆ oplus ⊕ CirclePlus ⊕ \
    otimes ⊗ CircleTimes ⊗ odot ⊙ cap ∩ cup ∪ and ∧ wedge ∧ or ∨ vee ∨ not ¬ dagger † Dagger ‡ le ≤ leq ≤ \
    LessEqual ≤ ge ≥ geq ≥ GreaterEqual ≥ ne ≠ NotEqual ≠ approx ≈ TildeTilde ≈ equiv ≡ Congruent ≡ cong ≅ \
    TildeFullEqual ≅ sim ∼ Tilde ∼ simeq ≃ prop ∝ propto ∝ Proportional ∝ ll ≪ gg ≫ prec ≺ succ ≻ perp ⊥ bottom ⊥ \
    parallel ∥ par ∥ mid ∣ VerticalBar ∣ sub ⊂ subset ⊂ sube ⊆ subseteq ⊆ sup ⊃ supset ⊃ supe ⊇ supseteq ⊇ isin ∈ \
    in ∈ Element ∈ isinv ∈ notin ∉ NotElement ∉ ni ∋ ReverseElement ∋ vdash ⊢ models ⊨ lt < gt > rarr → \
    rightarrow → RightArrow → to → srarr → larr ← leftarrow ← LeftArrow ← harr ↔ leftrightarrow ↔ \
    LeftRightArrow ↔ rArr ⇒ Rightarrow ⇒ Implies ⇒ DoubleRightArrow ⇒ lArr ⇐ Leftarrow ⇐ DoubleLeftArrow ⇐ hArr ⇔ \
    iff ⇔ Leftrightarrow ⇔ DoubleLeftRightArrow ⇔ map ↦ mapsto ↦ RightTeeArrow ↦ uarr ↑ uparrow ↑ darr ↓ \
    downarrow ↓ longrightarrow ⟶ LongRightArrow ⟶ xrarr ⟶ longleftarrow ⟵ xlarr ⟵ Longrightarrow ⟹ xrArr ⟹ \
    rightleftharpoons ⇌ Equilibrium ⇌ sum ∑ Sum ∑ prod ∏ Product ∏ coprod ∐ int ∫ Integral ∫ iint ∬ Int ∬ tint ∭ \
    iiint ∭ conint ∮ oint ∮ ContourIntegral ∮ xcup ⋃ bigcup ⋃ Union ⋃ xcap ⋂ bigcap ⋂ Intersection ⋂ lang ⟨ \
    langle ⟨ LeftAngleBracket ⟨ rang ⟩ rangle ⟩ RightAngleBracket ⟩ lceil ⌈ rceil ⌉ LeftCeiling ⌈ RightCeiling ⌉ \
    lfloor ⌊ rfloor ⌋ LeftFloor ⌊ RightFloor ⌋ Vert ‖ Verbar ‖ DoubleVerticalBar ‖ vert | verbar | lbrace { \
    lcub { rbrace } rcub } lpar ( rpar ) lsqb [ lbrack [ rsqb ] rbrack ] comma , period . colon : semi ; excl ! \
    sol / hellip … mldr … ctdot ⋯ cdots ⋯ ctdots ⋯ vellip ⋮ vdots ⋮ dtdot ⋱ ddots ⋱ forall ∀ ForAll ∀ exist ∃ \
    exists ∃ Exists ∃ nexist ∄ part ∂ partial ∂ PartialD ∂ nabla ∇ Del ∇ infin ∞ infty ∞ empty ∅ emptyset ∅ \
    varnothing ∅ emptyv ∅ aleph ℵ hbar ℏ planck ℏ plankv ℏ ell ℓ Re ℜ real ℜ Im ℑ image ℑ weierp ℘ angle ∠ ang ∠ \
    there4 ∴ therefore ∴ Therefore ∴ because ∵ becaus ∵ Because ∵ deg ° prime ′ Prime ″ tprime ‴ check ✓ \
    checkmark ✓ ndash – mdash — top ⊤ reals ℝ Ropf ℝ naturals ℕ Nopf ℕ integers ℤ Zopf ℤ rationals ℚ Qopf ℚ \
    complexes ℂ Copf ℂ primes ℙ Popf ℙ quaternions ℍ Hopf ℍ DifferentialD ⅆ dd ⅆ ExponentialE ⅇ ee ⅇ \
    exponentiale ⅇ ImaginaryI ⅈ ii ⅈ OverBar ¯ macr ¯ strns ¯ UnderBar _ lowbar _ Hat ^ circ ˆ tilde ˜ \
    DiacriticalTilde ˜ dot ˙ DiacriticalDot ˙ die ¨ Dot ¨ uml ¨ breve ˘ Breve ˘ caron ˇ Hacek ˇ acute ´ \
    DiacriticalAcute ´ grave ` DiacriticalGrave ` OverBrace ⏞ UnderBrace ⏟ OverParenthesis ⏜ UnderParenthesis ⏝ \
    vec \u{20d7}";

fn table(text: &'static str) -> Table {
    // Some values are spaces of other kinds, which do not divide the list.
    let mut words = text.split(' ').filter(|w| !w.is_empty());
    std::iter::from_fn(|| Some((words.next()?, words.next()?))).collect()
}

static OF_SIGNS: LazyLock<Table> = LazyLock::new(|| table(SIGNS));
static OF_ENTITIES: LazyLock<Table> = LazyLock::new(|| table(ENTITIES));

/// The TeX of a sign. One without a command stays as it is.
pub(super) fn sign(sign: &str) -> &str {
    OF_SIGNS.get(sign).copied().unwrap_or(sign)
}

/// Signs that print nothing: the application of a function, the invisible
/// operators and the spaces without width.
pub(super) fn invisible(c: char) -> bool {
    matches!(c, '\u{2061}'..='\u{2064}' | '\u{200b}'..='\u{200d}' | '\u{feff}')
}

/// Names of functions that have a command.
pub(super) fn function(name: &str) -> bool {
    matches!(
        name,
        "sin"
            | "cos"
            | "tan"
            | "cot"
            | "sec"
            | "csc"
            | "sinh"
            | "cosh"
            | "tanh"
            | "coth"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "log"
            | "ln"
            | "lg"
            | "exp"
            | "lim"
            | "liminf"
            | "limsup"
            | "max"
            | "min"
            | "sup"
            | "inf"
            | "det"
            | "arg"
            | "deg"
            | "dim"
            | "gcd"
            | "hom"
            | "ker"
            | "Pr"
    )
}

/// Commands whose scripts TeX puts under and over them by itself.
pub(super) fn takes_limits(tex: &str) -> bool {
    matches!(
        tex.strip_prefix('\\').unwrap_or_default(),
        "sum"
            | "prod"
            | "coprod"
            | "int"
            | "iint"
            | "iiint"
            | "oint"
            | "bigcup"
            | "bigcap"
            | "bigvee"
            | "bigwedge"
            | "bigoplus"
            | "bigotimes"
            | "bigodot"
            | "lim"
            | "liminf"
            | "limsup"
            | "max"
            | "min"
            | "sup"
            | "inf"
            | "det"
            | "gcd"
            | "Pr"
    )
}

pub(super) fn large(token: &str) -> bool {
    matches!(token, "∑" | "∏" | "∐" | "∫" | "∬" | "∭" | "∮" | "⋃" | "⋂" | "⋁" | "⋀" | "⨁" | "⨂" | "⨀")
}

/// The accent that a sign is over one letter, and the one over more.
pub(super) fn over(token: &str) -> Option<[&'static str; 2]> {
    Some(match token {
        "^" | "ˆ" | "\u{302}" => ["\\hat", "\\widehat"],
        "~" | "˜" | "\u{303}" => ["\\tilde", "\\widetilde"],
        "¯" | "‾" | "ˉ" | "\u{304}" => ["\\bar", "\\overline"],
        "―" => ["\\overline"; 2],
        "→" | "\u{20d7}" => ["\\vec", "\\overrightarrow"],
        "⟶" => ["\\overrightarrow"; 2],
        "←" => ["\\overleftarrow"; 2],
        "↔" => ["\\overleftrightarrow"; 2],
        "˙" | "\u{307}" | "." => ["\\dot"; 2],
        "¨" | "\u{308}" => ["\\ddot"; 2],
        "\u{20db}" => ["\\dddot"; 2],
        "˘" => ["\\breve"; 2],
        "ˇ" => ["\\check"; 2],
        "´" => ["\\acute"; 2],
        "`" => ["\\grave"; 2],
        "˚" => ["\\mathring"; 2],
        "⏞" | "︷" => ["\\overbrace"; 2],
        _ => return None,
    })
}

/// The accent that a sign is under a letter.
pub(super) fn under(token: &str) -> Option<&'static str> {
    Some(match token {
        "_" | "¯" | "‾" | "\u{332}" | "―" => "\\underline",
        "⏟" | "︸" => "\\underbrace",
        "→" => "\\underrightarrow",
        "←" => "\\underleftarrow",
        _ => return None,
    })
}

/// An arrow that grows with the words over it.
pub(super) fn arrow(token: &str) -> Option<&'static str> {
    Some(match token {
        "→" | "⟶" => "\\xrightarrow",
        "←" | "⟵" => "\\xleftarrow",
        "⇒" => "\\xRightarrow",
        "⇐" => "\\xLeftarrow",
        "↔" => "\\xleftrightarrow",
        "⇔" => "\\xLeftrightarrow",
        "↦" => "\\xmapsto",
        _ => return None,
    })
}

/// The fence that closes the one that `open` is.
pub(super) fn closing(open: &str) -> Option<&'static str> {
    Some(match open {
        "(" => ")",
        "[" => "]",
        "{" => "}",
        "|" => "|",
        "‖" => "‖",
        "⟨" => "⟩",
        "〈" => "〉",
        "⌊" => "⌋",
        "⌈" => "⌉",
        _ => return None,
    })
}

/// The matrix that a table between two fences is.
pub(super) fn matrix(open: &str, close: &str) -> Option<&'static str> {
    // Two bars on one side alone are one on each, as in 1.x.
    Some(match &*format!("{open}{close}") {
        "()" => "pmatrix",
        "[]" => "bmatrix",
        "{}" => "Bmatrix",
        "||" => "vmatrix",
        "‖‖" => "Vmatrix",
        _ => return None,
    })
}

/// Read the named entities. Those of XML, the numbers and the unknown names
/// are left for the reader of XML.
pub(super) fn entities(xml: &str) -> Cow<'_, str> {
    replace(xml, |name| match name {
        "amp" | "lt" | "gt" | "quot" | "apos" => None,
        _ => OF_ENTITIES.get(name).map(|s| Cow::Borrowed(*s)),
    })
}

/// Read the entities of XML itself.
pub(super) fn decode(text: &str) -> Cow<'_, str> {
    replace(text, |name| {
        let Some(code) = name.strip_prefix('#') else {
            return Some(Cow::Borrowed(match name {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                _ => return None,
            }));
        };
        let (code, radix) = code.strip_prefix('x').map_or((code, 10), |hex| (hex, 16));
        if code.is_empty() || !code.chars().all(|c| c.is_digit(radix)) {
            return None;
        }
        // Half of a pair is no character here. A number beyond Unicode stays
        // as written.
        let n = u32::from_str_radix(code, radix).ok().filter(|n| *n <= 0x10ffff)?;
        Some(Cow::Owned(char::from_u32(n).unwrap_or('\u{fffd}').into()))
    })
}

fn replace<'a>(text: &'a str, value: impl Fn(&str) -> Option<Cow<'static, str>>) -> Cow<'a, str> {
    let mut out = String::new();
    let (mut from, mut at) = (0, 0);
    while let Some(i) = text[at..].find('&') {
        let start = at + i;
        let rest = &text[start + 1..];
        let end = rest.find(|c: char| c != '#' && !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        at = start + 1 + end;
        if rest[end..].starts_with(';')
            && let Some(s) = value(&rest[..end])
        {
            out += &text[from..start];
            out += &s;
            at += 1;
            from = at;
        }
    }
    if from == 0 {
        return text.into();
    }
    (out + &text[from..]).into()
}

/// The letter or digit that a mathematical alphanumeric sign shows, and its
/// variant: `𝐱` is a bold `x`.
pub(super) fn alphanumeric(c: char) -> Option<(char, &'static str)> {
    const LETTERS: [&str; 13] = [
        "bold",
        "italic",
        "bold-italic",
        "script",
        "bold-script",
        "fraktur",
        "double-struck",
        "bold-fraktur",
        "sans-serif",
        "bold-sans-serif",
        "sans-serif-italic",
        "sans-serif-bold-italic",
        "monospace",
    ];
    const DIGITS: [&str; 5] = ["bold", "double-struck", "sans-serif", "bold-sans-serif", "monospace"];
    let n = c as u32;
    if (0x1d7ce..0x1d800).contains(&n) {
        let k = n - 0x1d7ce;
        return Some((char::from(b'0' + (k % 10) as u8), DIGITS[k as usize / 10]));
    }
    let n = n.checked_sub(0x1d400)?;
    let variant = LETTERS.get(n as usize / 52)?;
    let k = (n % 52) as u8;
    Some((char::from(if k < 26 { b'A' + k } else { b'a' + k - 26 }), variant))
}

/// `body` in a variant of MathML: `\mathbf{x}`.
pub(super) fn in_variant(variant: Option<&str>, body: &str) -> String {
    let command = match variant.unwrap_or_default() {
        "normal" => "\\mathrm",
        "bold" => "\\mathbf",
        "italic" => "\\mathit",
        "bold-italic" => "\\boldsymbol",
        "double-struck" => "\\mathbb",
        "script" => "\\mathcal",
        "bold-script" => "\\boldsymbol{\\mathcal",
        "fraktur" => "\\mathfrak",
        "bold-fraktur" => "\\boldsymbol{\\mathfrak",
        "sans-serif" | "sans-serif-italic" => "\\mathsf",
        "bold-sans-serif" | "sans-serif-bold-italic" => "\\boldsymbol{\\mathsf",
        "monospace" => "\\mathtt",
        _ => return body.into(),
    };
    if super::tex::is_command(body) {
        // \mathbf sets Latin letters only, and the other alphabets have none
        // of the signs that are commands.
        match command {
            "\\mathbf" => return format!("\\boldsymbol{{{body}}}"),
            "\\mathrm" | "\\boldsymbol" => (),
            _ => return body.into(),
        }
    }
    let end = if command.contains('{') { "}" } else { "" };
    format!("{command}{{{body}}}{end}")
}
