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

    /// Set the reading of what was written since `start`. `around` has the
    /// role and the attributes of the text that the base is part of.
    pub(in crate::markup) fn reading(
        &mut self,
        start: Start,
        rt: &str,
        props: &Attributes,
        around: (&Inline, &Attributes),
    ) {
        let context = around.0;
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
        let objects = self.spans[start.span..].iter().any(|s| s.replacement.is_some());
        if !paired || count == 1 && !objects {
            let kept = if objects { self.spans.split_off(start.span) } else { vec![] };
            self.spans.extend(kept.first().cloned());
            let first = &mut self.spans[start.span];
            first.range = start.unit..self.units;
            first.replacement = None;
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
            if objects {
                let base = self.spans.pop().unwrap();
                self.reading_around(base, kept, around);
            }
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
            if styles[style].replacement.is_some() {
                self.spans.extend((styles[style].range.start == at).then(|| styles[style].clone()));
                at = end;
                continue;
            }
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

    /// A chip, the call of a note or another object in the base of a group
    /// keeps its own span. The text before the first object, or after it when
    /// none is before, has the reading. The rest of the base is plain text.
    fn reading_around(&mut self, base: Span, kept: Vec<Span>, (role, attrs): (&Inline, &Attributes)) {
        let plain = Span { role: role.clone(), attrs: attrs.clone(), ..base.clone() };
        let mut next = Some(base);
        let mut text = false;
        for mut span in kept {
            let object = span.replacement.is_some();
            if object {
                span.marks = plain.marks.clone();
                self.spans.push(span);
            } else if text {
                self.spans.last_mut().unwrap().range.end = span.range.end;
            } else {
                self.spans.push(Span { range: span.range, ..next.take().unwrap_or_else(|| plain.clone()) });
            }
            text = !object;
        }
    }
}
