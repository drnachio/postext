use super::{Item, Paragraph, Role, Targets, Walk, WordDocument};
use crate::utf16::Utf16 as _;

/// Limit by UTF-16 units without manufacturing an unpaired surrogate.
pub(super) fn sample(text: &str) -> String {
    let mut s = String::new();
    let mut len = 0;
    for word in text.split_whitespace() {
        let separator = (!s.is_empty()).then_some(' ');
        for c in separator.into_iter().chain(word.chars()) {
            len += c.len_utf16();
            if len > 72 {
                while s.utf16_len() > 71 || s.ends_with(' ') {
                    s.pop();
                }
                s.push('…');
                return s;
            }
            s.push(c);
        }
    }
    s
}

fn ordinary(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "normal"
            | "default"
            | "standard"
            | "body text"
            | "text body"
            | "list paragraph"
            | "no spacing"
            | "normal (web)"
            | "plain text"
            | "default paragraph font"
    ) || lower.strip_prefix("body text ").is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
}

fn numbered(text: &str) -> bool {
    let s = text.trim_start();
    if let Some(tail) = s.strip_prefix(['•', '·', '▪', '◦', '‣', '●', '○', '■', '□', '–', '—', '-'])
    {
        return tail.starts_with(char::is_whitespace);
    }
    let s = s.strip_prefix('(').unwrap_or(s);
    let len = if s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        1
    } else {
        s.bytes().take(4).take_while(u8::is_ascii_digit).count()
    };
    (1..=3).contains(&len) && s[len..].strip_prefix(['.', ')']).is_some_and(|s| s.starts_with(char::is_whitespace))
}
impl<'a> Walk<'a> {
    pub(super) fn body(&mut self, doc: &'a WordDocument, rules: &Targets<'_>, p: &'a Paragraph, id: &'a str) {
        let mut text = String::new();
        let mut pages = usize::from(p.page_before);
        let mut breaks = 0;
        let mut manual = p.manual;
        let (mut object, mut tab, mut boxed, mut hidden) = (false, false, false, false);
        let (mut written, mut bold) = (false, true);
        for item in &p.items {
            match item {
                Item::Text(s, f) | Item::Hidden(s, f) => {
                    manual |= f.manual;
                    hidden |= matches!(item, Item::Hidden(..));
                    text.push_str(s);
                    if !s.trim().is_empty() {
                        written = true;
                        bold &= f.bold;
                    }
                }
                Item::Equation(tex, _) => {
                    object = true;
                    text.push_str(tex);
                }
                Item::Picture(_) => object = true,
                Item::Box(b) => boxed |= !b.is_empty(),
                Item::Tab => {
                    tab = true;
                    text.push(' ');
                }
                Item::Page => {
                    pages += 1;
                    text.push(' ');
                }
                Item::Break => {
                    breaks += 1;
                    text.push(' ');
                }
                Item::Note(_) => {}
            }
        }
        let trimmed = text.trim();
        if trimmed.is_empty() && !object {
            if pages == 0 {
                self.note("emptyParagraphs", 1, "");
            }
            return;
        }
        let name = doc.styles.get(id).map_or(if id.is_empty() { "Normal" } else { id }, |s| s.name.as_str());
        self.paras.record(name, &text);
        if trimmed.is_empty() {
            return;
        }
        self.paragraphs += 1;
        self.styled += usize::from(id != doc.default_style && !id.is_empty() && !ordinary(name));
        let ex = sample(&text);
        let list = p
            .list
            .as_ref()
            .or_else(|| doc.chain(&p.style).take(12).find_map(|s| s.list.as_ref()))
            .is_some_and(|(id, _)| id != "0");
        if manual {
            self.note("directFormatting", 1, &ex);
        }
        if !list
            && bold
            && written
            && !trimmed.ends_with(['.', ':', ';', ','])
            && trimmed.encode_utf16().take(121).count() <= 120
            && rules.role(p) == Role::Body
        {
            self.note("manualHeadings", 1, &ex);
        }
        self.note("lineBreaks", breaks, &ex);
        self.note("pageBreaks", pages, &ex);
        if !list && numbered(&text) {
            self.note("typedNumbering", 1, &ex);
        }
        if tab || text.contains("  ") || text.starts_with(char::is_whitespace) {
            self.note("spacing", 1, &ex);
        }
        if hidden {
            self.note("hiddenText", 1, &ex);
        }
        if boxed {
            self.note("textBoxes", 1, &ex);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_samples_and_numbering() {
        assert_eq!(sample(" A \t B \n C "), "A B C");
        assert_eq!(sample(&"🏮".repeat(36)), "🏮".repeat(36));
        assert_eq!(sample(&"🏮".repeat(37)), format!("{}…", "🏮".repeat(35)));
        for s in ["1. One", " (2) Two", "A) Three", "– Four", "• Five"] {
            assert!(numbered(s));
        }
        for s in ["1.1", "(1234) First", "AA. Second", "–Unspaced", "🚀 Text", ""] {
            assert!(!numbered(s));
        }
    }
}
