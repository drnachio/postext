//! The list right after a listing with callouts explains them. Its items
//! carry the badges of the code, or the lines each of them is about.
use super::{BlockKind, Composer, ParagraphStyle, Plan, Result};
use crate::{
    Block, Inline, Line, ParsedChapter,
    markup::{ListKind, Span, Text},
    paragraph::conum::LINES,
    style::{Explain, ListSettings},
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// "Line 3" and "Lines 4–7" around the numbers.
fn label(locale: &str, many: bool) -> (&'static str, &'static str) {
    let pair = |one, more| (if many { more } else { one }, "");
    match locale.split('-').next().unwrap_or_default().to_ascii_lowercase().as_str() {
        "es" => pair("Línea ", "Líneas "),
        "ca" => pair("Línia ", "Línies "),
        "fr" => pair("Ligne ", "Lignes "),
        "it" => pair("Riga ", "Righe "),
        "de" => pair("Zeile ", "Zeilen "),
        "pt" => pair("Linha ", "Linhas "),
        "el" => pair("Γραμμή ", "Γραμμές "),
        "ru" => pair("Строка ", "Строки "),
        "zh" => ("第 ", " 行"),
        "ja" => ("", " 行目"),
        "ar" => pair("السطر ", "الأسطر "),
        _ => pair("Line ", "Lines "),
    }
}

/// The lines in a row are given as a range.
fn lines(rows: &[i64], locale: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < rows.len() {
        let mut j = i;
        while rows[j].checked_add(1).is_some_and(|n| rows.get(j + 1) == Some(&n)) {
            j += 1;
        }
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&rows[i].to_string());
        if j > i {
            out.push('–');
            out.push_str(&rows[j].to_string());
        }
        i = j + 1;
    }
    let (before, after) = label(locale, rows.len() > 1);
    format!("{before}{out}{after}")
}

/// Link each `:conum[n]` to the listing it names, else to the last one with
/// a name. Where listings show no numbers it stands for their lines.
pub(super) fn cite(text: &mut Text, chapter: &ParsedChapter, index: usize, style: &ParagraphStyle, plan: &Plan<'_>) {
    let number = |s: &Span| match &s.role {
        Inline::Object(kind, n) if &**kind == "conum" => n.trim().parse::<u64>().ok(),
        _ => None,
    };
    if !text.value.contains('\u{e1a0}') || !text.spans.iter().any(|s| number(s).is_some()) {
        return;
    }
    // A long listing is read for the one number, and not as a whole.
    let named = |i: usize, of: Option<&str>| {
        let id = chapter.block(i)?.attrs.get("id")?.trim();
        (!id.is_empty() && of.is_none_or(|of| of == id) && callouts(chapter, i).is_some()).then_some((i, id))
    };
    for span in Arc::make_mut(&mut text.spans).iter_mut() {
        let Some(n) = number(span) else { continue };
        let listing = match span.attrs.get("of").map(|s| s.trim()).filter(|s| !s.is_empty()) {
            Some(of) => (0..chapter.len()).rev().find_map(|i| named(i, Some(of))),
            None => (0..index).rev().find_map(|i| named(i, None)),
        };
        let Some((at, id)) = listing.filter(|(at, _)| chapter.block(*at).is_some_and(|b| numbers(b).any(|m| m == n)))
        else {
            continue;
        };
        // Also inside the text of another link.
        span.attrs.insert("href".into(), format!("#{id}-{n}"));
        if style.callout_numbers.explain != Explain::Lines {
            continue;
        }
        let found = rows(chapter, at, Some(n)).and_then(|mut rows| rows.remove(&n)).unwrap_or_default();
        let mut label = lines(&found, &plan.styles.locale);
        // German keeps the capital of its nouns.
        if !plan.styles.locale.to_ascii_lowercase().starts_with("de") {
            let mut letters = label.chars();
            let first = letters.next().into_iter().flat_map(char::to_lowercase);
            label = first.chain(letters).collect();
        }
        span.attrs.insert(LINES.into(), label);
    }
}

/// Numbers of the callouts of a listing, in the order of its lines.
pub(in crate::layout) fn numbers(code: &Block) -> impl Iterator<Item = u64> {
    let model = code.model.as_deref().filter(|_| matches!(code.kind, BlockKind::Code(_)));
    let marks = model.and_then(|m| m["callouts"].as_array()).into_iter().flatten();
    marks.flat_map(|mark| mark["numbers"].as_array().into_iter().flatten().filter_map(Value::as_u64))
}

