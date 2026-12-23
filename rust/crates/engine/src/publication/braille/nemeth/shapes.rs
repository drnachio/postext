//! Nemeth shape signs and the spaces at their boundaries.
//! Keep separation local to siblings. A root, fraction or script
//! supplies its own delimiters outside that sequence.
use super::{Node, Writer, alone, relation};

pub(super) fn shape(n: &Node) -> Option<&'static str> {
    match (n.name(), n.text()) {
        ("mi", "◻") => Some("$4"),
        ("mi", "◼") => Some("$_4"),
        _ => None,
    }
}

pub(super) fn is_shape(n: &Node) -> bool {
    shape(n).is_some()
        || (matches!(n.name(), "msub" | "msup" | "msubsup")
            && n.children().first().is_some_and(|base| shape(alone(base)).is_some()))
}

fn compares(n: &Node) -> bool {
    n.name() == "mo" && n.text() != ":" && relation(n.text()).is_some()
}

impl Writer {
    pub(super) fn draw_shape(&mut self, n: &Node, before: Option<&Node>, after: Option<&Node>) -> Option<()> {
        if let Some(prev) = before
            && !is_shape(prev)
            && prev.name() != "mtext"
            && !matches!(prev.text(), "(" | "[" | "{" | "⟨" | "|" | ":" | ".")
            && !compares(prev)
        {
            self.space();
        }
        let adjacent = after.is_some_and(|s| is_shape(s) || compares(s));
        if let Some(sign) = shape(n) {
            self.out.push_str(sign);
        } else {
            self.script(n, !adjacent)?;
        }
        // Punctuation following an isolated item in a list uses
        // ordinary literary spacing. Within a mathematical phrase a
        // shape and subsequent punctuation are separate tokens.
        let isolated = before.is_none_or(|prev| matches!(prev.text(), "," | ";" | ":" | "." | "(" | "[" | "{" | "⟨"));
        if let Some(next) = after
            && !(isolated && matches!(next.text(), "," | ";" | ":" | "." | "?"))
            && !adjacent
            && !matches!(next.text(), ")" | "]" | "}" | "⟩" | "⁡")
        {
            self.space();
        }
        Some(())
    }

    /// Comparison signs touch a shape. Punctuation next to a shape
    /// uses the mathematical punctuation signs in this context.
    pub(super) fn shape_operator(&mut self, text: &str, left: bool, right: bool) -> bool {
        if left && !self.out.ends_with(' ') && matches!(text, "," | ";" | ":" | "." | "?") {
            if text == ":" {
                self.out.push_str("_3");
                return true;
            }
            return false;
        }
        if left {
            let code = match text {
                ":" => "3",
                "," => ", ",
                ";" => "2 ",
                "." => "4",
                "?" => "=",
                _ => "",
            };
            if !code.is_empty() {
                self.out.push_str(code);
                return true;
            }
        }
        if right && matches!(text, ":" | ".") {
            self.out.push_str(if text == ":" { "_3" } else { ".\"" });
            return true;
        }
        if let Some(sign) = relation(text) {
            if !left {
                self.space();
            }
            self.out.push_str(&self.scripts);
            self.out.push_str(sign);
            if !right {
                self.space();
            }
            return true;
        }
        false
    }
}
