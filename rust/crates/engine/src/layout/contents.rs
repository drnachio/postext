//! Resolve one contents directive against the current outline and folios.
//! A generated entry is a flow item, so it travels through the same page
//! and column machinery as an authored paragraph.
mod format;
mod given;
mod groups;
mod line;
#[cfg(feature = "publication")]
mod logical;
mod resources;
use super::{Content, Control, Item, ListMarker, Plan, headings::HeadingSource, measure};
use crate::utf16::Utf16 as _;
use crate::{
    Block, BlockId, Composer, Diagnostic, Error, Line, Paragraph, ParagraphStyle, Result, Statistics,
    markup::Text,
    runtime::Job,
    style::{PageBreak, Rows, dim},
    vdt::{ContentsEntry, Generated, GeneratedKind, LineRole, Role},
};
pub(super) use format::base;
use format::{Format, Level};
pub(super) use line::join;
#[cfg(feature = "publication")]
pub(crate) use logical::Listing;

pub(super) fn divider_styles(styles: &crate::Styles, settings: &Value) -> Result<[ParagraphStyle; 2]> {
    Format::new(settings, styles, &styles.body)?.divider_styles()
}
use serde_json::Value;
use std::sync::Arc;

pub(super) fn listed(b: &Block, named: &Value) -> bool {
    match b.attrs.get("toc").map(String::as_str) {
        Some("false" | "no" | "0") => false,
        Some("true" | "yes" | "1") => true,
        _ => named["toc"] != false,
    }
}

#[derive(PartialEq)]
pub(super) struct Target {
    pub id: BlockId,
    pub number: Arc<str>,
    pub level: u8,
    pub numbered: bool,
    /// A heading kept out of the contents still names its place in a list of figures.
    pub listed: bool,
}
impl Target {
    pub fn part(id: BlockId, b: &Block) -> Self {
        let n = b.attrs.get("number").map_or("", |s| s.trim());
        Self { id, number: n.into(), numbered: !n.is_empty(), level: 0, listed: true }
    }
}

fn levels(s: &str) -> u8 {
    let mut mask = 0;
    for piece in s.split(|c: char| c == ',' || c.is_whitespace()) {
        let mut chars = piece.chars();
        let Some(a @ '1'..='6') = chars.next() else { continue };
        let b = match (chars.next(), chars.next(), chars.next()) {
            (None, None, None) => a,
            (Some('-' | '–'), Some(b @ '1'..='6'), None) => b,
            _ => continue,
        };
        for level in a.min(b)..=a.max(b) {
            mask |= 1 << (level as u8 - b'0');
        }
    }
    mask
}

impl Target {
    /// The entry without its page.
    fn resolve(&self, source: HeadingSource<'_>, format: &Format<'_>) -> Result<(ContentsEntry, Text)> {
        let b = source.chapters[self.id.chapter].block(self.id.index).ok_or(Error::InvalidPosition)?;
        let part = self.level == 0;
        let title = if part {
            let raw = b.attrs.get("title").map_or("", |s| s.trim());
            Text::plain(&crate::markup::part::running(raw).replace(['\n', '\u{2028}'], " "), 0)
        } else {
            let title = source.outline.title(self.id, b);
            title.contents_title(&crate::paragraph::titled(title, &source.styles.body))
        };
        let settings = &format.settings["subtitle"];
        let subtitle = if !part && settings["enabled"] == true {
            b.attrs
                .get(settings["attr"].as_str().unwrap_or("author"))
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(Arc::from)
        } else {
            None
        };
        let entry = ContentsEntry {
            target: self.id,
            level: self.level,
            number: self.number.clone(),
            numbered: self.numbered,
            title: title.value.clone(),
            subtitle,
            destination: None,
            label: None,
            leader: None,
            resource: None,
            continued: false,
            book: None,
        };
        Ok((entry, title))
    }

