//! Blocks of a contents kept on one column: a head and the rows under
//! it. The head stands again over the rows that go on elsewhere.
use super::Plan;
use crate::{
    markup::{Marks, Runs, Text},
    style::{ContentsRow, Rows},
    vdt::ContentsEntry,
};
use serde_json::Value;

/// The block of each row, with the index of its head. `rank` is zero for
/// a part and the level of any other row.
pub(super) fn blocks(ranks: &[u8], head: u8, settings: &Value) -> Vec<Option<(usize, Rows)>> {
    let least = settings["groups"]["minEntriesAfterHead"].as_f64().map_or(2, |n| n.max(0.) as u32);
    let mut out = vec![None; ranks.len()];
    let mut close = |first: usize, at: usize, end: usize| {
        if end <= at + 1 {
            return;
        }
        for i in first..end {
            let part = match i {
                _ if i < at => ContentsRow::Above,
                _ if i == at => ContentsRow::Head,
                _ if ranks[i] == 0 => ContentsRow::Division,
                _ => ContentsRow::Entry,
            };
            out[i] = Some((at, Rows::Contents { group: at, least, part }));
        }
    };
    let mut open = None;
    for (i, &rank) in ranks.iter().enumerate() {
        if rank > head {
            continue;
        }
        if let Some((first, at)) = open.take() {
            close(first, at, i);
        }
        if rank == head {
            open = Some((i - usize::from(head > 0 && i > 0 && ranks[i - 1] == 0), i));
        }
    }
    if let Some((first, at)) = open {
        close(first, at, ranks.len());
    }
    out
}

/// The words after the title of a head set again, such as "(cont.)".
pub(super) fn mark<'a>(plan: &Plan<'a>, settings: &'a Value) -> Option<&'a str> {
    let again = &settings["groups"]["continuation"];
    if again["enabled"] == false {
        return None;
    }
    let own = again["mark"].as_str();
    Some(
        own.unwrap_or_else(|| crate::project::continued(&plan.styles.settings, &plan.styles.body.text.language).1)
            .trim(),
    )
}

pub(super) fn repeated(entry: &ContentsEntry, title: &Text, mark: &str) -> (ContentsEntry, Text) {
    let mut runs = Runs::default();
    runs.extend(title);
    if !mark.is_empty() {
        let gap = if runs.is_empty() || mark.chars().next().is_some_and(crate::markup::part::wide) { "" } else { " " };
        // A part row takes its words from its title alone.
        let italic = entry.level > 0;
        runs.push(&format!("{gap}{mark}"), &Marks { italic, ..Default::default() });
    }
    let text = runs.finish();
    let title = text.value.clone();
    (ContentsEntry { title, label: None, subtitle: None, continued: true, ..entry.clone() }, text)
}
