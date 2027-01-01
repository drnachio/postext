//! Facsimiles written before the chapter-aware writer can record a
//! Markdown caption as a catalog field. A short enough range can pass
//! every bounds check and still modify the wrong edition.
use super::{
    Base, CancellationToken, Change, ChangeKind, ChangeStatus, Diagnostic, Record, Result, Revision, Value,
    WordVariant, fragment, invalid, number, string,
};
use crate::{BlockKind, Offset, Parser, ResourceField, ResourceTarget, Source};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Figures {
    chapters: usize,
    authored: BTreeMap<ResourceTarget, BTreeSet<usize>>,
}

impl Figures {
    pub fn from_snapshot(
        bases: &[Base<'_>],
        fragments: &[Value],
        variant: WordVariant,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        let mut known = Self { chapters: bases.len(), ..Self::default() };
        if variant != WordVariant::Facsimile
            || !fragments.iter().any(|f| {
                f["target"]["kind"] == "resource" && matches!(f["target"]["field"].as_str(), Some("caption" | "note"))
            })
        {
            return Ok(known);
        }
        let mut parser = Parser::new();
        for (i, base) in bases.iter().enumerate() {
            cancel.check()?;
            if !base.text.contains(":::") || !base.text.contains("figure") {
                continue;
            }
            // Only the export-time text can establish ownership. Use
            // the effective words, including an explicit empty value.
            let chapter = parser.read(i, &Source::new(base.text), &Value::Null)?;
            for (index, b) in chapter.blocks().enumerate() {
                let BlockKind::Resource(key) = &b.kind else { continue };
                let Some(words) = chapter.figure_words(key).filter(|words| words.owner.index == index) else {
                    continue;
                };
                for field in [ResourceField::Caption, ResourceField::Note] {
                    if words.word(field).is_some() {
                        known.authored.entry(ResourceTarget::new(key.clone(), field)).or_default().insert(i);
                    }
                }
            }
        }
        Ok(known)
    }

    pub fn protect(&self, key: &ResourceTarget, f: &Value, record: &Record, result: &mut Revision) -> Result<bool> {
        if result.variant != WordVariant::Facsimile
            || !matches!(key.field, ResourceField::Caption | ResourceField::Note)
        {
            return Ok(false);
        }
        let chapter = f.get("figureChapter").map(number).transpose()?;
        if chapter.is_some_and(|c| c >= self.chapters) {
            return Err(invalid("unknown figure chapter"));
        }
        if !self.authored.get(key).is_some_and(|owners| chapter.is_none_or(|i| owners.contains(&i))) {
            return Ok(false);
        }
        let before = string(&f["text"])?;
        let changed = !fragment::unchanged(before, &record.text, true);
        if changed {
            // The field names the reported target only. Neither its
            // range nor the generated number is a writable address.
            result.changes.push(Change {
                chapter: String::new(),
                resource: Some(key.clone()),
                start: Offset::ZERO,
                end: Offset::ZERO,
                before: before.into(),
                after: record.text.clone(),
                kind: ChangeKind::Text,
                status: ChangeStatus::Rejected,
                citation: None,
                citation_part: None,
                reason: Some("ambiguous-figure-map"),
            });
        }
        if changed || !record.comments.is_empty() || !record.equations.is_empty() {
            result.diagnostics.push(Diagnostic::warning(
                "docxAmbiguousFigure",
                format!("The {} of {} can come from Markdown. Export a new facsimile to review it.", key.field, key.id),
            ));
        }
        Ok(true)
    }
}