    fn place(&self, plan: &Plan<'_>, format: &Format<'_>) -> Result<(ContentsEntry, Text)> {
        let (mut entry, title) = self.resolve(plan.headings(), format)?;
        // Only a divider without its own page can point past its source.
        // An outline-only title must not take another heading's folio.
        let destination = if self.level == 0 {
            plan.labels.range(self.id..).next().filter(|(k, _)| k.chapter == self.id.chapter)
        } else {
            plan.labels.get_key_value(&self.id)
        };
        if let Some((k, label)) = destination {
            entry.destination = Some(*k);
            entry.label = Some(label.clone());
        }
        Ok((entry, title))
    }
}

/// The levels that a contents lists. Zero stands for the parts.
fn selection(b: &Block, format: &Format<'_>) -> impl Fn(u8) -> bool {
    let selected = levels(b.attrs.get("levels").map_or("", String::as_str));
    let parts = format.settings["parts"]["enabled"] != false;
    move |n| match n {
        0 => parts,
        1..=6 if selected != 0 => selected & (1u8 << n) != 0,
        1..=6 => format.lists(n),
        _ => false,
    }
}

pub(super) struct Layout<'a, 'p, 'q> {
    pub plan: &'a Plan<'p>,
    pub worker: &'a mut Composer,
    pub diagnostics: &'a mut Vec<Diagnostic>,
    pub stats: &'a mut Statistics,
    pub job: &'a Job<'q>,
    /// Set in the columns of a page, where a head can stand again.
    pub flowing: bool,
}

struct Row {
    entry: ContentsEntry,
    title: Text,
    marker: Option<Arc<Line>>,
}

/// A row with its styles, before the blocks of its list are known.
#[derive(Clone)]
struct Ready {
    entry: ContentsEntry,
    title: Text,
    style: ParagraphStyle,
    marker: Option<ListMarker>,
}

impl Ready {
    /// Zero for a part, the level of a heading, and one more than the
    /// last of them for a figure or a table.
    fn rank(&self) -> u8 {
        if self.entry.resource.is_some() { 7 } else { self.entry.level }
    }
}

