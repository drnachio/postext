//! Thread measured story pieces through physical frame columns.
//! Keep the original fragment and line objects addressable throughout.
use super::super::{Slice, append, fragment};
use super::marks::Mark;
use super::routes::{Delivery, Origin};
use super::{ComposedPage, Content, Control, Geometry, Item, Job, Prepared, Set, Sheet, design};
use crate::{BlockId, Column, Diagnostic, Error, Point, Rect, Result, Transform};
use crate::{ComposedFrame, style::PageBreak};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;
mod backdrop;
mod blank;
pub(super) mod columns;
pub(super) mod continued;
mod cut;
mod linked;
mod log;
mod unread;

pub(super) use crate::layout::galley::EPS;
pub(in crate::layout::flow) use blank::blank_span;
pub(super) use linked::Sizes;
pub(super) use log::Drawn;
/// What a frame may be short of its text without a message.
const SLACK: f64 = 0.5;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Cursor {
    pub item: usize,
    pub line: usize,
}
struct Piece {
    item: usize,
    lines: Range<usize>,
    y: f64,
    height: f64,
}
impl Piece {
    fn copy(&self) -> Self {
        Self { lines: self.lines.clone(), ..*self }
    }
}
#[derive(Default)]
struct Contents {
    pieces: Vec<Piece>,
    used: f64,
    marks: Vec<(f64, Mark)>,
    /// Room asked for under the last block, as part of `used`.
    idle: f64,
}
#[derive(Default)]
struct BoxContent {
    // A receiving head keeps the sender's slot across designs.
    address: Option<Arc<str>>,
    transfer: bool,
    linked_scale: Option<f64>,
    /// The scale of the pictures of a chain, and the frame that asked for it.
    linked_pictures: Option<(f64, usize)>,
    story: Option<usize>,
    columns: Vec<Contents>,
    from: Option<Arc<str>>,
    to: Option<Arc<str>>,
    from_chapter: Option<usize>,
    to_chapter: Option<usize>,
    overflow: f64,
    /// The box that goes on in the next frame, as it was before it took the
    /// width of that one.
    cut: Option<Item>,
    /// Whether its label and its title stand here, and whether it holds
    /// nothing with ink. None is as the page has it.
    face: Option<(bool, bool)>,
    /// Its title in the lines of a story with smaller text.
    title: Option<crate::Paragraph>,
    /// Nothing of the story fits, and all of it goes on. No box is drawn.
    passed: bool,
}
/// The frame as it stands for what a story still has to place. `first` is
/// whether no frame of the chain comes before it.
fn opened<'a>(format: &'a super::Format, story: &[Item], at: Cursor, first: bool) -> Cow<'a, super::Format> {
    let rest = story.get(at.item..).unwrap_or_default();
    let begins = at == Cursor::default() && (first || !rest.is_empty());
    format.face(begins, !rest.iter().any(|item| count(item) > 0))
}
pub(super) fn depth(item: &Item, range: Range<usize>) -> f64 {
    match &item.content {
        Content::Inset(f) => f.depth(rows(f, range)),
        Content::Text { paragraph, .. } => {
            let mut depth: f64 = paragraph.lines[range.clone()].iter().map(|l| l.height).sum();
            if !range.is_empty()
                && let Some(cap) = paragraph.initial()
            {
                if range.start == 0 {
                    depth += cap.rise;
                }
                if range.end == paragraph.lines.len() && cap.reserve > range.end {
                    depth += (cap.reserve - range.end) as f64 * item.style.text.leading;
                }
            }
            depth
        }
        Content::Display(d) => d.depth,
        Content::Designed(title) => title.depth,
        _ => 0.,
    }
}
/// A box without text is still drawn. It counts as one row.
pub(super) fn count(item: &Item) -> usize {
    match &item.content {
        Content::Inset(f) => f.rows().max(1),
        _ => item.lines(),
    }
}
fn rows(frame: &crate::layout::inset::Frame, range: Range<usize>) -> Range<usize> {
    let all = frame.rows();
    range.start.min(all)..range.end.min(all)
}
/// Whether some rows of a block show a picture that a frame can make smaller:
/// a figure of the story, on its own or in a group of columns.
pub(super) fn pictured(item: &Item, rows: Range<usize>) -> bool {
    match &item.content {
        Content::Display(d) => d.picture_height().is_some_and(|h| h > 0.),
        Content::Inset(frame) if frame.is_group() => {
            frame.pieces(self::rows(frame, rows).into()).any(|p| pictured(p.item, p.rows.lines()))
        }
        _ => false,
    }
}

// Share the pending space between neighboring blocks in both the
// fit probe and final placement. Negative pulls survive a zero margin.
pub(super) fn spacing(after: f64, before: f64) -> f64 {
    if after < 0. && before <= 0. { after } else { after.max(before) }
}
/// A hidden heading takes no room, and what is around it is spaced as if it
/// was not there.
pub(super) fn unseen(item: &Item) -> bool {
    matches!(item.content, Content::HeadingAnchor(_))
}
/// Room asked for before anything else is dropped, as at the head of a column.
/// It stays under a title, and in a frame that holds nothing else. A story
/// that moves whole to another frame can have it back there.
pub(super) fn lead(story: &mut [Item], stays: bool) {
    let first = story.iter().position(|item| count(item) > 0).unwrap_or(0);
    for item in &mut story[..first] {
        if let Content::Control(Control::Skip(px)) = &mut item.content {
            if stays {
                *px += std::mem::take(&mut item.skip);
            } else {
                item.skip += std::mem::take(px);
            }
        }
    }
}
/// The room at the head of a story when nothing under it has contents of its
/// own, as a box without text. The frame then holds nothing else, and the room
/// that `lead` dropped is still there.
fn unfilled<'a>(story: &[Item], mut placed: impl Iterator<Item = &'a Item>) -> f64 {
    let hollow = |item: &Item| matches!(&item.content, Content::Inset(frame) if frame.rows() == 0);
    if placed.all(hollow) { story.iter().take_while(|item| count(item) == 0).map(|item| item.skip).sum() } else { 0. }
}
fn natural(story: &[Item]) -> f64 {
    remaining(story, Cursor::default())
}
pub(super) fn remaining(story: &[Item], from: Cursor) -> f64 {
    let mut total = 0.;
    let mut after = None;
    for (i, item) in story.iter().enumerate().skip(from.item) {
        if let Content::Control(Control::Skip(px)) = item.content {
            // It is dropped at the head of a continuation.
            if after.is_some() || from == Cursor::default() {
                total += px;
            }
            continue;
        }
        if count(item) == 0 || unseen(item) {
            continue;
        }
        if let Some(after) = after {
            total += spacing(after, item.style.before)
        }
        let offset = if i == from.item { from.line } else { 0 };
        total += depth(item, offset..count(item));
        after = Some(item.style.after);
    }
    if after.is_some() && from == Cursor::default() {
        total += unfilled(story, story.iter().filter(|item| count(item) > 0));
    }
    total
}

fn range(story: &[Item], mut from: Cursor, until: Cursor) -> Contents {
    fill(story, &mut from, until, f64::INFINITY, (true, false), (1, false, false, f64::INFINITY))
}

