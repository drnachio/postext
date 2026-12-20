//! Stable project names for imported authoring formats.
//! Treat a literal stem such as "title-2" as its own namespace.
use crate::{BlockKind, CancellationToken, Chapter, Parser, Result, math::numbering::advance_heading};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Default, Debug)]
pub(super) struct Ids(HashMap<String, usize>);
impl Ids {
    pub fn take(&mut self, base: &str) -> String {
        let mut next = match self.0.get(base) {
            None => {
                self.0.insert(base.into(), 2);
                return base.into();
            }
            Some(&n) => n,
        };
        loop {
            let value = format!("{base}-{next}");
            next += 1;
            if !self.0.contains_key(&value) {
                self.0.insert(base.into(), next);
                self.0.insert(value.clone(), 2);
                return value;
            }
        }
    }
}

pub(super) fn slug(name: &str, fallback: &str) -> String {
    let key = Chapter::slug(name);
    if key.is_empty() { fallback.to_owned() } else { key }
}

// Chapter file numbers follow the first numbered H1 in each chapter.
// Unnumbered front matter inherits zero, later unnumbered sections keep
// the last file number. Count all H1s when advancing to the next chapter.
pub(super) fn chapter_paths(chapters: &mut [Chapter], config: &Value, cancel: &CancellationToken) -> Result<()> {
    let mut parser = Parser::new();
    let mut counters = [0; 6];
    let mut number = 0_u32;
    let mut file_numbers = Vec::with_capacity(chapters.len());
    let mut digits = chapters.len().to_string().len().max(2);
    for (i, c) in chapters.iter().enumerate() {
        cancel.check()?;
        let parsed = parser.read(i, &c.source, config)?;
        let mut first = true;
        for block in parsed.blocks() {
            if let BlockKind::Heading(1) = block.kind
                && advance_heading(&mut counters, 1, block, config)
                && first
            {
                number = counters[0];
                first = false;
            }
        }
        digits = digits.max(number.to_string().len());
        file_numbers.push(number);
    }
    let mut taken = Ids::default();
    for (chapter, n) in chapters.iter_mut().zip(file_numbers) {
        let key = taken.take(&format!("{n:0digits$}-{}", slug(&chapter.title, "chapter")));
        chapter.file = format!("chapters/{key}.md").into();
    }
    Ok(())
}