impl Layout<'_, '_, '_> {
    pub fn append(
        &mut self,
        list: &mut Vec<Item>,
        id: BlockId,
        b: &Block,
        width: f64,
        at: &ParagraphStyle,
    ) -> Result<()> {
        let settings = &self.plan.doc.config()["toc"];
        let format = Format::new(settings, self.plan.main, at)?;
        if let Some(types) = b.attrs.get("of").and_then(|v| resources::types(v)) {
            return self.append_resources(list, id, b, width, &format, &types);
        }
        let include = selection(b, &format);
        let mut styles: [Option<Level>; 7] = Default::default();
        let mut rows = Vec::new();
        let entries: Vec<_> = match self.plan.outline.given.as_deref() {
            Some(book) => {
                let heads = book.heads.iter().enumerate().filter(|(_, h)| h.listed && include(h.level));
                heads.map(|(at, h)| h.row(at, &format)).collect()
            }
            None => {
                let targets = self.plan.outline.contents.iter().filter(|t| t.listed && include(t.level));
                targets.map(|t| t.place(self.plan, &format)).collect::<Result<_>>()?
            }
        };
        // Shape each included counter once. No title moves over its
        // neighbour when a wide ordinal appears late in the book.
        for (entry, title) in entries {
            self.job.cancel.check()?;
            let marker = if entry.level > 0 && entry.numbered && !entry.number.is_empty() {
                let slot = &mut styles[usize::from(entry.level)];
                let level = match slot {
                    Some(v) => v,
                    None => slot.insert(format.entry(entry.level, true)?),
                };
                let line = self.worker.mark(&entry.number, &level.marker, self.plan.styles.page.width)?;
                if let Some(line) = &line {
                    level.width = level.width.max(line.natural)
                }
                line
            } else {
                None
            };
            rows.push(Row { entry, title, marker });
        }
        let mut ready = Vec::with_capacity(rows.len());
        for Row { entry, title, marker } in rows {
            self.job.cancel.check()?;
            let n = entry.level;
            let (style, marker) = if n == 0 {
                (format.part()?, None)
            } else {
                let local;
                let level = match &styles[usize::from(n)] {
                    Some(v) if entry.numbered => v,
                    _ => {
                        local = format.entry(n, entry.numbered)?;
                        &local
                    }
                };
                level.beside(marker.as_ref())
            };
            ready.push(Ready { entry, title, style, marker });
        }
        self.set(list, id, b, ready, group_head(b, settings), width, &format)
    }

    /// Set the rows of a list, with those under a head kept on one column.
    #[allow(clippy::too_many_arguments)]
    fn set(
        &mut self,
        list: &mut Vec<Item>,
        id: BlockId,
        b: &Block,
        rows: Vec<Ready>,
        head: Option<u8>,
        width: f64,
        format: &Format<'_>,
    ) -> Result<()> {
        let ranks: Vec<_> = rows.iter().map(Ready::rank).collect();
        let blocks = head.map(|h| groups::blocks(&ranks, h, format.settings)).unwrap_or_default();
        let mark = groups::mark(self.plan, format.settings).filter(|_| self.flowing);
        let mut again = None;
        let mut parts = 0;
        let count = rows.len();
        for (i, mut row) in rows.into_iter().enumerate() {
            self.job.cancel.check()?;
            let end = if row.entry.level == 0 { 0 } else { b.length.utf16 };
            if row.entry.level == 0 {
                if parts > 0 && format.settings["parts"]["breakBefore"] == true {
                    list.push(Item::control(
                        id,
                        Control::Break { target: PageBreak::Page, force: false, manual: false },
                        self.plan.styles,
                    ));
                }
                parts += 1;
            }
            if let Some((head, rule)) = blocks.get(i).copied().flatten() {
                row.style.rows = Some(rule);
                if i == head {
                    again = mark.map(|mark| {
                        let (entry, title) = groups::repeated(&row.entry, &row.title, mark);
                        let mut style = row.style.clone();
                        style.rows = Some(rule.again());
                        Ready { entry, title, style, marker: row.marker.clone() }
                    });
                } else if i > head
                    && ranks[i] != 0
                    && let Some(head) = &again
                {
                    let end = if head.entry.level == 0 { 0 } else { end };
                    self.push(list, id, count + i, head.clone(), (width, end), format)?;
                }
            }
            self.push(list, id, i, row, (width, end), format)?;
        }
        Ok(())
    }

    /// One row, shaped as a paragraph of its own.
    fn push(
        &mut self,
        list: &mut Vec<Item>,
        id: BlockId,
        ordinal: usize,
        Ready { mut entry, title, mut style, marker }: Ready,
        (width, end): (f64, usize),
        format: &Format<'_>,
    ) -> Result<()> {
        style.rows.get_or_insert(Rows::Free);
        let Some(paragraph) = compose(self.worker, format, &mut entry, &title, &style, width, end)? else {
            return Ok(());
        };
        self.stats.measured += 1;
        measure::check(self.plan, id, &paragraph, &style, self.diagnostics)?;
        let marker = marker.map(|m| m.place(&paragraph));
        let text = if entry.level == 0 {
            title
        } else {
            title.contents_text(entry.label.as_deref(), entry.subtitle.as_deref())
        };
        let generated = Generated {
            ordinal,
            kind: GeneratedKind::Contents(Arc::new(entry)),
            design: None,
            code: None,
            text,
            before: false,
            source: 0..end,
        };
        list.push(Item {
            skip: 0.,
            id,
            role: Role::Navigation,
            anchor: None,
            style: Arc::new(style),
            content: Content::Text {
                paragraph,
                kind: LineRole::Generated,
                marker,
                generated: Some(Arc::new(generated)),
            },
        });
        Ok(())
    }
}

/// The head of the group that each row of a contents belongs to, where the
/// rows are kept with it.
pub(crate) fn groups_of(b: &Block, ranks: &[u8], settings: &Value) -> Vec<Option<usize>> {
    let blocks = group_head(b, settings).map(|head| groups::blocks(ranks, head, settings)).unwrap_or_default();
    blocks.into_iter().map(|row| row.map(|(head, _)| head)).collect()
}

