//! Page selectors use the formatted folio by default and # for position.
use crate::{Failure, Result};
use postext::Snapshot;
use std::collections::BTreeSet;

pub struct PageRef<'a> {
    pub label: &'a str,
    pub position: usize,
    pub chapter: usize,
}

pub fn pages(view: &Snapshot) -> Vec<PageRef<'_>> {
    // A blank recto/verso separator belongs to the chapter it introduces.
    let mut chapter = view.document().chapter_count().max(1);
    let mut pages = Vec::with_capacity(view.page_count());
    for i in (0..view.page_count()).rev() {
        let page = view.page(i).unwrap();
        if let Some(first) = page.fragments.first() {
            chapter = first.block.chapter + 1;
        }
        pages.push(PageRef { position: i + 1, label: &page.label, chapter });
    }
    pages.reverse();
    pages
}

pub fn select<'a>(view: &'a Snapshot, spec: Option<&str>) -> Result<Vec<PageRef<'a>>> {
    let pages = pages(view);
    let Some(spec) = spec else { return Ok(pages) };
    let mut selected = BTreeSet::new();
    for piece in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let bad = || Failure::usage(format!("No page matches {piece:?}"));
        let (first, last) = piece.split_once('-').map_or((piece, None), |(a, b)| (a, Some(b)));
        if let Some(s) = first.strip_prefix('#') {
            let from = s.parse::<usize>().map_err(|_| bad())?;
            let to = match last {
                None => from,
                Some("") => pages.len(),
                Some(s) => s.trim_start_matches('#').parse::<usize>().map_err(|_| bad())?,
            };
            if from == 0 || from > to || from > pages.len() {
                return Err(bad());
            }
            selected.extend(from..=to.min(pages.len()));
        } else if let Some(end) = last {
            let start = pages.iter().find(|p| p.label.eq_ignore_ascii_case(first)).ok_or_else(bad)?.position;
            let end = pages
                .iter()
                .rev()
                .find(|p| end.is_empty() || p.label.eq_ignore_ascii_case(end))
                .ok_or_else(bad)?
                .position;
            if start > end {
                return Err(bad());
            }
            selected.extend(start..=end);
        } else {
            let mut found = false;
            for page in &pages {
                if page.label.eq_ignore_ascii_case(first) {
                    selected.insert(page.position);
                    found = true;
                }
            }
            if !found {
                return Err(bad());
            }
        }
    }
    if selected.is_empty() {
        return Err(Failure::usage("No pages selected"));
    }
    Ok(pages.into_iter().filter(|p| selected.contains(&p.position)).collect())
}

pub fn file_name(pattern: &str, page: &PageRef<'_>, extension: &str) -> Result<String> {
    let bad = || Failure::usage("Invalid page filename pattern");
    let mut pending = pattern;
    let mut name = String::new();
    while let Some((head, rest)) = pending.split_once('{') {
        name.push_str(head);
        let (field, tail) = rest.split_once('}').ok_or_else(bad)?;
        let (key, pad) = field.split_once(':').map_or((field, ""), |(k, p)| (k, p));
        let value = match key {
            "n" => page.position.to_string(),
            "label" => page.label.into(),
            "chapter" => page.chapter.to_string(),
            _ => return Err(bad()),
        };
        let width = if pad.is_empty() { 0 } else { pad.parse::<usize>().ok().filter(|n| *n <= 128).ok_or_else(bad)? };
        name.extend(std::iter::repeat_n(
            if pad.starts_with('0') { '0' } else { ' ' },
            width.saturating_sub(value.chars().count()),
        ));
        name.push_str(&value);
        pending = tail;
        if name.len() > 255 {
            return Err(bad());
        }
    }
    name.push_str(pending);
    name = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
    if !matches!(name.to_lowercase().rsplit('.').next(), Some("jpg" | "jpeg" | "png" | "webp" | "svg")) {
        name.push('.');
        name.push_str(extension);
    }
    if name.len() > 255 || name.starts_with('.') || name.chars().any(|c| c.is_control()) {
        return Err(bad());
    }
    Ok(name)
}
