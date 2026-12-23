//! Present the author's boundaries independently of printed page markers.
use super::{Book, N};
use crate::{Result, vdt::Role};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Classes {
    page: bool,
    tier: u8,
}

impl Classes {
    pub fn any(self) -> bool {
        self.page || self.tier != 0
    }

    pub fn write(self, out: &mut String, mut more: bool) -> Result<()> {
        if self.page {
            if more {
                out.push(' ');
            }
            out.push_str("pt-break-before");
            more = true;
        }
        if self.tier > 0 {
            if more {
                out.push(' ');
            }
            write!(out, "pt-space-{}", self.tier)?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Directives {
    // At most one entry per logical item. Caller visits in source order.
    entries: Vec<(usize, Classes)>,
    tiers: [bool; 3],
    page: bool,
}

impl Directives {
    pub fn record(&mut self, book: &Book<'_>, i: usize, previous: Option<usize>) {
        let item = &book.items[i].read;
        // Match the existing reading writer's paragraph and heading
        // path. Lists retain their boundary on the VDT.
        if !matches!(item.first.role, Role::Paragraph | Role::Heading(_)) {
            return;
        }
        let Some(boundary) = book.view.fragment_boundary(item.location) else { return };
        let page = boundary.page_break();
        let tier = if boundary.space_lines > 0. {
            let tier = boundary.space_lines.round().clamp(1., 3.) as u8;
            self.tiers[usize::from(tier - 1)] = true;
            tier
        } else {
            0
        };
        // The title and the first child travel together. The VDT
        // retains the actual source on the child.
        let index = previous
            .filter(|&j| {
                let p = &book.items[j].read;
                item.parent == Some(p.id) && p.first.callout.is_some()
            })
            .unwrap_or(i);
        self.page |= page;
        self.entries.push((index, Classes { page, tier }));
    }

    pub fn at(&self, index: usize) -> Classes {
        self.entries.binary_search_by_key(&index, |entry| entry.0).map(|n| self.entries[n].1).unwrap_or_default()
    }

    pub fn css(&self, css: &mut String, body: &crate::ParagraphStyle) -> Result<()> {
        if self.entries.is_empty() {
            return Ok(());
        }
        let round = |n: f64| (n * 1000.).round() / 1000.;
        let ratio = round(body.text.leading / body.text.size);
        for (i, &active) in self.tiers.iter().enumerate() {
            if active {
                let level = i + 1;
                writeln!(
                    css,
                    ".chapter .pt-space-{level}{{margin-block-start:{}rem}}",
                    N(round(level as f64 * ratio))
                )?;
            }
        }
        if self.page {
            writeln!(
                css,
                ".chapter .pt-break-before{{page-break-before:always;break-before:page;margin-block-start:{}rem}}",
                N(round((2. * ratio).max(2.)))
            )?;
        }
        Ok(())
    }
}
