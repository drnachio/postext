//! Words, abbreviations of measurement and typeforms.
use super::{Last, Node, Writer, function, relation, sign, signs};

fn operation(c: char) -> bool {
    matches!(c, '+' | '−' | '±' | '∓' | '×' | '÷' | '⋅' | '·' | '∙' | '•' | '∗')
}

/// A digit or sign of its own above or below the line.
fn small(c: char) -> Option<(char, char)> {
    let (side, i) = match c {
        '¹' => ('^', 1),
        '²' => ('^', 2),
        '³' => ('^', 3),
        '⁰' | '⁴'..='⁻' => ('^', c as usize - '⁰' as usize),
        '₀'..='₋' => (';', c as usize - '₀' as usize),
        _ => return None,
    };
    Some((side, char::from(b"0123456789+-"[i])))
}
/// The indicators of 7.2 for a face of the print.
pub(super) fn typeform(variant: &str) -> Option<&'static str> {
    Some(match variant {
        "sans-serif" => ",.",
        "-tex-mathit" | "italic" => ".",
        "bold" => "_",
        "-tex-calligraphic" | "script" => "@",
        "double-struck" => ",_",
        _ => return None,
    })
}

impl Writer {
    /// One sign, wherever it is in the tree. `valued` tells that a number
    /// follows it.
    pub fn symbol(&mut self, c: char, valued: bool) -> Option<()> {
        match c {
            ',' => self.comma(),
            ';' => {
                self.punctuate("2");
                self.space();
            }
            '.' => self.punctuate("4"),
            '…' | '⋯' => self.ellipsis("'''"),
            '⋮' => self.ellipsis("%''"),
            '⋱' => self.ellipsis(";''"),
            '½' => self.vulgar("1/2"),
            '⅓' => self.vulgar("1/3"),
            '⅔' => self.vulgar("2/3"),
            '¼' => self.vulgar("1/4"),
            '¾' => self.vulgar("3/4"),
            '“' | '„' | '«' => self.quote(),
            '”' | '»' => self.punctuate("0"),
            '°' => self.degree(),
            '(' | '[' | '{' | '⟨' | '⌊' | '⌈' => self.open(sign(c)?, false),
            ')' | ']' | '}' | '⟩' | '⌋' | '⌉' => self.close(sign(c)?),
            '/' | '-' => self.operate(c, valued)?,
            _ if operation(c) => self.operate(c, valued)?,
            _ => {
                if let Some((side, cell)) = small(c) {
                    self.raised(side, cell)
                } else if let Some(sign) = relation(c.encode_utf8(&mut [0; 4])) {
                    self.relate(sign)
                } else if c.is_alphabetic() {
                    self.operand();
                    self.reach();
                    signs::letter(c, &mut self.out)?;
                    self.last = Last::Letter;
                    self.thin = false;
                } else {
                    self.put(sign(c)?)
                }
            }
        }
        Some(())
    }

    pub fn text(&mut self, s: &str) -> Option<()> {
        let c: Vec<char> = s.chars().collect();
        let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
        let mut i = 0;
        while i < c.len() {
            let start = i;
            let ch = c[i];
            i += 1;
            if ch.is_whitespace() {
                while c.get(i).is_some_and(|c| c.is_whitespace()) {
                    i += 1
                }
                // Signs of operation are unspaced (20.1.2).
                if !c.get(i).copied().is_some_and(operation) {
                    self.space()
                }
            } else if digit(start) || (ch == '.' && digit(i)) {
                while digit(i) || (matches!(c.get(i), Some('.' | ',')) && digit(i + 1)) {
                    i += 1
                }
                self.number(&c[start..i].iter().collect::<String>())?;
            } else if ch.is_alphabetic() {
                while c.get(i).is_some_and(|c| c.is_alphabetic()) {
                    i += 1
                }
                self.word(&c[start..i], true)?;
                if self.last == Last::Function && i < c.len() {
                    self.pause()
                }
            } else {
                if operation(ch) {
                    while c.get(i).is_some_and(|c| c.is_whitespace()) {
                        i += 1
                    }
                }
                let word = matches!(self.last, Last::Word | Last::Unit);
                let before = start.checked_sub(1).map(|p| c[p]);
                match ch {
                    ':' => self.punctuate("3"),
                    // After a word they are not signs of omission or factorial.
                    '?' if word => self.punctuate("8"),
                    '!' if word => self.punctuate("6"),
                    '"' if before.is_none_or(|c| c.is_whitespace() || c == '(') => self.quote(),
                    '"' => self.punctuate("0"),
                    _ => self.symbol(ch, digit(i))?,
                }
            }
        }
        Some(())
    }

