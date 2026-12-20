//! Placement through the existing pagination kernel. Read the solver's
//! slices once, then retain only directly addressable physical fragments.
mod balance;
mod bands;
pub(super) mod fixed;
mod floats;
mod notes;
mod panels;
mod region;
pub(super) use region::isolated_page;

use super::{Content, Control, Item, Plan, furniture, objects, outline::number};
use crate::{
    Column, Composer, Diagnostic, Error, Fragment, Page, PlacedLine, Rect, Result, Stage, Statistics, Transform,
    runtime::Job,
    style::PageBreak,
    vdt::{LineRole, PageRole, Role},
};
use postext_layout::paginate::*;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Debug)]
struct Slice {
    item: usize,
    page: usize,
    column: usize,
    lines: Range<usize>,
    y: f64,
    depth: f64,
    wide: bool,
    floating: bool,
}
#[derive(Default)]
struct Pagination {
    slices: Vec<Slice>,
    numbers: BTreeMap<usize, (i64, String)>,
    caps: BTreeMap<usize, f64>,
    parity_blanks: Vec<usize>,
    fixed: BTreeMap<usize, (usize, usize)>,
    space: floats::Space,
}
struct Geometry<'a> {
    styles: &'a crate::Styles,
    max_pages: usize,
}

#[derive(Default)]
struct Flow {
    cursor: FlowCursor,
    top: f64,
    balance: bool,
    ints: Vec<u32>,
    dimensions: Vec<f64>,
    output: FlowRunOutput,
}
impl Flow {
    fn page(&mut self, how: PageBreak, ncol: u32, out: &mut Pagination) {
        let occupied = self.cursor.blocks_in_col != 0 || self.cursor.used_height > FIT_EPS || self.top != 0.0;
        if how == PageBreak::Column && self.cursor.col_index + 1 < ncol {
            self.cursor = FlowCursor {
                page_index: self.cursor.page_index,
                col_index: self.cursor.col_index + 1,
                ..FlowCursor::default()
            };
            return;
        }
        let mut p = self.cursor.page_index;
        if occupied || self.cursor.col_index != 0 || how == PageBreak::Column {
            p += 1
        }
        if how == PageBreak::Odd && !p.is_multiple_of(2) || how == PageBreak::Even && p.is_multiple_of(2) {
            out.parity_blanks.push(p as usize);
            p += 1
        }
        self.cursor = FlowCursor { page_index: p, ..FlowCursor::default() };
        self.top = 0.0;
    }

    fn pack(&mut self, plan: &Geometry<'_>, items: &[Item], grid: f64) {
        self.ints.clear();
        self.dimensions.clear();
        let body = &plan.styles.settings["bodyText"];
        for (i, item) in items.iter().enumerate() {
            let style = &item.style;
            let next = items.get(i + 1);
            let next_heading = next.is_some_and(|n| matches!(n.role, Role::Heading(_)));
            let heading_run = next_heading && matches!(item.role, Role::Heading(_));
            let mut flags = BLK_FLAG_COLLAPSE_TOP_MARGIN;
            for (on, bit) in [
                (item.splittable(), BLK_FLAG_CAN_SPLIT),
                (style.orphans > 1, BLK_FLAG_AVOID_ORPHANS),
                (style.widows > 1, BLK_FLAG_AVOID_WIDOWS),
                (matches!(item.role, Role::Heading(_)), BLK_FLAG_IS_HEADING),
                // The kernel uses this flag both on the title (look ahead)
                // and on the following block (roll back a trailing title).
                (
                    style.keep_next
                        || i > 0 && matches!(items[i - 1].role, Role::Heading(_)) && items[i - 1].style.keep_next,
                    BLK_FLAG_KEEP_WITH_NEXT,
                ),
                (style.snap && !heading_run, BLK_FLAG_SNAP_TO_GRID),
                (next.is_some(), BLK_FLAG_HAS_NEXT),
                (next_heading, BLK_FLAG_NEXT_IS_HEADING),
                (plan.styles.settings["headings"]["keepWithNextSplit"] == "rules", BLK_FLAG_KEEP_WITH_NEXT_RULES),
                (
                    match &item.content {
                        Content::Inset(frame) => frame.snap_top,
                        _ if matches!(item.role, Role::Formula) => {
                            plan.styles.settings["math"]["snapTopToGrid"] == true
                        }
                        _ => body["snapTopToGrid"] == true,
                    },
                    BLK_FLAG_SNAP_TOP_TO_GRID,
                ),
            ] {
                if on {
                    flags |= bit
                }
            }
            // The threshold is in body lines. Even a one-line successor
            // needs the configured room after a heading in mid-column.
            let minimum = plan.styles.body.widows.max(1);
            self.ints.extend_from_slice(&[
                item.lines() as u32,
                flags,
                style.widows as u32,
                style.orphans as u32,
                minimum as u32,
                0,
            ]);
            let height = item.height().max(0.01);
            // The grid absorbs part of the gap below an inline resource.
            // Carry the rest to the next item so it collapses at a column
            // break and with the next item's own top margin.
            let owed = if i > 0
                && matches!(&items[i-1].content,Content::Display(d) if d.floating.is_none())
                && plan.styles.settings["layout"]["inlineResourceGap"] != "above"
            {
                grid
            } else {
                0.
            };
            self.dimensions.extend_from_slice(&[
                height,
                style.before.max(owed),
                style.after.max(0.0),
                body["widowPenalty"].as_f64().unwrap_or(1000.0),
                body["orphanPenalty"].as_f64().unwrap_or(1000.0),
                body["slackWeight"].as_f64().unwrap_or(10.0),
            ]);
            debug_assert!(grid.is_finite());
        }
    }