fn group_rank(s: &str) -> Option<u8> {
    match s {
        "part" => Some(0),
        _ => s.parse().ok().filter(|v| (1..=6).contains(v)),
    }
}

fn group_head(b: &Block, settings: &Value) -> Option<u8> {
    if let Some(v) = b.attrs.get("keep") {
        let key = v.trim().to_ascii_lowercase();
        if matches!(key.as_str(), "false" | "none" | "off") {
            return None;
        }
        if let Some(h) = group_rank(&key) {
            return Some(h);
        }
    }
    let groups = &settings["groups"];
    if groups["keepTogether"] != true {
        return None;
    }
    let head = &groups["head"];
    head.as_u64()
        .and_then(|v| u8::try_from(v).ok())
        .filter(|v| (1..=6).contains(v))
        .or_else(|| group_rank(head.as_str().unwrap_or("part")))
}

// Generated material maps to the directive. Earlier lines have its
// leading insertion point, and secondary lines have its trailing one.
pub(super) fn stamp(line: &mut Line, start: usize, end: usize) {
    line.source = start..end;
    for glyph in Arc::make_mut(&mut line.glyphs) {
        glyph.source_start = start as u32;
        glyph.source_end = if glyph.cluster_end == glyph.cluster { start as u32 } else { end as u32 };
    }
}

fn compose(
    worker: &mut Composer,
    format: &Format<'_>,
    entry: &mut ContentsEntry,
    title: &Text,
    style: &ParagraphStyle,
    width: f64,
    end: usize,
) -> Result<Option<Paragraph>> {
    let depth = style.text.leading;
    if entry.level == 0 {
        // The generated part has no glyphs. In vertical text the spacer
        // keeps the design row's baseline. Horizontal placement resets it.
        let baseline = if style.writing.vertical() { 0.7 } else { 0.8 };
        let line = Line::spacer(style, width, depth, depth * baseline);
        return Ok(Some(Paragraph {
            opening: None,
            lines: vec![Arc::new(line)].into(),
            depth,
            substituted: false,
            emergency: false,
            runt: false,
            tightened: None,
        }));
    }
    let look = format.look(worker);
    let (label, subtitle) = (entry.label.clone(), entry.subtitle.clone());
    let more = [label.as_ref(), subtitle.as_ref()];
    let row = worker.contents_row(look, (title, style), more, (width, end), |worker| {
        row(worker, format, more, title, style, (width, end))
    })?;
    Ok(row.map(|(paragraph, leader)| {
        entry.leader = leader;
        paragraph
    }))
}

/// The lines of a title with its folio and its second line, and the leader.
fn row(
    worker: &mut Composer,
    format: &Format<'_>,
    [label, subtitle]: [Option<&Arc<str>>; 2],
    title: &Text,
    style: &ParagraphStyle,
    (width, end): (f64, usize),
) -> Result<Option<(Paragraph, Option<Arc<str>>)>> {
    let depth = style.text.leading;
    let em = style.text.size;
    let available = (width - style.indent).max(1.);
    let shape = |w: &mut Composer, room: f64| {
        let measure = style.indent + room.max(1.);
        w.short(title, style, measure)
    };
    let mut p = shape(worker, available)?;
    let Some(last) = p.lines.last() else { return Ok(None) };
    let label = label.map(AsRef::as_ref).filter(|v| !v.is_empty());
    let (reserved, gap) = line::reserve(format, em);
    if label.is_some() && last.natural + reserved + gap > available + 0.01 {
        let narrow = shape(worker, available - reserved - gap)?;
        if !narrow.lines.is_empty() {
            p = narrow
        }
    }
    let lines = Arc::make_mut(&mut p.lines);
    let Some((last, prior)) = lines.split_last_mut() else { return Ok(None) };
    for line in prior {
        stamp(Arc::make_mut(line), 0, 0);
    }
    let last = Arc::make_mut(last);
    let leader = if let Some(label) = label { line::finish(worker, format, last, label, em, available)? } else { None };
    stamp(last, 0, end);
    if let Some(subtitle) = subtitle {
        let sub = subtitle_style(format, style);
        let secondary = worker.plain(subtitle, &sub, width.max(sub.indent + 1.))?;
        let mut all = p.lines.to_vec();
        let offset = title.units() + label.map_or(0, |v| 1 + v.utf16_len()) + 1;
        p.substituted |= secondary.substituted;
        p.emergency |= secondary.emergency;
        for mut line in secondary.lines.iter().cloned() {
            let l = Arc::make_mut(&mut line);
            l.plain.start += offset;
            l.plain.end += offset;
            stamp(l, end, end);
            all.push(line);
        }
        p.lines = all.into();
    }
    p.depth = p.lines.len() as f64 * depth;
    Ok(Some((p, leader)))
}