/// The callouts of a listing that shows them.
fn callouts(chapter: &ParsedChapter, index: usize) -> Option<(&Block, &Vec<Value>)> {
    let code = chapter.block(index)?;
    match code.kind {
        BlockKind::Code(_) => Some((code, code.model.as_deref()?["callouts"].as_array()?)),
        _ => None,
    }
}

/// Lines each callout of a listing is about, or only those of one number.
fn rows(chapter: &ParsedChapter, index: usize, only: Option<u64>) -> Option<BTreeMap<u64, Vec<i64>>> {
    let (code, marks) = callouts(chapter, index)?;
    let first = code.attrs.get("start").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(1);
    let mut rows = BTreeMap::<u64, Vec<i64>>::new();
    for mark in marks {
        let row = mark["line"].as_i64().unwrap_or(0);
        let last = mark["lastLine"].as_i64().unwrap_or(row);
        for n in mark["numbers"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
            if only.is_some_and(|only| only != n) {
                continue;
            }
            rows.entry(n).or_default().extend((row..=last).map(|r| first.saturating_add(r)));
        }
    }
    rows.values_mut().for_each(|r| {
        r.sort_unstable();
        r.dedup();
    });
    Some(rows)
}

pub(super) struct Explained {
    rows: BTreeMap<u64, Vec<i64>>,
    /// First and last block of the list.
    items: std::ops::Range<usize>,
    widest: Option<f64>,
}

impl Explained {
    /// The callouts that a list starting at `index` explains.
    pub fn read(chapter: &ParsedChapter, index: usize) -> Option<Self> {
        let rows = rows(chapter, index.checked_sub(1)?, None)?;
        let mut end = index;
        while let Some(b) = chapter.block(end)
            && matches!(b.kind, BlockKind::ListItem(kind, depth, _) if depth > 1 || kind == ListKind::Ordered)
        {
            end += 1;
        }
        Some(Self { rows, items: index..end, widest: None })
    }

    /// The last item of the list that opens at `index`, if it explains a
    /// listing whose callouts are not shown. Such a list is not printed.
    pub fn unprinted(chapter: &ParsedChapter, index: usize, style: &ParagraphStyle) -> Option<usize> {
        if style.callout_numbers.explain != Explain::Numbers {
            return None;
        }
        Self::read(chapter, index).filter(|list| list.covers(index)).map(|list| list.items.end - 1)
    }

    pub fn covers(&self, index: usize) -> bool {
        self.items.contains(&index)
    }

    /// The marker of item `n` and the width of its column.
    pub fn marker(
        &mut self,
        worker: &mut Composer,
        plan: &Plan<'_>,
        chapter: &ParsedChapter,
        n: u32,
        settings: &ListSettings<'_>,
        style: &ParagraphStyle,
    ) -> Result<Option<(Arc<Line>, f64)>> {
        let badges = match style.callout_numbers.explain {
            Explain::Markers => true,
            Explain::Lines => false,
            Explain::Numbers => return Ok(None),
        };
        let face = settings.face(settings.level(0), style, plan.styles)?;
        let mut set = |n: u32| -> Result<Arc<Line>> {
            if badges {
                return worker.callout_mark(n.into(), false, style);
            }
            let text = self.rows.get(&n.into()).map_or_else(|| n.to_string(), |rows| lines(rows, &plan.styles.locale));
            let line = worker.mark(&text, &face, plan.styles.page.width)?;
            line.ok_or_else(|| crate::Error::Layout("list label declined".into()))
        };
        let widest = if let Some(width) = self.widest {
            width
        } else {
            let mut next = 1;
            let mut width = 0_f64;
            for i in self.items.clone() {
                if let Some(BlockKind::ListItem(_, 1, number)) = chapter.block(i).map(|b| &b.kind) {
                    let value = number.unwrap_or(next);
                    next = value.saturating_add(1);
                    width = width.max(set(value)?.natural);
                }
            }
            width
        };
        let line = set(n)?;
        self.widest = Some(widest);
        Ok(Some((line, widest)))
    }
}