    fn run(
        &mut self,
        plan: &Geometry<'_>,
        items: &[Item],
        offset: usize,
        config: FlowRunConfig,
        space: &floats::Space,
        out: &mut Pagination,
    ) -> Result<usize> {
        let wide = items[0].style.span && config.cols_per_page > 1;
        self.pack(plan, items, config.baseline_grid);
        let section = self.cursor.page_index;
        let mut cfg = config;
        let mut begins = self.cursor;
        if wide {
            if begins.col_index != 0 || begins.blocks_in_col != 0 {
                let max = out
                    .slices
                    .iter()
                    .rev()
                    .take_while(|s| s.page == section as usize)
                    .map(|s| s.y + s.depth - space.top(section, s.column as u32))
                    .fold(self.top, f64::max);
                self.top = 0.;
                begins = FlowCursor {
                    page_index: section,
                    used_height: max,
                    blocks_in_col: 1,
                    pending_spacing: self.cursor.pending_spacing,
                    ..FlowCursor::default()
                };
            }
            cfg.cols_per_page = 1;
        }
        // A spanning opener reserves only the top band of its own page.
        let limits = space.limits(section, self.top, config, wide);
        let solve = |cap: f64, buf: &mut FlowRunOutput| {
            // A trial closing band is measured from the top of each
            // column. A top float spends part of that trial height.
            let mut probe = std::borrow::Cow::Borrowed(limits.as_ref());
            if !wide
                && cap < cfg.col_height
                && limits.iter().any(|f| f.page == section && space.top(f.page, f.column) > 0.)
            {
                for f in probe.to_mut().iter_mut().filter(|f| f.page == section) {
                    f.height = f.height.min((cap - space.top(f.page, f.column)).max(0.));
                }
            }
            paginate_in_frames(
                items.len(),
                &self.ints,
                &self.dimensions,
                FlowRunConfig { col_height: cap, ..cfg },
                begins,
                buf,
                &probe,
            )
        };
        solve(cfg.col_height, &mut self.output);
        if self.output.blocks_consumed == 0 {
            return Err(Error::Layout("flow kernel could not advance".into()));
        }
        if !wide
            && cfg.cols_per_page > 1
            && self.balance
            && space.can_balance(section)
            && begins.blocks_in_col == 0
            && begins.col_index == 0
            && self.output.cursor.page_index == section
            && !items.is_empty()
        {
            let reserved = space.occupancy(section, cfg.cols_per_page);
            let target = balance::cap(&self.output, cfg, items, &solve, reserved);
            if let Some(cap) = target {
                solve(cap, &mut self.output);
                out.caps.insert(section as usize, cap + self.top);
            }
        }
        let consumed = self.output.blocks_consumed as usize;
        let mut last_page = section as usize;
        for (loc, geo) in self
            .output
            .slices_u32
            .as_chunks::<SLICE_U32_STRIDE>()
            .0
            .iter()
            .zip(self.output.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter())
        {
            let p = loc[2] as usize;
            if p >= plan.max_pages {
                return Err(Error::Limit("pages"));
            }
            let start = loc[4] as usize;
            let index = loc[0] as usize;
            let top = if p == section as usize { self.top } else { 0.0 };
            out.slices.push(Slice {
                item: offset + index,
                page: p,
                column: loc[3] as usize,
                lines: match &items[index].content {
                    Content::Inset(frame) => 0..frame.rows(),
                    _ => start..loc[5] as usize,
                },
                y: top + geo[0] + space.offset(loc[2], loc[3], wide),
                floating: false,
                depth: geo[3],
                wide,
            });
            last_page = p;
        }
        self.cursor = self.output.cursor;
        if last_page != section as usize {
            self.top = 0.0
        }
        if wide {
            self.top += self.cursor.used_height;
            // A spanning embed ends its own flow run. The ordinary
            // before-space collapse in pack() cannot see across runs.
            if matches!(&items[0].content,Content::Display(d) if d.floating.is_none())
                && plan.styles.settings["layout"]["inlineResourceGap"] != "above"
            {
                self.top += config.baseline_grid;
            }
            self.cursor = FlowCursor { page_index: self.cursor.page_index, ..FlowCursor::default() };
        }
        Ok(consumed)
    }
}