// The normal paragraph cache is keyed by authored block. Several rows
// share this block, so reconstruct only the unplaced portion of this
// particular generated entry when a receiver changes its measure.
pub(super) fn remeasure(
    item: &mut Item,
    plan: &Plan<'_>,
    worker: &mut Composer,
    width: f64,
    cut: usize,
) -> Result<bool> {
    if super::book_index::remeasure(item, plan, worker, width, cut)?
        || super::glossary::remeasure(item, worker, width, cut)?
    {
        return Ok(true);
    }
    let Content::Text { paragraph, generated: Some(generated), .. } = &mut item.content else { return Ok(false) };
    let GeneratedKind::Contents(entry) = &generated.kind else { return Ok(false) };
    let settings = &plan.doc.config()["toc"];
    let format = Format::new(settings, plan.main, &item.style)?;
    let mut entry = (**entry).clone();
    let target = entry.target;
    let title = if entry.resource.is_some() || entry.continued || entry.book.is_some() {
        generated.text.head(entry.title.utf16_len().max(1))
    } else {
        let heading = plan.chapters[target.chapter].block(target.index).ok_or(Error::InvalidPosition)?;
        let heading = plan.outline.title(target, heading);
        heading.contents_title(&crate::paragraph::titled(heading, &plan.styles.body))
    };
    let first = paragraph.lines.get(cut).ok_or(Error::InvalidPosition)?.plain.start;
    let mut fresh = if first > title.units() {
        let sub = entry.subtitle.as_deref().ok_or(Error::InvalidPosition)?;
        let tail = crate::source::byte_of(sub, first.saturating_sub(generated.text.units() - sub.utf16_len()))
            .ok_or(Error::InvalidPosition)?;
        let sub_style = subtitle_style(&format, &item.style);
        let mut p = worker.plain(&sub[tail..], &sub_style, width.max(sub_style.indent + 1.))?;
        for l in Arc::make_mut(&mut p.lines) {
            stamp(Arc::make_mut(l), generated.source.end, generated.source.end);
        }
        p
    } else {
        let rest = if first == 0 { title } else { title.remainder(first)?.0 };
        let Some(p) = compose(worker, &format, &mut entry, &rest, &item.style, width, generated.source.end)? else {
            return Err(Error::Layout("contents entry lost its title during reflow".into()));
        };
        p
    };
    if cut > 0 {
        let mut lines = paragraph.lines[..cut].to_vec();
        for next in Arc::make_mut(&mut fresh.lines) {
            let line = Arc::make_mut(next);
            line.plain = line.plain.start + first..line.plain.end + first;
            lines.push(next.clone());
        }
        fresh.depth = lines.iter().map(|l| l.height).sum();
        fresh.lines = lines.into();
    }
    *paragraph = fresh;
    Arc::make_mut(generated).kind = GeneratedKind::Contents(Arc::new(entry));
    Ok(true)
}

fn subtitle_style(format: &Format<'_>, style: &ParagraphStyle) -> ParagraphStyle {
    let mut sub = format.subtitle.clone();
    sub.rows = Some(Rows::Free);
    let indent = dim(&format.settings["subtitle"]["indent"], style.dpi, style.text.size, 0.);
    sub.text.leading = style.text.leading;
    sub.first_indent = style.indent + indent;
    sub.indent = sub.first_indent;
    sub
}