fn fill(
    story: &[Item],
    at: &mut Cursor,
    until: Cursor,
    limit: f64,
    (force, rough): (bool, bool),
    (child_min, even, onward, column): (usize, bool, bool, f64),
) -> Contents {
    let mut out = Contents::default();
    // The space owed by the last block seen here.
    let mut after = None;
    // Room that was asked for under the last block. It ends with the frame.
    let mut idle = 0.;
    let resumed = *at != Cursor::default();
    while *at != until
        && let Some(item) = story.get(at.item)
    {
        if let Content::Control(control) = &item.content {
            at.item += 1;
            match control {
                // A page break of the author is for the text of the book.
                Control::Break { target, manual, .. }
                    if !force && !out.pieces.is_empty() && (!manual || *target == PageBreak::Column) =>
                {
                    out.used -= idle;
                    break;
                }
                // Room asked for at the head of a continuation is dropped.
                Control::Skip(_) if resumed && out.pieces.is_empty() => (),
                Control::Skip(d) => {
                    out.used += d;
                    idle += d;
                }
                _ => (),
            }
            continue;
        }
        let end = if at.item == until.item { until.line } else { count(item) };
        if at.line == end {
            at.item += 1;
            at.line = 0;
            continue;
        }
        let gap = after.filter(|_| !unseen(item)).map_or(0., |after| spacing(after, item.style.before));
        let y = out.used + gap;
        let available = limit - y;
        let full = depth(item, at.line..end);
        let mut stop = end;
        let mut height = full;
        if !force && full > available + EPS {
            // The rest of a box takes the measure of the next frame.
            let group = match &item.content {
                Content::Inset(frame) => (even || onward).then_some(frame),
                _ => None,
            };
            if let Some(cut) = group.filter(|f| f.rows() > 0).map(|frame| frame.divide(at.line, available, column)) {
                // It moves whole when it could only be cut in a bad place.
                let good = |&row: &usize| {
                    rough || out.pieces.is_empty() || !matches!(&item.content, Content::Inset(frame) if frame.poor(row))
                };
                let Some(row) = cut.filter(good) else {
                    out.used -= idle;
                    break;
                };
                stop = row;
            } else if item.splittable() {
                let mut used = 0.;
                stop = (at.line..end)
                    .find(|&row| {
                        used += depth(item, row..row + 1);
                        used > available + EPS
                    })
                    .unwrap_or(end);
            } else {
                out.used -= idle;
                break;
            }
            if stop < end && group.is_none() {
                stop = stop.min(end.saturating_sub(child_min));
                if stop < at.line + child_min {
                    out.used -= idle;
                    break;
                }
            }
            height = depth(item, at.line..stop);
        }
        out.pieces.push(Piece { item: at.item, lines: at.line..stop, y, height });
        out.used = y + height;
        idle = 0.;
        if stop < end || at.item == until.item {
            at.line = stop;
            break;
        }
        at.item += 1;
        at.line = 0;
        if !unseen(item) {
            after = Some(item.style.after);
        }
    }
    if *at == until && until.item < story.len() && !out.pieces.is_empty() {
        out.used -= idle;
        idle = 0.;
    }
    out.idle = idle;
    out
}

/// Whether the story of a frame can go on in another one.
pub(super) fn goes_on(input: &Prepared, k: usize) -> bool {
    let frame = &input.plan.template.frames()[k];
    !frame["next"].is_null() || off_page(&input.source, frame)
}

pub(super) fn excess(story: &[Item], format: &super::Format, capacity: f64) -> f64 {
    if format.count == 1 {
        return (natural(story) - capacity).max(0.);
    }
    (columns::height(story, format, Cursor::default()) - capacity).max(0.)
}
fn id(source: &Prepared, k: usize, continuation: usize) -> Arc<str> {
    let name = source.plan.template.frames()[k]["name"].as_str().unwrap_or_default();
    identifier(source.source.index, name, continuation)
}
pub(super) fn identifier(n: usize, name: &str, continuation: usize) -> Arc<str> {
    if continuation == 0 { format!("cp{n}:{name}").into() } else { format!("cp{n}:{name}~{continuation}").into() }
}
/// Whether the author ends the column of a story between two of its blocks.
pub(super) fn parted(story: &[Item], from: Cursor) -> bool {
    let mut rest = story.get(from.item..).unwrap_or_default().iter().skip_while(|item| count(item) == 0);
    rest.any(|item| matches!(item.content, Content::Control(Control::Break { target: PageBreak::Column, .. })))
        && rest.any(|item| count(item) > 0)
}
pub(super) fn off_page(source: &crate::composed::PageSource, f: &serde_json::Value) -> bool {
    let rule = f["overflow"]["continueIn"].as_str().unwrap_or_default();
    let sends = |start| rule.starts_with(start);
    rule == "next-page" || sends("page:") || sends("template:") || source.jump(rule).is_some()
}
pub(super) fn turn(r: Rect, angle: f64) -> Transform {
    if angle == 0. {
        return Transform::IDENTITY;
    }
    let c = r.center();
    let (sin, cos) = angle.to_radians().sin_cos();
    Transform::translation(Point::new(-c.x, -c.y))
        .then(Transform([cos, sin, -sin, cos, 0., 0.]))
        .then(Transform::translation(c))
}

fn empty(n: usize) -> Vec<BoxContent> {
    (0..n).map(|_| BoxContent::default()).collect()
}

fn empty_box(content: &BoxContent) -> bool {
    content.columns.iter().all(|c| c.pieces.is_empty())
}

/// Whether a frame took nothing and sends its whole story to another page. It
/// keeps its height when a frame before it holds the story.
fn emptied(input: &Prepared, boxes: &[BoxContent], k: usize) -> bool {
    let design = &input.plan.template;
    boxes[k].passed
        && boxes[k].to.is_some()
        && !input.plan.stories.iter().any(|s| {
            let chain = design.chain(&s.head);
            chain.contains(&k) && chain.iter().any(|&other| !empty_box(&boxes[other]))
        })
}

impl BoxContent {
    /// Only the receiver that shows a resizable image reports the scale
    /// chosen for a chain. A table and a picture inside a callout keep
    /// their size even when a sibling frame has a smaller image.
    fn shows_picture(&self, stories: &[Vec<Item>]) -> bool {
        self.story.is_some_and(|s| {
            self.columns.iter().flat_map(|c| &c.pieces).any(|p| pictured(&stories[s][p.item], p.lines.clone()))
        })
    }

