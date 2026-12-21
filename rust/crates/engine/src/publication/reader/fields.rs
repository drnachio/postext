//! Borrow stops already resolved by the composer. Soft print wraps may
//! change in a reader. Only an authored break starts another logical row.
use super::{Book, N};
use crate::{Line, Result, TabAlign, TabLeaderKind, markup::Text};
use std::fmt::Write;

fn lines<'a>(book: &'a Book<'_>, i: usize, t: &'a Text) -> impl Iterator<Item = &'a Line> {
    let read = book.items[i].read;
    let locations =
        if read.first.last { std::slice::from_ref(&book.items[i].read.location) } else { book.view.locations(read.id) };
    locations
        .iter()
        .filter_map(move |&loc| {
            let f = book.view.fragment(loc)?;
            (book.locate(f, loc) == Some(i)).then_some(f)
        })
        .flat_map(|f| f.lines.iter())
        .filter_map(move |l| {
            (!l.line.tabs().is_empty() && read.line_text(l.role).is_some_and(|text| std::ptr::eq(text, t)))
                .then_some(l.line.as_ref())
        })
}

pub(super) fn any(book: &Book<'_>, i: usize) -> bool {
    book.items[i].read.text.is_some_and(|t| t.value.contains('\t') && lines(book, i, t).next().is_some())
}

#[derive(Clone, Copy)]
struct Gap {
    at: f64,
    width: f64,
    align: TabAlign,
    leader: &'static str,
    fill: bool,
    leading: bool,
    columns: bool,
}

// A break has no gap. Each entry consumes exactly one logical character,
// including consecutive literal tabs collapsed to a single display offset.
struct Cut {
    offset: usize,
    gap: Option<Gap>,
}

#[derive(Default)]
pub(super) struct Fields {
    cuts: Vec<Cut>,
    index: usize,
}

impl Fields {
    pub fn new(book: &Book<'_>, i: usize, text: &Text) -> Self {
        let mut stops = vec![];
        for line in lines(book, i, text) {
            let Some(em) = line.tab_em().filter(|v| *v > 0.) else { continue };
            let mut last = 0.;
            for t in line.tabs() {
                let leader = match t.leader.as_ref().map(|l| &l.kind) {
                    Some(TabLeaderKind::Rule) => " pt-leader-rule",
                    Some(TabLeaderKind::Text(_)) => " pt-leader-dots",
                    None => "",
                };
                let gap = Gap {
                    at: t.at / em,
                    width: (t.end - last) / em,
                    align: t.align,
                    leader,
                    fill: !leader.is_empty(),
                    leading: false,
                    columns: false,
                };
                stops.push((t.offset, gap));
                last = t.end;
            }
        }
        if stops.is_empty() {
            return Self::default();
        }
        stops.sort_by_key(|s| s.0);
        let mut next = stops.into_iter().peekable();
        let mut cuts = Vec::with_capacity(next.len());
        let mut start = 0;
        for (offset, code) in text.value.encode_utf16().enumerate() {
            if matches!(code, 10 | 0x2028 | 0x2029) {
                cuts.push(Cut { offset, gap: None });
                start = offset + 1;
            } else if code == 9 {
                let mut gap: Option<Gap> = None;
                while let Some((at, mut g)) = next.next_if(|(at, _)| *at <= offset) {
                    if at != offset {
                        continue;
                    }
                    if let Some(first) = gap {
                        g.width += first.width;
                        if g.leader.is_empty() {
                            g.leader = first.leader;
                            g.fill = first.fill;
                        }
                    }
                    g.leading = offset == start;
                    gap = Some(g);
                }
                if gap.is_some() {
                    cuts.push(Cut { offset, gap });
                }
            }
        }
        for row in cuts.split_mut(|cut| cut.gap.is_none()) {
            if let Some(last) = row.last_mut().and_then(|c| c.gap.as_mut()) {
                last.fill |= last.align != TabAlign::Start;
            }
            let columns = row.iter().all(|c| c.gap.is_none_or(|g| !g.fill))
                || (row.len() > 1 && row.iter().all(|c| c.gap.is_none_or(|g| g.leader.is_empty())));
            if let Some(first) = row.first_mut().and_then(|c| c.gap.as_mut()) {
                first.columns = columns;
                first.leading &= !first.fill && first.align == TabAlign::End;
            }
        }
        Self { cuts, index: 0 }
    }

    pub fn next(&self) -> Option<usize> {
        self.cuts.get(self.index).map(|c| c.offset)
    }
    fn gap(&self, n: usize) -> Option<Gap> {
        self.cuts.get(n).and_then(|c| c.gap)
    }
    fn previous(&self) -> Option<Gap> {
        self.index.checked_sub(1).and_then(|n| self.gap(n))
    }

    pub fn open(&self, out: &mut String) -> Result<()> {
        let prev = self.previous();
        let next = self.gap(self.index);
        if prev.is_none() && next.is_none_or(|g| g.leading) {
            return Ok(());
        }
        if prev.is_none() || prev.is_some_and(|p| p.leading) {
            let columns = if prev.or(next).is_some_and(|g| g.columns) { " pt-tab-cols" } else { "" };
            write!(out, r#"<span class="pt-tab-row{columns}">"#)?;
        }
        let end = prev.is_some_and(|g| !g.fill && g.align == TabAlign::End);
        let rest = !end && prev.is_some_and(|g| !g.fill) && !next.is_some_and(|g| g.fill);
        let class = if end {
            " pt-tab-end"
        } else if rest {
            " pt-tab-rest"
        } else {
            ""
        };
        write!(out, r#"<span class="pt-tab-part{class}""#)?;
        if let Some(p) = prev.filter(|g| g.leading) {
            write!(out, r#" style="width:{}em""#, N(p.at.max(0.)))?;
        } else if let Some(g) = next.filter(|g| !g.fill) {
            let name = if rest { "max-width" } else { "width" };
            write!(out, r#" style="{name}:{}em""#, N((g.width - 0.5).max(0.)))?;
        }
        out.push('>');
        Ok(())
    }
    pub fn close(&self, out: &mut String) {
        let next = self.gap(self.index);
        if self.previous().is_some() || next.is_some_and(|g| !g.leading) {
            out.push_str("</span>");
            if next.is_none() {
                out.push_str("</span>");
            }
        }
    }
    pub fn advance(&mut self, out: &mut String) -> Result<()> {
        self.close(out);
        if let Some(g) = self.gap(self.index) {
            if !g.leading {
                let class = if g.fill { "pt-tab-fill" } else { "pt-tab-gap" };
                out.push('\t');
                write!(out, r#"<span class="{class}{}" aria-hidden="true"></span>"#, g.leader)?;
            }
        } else if self.previous().is_none() && self.gap(self.index + 1).is_none() {
            out.push_str("<br/>");
        } else {
            out.push('\n');
        }
        self.index += 1;
        self.open(out)
    }
}
