//! Apply a declarative nested lead-in. Pattern and line styles are
//! recorded as losses instead of running document-supplied expressions.
use super::super::super::resources::{NestedKind, NestedStyle, StyleKind};
use super::super::looks::{italic, own_text, weight};
use super::{Context, Paragraph, Segment, Severity::*, prefix};
#[derive(Clone, Copy, Debug, Default)]
pub(in super::super) struct Lead {
    chars: usize,
    bold: bool,
    italic: bool,
    small: bool,
}
impl Lead {
    fn any(self) -> bool {
        self.bold || self.italic || self.small
    }
    pub(super) fn apply(self, runs: &mut Vec<Segment>) {
        let mut left = self.chars;
        for i in 0..runs.len() {
            if left == 0 {
                break;
            }
            if runs[i].raw {
                continue;
            }
            let start = prefix(&runs[i].text, left).len();
            if start < runs[i].text.len() {
                let tail = runs[i].text.split_off(start);
                let mut next = runs[i].clone();
                next.text = tail;
                runs.insert(i + 1, next);
            }
            let r = &mut runs[i];
            left = left.saturating_sub(r.text.encode_utf16().count());
            r.bold |= self.bold;
            r.italic |= self.italic;
            r.small_caps |= self.small;
            if start == 0 {
                break;
            }
        }
    }
}

fn extent(text: &str, rule: &NestedStyle) -> Option<usize> {
    let d = rule.delimiter.as_deref()?;
    let literal = match d {
        "Tabs" => Some('\t'),
        "EmSpace" => Some('\u{2003}'),
        "EnSpace" => Some('\u{2002}'),
        "NonbreakingSpace" => Some('\u{a0}'),
        "Sentence" | "AnyWord" => None,
        _ if d.chars().count() == 1 => d.chars().next(),
        _ => return None,
    };
    let mut chars = text.char_indices().peekable();
    let mut n = 0usize;
    while let Some((at, c)) = chars.next() {
        if d == "AnyWord" {
            if !c.is_whitespace() {
                continue;
            }
            while chars.next_if(|(_, v)| v.is_whitespace()).is_some() {}
        } else if d == "Sentence" {
            if !matches!(c, '.' | '!' | '?' | '…') || chars.peek().is_some_and(|(_, v)| !v.is_whitespace()) {
                continue;
            }
        } else if Some(c) != literal {
            continue;
        }
        n += 1;
        if n as f64 == rule.repetition.unwrap_or(1.).max(1.) {
            let end = if rule.inclusive == Some(true) { chars.peek().map_or(text.len(), |p| p.0) } else { at };
            return Some(text[..end].encode_utf16().count());
        }
    }
    Some(text.encode_utf16().count())
}
impl<'p> Context<'p> {
    fn lead_marks(&mut self, rule: &NestedStyle) -> Lead {
        let props = self.looks.resolver.computed(StyleKind::Character, &rule.character_style);
        let style = props.attrs.get("FontStyle").map_or("", String::as_str);
        Lead {
            bold: weight(style) >= 600,
            italic: italic(style),
            small: matches!(props.attrs.get("Capitalization").map(String::as_str), Some("SmallCaps" | "CapToSmallCap")),
            chars: 0,
        }
    }
    pub fn lead_in(&mut self, p: &Paragraph, index: usize) -> Option<Lead> {
        let key = self.looks.all[index].first.paragraph_style.as_deref()?;
        let styles = &self.doc.resources.styles;
        if !self.nested.contains_key(key) {
            let chain = styles.chain(StyleKind::Paragraph, key);
            let rules = chain.iter().rev().find_map(|s| s.nested.as_deref().filter(|v| !v.is_empty()));
            self.nested.insert(key, rules.and_then(|rows| rows.first()));
            let rules = rules?;
            let path = chain.last()?.path();
            for (i, r) in rules.iter().enumerate() {
                let name =
                    styles.character.get(&r.character_style).map(|s| s.name.as_str()).unwrap_or_else(|| {
                        r.character_style.strip_prefix("CharacterStyle/").unwrap_or(&r.character_style)
                    });
                let times = r.repetition.unwrap_or(1.);
                let desc = match r.kind {
                    NestedKind::Grep => {
                        format!(r#"GREP style: "{name}" on /{}/"#, r.expression.as_deref().unwrap_or(""))
                    }
                    NestedKind::Line => format!(r#"line style: "{name}" on {times} line(s)"#),
                    NestedKind::Nested => format!(
                        r#"nested style: "{name}" {} {times} × {}"#,
                        if r.inclusive == Some(true) { "through" } else { "up to" },
                        r.delimiter.as_deref().unwrap_or("?")
                    ),
                };
                let (id, rank, message) = match r.kind {
                    NestedKind::Nested if i == 0 && extent("x", r).is_some() && self.lead_marks(r).any() => (
                        "nestedStyleApplied",
                        Info,
                        "A nested style that opens the paragraph with bold, italic or small capitals up to a delimiter is applied to the text as marks",
                    ),
                    NestedKind::Grep => (
                        "grepStyles",
                        Loss,
                        "GREP styles are not applied: the text they would restyle keeps the look of its paragraph (Postext has no rule that styles text by a pattern)",
                    ),
                    NestedKind::Line => (
                        "lineStyles",
                        Loss,
                        "Line styles are not applied: the first lines of the paragraph are set as the rest of it (Postext has no rule that styles the first lines of a paragraph, a drop cap's lead-in aside)",
                    ),
                    _ => (
                        "nestedStyles",
                        Loss,
                        "Nested styles other than a plain lead-in are not applied: the text they would restyle keeps the look of its paragraph",
                    ),
                };
                self.rep.add(id, rank, message, Some(&format!("{path}: {desc}")));
            }
        }
        let rule = self.nested[key].filter(|r| r.kind == NestedKind::Nested)?;
        let mut marks = self.lead_marks(rule);
        if !marks.any() {
            return None;
        }
        marks.chars = extent(&own_text(p), rule)?;
        (marks.chars > 0).then_some(marks)
    }
}