    fn faced<'a>(&self, format: &'a super::Format) -> Cow<'a, super::Format> {
        let mut out = self.face.map_or(Cow::Borrowed(format), |(begins, bare)| format.face(begins, bare));
        if self.title.is_some() {
            out.to_mut().apply_title(self.title.clone());
        }
        out
    }
    /// Whether the frame took a part of the story, from `from` to `at`. Room
    /// asked for at its head is none, unless the story has nothing else.
    fn took(&self, story: &[Item], from: Cursor, at: Cursor) -> bool {
        story.is_empty() || from != at && (!empty_box(self) || from == Cursor::default() && at.item >= story.len())
    }
    /// Whether a word wider than its line is divided here.
    fn divides(&self, story: &[Item]) -> bool {
        self.columns.iter().flat_map(|c| &c.pieces).any(|p| match &story[p.item].content {
            Content::Text { paragraph, .. } => super::trials::parted(&paragraph.lines[p.lines.clone()]),
            Content::Designed(title) => super::trials::parted(&title.paragraph.lines),
            Content::Inset(frame) => frame.breaks(rows(frame, p.lines.clone()), &super::trials::parted),
            _ => false,
        })
    }
    fn used(&self) -> f64 {
        self.columns.iter().map(|c| c.used).fold(0., f64::max)
    }
    fn place(
        &mut self,
        input: columns::Story<'_>,
        at: &mut Cursor,
        format: &super::Format,
        room: f64,
        force: bool,
        settings: &serde_json::Value,
    ) {
        let (story, from) = (input.items, *at);
        if format.count > 1 {
            self.columns = columns::place(input, at, format, room, force);
        } else {
            let end = input.limit(*at, format, room, force);
            // The rest of a story stays where it is half a pixel too deep.
            let room = if blank::ends_within(story, from, room + SLACK) { room + SLACK } else { room };
            let cuts = (format.child_min, format.even, format.onward, format.full);
            let mut laid = Contents::default();
            // A bad place to cut is better than an empty frame.
            for rough in [false, true] {
                *at = from;
                laid = fill(story, at, end, room, (force, rough), cuts);
                if force {
                    break;
                }
                laid.blank(story, from, at, room, format, settings);
                laid.guard(story, from, at, format, settings);
                if !laid.pieces.is_empty() || at.item >= story.len() {
                    break;
                }
            }
            if !force {
                // Room asked for at the end is not past the foot of a frame
                // that can go on.
                laid.used = laid.used.min(room);
            }
            if from == Cursor::default() && !laid.pieces.is_empty() {
                let head = unfilled(story, laid.pieces.iter().map(|p| &story[p.item]));
                if force || laid.used + head <= room + EPS {
                    laid.pieces.iter_mut().for_each(|p| p.y += head);
                    laid.used += head;
                }
            }
            self.columns.clear();
            self.columns.push(laid);
        }
        // A break or a space draws nothing: the text still begins after it, and
        // it takes no other frame when no text follows.
        if at.item < story.len() {
            if empty_box(self) {
                *at = from;
            } else if story[at.item..].iter().all(|item| count(item) == 0) {
                *at = Cursor { item: story.len(), line: 0 };
            }
        }
    }
    /// What fits in no frame is printed past the foot. A column break of the
    /// author still ends the frame there, and the rest goes on.
    fn past(
        &mut self,
        input: columns::Story<'_>,
        at: &mut Cursor,
        format: &super::Format,
        room: f64,
        settings: &serde_json::Value,
    ) {
        let end = if format.count == 1 { story_break(input.items, *at, input.items.len()) } else { None };
        let part = end.map_or(input, |i| input.until(i + 1));
        self.place(part, at, format, room, true, settings);
    }
    /// `gap` is the one under the title, which stands over the text and not
    /// over the mark.
    fn marks(&mut self, top: Option<Mark>, bottom: Option<Mark>, gap: f64) {
        if !self.columns.iter().any(|c| !c.pieces.is_empty()) {
            return;
        }
        let y = self.used();
        if let Some(mark) = bottom {
            self.columns[0].used = y + mark.paragraph.depth;
            self.columns[0].marks.push((y, mark));
        }
        if let Some(mark) = top {
            for laid in &mut self.columns {
                for part in &mut laid.pieces {
                    part.y += mark.paragraph.depth;
                }
                for (offset, _) in &mut laid.marks {
                    *offset += mark.paragraph.depth;
                }
                laid.used += mark.paragraph.depth;
            }
            self.columns[0].marks.insert(0, (-gap, mark));
        }
    }
}

