//! Measured body columns share the enclosing box's typography. At
//! the top level the fence owns a transparent, splittable flow item.
mod cuts;
use super::{Block, BlockId, Color, Frame, Header, Plan, Rules, Scope, Text, dim};
use crate::{ParagraphStyle, style::TextLength};
use cuts::Breaks;
pub(super) use cuts::Distribution;
use std::sync::Arc;

const MAX: usize = 6;

/// Row count stays monotone across a whole box. At a cut through
/// parallel text retain each stream's progress too. At most one
/// group on the path from the outer frame can own those positions.
#[derive(Clone, Copy, Default)]
pub(in crate::layout) struct Cursor {
    pub row: usize,
    positions: [usize; MAX],
}

impl Cursor {
    pub fn at(row: usize) -> Self {
        Self { row, ..Self::default() }
    }

    pub(super) fn shifted(self, row: usize) -> Self {
        Self { row, ..self }
    }
}

#[derive(Clone, Copy)]
pub(in crate::layout) struct Span {
    pub start: Cursor,
    pub end: Cursor,
}

impl From<std::ops::Range<usize>> for Span {
    fn from(rows: std::ops::Range<usize>) -> Self {
        Self { start: Cursor::at(rows.start), end: Cursor::at(rows.end) }
    }
}

impl Span {
    pub fn lines(self) -> std::ops::Range<usize> {
        self.start.row..self.end.row
    }

    pub fn parallel(self) -> bool {
        self.start.positions != [0; MAX] || self.end.positions != [0; MAX]
    }
}

#[derive(Clone)]
pub(super) struct Group {
    /// Share the ordinary paragraph style across this group's streams.
    paragraph: Arc<ParagraphStyle>,
    pub inside: bool,
    pub count: usize,
    pub gap: f64,
    pub width: f64,
    pub rule: Option<(Color, f64)>,
    pub parallel: bool,
    narrow: bool,
    pub split: bool,
    keep_heading: bool,
    first: (usize, usize),
    breaks: Vec<usize>,
    cuts: Breaks,
    whole: Distribution,
}

// The format follows parseInt for count and one-based block starts.
// Saturate large counts before clamping to the supported interval.
fn integer(input: &str) -> Option<usize> {
    let s = input.trim_start();
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    let mut iter = digits.bytes().take_while(u8::is_ascii_digit).peekable();
    iter.peek()?;
    Some(if s.starts_with('-') {
        0
    } else {
        iter.fold(0usize, |n, c| n.saturating_mul(10).saturating_add(usize::from(c - b'0')))
    })
}

pub(in crate::layout) fn length(text: &str, dpi: f64, em: f64) -> Option<f64> {
    let s = text.trim();
    if s.starts_with('-') || s.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c.is_whitespace()).ends_with('.') {
        return None;
    }
    let value = TextLength::parse(s, dpi)?.pixels(em);
    (value.is_finite() && value <= 1e8).then_some(value)
}