    /// A word of the print. After a quantity it is an abbreviation, with a
    /// space on both sides (10.6.1).
    fn word(&mut self, letters: &[char], upright: bool) -> Option<()> {
        let name: String = letters.iter().collect();
        // Minutes and seconds share their names with two functions.
        let time = matches!(&*name, "min" | "sec") && matches!(self.last, Last::Number | Last::Unit | Last::Link);
        if function(&name) && !time {
            self.operand();
            self.write(letters)?;
            self.last = Last::Function;
            return Some(());
        }
        let apart = self.thin || self.out.ends_with(' ');
        let ordinal = !apart && matches!(&*name, "st" | "nd" | "rd" | "th");
        let unit = match self.last {
            Last::Number => !ordinal,
            Last::Close => upright,
            Last::Unit | Last::Link => true,
            _ => false,
        };
        // Units printed without a space stay together (10.6.2).
        if unit && self.last != Last::Link && (self.last != Last::Unit || apart) {
            self.space()
        }
        if unit && letters.len() == 1 && letters[0].is_ascii() && (apart || self.last != Last::Unit) {
            self.put(";") // An abbreviation of one letter (10.3).
        }
        self.write(letters)?;
        self.last = match letters {
            _ if unit => Last::Unit,
            [_] => Last::Letter,
            _ => Last::Word,
        };
        Some(())
    }
    fn write(&mut self, letters: &[char]) -> Option<()> {
        self.reach();
        for &c in letters {
            signs::letter(c, &mut self.out)?
        }
        self.thin = false;
        Some(())
    }

    pub fn identifier(&mut self, node: &Node) -> Option<()> {
        let text = node.text();
        let letters: Vec<char> = text.chars().collect();
        let variant = node.attribute("mathvariant").unwrap_or_default();
        if letters.is_empty() {
            return Some(());
        }
        let one = letters.len() == 1;
        // A typeform indicator affects the next letter only (7.2.1), or
        // one word in italic or bold type (7.3.2).
        let (prefix, word) = match variant {
            "" | "normal" => {
                if let [c] = letters[..]
                    && !c.is_alphabetic()
                {
                    return self.symbol(c, false);
                }
                // The differential, e and i are not abbreviations.
                let apart = self.thin || self.out.ends_with(' ');
                let measure = !self.chemical && (self.last == Last::Link || (self.last == Last::Number && apart));
                if measure && (!one || (variant == "normal" && !matches!(text, "d" | "e" | "i"))) || function(text) {
                    return self.word(&letters, false);
                }
                if one {
                    return self.symbol(letters[0], false);
                }
                self.operand();
                if !self.chemical && letters.iter().all(char::is_ascii_uppercase) {
                    self.put(",,");
                    self.out.push_str(text);
                } else {
                    self.write(&letters)?
                }
                self.last = if self.chemical { Last::Letter } else { Last::Other };
                return Some(());
            }
            "fraktur" => ("_", false),
            // One letter in italic type is an ordinary variable.
            "-tex-mathit" if one => return self.symbol(letters[0], false),
            _ => (typeform(variant)?, matches!(variant, "-tex-mathit" | "italic" | "bold")),
        };
        self.operand();
        self.reach();
        for (i, &c) in letters.iter().enumerate() {
            if i == 0 || !word {
                self.out.push_str(prefix);
                if c.is_ascii_alphabetic() && variant != "fraktur" && (one || !word) {
                    self.out.push(';')
                }
            }
            if !c.is_alphabetic() || (!c.is_ascii() && variant != "bold") {
                return None;
            }
            signs::letter(c, &mut self.out)?;
        }
        self.last = if one { Last::Letter } else { Last::Other };
        self.thin = false;
        Some(())
    }
}