fn collect(
    input: &Prepared,
    geometry: &Geometry<'_>,
    stories: &mut [Vec<Item>],
    placement: &super::groups::Boxes,
    diagnostics: &mut Vec<Diagnostic>,
    job: &Job<'_>,
    mut trials: Option<&mut super::Trials<'_, '_>>,
) -> Result<Vec<Vec<BoxContent>>> {
    let design = &input.plan.template;
    let rects = &placement.rects;
    let mut leaves = vec![empty(rects.len())];
    for (s, story) in stories.iter_mut().enumerate() {
        let meta = &input.plan.stories[s];
        let chain = design.chain(&meta.head);
        if chain.first().is_none_or(|&k| placement.skip(k)) {
            continue;
        }
        let origin = input.received.get(&s);
        let mut at = origin.map_or_else(Cursor::default, |c| c.cursor);
        let mut leaf = 0;
        let last = trials.as_deref().map_or(usize::MAX, |t| t.plan.max_continuations);
        if leaf >= geometry.max_pages {
            return Err(Error::Limit("pages"));
        }
        while leaf >= leaves.len() {
            leaves.push(empty(rects.len()));
        }
        let mut prev = None::<(usize, usize)>;
        if let [k] = chain[..]
            && input.formats[k].deferred
        {
            if leaf + 1 >= geometry.max_pages {
                return Err(Error::Limit("pages"));
            }
            prev = Some((leaf, k));
            leaves[leaf][k].story = Some(s);
            leaves[leaf][k].passed = true;
            leaf += 1;
            if leaf == leaves.len() {
                leaves.push(empty(rects.len()));
            }
        }
        let mut search = linked::Search::found(placement.linked.get(&s).copied());
        let width = input.formats[chain[0]].measure;
        let multi = chain.iter().any(|&k| input.formats[k].count > 1);
        // A named delivery transfers a whole suffix with a single
        // declared width. Keep that contract outside local continuations.
        let bounded = origin.is_none()
            && input.obstacles.is_empty()
            && chain.iter().any(|&k| (width - input.formats[k].measure).abs() > 1e-8)
            && chain.last().is_some_and(|&k| design.frames()[k]["overflow"]["continueIn"] == "next-page");
        let mut measured = linked::Window::new(story, width, multi, bounded);
        if search.pictures().is_some() {
            measured.rewind();
        }
        let mut masked_width = None::<f64>;
        'story: loop {
            job.cancel.check()?;
            let first = at;
            let before = prev;
            // A story from another page goes on before its text shrinks. On
            // the last page that it can have, there is nothing else to try.
            let final_page = origin.is_some() && leaf == last && chain.len() == 1;
            for (p, &k) in chain.iter().enumerate() {
                if at.item >= story.len() && p > 0 {
                    // Smaller text can end before the last frame.
                    let end = p + 1 == chain.len() && leaf == 0;
                    if end
                        && trials.as_deref().is_some_and(|t| {
                            let divides = |n: usize| leaves[leaf][chain[n]].divides(story);
                            search.retry(t, story, &design.frames()[k]["fit"], 0.)
                                || search.undivide(t, story, (design, &chain), divides, 0.)
                        })
                    {
                        for &slot in &chain {
                            leaves[leaf][slot] = BoxContent::default();
                        }
                        at = first;
                        prev = None;
                        masked_width = None;
                        measured.rewind();
                        continue 'story;
                    }
                    leaves[leaf][k].linked_scale = search.scale();
                    leaves[leaf][k].face = Some((false, true));
                    // A declared empty receiver points back to the last
                    // placed piece. It never advances the source cursor.
                    if let Some((old_page, old_frame)) = prev {
                        leaves[old_page][old_frame].to = Some(id(input, k, leaf));
                        leaves[leaf][k].from = Some(id(input, old_frame, old_page));
                    }
                    continue;
                }
                let f = &design.frames()[k];
                let end = p + 1 == chain.len();
                let next_page = end
                    && leaf < last
                    && !input.formats[k].deferred
                    && (origin.is_some() || off_page(&input.source, f));
                let mut seat = None;
                let mut face = opened(&input.formats[k], story, at, p == 0 && leaf == 0);
                let mode = face.body.writing;
                let scale = search.scale().unwrap_or(face.scale);
                if search.scale().is_some()
                    && let Some(trials) = trials.as_deref_mut()
                {
                    let measure = mode.measure(face.column_at(rects[k], 0, scale)).max(1.);
                    face = trials.retitled(face, measure)?;
                }
                let measure = face.own_measure(rects[k], scale, search.scale().is_some());
                if face.turned
                    && let Some(trials) = trials.as_deref_mut()
                {
                    face = trials.retitled(face, measure)?;
                }
                let format = &*face;
                if at == Cursor::default() {
                    lead(story, format.keeps_lead());
                }
                let col = format.column_at(rects[k], 0, scale);
                let capacity = mode.depth(col);
                let force = end && !next_page;
                if let Some((page, frame)) = prev
                    && at.line > 0
                    && let Some(item) = story.get(at.item)
                    && matches!(item.content, Content::Inset(_))
                {
                    leaves[page][frame].cut = Some(item.clone());
                }
                let slot = (bounded && !force).then_some((format, capacity));
                measured.face(mode);
                if let Some(trials) = trials.as_deref_mut() {
                    trials.facing = Some(format.facing(scale));
                }
                measured.ensure(story, at, measure, slot, |items, from| {
                    trials.as_deref_mut().ok_or(Error::InvalidPosition)?.resize(
                        items,
                        from,
                        measure,
                        (search.pictures(), input.page.mirrored_flow),
                        job,
                    )
                })?;
                let mut content = BoxContent {
                    story: Some(s),
                    linked_scale: search.scale(),
                    linked_pictures: search.pictures().zip(chain.last().copied()),
                    face: Some((format.begins, format.bare)),
                    title: (search.scale().is_some() || format.turned).then(|| format.titled()).flatten(),
                    ..BoxContent::default()
                };
                // The mark stands over the first piece, also when a frame
                // before it takes nothing.
                let came = origin.filter(|_| leaf == 0);
                if let Some(c) = came.filter(|_| p == 0) {
                    content.from = Some(c.from.clone());
                    content.from_chapter = (c.remote || c.chapter != input.chapter).then_some(c.chapter);
                }
                let start = at;
                let settings = &geometry.styles.settings;
                let top = if (came.is_some() || leaf > 0) && start == first && start != Cursor::default() {
                    trials.as_deref_mut().ok_or(Error::InvalidPosition)?.mark(
                        geometry.styles,
                        format,
                        f,
                        true,
                        came.map_or(input.at + leaf, |c| c.page + 1),
                        came.and_then(|c| c.mark.as_deref()),
                    )?
                } else {
                    None
                };
                let top = match trials.as_deref_mut() {
                    Some(trials) => trials.resized(top, format, measure)?,
                    None => top,
                };
                let inset = top.as_ref().map_or(0., |p| p.paragraph.depth);
                if !input.obstacles.is_empty() {
                    let band = input.band(k, rects[k], scale);
                    let restore = masked_width.filter(|w| (*w - measure).abs() <= 1e-8);
                    masked_width = band.is_some().then_some(measure);
                    if (p > 0 || leaf > 0 || search.scale().is_some()) && (band.is_some() || restore.is_some()) {
                        trials
                            .as_deref_mut()
                            .ok_or(Error::InvalidPosition)?
                            .receive_band(story, at, restore, band, inset, job)?;
                    }
                }
                if let Some(trials) = trials.as_deref_mut() {
                    let whole = format.left(rects[k], input.area(), scale) - inset;
                    let fresh = p > 0 || leaf > 0 || came.is_some() || search.scale().is_some();
                    let away = !(came.is_some() || leaf > 0) || start != first;
                    let deeper = !force && trials.deeper(input, k, away, job)?;
                    let room = super::upright::Room {
                        whole,
                        mark: inset,
                        foot: 0.,
                        goes: !force,
                        deeper,
                        fresh,
                        search: false,
                    };
                    trials.stand(story, at, (format, measure, scale), room, job)?;
                    trials.stand_held(story, at, (format, measure, scale), (rects[k], room), job)?;
                }
                let window = measured.story(story);
                content.place(window, &mut at, format, capacity - inset, force, settings);
                let mut bottom = None;
                if next_page && at.item < story.len() {
                    let trials = trials.as_deref_mut().ok_or(Error::InvalidPosition)?;
                    seat = trials.jump(input, k, &meta.head, diagnostics, job)?;
                }
                let mark = if at.item == story.len() || end && !next_page {
                    None
                } else if end {
                    let to = seat.as_ref().map_or(input.at + leaf + 2, |to| to.page + 1);
                    trials.as_deref_mut().ok_or(Error::InvalidPosition)?.mark(
                        geometry.styles,
                        format,
                        f,
                        false,
                        to,
                        None,
                    )?
                } else {
                    match trials.as_deref_mut() {
                        Some(trials) => trials.chained(geometry.styles, format, f)?,
                        None => None,
                    }
                };
                let mark = match trials.as_deref_mut() {
                    Some(trials) => trials.resized(mark, format, measure)?,
                    None => mark,
                };
                if let Some(mark) = mark {
                    if content.used() + inset + mark.paragraph.depth > capacity + EPS {
                        at = start;
                        content.place(
                            window,
                            &mut at,
                            format,
                            capacity - inset - mark.paragraph.depth,
                            false,
                            settings,
                        );
                    }
                    bottom = Some(mark);
                }
                let marks = (top.clone(), bottom.clone());
                content.marks(top, bottom, format.title_gap());
                if next_page && seat.is_none() && first == at && at.item < story.len() {
                    // A non-splittable item larger than every slot must
                    // make progress and remain visible to preflight.
                    measured.ensure(story, at, measure, None, |items, from| {
                        trials.as_deref_mut().ok_or(Error::InvalidPosition)?.resize(
                            items,
                            from,
                            measure,
                            (search.pictures(), input.page.mirrored_flow),
                            job,
                        )
                    })?;
                    content.past(measured.story(story), &mut at, format, capacity, settings);
                    let (top, bottom) = marks;
                    content.marks(top, bottom.filter(|_| at.item < story.len()), format.title_gap());
                }
                content.overflow = (content.used() - capacity).max(0.) * scale;
                if leaf == 0 {
                    content.overflow = content.overflow.max(placement.missing(k));
                }
                // An auto-sized box adds its padding, then subtracts it to
                // find capacity. A rounding residue is not a shortfall in
                // the editor, whose overlay reads the actual excess.
                if content.overflow <= EPS {
                    content.overflow = 0.;
                }
                let linked = chain.len() > 1 && leaf == 0 && origin.is_none();
                if (linked || final_page)
                    && end
                    && !next_page
                    && trials.as_deref().is_some_and(|t| {
                        search.retry(t, story, &f["fit"], content.overflow)
                            || linked
                                && search.undivide(
                                    t,
                                    story,
                                    (design, &chain),
                                    |n| (if n == p { &content } else { &leaves[leaf][chain[n]] }).divides(story),
                                    content.overflow,
                                )
                    })
                {
                    for &slot in &chain {
                        leaves[leaf][slot] = BoxContent::default();
                    }
                    at = first;
                    prev = before;
                    // Rewind the whole chain. The preceding trial may
                    // have the same last width as the new opening frame.
                    masked_width = None;
                    measured.rewind();
                    continue 'story;
                }
                let took = if chain.len() == 1 { start != at } else { content.took(story, start, at) };
                content.passed = start == at && !story.is_empty();
                if took {
                    if let Some((old_page, old_frame)) = prev {
                        let previous: &mut BoxContent = &mut leaves[old_page][old_frame];
                        previous.to = Some(id(input, k, leaf));
                        content.from = Some(id(input, old_frame, old_page));
                    }
                    prev = Some((leaf, k));
                } else if chain.len() > 1 {
                    content.story = None;
                    if let Some((old_page, old_frame)) = prev {
                        leaves[old_page][old_frame].to = Some(id(input, k, leaf));
                        content.from = Some(id(input, old_frame, old_page));
                    }
                }
                if leaves[leaf][k].story.is_some() {
                    return Err(Error::Layout("two stories claim the same physical receiver".into()));
                }
                if let Some(seat) = seat {
                    content.to = seat.id();
                    content.transfer = true;
                    content.to_chapter = seat.destination(input.chapter);
                    let origin = Origin {
                        remote: false,
                        slot: seat.slot.clone(),
                        item: input.start,
                        cursor: at,
                        leaf: seat.leaf,
                        from: id(input, k, leaf),
                        chapter: input.chapter,
                        page: input.at + leaf,
                        mark: f["overflow"]["fromMark"].as_str().map(Arc::from),
                        width: format.measure,
                        columns: (format.count, format.gap),
                        attrs: input.attrs(s).map(|(id, attrs)| (id, attrs.into_owned())),
                    };
                    trials.as_deref_mut().ok_or(Error::InvalidPosition)?.outgoing.push(Delivery {
                        seat,
                        origin,
                        story: s,
                    });
                    leaves[leaf][k] = content;
                    break 'story;
                }
                leaves[leaf][k] = content;
            }
            if at.item >= story.len() {
                break;
            }
            if at == first {
                return Err(Error::Layout("a composed story made no progress".into()));
            }
            if leaf + 1 >= geometry.max_pages {
                return Err(Error::Limit("pages"));
            }
            leaf += 1;
            if leaf == leaves.len() {
                leaves.push(empty(rects.len()))
            }
        }
    }
    for (&k, &amount) in &placement.short {
        let slot = &mut leaves[0][k];
        if slot.story.is_none() {
            slot.overflow = amount;
        }
    }
    if let Some(trials) = trials {
        trials.facing = None;
    }
    Ok(leaves)
}

