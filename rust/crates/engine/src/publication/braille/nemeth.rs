//! Structural Nemeth transcription. Keep the intermediate six-dot notation
//! readable as Braille ASCII. Never emit a partial or unrecognised symbol.
use super::unicode;
use crate::{
    Error, Result,
    math::{Formula, Node},
};
use unicode_normalization::char::decompose_canonical;

/// Transcribe an already parsed expression without surrounding literary
/// switch indicators. Unsupported notation returns an error. The caller
/// can then offer the original TeX to a transcriber.
pub fn nemeth(expression: &Formula) -> Result<String> {
    let mut w = Writer::default();
    if w.visit(expression.root(), false).is_none()
        || w.out.trim().is_empty()
        || !w.out.bytes().all(|c| (b' '..=b'_').contains(&c))
    {
        return Err(Error::Unsupported("Nemeth expression".into()));
    }
    Ok(unicode(w.out.trim_end()))
}
pub(super) fn transcribe(tex: &str) -> Option<String> {
    nemeth(&Formula::parse(tex, false).ok()?).ok()
}

fn relation(s: &str) -> Option<&'static str> {
    Some(match s {
        "=" => ".K",
        "≅" => "@:.K",
        "⇔" => "$[[33OO",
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
        "∝" => ";2",
        "∈" => "@E",
        "∉" => "/@E",
        "→" => "$O",
        "⇒" => "$33OO",
        "↔" => "$[33O",
        "⊂" => "_\"K",
        "…" | "⋯" => "'''",
        _ => return None,
    })
}
fn sign(c: char) -> Option<&'static str> {
    Some(match c {
        'α' => ".A",
        'β' => ".B",
        'γ' => ".G",
        'δ' => ".D",
        'ε' | 'ϵ' => ".E",
        'ζ' => ".Z",
        'η' => ".:",
        'θ' => ".?",
        'ϑ' => ".@?",
        'ι' => ".I",
        'κ' => ".K",
        'λ' => ".L",
        'μ' => ".M",
        'ν' => ".N",
        'ξ' => ".X",
        'ο' => ".O",
        'π' | 'ϖ' => ".P",
        'ρ' => ".R",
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
        'Π' => ".,P",
        'Σ' | '∑' => ".,S",
        'Υ' => ".,U",
        'Φ' => ".,F",
        'Ψ' => ".,Y",
        'Ω' => ".,W",
        '∞' => ",=",
        '∂' => "@D",
        '∇' => ".$",
        '∫' => "!",
        '∀' => "@&",
        '−' | '-' => "-",
        '+' => "+",
        '±' => "+-",
        '×' => "@*",
        '÷' => "./",
        '∗' => "@#",
        '⋅' | '·' => "*",
        '/' => "_/",
        '∘' => ".*",
        '⊙' => "$C_$*]",
        '⊗' => "$C_$@*]",
        '∩' => ".%",
        '∪' => ".+",
        '∣' | '|' => "\\",
        '∥' => "$L",
        '⊥' => "$P",
        '′' | '\'' => "'",
        '(' => "(",
        ')' => ")",
        '[' => "@(",
        ']' => "@)",
        '⟨' => "..(",
        '⟩' => "..)",
        '{' => ".(",
        '}' => ".)",
        '.' => ".",
        ',' => ",",
        ';' => "_2",
        '!' => "&",
        '°' => "^.*",
        '…' => "'''",
        '–' => "--",
        '⇌' => "$33@O$@[33",
        '\\' => "_*",
        '=' => ".K",
        ':' => "3",
        '%' => "@0",
        '$' => "@S",
        '?' => "8",
        _ => return None,
    })
}
fn function(s: &str) -> bool {
    matches!(s, "cos" | "sin" | "tan" | "log" | "ln" | "exp" | "max" | "min" | "cot")
}
fn alone(mut node: &Node) -> &Node {
    while node.name() == "mrow" && node.children().len() == 1 {
        node = &node.children()[0]
    }
    node
}
mod shapes;
use shapes::{is_shape, shape};
fn next_is_boundary(n: &Node) -> bool {
    let n = alone(n);
    n.name() == "mo" && (matches!(n.text(), "," | ";" | "⁡" | "." | "∣") || relation(n.text()).is_some())
}
fn nested_fraction(n: &Node) -> usize {
    let add = usize::from(n.name() == "mfrac");
    add + n.children().iter().map(nested_fraction).max().unwrap_or_default()
}

