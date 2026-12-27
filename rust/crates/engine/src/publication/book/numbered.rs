//! The numbers beside the lines of a listing with a name, and the items of
//! the list after it, which explain them.
use super::Book;
use crate::{BlockId, BlockKind, markup::ListKind, paragraph::listing, vdt::Role};
use std::{collections::BTreeMap, sync::OnceLock};

/// The numbers of one listing.
#[derive(Default)]
pub(in crate::publication) struct Numbers {
    /// The row of each one, the first that has it.
    pub rows: BTreeMap<u64, usize>,
    /// The numbers that have each row.
    pub places: BTreeMap<usize, Vec<u64>>,
    /// The page where a row with a number starts.
    pub pages: BTreeMap<usize, usize>,
    /// The item that explains it.
    pub items: BTreeMap<u64, usize>,
}

/// The listings with numbers, read once for all their pages and mentions.
#[derive(Default)]
pub(super) struct Listings(OnceLock<BTreeMap<usize, Numbers>>);

static NONE: Numbers =
    Numbers { rows: BTreeMap::new(), places: BTreeMap::new(), pages: BTreeMap::new(), items: BTreeMap::new() };

impl Book<'_> {
    fn listing_name(&self, item: usize) -> Option<&str> {
        let block = self.items.get(item)?.read.block;
        let id = block.attrs.get("id").filter(|_| matches!(block.kind, BlockKind::Code(_)))?.trim();
        (!id.is_empty()).then_some(id)
    }

    /// Without a name for the listing nothing leads to its numbers or on
    /// from them, as in 1.x.
    pub fn numbers(&self, item: usize) -> &Numbers {
        let all = self.listings.0.get_or_init(|| {
            let read = |item| Some((item, self.read_numbers(item)?));
            (0..self.items.len()).filter_map(read).collect()
        });
        all.get(&item).unwrap_or(&NONE)
    }

    fn read_numbers(&self, item: usize) -> Option<Numbers> {
        self.listing_name(item)?;
        let mut out = Numbers::default();
        let read = self.items[item].read;
        for (row, n) in listing::marks(read.block) {
            out.rows.entry(n).or_insert(row);
        }
        if out.rows.is_empty() {
            return None;
        }
        for (&n, &row) in &out.rows {
            out.places.entry(row).or_default().push(n);
        }
        for &at in self.view.locations(read.id) {
            for line in self.view.fragment(at).iter().flat_map(|f| f.lines.iter()) {
                if let Some(row) = line.line.listing.as_ref().filter(|p| !p.continued).map(|p| p.row)
                    && out.places.contains_key(&row)
                {
                    out.pages.entry(row).or_insert(at.page);
                }
            }
        }
        for index in read.id.index + 1.. {
            let Some(&at) = self.blocks.get(&BlockId { index, ..read.id }) else { break };
            let BlockKind::ListItem(kind, depth, number) = self.items[at].read.block.kind else { break };
            match (kind, depth) {
                (ListKind::Ordered, ..=1) => {
                    let n = number.map_or(out.items.len() as u64 + 1, u64::from);
                    out.items.entry(n).or_insert(at);
                }
                // An item in another.
                (_, 2..) if !out.items.is_empty() => (),
                _ => break,
            }
        }
        Some(out)
    }

    /// The listing and the number of an address such as `lst:name-3`.
    pub fn numbered(&self, key: &str) -> Option<(usize, u64)> {
        let written = super::heading::unescaped(key);
        let key = written.as_deref().unwrap_or(key).trim_start_matches('#');
        let (name, n) = key.rsplit_once('-')?;
        let n = n.parse().ok()?;
        let item = self.target(key)?;
        (self.listing_name(item) == Some(name)).then_some((item, n))
    }

    /// The address of a number that a note mentions. The text of the pages
    /// has the address in the mention; a cell of a table has none, as in 1.x.
    pub fn cited(&self, item: usize, span: &crate::markup::Span, n: &str) -> Option<String> {
        let read = self.items.get(item)?.read;
        if !matches!(read.first.role, Role::Note(_)) {
            return None;
        }
        let name = match span.attrs.get("of").map(|s| s.trim()).filter(|s| !s.is_empty()) {
            Some(of) => of,
            None => (0..read.id.index).rev().find_map(|index| {
                let at = *self.blocks.get(&BlockId { index, ..read.id })?;
                self.listing_name(at).filter(|_| listing::marks(self.items[at].read.block).next().is_some())
            })?,
        };
        Some(format!("{name}-{}", n.trim()))
    }

    /// The item of an address such as `lst:name-3-item`.
    pub(super) fn explanation(&self, key: &str) -> Option<usize> {
        let (item, n) = self.numbered(key.strip_suffix("-item")?)?;
        self.numbers(item).items.get(&n).copied()
    }
}