struct SheetBuilder<'a> {
    input: &'a Prepared,
    geometry: &'a Geometry<'a>,
    placement: &'a super::groups::Boxes,
    stories: &'a [Vec<Item>],
    continuation: usize,
    half: Option<usize>,
}
impl SheetBuilder<'_> {
    fn instances(&self) -> Option<Box<crate::vdt::ModuleWindow>> {
        // A sheet of another template has none of them.
        let source = self.input.modules.as_ref().filter(|_| !self.input.plan.template.instances().is_empty())?;
        let page = &self.input.page;
        let physical = page.flow_to_page(page.trim());
        let delta = if self.half.is_some_and(|half| (half == 1) != design::reverse_sides(page)) {
            if page.mirrored_flow || page.writing == crate::WritingMode::VerticalRl { page.width } else { -page.width }
        } else {
            0.
        };
        let len = source.definitions.len();
        let first = self.placement.first.min(len);
        let end = self.placement.next.unwrap_or(len).clamp(first, len);
        let mut placed = source.definitions[first..end].to_vec().into_boxed_slice();
        for (i, record) in placed.iter_mut().enumerate() {
            record.flow_rect = self.placement.modules.get(first + i).copied().flatten();
            record.rect = record.flow_rect.map(|r| physical.bounds(r).translate(Point::new(delta, 0.)));
        }
        Some(Box::new(crate::vdt::ModuleWindow { source: source.clone(), first, placed }))
    }

    fn exercise(&self, id: BlockId) -> Option<&crate::exercises::Exercise> {
        self.geometry.exercises?.at(id)
    }

    /// The last block of the exercise that opens at `id`, or that block.
    fn closing(&self, id: BlockId) -> usize {
        self.exercise(id).filter(|e| e.start == id).map_or(id.index, |e| e.end - 1)
    }

    /// Whether a block of a story stands elsewhere: a note, or an exercise
    /// laid over the page. A frame sets no table of contents.
    fn absent(&self, id: BlockId) -> bool {
        let block = self.geometry.chapters.get(id.chapter).and_then(|c| c.block(id.index));
        let out = |b: &crate::Block| {
            b.footnote.is_some() || matches!(&b.kind, crate::BlockKind::Directive(name) if name.as_ref() == "toc")
        };
        self.exercise(id).is_some_and(|e| e.overlay.is_some()) || block.is_some_and(out)
    }

    // A cut sits between story children, some of which have no ink.
    // Keep an extra bound only if a fence or control extends the range
    // beyond the blocks represented by visible fragments.
    fn limits(&self, content: &BoxContent) -> Option<[BlockId; 2]> {
        let s = content.story?;
        let items = &self.stories[s];
        let indices = &self.input.plan.stories[s].indices;
        let mut pieces = content.columns.iter().flat_map(|c| &c.pieces);
        let first = pieces.next()?;
        let last = pieces.next_back().unwrap_or(first);
        let a = items[first.item].id;
        let b = items[last.item].id;
        // A box that goes on opens at the child where it was cut.
        let inside = match &items[first.item].content {
            Content::Inset(frame) if first.lines.start != 0 => Some(frame.opens(first.lines.start).index),
            _ => None,
        };
        let start = if let Some(index) = inside {
            index
        } else if first.lines.start != 0 {
            a.index
        } else if let Some(prev) =
            items[..first.item].iter().rev().find(|it| !matches!(it.content, Content::Control(_)))
        {
            let previous = match &prev.content {
                Content::Inset(f) => f.end,
                _ => prev.id.index,
            };
            let previous = self.closing(BlockId { index: previous, ..prev.id });
            let i = indices.binary_search(&previous).ok().or_else(|| indices.iter().position(|&n| n == previous))?;
            let next = indices[i + 1..].iter().find(|&&index| !self.absent(BlockId { index, ..prev.id }));
            next.copied().unwrap_or(a.index)
        } else {
            let own = indices.iter().find(|&&index| !self.absent(BlockId { index, ..a }));
            *own.or(indices.first())?
        };
        // A chain still points at empty receivers. The last occupied
        // frame owns trailing source fences even when a link survives.
        let finished =
            last.lines.end == count(&items[last.item]) && items[last.item + 1..].iter().all(|item| count(item) == 0);
        let end = if (content.to.is_none() && content.to_chapter.is_none()) || finished {
            // The notes at its end stand elsewhere.
            let stays = |&&index: &&usize| !self.absent(BlockId { index, ..b });
            indices.iter().rev().find(stays).copied().unwrap_or(*indices.last()?)
        } else if let Content::Inset(frame) = &items[last.item].content {
            let shuts = last.lines.end == count(&items[last.item]);
            let index = if shuts { frame.end } else { frame.closes(last.lines.end) };
            self.closing(BlockId { index, ..b })
        } else {
            b.index
        };
        if inside.is_none() && start >= a.index && end <= b.index {
            return None;
        }
        Some([BlockId { index: inside.unwrap_or(start.min(a.index)), ..a }, BlockId { index: end.max(b.index), ..b }])
    }

    // The logical cut, addresses and links belong to the unsplit design.
    // Materialize only the physical views that this template requests.
    fn append(mut self, pages: &mut Vec<Sheet>, boxes: &[BoxContent], job: &Job<'_>) -> Result<()> {
        let spread = self.input.plan.template.spread();
        for n in 0..if spread { 2 } else { 1 } {
            job.cancel.check()?;
            if pages.len() >= self.geometry.max_pages {
                return Err(Error::Limit("pages"));
            }
            self.half = spread.then_some(n);
            pages.push(self.build(boxes));
        }
        let from = pages.len() - if spread { 2 } else { 1 };
        self.back(&mut pages[from..], boxes);
        Ok(())
    }

    /// A sheet of one page.
    fn single(&self, boxes: &[BoxContent]) -> Sheet {
        let mut sheet = self.build(boxes);
        self.back(std::slice::from_mut(&mut sheet), boxes);
        sheet
    }

    /// The box of a frame is drawn: a story reaches its chain on this sheet,
    /// though it may hold nothing here. A frame that no text names stays
    /// blank.
    fn boxed(&self, boxes: &[BoxContent], k: usize) -> bool {
        let design = &self.input.plan.template;
        let name = design.frames()[k]["name"].as_str().unwrap_or_default();
        let fed = |j: usize| boxes[j].story.is_some() || boxes[j].from.is_some();
        self.input.formats[k].panel.is_some()
            && !boxes[k].passed
            && (fed(k) || design.containing_chain(name).into_iter().any(fed))
    }

    /// Where the box of a frame stands on the sheet of a spread: whether it
    /// reaches the first and the second page, and whether the second has its
    /// larger part.
    fn sides(&self, k: usize) -> [bool; 3] {
        let page = &self.input.page;
        let r = self.placement.rects[k];
        let angle = self.input.plan.template.frames()[k]["rotate"].as_f64().unwrap_or_default();
        let reversed = page.mirrored_flow || page.writing == crate::WritingMode::VerticalRl;
        let b = turn(r, angle).bounds(r);
        // Signed distances from the fold along the physical sheet.
        let at = if reversed { page.trim().x - b.right() } else { b.x - page.trim().right() };
        let first = at < -design::SPINE_EPS;
        let second = at + b.width > design::SPINE_EPS;
        [first, second, second && (!first || at + b.width / 2. > design::SPINE_EPS)]
    }

    /// The changes to the frames whose larger part stands on this half.
    fn log(&self, boxes: &[BoxContent]) -> Box<[crate::vdt::ReflowEvent]> {
        let mut all = log::events(self.input, self.placement, self.stories, boxes);
        if let Some(half) = self.half
            && !all.is_empty()
        {
            let template = &self.input.plan.template;
            let second = (half == 1) != design::reverse_sides(&self.input.page);
            all.retain(|e| template.frame_index(&e.frame).is_some_and(|k| self.sides(k)[2] == second));
        }
        all.into()
    }

    fn build(&self, boxes: &[BoxContent]) -> Sheet {
        let input = self.input;
        let design = &input.plan.template;
        let source = &input.source;
        let mut frames = vec![];
        let mut fragments = vec![];
        let mut titles = vec![];
        let mut columns = vec![];
        let mut order = vec![];
        let mut names = BTreeMap::new();
        let mut limits = BTreeMap::new();
        let mut furniture = super::marks::Furniture::default();
        let mut overflows = Vec::new();
        let mut paths = Vec::new();
        // Keep only the last overflowing cut in each track. Resolve
        // before splitting the spread, so only one half can report it.
        let mut last_cut = BTreeMap::new();
        // The modules of a track are cut as one, whatever cuts inside them.
        let track = |k: usize, group: usize| {
            design.instances().iter().find(|m| m.frames().any(|i| i == k)).map_or(group, |m| m.root)
        };
        for (&k, &group) in &self.placement.clipped {
            if boxes[k].overflow > 0.5 && !self.placement.skip(k) {
                last_cut.insert(track(k, group), k);
            }
        }
        let chapter = input.chapter;
        for (k, f) in design.frames().iter().enumerate() {
            if self.placement.skip(k) {
                continue;
            }
            let content = &boxes[k];
            let mut r = self.placement.rects[k];
            let empty_sender = emptied(input, boxes, k);
            if empty_sender {
                // Collapse the depth of the template slot on the page. A
                // quarter turn of its text must not erase the other axis.
                if input.page.writing.vertical() {
                    r.width = 0.;
                } else {
                    r.height = 0.;
                }
            }
            let mut facing = None;
            let angle = f["rotate"].as_f64().unwrap_or_default();
            if let Some(half) = self.half {
                let page = &input.page;
                let reversed = page.mirrored_flow || page.writing == crate::WritingMode::VerticalRl;
                let second = (half == 1) != design::reverse_sides(page);
                let [first_hit, second_hit, owner_second] = self.sides(k);
                let delta = if reversed { page.width } else { -page.width };
                if second != owner_second {
                    if !(first_hit && second_hit) {
                        continue;
                    }
                    facing = Some(Point::new(if second { delta } else { -delta }, 0.));
                }
                if second {
                    r.x += delta;
                }
            }
            let near = |a: Rect, b: Rect| {
                [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height].iter().all(|d| d.abs() < 0.01)
            };
            let declared = self.placement.drawn.rects.get(k).map(|d| {
                let by = r.x - self.placement.rects[k].x;
                Rect { x: d.x + by, ..*d }
            });
            let declared = declared.filter(|&d| !empty_sender && !near(d, r));
            let start = fragments.len();
            let from = columns.len();
            let face = content.faced(&input.formats[k]);
            let format = &*face;
            let transform = turn(r, angle);
            let scale = if empty_sender { 1. } else { content.linked_scale.unwrap_or(format.scale) };
            let content_transform = Transform::scale_about(r.origin(), scale).then(transform);
            let mut marks = vec![];
            let mode = format.body.writing;
            // What a frame holds is set as on a page that is written so.
            let turned;
            let mut geometry = Geometry { ..*self.geometry };
            if mode != geometry.styles.page.writing {
                let mut styles = geometry.styles.clone();
                styles.page.writing = mode;
                turned = styles;
                geometry.styles = &turned;
            }
            for n in 0..if facing.is_some() { 0 } else { format.count } {
                let index = columns.len();
                let bounds = format.column_at(r, n, scale);
                let mut ids = Vec::new();
                let mut used = 0.;
                if let Some(story) = content.story
                    && let Some(data) = content.columns.get(n)
                {
                    used = data.used;
                    let space = (mode.depth(bounds) - content.used()).max(0.);
                    let shift = match f["verticalAlign"].as_str() {
                        Some("middle") => space / 2.,
                        Some("bottom") => space,
                        _ => 0.,
                    };
                    let gap = if f["verticalAlign"] == "justify" && data.pieces.len() > 1 {
                        space / (data.pieces.len() - 1) as f64
                    } else {
                        0.
                    };
                    let across = bounds.union(format.column_at(r, format.count - 1 - n, scale));
                    for (d, mark) in &data.marks {
                        furniture.place(mark, frames.len(), across, *d + shift, &mut marks);
                    }
                    for (piece_number, part) in data.pieces.iter().enumerate() {
                        let item = &self.stories[story][part.item];
                        let last = data.pieces.len() == piece_number + 1;
                        let item = content.cut.as_ref().filter(|old| last && old.id == item.id).unwrap_or(item);
                        // Its last frame can be written in another direction.
                        let mut own = None;
                        let shown = if matches!(item.content, Content::Text { .. }) && item.style.writing != mode {
                            let own: &mut Item = own.insert(item.clone());
                            Arc::make_mut(&mut own.style).writing = mode;
                            &*own
                        } else {
                            item
                        };
                        // A composed story reserves the exact rise above
                        // the body, without snapping it to the page grid.
                        let rise = if part.lines.start == 0 { item.initial().map_or(0., |i| i.rise) } else { 0. };
                        let slice = Slice {
                            item: part.item,
                            page: input.at,
                            column: index,
                            lines: match &item.content {
                                Content::Inset(frame) => rows(frame, part.lines.clone()),
                                _ => part.lines.clone(),
                            },
                            y: part.y + shift + gap * piece_number as f64 + rise,
                            depth: (part.height - rise).max(0.),
                            wide: false,
                            before: 0.,
                            grid_end: false,
                            floating: false,
                        };
                        let placement = fragment(&geometry, shown, &slice, bounds);
                        let first = fragments.len();
                        append(&geometry, shown, &slice, placement, &mut ids, &mut fragments, None);
                        item.titles(&fragments, first, &mut titles);
                    }
                }
                columns.push(Column {
                    band: frames.len(),
                    spanning: false,
                    reserved_for_floats: false,
                    exclusions: Default::default(),
                    index,
                    bounds,
                    flow_bounds: bounds,
                    used,
                    fragments: ids.into(),
                });
            }
            for fragment in &mut fragments[start..] {
                fragment.transform = fragment.transform.then(content_transform);
            }
            let story = content.story.filter(|_| !empty_sender).map(|s| &input.plan.stories[s]);
            let fence = story.and_then(|s| s.fence).map(|index| BlockId { chapter, index });
            let key = if facing.is_some() {
                content.story.and_then(|s| {
                    content.columns.iter().flat_map(|c| &c.pieces).map(|p| self.stories[s][p.item].id.index).min()
                })
            } else {
                fragments[start..].iter().map(|f| f.block.index).min()
            }
            .or(fence.map(|b| b.index))
            .unwrap_or(usize::MAX);
            order.push((key, frames.len()));
            let mut panel = (!empty_sender && self.boxed(boxes, k)).then(|| format.drawn(r, scale)).flatten();
            let filled = panel.is_some() || content.columns.iter().any(|c| !c.pieces.is_empty());
            if filled && !empty_sender && f["rules"].is_object() {
                let sizes = (input.page.dpi, self.geometry.styles.body.text.size);
                let lines = format.ruled(f, r, scale, sizes).into_iter();
                let lines = lines.map(|(bounds, fill)| crate::vdt::FrameSurface {
                    bounds,
                    paint: crate::vdt::BoxPaint::solid(fill),
                    rule: true,
                });
                let base = panel.as_deref().cloned().unwrap_or_else(|| crate::vdt::FramePanel {
                    surfaces: Default::default(),
                    label: None,
                    tab: None,
                    title: Default::default(),
                    repeated: false,
                    fence: None,
                });
                let surfaces = base.surfaces.iter().cloned().chain(lines).collect();
                panel = Some(Arc::new(crate::vdt::FramePanel { surfaces, ..base }));
            }
            let name: Arc<str> = f["name"].as_str().unwrap_or_default().into();
            if facing.is_none() {
                if let Some(span) = self.limits(content) {
                    limits.insert(frames.len(), span);
                } else if self.continuation == 0
                    && let Some(s) = content.story
                    && story.is_some_and(|v| v.head == name.as_ref())
                    && let Some(&span) = input.blank_text.get(&s)
                {
                    limits.insert(frames.len(), span);
                }
            }
            if facing.is_none()
                && content.overflow > 0.5
                && self.placement.clipped.get(&k).is_none_or(|&group| last_cut.get(&track(k, group)) == Some(&k))
            {
                overflows.push(frames.len());
            }
            names.insert(name.clone(), frames.len());
            if let Some(path) = &format.path
                && fragments.len() > start
            {
                paths.push((frames.len(), path.clone()));
            }
            frames.push(ComposedFrame {
                id: content.address.clone().unwrap_or_else(|| id(input, k, self.continuation)),
                name,
                config_path: f["configPath"].as_str().unwrap_or_default().into(),
                style: design::nonempty(&f["style"]).map(Arc::from),
                rect: r,
                declared,
                facing,
                fence,
                rotate: angle,
                contour_wrap: f["exclude"] == "push" && f["wrap"] == "contour" && angle == 0. && !mode.vertical(),
                pushes: f["exclude"] == "push",
                // A frame whose whole story goes to another page takes no room.
                collapsed: self.placement.hidden.contains(&k) || empty_sender,
                picture_scale: self
                    .placement
                    .drawn
                    .pictures
                    .get(&k)
                    .or(content.linked_pictures.as_ref())
                    .map(|p| p.0)
                    .filter(|_| content.shows_picture(self.stories)),
                writing: mode,
                transform,
                layer: f["layer"].as_f64().unwrap_or(1.),
                scale,
                panel,
                content_transform,
                marks: marks.into(),
                overflow: content.overflow,
                continued_from: content.from.clone(),
                continued_from_chapter: content.from_chapter,
                // The owning view sends the continuation. A painted
                // copy across the fold must not start another transfer.
                continues_to: if facing.is_some() && content.transfer { None } else { content.to.clone() },
                continues_to_chapter: content.to_chapter,
                columns: from..columns.len(),
                fragments: start..fragments.len(),
            });
        }
        let mut paint = (0..frames.len()).collect::<Vec<_>>();
        paint.sort_by(|&a, &b| frames[a].layer.total_cmp(&frames[b].layer));
        order.sort_unstable();
        let reading = order.into_iter().map(|(_, i)| i).collect::<Vec<_>>();
        let base = source.fence.range.start.utf16;
        let sources = source
            .fence
            .sources
            .iter()
            .map(|(key, r)| (key.clone(), r.start.utf16 - base..r.end.utf16 - base))
            .collect();
        let info = ComposedPage {
            reservations: furniture.reservations.into(),
            outgoing: None,
            modules: self.instances(),
            template: design.id().into(),
            config_path: design.path().into(),
            index: source.index,
            first: BlockId { chapter, index: source.blocks.start },
            last: BlockId { chapter, index: source.blocks.end - 1 },
            attrs: source.fence.attrs.clone().into(),
            sources: Arc::new(sources),
            continuation: self.continuation,
            half: self.half,
            frames: frames.into(),
            paint_order: paint.into(),
            reading_order: reading.into(),
            names,
            limits,
            overflows: overflows.into(),
            paths: paths.into(),
            backdrop: None,
            laid: self.laid(),
            log: self.log(boxes),
            shortfalls: Default::default(),
        };
        Sheet {
            pending: furniture.pending.into(),
            style: input.page.clone(),
            info: info.into(),
            columns: columns.into(),
            titles: titles.into_iter().map(Into::into).collect(),
            fragments: fragments.into(),
        }
    }
}
pub(super) fn place(
    input: &mut Prepared,
    geometry: &Geometry<'_>,
    stories: &mut [Vec<Item>],
    diagnostics: &mut Vec<Diagnostic>,
    job: &Job<'_>,
    trials: &mut super::Trials<'_, '_>,
) -> Result<Set> {
    let design = input.plan.template.clone();
    let seats = input.plan.stories.iter().enumerate().filter_map(|(story, meta)| {
        let origin = input.received.get(&story);
        let frame = design.frame_index(&meta.head).filter(|_| origin.is_none_or(|o| o.leaf == 0))?;
        let from = origin.map_or_else(Cursor::default, |o| o.cursor);
        Some(super::panels::Seated::new(frame, story, from, &stories[story]))
    });
    let seats = seats.collect::<Vec<_>>();
    super::panels::prepare(input, geometry.styles, &seats, trials, job)?;
    trials.sends(input, geometry.styles)?;
    for (s, story) in stories.iter_mut().enumerate() {
        if let Some(k) = input.plan.template.frame_index(&input.plan.stories[s].head) {
            let format = &input.formats[k];
            let (whole, fresh) = (format.across(input.area(), 1.), input.received.contains_key(&s));
            let goes = goes_on(input, k);
            let deeper = goes && trials.deeper(input, k, !fresh, job)?;
            let room = super::upright::Room { whole, mark: 0., foot: 0., goes, deeper, fresh, search: false };
            trials.stand(story, input.start(s), (format, format.measure, 1.), room, job)?;
        }
    }
    let mut sizing = measurements(input, stories);
    trials.intrinsic(input, stories, &mut sizing, job)?;
    trials.turned_heads(input, stories, &mut sizing, job)?;
    sizing.turn = continued::Turn::first(input, geometry.styles, trials.plan.max_continuations != usize::MAX);
    if sizing.turn.is_some() {
        return continued::paginate(input, geometry, stories, diagnostics, job, trials, sizing);
    }
    let mut pages = vec![];
    let mut turn = 0;
    loop {
        job.cancel.check()?;
        if pages.len() >= geometry.max_pages {
            return Err(Error::Limit("pages"));
        }
        let mut boxes = sizing.resolve(input, geometry.styles.body.text.size);
        trials.stand_heads(input, stories, &mut sizing, &mut boxes, job)?;
        trials.adjust(input, stories, &mut sizing, &mut boxes, job)?;
        if linked::follow(input, geometry, stories, &mut sizing, &mut boxes, job, trials)? {
            boxes.linked.clone_from(&sizing.linked);
            boxes.drawn = sizing.draw(input, geometry.styles.body.text.size, &boxes);
        }
        if pages.is_empty() && boxes.next.is_none() {
            return assemble(input, geometry, stories, diagnostics, job, &boxes, Some(trials));
        }
        let leaves = collect(input, geometry, stories, &boxes, diagnostics, job, Some(trials))?;
        let later = (leaves.len() > 1).then(|| boxes.later(&input.plan.template));
        for (n, content) in leaves.iter().enumerate() {
            let placement = later.as_ref().filter(|_| n > 0).unwrap_or(&boxes);
            SheetBuilder { input, geometry, stories, placement, continuation: turn, half: None }
                .append(&mut pages, content, job)?;
            turn += 1;
        }
        let Some(next) = boxes.next else { break };
        if next <= sizing.first_module {
            return Err(Error::Layout("a module row made no progress".into()));
        }
        sizing.first_module = next;
        sizing.final_module_turn = turn >= trials.plan.max_continuations;
    }
    Ok(Set { spread: input.plan.template.spread(), pages })
}