fn placement(plan: &Geometry<'_>, items: &[Item], job: &Job<'_>) -> Result<Pagination> {
    placement_with(plan, items, &floats::Space::default(), job)
}

fn placement_with(plan: &Geometry<'_>, items: &[Item], space: &floats::Space, job: &Job<'_>) -> Result<Pagination> {
    let page = &plan.styles.page;
    let frames = page.frames(0, plan.styles.body.rtl);
    let columns = if page.flow { frames.len() as u32 } else { 1 };
    let grid = plan.styles.body.text.leading;
    let config = FlowRunConfig {
        col_height: page.writing.depth(frames[0]),
        baseline_grid: grid,
        body_line_height: grid,
        cols_per_page: columns,
    };
    let mut out = Pagination::default();
    let mut flow = Flow::default();
    let mut i = 0;
    while i < items.len() {
        job.cancel.check()?;
        let item = &items[i];
        if let Content::Control(c) = &item.content {
            match c {
                Control::Break(how) => flow.page(*how, columns, &mut out),
                Control::Sheets(set) => {
                    flow.page(if set.spread { PageBreak::Even } else { PageBreak::Page }, columns, &mut out);
                    let start = flow.cursor.page_index as usize;
                    let end = start
                        .checked_add(set.pages.len())
                        .filter(|&n| n <= plan.max_pages && n <= u32::MAX as usize)
                        .ok_or(Error::Limit("pages"))?;
                    for (n, p) in (start..end).enumerate() {
                        out.fixed.insert(p, (i, n));
                    }
                    flow.cursor = FlowCursor { page_index: end as u32, ..FlowCursor::default() };
                }
                Control::Number { start, format } => {
                    out.numbers.insert(flow.cursor.page_index as usize, (*start, format.clone()));
                }
                Control::Skip(amount) => {
                    flow.cursor.used_height = (flow.cursor.used_height + amount).min(config.col_height);
                }
            }
            i += 1;
            continue;
        }
        if item.style.break_before != PageBreak::Auto {
            flow.page(item.style.break_before, columns, &mut out)
        }
        let wide = item.style.span && columns > 1;
        let mut end = i + 1;
        if panels::can_split(item, config) {
            flow.split_panel(plan, (item, i), config, space, &mut out, job)?;
            i += 1;
            continue;
        }
        if !wide {
            while end < items.len()
                && !panels::can_split(&items[end], config)
                && end - i < 4096
                && items[end].style.break_before == PageBreak::Auto
                && !items[end].style.span
                && items[end].lines() > 0
            {
                end += 1;
            }
        }
        if flow.cursor.page_index as usize >= plan.max_pages {
            return Err(Error::Limit("pages"));
        }
        // A manual column break fixes the starting column of the next
        // run. It is not the end of a balanced band.
        flow.balance = page.balance
            && !items.get(end).is_some_and(|next| {
                panels::can_split(next, config)
                    || matches!(next.content, Content::Control(Control::Break(PageBreak::Column)))
                    || next.style.break_before == PageBreak::Column
                    || end - i == 4096
            });
        i += flow.run(plan, &items[i..end], i, config, space, &mut out)?;
    }
    panels::balance_tails(plan, items, &mut out, config);
    Ok(out)
}

