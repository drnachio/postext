//! One bookmark per authored value or printed line. A manuscript keeps
//! hard breaks in the same paragraph, mapping the entire escaped separator.
use super::{Fragment, Result, Story, Writer};
use crate::{Error, SourceRange, publication::word::inline::text_run};
use std::fmt::Write;

struct Piece<'a> {
    text: &'a str,
    start: usize,
    end: usize,
}

fn pieces(raw: &str, mut start: usize) -> Vec<Piece<'_>> {
    let mut parts = vec![];
    for text in raw.split("\\n") {
        let end = start + text.encode_utf16().count();
        if !text.trim().is_empty() {
            parts.push(Piece { text, start, end });
        }
        start = end + 2;
    }
    parts
}

impl Writer<'_> {
    pub(super) fn design_field(
        &mut self,
        s: &mut Story<'_>,
        src: SourceRange,
        key: &str,
        style: &str,
        first: &str,
    ) -> Result<()> {
        let doc = s.source.document;
        let source = &doc.chapter(src.chapter).ok_or(Error::InvalidPosition)?.source;
        let raw = source.slice(src.bytes())?;
        let parts = pieces(&raw, src.start.utf16);
        let size = if self.plain { parts.len().max(1) } else { 1 };
        let role = format!("attr:heading:{key}");
        for (i, group) in parts.chunks(size).enumerate() {
            let mut map = Fragment::default();
            let from = group[0].start;
            let mut end = from;
            for part in group {
                if end < part.start {
                    map.atom("break", "\n", end..part.start, None);
                }
                map.text.push_str(part.text);
                for unit in part.start..part.end {
                    map.unit(Some(unit));
                }
                end = part.end;
            }
            let mut runs = String::new();
            text_run(&mut runs, &map.text, "")?;
            let props = if i == 0 { first } else { "" };
            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{props}</w:pPr>"#)?;
            let r = SourceRange { chapter: src.chapter, start: source.at_utf16(from)?, end: source.at_utf16(end)? };
            self.review.wrap(&mut self.body, &runs, map, s.origin(r, &role, false))?;
            self.body.push_str("</w:p>");
        }
        Ok(())
    }
}
