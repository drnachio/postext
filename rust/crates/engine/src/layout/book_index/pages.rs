//! The pages of an entry: sorted, each once, and joined into ranges.
use super::{End, Folios, Mark};
use crate::layout::places::Folio;

/// The passage an entry points to, from one mark to another or to itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::layout) struct Use {
    pub from: usize,
    pub to: usize,
    pub main: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::layout) struct Locator<'a> {
    pub from: &'a Folio,
    pub to: &'a Folio,
    pub main: bool,
    /// The mark it leads to.
    pub mark: usize,
}

/// Passages between a start and the end that closes it. An end without a
/// start and a start never closed stand for their own page.
#[derive(Default)]
pub(in crate::layout) struct Ranges {
    open: Vec<(usize, bool)>,
}

impl Ranges {
    /// The passage a mark sets, and whether it had no start.
    pub fn read(&mut self, n: usize, mark: &Mark) -> (Option<Use>, bool) {
        match mark.end {
            Some(End::Start) => {
                self.open.push((n, mark.main));
                (None, false)
            }
            Some(End::Close) => {
                let start = self.open.pop();
                let (from, main) = start.unwrap_or((n, false));
                (Some(Use { from, to: n, main: main || mark.main }), start.is_none())
            }
            None => (Some(Use { from: n, to: n, main: mark.main }), false),
        }
    }

    /// The starts that no mark closed.
    pub fn rest(self) -> impl Iterator<Item = Use> {
        self.open.into_iter().map(|(n, main)| Use { from: n, to: n, main })
    }
}

pub(in crate::layout) fn locators<'a>(uses: &[Use], folios: &'a Folios, merge: bool) -> Vec<Locator<'a>> {
    let place = |n: usize| folios.get(n).and_then(Option::as_ref);
    let mut all: Vec<_> = uses
        .iter()
        .filter_map(|u| {
            let (from, to) = (place(u.from)?, place(u.to)?);
            let (from, to, mark) = if from.page <= to.page { (from, to, u.from) } else { (to, from, u.to) };
            Some(Locator { from, to, main: u.main, mark })
        })
        .collect();
    all.sort_by_key(|l| (l.from.page, l.to.page, !l.main));
    let mut out: Vec<Locator<'_>> = Vec::with_capacity(all.len());
    for next in all {
        if let Some(last) = out.last_mut() {
            if next.from.page <= last.to.page {
                if next.to.page > last.to.page {
                    last.to = next.to;
                }
                last.main |= next.main;
                continue;
            }
            if merge
                && !last.main
                && !next.main
                && next.from.page == last.to.page + 1
                && next.from.format == last.from.format
            {
                last.to = next.to;
                continue;
            }
        }
        out.push(next);
    }
    out
}

/// The second number of a range. The style of Chicago leaves out the
/// digits it shares with the first (101–8, 321–28).
fn shortened<'a>(from: &str, to: &'a str) -> &'a str {
    let plain = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if !plain(from) || !plain(to) || from.len() != to.len() || from >= to {
        return to;
    }
    let tail = &from[from.len().saturating_sub(2)..];
    if from.trim_start_matches('0').len() < 3 || tail == "00" {
        return to;
    }
    let shared = from.bytes().zip(to.bytes()).take_while(|(a, b)| a == b).count();
    if tail.starts_with('0') { &to[shared..] } else { &to[shared.min(to.len() - 2)..] }
}

impl Locator<'_> {
    pub fn label(&self, dash: &str, chicago: bool) -> String {
        let (from, to) = (&*self.from.label, &*self.to.label);
        if self.from.page == self.to.page || from == to {
            return from.into();
        }
        format!("{from}{dash}{}", if chicago { shortened(from, to) } else { to })
    }
}