#[derive(Default)]
struct Writer {
    out: String,
    scripts: String,
    roots: usize,
    fenced: usize,
    fractions: usize,
}
impl Writer {
    fn space(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with(' ') {
            self.out.push(' ')
        }
    }
    fn text(&mut self, s: &str) -> Option<()> {
        for c in s.chars() {
            if c.is_whitespace() {
                self.space()
            } else if c.is_ascii_uppercase() {
                self.out.push(',');
                self.out.push(c)
            } else if c.is_ascii_alphanumeric() {
                self.out.push(c.to_ascii_uppercase())
            } else {
                if let Some(sign) = sign(c) {
                    self.out.push_str(sign);
                } else {
                    let mut ascii = None;
                    decompose_canonical(c, |ch| {
                        if ch.is_ascii_alphabetic() {
                            ascii = Some(ch)
                        }
                    });
                    let letter = ascii?;
                    if letter.is_ascii_uppercase() {
                        self.out.push(',')
                    }
                    self.out.push('@');
                    self.out.push(letter.to_ascii_uppercase());
                }
            }
        }
        Some(())
    }
    fn sequence(&mut self, children: &[Node], back: bool) -> Option<()> {
        // Within a punctuated expression a compound left hand side returns
        // to the baseline before its comparison sign. A single operand
        // at the same level is terminated by the comparison space.
        let punctuated = children.iter().map(alone).any(|n| match n.name() {
            "mo" => matches!(n.text(), "," | ";" | "."),
            "mtext" => n.text().contains(char::is_whitespace) || n.text().starts_with('\\'),
            _ => false,
        });
        let mut in_bars = false;
        let mut operand = false;
        let mut previous = None;
        let mut i = 0;
        while i < children.len() {
            // An open brace followed by an array denotes a system.
            if let [open, table, ..] = &children[i..]
                && open.name() == "mo"
                && open.text() == "{"
                && table.name() == "mtable"
                && open.attribute("fence") == Some("false")
            {
                if table.children().iter().all(|row| row.children().len() == 1) {
                    self.table(table, "", "")?;
                    self.out.push('"')
                } else {
                    self.table(table, ".,(", "")?;
                }
                i += 2;
                previous = Some("mtable");
                continue;
            }
            let n = &children[i];
            i += 1;
            let single = alone(n);
            let next = children.get(i).map(alone);
            let close = next.is_some_and(|n| matches!(n.text(), ")" | "]" | "}" | "⟩"));
            let unit_power =
                single.name() == "msup" && single.children().first().is_some_and(|base| alone(base).name() == "mtext");
            let more = next.map_or(back, |next| {
                if next.name() == "mo" && relation(next.text()).is_some() {
                    return punctuated && operand && matches!(single.name(), "msub" | "msup" | "msubsup");
                }
                if close
                    && (self.fenced == 0
                        || self.roots > 0
                        || (unit_power && children.get(i + 1).is_none_or(next_is_boundary)))
                {
                    return false;
                }
                !next_is_boundary(next) && !is_shape(next)
            });
            if is_shape(single) {
                let before = i.checked_sub(2).map(|p| alone(&children[p]));
                self.draw_shape(single, before, next)?;
                previous = Some("shape");
                operand = true;
                continue;
            }
            if single.name() == "mo" {
                let left = previous == Some("shape");
                let right = next.is_some_and(is_shape);
                if (left || right) && self.shape_operator(single.text(), left, right) {
                    if left && single.text() == ":" && next.is_some_and(|n| n.name() == "mn") {
                        self.out.push('#');
                    }
                    previous = Some("mo");
                    operand = false;
                    continue;
                }
            }
            if single.name() == "mo" && single.text() == "|" {
                in_bars = !in_bars;
            }
            if single.name() != "mstyle" {
                operand = !next_is_boundary(single) && !matches!(single.text(), "(" | "[" | "{" | "|");
            }
            if single.name() == "mo"
                && single.text() == ":"
                && next.is_some_and(|s| s.name() == "mn")
                && (previous != Some("mn") || i > 2)
            {
                self.out.push_str("_3#");
                previous = Some("mo");
                continue;
            }
            if single.name() == "mo" && single.text() == "." {
                if children.get(i..i + 2).is_some_and(|s| s.iter().all(|n| n.name() == "mo" && n.text() == ".")) {
                    self.space();
                    self.out.push_str("'''");
                    self.space();
                    i += 2;
                } else {
                    self.out.push_str("_4")
                }
                previous = Some("mo");
                continue;
            }
            if single.name() == "mstyle"
                && let [space] = single.children()
                && space.name() == "mspace"
                && !matches!(space.attribute("width"), Some("1em" | "2em"))
            {
                if previous == Some("mn") && next.is_some_and(|n| n.name() == "mn") {
                    self.space();
                    self.text(next?.text())?;
                    i += 1;
                }
                continue;
            }
            if single.name() == "mtext"
                && previous == Some("mn")
                && single.text().len() > 1
                && single.text().bytes().all(|b| b.is_ascii_alphabetic())
                && !function(single.text())
                && (close || next.is_none_or(|n| matches!(n.text(), "," | "." | ";")))
            {
                self.out.push_str("@*");
            }
            if single.name() == "mo" && matches!(single.text(), "," | ")" | "]" | "}") && self.out.ends_with("''' ") {
                self.out.pop();
            }
            if single.name() == "mn" && previous == Some("mi") {
                self.out.push('"');
            }
            if single.name() == "mn"
                && (previous == Some("mtext")
                    && !self.out.ends_with("@S")
                    && self.out.ends_with(|c: char| c.is_ascii_alphabetic())
                    || (self.out.ends_with('(') || self.out.ends_with("(-"))
                        && children[i..].iter().map(alone).find(|n| n.name() != "mstyle").is_some_and(|n| {
                            n.name() == "mtext" && (n.text() == "°" || n.text().starts_with(char::is_whitespace))
                        })
                    || self.out.ends_with("^.*-")
                    || i == 1
                        && !self.scripts.is_empty()
                        && next.is_some_and(|n| n.text() == ",")
                        && !self.out.ends_with(")^")
                    || self.fenced > 0
                        && self.out.ends_with(' ')
                        && !self.out.ends_with(", ")
                        && self.fractions == 0
                        && self.roots == 0)
            {
                self.out.push('#')
            }
            if in_bars && self.out.ends_with(", ") && single.name() == "mn" {
                self.text(single.text())?;
                previous = Some("mn");
                continue;
            }
            if next.is_some_and(|n| n.text() == ".") && single.name() == "msqrt" {
                self.radical(single, true)?;
                previous = Some(single.name());
                continue;
            }
            let function_mode = single.name() == "mtext" && function(single.text());
            if function_mode && next.is_none_or(|n| n.name() == "mo" && !matches!(n.text(), "(" | "[" | "{")) {
                self.visit(n, false)?;
            } else {
                self.visit(n, more)?;
            }
            if single.name() == "mtext"
                && single.text() == "sen"
                && children[i..].iter().map(alone).find(|n| n.name() != "mstyle").is_some_and(|n| n.text() == "(")
            {
                self.space();
            }
            previous = Some(single.name());
        }
        Some(())
    }
    fn visit(&mut self, node: &Node, back: bool) -> Option<()> {
        let text = node.text();
        let children = node.children();
        if let Some(sign) = shape(node) {
            self.out.push_str(sign);
            return Some(());
        }
        match node.name() {
            "mrow"
                if children.len() == 3
                    && children[1].name() == "mtable"
                    && children[0].name() == "mo"
                    && children[2].name() == "mo"
                    && children[0].attribute("fence") != Some("false") =>
            {
                let (left, right) = match (children[0].text(), children[2].text()) {
                    ("{", "") => (".,(", ""),
                    ("(", ")") => (",(", ",)"),
                    ("[", "]") => ("@,(", "@,)"),
                    _ => return None,
                };
                self.table(&children[1], left, right)?;
            }
            "mrow" | "mstyle" | "mtd" | "mpadded" => self.sequence(children, back)?,
            "mphantom" => (),
            "mspace" => {
                if matches!(node.attribute("width"), Some("1em" | "2em")) {
                    self.out.push(' ')
                }
            }
            "mn" => {
                let at_start =
                    self.out.is_empty() || self.out.ends_with(' ') || self.out == "-" || self.out.ends_with(" -");
                if at_start && self.fenced == 0 && self.roots == 0 && self.fractions == 0 {
                    self.out.push('#')
                }
                self.text(text)?;
            }
            "mo" => {
                if let Some(rel) = relation(text) {
                    self.space();
                    self.out.push_str(&self.scripts);
                    self.out.push_str(rel);
                    self.space();
                } else if matches!(text, "⁡" | "," | ";") {
                    if text != "⁡" {
                        self.text(text)?
                    }
                    self.space();
                } else if node.attribute("movablelimits") == Some("true") {
                    self.text(text)?;
                    if back {
                        self.space()
                    }
                } else {
                    match text {
                        "(" | "[" | "{" | "⟨" => self.fenced += 1,
                        ")" | "]" | "}" | "⟩" => self.fenced = self.fenced.saturating_sub(1),
                        _ => (),
                    }
                    self.text(text)?;
                }
            }
            "mi" | "mtext" => {
                // Rule 6.2 distinguishes German letters from English
                // letters in a different typeform (Rule 7.2.1).
                if node.name() == "mi"
                    && let Some(v @ ("-tex-mathit" | "sans-serif" | "fraktur")) = node.attribute("mathvariant")
                {
                    let prefix = match v {
                        "fraktur" => "_",
                        "sans-serif" => ",.;",
                        _ => ".;",
                    };
                    for c in text.chars() {
                        if !c.is_ascii_alphabetic() {
                            return None;
                        }
                        self.out.push_str(prefix);
                        self.text(c.encode_utf8(&mut [0; 4]))?;
                    }
                    return Some(());
                }
                if let Some(variant) = node.attribute("mathvariant") {
                    match variant {
                        "normal" => (),
                        "bold" => self.out.push('_'),
                        "-tex-calligraphic" | "double-struck" | "script" => self.out.push('@'),
                        _ => return None,
                    }
                    if variant != "normal" && text.len() == 1 {
                        self.out.push(';')
                    }
                }
                if node.name() == "mi"
                    && text.len() > 1
                    && text.bytes().all(|b| b.is_ascii_uppercase())
                    && node.attribute("mathvariant").is_none()
                {
                    self.out.push_str(",,");
                    self.out.push_str(text);
                } else if node.name() == "mtext" {
                    for c in text.chars() {
                        if c == '.' {
                            self.out.push('4')
                        } else if c == '\u{a0}' {
                            self.out.push(' ')
                        } else {
                            self.text(c.encode_utf8(&mut [0; 4]))?
                        }
                    }
                    if back && function(text) {
                        self.space()
                    }
                } else {
                    self.text(text)?
                }
            }
            // The TeX limit override affects visual placement. The
            // transcription still follows the operator and its arguments.
            "msup" | "msub" if matches!(children[0].text(), "∫" | "∑") => self.modified(node)?,
            "msubsup" if children[0].text() == "∑" => self.modified(node)?,
            "munderover" if children[0].text() == "∫" => self.script(node, back)?,
            "msup" | "msub" | "msubsup" => self.script(node, back)?,
            "msqrt" | "mroot" => self.radical(node, false)?,
            "mfrac" => {
                if node.attribute("linethickness") == Some("0") {
                    // The native grammar creates a barless fraction
                    // only for a binomial inside its own parentheses.
                    self.visit(&children[0], true)?;
                    self.out.push('%');
                    self.visit(&children[1], false)?;
                    return Some(());
                }
                self.fractions += 1;
                let prefix = ",".repeat(nested_fraction(node) - 1);
                self.out.push_str(&prefix);
                self.out.push('?');
                self.visit(&children[0], true)?;
                self.out.push_str(&prefix);
                self.out.push('/');
                if back || (self.fenced > 0 && self.roots == 0) {
                    self.visit(&children[1], true)?
                } else {
                    self.body(std::slice::from_ref(&children[1]))?;
                }
                self.out.push_str(&prefix);
                self.out.push('#');
                self.fractions -= 1;
            }
            "mover" | "munder" | "munderover" => self.modified(node)?,
            "mtable" => self.table(node, "", "")?,
            "menclose" if node.attribute("notation") == Some("updiagonalstrike") => {
                self.out.push('[');
                self.sequence(children, true)?;
                self.out.push(']');
            }
            _ => return None,
        }
        Some(())
    }
    fn radical(&mut self, node: &Node, ends_sentence: bool) -> Option<()> {
        let children = node.children();
        let indicator = ".".repeat(self.roots);
        self.roots += 1;
        if node.name() == "mroot" {
            self.out.push('<');
            self.visit(&children[1], true)?;
        }
        self.out.push_str(&indicator);
        self.out.push('>');
        if ends_sentence {
            self.sequence(children, false)?
        } else if node.name() == "msqrt" {
            self.body(children)?
        } else {
            self.body(std::slice::from_ref(&children[0]))?
        }
        self.out.push_str(&indicator);
        self.out.push(']');
        self.roots -= 1;
        Some(())
    }
    // An unraised subscript can end directly at a fraction or radical
    // terminator. Superscripts return to the baseline before that sign.
    fn body(&mut self, children: &[Node]) -> Option<()> {
        fn ends_in_subscript(n: &Node) -> bool {
            n.name() == "msub" || (n.name() == "mrow" && n.children().last().is_some_and(ends_in_subscript))
        }
        self.sequence(children, !children.last().is_some_and(ends_in_subscript))
    }
    fn script(&mut self, node: &Node, back: bool) -> Option<()> {
        let children = node.children();
        let base = &children[0];
        let under = node.name() != "msup";
        let over = node.name() != "msub";
        self.visit(base, false)?;
        let mut raised = false;
        if under {
            let lower = alone(&children[1]);
            if alone(base).name() == "mi"
                && shape(alone(base)).is_none()
                && alone(base).text().chars().count() == 1
                && lower.name() == "mn"
                && lower.text().bytes().all(|b| b.is_ascii_digit())
            {
                self.out.push_str(lower.text());
            } else {
                self.scripts.push(';');
                self.out.push_str(&self.scripts);
                self.visit(&children[1], false)?;
                self.scripts.pop();
                raised = true;
            }
        }
        if over {
            let upper = children.last()?;
            let unit = alone(base).name() == "mtext"
                || (base.name() == "mrow"
                    && matches!(base.children(),[space,last] if space.name()=="mstyle" && last.name()=="mtext"));
            if !back && unit && alone(upper).name() == "mn" {
                self.out.push_str("@]");
                self.visit(upper, false)?;
                self.out.push('"');
                return Some(());
            }
            if upper.name() == "mo" && upper.text().starts_with('′') {
                self.text(upper.text())?;
            } else {
                self.scripts.push('^');
                self.out.push_str(&self.scripts);
                self.visit(upper, back)?;
                self.scripts.pop();
                raised = true;
            }
        }
        if raised && (back || base.text() == "∫") {
            if self.scripts.is_empty() { self.out.push('"') } else { self.out.push_str(&self.scripts) }
        }
        Some(())
    }
    fn modified(&mut self, node: &Node) -> Option<()> {
        let children = node.children();
        let base = &children[0];
        let mark = children.last()?;
        if mark.name() == "mo" && mark.text() == "¯" {
            self.visit(base, false)?;
            self.out.push(':');
            return Some(());
        }
        if node.name() == "munder" && base.name() == "mover" {
            self.out.push('"');
            self.visit(base, false)?;
            if self.out.ends_with(']') {
                self.out.pop();
            }
            self.out.push('%');
            self.visit(mark, false)?;
            self.out.push(']');
            return Some(());
        }
        self.out.push('"');
        if base.name() == "mn" {
            self.out.push('#')
        }
        let func = base.attribute("movablelimits") == Some("true");
        if func {
            self.text(base.text())?
        } else {
            self.visit(base, false)?
        }
        if !matches!(node.name(), "mover" | "msup") {
            self.out.push('%');
            match children[1].text() {
                "⏟" => self.out.push_str("<.)"),
                "―" => self.out.push_str("----"),
                _ => self.visit(&children[1], false)?,
            }
        }
        if !matches!(node.name(), "munder" | "msub") {
            self.out.push('<');
            if mark.name() == "mo" {
                match mark.text() {
                    "→" => self.out.push_str("$O"),
                    "^" => self.out.push_str("_<"),
                    "˙" => self.out.push('*'),
                    "―" => self.out.push_str("----"),
                    "¨" => self.out.push_str("**"),
                    "~" if mark.attribute("stretchy") == Some("false") => self.out.push_str("@:"),
                    "~" => self.out.push_str("@,:"),
                    "ˇ" => self.out.push_str("_%"),
                    _ => self.visit(mark, false)?,
                }
            } else {
                self.visit(mark, false)?
            }
        }
        self.out.push(']');
        if func {
            self.space()
        }
        Some(())
    }
    fn table(&mut self, node: &Node, left: &str, right: &str) -> Option<()> {
        for (r, row) in node.children().iter().enumerate() {
            self.space();
            self.out.push_str(left);
            for (i, cell) in row.children().iter().enumerate() {
                if i != 0 {
                    self.space()
                }
                if cell.children().is_empty() {
                    self.out.push_str("  ");
                } else {
                    self.visit(
                        cell,
                        i + 1 < row.children().len() || r + 1 < node.children().len() || !right.is_empty(),
                    )?;
                }
            }
            self.out.push_str(right)
        }
        if left == ".,(" {
            self.out.push('"')
        }
        Some(())
    }
}