/// A break between two pieces of ink ends this frame. Only look for
/// a break inside the measured window, even on a long continuation.
pub(super) fn story_break(story: &[Item], from: Cursor, until: usize) -> Option<usize> {
    let first = (from.item..until).find(|&i| count(&story[i]) > 0)?;
    let cut = (first + 1..until).find(|&i| {
        matches!(story[i].content, Content::Control(Control::Break { target: PageBreak::Column, manual: true, .. }))
    })?;
    story[cut + 1..].iter().any(|item| count(item) > 0).then_some(cut)
}

pub(super) fn height(story: &[Item], style: &super::Format, scale: f64) -> f64 {
    tail_height(story, style, Cursor::default(), scale)
}
pub(super) fn tail_height(story: &[Item], style: &super::Format, from: Cursor, scale: f64) -> f64 {
    // What the author sends to the next frame takes no room in this one.
    let end = if style.onward { story_break(story, from, story.len()) } else { None };
    // The mark of continuation stands under what is left.
    let mark = if end.is_some() { style.sends } else { 0. };
    let story = end.map_or(story, |n| &story[..n]);
    let depth = if style.count > 1 { columns::height(story, style, from) } else { remaining(story, from) };
    (depth + mark + style.title_depth()) * scale + style.padding.top + style.padding.bottom
}
pub(super) fn padding(style: &super::Format) -> f64 {
    style.padding.top + style.padding.bottom + style.title_depth() * style.scale
}

