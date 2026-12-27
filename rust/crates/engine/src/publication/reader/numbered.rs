//! The number beside a line of code leads to the item that explains it. Like
//! the number itself, the link is not for assistive technology, which reads
//! the number at the item. `:conum[3]` and an address such as `#lst:name-3`
//! lead to the line.
use super::super::book::Numbers;
use super::{N, Reader, Xml};
use crate::{
    Page, PlacedLine, Result,
    vdt::{LineRole, Role},
};
use std::fmt::Write;

impl Reader<'_> {
    fn number_id(&self, item: usize, n: u64) -> String {
        format!("{}n{n}", self.book.items[item].key)
    }

    /// The address of the line that has the number of this one.
    pub(super) fn numbered_line(&self, key: &str) -> Option<String> {
        let (item, n) = self.book.numbered(key).filter(|&(item, _)| self.included(item))?;
        let all = self.book.numbers(item);
        let row = all.rows.get(&n)?;
        let mut part = self.part(item);
        if self.fixed {
            // A long listing goes on on later pages.
            part = *all.pages.get(row)?;
            #[cfg(feature = "course")]
            if self.unit.as_ref().is_some_and(|u| !u.pages.contains(&part)) {
                return None;
            }
        }
        Some(self.href(part, &self.number_id(item, n)))
    }

    /// The places of the numbers of a row, for the links that lead to it.
    pub(super) fn number_places(&self, out: &mut String, item: usize, all: &Numbers, row: usize, style: &str) {
        for n in all.places.get(&row).into_iter().flatten() {
            _ = write!(out, "<span id=\"{}\"{style}></span>", self.number_id(item, *n));
        }
    }

    /// The address of the item that explains a number.
    pub(super) fn explanation(&self, all: &Numbers, n: u64) -> Option<String> {
        all.items.get(&n).filter(|&&item| self.included(item)).map(|&item| self.link(item))
    }

    /// The links of a line of code over the drawing of its page, which has
    /// the numbers.
    pub(super) fn number_links(
        &self,
        out: &mut String,
        page: &Page,
        item: usize,
        all: &Numbers,
        line: &PlacedLine,
    ) -> Result<()> {
        let x = |v: f64| N(100. * v / page.bounds.width);
        let y = |v: f64| N(100. * v / page.bounds.height);
        let b = line.bounds;
        if let Some(row) = starts(line) {
            let style = format!(" style=\"position:absolute;left:{}%;top:{}%\"", x(b.x), y(b.y));
            self.number_places(out, item, all, row, &style);
        }
        let badge = line.line.runs.iter().find_map(|r| r.chip.as_deref()).filter(|c| &*c.style == "conum");
        if line.role != LineRole::Marker {
            return Ok(());
        }
        let Some(n) = badge.and_then(|c| c.text().trim_matches(|c: char| !c.is_ascii_digit()).parse().ok()) else {
            return Ok(());
        };
        if let Some(href) = self.explanation(all, n) {
            write!(
                out,
                r#"<a class="pt-conum" data-value="{n}" aria-hidden="true" tabindex="-1" href="{}" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%"></a>"#,
                Xml(&href),
                x(b.x),
                y(b.y),
                x(b.width),
                y(b.height)
            )?;
        }
        Ok(())
    }

    pub(super) fn listing_numbers(&self, item: usize, role: &Role) -> Option<&Numbers> {
        (*role == Role::Code).then(|| self.book.numbers(item))
    }
}

/// The row of a listing that starts in this line.
fn starts(line: &PlacedLine) -> Option<usize> {
    line.line.listing.as_ref().filter(|part| !part.continued).map(|part| part.row)
}
