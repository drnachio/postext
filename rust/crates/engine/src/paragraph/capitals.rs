//! Case belongs to the measured run. Keep every UTF-16 position, even
//! for non-BMP letters, ligatures and letters with multi-unit capitals.
use super::Input;
use crate::markup::{Inline, Text};
use postext_measure::SpanIn;
use unicode_normalization::UnicodeNormalization;

pub(super) const SMALL: u8 = 8;

fn single(mut chars: impl Iterator<Item = char>) -> Option<u16> {
    let c = chars.next()?;
    (c.len_utf16() == 1 && chars.next().is_none()).then_some(c as u16)
}

fn uppercase(unit: u16, strip_accents: bool) -> u16 {
    if unit <= 127 {
        return u16::from((unit as u8).to_ascii_uppercase());
    }
    let Some(c) = char::from_u32(u32::from(unit)) else { return unit };
    if strip_accents && matches!(unit, 0x370..=0x3ff | 0x1f00..=0x1fff) {
        let stripped = std::iter::once(c)
            .nfd()
            .filter(|&v| !matches!(v, '\u{300}' | '\u{301}' | '\u{313}' | '\u{314}' | '\u{342}'..='\u{345}'))
            .flat_map(char::to_uppercase)
            .nfc();
        if let Some(value) = single(stripped) {
            return value;
        }
    }
    single(c.to_uppercase()).unwrap_or(unit)
}

pub(crate) fn capitalized(text: &str) -> crate::Result<String> {
    let units = text.encode_utf16().map(|u| uppercase(u, true)).collect::<Vec<_>>();
    String::from_utf16(&units).map_err(|_| crate::Error::InvalidPosition)
}

impl Input {
    pub(super) fn uppercase(&mut self) {
        for value in &mut self.units {
            *value = uppercase(*value, true);
        }
    }
    pub(super) fn small_caps(&mut self, text: &Text, all: bool) {
        let spans = std::mem::take(&mut self.spans);
        self.spans.reserve(spans.len());
        for span in spans {
            let at = self.map[span.start as usize] as usize;
            if !all
                && !text.spans.get(text.spans.partition_point(|s| s.range.end <= at)).is_some_and(|s| {
                    s.range.contains(&at)
                        && (s.marks.small_caps || matches!(&s.role, Inline::Mark(name) if name.as_ref() == "smallcaps"))
                })
            {
                self.spans.push(span);
                continue;
            }
            let mut run = SpanIn { len: 0, ..span };
            for i in span.start..span.start + span.len {
                let unit = &mut self.units[i as usize];
                let up = uppercase(*unit, false);
                let slot = if up == *unit { span.font_slot } else { span.font_slot | SMALL };
                *unit = up;
                if run.font_slot != slot {
                    if run.len != 0 {
                        self.spans.push(run);
                    }
                    run = SpanIn { start: i, len: 0, font_slot: slot, ..span };
                }
                run.len += 1;
            }
            if run.len != 0 {
                self.spans.push(run);
            }
        }
    }
}