fn fragment(plan: &Geometry<'_>, item: &Item, slice: &Slice, frame: Rect) -> Fragment {
    let writing =
        if matches!(item.content, Content::Text { .. }) { item.style.writing } else { plan.styles.page.writing };
    let (depth, count) = match &item.content {
        Content::Inset(inset) => (inset.depth(slice.lines.clone()), inset.rows()),
        _ => (slice.depth, item.lines()),
    };
    let mut bounds = writing.physical(frame, 0.0, slice.y, writing.measure(frame), depth);
    let mut transform = Transform::IDENTITY;
    let mut callout = None;
    let mut lines = Vec::new();
    let mut object = None;
    match &item.content {
        Content::Text { paragraph, kind, marker, .. } => {
            if let Some(line) = marker
                && slice.lines.start == 0
            {
                let start = if item.style.rtl && !writing.vertical() {
                    bounds.width - line.offset - line.natural
                } else {
                    line.offset
                };
                let area = writing.physical(bounds, start, 0.0, line.natural, line.height);
                lines.push(PlacedLine { bounds: area, line: line.clone(), role: LineRole::Marker });
            }
            let mut depth = 0.0;
            for line in &paragraph.lines[slice.lines.clone()] {
                if let Some(label) = line.listing.as_ref().and_then(|s| s.label.as_ref()) {
                    let b = writing.physical(bounds, label.offset, depth, label.natural, label.height);
                    lines.push(PlacedLine { bounds: b, line: label.clone(), role: LineRole::Marker });
                }
                let b = writing.physical(bounds, line.offset, depth, line.natural, line.height);
                lines.push(PlacedLine { bounds: b, line: line.clone(), role: *kind });
                depth += line.height;
            }
        }
        Content::Display(d) => {
            match d.frame {
                Some(objects::Frame::Narrow { offset, width }) => {
                    bounds.x += offset;
                    bounds.width = width;
                }
                Some(objects::Frame::Upright { offset, width, height, .. }) => {
                    if writing == crate::WritingMode::VerticalRl {
                        bounds.x = bounds.right() - width;
                    }
                    bounds.y += offset;
                    bounds.width = width;
                    bounds.height = height;
                }
                Some(objects::Frame::Turn { clockwise, width, height }) => {
                    let page = &plan.styles.page;
                    let right = page.mirror && ((slice.page % 2 == 1) != page.right_binding);
                    let x = if right { bounds.right() - height } else { bounds.x };
                    let y = bounds.y;
                    transform = if clockwise {
                        Transform([0., 1., -1., 0., x + height, y])
                    } else {
                        Transform([0., -1., 1., 0., x, y + width])
                    };
                    bounds = Rect::new(0., 0., width, height);
                }
                None => (),
            }
            let delta = bounds.origin();
            lines
                .extend(d.lines.iter().map(|line| PlacedLine { bounds: line.bounds.translate(delta), ..line.clone() }));
            object = d.object.as_deref().map(|o| Arc::new(objects::translated(o, delta)));
        }
        Content::Inset(frame) => {
            callout = Some(Arc::new(frame.placed(writing, bounds, slice.lines.clone())));
        }
        Content::Control(_) => unreachable!("no geometry for a control"),
    }
    Fragment {
        parent: None,
        callout,
        generated: match &item.content {
            Content::Text { generated, .. } => generated.clone(),
            _ => None,
        },
        resource_note: match &item.content {
            Content::Display(d) => d.resource_note.clone(),
            _ => None,
        },
        caption: match &item.content {
            Content::Display(d) => d.caption.clone(),
            _ => None,
        },
        block: item.id,
        floating: slice.floating,
        role: item.role.clone(),
        column: slice.column,
        bounds,
        lines: lines.into(),
        object,
        first_line: slice.lines.start,
        last: slice.lines.end == count,
        transform,
        language: item.style.text.language.clone(),
        anchor: item.anchor.clone(),
    }
}

