//! The rows that a longer book gives to a part of it that is set alone.
//! They have their folios, and lead to no block of the document.
use super::{Format, resources};
use crate::{
    Block, BlockId, CancellationToken, Result,
    book_context::{Head, Listed, Place},
    markup::Text,
    vdt::{BookRow, ContentsEntry},
};
use std::sync::Arc;

fn entry(place: &Place, level: u8, row: BookRow) -> ContentsEntry {
    ContentsEntry {
        target: BlockId::ELSEWHERE,
        level,
        title: "".into(),
        number: "".into(),
        numbered: false,
        subtitle: None,
        label: place.label.clone(),
        leader: None,
        destination: None,
        continued: false,
        resource: None,
        book: Some(Arc::new(BookRow { page: place.page, ..row })),
    }
}

impl Head {
    /// The row of the title or part number `at` of the book.
    pub(super) fn row(&self, at: usize, format: &Format<'_>) -> (ContentsEntry, Text) {
        let settings = &format.settings["subtitle"];
        let subtitle = self
            .attrs
            .get(settings["attr"].as_str().unwrap_or("author"))
            .filter(|_| self.level > 0 && settings["enabled"] == true)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty());
        let row = BookRow { palette: self.palette.clone(), head: Some(at), ..BookRow::default() };
        let entry = ContentsEntry {
            title: self.title.value.clone(),
            number: self.number.clone(),
            numbered: self.numbered,
            subtitle: subtitle.map(Arc::from),
            ..entry(&self.place, self.level, row)
        };
        (entry, self.title.clone())
    }
}

/// The rows of a list of figures, each with the title it opens under.
pub(super) fn figures<'a>(
    book: &Listed,
    b: &Block,
    format: &Format<'_>,
    types: &[&'a str],
    cancel: &CancellationToken,
) -> Result<Vec<resources::Row<'a>>> {
    let head = resources::head(b);
    let mut rows = Vec::new();
    let mut opened = 0;
    let mut pending = None;
    for figure in &book.figures {
        let Some(&group) = types.iter().find(|t| ***t == *figure.kind) else { continue };
        cancel.check()?;
        let between = book.heads.iter().enumerate().take(figure.before).skip(opened);
        for (at, title) in between {
            if head.is_some_and(|head| (1..=head).contains(&title.level)) {
                pending = (Some(title.level) == head).then_some((at, title));
            }
        }
        opened = figure.before;
        let own = &format.settings["lists"][group];
        let prefix = resources::prefixed(b, own).then_some(&*figure.prefix);
        let number = resources::numbered(prefix, &figure.number);
        let text = figure.words(|text| resources::sentence(text).filter(|_| resources::shortened(b, own)));
        let list = Some(Arc::from(group));
        let entry = ContentsEntry {
            title: text.value.clone(),
            numbered: !number.is_empty(),
            number,
            resource: Some(figure.id.clone()),
            ..entry(&figure.place, 1, BookRow { list: list.clone(), ..BookRow::default() })
        };
        let head = pending.take().map(|(at, title)| {
            let (mut entry, text) = title.row(at, format);
            // It leads to its title and has no folio.
            entry.label = None;
            entry.subtitle = None;
            if let Some(row) = &mut entry.book {
                Arc::make_mut(row).list = list;
            }
            (entry, text)
        });
        rows.push(resources::Row { head, entry, text: resources::held(text), group });
    }
    Ok(rows)
}
