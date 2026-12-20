//! Resolve one cross-reference even when its generated text is split
//! across several differently styled runs.
use super::super::{design::DestinationKind, spreads::Item};
use super::{Context, Inline, Paragraph, Result, Run, Severity::*, Special, checkpoint, looks::Role, prefix};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

pub(super) enum Piece {
    Raw(String),
    Text(String, bool),
}
pub(super) enum Replacement {
    Live(Vec<Piece>),
    Covered,
}

impl<'p> Context<'p> {
    pub fn index_destinations(&mut self) -> Result<()> {
        let mut seen = HashSet::new();
        for t in &self.plan.stories {
            if seen.insert(t.story.id.as_str()) {
                self.targets(&t.paragraphs, 0, &mut seen)?;
            }
        }
        let mut groups = IndexMap::<*const Paragraph, Vec<&'p str>>::new();
        for (&key, &p) in &self.destinations {
            if self.anchor.contains_key(key) {
                let look = self.looks.ensure(p);
                if matches!(self.looks.all[look].role, Role::Heading(_)) {
                    groups.entry(std::ptr::from_ref(p)).or_default().push(key);
                }
            }
        }
        for ids in groups.into_values().filter(|v| v.len() > 1) {
            let name = ids
                .iter()
                .copied()
                .find(|k| self.doc.design.destinations.get(*k).is_some_and(|d| d.kind == DestinationKind::Text))
                .unwrap_or(ids[0]);
            let canonical = self.anchor[name].clone();
            for id in ids {
                self.anchor.insert(id, canonical.clone());
            }
        }
        Ok(())
    }
    fn targets(&mut self, paragraphs: &'p [Paragraph], depth: usize, seen: &mut HashSet<&'p str>) -> Result<()> {
        if depth > 8 {
            return Ok(());
        }
        for p in paragraphs {
            checkpoint(self.cancel)?;
            for r in &p.runs {
                if !self.printed(r) {
                    continue;
                }
                for item in &r.content {
                    match item {
                        Inline::Destination { id, .. } => {
                            self.destinations.entry(id).or_insert(p);
                        }
                        Inline::Footnote { paragraphs } => self.targets(paragraphs, depth + 1, seen)?,
                        Inline::Endnote { paragraphs, .. } => self.targets(paragraphs, depth + 1, seen)?,
                        Inline::Table { table } => {
                            for cell in &table.cells {
                                self.targets(&cell.paragraphs, depth + 1, seen)?
                            }
                        }
                        Inline::Item { item } => self.nested_targets(item, depth + 1, seen)?,
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
    fn nested_targets(&mut self, item: &'p Item, depth: usize, seen: &mut HashSet<&'p str>) -> Result<()> {
        if let Some(frame) = &item.text_frame
            && let Some(s) = self.doc.stories.get(&frame.story)
            && seen.insert(&s.id)
        {
            self.targets(self.plan.paragraphs(&s.id).unwrap_or(&s.paragraphs), depth, seen)?;
        }
        for child in &item.children {
            self.nested_targets(child, depth, seen)?
        }
        Ok(())
    }

    pub fn href(&mut self, run: &Run, sample: &str) -> Option<String> {
        let source = run.link_source.as_deref()?;
        let Some(link) = self.by_link.get(source).copied() else {
            self.rep.add(
                "linkWithoutTarget",
                Warning,
                "A hyperlink source with no hyperlink keeps its text only",
                Some(sample),
            );
            return None;
        };
        let label = if link.name.is_empty() { sample } else { &link.name };
        let Some(d) = link.destination.as_ref().and_then(|id| self.doc.design.destinations.get(id)) else {
            self.rep.add(
                "linkWithoutTarget",
                Warning,
                "A hyperlink whose destination the document does not hold keeps its text only",
                Some(label),
            );
            return None;
        };
        match d.kind {
            DestinationKind::Url => {
                let url = d.url.as_deref().unwrap_or("").trim();
                if url.split_once(':').is_some_and(|(key, _)| {
                    ["http", "https", "mailto", "tel", "ftp"].iter().any(|w| key.eq_ignore_ascii_case(w))
                }) {
                    return Some(url.to_owned());
                }
                self.rep.add(
                    "linkScheme",
                    Warning,
                    "A link to an address Postext does not follow (a file, another scheme) keeps its text only",
                    Some(if url.is_empty() { &link.name } else { url }),
                );
                None
            }
            DestinationKind::Text | DestinationKind::Paragraph => {
                self.anchor.get(d.id.as_str()).map(|id| format!("#{id}"))
            }
            DestinationKind::Page => {
                if let Some(page) = d.page.as_deref().and_then(|id| self.page(id)) {
                    return Some(format!("#{}", self.page_id(page)));
                }
                self.rep.add(
                    "linkWithoutTarget",
                    Warning,
                    "A link to a page the document does not hold keeps its text only",
                    Some(label),
                );
                None
            }
            DestinationKind::External => {
                self.rep.add(
                    "externalDocumentLink",
                    Warning,
                    "A link into another document keeps its text only",
                    Some(d.document_path.as_deref().unwrap_or(&link.name)),
                );
                None
            }
        }
    }

    fn pieces(&mut self, runs: &[Run]) -> Option<Vec<Piece>> {
        let first = &runs[0];
        let link = self.by_link.get(first.link_source.as_deref()?)?;
        let dest = self.doc.design.destinations.get(link.destination.as_ref()?)?;
        if !matches!(dest.kind, DestinationKind::Text | DestinationKind::Paragraph) {
            return None;
        }
        let id = self.anchor.get(dest.id.as_str())?;
        let target = *self.destinations.get(dest.id.as_str())?;
        let format = self.doc.design.cross_reference_formats.get(first.cross_reference.as_ref()?.format.as_deref()?)?;
        if format.blocks.is_empty() {
            return None;
        }
        let mut generated = String::new();
        let mut page_at = None;
        for r in runs {
            if !self.printed(r) {
                return None;
            }
            for object in &r.content {
                match object {
                    Inline::Text { text } => generated.push_str(text),
                    Inline::Variable { .. } if page_at.is_none() => page_at = Some(generated.encode_utf16().count()),
                    Inline::Special { character: Special::EndNestedStyle, .. } => {}
                    _ => return None,
                }
            }
        }
        let (mut fixed, mut open, mut pages) = (0usize, 0, 0);
        let len = |value: &Option<String>| value.as_ref().map_or(0, |s| s.encode_utf16().count());
        for b in &format.blocks {
            match b.kind.as_str() {
                "CustomStringBuildingBlock" => fixed = fixed.checked_add(len(&b.text))?,
                "PageNumberBuildingBlock" => pages += 1,
                "FullParagraphBuildingBlock" | "ParagraphTextBuildingBlock" | "BookmarkNameBuildingBlock" => open += 1,
                _ => return None,
            }
        }
        let free = generated.encode_utf16().count().checked_sub(fixed)?;
        if open > 1
            || pages > 1
            || (pages == 1 && page_at.is_none() && open > 0)
            || (open == 0 && (pages == 0 || page_at.is_some() && free != 0))
        {
            return None;
        }
        let index = self.looks.ensure(target);
        let heading = matches!(self.looks.all[index].role, Role::Heading(_));
        let mut rest = generated.as_str();
        let mut out = Vec::new();
        let mut at = 0;
        for b in &format.blocks {
            if b.kind == "PageNumberBuildingBlock" {
                if page_at.is_some_and(|p| p != at) {
                    return None;
                }
                if page_at.is_none() {
                    rest = &rest[prefix(rest, free).len()..];
                    at += free
                }
                out.push(Piece::Raw(format!(r#":ref{{id="{id}" style=pageNumber}}"#)));
                continue;
            }
            let variable = b.kind != "CustomStringBuildingBlock";
            let n = if variable { free } else { len(&b.text) };
            let words = prefix(rest, n);
            if words.encode_utf16().count() != n {
                return None;
            }
            rest = &rest[words.len()..];
            at += n;
            if variable && heading && b.kind != "BookmarkNameBuildingBlock" {
                out.push(Piece::Raw(format!(r#":ref{{id="{id}" style=title}}"#)));
            } else if n > 0 {
                out.push(Piece::Text(words.into(), variable));
            }
        }
        rest.is_empty().then_some(out)
    }

    pub fn references(&mut self, p: &'p Paragraph, sample: &str) -> HashMap<usize, Replacement> {
        let mut out = HashMap::new();
        let mut i = 0;
        while i < p.runs.len() {
            let run = &p.runs[i];
            let (Some(reference), Some(key)) = (&run.cross_reference, run.link_source.as_deref()) else {
                i += 1;
                continue;
            };
            let mut end = i + 1;
            while let Some(next) = p.runs.get(end)
                && next.cross_reference.is_some()
                && next.link_source == run.link_source
            {
                end += 1
            }
            let fresh = self.seen_references.insert(key);
            if let Some(parts) = self.pieces(&p.runs[i..end]) {
                out.insert(i, Replacement::Live(parts));
                for j in i + 1..end {
                    out.insert(j, Replacement::Covered);
                }
                if fresh {
                    self.rep.add("crossReferenceLive",Info,"A cross-reference to a heading or an anchor of the book is written as Postext references: the page number, and a heading's title, follow the book; the words of its format are kept as typed",Some(sample));
                }
            } else if fresh {
                let name = reference
                    .format
                    .as_ref()
                    .and_then(|id| self.doc.design.cross_reference_formats.get(id))
                    .map(|f| f.name.as_str())
                    .unwrap_or("");
                let example = if name.is_empty() { sample.to_owned() } else { format!("{name}: {sample}") };
                self.rep.add("crossReferenceStatic",Warning,"A cross-reference whose format or target the book has no reference for (a paragraph number, a chapter number, another document) keeps the text InDesign generated, linked to its target where it is in the book: it does not update",Some(&example));
            }
            i = end;
        }
        out
    }
}