fn append(
    plan: &Geometry<'_>,
    item: &Item,
    s: &Slice,
    piece: Fragment,
    ids: &mut Vec<usize>,
    fragments: &mut Vec<Fragment>,
) {
    let owner = fragments.len();
    ids.push(owner);
    fragments.push(piece);
    let Content::Inset(inset) = &item.content else { return };
    let body = fragments[owner].callout.as_ref().unwrap().body;
    for (child, lines, y, depth) in inset.pieces(s.lines.clone()) {
        let local = Slice { lines, y, depth, ..*s };
        let mut f = fragment(plan, child, &local, body);
        f.parent = Some(owner);
        f.column = fragments[owner].column;
        append(plan, child, &local, f, ids, fragments);
    }
    let end = fragments.len();
    let bounds = fragments[owner].bounds;
    let highlights = fragments[owner + 1..end]
        .iter()
        .filter(|f| f.parent == Some(owner) && f.role == crate::vdt::Role::Code)
        .flat_map(|f| f.lines.iter())
        .filter_map(|line| {
            let color = line.line.listing.as_ref()?.highlight?;
            let band = if line.line.writing.vertical() {
                Rect { y: bounds.y, height: bounds.height, ..line.bounds }
            } else {
                Rect { x: bounds.x, width: bounds.width, ..line.bounds }
            };
            Some((band, color))
        })
        .collect();
    let frame = Arc::make_mut(fragments[owner].callout.as_mut().unwrap());
    frame.children = owner + 1..end;
    frame.highlights = highlights;
}