pub(super) fn measurements(input: &Prepared, stories: &[Vec<Item>]) -> super::groups::Sizing {
    let template = &input.plan.template;
    let mut heights = vec![0.; template.frames().len()];
    for (s, story) in stories.iter().enumerate() {
        // One that waits for an added page has no room on this one.
        if input.received.get(&s).is_some_and(|origin| origin.leaf > 0) {
            continue;
        }
        if let Some(k) = template.frame_index(&input.plan.stories[s].head) {
            heights[k] = height(story, &input.formats[k], input.formats[k].scale);
        }
    }
    super::groups::Sizing { heights, ..Default::default() }
}

impl super::groups::Sizing {
    pub fn resolve(&self, input: &Prepared, em: f64) -> super::groups::Boxes {
        if let Some(cells) = &input.comic {
            return cells.boxes();
        }
        let mut boxes = design::boxes(&input.page, &input.plan.template, input.at, em, self);
        if let Some(turn) = &self.turn {
            boxes.hidden.clone_from(&turn.hidden);
        }
        boxes
    }
}

pub(super) fn assemble(
    input: &Prepared,
    geometry: &Geometry<'_>,
    stories: &mut [Vec<Item>],
    diagnostics: &mut Vec<Diagnostic>,
    job: &Job<'_>,
    placement: &super::groups::Boxes,
    trials: Option<&mut super::Trials<'_, '_>>,
) -> Result<Set> {
    let spread = input.plan.template.spread();
    let leaves = collect(input, geometry, stories, placement, diagnostics, job, trials)?;
    let mut pages = vec![];
    let later = (leaves.len() > 1 && !input.plan.template.instances().is_empty())
        .then(|| placement.later(&input.plan.template));
    for (continuation, boxes) in leaves.iter().enumerate() {
        let placement = later.as_ref().filter(|_| continuation > 0).unwrap_or(placement);
        SheetBuilder { input, geometry, stories, placement, continuation, half: None }
            .append(&mut pages, boxes, job)?;
    }
    Ok(Set { spread, pages })
}