impl Scope {
    pub(in crate::layout) fn columns(
        plan: &Plan<'_>,
        b: &Block,
        id: BlockId,
        (available, holder): (f64, Option<&crate::layout::flow::fixed::Format>),
        start: usize,
        parent: Option<&Self>,
        nested: bool,
    ) -> Self {
        let attr = |k: &str| b.attrs.get(k).map(String::as_str);
        let page = &plan.styles.page;
        let inside = parent.is_some();
        let own = holder.map_or(&plan.styles.body, |f| &f.body);
        let body = parent.map_or(own, |p| &p.body);
        let holder = holder.map(|f| f.columns(plan.styles));
        let em = body.text.size;
        let len = |k: &str| attr(k).and_then(|s| length(s, page.dpi, em));
        let span = !inside && holder.is_none() && attr("span") == Some("page");
        let inner = if span { page.writing.measure(page.content_area(0)) } else { available };
        let count = attr("count").and_then(integer).unwrap_or(2).clamp(1, MAX);
        let line = plan.main.body.text.leading;
        let line = holder.map_or(line, |(gap, ..)| gap);
        let default_gap = parent.map_or(if span { page.gutter } else { line }, |p| p.column_gap);
        let gap = len("gap").unwrap_or(default_gap);
        let width = ((inner - gap * (count - 1) as f64) / count as f64).max(1.);
        let breaks: Vec<_> = attr("breaks")
            .unwrap_or("")
            .split(',')
            .filter_map(integer)
            .filter(|&i| i > 1)
            .map(|i| i - 1)
            .take(count - 1)
            .collect();
        let parallel = !breaks.is_empty() && attr("flow") != Some("snake");
        let layout = &plan.styles.settings["layout"];
        let rule = attr("rule").filter(|&s| s != "false").map(|_| {
            let spec = &layout["columnRule"];
            (Color::read(&spec["color"], Color::BLACK), dim(&spec["lineWidth"], page.dpi, em, 1.).max(0.25))
        });
        let mut style: ParagraphStyle = body.as_ref().clone();
        style.before = len("marginTop").unwrap_or(0.);
        style.after = len("marginBottom").unwrap_or(if inside { 0. } else { body.after });
        style.span = span;
        style.snap = true;
        let first = (plan.styles.body.widows, plan.styles.body.orphans);
        let minimum = parent.map_or(first.0.max(first.1), |p| p.frame.minimum).max(1);
        let group = Group {
            paragraph: if count > 1 {
                Arc::new(ParagraphStyle { subcolumn: true, ..body.as_ref().clone() })
            } else {
                body.clone()
            },
            inside,
            count,
            gap,
            width,
            rule,
            parallel,
            narrow: width < 6. * em,
            breaks,
            first,
            split: !nested && layout["flowColumns"] != false,
            keep_heading: plan.styles.settings["headings"]["keepWithNext"] != false,
            cuts: Breaks::default(),
            whole: Distribution::default(),
        };
        let (words, lists) = holder.map_or((None, None), |(_, words, lists)| (words, lists));
        let name = if span { "__postext-flow-columns-page" } else { "__postext-flow-columns" };
        Self {
            id,
            start,
            style: Arc::new(style),
            anchor: attr("id").map(Into::into),
            body: body.clone(),
            text: parent.map_or_else(|| words.cloned().unwrap_or_default().into(), |p| p.text.clone()),
            lists: parent.map(|p| &p.lists).or(lists).cloned().unwrap_or_default(),
            column: inner,
            column_gap: default_gap,
            frame: Frame {
                end: id.index,
                style: Arc::from(name),
                span: if span { "page" } else { "column" },
                placement: "here",
                inner,
                left: 0.,
                top: 0.,
                bottom: 0.,
                trailing: 0.,
                first: Header::default(),
                next: Header::default(),
                onward: Header::default(),
                title: Arc::new(Text::plain("", 0)),
                title_origin: None,
                aside: None,
                floating: None,
                wrap: None,
                refused: None,
                asked: None,
                pin: None,
                label: false,
                printed: None,
                marks: None,
                width: inner,
                tab: None,
                look: crate::layout::looks::Look::CLEAR,
                stripe: None,
                barrier: false,
                keep: false,
                column: None,
                minimum,
                child_minimum: layout["boxChildSplitMinLines"].as_u64().unwrap_or(2).clamp(1, 1_000_000) as usize,
                rules: Rules::read(&plan.styles.settings),
                indivisible: vec![],
                snap_top: false,
                turned: false,
                mirror: plan.styles.body.rtl && !page.writing.vertical(),
                children: vec![],
                prefix: vec![0.],
                monotone: true,
                branches: vec![],
                group: Some(Box::new(group)),
                designed: false,
            },
        }
    }

    pub(in crate::layout) fn measure(&self) -> f64 {
        self.frame.group.as_ref().map_or(self.frame.inner, |g| g.width)
    }

    pub(in crate::layout) fn subcolumn(&self, style: &mut Arc<ParagraphStyle>) {
        let Some(g) = self.frame.group.as_ref().filter(|g| g.count > 1) else { return };
        if Arc::ptr_eq(style, &self.body) {
            *style = g.paragraph.clone();
        } else {
            Arc::make_mut(style).subcolumn = true;
        }
    }

    /// The depth that its sides and its title take from what it holds.
    pub(in crate::layout) fn margins(&self) -> f64 {
        let f = &self.frame;
        f.top + f.bottom + f.first.height + f.first.gap
    }

    pub(in crate::layout) fn is_group(&self) -> bool {
        self.frame.group.is_some()
    }
}

impl Frame {
    /// Whether columns run in it, at any depth.
    pub(in crate::layout) fn grouped(&self) -> bool {
        self.group.is_some()
            || self.items().any(|item| matches!(&item.content, crate::layout::Content::Inset(inner) if inner.grouped()))
    }