pub(super) fn paginate(
    plan: &Plan<'_>,
    worker: &mut Composer,
    mut items: Vec<Item>,
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut super::Working<'_>,
    job: &mut Job<'_>,
) -> Result<Vec<Arc<Page>>> {
    let style = &plan.styles.page;
    let geometry = Geometry { styles: plan.styles, max_pages: plan.max_pages };
    let floats = floats::Floats::collect(&mut items, plan);
    let mut placed = floats.place(&geometry, &items, job, diagnostics)?;
    work.sensitive.clear();
    if plan.styles.settings["headings"]["balancing"]["enabled"] != false
        && balance::loosen(plan, worker, &mut items, &placed, stats, &mut work.sensitive, job)?
    {
        placed = floats.place(&geometry, &items, job, diagnostics)?;
    }
    let count =
        placed.slices.last().map_or(1, |s| s.page + 1).max(placed.fixed.last_key_value().map_or(0, |(&k, _)| k + 1));
    let mut pages = Vec::with_capacity(count);
    let mut from = 0;
    let mut number_at = style.first_number;
    // The first page of a journal article can continue a volume's folios.
    // An authored start, the historical pin and page directives take precedence.
    if number_at == 1
        && plan.styles.settings["page"]["pageNumbering"]["fromArticle"] != false
        && let Some(chapter) = plan.chapters.first()
    {
        let value = &chapter.front.metadata["article"]["fpage"];
        let number = value.as_i64().or_else(|| {
            let digits = value.as_str()?.trim();
            digits.bytes().all(|b| b.is_ascii_digit()).then(|| digits.parse::<i64>().ok()).flatten()
        });
        if let Some(n) = number.filter(|n| (1..=9_007_199_254_740_991).contains(n)) {
            number_at = n
        }
    }
    let mut format: Arc<str> = style.numbering.as_str().into();
    let mut heading = String::new();
    let mut cache = furniture::Cache::default();
    job.send(Stage::Paginate, items.len(), Some(items.len()))?;
    for index in 0..count {
        job.cancel.check()?;
        if let Some((n, f)) = placed.numbers.get(&index) {
            number_at = *n;
            format = f.as_str().into()
        }
        let label = number(number_at, &format);
        let sheet = placed.fixed.get(&index).and_then(|&(i, n)| {
            let Content::Control(Control::Sheets(set)) = &items[i].content else { return None };
            set.pages.get(n)
        });
        let style = sheet.map_or(style, |s| &s.style);
        let frames = style.frames(index, plan.styles.body.rtl);
        let mut fragments = vec![];
        let content = style.content_area(index);
        let mut bands = bands::Bands::new(&placed, index, content, style.writing, frames);
        while from < placed.slices.len() && placed.slices[from].page == index {
            let s = &placed.slices[from];
            from += 1;
            let item = &items[s.item];
            if matches!(item.role, Role::Heading(1)) {
                heading = plan.chapters[item.id.chapter].block(item.id.index).unwrap().text.value.to_string();
            }
            let frame = bands.rect(s, item);
            let piece = fragment(&geometry, item, s, frame);
            if let Content::Display(d) = &item.content
                && let Some(objects::Frame::Upright { ignored, .. }) = d.frame
            {
                let code = if ignored {
                    Some(("rotateIgnoredVertical", "an upright resource in vertical flow cannot turn again"))
                } else if d.floating.is_none()
                    && s.page > 0
                    && s.item > 0
                    && items[s.item - 1].lines() != 0
                    && s.y < FIT_EPS
                    && fragments.is_empty()
                {
                    Some(("resourceMoved", "the inline resource moved to a fresh frame"))
                } else {
                    None
                };
                if let Some((code, message)) = code {
                    let mut finding = Diagnostic::warning(code, message);
                    finding.source = plan.chapters[item.id.chapter].range(item.id.index);
                    finding.page = Some(index);
                    diagnostics.push(finding);
                }
            }
            if s.y + s.depth > style.writing.depth(frame) + FIT_EPS {
                let mut d = Diagnostic::warning("frame-overflow", format!("block extends beyond frame {}", s.column));
                d.page = Some(index);
                d.source = plan.chapters[item.id.chapter].range(item.id.index);
                diagnostics.push(d)
            }
            bands.push(&geometry, item, s, piece, &mut fragments);
        }
        let mut columns = bands.finish();
        let areas = notes::finish(plan.styles, &columns, &mut fragments);
        if let Some(leaf) = sheet {
            if !fragments.is_empty() {
                return Err(Error::Layout("float overlaps a reserved template sheet".into()));
            }
            columns = leaf.columns.clone();
            for f in leaf.fragments.iter().filter(|f| matches!(f.role, Role::Heading(1))) {
                heading = plan.chapters[f.block.chapter].block(f.block.index).unwrap().text.value.to_string();
            }
        }
        // An empty opening page preceding a plate is still a body
        // page. Only a parity break inserts a blank into the book.
        let role = if fragments.is_empty() && placed.parity_blanks.binary_search(&index).is_ok() {
            PageRole::Blank
        } else {
            PageRole::Body
        };
        let mut page = Page {
            index,
            number: number_at,
            label: label.into(),
            number_format: format.clone(),
            role,
            composed: sheet.map(|leaf| leaf.info.clone()),
            bounds: style.sheet(),
            trim: style.trim(),
            bleed: style.bleed(),
            cut_lines: style.cut_lines.clone(),
            content,
            background: style.background,
            columns,
            fragments: sheet.map_or_else(|| fragments.into(), |s| s.fragments.clone()),
            note_areas: areas.into(),
            decorations: Arc::default(),
            decoration_sources: Arc::default(),
        };
        // A parity blank has no body but still belongs to the master.
        let mut pieces = cache.compose(plan, worker, &page, &heading, count)?;
        for area in page.note_areas.iter() {
            if let Some((rect, color)) = area.rule {
                pieces.push((crate::vdt::Decoration::Fill(rect, color), crate::vdt::DecorationSource::NoteRule));
            }
        }
        let (items, sources): (Vec<_>, Vec<_>) = pieces.into_iter().unzip();
        page.decorations = items.into();
        page.decoration_sources = sources.into();
        job.page(&page, Some(count))?;
        pages.push(Arc::new(page));
        number_at = number_at.saturating_add(1);
    }
    Ok(pages)
}
