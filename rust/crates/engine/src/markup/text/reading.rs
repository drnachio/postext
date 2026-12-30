//! Apply a pronunciation after parsing emphasis in its base. Changing
//! span boundaries must never change the map back to the authored text.
use super::{Attributes, Builder, Inline, Span};
use crate::style::annotations::{SCRIPT, carry, inherited};
use crate::utf16::Utf16 as _;
use unicode_segmentation::UnicodeSegmentation;

/// A bar of a reading that parts nothing.
pub(in crate::markup) const BAR: &str = "\u{e1c2}";

pub(in crate::markup) struct Start {
    byte: usize,
    span: usize,
    unit: usize,
}

impl Builder {
    /// A base starts here. It never joins the run before it, also when both
    /// are code or the same link.
    pub(in crate::markup) fn reading_start(&mut self) -> Start {
        self.apart = true;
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
        self.apart = false;
        let base = &self.value[start.byte..];
        if base.is_empty() || start.span == self.spans.len() {
            return;
        }
        let group = props.get("group").is_some_and(|s| !matches!(s.as_str(), "false" | "no"))
            || props.get("mode").is_some_and(|s| s.trim() == "group");
        let labels: Vec<_> =
            if rt.contains('|') { rt.split('|').map(str::trim).collect() } else { rt.split_whitespace().collect() };
        let mut attrs = props.clone();
        let link = |s: &Span| match &s.role {
            Inline::Link(link) => Some(link.to_string()),
            _ => None,
        };
        // A base in a raised text is raised.
        let raised = match context {
            Inline::Mark(name) if matches!(&**name, "sup" | "sub") => Some(name.to_string()),
            _ => None,
        };
        let outer = if let Inline::Link(link) = context { Some(link.to_string()) } else { None };
        // A word inside that has its own reading keeps it, as an object does.
        let own = |s: &Span| matches!(&s.role, Inline::Ruby(label, _) if !label.is_empty());
        let spans = &self.spans[start.span..];
        if spans.iter().all(own) {
            return;
        }
        let mut at = start.unit;
        let mut span = 0;
        let count = base
            .graphemes(true)
            .filter(|g| {
                while span + 1 < spans.len() && spans[span].range.end <= at {
                    span += 1;
                }
                at += g.utf16_len();
                !own(&spans[span])
            })
            .count();
        let paired = !group && count == labels.len() && labels.iter().all(|l| !l.is_empty());
        let objects = spans.iter().any(|s| s.replacement.is_some() || own(s));
        if !paired || count == 1 && !objects {
            // A link on some of the words is the link of them all.
            if let Some(href) = outer.or_else(|| spans.iter().find_map(link)) {
                attrs.insert("href".into(), href);
            }
            let kept = if objects { self.spans.split_off(start.span) } else { vec![] };
            self.spans.extend(kept.first().cloned());
            let first = &mut self.spans[start.span];
            let script = first.script().map(str::to_owned).or(raised);
            first.range = start.unit..self.units;
            first.replacement = None;
            let name = if paired {
                labels[0].replace(BAR, "|")
            } else {
                rt.split(|c: char| c == '|' || c.is_whitespace() || BAR.contains(c))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            first.role = if name.is_empty() { context.clone() } else { Inline::Ruby(name.into(), !paired) };
            carry(&first.attrs, &mut attrs);
            if let Some(script) = script {
                attrs.insert(SCRIPT.into(), script);
            }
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
        let mut labels = labels.into_iter();
        for g in base.graphemes(true) {
            while style + 1 < styles.len() && styles[style].range.end <= at {
                style += 1;
            }
            let end = at + g.utf16_len();
            if styles[style].replacement.is_some() {
                self.spans.extend((styles[style].range.start == at).then(|| styles[style].clone()));
                labels.next();
                at = end;
                continue;
            }
            if own(&styles[style]) {
                self.spans.extend((styles[style].range.start == at).then(|| styles[style].clone()));
                at = end;
                continue;
            }
            let Some(r) = labels.next() else { break };
            let mut attrs = attrs.clone();
            attrs.extend(inherited(&styles[style].attrs));
            if let Some(href) = link(&styles[style]).or_else(|| outer.clone()) {
                attrs.insert("href".into(), href);
            }
            if let Some(script) = styles[style].script().or(raised.as_deref()) {
                attrs.insert(SCRIPT.into(), script.into());
            }
            self.spans.push(Span {
                range: at..end,
                marks: styles[style].marks.clone(),
                role: Inline::Ruby(r.replace(BAR, "|").into(), false),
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
            let read = matches!(&span.role, Inline::Ruby(label, _) if !label.is_empty());
            let object = span.replacement.is_some() || read;
            if object {
                if !read {
                    span.marks = plain.marks.clone();
                }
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
