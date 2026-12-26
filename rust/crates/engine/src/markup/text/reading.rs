//! Apply a pronunciation after parsing emphasis in its base. Changing
//! span boundaries must never change the map back to the authored text.
use super::{Attributes, Builder, Inline, Span};
use crate::style::annotations::{carry, inherited};
use crate::utf16::Utf16 as _;
use unicode_segmentation::UnicodeSegmentation;

pub(in crate::markup) struct Start {
    byte: usize,
    span: usize,
    unit: usize,
}

impl Builder {
    pub(in crate::markup) fn reading_start(&self) -> Start {
        Start { byte: self.value.len(), span: self.spans.len(), unit: self.units }
    }

    pub(in crate::markup) fn reading(&mut self, start: Start, rt: &str, props: &Attributes, context: &Inline) {
        let base = &self.value[start.byte..];
        if base.is_empty() || start.span == self.spans.len() {
            return;
        }
        let group = props.get("group").is_some_and(|s| !matches!(s.as_str(), "false" | "no"))
            || props.get("mode").is_some_and(|s| s.trim() == "group");
        let labels: Vec<_> =
            if rt.contains('|') { rt.split('|').map(str::trim).collect() } else { rt.split_whitespace().collect() };
        let mut attrs = props.clone();
        let link = match (&self.spans[start.span].role, context) {
            (Inline::Link(link), _) | (_, Inline::Link(link)) => Some(link),
            _ => None,
        };
        if let Some(href) = link {
            attrs.insert("href".into(), href.to_string());
        }
        let count = base.graphemes(true).count();
        let paired = !group && count == labels.len() && labels.iter().all(|l| !l.is_empty());
        if !paired || count == 1 {
            let first = &mut self.spans[start.span];
            first.range = start.unit..self.units;
            let name = if paired {
                labels[0].to_owned()
            } else {
                rt.split(|c: char| c == '|' || c.is_whitespace())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            first.role = if name.is_empty() { context.clone() } else { Inline::Ruby(name.into(), !paired) };
            carry(&first.attrs, &mut attrs);
            first.attrs = attrs;
            self.spans.truncate(start.span + 1);
            return;
        }

        // Keep only the reading for this cell on each paired span. Copying
        // a whole word of N readings to N spans would be quadratic.
        attrs.remove("rt");
        carry(&Attributes::new(), &mut attrs);
        // No additional storage per span. Only a source jump inside a
        // paired base needs to distinguish markup from a new word.
        for j in self.jumps.iter_mut().rev().take_while(|j| j.display as usize > start.unit) {
            j.reading = true;
        }
        let styles = self.spans.split_off(start.span);
        let mut style = 0;
        let mut at = start.unit;
        for (g, r) in base.graphemes(true).zip(labels) {
            while style + 1 < styles.len() && styles[style].range.end <= at {
                style += 1;
            }
            let end = at + g.utf16_len();
            let mut attrs = attrs.clone();
            attrs.extend(inherited(&styles[style].attrs));
            self.spans.push(Span {
                range: at..end,
                marks: styles[style].marks.clone(),
                role: Inline::Ruby(r.into(), false),
                attrs,
                replacement: None,
            });
            at = end;
        }
    }
}
