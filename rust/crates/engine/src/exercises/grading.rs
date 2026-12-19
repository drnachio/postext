use super::{Exercise, Kind, Slot, SlotKind};
use unicode_normalization::UnicodeNormalization;

/// Typed response from a reader or a native editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer<'a> {
    /// Entered text, number or truth label.
    Text(&'a str),
    /// A true/false or matching cell, starting at one.
    Index(usize),
    /// Checked options, one based and in any order.
    Selection(&'a [usize]),
    /// Whether a word has been marked.
    Marked(bool),
    /// Identified ranges in a word search.
    Ranges(&'a [&'a str]),
}
/// Result of a single response without changing any score or storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// No graded attempt yet, or a free answer that needs human review.
    Unscored,
    /// Correct option, value or range.
    Correct,
    /// Submitted response that failed this check.
    Incorrect,
}
impl From<bool> for Verdict {
    fn from(right: bool) -> Self {
        if right { Self::Correct } else { Self::Incorrect }
    }
}

/// Match the learner runtime. Keep language-specific letters and accents,
/// normalize width, Arabic digits, typography, whitespace and punctuation.
pub fn normalize(text: &str) -> String {
    let chars = text
        .nfkc()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - 0x660) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - 0x6f0) as u8),
            '‘' | '’' | 'ʼ' | '\x60' | '´' => '\'',
            '“' | '”' | '«' | '»' | '„' => '"',
            '\u{feff}' => ' ',
            _ => c,
        })
        .collect::<String>();
    chars
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_start_matches([' ', '¡', '¿'])
        .trim_end_matches(|c| " .,;:!?。.、！？…؟،".contains(c))
        .to_lowercase()
}
fn numeric(s: &str) -> Option<&str> {
    let s = s.strip_prefix('+').unwrap_or(s);
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    (n > 0).then(|| s[..n].trim_start_matches('0'))
}
impl Slot {
    /// True if this slot participates in automatic assessment.
    pub fn graded(&self, kind: Kind) -> bool {
        self.kind != SlotKind::Text || (!matches!(kind, Kind::Open | Kind::Sort) && !self.accept.is_empty())
    }
    fn check(&self, answer: Answer<'_>, truth: &[String; 2]) -> Verdict {
        let first = self.correct.first().copied();
        let same = |s: &str| self.accept.iter().any(|a| normalize(a) == s);
        match (self.kind, answer) {
            (SlotKind::Choice, Answer::Selection(indexes)) if !indexes.is_empty() => {
                let mut v = indexes.to_vec();
                v.sort_unstable();
                (v == self.correct).into()
            }
            (SlotKind::TrueFalse, Answer::Index(i @ (1 | 2))) | (SlotKind::Pair, Answer::Index(i)) => {
                (Some(i) == first).into()
            }
            (SlotKind::TrueFalse, Answer::Text(value)) if !value.trim().is_empty() => {
                let s = normalize(value);
                let result =
                    truth.iter().position(|v| normalize(v) == s).map(|p| p + 1).unwrap_or_else(|| match s.as_str() {
                        "1" | "t" | "true" | "v" | "✓" | "√" | "○" => 1,
                        "2" | "f" | "false" | "✗" | "×" | "x" => 2,
                        _ => 0,
                    });
                (Some(result) == first).into()
            }
            (SlotKind::Mark, Answer::Marked(true)) => self.correct.contains(&1).into(),
            (SlotKind::Pair, Answer::Text(s)) if !s.is_empty() => {
                let v = normalize(s);
                (same(&v) || first.is_some_and(|n| n.to_string() == v)).into()
            }
            (SlotKind::Word, Answer::Text(s)) if self.accept.iter().any(|a| a == s) => Verdict::Correct,
            (SlotKind::Word, Answer::Ranges(r)) if self.accept.iter().any(|a| r.contains(&a.as_str())) => {
                Verdict::Correct
            }
            (SlotKind::Word | SlotKind::Pair | SlotKind::TrueFalse | SlotKind::Choice | SlotKind::Mark, _) => {
                Verdict::Unscored
            }
            (_, Answer::Text(s)) if !s.trim().is_empty() => {
                let v = normalize(s);
                let rank = matches!(self.kind, SlotKind::Rank | SlotKind::Cell)
                    && numeric(&v).is_some_and(|n| {
                        self.accept
                            .iter()
                            .any(|a| !a.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && numeric(a) == Some(n))
                    });
                (same(&v) || rank).into()
            }
            _ => Verdict::Unscored,
        }
    }
}
impl Exercise {
    /// Check a response against a named slot without persisting the attempt.
    /// A missing slot is distinct from an unanswered one.
    pub fn check(&self, key: &str, answer: Answer<'_>) -> Option<Verdict> {
        let slot = self.slots.iter().find(|s| s.key == key)?;
        Some(if slot.graded(self.kind) { slot.check(answer, &self.truth) } else { Verdict::Unscored })
    }
}
