//! The counts of pages that a design prints. A chapter of a book counts its
//! own pages in `{totalPages}`, and `{bookTotalPages}` counts all of them.
use crate::Styles;

/// The pages of the book, and those of the chapter that a page is in.
#[derive(Clone, Copy, Default, PartialEq)]
pub(in crate::layout) struct Extent {
    pub book: usize,
    pub chapter: usize,
}

impl Extent {
    /// A document that is all of its book.
    pub fn whole(pages: usize) -> Self {
        Self { book: pages, chapter: pages }
    }
}

/// The same counts as they are printed.
#[derive(Clone, Debug, Default)]
pub(crate) struct PageTotals {
    pub(in crate::layout) book: String,
    /// Those of the chapter, when it is not the whole book.
    pub(super) pages: Option<String>,
    /// Those of a longer book that this one goes on from.
    pub(super) whole: Option<String>,
}

impl PageTotals {
    pub(in crate::layout) fn new(styles: &Styles, count: Extent) -> Self {
        let number = |n: usize| styles.numerals.format(n as i64, "decimal");
        let before = styles.page.before;
        Self {
            book: number(count.book),
            pages: (count.chapter != count.book).then(|| number(count.chapter)),
            whole: styles.start.total.or((before > 0).then_some(before + count.book)).map(number),
        }
    }
    /// A text that stands for the count.
    #[cfg(feature = "publication")]
    pub fn marked(pages: &str) -> Self {
        Self { book: pages.into(), ..Self::default() }
    }
}

/// The last counts that were written.
#[derive(Default)]
pub(super) struct Total(Option<(Extent, PageTotals)>);

impl Total {
    pub fn get(&mut self, styles: &Styles, count: Extent) -> &PageTotals {
        if self.0.as_ref().is_none_or(|(n, _)| *n != count) {
            self.0 = Some((count, PageTotals::new(styles, count)));
        }
        &self.0.as_ref().unwrap().1
    }
}