    /// Whether it is a group of columns, and not a box.
    pub(in crate::layout) fn is_group(&self) -> bool {
        self.group.is_some()
    }

    pub(in crate::layout) fn transparent_group(&self) -> bool {
        self.group.as_ref().is_some_and(|g| g.inside)
    }

    /// What a group of columns holds from a row on, in its order: each block,
    /// how far it stands from that row before the columns are cut, and how
    /// deep it is.
    pub(in crate::layout) fn galley(&self, from: usize) -> impl Iterator<Item = (&crate::layout::Item, f64, f64)> {
        let first = self.children.partition_point(|c| c.rows.end <= from);
        let base = self.prefix[from]
            + self.children.get(first).map_or(0., |c| if c.rows.start == from { c.before } else { 0. });
        self.children[first..].iter().map(move |c| {
            let start = self.prefix[c.rows.start] + c.before;
            (&c.item, (start - base).max(0.), self.prefix[c.rows.end] - start)
        })
    }

    /// The depth of the pictures of a group of columns that holds any.
    pub(in crate::layout) fn pictures(&self) -> Option<f64> {
        self.group.as_ref()?;
        let image = |c: &super::Child| match &c.item.content {
            crate::layout::Content::Display(d) => d.picture_height(),
            _ => None,
        };
        self.children.iter().filter_map(image).reduce(|a, b| a + b)
    }

    /// This group with its pictures at a share of their size.
    pub(in crate::layout) fn reduced(&self, doc: &crate::Document, mirror: bool, scale: f64) -> Self {
        let mut frame = self.clone();
        let Some(mut group) = frame.group.take() else { return frame };
        let children = std::mem::take(&mut frame.children);
        frame.prefix.truncate(1);
        frame.indivisible.clear();
        (frame.monotone, frame.designed) = (true, false);
        for child in children {
            let mut item = child.item;
            if let crate::layout::Content::Display(d) = &mut item.content
                && d.picture_height().is_some()
            {
                d.reduce_picture(doc, group.width, mirror, scale);
            }
            frame.push(item, child.before);
        }
        frame.branches.clear();
        group.divide(&frame);
        frame.group = Some(group);
        frame
    }

    /// The columns of a group whose lines were broken again from a cut on.
    pub(super) fn divide_rest(&mut self) {
        if let Some(mut group) = self.group.take() {
            group.breaks.clear();
            group.divide(self);
            self.group = Some(group);
        }
    }

    pub(super) fn finish_group(&mut self) {
        if let Some(mut group) = self.group.take() {
            group.prepare(self);
            self.group = Some(group);
        }
    }
}

impl Frame {
    /// Where a frame of a page can divide this: a group of columns, or a box
    /// that need not keep together or that no column of `full` can hold.
    /// Columns that run beside each other stay together.
    pub(in crate::layout) fn divide(&self, from: usize, room: f64, full: f64) -> Option<usize> {
        if self.group.as_ref().map_or(self.keep && self.depth(from..self.rows()) <= full + 0.01, |g| g.parallel) {
            return None;
        }
        self.cut(Cursor::at(from), room, full).map(|c| c.row)
    }

    pub(in crate::layout) fn column_group(
        &self,
        id: BlockId,
        writing: crate::WritingMode,
        body: crate::Rect,
        continued: bool,
    ) -> Option<crate::vdt::ColumnGroup> {
        use crate::vdt::{ColumnGroup, GroupColumn};
        let g = self.group.as_ref()?;
        let depth = writing.depth(body);
        // The first column stands where the lines of the document start.
        let x = |i: usize| if self.mirror { g.count - 1 - i } else { i } as f64 * (g.width + g.gap);
        let columns = (0..g.count)
            .map(|i| GroupColumn { bounds: writing.physical(body, x(i), 0., g.width, depth), children: 0..0 })
            .collect();
        let rules = if let Some((color, w)) = g.rule.filter(|_| depth > 0.) {
            (1..g.count)
                .map(|i| {
                    (writing.physical(body, i as f64 * (g.width + g.gap) - g.gap / 2. - w / 2., 0., w, depth), color)
                })
                .collect()
        } else {
            Box::default()
        };
        let closing = (self.end > id.index).then_some(BlockId { chapter: id.chapter, index: self.end });
        Some(ColumnGroup { block: id, closing, parallel: g.parallel, narrow: g.narrow, continued, columns, rules })
    }
}
